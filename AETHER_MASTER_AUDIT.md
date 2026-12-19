# AetherOS master audit (December 2026)

Scope: the live image built from `mission/aether-os-2026-12`, the Rust shell in
`shell/`, the session scripts under `build/live/config/includes.chroot`, and
the first-party screens inside the shell. Sources of evidence:

- the owner's photo of the Zenbook 14 desktop (Radeon 840M) on 2026-12-19;
- the previous ISO (`dist/aetheros-0.0.1-amd64.iso`, built from `ea30914`)
  booted in a dedicated VMware Workstation VM and driven over VNC;
- reading the code, and offscreen renders of every screen at 1280×720,
  1280×800, 1366×768, 1920×1080 and 2560×1440 at 1×, 1.5× and 2×.

Status words follow the issue register in `AETHER_KNOWN_ISSUES.md`:
Fixed means changed in code and covered by an automated check; VMware
verified means also seen working in the VM (recorded in
`AETHER_VM_VALIDATION.md`).

## Compositor decision: cage or a stacking compositor

| Need | cage 0.2 | labwc 0.8.3 (Debian 13) |
| --- | --- | --- |
| Windows for other apps (Firefox, terminal, editor) | One fullscreen client at a time; new apps cover the shell and cannot be moved or switched | Normal xdg-shell windows with decorations, move, resize, maximise, Alt+Tab |
| Pointer speed, acceleration, natural scroll, tap, left-handed | Not configurable at run time | libinput options in `rc.xml`, applied by `labwc --reconfigure` |
| Output scale, mode, rotation | Not changeable after start | wlr-output-management through `wlr-randr` |
| Keeping the shell below apps and apps clear of the panel and dock | Not possible | `windowRule` (always below, no decorations, skip Alt+Tab) and `<margin>` |
| Size and risk | Tiny | Small, wlroots based, packaged in trixie, no extra build step |

Decision: labwc is the primary session; cage remains the fallback when labwc
fails to start (for example on a GPU path wlroots rejects). The shell stays a
fullscreen client in both, so the same binary works in each. Writing a custom
Smithay compositor was rejected for this release: weeks of work for what labwc
already provides.

## Findings

### Critical

| ID | Finding | Evidence | Status |
| --- | --- | --- | --- |
| C1 | The shell drew at 1 pixel per point and cage ran at scale 1, so on the Zenbook's dense panel everything was tiny and the pointer crossed the screen slowly in physical terms. | Owner photo; `main.rs` fixed `pixels_per_point`; no scale anywhere in the session. | Fixed: scale follows screen density unless the user picks one (`compositor::auto_scale`, Settings ▸ Display). |
| C2 | cage could show only one client: any other app covered the whole desktop with no way back except closing it. There was no window management at all. | `aether-session` ran `cage -- aether-shell`. | Fixed: labwc session (see above). |
| C3 | Settings painted rows at fixed coordinates, so labels, values and controls overlapped as soon as the window, font or scale changed. | Owner photo; VM screenshots. | Fixed: Settings rewritten as a flowing layout that stacks rows below 560 px; renders checked at five sizes and three scales. |
| C4 | The offscreen capture tool that every visual check relied on was a stub that returned "not implemented" without drawing, so no screenshot evidence of the shell could exist. | `capture.rs` since the first commit. | Fixed: real offscreen GL rendering to PNG. |

### High

| ID | Finding | Status |
| --- | --- | --- |
| H1 | `WLR_NO_HARDWARE_CURSORS=1` forced a software cursor on every GPU, making the pointer lag behind. | Fixed: software cursor only on the llvmpipe (virtual) path. |
| H2 | Text size, theme and scale were not saved; every restart reverted them. The settings file had no version and a malformed line could reset everything. | Fixed: settings file schema 2, written atomically, each key falls back on its own. |
| H3 | The launcher listed only the shell's built-in windows. Installed programs could not be found or started. | Fixed: `.desktop` scan with icons, categories, recent apps, search, keyboard navigation. |
| H4 | The first-run wizard asked for language, keyboard and Wi-Fi details and a privacy acceptance that nothing used. Labels were cramped and overlapped. | Fixed: five steps that each do something (look, password, network, keys). |
| H5 | Audio showed as unavailable although PipeWire worked: the probe ran `wpctl --version`, which wpctl does not support. | Fixed: probes use a query each tool answers (`wpctl status`, `wlr-randr --help`, …). |
| H6 | The desktop health widget was never sampled and always showed "—"; the "Information" widget showed nothing useful. | Fixed: system widget reads live CPU, memory and disk. |
| H7 | Desktop shortcuts and the Files sidebar pointed at folders of the source repository. | Fixed: Home, Documents, Downloads, Pictures, Music, Videos (only those that exist). |
| H8 | The brightness control and keys changed a number that drove nothing. | Fixed: they change the real backlight through brightnessctl, or are hidden when there is none. |
| H9 | Volume in the panel and Control Center was a stored number, not the system level. | Fixed: read from and written to PipeWire through pactl. |

### Medium

| ID | Finding | Status |
| --- | --- | --- |
| M1 | Boot printed kernel and systemd text on the default entry. | Fixed: quiet default entry; the failsafe entry keeps every message. |
| M2 | The system monitor sampled every process every 0.7 s even when nobody looked. | Fixed: light sample every 3 s unless the Monitor window is open. |
| M3 | "Network connected" counted the loopback interface. | Fixed. |
| M4 | Every dock icon had a running dot; dock tooltips showed thumbnail error text. | Fixed: dot only for running apps; no error text. |
| M5 | A watermark and a developer "Reload tokens" button were visible to users. | Fixed. |
| M6 | Settings ▸ Mouse had no effect under cage. | Fixed under labwc; under the cage fallback the page says the options are unavailable. |
| M7 | Windows opened under the dock and panel. | Fixed: windows are fitted to the work area. |

### Low

| ID | Finding | Status |
| --- | --- | --- |
| L1 | About 440 compiler warnings (unused imports and variables) predate this work. | Deferred. |
| L2 | `ARCHITECTURE.md` described the COSMIC plan, not the session that ships. | Fixed: a section on the labwc session was added. |
| L3 | clippy is not installed in the Windows toolchain used here, so lint coverage comes from the Linux build host only. | Deferred. |

## First-party apps

All first-party "apps" are windows inside the shell process (Files, Settings,
Terminal, Store, Monitor, Network, Display and audio, Power, Hardware,
Recovery, Assistant). They can only be shown inside the shell, not as separate
labwc windows. This is a structural limit recorded in `AETHER_KNOWN_ISSUES.md`;
the image now also ships ordinary apps (Firefox ESR, Mousepad, Galculator,
foot) that open as real windows.
