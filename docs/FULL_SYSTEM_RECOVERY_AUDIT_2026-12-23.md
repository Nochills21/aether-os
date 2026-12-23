# AetherOS repo-wide recovery audit — 23 December 2026

Status: initial static audit and first corrective change. This is not a claim that
the current ISO has passed a live Linux or physical-hardware validation.

Audit baseline:
- Repository: `Nochills21/aether-os`
- Source branch: `mission/aether-os-2026-12`
- Source HEAD reviewed: `ecef98f809950acb9891c278f0b23f94a14fb1b8`
- Recovery branch: `recovery/full-system-2026-12-23`
- First correction: `0a8ff5c093df443d1ed7eb325cba227101c93eaf`

No existing work was reverted. The browser/account branch and historical work
must be preserved while recovery proceeds.

## Executive finding

AetherOS has substantial real engineering, but the current product is not
cohesive or release-qualified. The largest problem is the gap between what the
repository's feature inventory and design/test documents claim, what is actually
wired into the desktop, what is packaged into a clean ISO, and what has been
verified on a live Linux system.

The current desktop also has a design-system regression: commit `4ca0259`
deliberately moved a large set of unrelated application surfaces onto one shared
glass treatment. This has made the visual language repetitive. The recovery
direction is not to reverse the whole redesign; it is to replace the one-material
approach with a deliberate Aether system using solid, legible surfaces, purposeful
hierarchy, restrained effects and genuinely distinct application identities.

## Confirmed defects and regressions

### P0 — Duplicate calendar opening

Evidence: `shell/src/screens/desktop_widgets.rs`, desktop widget click dispatch.

A clock/calendar widget click queued both `Cmd::ToggleCalendar(true)` and
`Cmd::Open(WindowId::Calendar)`. The first opens the desktop calendar panel;
the second opens the Calendar application window. This is the direct cause of
the duplicate calendar surfaces.

Status: fixed on this recovery branch in commit
`0a8ff5c093df443d1ed7eb325cba227101c93eaf`. The widget now opens only the
calendar panel. The Calendar application remains independently available from
the launcher. Automated Linux test status is pending.

### P0 — Night Light is not a real display-wide night-light implementation

Evidence:
- `shell/src/app.rs`, `Cmd::ToggleNightLight` only flips a Boolean and shows
  a toast.
- `ShellCore::night_light` paints a warning-colour rectangle with
  `gamma_multiply(0.10 * fade)`.
- `docs/AETHER_DISPLAY_AUDIO.md` explicitly describes this as an Aether shell
  overlay, not a gamma/ICC change.

The tint is limited to the Aether shell canvas; it does not reliably affect
external application windows or the whole output. It is also only a weak overlay,
not a real colour-temperature shift.

Required fix: use a real output-wide colour-temperature backend supported by
the shipped Wayland compositor (for example, a tested wlroots gamma-control
client such as gammastep), with lifecycle management, persistence, per-output
handling, clear unsupported states and read-back/verification. Do not replace
this with a stronger UI-only orange overlay.

### P0 — Undo is advertised but does nothing

Evidence: `shell/src/app.rs`, `Cmd::Undo` currently only displays the toast
"Undo". `AETHER_KNOWN_ISSUES.md` already records this as V4.

Important architectural detail: `shell/src/fileops.rs` contains a real
`Files2` operation engine and undo/redo journal, but the visible Files window
is `shell/src/screens/files.rs` using `FilesState`, explicitly documented as
read-only. `ShellCore.files2` is not the Files screen's state engine. The
feature inventory says Files can rename, move and trash files, which conflicts
with the current read-only UI.

Required fix: decide and implement one coherent Files architecture. Either
integrate the operation engine into the visible Files workflow and wire Undo/Redo
to that same journal, or remove misleading edit/undo affordances until the
operations are actually available. Do not call the disconnected journal and
pretend the visible file manager is integrated.

### P1 — Zen-Lite is not currently a complete integrated browser

Evidence:
- `docs/ZEN_LITE.md` describes a Zen/Gecko-derived browser surface.
- `shell/src/browser.rs::collect_support` probes `zen-lite`, `zen`,
  `firefox`, then `firefox-esr`.
- `build/live/config/package-lists/aether-desktop.list.chroot` installs
  `firefox-esr`; it does not install a Zen-Lite package or build the Zen
  upstream project.
- `launch_plan` starts the detected browser as a separate process.
- The Aether tab/session model is maintained in the shell; no embedded Gecko
  renderer or confirmed synchronization with real engine tabs was found in this
  audit.

Therefore the current implementation is an Aether browser-management surface
that can launch an external Gecko browser. It is not yet the lightweight Zen
browser experience described by the product intent. The UI must not imply that
its tab sleeping, memory, navigation and session state are the actual engine
state unless those are connected.

Required fix: select and implement a real browser integration. Preserve the
Aether-owned UI/session/privacy work, but connect it to a real engine process
and its actual tabs, navigation, downloads and lifecycle. Keep Firefox ESR as
an explicitly labelled fallback if appropriate; do not silently relabel it as
Zen-Lite.

### P1 — Neritium is documented as bundled but is not in the AetherOS tree/image inputs

Evidence:
- `AETHER_FEATURE_INVENTORY.md` says Neritium is bundled outside the shell.
- Current AetherOS Git tree has no Neritium source, `.deb`, AppImage or desktop
  entry.
- The desktop package list includes Neritium runtime dependencies but not the
  Neritium package.
- The current ISO build script has no verified Neritium download/install step.

A usable release exists in `Neritium/neritium-releases`: v1.2.29 publishes
`Neritium-1.2.29.deb` (137,967,976 bytes), SHA-256
`5743d0599a81e01d5bc5c99342281654da5a09dd7ec22463401eb0c4c01dc0a0`.
This means restoration is possible without inventing a replacement.

Required fix: add a pinned, checksum-verified release asset download to the
Linux image build; install the local package through the supported live-build
package path; verify its dependencies and .desktop entry; add an ISO content
check and a launch smoke test. Do not download an unpinned "latest" binary.

### P1 — First-party applications are not independent desktop windows

Evidence: `ARCHITECTURE.md`, `AETHER_MASTER_AUDIT.md` and the shell
architecture. The session is greetd → labwc → fullscreen Aether shell. Most
first-party applications are `WindowId` views painted inside the same egui
process. They are not separate labwc-managed windows.

Consequences:
- They cannot be independently moved between monitors.
- They do not participate as normal windows in labwc Alt+Tab.
- A shell crash can take down all built-in application windows.
- Window focus, resizing and multi-monitor behaviour are constrained by the
  single fullscreen shell.

Required fix: keep the current shell as the desktop surface, but progressively
move major applications that need true window behaviour into independent
processes. Start with Browser, Files and Settings. Define a stable app protocol
and keep the small system tray/panel in the shell.

### OUT OF SCOPE — Aether AI is Kiln

Aether AI in this operating system is Kiln. Kiln is being developed separately
by its owner. This audit and recovery work must not modify Kiln, its training
data, model, runtime, packaging, services, prompts or integration. No changes
have been made to the `ai/` tree, and no Kiln work is included in this plan.
Any AI-related integration work is deferred until the owner is ready to bring
Kiln into AetherOS.

### P1 — Over-glass redesign is systemic, not isolated

Evidence: commit `4ca0259` and
`docs/REDESIGN_CHROME_AUDIT_2026-12-22.md`. That pass moved rails, cards,
toolbars, modals and app surfaces in many unrelated applications to shared
glass chrome.

Required fix: replace the one-material system rather than simply changing
opacity. Establish a surface hierarchy:
- solid app canvas for most application content;
- clear, high-contrast panels and toolbars;
- limited elevation only for menus/dialogs that need separation;
- no blanket translucency, blur, sheen, glow or glass border on every card;
- unique icon silhouettes and app-specific identity;
- the original two-piece angled Aether mark, consistently reused;
- real folder, gear, music, browser, power and other recognizable iconography.

The shared app icon renderer now draws each recognizable app glyph directly in its own accent colour, with no square backplate. The two-piece Aether mark is restored in setup and the boot splash. The new system must be validated on actual screens, not only a design lint.

### P1 — Application inventory and visibility are inconsistent

Evidence: `AETHER_FEATURE_INVENTORY.md`, `AETHER_KNOWN_ISSUES.md`,
`shell/src/screens/launcher.rs`, and the current app registry.

The inventory lists 20 launcher apps and four intentionally hidden apps
(Organization, Image Builder, Flow/Skills, Hub). Some hidden apps are incomplete,
but their disappearance must be deliberate and documented. The current
4×3 launcher grid also means not every app is visible without scrolling.

Required fix: create one machine-readable app registry that defines for every
app: bundled/not bundled, installed/not installed, launcher visibility,
desktop shortcut, dock pin, capability status, backend dependency and test.
Generate the launcher and feature inventory from that source. No feature should
be called bundled if it is not in the image.

### P2 — Installer, recovery and update promises exceed verified behaviour

Evidence:
- `docs/INSTALL.md`: Calamares graphical flow is target-unverified and was not
  clicked through in the headless test.
- `docs/INSTALL.md` and `docs/AETHER_RECOVERY.md`: system snapshots and A/B
  rollback are planned, not implemented.
- The latest redesign ship report says no live QEMU/KVM or physical boot was
  performed for that ISO.

Required fix: distinguish a tested text installer from an unverified graphical
installer; verify Kala Maris/Calamares in a full GUI VM; implement or remove
claims about rollback; test dual boot, LUKS, recovery and installed login on a
fresh image.

### P2 — Audio and brightness integrations were not fully initialized

The Display & Audio screen used `brightnessctl -m` as its only brightness
probe, while Aether Power had a separate sysfs fallback. Brightness support was
also inferred from the presence of the `brightnessctl` executable in one
path, not from a real writable device. The recovery branch adds one shared
kernel backlight selector, uses strict machine-readable device detection, and
routes writes through the injected OS runner so scripted tests never touch a
host panel.

The minimal labwc session also installed PipeWire, PipeWire-Pulse and
WirePlumber packages without explicitly starting their user units. It now
requests the user sockets and WirePlumber at session startup and verifies the
Pulse-compatible server with `pactl info`. The shell reads the actual default
output level and only changes its volume state after system read-back succeeds.

These source changes are not yet live-hardware verification. A clean ISO and
physical ASUS test must confirm a real sink, speaker/mic playback and capture,
mute, keyboard volume keys, and the AMD backlight at multiple levels. The UI
must report unsupported hardware and unavailable services rather than show
controls that change only local state.

### P2 — Arabic/RTL and device usability

The known-issues register states that egui 0.29 does not provide the required
bidirectional shaping, so Arabic text can render unjoined and left-to-right.
Bluetooth pairing is also not implemented in the shell; the current UI only
covers limited power state. Multiple-monitor arrangement and display rollback
are incomplete.

Required fix: adopt a shaping/bidi-capable text stack and test Arabic/English
mixed content, then finish the Bluetooth pairing agent and multi-monitor
arrangement/revert flow.

## Branch and release integrity

- The repository default branch is `mission/aether-os-2026-12`; there is no
  `main` branch. The repository also has `master` and
  `mission/browser-accounts`.
- `mission/browser-accounts` contains two commits not in the current default
  branch: a browser UI/navigation improvement and account/welcome avatar/layout
  improvements. It is 7 commits behind the current default branch. Preserve
  it and selectively reconcile its changes; do not delete it or merge it
  blindly.
- `docs/REDESIGN_SHIP_2026-12-22.md` records the latest ISO as built from
  `4ca0259`, while the source branch subsequently advanced through
  `47be139` and `ecef98f`. The report explicitly says the ISO was not booted.
  The latest source tree and the image therefore must not be treated as the
  same verified artifact.
- The root inventory, older Zenbook report, master audit, roadmap and latest
  redesign report describe different snapshots. The app inventory and issue
  register need a single reconciliation pass.

## Recovery sequence

1. **Stabilize truth and core interactions:** keep this branch, fix calendar,
   remove fake controls, wire Undo/Files correctly, and make Night Light real.
2. **Restore product completeness:** package Neritium v1.2.29 with a pinned
   checksum; implement a real Zen-Lite engine integration; reconcile every app
   against the actual image.
3. **Rebuild the design system:** replace blanket glass with solid surfaces,
   purposeful hierarchy, recognizable icons and the authentic Aether mark.
4. **Improve desktop architecture:** make major first-party apps independent
   processes while keeping the shell lightweight.
5. **Finish system foundations:** installer, recovery/rollback, AI model/service,
   Arabic/RTL, Bluetooth and multi-monitor support.
6. **Qualify the release:** full CI, fresh clean ISO, QEMU GUI boot, installed
   login, installer/dual boot/LUKS, real hardware controls and physical
   validation. No release claim is PASS without evidence from the relevant
   environment.

## Verification boundary

This audit is based on GitHub source, tracked package lists, release metadata,
existing test reports and documented issue registers. It does not claim to have
executed the current ISO or physical hardware. The calendar source change is
committed on this recovery branch, but its automated test and runtime validation
are pending.
