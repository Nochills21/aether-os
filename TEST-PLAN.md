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

## Batch 7 performance pass (21 December 2026)

This plan keeps the desktop adaptation: AetherOS has no web pages, browser UI
or hosted preview, so Playwright, axe-core, Lighthouse, linkinator, Hallmark
slop-lint, Convio browser checks and 360–1920 px browser widths are set aside
with that reason. Native journeys are checked with Rust tests, offscreen
captures, the interaction suite and host timings. The new ISO was not booted,
so guest runtime journeys remain open.

### Journeys and edge cases

| Journey | Steps | Edge cases | Correct result | Evidence |
|---|---|---|---|---|
| Core startup | Run `aether-shell --print-state --state <fresh empty state>` | First cold run; warm repeats; empty state file | Exit 0; valid state output; median lower than base `d4ad3ef` | `design/renders/perf/PASS_2026-12-21.md`, `release/perf-2026-12-21/startup-{before,after}.json` |
| Saved desktop startup | Run `--screen desktop --size 1280x800 --borderless --exit-after 50` in isolated state folders | 10 repeats; slow outlier 3.52 s | Exit 0; desktop draws; layout matches baseline | `release/perf-2026-12-21/startup-after.json`, `release/perf-2026-12-21/captures/` |
| Files default pane and browse | Open Files after default-pane load; switch/view rows and tiles | Deferred first load; nested folders; sort folders first then name; offscreen rows skipped; breadcrumb cache invalidated on folder change | First draw loads same entries; filtered list matches case-folded query; no visible layout change | `shell/src/screens/files.rs` unit tests (3), `release/perf-2026-12-21/captures/{before,after}-files.png` |
| Launcher search and list | Open launcher, type search, scroll list | ASCII case fold; Unicode `Éclair`/`éCLAIR`; empty query shows all; offscreen items | Correct matches and order; no duplicate clones; same layout | `shell/src/apps.rs` and `shell/src/screens/launcher.rs` unit tests, `captures/*launcher.png` |
| Settings wallpaper list | Open Settings and change accent/wallpaper view | Empty custom picture list; "Look again"; no per-frame clone | Renders current slice; no crash; same controls | `shell/src/screens/settings.rs`, `captures/*settings.png`, clean-clone gate |
| Monitor startup | Construct MonitorState and draw | One sample replaces ten scans with 350 ms sleeps; history starts at 59 zeros + sample | Same chart shape; startup does not block on extra scans | `shell/src/screens/monitor.rs` unit test |
| Frame pacing | `--bench-frames 600` in four glass modes, paced and unpaced | Glass vs lightweight vs instant; 60 Hz deadline; long-frame tails | No regression against base `d4ad3ef`; record mean/p95/max/jank | `release/perf-2026-12-21/pacing-{before,after}-600.md`, `FRAME_PACING.md` |
| Memory and idle | `--memory-demo` before/after; `measure-shell-idle.ps1` 3 runs each side | Cold, multitasking, idle; window/desktop variation | Memory flat; idle CPU reported as variable, not claimed | `MEMORY.md` row 21, `release/perf-2026-12-21/idle.txt` |
| Host gate regression | `bash tests/run-all.sh` in clean clone; `cargo test --tests --quiet`; `cargo test --lib --quiet` | Windows vs Linux host; AI runtime absent | Shell 760 passed, 0 failed, 1 ignored (25 binaries); lib 241 passed; gate 31 passed, 0 failed, 1 skipped; counts PASS 46/16 | `release/batch7-2026-12-21/build.log`, `release/perf-2026-12-21/shell-tests.log` |
| Image build and content | Clean clone `c4f1400` WSL rustc 1.89.0 `build-iso.sh --no-cosmic --clean`; `check-iso.sh` | `snow 0.10.2` dependency MSRV; unsigned image | Build exit 0; check-iso exit 0 (60 PASS); hashes recorded | `release/batch7-2026-12-21/` |
| Accessibility equivalent | `lint-design.sh`; interaction suite; design proofs | Contrast/scale/type/radius; keyboard interactions; 3 proof sizes | 208 checks, 0 warnings; 518 Linux / 519 Windows interaction assertions; proofs current | clean-clone gate, `design/renders/*.svg` |
| Guest runtime (QEMU/live/install) | Boot `06e2ccdc…` in QEMU/KVM and run first-boot/install journeys | UEFI/BIOS, persistence, PAM, LUKS | **NOT RUN in Batch 7** | Carried open in `docs/LAUNCH_CHECKLIST.md` |

### Regression pass over nearby features

The full shell suite covers Files, launcher, Settings, Monitor, desktop,
windows, notifications, lock screen, taskbar, Calendar, Tasky, Assistant,
Connect and shell state. AI files were not changed. The clean-clone gate adds
boot assets, design lint, lint counts, blueprint truth, layout proofs, clean
export checks, installer/rescue/recovery/store/power/connect/hardware tests,
AI tests, and synthetic desktop interactions. Design-token lint and captures
confirm the Files/launcher/Settings layout stayed intact.

### Commands to re-run

```bash
# Host tests (repo root; shell/)
cargo test --tests --quiet --manifest-path shell/Cargo.toml
cargo test --lib --quiet --manifest-path shell/Cargo.toml
python tests/test_tracked_assets.py
python tests/test_design_renders.py
python tests/test_power.py
python tests/check_counts.py

# Clean-clone build and gates (WSL Debian 13.5, rustc 1.89.0)
RUSTUP_TOOLCHAIN=1.89.0 WORK_DIR=/srv/aether-2026-12-21/work \
  LIVE_WORK=/srv/aether-2026-12-21/live \
  bash scripts/build-iso.sh --no-cosmic --clean
bash scripts/check-iso.sh dist/aetheros-0.0.1-amd64.iso
```
