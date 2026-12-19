# AetherOS final handoff report — Batch B11

Date: 19 December 2026. Branch: `mission/aether-os-2026-12` (local only; not
pushed). This report closes the B0–B11 engineering plan. B11 changes
documentation, test records and handoff evidence only; **no image or source
code changed after Batch B10**.

## Candidate image

| Item | Value |
|---|---|
| ISO (not committed; `.gitignore` excludes `dist/` and `release/**/*.iso`) | `dist/aetheros-0.0.1-amd64.iso` |
| Size | 1,413,529,600 bytes |
| SHA-256 | `c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f` |
| Sidecar | `release/b10-2026-12-18/aetheros-0.0.1-amd64.iso.sha256`, `SHA256SUMS`; verified `OK` in `release/b10-2026-12-18/build/iso-verification.txt` |
| Kernel | `6.12.117+deb13-amd64`; `vmlinuz` SHA-256 `14159c607ad9762133db41e479dafecde1d6a5fe715a8d65d292a3262e4b6bed`; `initrd` SHA-256 `a0b8906979fd32bdf8b5c238a80369a1841bb6e62ba23abb4b26f6bbd8e4158d` |
| Installed packages | 1093 (`package_entries=1093`, `status_install_ok_installed=1093`) |
| First-party binaries | `aether-shell` `b6ae2b75…`, `aether-connect` `16b8f8ed…` |
| Build | Fresh full live-build from the B9 tree (`scripts/build-iso.sh --no-cosmic --clean`); log `release/b10-2026-12-18/build/build.log`, exit 0 |
| Image inputs vs B9 base `4432d61` | Identical; B10 and B11 add QA scripts, tests, docs and evidence only |

Full build inputs and package sources: `release/b10-2026-12-18/REPRODUCIBILITY.md`
and `BUILD_MANIFEST.md`.

## What the mission delivered

| Batch | Delivered |
|---|---|
| B0–B1 | Git tracking of boot assets, clean-clone tests, host gate repaired, documented counts checked by `tests/check_counts.py` |
| B2 | First clean Linux build and QEMU/KVM verification of UEFI/BIOS boot, Welcome wizard, lock screen and `nomodeset` failure path |
| B3 | `Aether_OS_Master_Build_Blueprint.md` as evidence-based source of truth, with `tests/test_blueprint.py` |
| B4 | Linux integration map, System Health readers and Focus schedule; host and WSL probe |
| B5 | Store APT backend with fixed argv, trust metadata and real install/remove; host and WSL probe |
| B6 | `aether-rescue` offline environment, rescue boot entry, QEMU rescue boot and diagnostics export |
| B7 | Native `aether-connect` service: discovery, Noise IK pairing, resumable send/fetch, capabilities, loopback tests and guest probe |
| B8 | Text installer, Calamares configuration, persistence, optional LUKS2, installed rescue entry, user/root policy; QEMU regression stages |
| B9 | Security review (`SECURITY-REVIEW.md`), Connect hardening, redaction fixture fixes, gitleaks allowlists, osv-scanner triage, Kiln/Klim exclusion test |
| B10 | Fresh full live-build `c9ce2080…`, five-stage install regression on that ISO, QEMU/KVM 4 GB and 8 GB performance baseline, installed-disk login timing, release artefacts and raw evidence |
| B11 | Final handoff: `TEST-PLAN.md`, `TEST-REPORT.md`, this report, final host gate, docs checks, committed-tree audit and fresh QEMU/KVM live desktop smoke |

## Verification status

| Area | Status | Evidence |
|---|---|---|
| Host gate (unit, shell, interaction, AI, store, recovery, rescue, hardware, power, connect, install, lint, counts, syntax, shellcheck, structure, secrets, blueprint) | **VERIFIED on host**: 30 passed, 0 failed, 0 skipped | `release/b11-2026-12-19/final/gate.log` |
| Docs checks (roadmap 23 specs/131 paths, counts 46 claims/16 files, blueprint, tracked assets, excluded names, release artifacts) | **VERIFIED on host** | `release/b11-2026-12-19/final/docs-checks.txt` |
| Fresh ISO build and structure | **VERIFIED in QEMU host**: `check-iso.sh` 47 PASS; 197 boot-asset checks; 195 design-lint checks | `release/b10-2026-12-18/build/build.log`; `release/b10-2026-12-18/regression/check-iso.log`; `release/b11-2026-12-19/final/check-iso.log` |
| Final QEMU/KVM live desktop boot | **VERIFIED in QEMU only**: UEFI boot paints desktop (1280x800, 94 colours, dark 0.78); exit 0 | `release/b11-2026-12-19/final/qa-live.log`, `qa-live-results.txt`, `qa-live-desktop.png` |
| UEFI/BIOS boot, wizard, lock screen, `nomodeset` failure path (B2) | **VERIFIED in QEMU only** | `release/b2-2026-12-17/B2_REPORT.md`; `release/b2-2026-12-17/qa/` |
| Installer, installed boot, installed desktop login, cold-reboot persistence, live persistence, LUKS2, BIOS best effort, rescue entry | **VERIFIED in QEMU only** on the fresh ISO (35 PASS, 0 FAIL across five stages) | `release/b10-2026-12-18/regression/qa-results.txt`; `scripts/qa-install.sh` |
| Performance (4 GB / 8 GB QEMU/KVM) | **MEASURED in QEMU only**: boot to desktop 46.00 s / 46.51 s; idle CPU 1.81 % / 1.93 % PASS; idle RAM 577 MB / 603 MB **PARTIAL**; disk 82 KiB read, 0 written; command launch 8–18 ms; installed login 12.50 s from password Enter | `design/renders/perf/LINUX_BASELINE.md`; `design/renders/perf/b10-4gb/`, `b10-8gb/`, `b10-login/` |
| Window cycles and GUI window launch | **NOT MEASURED**: `bench/window-cycles.sh` exits 2 `cosmic-term not found`; no GUI input harness for shell views | `design/renders/perf/b10-4gb/window-cycles.txt`; `design/renders/perf/b10-8gb/window-cycles.txt` |
| Store, Recovery, Hardware, Power, Connect, Organization, Builder, AI, Security shell engines | **HOST-VERIFIED** (self-tests in gate); Linux service actions mainly WSL-probed, QEMU-guest TARGET-UNVERIFIED | `release/b11-2026-12-19/final/gate.log`; `MISSION_LOG.md` B4/B5/B7/B9 |
| Aether Rescue repair branches | **TARGET-UNVERIFIED** (rescue boot and diagnostics verified in QEMU) | `MISSION_LOG.md` Batch B6 |
| Security review | **HOST-VERIFIED + WSL scan**: no open critical/high finding; medium `snow` advisory mitigated until newer rustc | `SECURITY-REVIEW.md` |
| Physical hardware and physical performance | **NOT TESTED** (0 verified hardware matrix rows) | `docs/HARDWARE_TEST_MATRIX.md`; `release/b10-2026-12-18/HARDWARE_SUPPORT.md` |
| Secure Boot and signed artifact | **NOT STARTED / NOT TESTED**: image is unsigned | `SECURITY-REVIEW.md`; `docs/RELEASE_v0.0.1.md` |
| Bit-for-bit reproducibility | **NOT MEASURED** (one build only) | `release/b10-2026-12-18/REPRODUCIBILITY.md` |

### QEMU/KVM baseline numbers at a glance

| Metric | 4 GB profile | 8 GB profile |
|---|---|---|
| Boot to serial login | 29.49 s | 30.16 s |
| Boot to painted desktop | 46.00 s | 46.51 s |
| `systemd-analyze` total | 25.156 s | 25.513 s |
| Idle RAM (5 min) | 577 MB **PARTIAL** | 603 MB **PARTIAL** |
| Idle CPU (300 s) | 1.81 % **PASS** | 1.93 % **PASS** |
| Disk read / written in idle window | 82 KiB / 0 | 82 KiB / 0 |
| Shell / Connect launch | 10–16 ms / 8–18 ms | 10–15 ms / 8–9 ms |

Installed-disk login (OVMF, user `alice`): boot `systemd-analyze` 35.587 s;
password Enter → first desktop frame 12.50 s (2 s poll); username Enter →
desktop 18.67 s. All numbers come from saved files under
`design/renders/perf/`. Under QEMU `virtio-vga`, the first llvmpipe session
attempt segfaults in `libgallium` and `aether-session` falls back to
`hardware-gles2` / `kms_swrast`, which paints the desktop; see
`design/renders/perf/b10-4gb/serial.log`.

## Final B11 verification

- Host gate: **30 passed, 0 failed, 0 skipped** (`final/gate.log`).
- Docs checks: roadmap PASS (23 specifications, 131 paths); counts PASS
  (46 claims over 16 files); blueprint 6 tests OK; tracked assets OK;
  excluded-name check OK; release-artifact check PASS (`final/docs-checks.txt`).
- Final QEMU/KVM live boot smoke on `dist/aetheros-0.0.1-amd64.iso`: exit 0,
  `check-iso.sh` all checks passed, UEFI live desktop screendump passed
  (`final/qa-live.log`, `final/qa-live-results.txt`,
  `final/qa-live-desktop.png`).
- ISO SHA-256 and sidecar match the B10 values; committed-tree audit in
  `final/evidence-verify.txt`.
- Test plan and report: `TEST-PLAN.md`, `TEST-REPORT.md`.
- Working tree clean except pre-existing untracked `tmp/`; no symlinks, build
  outputs, ISOs or temp files are tracked in git.

## How to build, install and test

```bash
# Build the ISO (WSL Debian 13.5 trixie, as root, repo root)
WORK_DIR=/srv/aether-build/work LIVE_WORK=/srv/aether-build/live \
  bash scripts/build-iso.sh --no-cosmic --clean
bash scripts/check-iso.sh dist/aetheros-0.0.1-amd64.iso
sha256sum -c dist/aetheros-0.0.1-amd64.iso.sha256

# Host gate and docs checks (Windows host, repo root)
bash tests/run-all.sh
python scripts/check-roadmap.py
python tests/test_blueprint.py
python tests/check_counts.py
python tests/test_tracked_assets.py
python tests/test_no_kiln_klim.py
bash scripts/check-release-artifacts.sh

# Installer regression and performance (WSL Debian 13.5, root)
bash scripts/qa-install.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-qa/install
bash scripts/qa-perf.sh dist/aetheros-0.0.1-amd64.iso /srv/aether-perf \
  --settle 120 --window 300
python3 scripts/qa_perf_driver.py login /srv/aether-qa/install/disk-uefi.qcow2 \
  /srv/aether-perf --label login
```

Install and recovery steps (USB write, live boot, `aether-installer`, rescue
entry): `release/b10-2026-12-18/INSTALL_AND_RECOVERY_GUIDE.md` and
`docs/INSTALL.md`. Useful commands in the live session: `aether-shell --help`,
`aether-connect --version`, `sudo aether-installer --help`,
`aether-rescue --help`.

## Remaining blockers (handoff)

1. **Physical hardware** — G1/G7/G8/G2: no physical boot, install, GPU, Wi-Fi,
   Bluetooth, audio, suspend, external display, battery or thermal test.
   Follow `docs/RUNBOOK_BUILD_HOST.md` and `docs/HARDWARE_TEST_MATRIX.md`.
2. **Secure Boot and signing** — G5/G9: no release key or signed image; signing
   host/service and repository signing are not implemented.
3. **COSMIC session** — G2: image is `--no-cosmic`; Aether shell runs under
   cage; window-cycle benchmark needs COSMIC or a shell input harness.
4. **Linux service enforcement** — G3/G10/OR: AppArmor enforcement, firewall
   printing toggle, AI daemon/systemd/AF_UNIX socket, Store APT inside the QEMU
   guest, real managed-device policy and telemetry, recovery repair branches.
5. **Management/deployment** — G4/G5/G6: HTTPS management transport, IdP
   sign-in, deployment service, PXE/USB deployment, package builds.
6. **Performance limits** — idle RAM PARTIAL (577/603 MB vs 550 MB target,
   under 1024 MB gate); window cycles, GUI launch latency, frame pacing/GPU,
   long-run idle drift not measured; first llvmpipe attempt segfaults in QEMU.
7. **Calamares GUI/LUKS click-through** and **Connect real-device pairing**
   remain TARGET-UNVERIFIED.
8. **Advisories** — `snow` 0.10.0 (RUSTSEC-2026-0626) and dependency notices
   await rustc ≥ 1.87; unmaintained-crate notices tracked in
   `SECURITY-REVIEW.md`.
9. **Reproducibility** — one build only; bit-for-bit reproducibility not
   claimed.

**Release 1 is not qualified.** The candidate is a testable QEMU-verified
image with saved evidence; physical validation and signing are still required
before release.

## Evidence index

- `release/b11-2026-12-19/final/` — B11 gate log, docs-checks output, QEMU live
  smoke results/check-iso log/screenshot and committed-tree evidence audit.
- `release/b10-2026-12-18/B10_REPORT.md` — fresh build, QEMU performance,
  installed login, five-stage regression, release artefacts.
- `design/renders/perf/LINUX_BASELINE.md` — full QEMU/KVM baseline and method.
- `design/renders/perf/b10-4gb/`, `b10-8gb/`, `b10-login/` — raw profiles,
  serial logs, screenshots and login timing.
- `release/b2-2026-12-17/B2_REPORT.md` — boot, wizard, lock, failure path.
- `release/b10-2026-12-18/INSTALL_AND_RECOVERY_GUIDE.md` — install/recovery.
- `release/b10-2026-12-18/REPRODUCIBILITY.md` — build inputs and commands.
- `SECURITY-REVIEW.md` — security review and advisory owners.
- `Aether_OS_Master_Build_Blueprint.md` — source of truth and status matrix.
- `docs/IMPLEMENTATION_ROADMAP.md`, `MISSION_LOG.md` — spec tracker and full
  chronological record.
- `TEST-PLAN.md`, `TEST-REPORT.md` — test plan and final test report.
