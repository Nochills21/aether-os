# TEST-PLAN — AetherOS final handoff (Batch B11)

This plan adapts the Convio "thorough testing" checklist to a Linux desktop
image. AetherOS has no web pages, no browser UI and no hosted web preview, so
the browser, Lighthouse, axe-core, responsive-width and linkinator items do not
apply. The equivalent desktop evidence is the Rust shell interaction suite,
design-token lint + contrast proofs, and QEMU/KVM guest runs. Every result is
saved under `release/b2-2026-12-17/`, `release/b10-2026-12-18/`,
`release/b11-2026-12-19/`, `release/secure-boot-2026-12-19/` or
`release/batch6-2026-12-19/`.

## Batch 6 candidate (19 December 2026)

- Candidate image: `dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes,
  SHA-256 `179c912f6c86596af0594995ee87bf0bde8bce19562b06826cc1a8351b1b5fad`,
  built from clean clone commit `56dcb90` with `--no-cosmic`.
- Evidence: `release/batch6-2026-12-19/`; checklist and blockers:
  `docs/LAUNCH_CHECKLIST.md`.
- Executed: UEFI OVMF/GRUB boot 3/0, live first-boot lifecycle + persistence
  + reboot 20/0, check-iso all pass, boot assets 218/0, clean-clone build
  exit 0. Installed disk creation partial; installed wizard/PAM path BLOCKED
  at the installed text login (see checklist). Physical hardware, Secure Boot
  MOK, COSMIC, Calamares GUI, LUKS2/BIOS regression and reproducibility remain
  NOT TESTED / NOT MEASURED.
- Earlier B11 and Secure Boot images below are historical evidence, not the
  Batch 6 image.

## Scope and environments

- Host: Windows 11 host + WSL2 Debian 13.5 (trixie), QEMU 10.0.13 with KVM,
  OVMF 2025.02, rustc/cargo 1.85.1.
- Unsigned baseline candidate: `dist/aetheros-0.0.1-amd64.iso`,
  1,413,529,600 bytes, SHA-256
  `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`
  (unchanged).
- Signed copy: `dist/aetheros-0.0.1-amd64-signed.iso`, 1,428,029,440 bytes,
  SHA-256 `7ffe0f30f958b71b34b033f88c77b1064f48c63bcfd0e80acc56299ba05a4e05`;
  adds AetherOS MOK signatures to GRUB/kernel while keeping the vendor chain,
  plus a detached Ed25519 release signature.
- **Physical hardware and physical Secure Boot are NOT TESTED.** No physical
  boot, install, GPU, Wi-Fi, Bluetooth, audio, suspend, external display,
  battery run, physical UEFI Secure Boot boot or MokManager enrolment exists.

## Journeys and edge cases

| Journey | Steps and edge cases | Correct result | Evidence |
|---|---|---|---|
| Live boot (UEFI) | OVMF boot of the ISO, desktop paint | 1280x800 painted desktop; cage + aether-shell session | `release/b2-2026-12-17/qa/uefi/uefi-desktop.png`; `release/b10-2026-12-18/regression/uefi-desktop.png`; B11 final live smoke |
| Live boot (BIOS) | SeaBIOS boot + install/boot best effort | Installed disk boots under SeaBIOS and accepts login | `release/b10-2026-12-18/regression/qa-results.txt` |
| Session renderer fallback | QEMU `virtio-vga` first attempt llvmpipe segfaults | `aether-session` falls back to `hardware-gles2` / `kms_swrast` and paints the desktop | `design/renders/perf/b10-4gb/serial.log`; `design/renders/perf/LINUX_BASELINE.md` |
| Welcome wizard + lock screen | First-boot wizard, wrong password rejected, new password unlocks | Lock screen rejects wrong password; unlock succeeds | `release/b2-2026-12-17/B2_REPORT.md`; `release/b2-2026-12-17/qa/session/` |
| `nomodeset` failure path | Boot with `nomodeset` | Session fails cleanly, VT2 usable, no restart loop | `release/b2-2026-12-17/qa/failure/failure-result.txt` |
| Text installer (UEFI) | `aether-installer --auto --disk /dev/vda --erase-disk --efi` on a blank disk | Installed disk boots under OVMF without ISO; `alice` login; root locked; live user removed; no NOPASSWD | `release/b10-2026-12-18/regression/qa-results.txt` |
| Installed login to desktop | OVMF boot, agreety login as `alice` | Desktop screendump; cage + aether-shell running | `release/b10-2026-12-18/regression/qa-results.txt`; `design/renders/perf/b10-login/` |
| Cold reboot persistence | File, NetworkManager keyfile, shell setting survive reboot | All survive; rescue GRUB entry remains | `release/b10-2026-12-18/regression/qa-results.txt` |
| Live persistence | Persistent partition overlay boots and saves | File, NM profile, shell setting, Wi-Fi profile survive reboot | `release/b10-2026-12-18/regression/qa-results.txt` |
| LUKS2 install and unlock | `--encrypt --passphrase-file`, passphrase at boot | Root is `/dev/mapper/aether-root`; `/etc/crypttab` present; passwordless sudo refused | `release/b10-2026-12-18/regression/qa-results.txt` |
| Rescue environment | Boot rescue entry, `aether-rescue --summary/--collect` | Rescue service active, no desktop, diagnostics exported; repair branches NOT TESTED | `MISSION_LOG.md` Batch B6; `tests/test_rescue.py` |
| Store APT backend | Probe install/remove `hello`, search, trust metadata, wrong-id refusal | Pass on host and WSL; failure paths scripted, not network-cut in guest | `MISSION_LOG.md` Batch B5; `shell/tests/test_store.rs` |
| Connect service | Unit + loopback pair/transfer, hardening tests, `--version`/`devices` in guest | Tests pass; no real phone/second computer paired | `services/aether-connect/tests/loopback.rs`; `SECURITY-REVIEW.md` |
| Desktop shell and interactions | Keyboard focus, wizard, overlays, four render modes; no colour literals | Host suite passes; live captures current | `tests/test_interactions.py`; `shell/tests/` |
| Accessibility equivalent | Contrast maths, token lint, keyboard-only interaction checks; no browser axe | Host checks pass; physical/AT testing NOT TESTED | `scripts/lint-design.sh`; `tests/test_contrast.py`; `tests/test_interactions.py` |
| Performance (QEMU) | 4 GB and 8 GB profiles, idle RAM/CPU, diskstats, launch times, window cycles | Measured QEMU numbers recorded; idle RAM PARTIAL; window cycles NOT MEASURED | `design/renders/perf/LINUX_BASELINE.md` |
| Security checks | gitleaks with allowlists, osv-scanner, Kiln/Klim exclusion | No open critical/high; advisories explained; exclusion test passes | `SECURITY-REVIEW.md`; `tests/test_no_kiln_klim.py` |
| Final handoff (B11) | Fresh host gate, docs checks, committed-tree audit, fresh QEMU live boot smoke | Gate 30 passed / 0 failed / 0 skipped; docs checks pass; live desktop pass | `release/b11-2026-12-19/final/` |
| Secure Boot chain and signatures | `check-secure-boot.sh` on unsigned baseline and signed copy; Ed25519 release verify; tamper test | Unsigned 8/0 vendor chain; signed 12/0 with AetherOS MOK on GRUB/efi.img/kernels; Ed25519 verify PASS; physical Secure Boot NOT TESTED | `release/secure-boot-2026-12-19/REPORT.md`, `chain-unsigned.txt`, `chain-signed.txt`, `release-verify.txt` |
| QEMU OVMF Secure Boot live boot | OVMF Secure Boot vars with Microsoft + Debian keys; boot unsigned baseline and signed copy | Both reach a 1280x800 painted desktop (94 colours); virtual firmware only, physical Secure Boot NOT TESTED | `release/secure-boot-2026-12-19/qa-signed-results.txt`, `qa-unsigned-results.txt`, `qa-signed-firmware.txt` |

## Web-only items set aside

- Lighthouse mobile scores, Core Web Vitals, axe-core, Playwright on
  Chromium/Firefox/WebKit, responsive 360–1920 px layouts, linkinator and web
  preview deployment: **not applicable**. AetherOS ships as a Linux ISO with a
  native Rust/egui shell and no web pages or web server.
- Desktop accessibility is checked on the host through contrast maths, token
  lint and the synthetic-input interaction suite. Screen-reader, zoom and
  real-hardware accessibility are NOT TESTED.

## Re-run commands

```bash
# Host gate and docs checks (Windows host, repo root)
bash tests/run-all.sh
python scripts/check-roadmap.py
python tests/test_blueprint.py
python tests/check_counts.py
python tests/test_tracked_assets.py
python tests/test_no_kiln_klim.py
bash scripts/check-release-artifacts.sh

# Final QEMU live desktop smoke (WSL Debian 13.5, root)
bash scripts/qa-install.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-b11/qa --only live

# Full installer regression and QEMU performance profiles
bash scripts/qa-install.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-b10/regression
bash scripts/qa-perf.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-b10/perf --settle 120 --window 300

# Secure Boot signing and QEMU OVMF Secure Boot (WSL Debian 13.5, root)
bash scripts/secure-boot-keygen.sh --out /srv/aether-sb-keys
bash scripts/sign-iso.sh --iso dist/aetheros-0.0.1-amd64.iso \
  --keys /srv/aether-sb-keys --out dist/aetheros-0.0.1-amd64-signed.iso \
  --release-key /srv/aether-sb-keys/aetheros-release.key \
  --release-pub /srv/aether-sb-keys/aetheros-release.pub
bash scripts/check-secure-boot.sh dist/aetheros-0.0.1-amd64-signed.iso \
  --mok-cert /srv/aether-sb-keys/aetheros-mok.crt --require-aetheros
bash scripts/sign-release.sh verify dist/aetheros-0.0.1-amd64-signed.iso \
  --pub /srv/aether-sb-keys/aetheros-release.pub
bash scripts/qa-secure-boot.sh dist/aetheros-0.0.1-amd64-signed.iso /srv/aether-sb-qa
```
