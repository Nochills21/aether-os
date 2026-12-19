# AetherOS architecture

Status: design complete (M0). Nothing below is a measurement: every memory
figure is marked ESTIMATE and the benchmark harness that replaces estimates with
numbers is `bench/`, which has not been run because this host cannot run Linux
(see `docs/HOST_INSPECTION.md`).

## Desktop session as built (December 2026)

The layer diagram below is the original COSMIC plan. The image that ships
today (`--no-cosmic` builds) runs this session instead:

```
greetd (autologin aether)
  -> /usr/bin/aether-session        picks the GPU path, logs to /run/aether-session.log
     -> labwc -S /usr/lib/aether/shell-loop      primary compositor (wlroots)
        |  rc.xml from /etc/xdg/labwc, user copy in ~/.config/labwc
        |  windowRule: aether-shell always below, no decorations, not in Alt+Tab
        |  <margin> keeps other windows clear of the panel and dock
        -> shell-loop -> aether-shell (egui, fullscreen, app_id aether-shell)
                         restarts the shell after a crash, gives up after 5 fast crashes
     -> cage -s -- shell-loop       fallback when labwc cannot start
```

Why labwc: cage shows one fullscreen client, so every other program (Firefox,
a terminal, a text editor) covered the shell and could not be moved, resized or
switched. cage also has no runtime input settings, so pointer speed and
touchpad options could not be changed. labwc is a small stacking compositor in
Debian 13 (0.8.3) with libinput options in rc.xml, `labwc --reconfigure`,
xdg-shell windows with server decorations, Alt+Tab and wlr-output-management
(changed through `wlr-randr`).

How the shell talks to the session:

| Need | Mechanism |
| --- | --- |
| Pointer speed, acceleration, natural scroll, tap, left-handed, cursor size | `shell/src/compositor.rs` writes `~/.config/labwc/rc.xml` and `environment`, then runs `labwc --reconfigure` |
| Scale, resolution, refresh, rotation | `wlr-randr --output … --scale/--mode/--transform`; scale defaults to the screen density (`auto_scale`) unless the user picks one |
| Super opens the launcher, Super+L locks | labwc keybind focuses the shell and runs `aether-shell --request launcher|lock`, which writes to `$XDG_RUNTIME_DIR/aether-shell.sock` (`shell/src/shell_ipc.rs`) |
| Starting apps | `shell/src/apps.rs` reads `.desktop` files from the XDG data dirs, runs Exec without a shell, and records launches for "Recent" |
| Settings | `~/.config/aether/shell.toml`, schema 2; unknown or malformed keys fall back to defaults one by one (`shell/src/prefs.rs`) |

Under cage the shell still runs, but pointer settings and other app windows
are limited; Settings says so on the Mouse page.

## What this is

A Debian 13 derivative: a minimal Debian base, the COSMIC Wayland desktop built
from pinned source, a design system enforced by a linter, a local AI assistant, and
an A/B update model. It is not a theme over someone's ISO and not a mockup; it
is a build tree that produces a bootable image on a Linux build host.

## Layers

```
+-----------------------------------------------------------------------+
| Apps        cosmic-files  cosmic-settings  cosmic-system-monitor       |
|             cosmic-term   cosmic-store     aether-ai-panel (iced)      |
+-----------------------------------------------------------------------+
| Shell       cosmic-session / cosmic-comp (Wayland, Smithay)            |
|             cosmic-panel  launcher  notifications  lock screen         |
|             portals: xdg-desktop-portal-cosmic + -gtk (fallback)       |
+-----------------------------------------------------------------------+
| Design      design/theme.toml -> aether.css / aether.qss / aether.ron  |
|             scripts/generate-theme.py writes them; lint gates tokens   |
+-----------------------------------------------------------------------+
| Services    NetworkManager  PipeWire+WirePlumber  udisks2  cups        |
|             systemd-zram-generator  aether-ai (not built yet)         |
|             aether-firewall (nftables)  apparmor  flatpak              |
+-----------------------------------------------------------------------+
| Update      systemd-sysupdate (A/B root)  APT (packages)               |
|             btrfs snapshots + snapper  LUKS2                           |
+-----------------------------------------------------------------------+
| Base        Debian 13.8  |  Linux 6.12 LTS  |  systemd 257  |  glibc 2.41 |
+-----------------------------------------------------------------------+
```

## Boot chain

```
UEFI firmware
  -> shim-signed (Microsoft UEFI CA)            [Secure Boot path]
  -> systemd-boot or GRUB (AetherOS-signed)     [MOK-enrolled key]
  -> kernel 6.12 + initramfs (cryptsetup, btrfs)
  -> systemd (target graphical)
  -> greetd -> cosmic-session -> cosmic-comp
```

With Secure Boot off, firmware loads the bootloader directly. With it on, the
user enrols the AetherOS key once at first boot (ADR-0010). The installer says
so before it writes anything.

## Disk layout

```
GPT
  p1  ESP            512 MiB   vfat    shim, bootloader, kernels, no secrets
  p2  cryptroot      rest      LUKS2   argon2id, detached-header optional
        btrfs
          @root-a             active OS slot
          @root-b             inactive OS slot (sysupdate target)
          @home               user data, never snapshotted for rollback
          @var                logs, flatpak, containers
          @snapshots          snapper snapshots of @root-a
  zram0                       compressed swap, 50% of RAM, zstd
```

A/B lives in btrfs subvolumes rather than separate partitions, which is a
supported `systemd-sysupdate` mode (file, directory or partition). It keeps the
partition table small and lets the inactive slot be snapshotted before it is
written. A separate `/var` and `/home` mean an OS rollback never costs user data.

## Service inventory

Everything not needed to draw a desktop is on-demand or absent.

| Unit | State | Why it exists | Idle cost ESTIMATE |
|---|---|---|---|
| `systemd-{journald,udevd,logind}` | enabled | base | 25 MB |
| `NetworkManager` | enabled | networking, Wi-Fi, VPN | 22 MB |
| `pipewire` + `wireplumber` | enabled | audio, screencast transport | 28 MB |
| `cosmic-session`, `cosmic-comp` | enabled (user) | desktop shell | 180-260 MB |
| `xdg-desktop-portal` + cosmic backend | D-Bus activated | Flatpak mediation | 12 MB |
| `udisks2` | D-Bus activated | removable media | 0 idle |
| `cups` | D-Bus activated | printing | 0 idle |
| `flatpak` | none | no daemon; CLI invoked | 0 |
| `aether-ai` (planned) | socket-activated | local model host | 0 idle, ~1.2 GB while loaded |
| `aether-index` | timer, throttled | file search index | 0 idle |
| `snapper-timeline.timer` | timer | rollback snapshots | 0 |
| `fstrim.timer`, `btrfs-scrub.timer` | weekly | SSD and integrity | 0 |
| `tracker-miner-*` | **not installed** | replaced by `aether-index` | — |
| `snapd` | **not installed** | not used | — |
| `avahi-daemon` | **not installed** | mDNS only when printing enabled | — |

Deliberate absences: no tracker/GNOME indexer, no snapd, no PackageKit daemon, no
telemetry agent, no crash-upload service, no background updater that downloads
without a user-visible schedule.

The AI rows are the target design, not this tree. There is no `aether-ai` daemon
yet: the CLI runs as short-lived processes, and the units and AppArmor profile in
`ai/packaging/` are files that nothing installs or loads.

## Memory budget

4 GB guest, 4 vCPU. The gate is measured over a settled 60-second window
(see `bench/README.md`), not at a lucky moment.

| Component | ESTIMATE | Notes |
|---|---|---|
| Kernel + slab | 90 MB | 6.12, no debug info |
| systemd + journald + udev | 55 MB | journal capped at 200 MB on disk |
| Networking + audio | 60 MB | NM, PipeWire, WirePlumber |
| COSMIC shell | 220 MB | comp + panel + launcher + notifications |
| Portal + session helpers | 30 MB | D-Bus activated |
| **Idle desktop total** | **~455 MB** | target <= 550 MB, gate < 1 GB |
| AI process (on demand, target design) | +1.2 GB | 1.5B Q4_K_M while loaded, unloaded after 5 min |
| File index (on demand) | +40 MB | `aether-index`, niceness 10, IO idle class |

The AI is the whole reason the idle and AI numbers must be reported separately:
a 1.5 GB model on a 4 GB machine leaves no room for lying about where memory
went. `bench/bench-idle.sh` reports total, per-service RSS and PSS, cache and
ZRAM separately.

## How data flows for the AI (see AETHER_AI_SPEC.md)

```
app / panel  --(D-Bus, user-initiated)-->  aether-ai
                                             | capability check
                                             | path allowlist
                                             v
                                       llama.cpp over a unix socket
                                             |
                                    local model file (GGUF, sha256 pinned)
```

`aether-ai` is designed with no network capability and no listening socket
outside the user session bus. In this tree the AppArmor profile that would deny
network is a written file in `ai/packaging/`; nothing loads or tests it, and the
daemon it would confine does not exist.

## Design identity

Quiet Precision: warm graphite and paper surfaces, one copper accent, IBM Plex
Sans and Plex Mono, 1 px borders instead of shadow stacks. `design/theme.toml`
is the single source; `docs/DESIGN_DIRECTION.md` carries the fourteen screen
specifications and their states. `scripts/render-screens.py` lays those screens
out at 1280x800, 1920x1080 and 2560x1600 as 57 SVG proofs, and
`tests/test_design_renders.py` fails when a proof drifts from the tokens. The
proofs check composition and tokens; the running shell is BLOCKED with COSMIC.

## Build pipeline

```
source tree
  -> scripts/lint-design.sh          design gates (runs anywhere with Python)
  -> scripts/render-screens.py       layout proofs (not the shell)
  -> tests/run-all.sh                static + unit checks
  -> scripts/build-iso.sh            on Debian 13: live-build chroot, COSMIC
                                     source build, ISO, sha256
  -> scripts/vm-run.sh               QEMU/KVM 4 vCPU / 4 GB / VirtIO
  -> bench/bench-idle.sh             60 s settled window, PASS/FAIL
  -> bench/window-cycles.sh          100 open/close cycles
```

The build must run on Debian 13 itself (live-build's documented requirement:
build on the distribution you target). This Windows host cannot run it; see the
blocker in `MISSION_LOG.md`.

## Release 1 requirement map

| Requirement | Component | Status |
|---|---|---|
| Bootable and installable | live-build ISO + installer hooks | PARTIAL — 15 Dec 2026 live ISO boots to the desktop in QEMU/KVM (`--no-cosmic`); no installer yet; physical boot NOT TESTED |
| Login, storage, network, audio, power | greetd, LUKS2, NM, PipeWire, logind | designed, NOT TESTED |
| Maintained kernel | Debian 6.12 LTS | chosen, NOT TESTED |
| Wayland desktop, floating, snapping, tiling | cosmic-comp | designed, NOT TESTED |
| Taskbar/Dock, launcher, workspaces, notifications, control centre, lockscreen | cosmic-panel, cosmic-launcher, cosmic-notifications, cosmic-settings, cosmic-session lock | designed, NOT TESTED |
| Dark/Light unified design | theme.toml + generator + linter | **PASS (lint 195 checks, generator tests, layout proofs)** |
| File Explorer, Settings, System Monitor, real backends | cosmic-files, cosmic-settings, cosmic-system-monitor | designed, NOT TESTED |
| Sandboxing and secure update/recovery | Flatpak+bwrap+portals, sysupdate, snapper | designed, portal gap documented |
| Aether AI V1 | llama.cpp + aether-ai + panel | control plane IMPLEMENTED and TESTED (143 tests: 2 symlink tests skip when symlinks are unavailable; 5 real-runtime tests skip when the fetched runtime is absent). Windows 11 with fetched runtime and no symlink privilege: 141 pass + 2 skipped; Linux clean tree: 138 pass + 5 skipped. Real inference verified on Windows; Linux inference path, daemon and AppArmor NOT TESTED |
