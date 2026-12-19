# TEST-REPORT — AetherOS final handoff (Batch B11)

Date: 19 December 2026. Branch: `mission/aether-os-2026-12`.
Test plan: `TEST-PLAN.md`.

## Batch 6 fresh-image verification (19 December 2026)

Candidate image: `dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes,
SHA-256 `179c912f6c86596af0594995ee87bf0bde8bce19562b06826cc1a8351b1b5fad`.
Built from a clean clone at commit `56dcb90`; the later QA-script and docs
commits do not change image inputs. Checklist: `docs/LAUNCH_CHECKLIST.md`.
Raw outputs: `release/batch6-2026-12-19/`.

| Check | Result | Raw output |
|---|---|---|
| Clean-clone ISO build (`--no-cosmic`) | exit 0; gate 31 passed, 0 failed, 1 skipped; boot assets 218 passed; `check-iso` all checks passed | `build-summary.txt`, `clean-clone-gate.log`, `check-iso.log`, `boot-assets.log` |
| UEFI OVMF/GRUB real ISO boot + branding screenshots | **3 passed, 0 failed**: AetherOS boot menu at 800x600, desktop with Welcome wizard at 1280x800, VT2 console | `uefi/` |
| Live first-boot lifecycle + persistence + reboot | **20 passed, 0 failed**: locked account before wizard; wizard completes; yescrypt hash; saved state; wizard stays closed after cold reboot | `live/` |
| Installed disk creation (UEFI, text installer) | **PARTIAL**: installer and disk boot passed 14 checks through `greetd is active`; wrapper stopped during desktop login with no exit code | `installed-attempt1/qa-install.log`, `installed-attempt2/qa-install-results.txt` |
| Installed wizard / PAM path | **BLOCKED**: installed text login captured, QMP keys did not register in two input configurations; no desktop/wizard | `installed-attempt1/`, `installed-attempt2/` |
| Focused unit tests | 30 OK (`test_install`, `test_rescue`, `test_blueprint`) | local run |

Open blockers: installed wizard/PAM verification blocked; `snow 0.10.0`
RUSTSEC-2026-0626 open medium with rustc 1.85.1; physical hardware, Secure
Boot/MOK, COSMIC, Calamares GUI, LUKS2/BIOS regression, reproducibility and
Connect two-device pairing untested. VT2 still shows the kernel's Debian
packager suffix. See `docs/LAUNCH_CHECKLIST.md` for the full named blocker list
and exact blocker evidence (`blockers-evidence.txt`).

## Earlier B11 candidate (historical)

Candidate image:
`dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes, SHA-256
`c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`
(unchanged since Batch B10; B11 changes docs and evidence only). The Secure
Boot signing follow-up (19 December 2026) leaves that unsigned baseline
unchanged and adds the signed copy `dist/aetheros-0.0.1-amd64-signed.iso`,
1,428,029,440 bytes, SHA-256
`7ffe0f30f958b71b34b033f88c77b1064f48c63bcfd0e80acc56299ba05a4e05`.

## Final B11 run (raw outputs in `release/b11-2026-12-19/final/`)

| Check | Result | Raw output |
|---|---|---|
| Windows host gate `bash tests/run-all.sh` | **30 passed, 0 failed, 0 skipped** | `final/gate.log` |
| `python scripts/check-roadmap.py` | PASS (23 specifications, 131 paths) | `final/docs-checks.txt` |
| `python tests/test_blueprint.py` | 6 tests OK | `final/docs-checks.txt` |
| `python tests/test_no_kiln_klim.py` | ok, no excluded name outside docs | `final/docs-checks.txt` |
| `python tests/test_tracked_assets.py` | 6 tests OK | `final/docs-checks.txt` |
| `python tests/check_counts.py` | PASS (46 claims over 16 files) | `final/docs-checks.txt` |
| `bash scripts/check-release-artifacts.sh` | PASS (release set carries shell only) | `final/docs-checks.txt` |
| `scripts/check-iso.sh` on candidate ISO | 47 PASS, all checks passed | `final/check-iso.log` |
| Final QEMU/KVM UEFI live desktop smoke (`qa-install.sh --only live`) | exit 0, `qa-install: OK`; `PASS live: UEFI ISO boot reaches a live desktop (screendump)` — 1280x800, 94 colours, dark 0.78 | `final/qa-live.log`, `final/qa-live-results.txt`, `final/qa-live-desktop.png` |

## Secure Boot signing follow-up (19 December 2026)

Raw outputs are in `release/secure-boot-2026-12-19/`.

| Check | Result | Raw output |
|---|---|---|
| `python tests/test_secure_boot.py` | 5 tests OK | `release/secure-boot-2026-12-19/docs-checks.txt` |
| `bash tests/run-all.sh` | **31 passed, 0 failed, 1 skipped** (2 AI symlink tests skipped on Windows) | `release/secure-boot-2026-12-19/gate.txt` |
| `python scripts/check-roadmap.py` | PASS (23 specifications, 131 paths) | `release/secure-boot-2026-12-19/docs-checks.txt` |
| `python tests/test_blueprint.py` | 6 tests OK | `release/secure-boot-2026-12-19/docs-checks.txt` |
| `python tests/check_counts.py` | PASS (46 claims over 16 files) | `release/secure-boot-2026-12-19/docs-checks.txt` |
| Unsigned baseline `scripts/check-secure-boot.sh` | PASS, 8/0; vendor chain only, no AetherOS MOK signature | `release/secure-boot-2026-12-19/chain-unsigned.txt` |
| Signed copy `scripts/check-secure-boot.sh --mok-cert ... --require-aetheros` | PASS, 12/0 | `release/secure-boot-2026-12-19/chain-signed.txt` |
| Signed copy `scripts/check-iso.sh` | PASS, 47 checks | `release/secure-boot-2026-12-19/sign-iso.txt` |
| `scripts/sign-release.sh verify` | PASS | `release/secure-boot-2026-12-19/release-verify.txt` |
| QEMU/KVM OVMF Secure Boot live desktop — unsigned baseline | PASS, 1280x800, 94 colours, dark=0.78 | `release/secure-boot-2026-12-19/qa-unsigned-results.txt`, `qa-unsigned-desktop.png` |
| QEMU/KVM OVMF Secure Boot live desktop — signed copy | PASS, 1280x800, 94 colours, dark=0.77 | `release/secure-boot-2026-12-19/qa-signed-results.txt`, `qa-signed-desktop.png` |

**Limits:** the unsigned baseline stays unsigned. Physical Secure Boot, physical
firmware, MOK enrolment via MokManager, installed-system Secure Boot and
physical hardware are NOT TESTED. The keys are local test keys, not production
key custody. No production signing service was tested.

## Earlier saved evidence for every journey

| Area | Result | Evidence |
|---|---|---|
| Host suite totals | Shell tests 608 across 24 binaries, 0 failed; design lint 195 checks, 0 warnings; 393 synthetic-input assertions; 248 live captures; boot assets 197 passed; 143 AI tests pass on Windows | `release/b11-2026-12-19/final/gate.log`; `release/b11-2026-12-19/final/docs-checks.txt` |
| B2 UEFI/BIOS boot, wizard, lock screen, `nomodeset` failure | PASS in QEMU/KVM | `release/b2-2026-12-17/B2_REPORT.md`; `release/b2-2026-12-17/qa/` |
| B5 Store APT backend | PASS on host and WSL probe; failure paths scripted; QEMU guest probe not run | `MISSION_LOG.md` Batch B5 |
| B6 Rescue | QEMU rescue boot + diagnostics PASS; repair branches NOT TESTED | `MISSION_LOG.md` Batch B6; `tests/test_rescue.py` |
| B7/B9 Connect | Crate tests, loopback pair/transfer and hardening pass on host/WSL; QEMU guest `--version`/`devices` passed on repacked image; real second device NOT TESTED | `services/aether-connect/tests/loopback.rs`; `SECURITY-REVIEW.md` |
| B8/B10 installer, persistence, LUKS2, BIOS, installed desktop | All five stages PASS on the fresh B10 ISO: 35 PASS, 0 FAIL (`uefi`, `persistence`, `encrypted`, `bios`, `live`) | `release/b10-2026-12-18/regression/qa-results.txt` |
| B10 performance, 4 GB / 8 GB QEMU/KVM | Boot to desktop 46.00 s / 46.51 s; idle RAM 577 MB / 603 MB (**PARTIAL** vs 550 MB target, under 1024 MB gate); idle CPU 1.81 % / 1.93 % (**PASS**); disk 82 KiB read / 0 written; launch 8–18 ms; window cycles exit 2 `cosmic-term not found` → **NOT MEASURED** | `design/renders/perf/LINUX_BASELINE.md`; `design/renders/perf/b10-4gb/`, `b10-8gb/` |
| B10 installed-disk login | Boot `systemd-analyze` 35.587 s; password Enter → desktop 12.50 s; username Enter → desktop 18.67 s | `design/renders/perf/b10-login/` |
| B9 security review | `gitleaks` clean with allowlists; `osv-scanner` advisories explained; no open critical/high | `SECURITY-REVIEW.md` |
| Secure Boot signing (19 Dec 2026) | Vendor chain + signed copy (AetherOS MOK on GRUB/kernel/`efi.img` + Ed25519 release signature); QEMU OVMF Secure Boot live desktop PASS on both; physical Secure Boot NOT TESTED | `release/secure-boot-2026-12-19/REPORT.md` |

## Failures fixed during the mission

- Boot assets untracked / gitignore faults and the host gate count drift: fixed in B0–B1.
- Installer initrd stale-copy panic and QEMU perf driver serial-socket stall: fixed in B10.
- Root-host `tests/test_store.py` polkit expectation: fixed in B10.
- B10 audit corrections: package count 1093 (not 1087), missing raw evidence/perf run log/serial logs, systemd blame values: fixed in B10 repair commit `70bf15e`.

No final B11 check failed. The Secure Boot signing follow-up had no failed check.

## Not tested / not measured / open

- **All physical hardware and physical performance: NOT TESTED** (0 verified hardware rows).
- Unsigned baseline stays unsigned by design; the signed copy carries local AetherOS MOK + detached Ed25519 signatures (not production custody). **Physical Secure Boot, the MOK enrolment screen and installed-system Secure Boot are NOT TESTED.**
- Bit-for-bit reproducibility: not measured (one build only).
- Window cycles, GUI window launch latency, frame pacing/GPU acceleration, long-run idle drift, thermals: NOT MEASURED.
- Calamares GUI/LUKS click-through, Rescue repair branches, Store APT inside the QEMU guest, Connect click-through/second-device pairing, AppArmor enforcement, printing toggle: TARGET-UNVERIFIED.
- Browser/Playwright/Lighthouse/axe/responsive/link checks: **not applicable** (no web pages or web preview); this is why that part of the Convio thorough-testing checklist is set aside.
- `snow` medium advisory and dependency notices await rustc ≥ 1.87; unmaintained-crate notices tracked in `SECURITY-REVIEW.md`.

## Re-run

See the commands in `TEST-PLAN.md`. The full installer regression and
performance runs are in `release/b10-2026-12-18/REPRODUCIBILITY.md`.
