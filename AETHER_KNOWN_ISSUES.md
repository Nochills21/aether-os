# AetherOS known issues and issue register

Statuses: Discovered → Reproduced → In progress → Fixed → Automated test
passed → VMware verified, or Deferred (with the reason). "UNVERIFIED" means
nobody has seen it work on the named hardware; it is not a claim that it
works.

## Register

| ID | Issue | Status | Evidence |
| --- | --- | --- | --- |
| C1 | Tiny UI and slow pointer on HiDPI (no scaling) | Automated test passed | `prefs`, `compositor::auto_scale` tests; renders at 1×/1.5×/2×. VMware: see `AETHER_VM_VALIDATION.md` |
| C2 | No window management under cage | Automated test passed | rc.xml generation test; VMware check pending |
| C3 | Settings text overlapping | Automated test passed | 60 Settings renders (12 pages × 5 size/scale pairs) reviewed |
| C4 | Screenshot tool was a stub | Fixed | Renders produced by it are in the review above |
| H1 | Software cursor on every GPU | Fixed | `aether-session` only sets it for llvmpipe |
| H2 | Settings not persisted | Automated test passed | prefs round-trip and malformed-file tests |
| H3 | Installed apps not in the launcher | Automated test passed | `apps::` and `launcher::` tests |
| H4 | Wizard collected unused values | Automated test passed | interaction tests (welcome) |
| H5 | Audio probe used an unsupported flag | Automated test passed | integration self-test 21/21 |
| H6 | Health widget never sampled | Fixed | |
| H7 | Shortcuts to repository folders | Fixed | |
| H8 | Brightness detection treated an installed brightnessctl binary as a usable device; Display & Audio had no direct kernel backlight fallback | Strict machine-readable device detection and shared writable sysfs fallback now implemented in Display & Audio and Power; automated and hardware verification pending | `shell/src/backlight.rs`, `shell/src/display_audio.rs`, `shell/src/power.rs` |
| H9 | Volume not the system level | Fixed | |
| M1–M7 | See `AETHER_MASTER_AUDIT.md` | Fixed | |
| V1 | Installer stops: Calamares cannot load `bootloader-config` | Fixed, needs the next ISO | VMware run of ISO 63a2511, `AETHER_VM_VALIDATION.md` |
| V2 | Control Center: Night light caption under the bottom buttons | Fixed, needs the next ISO | Same run |
| V3 | Neritium missing from the image despite the feature inventory claiming it was bundled | Pinned v1.2.29 package download, SHA-256 verification and ISO install checks committed on recovery branch; clean ISO verification pending | `scripts/build-iso.sh`, `scripts/check-iso.sh`, recovery PR #1 |
| V4 | Files Undo was a toast-only placeholder and the visible Files screen did not use the Files2 journal | Files context-menu Trash, real system clipboard path copy, Undo/Redo command handlers and Files-only Ctrl+Z/Ctrl+Shift+Z are now wired on recovery branch; tests and runtime verification pending. Rename and file copy/move UI remain unimplemented. | `shell/src/app.rs`, `shell/src/screens/menus.rs`, `shell/src/shortcuts.rs`, `shell/src/fileops.rs` |
| V5 | Image Builder layout draws badly | Discovered | Kept out of the launcher until reworked |
| V6 | Night Light only tinted the Aether shell; other windows and outputs were unaffected | Output-wide gammastep controller and persistent session process committed; labwc runtime verification pending | `shell/src/night_light.rs`, `shell/src/app.rs`, `build/live/config/package-lists/aether-desktop.list.chroot` |
| V7 | Clicking the desktop clock/calendar opened both the calendar panel and the Calendar app window | Source dispatch fixed on recovery branch; automated and runtime verification pending | `shell/src/screens/desktop_widgets.rs` |
| V8 | App icons and shared surfaces were over-treated with jewel gradients, bloom and glass | Solid-first surfaces, glyph-only app icons with app-specific colours, globe browser icon, two-piece setup/boot branding and restored Aether mark committed; screenshot review pending | `shell/src/icons.rs`, `shell/src/materials.rs`, `design/materials.toml`, `shell/src/app.rs`, `build/live/config/bootloaders/splash.svg` |
| V9 | Zen-Lite's own tab model is not synchronized with the external Gecko browser; the image installs Firefox ESR, not a built Zen fork | Discovered; real engine integration remains open | `docs/ZEN_LITE.md`, `shell/src/browser.rs`, image package list |
| V10 | Brightness controls did not expose the Zenbook's AMD backlight through brightnessctl | Source-level sysfs fallback and runner-safe write path implemented; clean ISO and physical ASUS validation pending | `shell/src/backlight.rs`, `shell/src/display_audio.rs`, `shell/src/power.rs` |
| V11 | Minimal labwc session did not explicitly start the per-user PipeWire/WirePlumber graph, and the shell quick-volume path did not read back system volume on startup | Session now starts the PipeWire sockets/WirePlumber, checks `pactl info`, reads the real sink level and verifies writes; clean ISO and hardware playback/volume verification pending | `build/live/config/includes.chroot/usr/bin/aether-session`, `shell/src/app.rs`, `shell/src/audio_center.rs` |
| V12 | Organization UI implied local mode selection meant the device was enrolled and displayed static sample server sizing despite having no management transport | UI now labels School/Enterprise as local previews, marks device counts and identity as local records, removes the fabricated server recommendation, and states that enrollment, remote actions and policy sync are unavailable. Policy signature verification markers are no longer restored from editable local state. Automated gate and runtime verification pending | `shell/src/screens/organization.rs`, `shell/src/organization.rs`, `shell/src/organization/support.rs` |
| V13 | Aether Connect removed an existing file in received/ when an incoming transfer used the same filename | Both receive paths now refuse existing destinations and atomically publish verified partial files without clobbering. Unit and two-direction loopback regression tests added; CI/runtime verification pending | services/aether-connect/src/transfer.rs, services/aether-connect/tests/loopback.rs |
| V14 | Extension installs could overwrite an existing manifest path before the registry had scanned the folder, and repository redirects did not explicitly restrict the redirect protocol | Manifest creation is now exclusive/private and refuses existing files/symlinks; curl redirects are limited to HTTP/HTTPS and five hops. Regression tests cover manifest collisions; CI verification pending | `shell/src/extensions.rs`, `shell/src/extrepo.rs` |
| V15 | Extension discovery read arbitrary-size `.aether` files and followed symlink targets | Scanner now rejects symlinks/non-regular files and enforces the SDK's 256 KB limit with a bounded read. Oversized and symlink regression tests added; CI verification pending | `shell/src/extensions.rs` |
| V16 | Aether Connect's private-state writer used a predictable truncating temp path that could follow a pre-created symlink | Writer now uses a random sibling temp name, exclusive creation, no-follow on Unix and mode 0600. Regression test verifies the symlink target is unchanged; CI verification pending | `services/aether-connect/src/state.rs` |
| V17 | Connect UDP and mDNS discovery accepted a fingerprint label independently of the advertised public key | Both parsers now derive the label from the public key and reject an explicit mismatch. Forged UDP/mDNS fingerprint regression tests added; CI verification pending | `services/aether-connect/src/discovery.rs` |
| V18 | Connect accepted a hostname suffix as local before resolving the actual TCP destination | TCP client now checks each resolved socket IP against the on-link policy and refuses off-link-only results. Unit coverage for private/local and public IP ranges added; CI verification pending | `services/aether-connect/src/transport.rs` |
| V19 | Connect private-state directories and JSON reads could follow symlinks, read unbounded data, or accept records whose IDs/fingerprints did not match their names/keys | Final state directories/files are opened no-follow on Unix, private modes are applied through handles, reads are size-bounded, and device/pending records are validated. Failed state replacement preserves old data. Regression tests added; CI verification pending | `services/aether-connect/src/state.rs` |
| V20 | Files/Trash could leave partial copies, race on no-replace renames, traverse directory symlinks, expose hidden search results, or use unsafe Trash metadata | File copy rolls back partial destinations; Linux moves use atomic no-replace rename; search stays inside its tree and respects hidden preference. Trash paths/metadata are private, metadata is bounded/no-follow, and restore/delete paths report errors correctly. Regression tests added; CI verification pending | `shell/src/fileops.rs`, `shell/src/trash.rs` |
| V21 | Calamares could try to create the chosen login as `aether`, which already exists as the locked live account until post-install cleanup | Reserved `aether` in the Calamares user-name forbidden list and added an installer regression assertion. Runtime installer validation pending | `build/live/config/includes.chroot/etc/calamares/modules/users.conf`, `tests/test_install.py` |


## Known limitations (Deferred)

- **First-party apps live inside the shell.** Files, Settings, Monitor and the
  other built-in windows are drawn by the shell process, so they cannot be
  moved to another output or shown in labwc's Alt+Tab. Other programs are
  real windows. Splitting them into separate processes is a larger change.
- **Bluetooth:** on/off only. Pairing needs a device list and agent that the
  shell does not have yet; `bluetoothctl` in the terminal works.
- **Users, Updates:** no Settings pages. Rather than show controls that do
  nothing, the pages are absent. Updates run through the Store window's apt
  backend only where it says so.
- **Multiple monitors:** each output's resolution, refresh, rotation and scale
  can be set; arranging outputs relative to each other is not offered, and
  there is no automatic revert timer after a display change.
- **Arabic and other right-to-left scripts:** egui 0.29 has no bidirectional
  text shaping, so Arabic renders unjoined and left-to-right inside the shell.
  Firefox and GTK apps are unaffected. UNVERIFIED beyond that statement.
- **cage fallback:** when labwc cannot start, pointer settings, rotation and
  other app windows are unavailable; Settings says so.
- **Hardware:** labwc on the Zenbook's Radeon 840M is UNVERIFIED until the
  owner boots the new ISO. Only the VMware VM (llvmpipe or VMware SVGA) has
  been tested.
- **Trash:** deleting in Files moves items to `~/.local/share/Trash` in the
  freedesktop layout (`files/` plus `info/*.trashinfo`), so Firefox and GTK
  apps share it and the Trash window can restore to the original place. It
  works within one filesystem; moving an item from another drive (a USB stick)
  fails with the system's message rather than copying it. There is no
  30-day automatic cleanup: items stay until restored or deleted. A
  Windows-style "Restore all" is not offered.
- **Weather:** the forecast is read from Open-Meteo (open-meteo.com, no key
  or account) through `curl`, only while the Weather window is open and only
  after the person picks a place; the place name or its coordinates are the
  only data sent. It needs a network connection and says so when offline.
  The chosen place and unit are kept in `weather.json` (lost on shutdown on
  the live medium, like other settings); the forecast itself is never stored.
  Search and forecast were confirmed against the live service from Windows.
  UNVERIFIED on the Linux image until it is booted with a network.
- **Lint:** about 440 compiler warnings predate this work; clippy runs on the
  Linux build host only.
