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

## Batch 7 performance pass report (21 December 2026)

Image: `dist/aetheros-0.0.1-amd64.iso`, 1,804,861,440 bytes, SHA-256
`06e2ccdc56066ceae310d3cb16875d15ae5e79353e43fd77e99868d6903c2810`, source
commit `c4f1400` (built with WSL rustc/cargo 1.89.0). Plan: `TEST-PLAN.md`
Batch 7 section. Evidence: `release/batch7-2026-12-21/`,
`release/perf-2026-12-21/`, `design/renders/perf/PASS_2026-12-21.md`.

### Results

| Journey / check | Result | Notes and raw evidence |
|---|---|---|
| Core startup `--print-state` | **PASS** | Median 1607.8 → 695.2 ms (−56.8%); warm 693.4–696.7 ms; cold first run 1784.9 ms; five runs per side in isolated state folders (`startup-{before,after}.json`) |
| Saved desktop GUI startup `--exit-after 50` | **PASS** | Median 2952.9 → 1584.0 ms (−46.4%); 10 after runs; outlier 3.52 s kept in the record |
| Theme dump `--dump-theme` | **PASS** | Median 116.0 → 93.0 ms (−19.8%) |
| Files deferred load / visible index / Unicode filter | **PASS** | 3 new unit tests pass; full suite 760 pass; cropped Files diff 0.67% of pixels, layout intact |
| Launcher flat list / folded matching | **PASS** | New apps and launcher tests pass; Unicode and empty-query cases covered; launcher capture unchanged in layout |
| Settings borrowed wallpaper slice | **PASS** | Full gate and Settings capture pass; no per-frame clone remains |
| Monitor one-sample startup | **PASS** | New unit test passes; 59 zero history points + one sample |
| Frame pacing 600 frames, 4 modes | **PASS (flat)** | Unpaced means 6.74–7.47 → 6.70–6.98 ms; paced 16.67–16.81 → 16.68–16.72 ms; paced long frames 2–3 → 0 in this run (`pacing-{before,after}-600.md`) |
| Memory demo row 21 | **PASS (flat)** | Cold 187.2/185.6 → 187.1/182.8 MiB WS/private; idle 195.9/175.4 → 197.9/177.7 MiB (`MEMORY.md`) |
| Saved desktop idle, 3 runs per side | **OBSERVED, no CPU claim** | RSS end 187.3–190.3 vs 186.1–189.2 MB; private 170.6–171.6 vs 170.2–171.5 MB; CPU 125–1625 vs 1312–2453 ms/15 s; window/desktop variation (`idle.txt`) |
| Shell tests | **PASS** | Windows `cargo test --tests --quiet`: 760 passed, 0 failed, 1 ignored across 25 binaries; lib 241 passed (`shell-tests.log`) |
| Clean-clone WSL gate | **PASS** | `run-all: 31 passed, 0 failed, 1 skipped`; counts PASS 46 claims over 16 files; boot assets 236/0; design lint 208 checks 0 warnings |
| ISO build and `check-iso.sh` | **PASS** | Build exit 0; `check-iso.sh` exit 0 with 60 PASS lines; shell SHA `38d10117…`; connect SHA `6c55d0e5…`; `sha256sum -c` OK |
| Accessibility equivalent | **PASS (static/interaction)** | Contrast/type/scale/radius lint 208 checks, 0 warnings; 518 Linux / 519 Windows synthetic-input assertions; no axe/Lighthouse because no web DOM |
| QEMU/KVM guest journeys (live boot, persistence, install, PAM, LUKS) | **NOT RUN** | New image was not booted in this pass; carried open in `docs/LAUNCH_CHECKLIST.md` |
| Cross-browser / Lighthouse / linkinator / Hallmark / Convio browser | **NOT APPLICABLE** | Native desktop image with no web pages, preview URL or browser UI |

### Failures found and fixed before this report

- Windows full gate exposed stale baseline inputs: boot theme/tokens copies
  did not match `design/`, 57 layout proofs were stale after the Violet
  theme, `check-boot-assets.sh` expected `snow 0.10.0` while the crate pinned
  the fixed `0.10.2`, and the power-profile notice did not contain the text
  the compiled self-test expects. All are fixed in `c4f1400`; the clean-clone
  WSL gate and targeted Windows tests pass.
- The first WSL ISO attempt failed at the Connect build because `snow 0.10.2`
  resolves to `aes 0.9.4` (rustc 1.89) and `sha2 0.11.3` (rustc 1.88).
  Fixed by declaring `rust-version = "1.89"` and building with rustc/cargo
  1.89.0 (meets the >= 1.87 requirement); the clean clone then built exit 0.

### Still open

- New ISO `06e2ccdc…` is built, checksummed and passes `check-iso.sh`, but it
  was **not booted**. Guest runtime, installed PAM, Calamares/LUKS, persistence
  and physical hardware remain unverified on this image.
- Idle CPU is not claimed as improved; frame pacing and memory are flat.
  Performance numbers are Windows host only, not Linux guest/hardware.
- `osv-scanner` and `semgrep` were not available this pass; gitleaks was clean
  (102 commits). Residual dependency notes remain in `SECURITY-REVIEW.md`.
