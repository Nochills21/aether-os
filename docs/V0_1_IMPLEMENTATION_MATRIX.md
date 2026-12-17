# AetherOS v0.1 implementation matrix

Reconciled 11 December 2026 against the working tree, not a plan from memory.
Evidence commands are the same ones `tests/run-all.sh` runs. No item is marked
verified unless its result was observed on this host.

## Status

| Status | Meaning |
|---|---|
| **Complete** | Implemented and exercised here; preserve it. |
| **Partial** | Implemented, but a named part is not verified or not present. |
| **Broken → fixed** | Existed and failed; repaired and re-tested in this pass. |
| **Missing** | Required for v0.1 and not implemented. |
| **Blocked** | Needs Linux, hardware or a signing host that this machine does not have. |

## Matrix

| Area | Current state | Evidence | Required action |
|---|---|---|---|
| Debian base and ISO | **Blocked** | `build-iso.sh`, live-build config, package lists and checkers exist. No ISO exists. WSL has no distribution and its host compute service needs a reboot. | Build on a running Debian 13 host; then QEMU boot. |
| Boot and display | **Blocked** | Kernel, firmware, mesa, zram, microcode, greetd and the shell autostart are configured. Never booted. | First real build and QEMU console run. |
| Native shell | **Complete on Windows** | 579 shell tests, 21 binaries; 392 interaction assertions. | Preserve. Linux build and runtime are unverified. |
| Design system | **Complete** | 195 design-lint checks; tokens drive every surface; light/dark, contrast, scale, motion. | Preserve. |
| Desktop, dock, panel, workspaces | **Complete on Windows** | Interaction suite covers windows, snapping, tiling, workspaces, dock, palette, lock screen, menus. | Linux compositor integration remains blocked. |
| Universal search | **Partial** | Indexes apps, settings pages, shell actions, workspaces, recent activity, terminal commands and files. File walk is depth 2, 240 entries, and starts with the design folder plus Desktop/Documents/Downloads. | Deepen and permission-test the file index on Linux; add removable volumes. |
| Lock screen and login | **Broken → fixed** | Before: Enter or Escape unlocked with no check. Now: real Windows `LogonUserW` or Linux PAM `aether-shell`; empty password refused; five failures start a 30-second cooldown; Escape only clears. Wrong-password path tested. | Linux PAM path must be boot-tested. |
| Control Center | **Partial** | Appearance, night light, motion, glass, contrast, volume, brightness, network and display controls exist. Real Linux services untested. | Verify each control on the ISO; remove any control that cannot act. |
| Hardware manager | **Partial** | 24 compatibility rows; fwupd detection and confirmation; 0 physically verified; report export works. | Physical test matrix; no row may say VERIFIED without a record. |
| Store | **Partial** | Real Flatpak/apt/dnf/pacman command construction, progress, errors and removal; scripted runner tests only. | Run install/update/remove on the ISO with Flatpak; test offline failure. |
| Updates and recovery | **Partial** | Signed local update channel, staging, backup, refusal paths; snapshots/restic engines and recovery UI. | Test on a disposable Linux system; prove restore, not only backup. |
| Essential applications | **Complete on Windows** | Files, Terminal, Settings, image viewer, capture, archive, monitor, calculator, calendar, documents, store and Zen-Lite surfaces exist. Browser engine remains partial. | Preserve; Linux file and portal integration tests. |
| Browser | **Partial** | Zen-Lite policy and control layer; no sandboxed web engine. | Choose and sandbox the engine. |
| Accessibility | **Partial** | Text scale, contrast, motion, focus, larger targets, a11y tree and accesskit bridge; 371 input assertions. | Screen-reader pass on Linux. |
| English and Arabic | **Missing** | No locale catalogue, no RTL layout, no Arabic shaping or bundled Arabic font. | Add a shaping engine, bidi layout, RTL mirroring, Arabic font and complete catalogue. String translation alone is not enough. |
| Developer environment | **Complete** | Terminal, SDK manifest, extensions, dev console; independent of Kiln. | Preserve. |
| Performance | **Partial on Windows** | Idle memory, frame pacing, command time and trace tools; no Linux numbers. | Measure boot, login, idle and launches on the ISO. |
| Security | **Partial** | Lock authentication fixed; permissions, firewall rules, AppArmor packaging, signed update channel. | Boot-test PAM, firewall, sandbox and Secure Boot status. |
| Release engineering | **Blocked** | Build scripts, checksum and ISO structure checker exist. No ISO, manifest or release notes for a real build. | Build, then produce manifest, checksum, notes and install guide from that artefact. |

## Ordered plan and dependencies

1. **Linux build host.** Finish the pending WSL reboot or use another Debian 13
   machine. Every OS result depends on this.
2. **ISO build and structure check.** Run bootstrap, boot-asset check, package
   check, clean build and `check-iso.sh`. Fix build defects it exposes.
3. **QEMU boot.** Capture serial/console evidence through kernel, initramfs,
   squashfs, systemd, greetd, COSMIC and the shell. Test shutdown and reboot.
4. **Lock and session on Linux.** Verify PAM, autologin, lock and unlock on the
   live image. This is the new security path and must not stay Windows-only.
5. **Hardware and service integration.** Network, audio, displays, storage,
   store, updates, snapshots and restore on the image.
6. **Arabic localisation.** Add shaping, bidi, RTL layout and the catalogue.
   This is the largest remaining product gap and has no honest shortcut.
7. **Physical hardware pass.** Record exact models and results; keep 0 verified
   until a machine is actually tested.
8. **Release artefacts.** Version, manifest, checksums, notes, install and
   recovery guides, produced from the booted image.

## Risks

- The WSL reboot is external to the repository and blocks all OS verification.
- The COSMIC build may fail on a missing header or on Debian rustc 1.85.1.
- The shell is a window inside COSMIC, not an embedded panel; desktop
  integration is still partial.
- Arabic shaping cannot be added by translating strings in egui; it needs a
  real shaper and RTL layout pass.
- Any hardware claim without a physical record is marketing, not evidence.

## What was implemented in this pass

- Replaced the no-check lock screen with real account authentication.
- Added the Linux PAM profile to the live image.
- Added attempt throttling, password clearing, error text and focus handling.
- Updated input tests so Enter no longer counts as unlock.
- Added three authentication tests. The wrong-password test calls the real
  Windows API and is refused.
- Updated the boot-asset check to require PAM and its package.
- Reconciled the test count from 576 to 579.

## What remains open

- No ISO and no Linux boot. Boot and desktop status stay unverified.
- Arabic is not implemented.
- The lock screen's Linux PAM path is compiled, not run.
- The offscreen renderer still returns "render_offscreen not implemented", so
  the new password field could not be captured here.
