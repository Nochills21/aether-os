# AetherOS Launch Checklist — Batch 7

Date: 21 December 2026. Branch: `mission/aether-os-2026-12`.
Image: `dist/aetheros-0.0.1-amd64.iso`, 1,804,861,440 bytes.
SHA-256: `06e2ccdc56066ceae310d3cb16875d15ae5e79353e43fd77e99868d6903c2810`.
Image source commit: `c4f1400` (contains commits `8cef926`..`d4ad3ef` plus the
21 December performance pass). The final docs commit after `c4f1400` does not
change image inputs. The ISO was built from a clean clone of that commit in
WSL Debian 13.5 with rustc 1.89.0 and cargo 1.89.0 (requirement: rustc >= 1.87;
`snow 0.10.2` resolves to crates that need rustc 1.88/1.89).
Raw evidence: `release/batch7-2026-12-21/` and `release/perf-2026-12-21/`.

## Status against the done-when conditions

| Condition | Result | Evidence |
|---|---|---|
| Performance/stability pass with before/after records | **PASS on the Windows host, with limits below** | `design/renders/perf/PASS_2026-12-21.md`, `design/renders/perf/MEMORY.md`, `design/renders/perf/FRAME_PACING.md`, `release/perf-2026-12-21/` |
| Startup, idle memory/CPU, launcher/Files/Settings responsiveness measured | **PASS for startup and frame checks; idle CPU NOT CLAIMED; memory FLAT** | Core startup median 1607.8 → 695.2 ms; GUI startup median 2952.9 → 1584.0 ms; frame pacing flat; idle CPU varied 0.07–1.36% of 12 cores |
| Regression tests added and full host gate green | **PASS** | 6 new tests; `cargo test --tests --quiet` **760 passed, 0 failed, 1 ignored** across 25 binaries; lib tests 241 passed; clean-clone WSL gate **31 passed, 0 failed, 1 skipped** (AI real-runtime tests skipped) |
| Documented counts match the tree | **PASS** | `counts: PASS (46 claims over 16 files)`; docs quote 760 tests across 25 binaries |
| Fresh ISO builds from the committed tree with rustc >= 1.87 | **PASS (exit 0)** | `release/batch7-2026-12-21/build.log`: `BUILD_EXIT=0`; shell SHA-256 `38d101175bf103cd0716d65bbec1d59ca1d15932610643230ea3880d9258b98d`; connect SHA-256 `6c55d0e5a847fd2361d9475550ba35475c0d2b21401cd3ad7878409ffb860027` |
| `check-iso.sh` on the new image | **PASS (exit 0)** | `release/batch7-2026-12-21/check-iso.log`: 60 PASS lines, `check-iso: all checks passed` |
| ISO path, size and SHA-256 recorded | **PASS** | This file, `docs/RELEASE_v0.0.1.md`, `MISSION_LOG.md`, `release/batch7-2026-12-21/iso-info.txt`, `dist/aetheros-0.0.1-amd64.iso.sha256` (`sha256sum -c` OK) |
| New ISO booted in QEMU/KVM | **NOT RERUN on this image** | No boot or live-lifecycle run was made for `06e2ccdc…`. Earlier Batch 6/B10/B11 QEMU results are for older images only. |
| Installed-system wizard/PAM path | **BLOCKED / not rerun** | Carried from Batch 6; no installed-system run was made on this image. |
| Physical hardware | **NOT TESTED** | No physical machine was used. |
| Fixes committed and `tmp/` not committed | **PASS** | Commits `c4f1400` (code, tests, perf records, gate fixes) and the docs commit; branch pushed after C2; no `tmp/` files committed. |

## Executed checks (Batch 7, final image)

| Check | Command | Result | Evidence |
|---|---|---|---|
| Clean-clone WSL build | `RUSTUP_TOOLCHAIN=1.89.0 WORK_DIR=/srv/aether-2026-12-21/work LIVE_WORK=/srv/aether-2026-12-21/live bash scripts/build-iso.sh --no-cosmic --clean` | exit 0 | `release/batch7-2026-12-21/build.log`, `iso-info.txt` |
| Host test gate (inside build, clean clone) | `bash tests/run-all.sh` | **31 passed, 0 failed, 1 skipped** | `release/batch7-2026-12-21/build.log` line 3749 |
| Count checker (inside gate) | `python tests/check_counts.py` | **PASS, 46 claims over 16 files** | `release/batch7-2026-12-21/build.log` line 3742 |
| Boot asset checks | `bash scripts/check-boot-assets.sh` | **236 passed, 0 failed** | `release/batch7-2026-12-21/build.log` line 246 |
| Design lint | `bash scripts/lint-design.sh` | **208 checks, 0 warnings** | `release/batch7-2026-12-21/build.log` |
| Shell build (WSL, rustc 1.89.0) | `cargo build --release --locked` in `shell/` | exit 0, 3m 26s | `release/batch7-2026-12-21/build.log` line 3649 |
| Connect build (WSL, snow 0.10.2) | `cargo build --release --locked` in `services/aether-connect/` | exit 0, 18.56 s | `release/batch7-2026-12-21/build.log` line 3712 |
| ISO content checks | `bash scripts/check-iso.sh dist/aetheros-0.0.1-amd64.iso` | **exit 0; 60 PASS lines; all checks passed** | `release/batch7-2026-12-21/check-iso.log` |
| ISO checksum sidecar | `cd dist && sha256sum -c aetheros-0.0.1-amd64.iso.sha256` | `aetheros-0.0.1-amd64.iso: OK` | `release/batch7-2026-12-21/iso-info.txt` |
| Windows shell tests | `cargo test --tests --quiet --manifest-path shell/Cargo.toml` | **760 passed, 0 failed, 1 ignored across 25 binaries** | `release/perf-2026-12-21/shell-tests.log` |
| Windows lib tests | `cargo test --lib --quiet` | 241 passed | `release/perf-2026-12-21/build-summary.txt` |
| Windows targeted gate fixes | `python tests/test_tracked_assets.py`, `test_design_renders.py`, `test_power.py` after `c4f1400` | 6 OK, 5 OK, 4 OK | local run; tests now pass |
| Git clean-clone asset check | `python tests/test_tracked_assets.py` after `c4f1400` | 6 tests OK | local run |

Notes:
- The Windows host itself cannot satisfy the blueprint test path
  `shell/target/release/aether-shell` until a Linux binary is built, and AI
  symlink tests skip on Windows. The clean-clone WSL gate is the release gate;
  it passed 31/0/1 on the committed tree.
- The build made one fresh image; bit-for-bit reproducibility was not measured.
- The image is unsigned (`--no-cosmic`, no signing step). No signed copy was
  rebuilt for this commit.

## Performance record (Windows host, 12 logical CPUs)

Full method, caveats and raw logs: `design/renders/perf/PASS_2026-12-21.md`
and `release/perf-2026-12-21/`. The host was shared with another checkout;
startup and 600-frame pacing runs checked that no other `cargo`, `rustc` or
`aether-shell` process was running at the start.

| Area | Before (base `d4ad3ef`) | After (`c4f1400`) | Result |
|---|---|---|---|
| Core startup `--print-state` (median of 5) | 1607.8 ms | 695.2 ms | **-56.8%** |
| Theme dump `--dump-theme` (median of 5) | 116.0 ms | 93.0 ms | -19.8% |
| GUI startup `--exit-after 50` (median; 5 / 10 runs) | 2952.9 ms | 1584.0 ms | **-46.4%** (after range 1.50–3.52 s) |
| Memory demo cold WS / private (`MEMORY.md` row 21) | 187.2 / 185.6 MiB | 187.1 / 182.8 MiB | Flat |
| Memory demo idle WS / private | 195.9 / 175.4 MiB | 197.9 / 177.7 MiB | Flat, slightly higher |
| Saved desktop idle (3 runs) | RSS 187.3–190.3 MB; private 170.6–171.6 MB; CPU 125–1625 ms/15 s | RSS 186.1–189.2 MB; private 170.2–171.5 MB; CPU 1312–2453 ms/15 s | RSS/private close; **CPU not claimed** (wide spread) |
| Frame pacing 600 frames, unpaced | 6.74–7.47 ms mean | 6.70–6.98 ms mean | Flat |
| Frame pacing 600 frames, paced | 16.67–16.81 ms mean; 2–3 long frames | 16.68–16.72 ms mean; 0 long frames | Flat means; smoother tails in this run |
| Visual diff (Files crop 200,150–1080,705) | — | 0.67% pixels, mean 0.617 | Layout intact; modified times differ |

Code changes in `c4f1400`:
- Deferred Files loading and background installed-app scan with per-frame poll.
- One monitor sample at startup instead of ten scans with 350 ms of sleeps;
  removed the extra refresh after core construction.
- Files: cached breadcrumb; sort with cached keys; filtered index list;
  virtualized rows/tiles skipping offscreen entries; no whole-list clone per
  frame.
- Launcher: flat reference list, cached-key sort, allocation-free ASCII
  matching. Settings: no per-frame wallpaper clone.
- Six new tests: monitor 1, files 3, apps 1, launcher 1.

## Gate fixes in this pass

The full gate exposed stale baseline checks; `c4f1400` fixes them:
- `build/live/config/includes.chroot/etc/aether/theme.toml` and
  `build/live/config/includes.chroot/usr/share/doc/aetheros/tokens-spec.md`
  now match `design/theme.toml` and `design/tokens-spec.md`.
- All 57 layout proofs under `design/renders/` were regenerated from the
  current theme.
- `scripts/check-boot-assets.sh` expects `snow = "=0.10.2"` (the fixed
  release) instead of `0.10.0`.
- `services/aether-connect/Cargo.toml` declares `rust-version = "1.89"` and
  `c4f1400` updates the active Connect/Security docs to `snow 0.10.2`.
- The missing power-profile notice now says what is not installed/available,
  so the `--test-power` message check passes.

## Named blockers and residual risks

1. **New ISO not booted — NOT RERUN.** No QEMU/KVM boot, UEFI/BIOS boot,
   first-boot wizard, persistence, reboot or installed-disk login was run for
   this image (`06e2ccdc…`). The image passed static content checks and the
   full build-time gate, but runtime behavior on this exact image is unproven.
   Old QEMU evidence in `release/batch6-2026-12-19/` and
   `release/b10-2026-12-18/` belongs to older images.
2. **Installed wizard/PAM path — BLOCKED.** Carried from Batch 6; not rerun here.
3. **Physical hardware — NOT TESTED.** Secure Boot/MOK enrolment, real GPUs,
   Wi-Fi, Bluetooth, audio, suspend/resume, external displays, battery,
   physical install and firmware were not tested.
4. **Secure Boot — unsigned image.** The signed copy from 19 December was not
   rebuilt for this commit; physical Secure Boot/MOK is untested.
5. **COSMIC — NOT BUILT.** Image is `--no-cosmic` (cage + Aether shell).
6. **Calamares GUI, LUKS2, BIOS and installed persistence — NOT RERUN** on
   this image; Calamares is checked statically by `check-iso.sh` only.
7. **Aether Connect two-device pairing — NOT TESTED.**
8. **Supply chain:** `snow 0.10.2` fixes RUSTSEC-2026-0626 and is built here
   with rustc 1.89.0. OSV/gitleaks scans were not rerun in this batch.
   `curve25519-dalek 4.1.3` RUSTSEC-2026-0620 (low, AVX-512 backend not built),
   unmaintained crate notices, M-08 rustup bootstrap checksum, M-09 AI AppArmor
   profile, M-12 firewall UI and the VT2 kernel Debian packager suffix remain
   open.
9. **Performance scope:** measurements are Windows host only, not the Linux
   ISO guest or physical hardware. Idle CPU varied with desktop/window state;
   no idle CPU reduction is claimed. Frame pacing uses an offscreen framebuffer
   with `glFinish`, not COSMIC/Wayland presentation.
10. **Reproducibility — NOT MEASURED.** One fresh build; no bit-for-bit repeat.

## Manual checks still needed before launch

Boot `dist/aetheros-0.0.1-amd64.iso` in QEMU/KVM and on physical hardware using
`docs/FIRST_BOOT_QA.md`: UEFI/BIOS boot menu, first-boot wizard, keyboard and
touchpad, network, audio, shutdown, rescue entry, installed login and LUKS2
unlock. None of these runtime checks was executed on this image.
