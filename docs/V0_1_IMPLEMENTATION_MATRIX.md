# AetherOS v0.1 implementation matrix

Reconciled 17 December 2026 against the working tree, not a plan from memory.
Evidence commands are the same ones `tests/run-all.sh` runs. No item is marked
verified unless its result was observed. QEMU/KVM results are recorded separately
from physical hardware; no physical machine has been booted.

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
| Debian base and ISO | **Partial** | Live ISO built 15 Dec 2026: 1,374,388,224 bytes, SHA-256 `fcb04757…`; `check-iso.sh` passed; QEMU/KVM boot reached the desktop. WSL Debian is installed (version 2, stopped). No installer, persistence, LUKS2, Secure Boot or physical boot. Evidence: docs/RELEASE_v0.0.1.md, release/aetheros-0.0.1/BOOT_TEST_REPORT.md, BOOT_READINESS.md. | Add installer, persistence, LUKS2 and physical boot tests. |
| Boot and display | **Partial** | QEMU/KVM boot of the 15 Dec 2026 ISO reached the Aether desktop under cage and llvmpipe (session log and screendump in the boot report); the failure path is not exercised and no physical machine has been booted. The 12 Dec VMware EFI evidence reached the desktop but keyboard and disk checks were incomplete (docs/VMWARE_TEST_v0.0.1.md). | Physical boot, real GPU/firmware matrix and the failure path on hardware. |
| Native shell | **Complete on Windows; runs in QEMU** | 579 shell tests, 21 binaries; 393 interaction assertions. The 15 Dec 2026 QEMU session log shows aether-shell 0.1.0 drawing at 1280x800. | Preserve. Physical-hardware runtime is unverified. |
| Design system | **Complete** | 195 design-lint checks; tokens drive every surface; light/dark, contrast, scale, motion. | Preserve. |
| Desktop, dock, panel, workspaces | **Complete on Windows; renders in QEMU** | Interaction suite covers windows, snapping, tiling, workspaces, dock, palette, lock screen, menus. The QEMU/KVM screendump shows the desktop with the Welcome wizard. | Test input, lock screen and interactions on the live image and physical hardware. |
| Universal search | **Partial** | Indexes apps, settings pages, shell actions, workspaces, recent activity, terminal commands and files. File walk is depth 2, 240 entries, and starts with the design folder plus Desktop/Documents/Downloads. | Deepen and permission-test the file index on Linux; add removable volumes. |
| Lock screen and login | **Broken → fixed** | Before: Enter or Escape unlocked with no check. Now: real Windows `LogonUserW` or Linux PAM `aether-shell`; empty password refused; five failures start a 30-second cooldown; Escape only clears. Wrong-password path tested. | QEMU autologin reaches the desktop; the Linux PAM lock/unlock path must be boot-tested on the live image and physical hardware. |
| Control Center | **Partial** | Appearance, night light, motion, glass, contrast, volume, brightness, network and display controls exist. Real Linux services untested. | Verify each control on the ISO; remove any control that cannot act. |
| Hardware manager | **Partial** | 24 compatibility rows; fwupd detection and confirmation; 0 physically verified; report export works. | Physical test matrix; no row may say VERIFIED without a record. |
| Store | **Partial** | Real Flatpak/apt/dnf/pacman command construction, progress, errors and removal; scripted runner tests only. | Run install/update/remove on the ISO with Flatpak; test offline failure. |
| Updates and recovery | **Partial** | Signed local update channel, staging, backup, refusal paths; snapshots/restic engines and recovery UI. | Test on a disposable Linux system; prove restore, not only backup. |
| Essential applications | **Complete on Windows** | Files, Terminal, Settings, image viewer, capture, archive, monitor, calculator, calendar, documents, store and Zen-Lite surfaces exist. Browser engine remains partial. | Preserve; Linux file and portal integration tests. |
| Browser | **Partial** | Zen-Lite policy and control layer; no sandboxed web engine. | Choose and sandbox the engine. |
| Accessibility | **Partial** | Text scale, contrast, motion, focus, larger targets, a11y tree and accesskit bridge; 371 input assertions. | Screen-reader pass on Linux. |
| English and Arabic | **Missing** | No locale catalogue, no RTL layout, no Arabic shaping or bundled Arabic font. | Add a shaping engine, bidi layout, RTL mirroring, Arabic font and complete catalogue. String translation alone is not enough. |
| Developer environment | **Complete** | Terminal, SDK manifest, extensions, dev console; independent of Kiln. | Preserve. |
| Performance | **Partial on Windows** | Idle memory, frame pacing, command time and trace tools; no physical-hardware or Linux benchmark numbers. | Measure boot, login, idle and launches on the live image and physical hardware. |
| Security | **Partial** | Lock authentication fixed; permissions, firewall rules, AppArmor packaging, signed update channel. | Boot-test PAM, firewall, sandbox and Secure Boot status. |
| Release engineering | **Partial** | The 15 Dec 2026 ISO has a SHA-256 sidecar, release notes, boot test report and build manifest in release/aetheros-0.0.1/; dist/ and release/ copies match. No installer, signed artifact or physical qualification. | Installer, signing, physical qualification and install guide. |

## Ordered plan and dependencies

1. **Linux build host.** Start the installed WSL Debian distro (version 2, stopped)
   and confirm trixie plus build tooling in B2. Physical hardware is still needed
   for hardware results.
2. **ISO rebuild and structure check.** The 15 Dec 2026 ISO passed `check-iso.sh`;
   rebuild from the tracked tree and rerun the boot-asset and package checks.
3. **QEMU boot.** Done for the 15 Dec 2026 image: desktop and Welcome wizard appear
   under cage (release/aetheros-0.0.1/BOOT_TEST_REPORT.md). Re-run after B2, test
   the failure path, BIOS boot, shutdown and reboot.
4. **Lock and session on Linux.** QEMU autologin reaches the desktop; verify the
   Linux PAM lock/unlock path on the live image and physical hardware.
5. **Hardware and service integration.** Network, audio, displays, storage,
   store, updates, snapshots and restore on the image.
6. **Arabic localisation.** Add shaping, bidi, RTL layout and the catalogue.
   This is the largest remaining product gap and has no honest shortcut.
7. **Physical hardware pass.** Record exact models and results; keep 0 verified
   until a machine is actually tested.
8. **Release artefacts.** The live ISO has release notes and checksums; add the
   installer, signing, and install and recovery guides from tested artefacts.

## Risks

- WSL Debian is installed but stopped; starting it and checking trixie/tooling is the next step. Physical hardware is external and blocks physical verification.
- The COSMIC build may fail on a missing header or on Debian rustc 1.85.1.
- The shell is a window inside COSMIC, not an embedded panel; desktop
  integration is still partial.
- Arabic shaping cannot be added by translating strings in egui; it needs a
  real shaper and RTL layout pass.
- Any hardware claim without a physical record is marketing, not evidence.

## What was implemented in the 11 December 2026 pass

- Replaced the no-check lock screen with real account authentication.
- Added the Linux PAM profile to the live image.
- Added attempt throttling, password clearing, error text and focus handling.
- Updated input tests so Enter no longer counts as unlock.
- Added three authentication tests. The wrong-password test calls the real
  Windows API and is refused.
- Updated the boot-asset check to require PAM and its package.
- Reconciled the test count from 576 to 579.

## What remains open

- Physical boot is not tested. The QEMU/KVM boot is verified for the 15 Dec 2026
  ISO only (not physical hardware).
- The installer, persistence, LUKS2, Secure Boot and COSMIC session are not
  implemented or not verified.
- Arabic is not implemented.
- The lock screen's Linux PAM path is compiled, not run on the live image.
- The offscreen renderer still returns "render_offscreen not implemented", so
  the new password field could not be captured here.
