# AetherOS v0.1 implementation matrix

Reconciled 18 December 2026 against the working tree, not a plan from memory,
after Batch B9. Evidence commands are the same ones `tests/run-all.sh` runs. No
item is marked verified unless its result was observed. QEMU/KVM results are
recorded separately from physical hardware; no physical machine has been booted.
B2 evidence is in `release/b2-2026-12-17/B2_REPORT.md`. B3 adds the root
`Aether_OS_Master_Build_Blueprint.md` as the evidence-based source of truth,
checked by `tests/test_blueprint.py` inside the host gate. B4 adds
`docs/LINUX_INTEGRATION.md`, the integration map and health readers, and
`tests/test_linux_integration.py` inside the host gate. B5 wired the Store to
real APT. B6 adds `/usr/bin/aether-rescue`, `aether-rescue.service`, the greetd
rescue drop-in, GRUB and syslinux rescue entries, `tests/test_rescue.py` and
QEMU rescue-boot evidence in `MISSION_LOG.md`. B7 adds the native
`aether-connect` crate (`services/aether-connect/`), its unit and two-process
loopback tests, build/ISO/CI wiring and the Connect threat-model section. B8
adds the text installer `aether-installer`, the Calamares 3.3.14 configuration,
live persistence (`0400-aether-persistence.hook.binary`), optional LUKS2 root
encryption, the installed GRUB rescue entry, `docs/INSTALL.md`,
`tests/test_install.py` and the QEMU install/persistence/LUKS2 driver
`scripts/qa-install.sh` / `scripts/qa_install_driver.py`. B9 records the
security review in `SECURITY-REVIEW.md` (no open critical/high finding;
Connect discovery/pairing/transfer hardening;
`tests/test_no_kiln_klim.py` in the gate).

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
| Debian base and ISO | **Partial** | Two 17 Dec 2026 QEMU/KVM builds on WSL Debian 13.5 trixie: clean-clone ISO `3718379b…` (1,374,388,224 bytes) and post-fix ISO `8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c` (1,375,731,712 bytes); both passed `check-iso.sh` and the full gate (25 passed, 0 failed, 1 skipped); final shell SHA-256 matched cargo. The 15 Dec 2026 ISO `fcb04757…` is preserved unchanged. B8 repacked the B2/B7 image with the installer, Calamares, persistence, LUKS2 and shell changes: ISO `c6376d7f57f04cb447de84643adbc0a3af394700fff585fcb3c20b74ac5aba36` (1,495,924,736 bytes), `check-iso.sh` 47 passed, 0 failed. No fresh full live-build, Secure Boot or physical boot. Evidence: `release/b2-2026-12-17/B2_REPORT.md`, `docs/RELEASE_v0.0.1.md`, `release/aetheros-0.0.1/BOOT_TEST_REPORT.md`, `MISSION_LOG.md` Batch B8. | Physical boot tests, a fresh full live-build and physical Secure Boot/MOK enrolment; QEMU OVMF Secure Boot signed-copy follow-up passed (19 Dec 2026). |
| Installability (installer, persistence, LUKS2) | **Partial** | B8 QEMU/KVM on the repacked ISO `c6376d7f…`: UEFI install booted the installed disk under OVMF without the ISO, logged in as `alice` (root locked, no passwordless sudo, live user removed, hostname `aether`, fstab `/` and `/boot/efi`, `BOOTX64.EFI` present, rescue entry in `/boot/grub/grub.cfg`), started greetd/agreety and the cage + aether-shell desktop, passed `apt-get update`, and kept a user file across a cold reboot; best-effort BIOS install booted under SeaBIOS and accepted login; live persistence kept a saved file, NetworkManager profile and shell setting across a reboot; LUKS2 install booted with the passphrase and mapped `/dev/mapper/aether-root`; the live ISO reached the desktop under OVMF. `tests/test_install.py` 11 tests OK; installer self-test 15 passed. Evidence: `MISSION_LOG.md` Batch B8, `docs/INSTALL.md`. | Calamares graphical flow and its LUKS flow TARGET-UNVERIFIED; ISO is a repack, not a fresh full live-build; physical installs, Secure Boot and real hardware NOT TESTED. |
| Boot and display | **Partial** | B2 QEMU/KVM boot of the 17 Dec 2026 ISO `8b9d117b…` reached the Aether desktop with the Welcome wizard under both UEFI (OVMF) and BIOS, and the session guest log names `cage` + `aether-shell` on bochs-drm `0x1234` with llvmpipe. The `nomodeset` failure path wrote session/doctor logs, moved to VT2 (`active=tty2`, `fg=2`), kept one session start and accepted `tty` input. B8 QEMU/KVM: the installed disk booted under OVMF to the greetd/agreety login, started cage + aether-shell after login and rendered the desktop (screendump); the BIOS-installed disk booted under SeaBIOS to a login prompt; the live ISO reached the desktop under OVMF (screendump). No physical machine has been booted. Evidence: `release/b2-2026-12-17/B2_REPORT.md`, `MISSION_LOG.md` Batch B8. The 12 Dec VMware EFI evidence had incomplete keyboard/disk checks (docs/VMWARE_TEST_v0.0.1.md). | Physical boot, real GPU/firmware matrix and physical failure-path tests. |
| Native shell | **Complete on Windows; runs in QEMU** | 608 shell tests, 24 binaries; 394 interaction assertions on Linux (395 on Windows). The 17 Dec 2026 B2 QEMU session log shows `aether-shell 0.1.0 … size=1280x800` under `cage`; the wizard, lock screen and VT2 recovery console accepted QMP keyboard/pointer input. Evidence: release/b2-2026-12-17/B2_REPORT.md. | Preserve. Physical-hardware runtime is unverified. |
| Design system | **Complete** | 195 design-lint checks; tokens drive every surface; light/dark, contrast, scale, motion. | Preserve. |
| Desktop, dock, panel, workspaces | **Complete on Windows; renders in QEMU** | Interaction suite covers windows, snapping, tiling, workspaces, dock, palette, lock screen, menus. B2 QEMU UEFI and BIOS screenshots show the desktop with the Welcome wizard; the wizard advanced to the account step, and the lock screen rejected/cleared a wrong password and unlocked. Evidence: release/b2-2026-12-17/B2_REPORT.md. | Test remaining interactions on the live image and physical hardware. |
| Universal search | **Partial** | Indexes apps, settings pages, shell actions, workspaces, recent activity, terminal commands and files. File walk is depth 2, 240 entries, and starts with the design folder plus Desktop/Documents/Downloads. | Deepen and permission-test the file index on Linux; add removable volumes. |
| Lock screen and login | **Broken → fixed** | Before: Enter or Escape unlocked with no check. Now: real Windows `LogonUserW` or Linux PAM `aether-shell`; empty password refused; five failures start a 30-second cooldown; Escape only clears. B2 QEMU session verified the Linux PAM path on the live ISO: wizard set a new password (shadow hash changed), wrong password showed "The password did not match this account." with `auth: pam_authenticate failed` in `/run/aether-session.log`, and the new password unlocked the desktop. Evidence: release/b2-2026-12-17/B2_REPORT.md. | Physical hardware remains untested. |
| Control Center | **Partial** | Appearance, night light, motion, glass, contrast, volume, brightness, network and display controls exist. B4 adds the System services block and Settings → System with all 15 areas; a control whose tool is missing is disabled with a reason (`shell/src/integration.rs`, `docs/LINUX_INTEGRATION.md`). Real Linux services on the target image are still TARGET-UNVERIFIED; the QEMU guest probe was not run in B4. | Verify each control on the rebuilt ISO; keep unsupported hardware NOT TESTED. |
| System Health and Focus | **Partial** | B4 adds real readers for load, GPU driver, temperatures, battery, network state, failed units, recent errors, boot time and SMART, gated on the surface being open (`shell/src/health.rs`, `tests/fixtures/linux/`). Focus applies to the real notification store, shell volume and Linux `pactl`, theme, desktop and shortcuts; the optional schedule is off by default and writes one local user timer (`shell/src/focus.rs`). Host tests and the WSL Linux probe pass; QEMU guest probe not run. | Run the probe on the rebuilt ISO; physical sensors and audio stay NOT TESTED. |
| Hardware manager | **Partial** | 24 compatibility rows; fwupd detection and confirmation; 0 physically verified; report export works. | Physical test matrix; no row may say VERIFIED without a record. |
| Store | **Partial** | B5: APT backend with fixed argv, `pkexec` authentication, `apt-cache policy/show/search` parsing, origin repository and signature state, lock/offline/auth/not-found messages, wrong-id refusal, 121 self-test checks and 8 parser tests; WSL Debian 13.5 `--store-probe` installed and removed `hello` through real APT. QEMU guest and physical hardware NOT TESTED. Flatpak stays optional. | Run the Store on the booted ISO; QEMU guest probe not run. |
| Connect service | **Partial** | B7: native `aether-connect` crate in `services/aether-connect/` with local-link discovery, Noise IK pairing through `snow` (six-digit handshake code), streamed send/fetch with resume, cancel and SHA-256 verification, capability state and revoke; 24 unit tests (B9 adds three) and a two-process loopback test pass on the Windows host and WSL Debian 13.5 (rustc 1.85.1). A repacked B6 image carrying the WSL-built binary passed `scripts/check-iso.sh` (35 checks, including three connect checks) and a QEMU/KVM guest ran `aether-connect --version` (printed `aether-connect 1.0`) and `devices` (exit 0, no devices) as user aether. B9 hardens discovery (beacon source filter), pairing (120 s expiry, 32-entry cap, 250 ms wrong-code delay) and receive files (`O_NOFOLLOW`), tests pass on host and WSL, and the review is in `SECURITY-REVIEW.md` (no open critical/high). A fresh full live-build and clicking the Connect window in the guest were not run; real second device NOT TESTED. Evidence: `services/aether-connect/tests/loopback.rs`, `tests/test_connect.py`, `MISSION_LOG.md` Batch B7/B9. | Run a fresh full live-build carrying the B9 changes and repeat the guest probe; test with a second device when available; `snow` 0.10.0 medium advisory awaits a rustc ≥ 1.87 build host. |
| Updates and recovery | **Partial** | Signed local update channel, staging, backup, refusal paths; snapshots/restic engines and recovery UI. B6 adds the AetherOS Rescue menu, systemd unit, greetd drop-in and GRUB/syslinux boot entries; a repacked ISO booted in QEMU to the rescue unit with no desktop session, ran `--summary` and exported 12 log files (`build/live/config/includes.chroot/usr/bin/aether-rescue`, `tests/test_rescue.py`). B8 adds the `AetherOS Rescue (no desktop)` entry to the installed GRUB menu (present in `/boot/grub/grub.cfg` before and after a cold reboot; the installed rescue unit is gated on `aether.rescue=1` and greetd is skipped by its drop-in). Repair branches are TARGET-UNVERIFIED; snapshots and A/B rollback are PLANNED. | Test repair branches on the installed QEMU disk; prove restore, not only backup; no physical hardware tested. |
| Essential applications | **Complete on Windows** | Files, Terminal, Settings, image viewer, capture, archive, monitor, calculator, calendar, documents, store and Zen-Lite surfaces exist. Browser engine remains partial. | Preserve; Linux file and portal integration tests. |
| Browser | **Partial** | Zen-Lite policy and control layer; no sandboxed web engine. | Choose and sandbox the engine. |
| Accessibility | **Partial** | Text scale, contrast, motion, focus, larger targets, a11y tree and accesskit bridge; 371 input assertions. | Screen-reader pass on Linux. |
| English and Arabic | **Missing** | No locale catalogue, no RTL layout, no Arabic shaping or bundled Arabic font. | Add a shaping engine, bidi layout, RTL mirroring, Arabic font and complete catalogue. String translation alone is not enough. |
| Developer environment | **Complete** | Terminal, SDK manifest, extensions, dev console; independent of Kiln. | Preserve. |
| Performance | **Partial on Windows** | Idle memory, frame pacing, command time and trace tools; no physical-hardware or Linux benchmark numbers. B2 QEMU runs are functional checks, not benchmarks. | Measure boot, login, idle and launches on the live image and physical hardware. |
| Security | **Partial** | Lock authentication fixed; Linux PAM lock/unlock exercised in B2 QEMU; installer/secret/privilege controls reviewed in B9 (`SECURITY-REVIEW.md`): no passwordless sudo on the installed system, secrets on stdin, signed APT metadata, default-deny nftables enabled, no telemetry; gitleaks clean, osv-scanner findings fixed or explained, no open critical/high. | Test AppArmor enforcement, the firewall printing toggle and physical Secure Boot/MOK enrolment; QEMU OVMF Secure Boot signed-copy follow-up passed (19 Dec 2026); physical PAM remains untested; `snow` 0.10.0 medium advisory awaits a newer build toolchain. |
| Master blueprint and documentation truth | **Complete on this host** | `Aether_OS_Master_Build_Blueprint.md` at the root; `tests/test_blueprint.py` (6 tests) in `tests/run-all.sh`; roadmap check (23 specifications, 131 paths); documented-count check (46 claims over 16 files). The blueprint keeps hardware rows NOT TESTED and planned work labelled PLANNED/BLOCKED. | Update the blueprint and re-run its test in every later batch; keep physical rows NOT TESTED until a recorded physical run. |
| Release engineering | **Partial** | The 15 Dec 2026 ISO has a SHA-256 sidecar, release notes, boot test report and build manifest in release/aetheros-0.0.1/; dist/ and release/ copies match and are preserved. Batch B2 adds `release/b2-2026-12-17/` with host/build logs, ISO hash `8b9d117b…`, QEMU UEFI/BIOS/session/failure evidence and `B2_REPORT.md`. B8 adds the repacked installable ISO `c6376d7f…` (1,495,924,736 bytes), `docs/INSTALL.md` and QEMU install/persistence/LUKS2 evidence in `MISSION_LOG.md`. B9 adds `SECURITY-REVIEW.md` (no open critical/high) and the Kiln/Klim exclusion test; B11 adds the handoff report; the Secure Boot follow-up (19 Dec 2026) adds a signed ISO copy with local MOK + Ed25519 release signatures and QEMU OVMF Secure Boot evidence. No fresh full live-build carrying a signature, production key custody or physical qualification. | Fresh full live-build with signing in the build, production signing custody, physical qualification and Calamares GUI verification. |

## Ordered plan and dependencies

1. **Linux build host.** Done in B2: WSL Debian 13.5 trixie active with QEMU
   10.0.13/KVM, live-build and Rust toolchain; bootstrap 22 passed, 0 failed.
   Physical hardware is still needed for hardware results.
2. **ISO rebuild and structure check.** Done in B2: clean-clone ISO `3718379b…`
   and post-fix ISO `8b9d117b…` passed `check-iso.sh`; full gate 25 passed, 0
   failed, 1 skipped; 15 Dec ISO preserved. The final ISO was an incremental
   rebuild over the clean-clone build after the failure-path fix.
3. **QEMU boot and failure path.** Done in B2 on `8b9d117b…`: UEFI and BIOS
   boot reached the desktop and Welcome wizard; session guest checks show
   greetd → aether-session → cage + aether-shell and `systemctl --failed` clean;
   `nomodeset` wrote session/doctor logs, moved to VT2 and stayed at one session
   start with usable VT2 input. Shutdown/reboot and physical hardware remain
   untested.
4. **Lock and session on Linux.** Done in B2 QEMU: Welcome wizard account step,
   wrong-password rejection with PAM failure, and new-password unlock on the
   live ISO. Physical hardware remains untested.
5. **Hardware and service integration.** Network, audio, displays, storage,
   store, updates, snapshots and restore on the image.
6. **Arabic localisation.** Add shaping, bidi, RTL layout and the catalogue.
   This is the largest remaining product gap and has no honest shortcut.
7. **Physical hardware pass.** Record exact models and results; keep 0 verified
   until a machine is actually tested.
8. **Release artefacts.** The live ISO has release notes and checksums; add the
   installer, signing, and install and recovery guides from tested artefacts.

## Risks

- WSL Debian 13.5 trixie is active and B2 QEMU evidence is recorded; physical hardware is external and still blocks physical verification.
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

- Physical boot is not tested. QEMU/KVM boots are verified for the 17 Dec 2026
  ISO `8b9d117b…` only (not physical hardware).
- The text installer, live persistence and LUKS2 boot are verified in QEMU/KVM
  on a repacked ISO only; the Calamares graphical flow, Calamares LUKS flow,
  a fresh full live-build, Secure Boot and COSMIC session are not verified.
- Physical installs and physical boot are not tested.
- Arabic is not implemented.
- The lock screen's Linux PAM path was exercised in B2 QEMU (wrong password
  rejected, new password unlocked); physical hardware remains untested.
- Shutdown/reboot, Wi-Fi/audio/hardware devices, and physical failure-path
  behaviour remain untested.
- The offscreen renderer still returns "render_offscreen not implemented".
