# Aether OS — Engineering Plan and Implementation Batches

Status: **Stage 3 Build with tests — plan approved. B0, B1, B2, B3, B4, B5, B6, B7, B8, B9 and B10 are done (B4/B5 partial: host and WSL probe, QEMU guest probe not run; B6: host, WSL script run and QEMU rescue boot of a repacked ISO, repair branches unverified; B7: host and WSL crate tests and loopback pair/transfer, repacked-ISO check-iso and QEMU guest `--version`/`devices` probe; B8: host tests, installer self-test, repacked-ISO check-iso (47 checks) and QEMU/KVM UEFI + best-effort BIOS install, installed desktop login, cold reboot, live persistence, LUKS2 boot, rescue entry and live desktop stages; fresh full live-build, Calamares GUI/LUKS flow, Secure Boot and physical installs not tested); B9: security review completed (`SECURITY-REVIEW.md`, no open critical/high finding; Connect discovery/pairing/transfer hardening, gitleaks allowlists, osv-scanner advisories explained with owners and mitigations, Kiln/Klim exclusion test in the gate; fresh full live-build not repeated); B10: fresh full live-build ISO `c9ce2080…` (1,413,529,600 bytes, 1093 packages, `check-iso.sh` 47 checks passed, WSL gate 30 passed / 0 failed / 1 skipped), five-stage `scripts/qa-install.sh` regression passed on the fresh ISO in QEMU/KVM, 4 GB and 8 GB performance profiles plus installed-disk login measured in QEMU/KVM (boot to desktop 46.00 s / 46.51 s, idle RAM 577/603 MB PARTIAL, idle CPU 1.81/1.93 % PASS; window cycles and GUI launch not measured), release artefacts in `release/b10-2026-12-18/`; physical hardware NOT TESTED, ISO unsigned and not bit-for-bit reproducible); B11: handoff and final report completed (`TEST-PLAN.md`, `TEST-REPORT.md`, `release/b11-2026-12-19/FINAL_REPORT.md`; final host gate 30 passed / 0 failed / 0 skipped, docs checks passed, final QEMU/KVM UEFI live desktop smoke passed; no image change; Release 1 not qualified, physical hardware NOT TESTED); Secure Boot signing follow-up (19 December 2026): signed ISO copy with additive AetherOS MOK and detached Ed25519 release signatures, vendor chain verified, QEMU/KVM OVMF Secure Boot live desktop PASS on unsigned baseline and signed copy; host gate 31 passed, 0 failed, 1 skipped (2 AI symlink tests skipped on Windows); unsigned baseline preserved, physical Secure Boot/MOK enrolment/installed-system boot NOT TESTED.**
Date: 17 December 2026
Branch: `mission/aether-os-2026-12`
Basis: user mission, stage-1 repository inspection, and the 10 constraints approved by the user.
Companion documents: `MISSION_LOG.md`, `docs/IMPLEMENTATION_ROADMAP.md`, `BOOT_READINESS.md`, `release/aetheros-0.0.1/BOOT_TEST_REPORT.md`.

## 1. Goal

Turn the existing AetherOS implementation into a usable, installable, lightweight
and honest operating system. The work continues on the existing Debian 13 +
Rust/egui shell + greetd + cage architecture. It fixes the broken gate and
source-control gaps first, then makes the new Aether ecosystem work against real
Linux services, adds the missing `aether-connect` service, adds installation and
persistence, and records the true state in a new master blueprint.

## 2. Non-negotiable constraints

| ID | Constraint |
|---|---|
| C1 | Protect existing work. No `git reset`, `git clean`, or discard. Make a recoverable checkpoint before any edit. |
| C2 | The 10 untracked boot assets are critical. Fix `.gitignore` so session and diagnostic files are tracked. A clean clone must reproduce the boot configuration. |
| C3 | Fix the host test gate: Windows path bug in `tests/test_bootstrap.py`, the interaction assertion count, and the AI test numbers in docs. |
| C4 | Keep Debian 13 + Rust/egui + greetd + cage. Do not switch desktop environment without strong evidence. |
| C5 | Complete the new ecosystem: Control Centre, System Health, App Shelf, Rescue, Focus, Connect. Implement the missing `aether-connect` service. |
| C6 | Connect screens to real Linux networking, audio, display, power, hardware, package management and system services. A drawn screen is not working functionality. |
| C7 | Create `Aether_OS_Master_Build_Blueprint.md` at the repository root. Record real architecture, status, gaps, ecosystem and roadmap. Never present planned work as done. |
| C8 | Separate QEMU/VMware results from physical hardware results. Wi-Fi, Bluetooth, suspend, audio, touchpad, external displays, Secure Boot and physical boot stay unverified until tested. |
| C9 | Plan and implement installability: installer, persistence, partitioning, user creation, encryption and recovery. |
| C10 | Improve existing components before replacing them. No Kiln or Klim integration. |

Status vocabulary used in this plan and in the blueprint:

- **VERIFIED** — a command ran and its result was recorded.
- **HOST-VERIFIED** — verified on the Windows host only (unit tests, offscreen rendering, scripted runners).
- **TARGET-UNVERIFIED** — code exists and host tests pass, but it has not run on Linux or the target image.
- **PARTIAL** — some parts work; the missing part is named.
- **PLANNED** — specified here, not built.
- **BLOCKED** — needs an environment, hardware or account that is not available.

## 2.1 Requirement traceability (the 10 user requirements)

The 10 requirements the user gave for this plan map to batches as follows.
Requirements 1 and 2 are done in B0; requirement 3 is done in B1. The remaining
requirements are not complete; each row names the work and the check that proves it.

| # | User requirement | Batches | How the plan meets it | Verification in the plan |
|---|---|---|---|---|
| 1 | Protect existing work first: preserve all modified and untracked work, no reset/clean/discard, recoverable checkpoint before implementation | B0 | Branch `mission/aether-os-2026-12`, commit of existing source work, tag `checkpoint/pre-mission-2026-12-17`, local full-source archive and checksum manifest in `.runtime/checkpoints/`; no destructive git command | Archive is test-extracted into a temp folder; branch, tag and archive are checked; every later batch runs on the branch |
| 2 | Fix source-control integrity: `.gitignore` so the real session and diagnostic files are tracked; a clean clone reproduces the boot configuration | B0 | Replace the blanket `usr/` ignore with narrow ignores for the compiled `aether-shell` and staged desktop trees; track the 9 static assets; `.gitattributes`; new clean-clone test | `git ls-files` lists every required asset; `git check-ignore` returns non-zero for each; `git archive HEAD` export passes `scripts/check-boot-assets.sh`; test wired into `tests/run-all.sh` |
| 3 | Fix the existing test gate: Windows path in `tests/test_bootstrap.py`, interaction assertion count, outdated AI test documentation | B1 | Fix the driver path; update README 392 → 393; update the AI figures to measured 143 total / 141 passed / 2 skipped in `ARCHITECTURE.md`, `docs/IMPLEMENTATION_ROADMAP.md`, `docs/AETHER_AI_TESTS.md` and `MISSION_LOG.md`; reconcile stale ISO prose | `test_bootstrap.py` passes; `--test-interactions` prints 393; AI suite prints 143 with 2 skipped; `check_counts.py` prints PASS; `run-all.sh` ends with 0 failed |
| 4 | Keep Debian 13 + Rust/egui + greetd + Cage; no desktop switch | Section 4; B2 | Architecture stays: live-build on trixie, greetd → `aether-session` → `cage` + `aether-shell`; COSMIC stays optional and is not built | B2 build uses `--no-cosmic`; session log must name `cage` and `aether-shell`; `check-boot-assets.sh` gates keep passing; blueprint states the architecture |
| 5 | Complete the new ecosystem: Control Centre, System Health, App Shelf, Rescue, Focus and the missing `aether-connect` service | B4, B5, B6, B7 | B4 covers Control Centre, System Health and Focus; B5 covers App Shelf / Store; B6 covers Rescue; B7 implements the new `aether-connect` service; B3 records the real state of each | Rust fixture tests; QEMU guest probes; real Store install/remove; rescue boot test; connect loopback pair/transfer tests; residual gaps marked PARTIAL or BLOCKED |
| 6 | Real Linux OS integration: networking, audio, display, power, hardware, package management and system services | B4, B5, B2 | B4 wires Control Centre, System Health and Focus to NetworkManager, PipeWire, DRM, UPower/power-profiles-daemon, systemd/logind/polkit, sysfs and fixed-argv tools; B5 wires the Store to APT (Flatpak optional); B2 proves it on Linux | `docs/LINUX_INTEGRATION.md` map; fixture-based parser tests; guest probe in QEMU; real package install/remove; controls that cannot act are disabled with a reason; services absent in QEMU stay unverified |
| 7 | Create `Aether_OS_Master_Build_Blueprint.md` at the repository root with real architecture, status, gaps, ecosystem and roadmap | B3 (updated by every later batch) | New root document with architecture, status matrix, requirements, ecosystem specs, budgets, limitations, ADRs and B0–B11 roadmap; evidence links for every implemented claim | New `tests/test_blueprint.py` (headings, referenced paths exist, implemented claims cite evidence), roadmap check and count check |
| 8 | Hardware honesty: separate QEMU/VMware from physical; Wi-Fi, Bluetooth, suspend, audio, touchpad, external displays, Secure Boot and physical boot stay unverified until tested | Section 2 C8; B2, B3, B10 | Baseline records 0 physical rows verified. B2 uses QEMU only; B10 reports QEMU numbers labelled as QEMU; the blueprint keeps the hardware matrix NOT TESTED; physical testing is out of scope for this host | B2/B10 completion criteria and the blueprint test reject physical claims without a recorded physical run; final report lists each unverified item |
| 9 | Installability: installer, persistence, partitioning, user creation, encryption and recovery | B8 (8A–8D), B6 | 8A live persistence; 8B installer with GPT/ESP/ext4 partitioning, user creation, bootloader and hostname; 8C optional LUKS2 encryption; 8D recovery entry and rollback truth; B6 rescue environment; blueprint installation chapter | QEMU blank-disk install boot without ISO, reboot persistence, user login, LUKS passphrase boot, rescue entry; any unfinished part is recorded PARTIAL or BLOCKED with the exact blocker |
| 10 | No unnecessary rewrites; no Kiln or Klim integration | Section 4 decisions 4–5; B9, B11 | Existing modules are extended first; any replacement needs an ADR with measured benefit; B9 adds an automated exclusion check for `kiln`/`klim` in code, scripts, build files and dependencies | New `tests/test_no_kiln_klim.py` runs in `tests/run-all.sh`; definition of done requires it to pass; final report states the result |

If the Linux build host or QEMU cannot run (checked in B2), batches B4–B8 stop at
host-side tests and are labelled BLOCKED or PARTIAL for the missing Linux
verification. No requirement is marked complete without its check.

## 3. Baseline measured on 17 December 2026

Every figure below was checked against the working tree for this plan. No code
was changed for the audit; `docs/ENGINEERING_PLAN.md` is the only file added
during planning. This table is the pre-B1 baseline; the fixed results are in the
B1 evidence block below.

| Item | Measured state |
|---|---|
| Branch / last commit | `master` at `6ee328d`; 0 staged files |
| Working tree | `git status --porcelain`: 51 tracked paths marked modified and 17 untracked paths holding 263 untracked files. `git diff --shortstat`: 35 files with content changes (1,166 insertions, 378 deletions); the other 16 status-marked paths are stat-only (porcelain v2 shows the same blob hash on both sides) |
| Release ISO | `dist/aetheros-0.0.1-amd64.iso` and `release/aetheros-0.0.1/aetheros-0.0.1-amd64.iso`: 1,374,388,224 bytes each, SHA-256 `fcb04757be7955d069154429e12bb122a20d36ee806d8b5cec5761e7ad4a4ef5` on both, matching both `.sha256` sidecars |
| Boot assets | 10 files under `build/live/config/includes.chroot`; `git ls-files` lists 0 of them (all untracked). `.gitignore` line 22 ignores `build/live/config/includes.chroot/usr/`; `git check-ignore -v` confirms this covers `usr/bin/aether-session`, `usr/bin/aether-doctor` and `usr/bin/aether-shell`. The 5 files under `etc/` are untracked but not ignored. The 10 files are 9 static assets to track and the compiled `aether-shell` binary to keep ignoring. |
| Boot config copies | `build/live/config/includes.chroot/etc/aether/theme.toml`, `.../materials.toml` and `.../usr/share/doc/aetheros/tokens-spec.md` hash-match `design/theme.toml`, `design/materials.toml` and `design/tokens-spec.md` |
| Boot checks | `scripts/check-boot-assets.sh`: 96 passed, 0 failed |
| Design checks | `scripts/lint-design.sh`: 195 checks, 0 warnings |
| Roadmap check | `scripts/check-roadmap.py`: PASS (23 specifications, 110 paths) |
| Interaction assertions | `shell/target/release/aether-shell.exe --test-interactions`: `interaction: total 393 passed, 0 failed` |
| AI tests | `cd ai && python -m unittest discover -s tests -t tests`: `Ran 143 tests` — `OK (skipped=2)`, i.e. 141 passed, 2 skipped |
| Bootstrap test | `python tests/test_bootstrap.py`: `Ran 2 tests` — `FAILED (failures=2)`; bash receives the driver path as `C:Users…driver.sh: No such file or directory` |
| Host gate | Full `bash tests/run-all.sh` run earlier this session (before this document was added): 21 passed, **2 failed**, 1 skipped (shellcheck not installed). The two failing checks are the bootstrap test and the count check below; their figures were re-measured for this audit. |
| Count check | `tests/check_counts.py` reports: `README.md:77` says 392 interaction assertions (measured 393); `ARCHITECTURE.md:183`, `docs/IMPLEMENTATION_ROADMAP.md:284` and `docs/AETHER_AI_TESTS.md:9` say 138 passed / 5 skipped (measured 141 passed / 2 skipped); `MISSION_LOG.md:110` says 5 skips (measured 2) and the next lines record an unresolved 139-vs-141 test-count discrepancy. `README.md` still says "There is no ISO yet". |
| Linux build host | WSL distro `Debian` is installed (version 2, state Stopped). It has not been started; trixie and tooling are unverified. |
| Hardware | 0 physical rows verified; `docs/HARDWARE_TEST_MATRIX.md` says no row is PASS and no physical machine has been tested. Existing evidence is QEMU/KVM boot of the 15 December ISO and VMware EFI screenshots of the 12 December image. |
| Master blueprint | No `*Blueprint*` file exists in the repository. |
| Kiln / Klim | Only a documentation mention in `docs/V0_1_IMPLEMENTATION_MATRIX.md` ("independent of Kiln"); no code, script, package-list or dependency reference was found. |

Verification commands: `git status --porcelain`, `git diff --shortstat`,
`git ls-files --others --exclude-standard`, `git ls-files build/live/config/includes.chroot`,
`git check-ignore -v`, `stat -c %s`, `sha256sum`,
`bash scripts/check-boot-assets.sh`, `bash scripts/lint-design.sh`,
`python scripts/check-roadmap.py`,
`shell/target/release/aether-shell.exe --test-interactions`,
`cd ai && python -m unittest discover -s tests -t tests`,
`python tests/test_bootstrap.py`, `wsl.exe -l -v`, and
`find . -maxdepth 2 -iname '*Blueprint*'`.

## 4. Architecture decisions for this mission

1. **Keep the current stack.** Debian 13 (trixie), Linux 6.12, live-build,
   `aether-shell` (Rust + egui), greetd, `cage`, systemd, NetworkManager,
   PipeWire/WirePlumber, APT, Flatpak optional, nftables, AppArmor.
   COSMIC stays an optional future session and is not built by default.
2. **One shell binary plus small CLI services.** Existing Windows and modules
   stay inside the shell for now. Linux system actions use the owning service's
   CLI with fixed argument lists (never shell strings). The new
   `aether-connect` service is a separate Rust binary in `services/aether-connect/`.
3. **Installer strategy.** First confirm whether `calamares` and
   `calamares-settings-debian` exist in Debian 13 (trixie). If they do, evaluate
   Calamares using the live squashfs with `unpackfs`, `partition`, `users`,
   `bootloader`, `displaymanager` and LUKS2 support. Record the decision in
   `docs/ADR.md`. Fallback: Debian live installer. Default layout: GPT, ESP,
   ext4 root with home inside it, UEFI first, optional LUKS2.
4. **No rewrite of working subsystems.** No new package format, no custom
   crypto, no new display server, no new init system. For `aether-connect`,
   use mature libraries (Noise via the Rust `snow` crate, standard SHA-256,
   Avahi/mDNS when present).
5. **Out of scope for this mission:** COSMIC build, physical hardware testing,
   Secure Boot signing infrastructure, ARM64, cloud accounts, Kiln, Klim.

## 5. Batch map and dependency order

| Batch | Name | Priority | Depends on | Order | Status |
|---|---|---:|---|---:|---|
| B0 | Checkpoint and source-control integrity | P0 | — | 1 | [x] Done (17 Dec 2026) |
| B1 | Host gate fixes and documentation truth | P0 | B0 | 2 | [x] Done (17 Dec 2026) |
| B2 | Linux build, boot and session verification | P0 | B0, B1 | 3 | [x] Done (17 Dec 2026) |
| B3 | Master blueprint and truth pass | P1 | B0 (final update after B2) | 4 | [x] Done (18 Dec 2026) |
| B4 | Control Centre, System Health and Focus integration | P1 | B2 | 5 | [x] Done (18 Dec 2026) |
| B5 | App Shelf / Store real package backend | P1 | B2 | 6 | [x] Done (18 Dec 2026; PARTIAL: host and WSL probe, QEMU guest probe not run) |
| B6 | Aether Rescue offline environment | P1 | B2 | 7 | [x] Done (host, WSL script run, QEMU rescue boot; repair branches unverified) |
| B7 | Aether Connect service | P1 | B2 | 8 | [x] Done (host + WSL loopback tests; repacked-ISO check-iso and QEMU guest `--version`/`devices` probe passed; fresh full live-build and real device NOT TESTED) |
| B8 | Installer, persistence, encryption, users | P0/P1 | B2 | 9 | [x] Done (host tests; repacked-ISO QEMU QA: UEFI + best-effort BIOS install, installed greetd/agreety desktop, cold reboot, live persistence, LUKS2 boot, rescue entry and live desktop passed; fresh full live-build, Calamares GUI/LUKS flow, Secure Boot and physical installs NOT TESTED) |
| B9 | Security hardening and security review | P0 | B0–B8 | 10 | [x] Done (18 December 2026; `SECURITY-REVIEW.md` written, no open critical/high; Connect discovery/pairing/transfer fixes; `snow`/`curve25519-dalek`/`quick-xml` advisories explained with owner and mitigation; Kiln/Klim test wired into the gate) |
| B10 | Performance, regression and release qualification | P1 | B2–B9 | 11 | [x] Done (19 December 2026; fresh ISO, QEMU/KVM 4+8 GB perf and install regression; physical NOT TESTED; window cycles/GUI launch NOT MEASURED) |
| B11 | Handoff and final report | P0 | all | 12 | [x] Done (19 December 2026; handoff report, test plan/report, final gate and QEMU live smoke; no image change) |

**Critical path:** B0 → B1 → B2. Everything needing Linux evidence waits for B2.
B3 starts after B0 and is re-run after each later batch. B4–B8 may run in
parallel only if they do not edit the same shared files (see section 7).
B9 comes after all first-party code changes. B10 and B11 come last.

---

## 6. Batch details

### B0 — Checkpoint and source-control integrity

**Objective:** make the current uncommitted work recoverable and make the boot
configuration reproducible from a clean clone.

**Status:** DONE (17 December 2026) — checkpoint commit `3be64cd` (tag
`checkpoint/pre-mission-2026-12-17`) and source-control commit `346cec6` on
`mission/aether-os-2026-12`; the archive was extraction-tested against the 10
boot assets; `tests/test_tracked_assets.py` passes 6 tests in the gate.

**Deliverables**
1. **Checkpoint before any edit.** Create branch `mission/aether-os-2026-12`
   from the current `master` HEAD (no reset, no clean, no stash drop).
   - Create `.runtime/checkpoints/pre-mission-2026-12-17.tar` containing the
     source tree, excluding `.git`, `.runtime`, `shell/target`, `dist`,
     `release/**/*.iso`, `ai/models`, `ai/training/artifacts` and `tmp`.
   - Write `.runtime/checkpoints/pre-mission-2026-12-17.sha256` with SHA-256
     values of the excluded local artifacts (the ISO copies and large model
     files) that remain on disk.
   - Commit the existing source work on the mission branch: all tracked
     modifications, plus untracked source, docs, scripts, tests and evidence
     files; exclude large binaries. Tag the commit
     `checkpoint/pre-mission-2026-12-17`.
   - Test that the archive extracts to a temp directory and contains the
     untracked boot assets before relying on it. Excluded files stay on disk.
2. **Fix `.gitignore`.**
   - Remove the blanket `build/live/config/includes.chroot/usr/` rule.
   - Keep generated files ignored with narrow rules: the compiled
     `build/live/config/includes.chroot/usr/bin/aether-shell` and any staged
     COSMIC tree (`usr/lib`, `usr/libexec`, and similar).
   - Track the 9 static assets under `includes.chroot` (the current 10 files
     include the compiled `aether-shell`, which stays ignored):
     `usr/bin/aether-session`, `usr/bin/aether-doctor`,
     `usr/share/applications/aether-shell.desktop`,
     `usr/share/doc/aetheros/tokens-spec.md`, `etc/aether/theme.toml`,
     `etc/aether/materials.toml`, `etc/pam.d/aether-shell`,
     `etc/tmpfiles.d/aether-session.conf`, `etc/xdg/autostart/aether-shell.desktop`.
   - Keep ISO binaries out of git (`release/**/*.iso`), keep them on disk.
   - Add `.gitattributes` for LF line endings on scripts, hooks, configs and
     `.desktop` files so a Linux clone does not get CRLF.
3. **Clean-clone verification.** Add `tests/test_tracked_assets.py`:
   - every one of the 9 required assets is listed by `git ls-files`, exists in
     the export, and makes `git check-ignore <path>` return non-zero;
   - the compiled `usr/bin/aether-shell` stays ignored and is not committed;
   - `git archive HEAD` exported to a temp dir contains every file that
     `scripts/build-iso.sh` and `scripts/check-boot-assets.sh` need;
   - the committed `etc/aether/theme.toml`, `materials.toml` and
     `usr/share/doc/aetheros/tokens-spec.md` match the files in `design/`
     (they already hash-match today);
   - `scripts/check-boot-assets.sh` passes inside the exported tree.
   Wire the test into `tests/run-all.sh`.

**Affected files:** `.gitignore`, `.gitattributes` (new),
`tests/test_tracked_assets.py` (new), `tests/run-all.sh`,
`build/live/config/includes.chroot/**` (tracking only), git branch/tag/commits.

**Risks**
- Committing a 23 MB binary or a 1.37 GB ISO: review `git status` and
  `git diff --cached --stat` before the commit.
- Confusing stat-only entries with real edits (today: 51 status-marked paths,
  35 with content diffs): inspect `git status --porcelain=v2` before staging.
- Losing an untracked file because an ignore rule hides it: compare the archive
  file list with `git status --ignored`.
- Changing checkout line endings and breaking bash: `.gitattributes` plus the
  existing CR cleanup in `build-iso.sh`.

**Tests:** `python tests/test_tracked_assets.py`; `bash tests/run-all.sh`;
manual `git status`, `git ls-files build/live/config/includes.chroot`,
`git check-ignore` on each of the 9 tracked assets and on `usr/bin/aether-shell`;
extract the checkpoint archive to a temp dir and list its files; verify the
tag and checksum manifest.

**Completion criteria:** checkpoint branch, tag and archive exist and the
archive extracts; all 9 static boot assets are tracked and not ignored; the
compiled shell stays ignored; a clean export passes `check-boot-assets.sh`; no
existing file was deleted or reset.

---

### B1 — Host gate fixes and documentation truth

**Objective:** `tests/run-all.sh` exits 0 on this host and quoted counts and
status prose match the tree.

**Deliverables**
1. Fix `tests/test_bootstrap.py`: resolve the bash from PATH with
   `shutil.which("bash")` (on Windows an unqualified `bash` can resolve to the
   WSL launcher, which cannot open Windows paths) and pass the driver, script
   and bindir paths with forward slashes. No change to
   `scripts/bootstrap-debian.sh` behaviour. Only these launch mechanics may
   change; every assertion and test body stays identical to baseline `6ee328d`.
2. Re-run the gate and update stale documented numbers to the measured values:
   - `README.md`: interaction assertions 392 → **393** (measured by
     `aether-shell.exe --test-interactions`); stale "There is no ISO yet"
     paragraph replaced with the real 15 December ISO state; roadmap paths
     108 → **109** (measured by `scripts/check-roadmap.py`);
   - `ARCHITECTURE.md:183`, `docs/IMPLEMENTATION_ROADMAP.md:284` and
     `docs/AETHER_AI_TESTS.md:9` say **138 passed / 5 skipped**; measured is
     **143 tests, 141 passed, 2 skipped**;
   - `MISSION_LOG.md:110` says **5 skips** (and the next lines record an
     unresolved 139-vs-141 test-count discrepancy); update to the measured
     141 passed / 2 skipped, 143 total;
   - any other mismatch `tests/check_counts.py` reports.
3. Reconcile status prose: `docs/IMPLEMENTATION_ROADMAP.md` and
   `docs/V0_1_IMPLEMENTATION_MATRIX.md` still say "no ISO / G1 blocked" and
   `README.md` still says there is no ISO. Update to the real state with
   evidence links. Do not delete counts or weaken checks.
4. Install ShellCheck 0.12.0 in the local toolchain outside git (first on PATH
   for the gate) and fix the seven SC2337 warnings it found in
   `scripts/bootstrap-debian.sh`, `scripts/build-iso.sh`, `scripts/check-iso.sh`
   and `scripts/check-packages.sh` (grep -q with pipefail) using here-strings or
   process substitution. On this host ShellCheck runs and passes; no skip.
5. Make inner test skips visible in the gate: parse the AI suite's `skipped=N`
   result in `tests/run-all.sh` and print an explicit `SKIP` line naming the
   skipped tests and the reason. Document the justification here and in
   `docs/AETHER_AI_TESTS.md`; update every doc that quoted the gate as 0 skipped.

**Affected files:** `tests/test_bootstrap.py`, `tests/run-all.sh`,
`scripts/bootstrap-debian.sh`, `scripts/build-iso.sh`, `scripts/check-iso.sh`,
`scripts/check-packages.sh`, `README.md`, `ARCHITECTURE.md`, `MISSION_LOG.md`,
`docs/IMPLEMENTATION_ROADMAP.md`, `docs/V0_1_IMPLEMENTATION_MATRIX.md`,
`docs/AETHER_AI_TESTS.md`, `docs/RUNBOOK_BUILD_HOST.md`,
`docs/ENGINEERING_PLAN.md`.

**Risks:** a count fix exposes further drift; fix against measured output, not
guesses. Keep edits limited to facts changed.

**Tests:** `python tests/test_bootstrap.py -v` (expects both tests OK);
`git diff 6ee328d..HEAD -- tests/test_bootstrap.py` (only bash resolution and
driver path mechanics changed); `shell/target/release/aether-shell.exe
--test-interactions` (expects `interaction: total 393 passed, 0 failed`);
`cd ai && python -m unittest discover -s tests -t tests` (expects
`Ran 143 tests` and `OK (skipped=2)`); `python tests/check_counts.py`;
`shellcheck -S warning` over the 20 scripts (expects exit 0);
`bash tests/run-all.sh` (expects exit 0, ShellCheck pass, and the explicit
justified `SKIP` line for the 2 AI symlink tests); `bash
scripts/check-boot-assets.sh`; `bash scripts/lint-design.sh`.

**Completion criteria:** `tests/test_bootstrap.py` passes both tests with all
original assertions unchanged; `--test-interactions` prints 393 passed; the AI
suite prints 143 tests with 2 skipped; `check_counts.py` prints PASS;
`run-all.sh` ends with 0 failed, ShellCheck passing, and an explicit `SKIP`
line that justifies the 2 AI symlink tests; `check-boot-assets.sh` 96/0;
`lint-design.sh` 195/0.

**Status:** DONE (17 December 2026) — committed on `mission/aether-os-2026-12`.

**Evidence (recorded 17 December 2026, actual command output):**

- RED before the fix: `python tests/test_bootstrap.py` → `Ran 2 tests`,
  `FAILED (failures=2)`; bash could not open the driver path (original error
  lost backslashes: `C:Users…driver.sh`; after forward-slash normalization:
  `/bin/bash: C:/Users/…/driver.sh: No such file or directory`). Root cause:
  unqualified `bash` resolved to the WSL launcher; `shutil.which("bash")`
  returns the Git Bash binary on this host.
- After the fix: `python tests/test_bootstrap.py -v` →
  `test_missing_names_do_not_abort_the_plan ... ok`,
  `test_rustup_flavour_drops_archive_rust ... ok`,
  `Ran 2 tests in 12.611s` / `OK`. Diff from baseline `6ee328d`: no assertion
  or test-body lines changed; only `BASH = shutil.which("bash") or "bash"` and
  `.replace("\\", "/")` on the driver argument were added. The test still
  sources the shipped `scripts/bootstrap-debian.sh` and runs `plan_packages()`.
- `shellcheck --version` → `version: 0.12.0`. RED baseline: 7 issues (SC2337)
  in 4 scripts. After the fix: `shellcheck -S warning` over the 20 scripts
  exits 0 with no output; `bash -n` on the modified scripts exits 0.
- `shell/target/release/aether-shell.exe --test-interactions` →
  `interaction: total 393 passed, 0 failed`.
- `cd ai && python -m unittest discover -s tests -t tests -v` →
  `test_symlink_escape_is_denied (test_broker.TestGrants.test_symlink_escape_is_denied) ... skipped 'symlinks unavailable on this host'`,
  `test_symlink_inside_grant_is_allowed (test_broker.TestGrants.test_symlink_inside_grant_is_allowed) ... skipped 'symlinks unavailable on this host'`,
  `Ran 143 tests in 20.521s` / `OK (skipped=2)`.
- **Justified skip (the only skip in the gate):** these 2 AI tests are inside
  `bash tests/run-all.sh` section 2b (`python -m unittest discover ...`).
  `ai/tests/test_broker.py` decorates them with `can_symlink()`; on this host
  `os.symlink` raises `OSError [WinError 1314] A required privilege is not held
  by the client` because the Windows user lacks `SeCreateSymbolicLinkPrivilege`.
  Enabling Developer Mode or elevating would change host settings outside the
  repository, so the tests stay skipped on Windows and run on Linux. The gate
  now prints `SKIP` with both test names and this reason; it does not count the
  skip as a pass.
- `python tests/check_counts.py` → `counts: PASS (46 claims over 16 files)`.
  RED before the docs fix: 8 failures (README 392 vs 393; AI counts 138/5 vs
  141/2 in 4 files; MISSION_LOG 5 vs 2 skips).
- `bash tests/run-all.sh` (exit 0):
  ```
  PASS  unit: contrast maths (Ran 7 tests)
  PASS  unit: Aether Flow materials (Ran 6 tests)
  PASS  unit: state survives restart (Ran 4 tests)
  PASS  unit: bootstrap package resolution (Ran 2 tests)
  PASS  git: boot assets survive a clean clone (Ran 6 tests)
  PASS  unit: theme generator (Ran 10 tests)
  PASS  design: layout proofs current (Ran 5 tests)
  PASS  shell: token tests (ok)
  PASS  shell: no colour literals, captures sized (Ran 7 tests)
  PASS  shell: synthetic desktop interactions (ok)
  PASS  store: self-test (Ran 3 tests)
  PASS  recovery: self-test (Ran 4 tests)
  PASS  release: the artifact set carries no test-only stub
  PASS  hardware: self-test (Ran 5 tests)
  PASS  power: self-test (Ran 4 tests)
  PASS  connect: self-test (Ran 5 tests)
  PASS  design: lint-design: PASS (195 checks, 0 warnings)
  PASS  ai: Ran 143 tests
  SKIP  ai: 2 symlink tests skipped (test_broker.TestGrants.test_symlink_escape_is_denied, test_symlink_inside_grant_is_allowed): os.symlink needs SeCreateSymbolicLinkPrivilege on Windows, which this host does not grant; see docs/AETHER_AI_TESTS.md
  PASS  ai: control-plane RSS: 26.7 MB
  PASS  ai: Ran 7 tests (cli smoke: chat history + act)
  PASS  counts: counts: PASS (46 claims over 16 files)
  PASS  syntax: 20 scripts parse
  PASS  shellcheck: no warnings at severity warning
  PASS  structure: 33 required files present
  PASS  secrets: no key material in shipped trees

  run-all: 25 passed, 0 failed, 1 skipped
  ```
- `bash scripts/check-boot-assets.sh` → `boot-assets: 96 passed, 0 failed`.
- `bash scripts/lint-design.sh` → `lint-design: PASS (195 checks, 0 warnings)`.
- `python scripts/check-roadmap.py` → `roadmap: PASS (23 specifications, 110 paths, evidence register present)`.

---

### B2 — Linux build, boot and session verification

**Objective:** build the clean tree on Linux and prove the image boots, the
session works, and the failure path behaves as designed.

**Deliverables**
1. **Build host check.** Start the existing WSL `Debian` distro (installed,
   version 2, currently Stopped). Verify it is trixie (`/etc/os-release`). If
   it is bookworm, use the documented `scripts/bootstrap-debian.sh
   --from-bookworm --yes` route in `docs/RUNBOOK_BUILD_HOST.md` or import a
   trixie rootfs, then install missing build tools. Record `uname`, package
   versions and disk/RAM, or record the exact blocker.
2. **Preserve the old ISO.** Before a new build, keep the 15 December ISO and
   its checksum untouched. Change `scripts/build-iso.sh` so a new build writes
   a distinct output name or backups the previous `dist` ISO instead of
   overwriting it silently.
3. **Clean build from the checkpoint tree.** Build `--no-cosmic` from a fresh
   export/clone on the Linux host. Capture the build log. Verify the shipped
   shell SHA-256 matches the cargo output and `check-iso.sh` passes. Confirm
   the architecture is unchanged: greetd starts `/usr/bin/aether-session`,
   which runs `cage` + `aether-shell` (no desktop switch).
4. **QEMU boot regression.**
   - UEFI boot: desktop appears with no login prompt; Welcome wizard opens;
     `/run/aether-session.log` shows the working renderer and names `cage` and
     `aether-shell`; `systemctl --failed` is empty.
   - BIOS boot of the same image.
   - Record QEMU version, RAM, vCPU, GPU model and the exact command.
5. **Exercise the failure path.** Boot QEMU with no usable DRM device (for
   example `nomodeset`) on the new image. Verify: session log written,
   `aether-doctor` runs and writes `/run/aether-doctor.log`, console moves to
   VT2, session stays alive (no greetd restart loop), VT2 is usable.
6. **Lock screen check.** In QEMU, complete the wizard account step, lock the
   screen, confirm a wrong password fails and the new password unlocks.
7. **Record evidence.** New report under `release/` or `docs/` with the ISO
   hash, commands, logs and screenshots. State clearly that no physical machine
   was tested.

**Affected files:** `scripts/build-iso.sh`, `scripts/vm-run.sh`,
`scripts/qa-first-boot.sh`, `scripts/check-iso.sh`,
`scripts/check-boot-assets.sh`, `build/live/**` (only if a defect is proven),
`BOOT_READINESS.md`, `BOOT_REPORT.md`, `release/aetheros-0.0.1/**` plus a new
`release/` folder for the new build if needed, `docs/RELEASE_v0.0.1.md`.

**Risks:** WSL cannot start or lacks KVM/tooling; build takes ~45 minutes cold;
no KVM makes the guest very slow; the build overwrites the only ISO; QEMU
firmware path differs. Mitigations: distinct output name, backups, bounded
waits, keep the failure as BLOCKED if the host cannot build. Physical hardware
is never claimed.

**Tests:** `scripts/check-boot-assets.sh`, `scripts/check-iso.sh`,
`scripts/qa-first-boot.sh` (update its default ISO path if the output name
changes), `scripts/vm-run.sh` UEFI and BIOS boots, failure-path boot,
`aether-shell --dump-theme`, lock-screen interaction.

**Completion criteria:** a clean-clone Linux build produces an ISO whose
`check-iso.sh` passes; the ISO boots to the desktop in QEMU under UEFI and BIOS
using greetd → `aether-session` → `cage` + `aether-shell`; the failure path is
observed; the lock screen accepts only the set password; the old ISO is
preserved; evidence is recorded; physical boot remains NOT TESTED.

**Status: DONE (17 December 2026).** All results are QEMU virtual-machine
observations on one WSL2 Debian 13.5 trixie host; **no physical hardware was
tested**. A fresh clone built with `--no-cosmic` produced ISO `3718379b…`
(1,374,388,224 bytes) and passed `check-iso.sh`. Its `nomodeset` run proved a
genuine image defect: the image lacked `chvt`, and the wrapper could not write
`/dev/tty1` or `/dev/tty2` as the live user, so VT1 stayed active. Added `kbd`,
made the failure messages use `sudo -n tee`, made the VT2 log line conditional
on `chvt 2` succeeding, and fixed `scripts/build-iso.sh` to replace copied
config and clear live-build stage markers. The incremental rebuild produced ISO
`8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c`
(1,375,731,712 bytes); full gate 25 passed, 0 failed, 1 skipped; `check-iso.sh`
passed; shell SHA-256 matched. QEMU 10.0.13/KVM (4 vCPU, 4096 MiB, `-vga std`)
reproduced the desktop under UEFI and BIOS, completed the Welcome wizard,
rejected a wrong lock-screen password with PAM failure and unlocked with the
new password, and on `nomodeset` wrote the session and doctor logs, moved the
console to VT2 (`active=tty2`, `fg=2`), kept one session start (no restart
loop) and accepted `tty` input on VT2. The 15 December Windows ISO is untouched.
Evidence: `release/b2-2026-12-17/B2_REPORT.md` and
`release/b2-2026-12-17/qa/`; the QA driver is `scripts/qa-b2.py`. No installer,
persistence, LUKS2, Secure Boot, COSMIC or physical boot was tested.

---

### B3 — Master blueprint and truth pass

**Objective:** create `Aether_OS_Master_Build_Blueprint.md` at the repository
root as the single, evidence-based source of truth.

**Deliverables**
1. Create the document from the original blueprint structure (vision, hardware
   tiers, foundation, architecture, desktop, applications, security, updates,
   build, QA, release) rewritten to the **actual** architecture: Debian 13 +
   Rust/egui shell + greetd + cage, live-build, native modules, AI control
   plane, optional COSMIC, planned installer.
2. Integrate the mission additions: Control Centre, System Health, App Shelf,
   Rescue, Focus, Connect, Welcome, Quick Settings, Search, Files,
   Notifications, Clipboard, Capture, Backup, Update, Network Tools, Themes.
   For each: purpose, priority, real state, delivery batch.
3. Status matrix with five labels: VERIFIED (with command/evidence path),
   HOST-VERIFIED, TARGET-UNVERIFIED, PARTIAL, PLANNED/BLOCKED. Hardware rows
   stay NOT TESTED.
4. Sections: boot chain, live and installed disk layouts, service inventory,
   design system, permission model, privacy/no-telemetry policy, update and
   recovery model, installability plan (installer, persistence, partitioning,
   user creation, LUKS2, rescue), performance budgets (host measurements and
   Linux targets separately), known limitations, risks, dependencies,
   decision log, release qualification checklist, roadmap (B0–B11).
5. Add `tests/test_blueprint.py`: the file exists at root; required headings
   exist; every repository path it names exists; no "implemented" claim lacks
   an evidence link. Wire it into `tests/run-all.sh`.

**Affected files:** `Aether_OS_Master_Build_Blueprint.md` (new),
`tests/test_blueprint.py` (new), `tests/run-all.sh`, `README.md`,
`MISSION_LOG.md`.

**Risks:** the blueprint goes stale as later batches land; update it in every
batch commit and re-run the test. Do not copy unverified claims from old docs.

**Tests:** `python tests/test_blueprint.py`,
`python scripts/check-roadmap.py`, `python tests/check_counts.py`.

**Completion criteria:** the blueprint exists at root with all required
sections; every status is evidence-based; the test passes; no planned feature
is described as working.

**Status: DONE (18 December 2026).** `Aether_OS_Master_Build_Blueprint.md`
exists at the repository root with all required sections, the 17 ecosystem
additions, the five-label status matrix, hardware rows kept NOT TESTED, the
B0–B11 roadmap and the evidence index. `tests/test_blueprint.py` checks the
headings, linked and cited paths, ecosystem items, status labels, hardware rows
and evidence links on positive claims; it is wired into `tests/run-all.sh`.
`python scripts/check-roadmap.py` passes (23 specifications, 110 paths) and
`python tests/check_counts.py` passes (46 claims over 16 files). The file is a
review document: no code, image or physical-hardware claim changed.

---

### B4 — Control Centre, System Health and Focus: real Linux integration

**Objective:** make these modules act on real Linux services or clearly disable
what the machine cannot do.

**Deliverables**
1. **Integration audit.** For each engine (`display_audio.rs`, `network.rs`,
   `power.rs`, `hardware.rs`, `health.rs`, `focus.rs`, `prefs.rs`,
   `updates.rs`, `security.rs`), list the Linux interfaces it already calls and
   the gaps. Write `docs/LINUX_INTEGRATION.md` (feature → service → command →
   fallback).
2. **Control Centre.** One quick panel and Settings coverage for: displays and
   scaling (DRM sysfs / `wlr-randr` / `xrandr` where present), audio
   (`wpctl`/`pactl`), Wi-Fi/Ethernet/Bluetooth (`nmcli`, `bluetoothctl`),
   power (`powerprofilesctl`, UPower, logind), system services (systemd unit
   state, logind sessions, polkit prompts), keyboard/mouse (libinput/xkb),
   appearance, accessibility, accounts, privacy/firewall (`nft`), notifications,
   storage (`udisks2`/`lsblk`), startup apps (XDG autostart), hardware summary.
   Unsupported controls are hidden or disabled with a reason. Mutations use
   fixed argv lists and polkit/sudo. Network changes must never log secrets.
3. **System Health.** Real readers: CPU (`/proc/stat`, loadavg), memory
   (`/proc/meminfo`), GPU (`/sys/class/drm`, driver), temperatures
   (`/sys/class/hwmon`), battery (`/sys/class/power_supply`, UPower), disk
   (`df`, SMART via `smartctl` read-only when present), boot performance
   (`systemd-analyze`), failed services (`systemctl --failed`), recent errors
   (`journalctl -p err -b`), network state, bounded in-memory history.
   Sampling only while the window is open; no daemon.
4. **Focus.** Apply profiles to the real notification store, volume, theme,
   workspaces and shortcuts. Optional schedule is off by default and uses one
   local user timer only when enabled.
5. Remove any control that cannot act; add missing "not available" states.

**Affected files:** `shell/src/{health,focus,display_audio,network,power,hardware,prefs,updates,security,security_support}.rs`,
the existing support modules
`shell/src/{display_audio,hardware,network,power}/support.rs`,
`shell/src/screens/{control,settings}.rs` (and any other screen changed),
`shell/src/app.rs`, `shell/tests/` (new unit tests), `tests/fixtures/linux/*`
(new), `tests/test_*.py`, `scripts/qa-linux-integration.sh` (new),
`docs/{AETHER_HARDWARE,AETHER_POWER,AETHER_NETWORK,AETHER_DISPLAY_AUDIO}.md`,
`docs/LINUX_INTEGRATION.md` (new).

**Risks:** QEMU has no Wi-Fi/Bluetooth/battery/audio hardware, so those paths
report "not available" and stay TARGET-UNVERIFIED; privilege prompts can hang
headless tests; `app.rs` is shared with other shell batches. Mitigations:
fixture-based parser tests, scripted runners for host tests, real read-only
guest probe, ordered commits.

**Tests:** new Rust fixture unit tests for `/proc`, `/sys` and command output;
existing `cargo test --tests`; `--test-hardware`, `--test-power`,
`--test-connect`, interaction suite; guest probe script run in QEMU
(`/proc/loadavg`, `wpctl status`, `nmcli`, `systemctl --failed`,
`--test-health` or probe flag); layout checks.

**Completion criteria:** host tests pass; Linux parser tests pass; in the QEMU
guest the probe shows real values and unsupported controls are disabled; no
control pretends to act; unsupported hardware stays unverified.

**Status: PARTIAL (18 December 2026).** Host work is done: `docs/LINUX_INTEGRATION.md`
records the feature → service → command → fallback map and the engine audit;
`shell/src/integration.rs` probes 26 tools and runs fixed-argv actions with
`pkexec` when not root; Control Centre and Settings → System show all 15 areas
and disable controls whose tool is missing with a reason; `shell/src/health.rs`
adds real readers for load, GPU driver, temperatures, battery, network state,
failed units, recent errors, boot time and SMART, gated on the surface being
open; `shell/src/focus.rs` adds shortcuts, the `important_only` filter and an
off-by-default schedule that writes one local user timer. `--test-health`
(36 checks), `--test-integration` (21 checks) and `tests/test_linux_integration.py`
pass; `cargo test --tests` reports 600 passed, 0 failed across 23 binaries. The
Linux probe `scripts/qa-linux-integration.sh` ran on the WSL Debian host (see
`MISSION_LOG.md` Batch B4). The QEMU guest probe of a rebuilt ISO was not run,
so the guest probe stays TARGET-UNVERIFIED; Wi-Fi, Bluetooth, battery, audio and
temperature hardware stay NOT TESTED.

---

### B5 — App Shelf / Store real package backend

**Objective:** make the Store install, remove and update software through the
real package manager.

**Deliverables**
1. Harden the APT backend in `shell/src/store.rs`: fixed argument lists for
   search/list/install/remove/upgrade; parse `apt-cache`/`apt-get` output and
   progress; offline and lock errors shown to the user; no downloaded installers.
2. Authentication: package actions run through polkit/`pkexec` or the owning
   service with a clear prompt; test refusal and cancellation.
3. Catalog and trust: curated local catalog plus package-manager metadata;
   show origin repository, signature verification state (`apt-cache policy`),
   installed size, update availability, and permissions where the package
   manager exposes them. Never invent publisher, ratings or screenshots.
4. Flatpak stays optional: use it when installed, hide it otherwise. Do not
   add a second default package ecosystem.
5. Update `docs/AETHER_STORE.md`.

**Affected files:** `shell/src/store.rs`, `shell/src/store/support.rs`,
`shell/src/screens/store.rs`, `shell/tests/`, `tests/test_store.py`,
`build/live/config/package-lists/aether-desktop.list.chroot`,
`docs/AETHER_STORE.md`, `shell/src/app.rs`.

**Risks:** package operations run as root; never test on the user's real
machine — only in WSL/QEMU or a disposable guest; network needed for installs;
untrusted metadata text must be rendered safely; dpkg lock contention.

**Tests:** scripted `--test-store`; `tests/test_store.py`; new real-APT test
in the WSL guest and QEMU image: search, install a small harmless package
(`hello`/`cowsay`), remove it, show origin, test offline failure and a wrong
id; interaction assertions.

**Completion criteria:** on the booted QEMU image the Store lists real
packages, installs and removes one after confirmation, shows repository origin
and signature state, and reports failures clearly; host tests pass.

**Status:** PARTIAL (done on the host and WSL Debian 13.5; QEMU guest
probe not run; no physical hardware tested).

- `shell/src/store.rs`: fixed APT argv lists, id and search validation,
  `pkexec` for non-root users, `apt-cache search/policy/show` parsing,
  `apt-get` byte progress and failure messages (lock, offline, refused
authentication, missing package, interrupted dpkg, disk space, dependencies).
  No downloaded installers and no shell string.
- `shell/src/screens/store.rs`: live `apt-cache` search on the APT backend,
  repository URL and signature chip/rows from `apt-cache policy`, Maintainer
  and installed size from `apt-cache show`; Flatpak sandbox filter hidden
  without a Flatpak backend.
- Tests: `aether-shell --test-store` 121 passed, 0 failed; `cargo test --test
test_store` 8 passed (real Debian trixie fixtures in `tests/fixtures/apt/`);
`python tests/test_store.py` 5 tests OK; `aether-shell --store-probe` on WSL
Debian 13.5 passed with 0 failed (search, detail, origin/signature, wrong-id
refusal, real install and removal of `hello`).
- Not run: QEMU guest probe of a rebuilt ISO, physical hardware. Offline and
lock failures were tested with scripted output and parser tests, not by
cutting the network on a guest.

---

### B6 — Aether Rescue offline environment

**Objective:** provide a recovery path that works without the desktop.

**Deliverables**
1. Boot entries **AetherOS Rescue** for syslinux (BIOS) and GRUB (UEFI), or a
   systemd unit that switches tty1 to rescue when `aether.rescue=1` is on the
   kernel command line. Normal boot is unchanged.
2. New `/usr/bin/aether-rescue` (POSIX shell with strict mode, root check,
   numbered menu, no destructive default):
   - system summary: disks, partitions, mounts, GPU/driver, memory, failed units;
   - read-only log collection and export to USB (`aether-doctor`, journal,
     `/run/aether-session.log`);
   - filesystem check: inspect with `fsck -n`; repair only unmounted, with the
     target shown and typed confirmation;
   - bootloader repair: show the target disk, confirm, then `grub-install` /
     `update-grub` where available;
   - package/update repair: `dpkg --configure -a` / `apt-get -f install` with
     confirmation on an installed system; explain on live media;
   - snapshot/rollback hook only where a supported installed layout exists;
   - network-assisted path: bring up an interface and show connectivity;
   - user-data backup to an external path with `rsync`, target shown first;
   - reboot and power off.
3. Recovery window in the shell links to the rescue instructions/entry.
4. Update `docs/AETHER_RECOVERY.md`, `docs/FIRST_BOOT_QA.md` and the
   boot-asset/ISO checks.

**Affected files:** `build/live/config/includes.chroot/usr/bin/aether-rescue`
(new), `build/live/auto/config`, live-build bootloader config for the extra
entry, `build/live/config/hooks/live/*`, `scripts/check-boot-assets.sh`,
`scripts/check-iso.sh`, `scripts/qa-first-boot.sh`, `shell/src/recovery.rs`,
`shell/src/screens/recovery.rs`, `tests/test_rescue.py` (new),
`docs/AETHER_RECOVERY.md`.

**Risks:** destructive commands on the wrong disk; bootloader menu format
differences between BIOS and UEFI; shell injection from paths. Mitigations:
root guard, target shown, typed confirmation, `fsck -n` first, no user path in
a shell string, QEMU-only destructive tests on disposable disks.

**Tests:** `bash -n`, dedicated `tests/test_rescue.py`; boot-asset and ISO
checks; QEMU boot into rescue entry and run read-only diagnostics + log export;
destructive repair branches tested only on a disposable QEMU disk when an
installed system exists, otherwise marked unverified; normal-boot regression.

**Completion criteria:** rescue entry appears in both bootloaders; boots to the
rescue menu without the desktop in QEMU; diagnostics export works; normal boot
still reaches the desktop; repair branches are either proven on a disposable
disk or clearly marked unverified.

**Status:** PARTIAL (18 December 2026) — done on host, WSL Debian 13.5 and a
QEMU/KVM rescue boot of the repacked B2 ISO. `tests/test_rescue.py` 13 tests OK;
`check-boot-assets.sh` 129 passed, 0 failed; `--test-recovery` 117 passed;
WSL `--summary` and `--collect` passed and menu refusals left the system
unchanged; QEMU rescue boot had `aether-rescue.service` active, `greetd`
inactive, no desktop session, and 12 log files exported; normal QEMU boot
still started the session. Repair branches are marked TARGET-UNVERIFIED; no
physical hardware was tested. See `MISSION_LOG.md` Batch B6.

---

### B7 — Aether Connect service

**Objective:** implement the missing `aether-connect` CLI service so the
existing Connect window can discover, pair and transfer with another Aether
device on the local network.

**Protocol the shell already expects** (from `shell/src/connect.rs` and
`shell/src/connect/engine.rs`):
- `aether-connect --version` (service present)
- `aether-connect devices` → lines such as
  `device id=phone name=Pixel%208 kind=phone os=android addr=192.168.1.23 quality=86 trans=wifi,bt key=AA:11… paired=1 connected=1 battery=64 caps=clipboard,notifications,battery,files,links,media,controls,messages enabled=files,battery`
- `pair --id <id>` → prints `code=NNNNNN`
- `confirm --id <id> --code <code>`
- `connect --id <id>`, `disconnect --id <id>`, `revoke --id <id>`
- `capability --id <id> --cap <name> --enable|--disable`
- `send --id <id> --file <path> [--resume]`
- `fetch --id <id> --name <name> [--resume]`
- stream lines: `progress <done> <total>`, `sha256 <local> <remote>`,
  `error <message>`, `done`; exit 0 verified, 1 failure, 130 cancelled.

**Deliverables**
1. New Rust crate `services/aether-connect/` with binary `aether-connect`
   (short-lived commands, no permanent daemon), config and key store under
   `~/.config/aether/connect/` (files mode 0600), outbox at
   `~/.local/share/aether/connect/outbox`, tests in the crate.
2. Discovery: local link only (private/link-local IPv4, link-local IPv6);
   mDNS `_aether-connect._tcp` via `avahi-browse -rtp` when available, plus a
   short UDP broadcast beacon fallback. No public-address devices; rejects are
   not reported as devices. Discovery runs only for the duration of the command.
3. Pairing and transport: six-digit mutual code, per-device key, Noise IK
   handshake through the mature `snow` crate over TCP, `sha2` for digests.
   No custom cryptography.
4. Transfers: streamed file send/fetch with progress, resume from offset when
   the peer supports it, receiver digest, cancel; never execute received files;
   reject path traversal in `--name`/fetch.
5. Capability state per device: stored; defaults to files + battery only after
   pairing; revoke deletes key and capabilities.
6. Build and packaging: build in `scripts/build-iso.sh` on the Linux host and
   install to `/usr/bin/aether-connect`; add a CI job step for the crate; ignore
   the built binary in git; update `docs/AETHER_CONNECT.md`.

**Affected files:** `services/aether-connect/` (new crate: `Cargo.toml`,
`src/main.rs`, modules, `tests/`), `scripts/build-iso.sh`,
`scripts/check-boot-assets.sh`, `scripts/check-iso.sh`,
`build/live/config/package-lists/aether-desktop.list.chroot` (if a runtime
package is needed), `.github/workflows/gate.yml`, `tests/test_connect.py`,
`shell/src/connect.rs` (only if the protocol needs a fix), `docs/AETHER_CONNECT.md`,
`docs/THREAT_MODEL.md` (connect threats).

**Risks:** security-sensitive code (pairing, transport, path handling,
firewall); custom crypto is forbidden, so use `snow`; nftables default-deny
blocks inbound connections — open a port only while a transfer/pair is active
or document the required user action; no second device means real phone/laptop
pairing stays unverified. No internet or cloud dependency.

**Tests:** crate unit tests (on-link filter, code generation, path traversal,
digest compare, protocol output); two-process loopback integration test
(pair → connect → send → digest verified → resume → cancel → revoke); shell
`--test-connect` (130 checks) still passes; in QEMU/WSL, `aether-connect
--version` and `devices` run and the Connect window no longer says the service
is missing; real second-device test marked NOT TESTED.

**Completion criteria:** service builds in CI and in the ISO; loopback
pair/transfer/integrity/resume/cancel/revoke tests pass; the shell detects the
service in the image; security review completed in B9; no real-device claim.

**Status:** PARTIAL (18 December 2026) — `services/aether-connect/` crate with
binary `aether-connect`; ciphertext through `snow`
(`Noise_IK_25519_ChaChaPoly_BLAKE2s`), `sha2` digests, local-link discovery
(UDP beacon + `avahi-browse` parser), six-digit handshake code, private key
store (0600), send/fetch with resume and cancel, capability state and revoke.
21 unit tests and a two-process loopback test pass on the Windows host and on
WSL Debian 13.5 with rustc 1.85.1 (pinned `snow =0.10.0`); `aether-connect
--version` and `devices` run on WSL; `scripts/build-iso.sh`, `check-iso.sh`,
`check-boot-assets.sh` and `.github/workflows/gate.yml` include the crate.
A repacked B2/B6 image carrying the WSL-built binary passed `scripts/check-iso.sh`
(35 checks) and booted in QEMU/KVM: as user `aether`, `--version` printed
`aether-connect 1.0` and `devices` exited 0 with no devices. The Connect
window was not clicked inside the guest; a fresh full live-build was not run;
no phone or second computer was paired (real-device NOT TESTED); firewall
ports were not opened; security review stays in B9. See `MISSION_LOG.md`
Batch B7.

---

### B8 — Installer, persistence, encryption and user creation

**Objective:** make Aether installable and persistent. This is the largest
product batch and is split into four steps; later steps may be marked PARTIAL
or BLOCKED with the reason, but the live-boot path must never regress.

**Deliverables**
- **8A Live persistence.** Verify the exact live-boot persistence package and
  configuration name in trixie, then add a persistence boot entry and that
  config (`persistence` kernel argument, persistence partition or overlay file
  on a USB stick). Test that a saved file, a Wi-Fi profile and a setting
  survive a reboot in QEMU. Document the limits.
- **8B Installer (minimum viable).** Evaluate Calamares on Debian 13 and record
  ADR-0017 (fallback: Debian live installer). Add an Aether installer
  configuration: branding, summary, locale, keyboard, partitioning (automatic
  erase-disk with GPT + ESP + ext4 root and home inside root; manual
  partitioning with confirmation), unpackfs from
  `/run/live/medium/live/filesystem.squashfs`, user creation and password
  policy, hostname, bootloader, display manager, finish. Add an "Install
  AetherOS" entry on the desktop and Welcome screen. Remove the
  `--debian-installer none` restriction for the installable image. Installed
  system must: boot without the ISO to the desktop; have a real user account
  and password; use polkit/sudo properly (no passwordless sudo); have correct
  fstab, initramfs and GRUB EFI entry. UEFI first; BIOS best effort.
- **8C Disk encryption.** Optional LUKS2 in the installer partition page, with
  clear warnings about forgotten passphrases and recovery limits. Test an
  encrypted install and boot with the passphrase in QEMU. If the Calamares LUKS
  flow cannot be completed, ship the unencrypted installer and record encryption
  as PLANNED with the exact blocker.
- **8D Recovery and rollback alignment.** Installed GRUB gains the AetherOS
  Rescue entry. Correct misleading update/rollback claims: either implement
  tested snapshots/A-B or mark them PLANNED and describe the real supported
  recovery path (rescue + backups).

**Affected files:** `build/live/auto/config`,
`build/live/config/package-lists/aether-core.list.chroot`,
`aether-desktop.list.chroot`, `build/live/config/hooks/live/*` (installer
branding/config hook), new `build/live/config/includes.chroot/etc/calamares/**`
(or a packaged `calamares-settings-aether`), `scripts/build-iso.sh`,
`scripts/check-boot-assets.sh`, `scripts/check-iso.sh`, new
`scripts/qa-install.sh`, `shell/src/screens/welcome.rs`, `docs/ADR.md`,
`docs/INSTALL.md` (new), `docs/FIRST_BOOT_QA.md`, `docs/AETHER_RECOVERY.md`,
`Aether_OS_Master_Build_Blueprint.md`.

**Risks:** high scope and long build/test cycles; ISO size grows; Calamares
modules may not fit Debian live-build without extra configuration; data loss if
tests target real disks — all install tests run on disposable QEMU disks only;
LUKS + bootloader + Secure Boot interactions. Mitigation: phased 8A→8D, each
with its own commit and gate; keep live-only ISO regression checks.

**Tests:** new `scripts/qa-install.sh`: QEMU blank disk, boot ISO, run installer
(UEFI and BIOS), first boot from disk without ISO, login, reboot persistence,
welcome wizard, package update; encrypted install boot with passphrase; rescue
entry present. Host gate unchanged.

**Completion criteria:** at minimum, an installed system boots from a blank
QEMU disk to the desktop and survives a reboot with user files and a created
user; persistence works from USB image in QEMU; LUKS and rescue-entry results
recorded as verified or plainly partial/blocked; physical installs remain
NOT TESTED; live ISO still boots to the desktop.

**Status:** PARTIAL (18 December 2026) — the installer, persistence, LUKS2 and
rescue-entry deliverables are implemented and verified in QEMU/KVM on a
repacked ISO (`c6376d7f57f04cb447de84643adbc0a3af394700fff585fcb3c20b74ac5aba36`,
1,495,924,736 bytes; not a fresh full live-build). The text installer
`aether-installer` (four-partition GPT with a 1 MiB `bios_grub` partition,
512 MiB ESP, 1 GiB ext4 `/boot` and ext4 or LUKS2+ext4 `/`) and the Calamares
3.3.14 configuration are in the image; `build/live/auto/config` no longer passes
`--debian-installer none`; desktop and Welcome show `Install AetherOS`.
`scripts/qa-install.sh` / `scripts/qa_install_driver.py` ran every stage on
that ISO: check-iso 47 passed, and QEMU UEFI install, installed-disk boot under
OVMF to greetd/agreety and the cage + aether-shell desktop, cold-reboot file
persistence, best-effort BIOS install boot under SeaBIOS, live persistence
across reboot (saved file, NetworkManager profile, shell setting), LUKS2
install with passphrase unlock and a live UEFI desktop screendump. A defect
found by the QA run was fixed in the rescue unit: `Conflicts=greetd.service`
in `aether-rescue.service` dropped greetd's start job on the installed system
even when the rescue condition was unmet; the greetd drop-in already skips
greetd in rescue mode. `python tests/test_install.py` 11 tests OK;
`bash scripts/check-boot-assets.sh` 197 passed, 0 failed. Not tested: the
Calamares graphical flow and its LUKS flow, a fresh full live-build, Secure
Boot, and any physical install or physical hardware. See `MISSION_LOG.md`
Batch B8.

---

### B9 — Security hardening and security review

**Objective:** review the first-party changes before release and fix security
problems. This batch satisfies the Convio security review stage.

**Deliverables**
1. Update `docs/THREAT_MODEL.md` for the installer, rescue environment,
   `aether-connect`, package installation and privilege prompts.
2. Review every new root path: installer partitioning, rescue commands,
   package operations, firewall rules, LUKS handling, pairing keys.
3. Verify: fixed argument lists (no shell strings), path traversal checks,
   file permissions (0600 keys), no secrets in logs, no telemetry, no insecure
   defaults (passwordless sudo in installed system, live user only for live
   media), signed package verification (APT), AppArmor for new services where
   available.
4. Run dependency/secret checks that work on this host (`osv-scanner` if
   available, `cargo audit` if installed, the existing secrets check).
5. Add the Kiln/Klim exclusion check: a new `tests/test_no_kiln_klim.py`
   wired into `tests/run-all.sh` that fails if `kiln` or `klim` appears
   (case-insensitive) in code, scripts, build files, package lists or
   dependency manifests. Documentation that records the exclusion is allowed.
6. Run Convio `next_stage` into the Security review stage, read its skill, and
   record findings and fixes.

**Affected files:** `docs/THREAT_MODEL.md`, `docs/AETHER_SECURITY.md`, security
support code and tests, `build/live/config/hooks/live/0200-aether-defaults.hook.chroot`,
`services/aether-connect/**`, `build/live/config/includes.chroot/usr/bin/aether-rescue`,
`tests/test_no_kiln_klim.py` (new), `tests/run-all.sh`,
`docs/ENGINEERING_PLAN.md` (status), `MISSION_LOG.md`.

**Risks:** findings may require redesigning parts of B6–B8; schedule after
those batches; any critical finding blocks release and is fixed before B10.

**Tests:** security unit tests (injection, traversal, symlink, wrong code,
revoke, privilege refusal); `scripts/check-release-artifacts.sh`; secrets scan;
artifact and package signature checks; security-review checklist.

**Completion criteria:** review completed; findings fixed or recorded with
severity, owner and mitigation; no open critical/high finding; the Kiln/Klim
exclusion check passes; host gate green.

**Status: DONE (18 December 2026).** `SECURITY-REVIEW.md` records the review,
findings, owners and mitigations. Fixed in B9: Connect beacon source-address
filtering, pairing expiry/limit and wrong-code delay, `O_NOFOLLOW` on `.part`
files, removal of the over-broad `aether-*` hostname rule, runtime-assembled
redaction fixtures, threat-model extension and the nftables hook comment.
Explained false positives: the historical fixture token and the kernel
boot-log `autogenerated kernel key` lines, allowlisted in `.gitleaks.toml`.
Open with owner/mitigation: `snow` 0.10.0 medium (fixed version needs rustc
1.87; build host has 1.85.1), `curve25519-dalek` 4.1.3 low (affected AVX-512
backend only built by nightly rustc; stable builds not affected), `quick-xml`
0.30.0 high CVSS but build-time only and not reachable at runtime, six
unmaintained-crate notices, and AppArmor/listener residuals. No open critical
or high finding. `gitleaks` history and tracked-tree scans are clean after the
documented allowlists; `osv-scanner` reports 11 advisories across 10 packages,
all classified. `tests/test_no_kiln_klim.py` passes and is wired into
`tests/run-all.sh`. `services/aether-connect` tests: 25 unit + 2 loopback pass
on WSL Debian 13.5 with rustc 1.85.1; `aether-shell --test-security` exits 0;
the host gate is green (30 passed, 0 failed, 0 skipped). A fresh full
live-build carrying the B9 changes was not run; the QEMU evidence uses the
repacked B8 ISO.

---

### B10 — Performance, regression and release qualification

**Objective:** measure the Linux image honestly and produce release artefacts.

**Deliverables**
1. Measure in QEMU with 4 GB and 8 GB RAM profiles: cold boot to session
   (`systemd-analyze` plus wall clock), login-to-desktop time (where login is
   used), idle RAM after settling, idle CPU over 5–10 minutes, disk activity,
   ISO size, app launch times. Record machine/VM details, method and raw output
   in `design/renders/perf/LINUX_BASELINE.md` (new) and the blueprint.
2. Update performance budgets with measured QEMU numbers, separate from physical
   hardware targets. Explain any regression.
3. Keep `bench/bench-idle.sh` and `bench/window-cycles.sh` runnable in the
   guest; record what could not be measured.
4. Update `release/` artefacts: build manifest, SHA-256, release notes, known
   limitations, hardware support statement (all physical rows NOT TESTED),
   install and recovery guides.
5. Reproducibility record: git commit, Debian base, package list, kernel,
   firmware, build command. Bit-for-bit reproducibility is claimed only if
   measured.
6. Re-run the full host gate and the Linux/QEMU suite.

**Affected files:** `bench/*`, `scripts/measure-memory.sh`,
`scripts/qa-first-boot.sh`, `scripts/qa-install.sh`,
`design/renders/perf/LINUX_BASELINE.md` (new), `release/**` docs,
`Aether_OS_Master_Build_Blueprint.md`, `MISSION_LOG.md`,
`docs/IMPLEMENTATION_ROADMAP.md`.

**Risks:** QEMU timing is not physical hardware; label every number with the
VM setup. Do not advertise speedups from VM numbers alone.

**Tests:** host gate; QEMU boot and install regression; bench scripts in guest;
`scripts/check-release-artifacts.sh`; checksum verification.

**Completion criteria:** a performance report exists with method and numbers;
release docs match the image; all unverified items are labelled; gate green.

**Status: DONE (19 December 2026; QEMU/KVM only; physical hardware NOT
TESTED).** Fresh full live-build from the B9 tree with
`scripts/build-iso.sh --no-cosmic --clean` produced ISO `c9ce2080…`
(1,413,529,600 bytes, 1093 packages, kernel `6.12.117+deb13-amd64`), passed
`scripts/check-iso.sh` (47 checks) and the WSL gate (30 passed, 0 failed,
1 skipped: AI runtime not fetched). `scripts/qa-install.sh` passed all five
stages on the fresh ISO in QEMU/KVM (UEFI install/boot/cold reboot, live
persistence, LUKS2, best-effort BIOS, live OVMF desktop). `scripts/qa-perf.sh`
measured both RAM profiles (4 vCPU, KVM, virtio-vga, direct kernel boot): boot
to serial login 29.49 s / 30.16 s, boot to painted desktop 46.00 s / 46.51 s,
`systemd-analyze` total 25.156 s / 25.513 s, 5-minute idle window 577 MB /
603 MB used (PARTIAL: above the 550 MB target, under the 1024 MB hard gate),
sum PSS 337/332 MB, average CPU 1.81 % / 1.93 % (PASS), 82 KiB read and 0 KiB
written in the idle disk window, command launch 10–16 ms (shell) and 8–18 ms
(connect). Installed-disk login-to-desktop under OVMF/agreety was measured
with `scripts/qa-perf-driver login` (see
`design/renders/perf/LINUX_BASELINE.md`). The first session attempt under
QEMU `virtio-vga` (`virtual-gpu-llvmpipe`) segfaults in `libgallium` and
`aether-session` falls back to `hardware-gles2` (`kms_swrast`), which paints
the desktop; the crash is recorded as a limitation. `bench/window-cycles.sh`
exits 2 in the guest (`cosmic-term not found`; no COSMIC in the image), so
window cycles and GUI window launch are NOT MEASURED. Release artefacts are in
`release/b10-2026-12-18/` (report, manifest/SHA-256, limitations, hardware
NOT TESTED statement, install/recovery guide, reproducibility record) and the
baseline is `design/renders/perf/LINUX_BASELINE.md`. The host gate after the
commit is 30 passed, 0 failed, 0 skipped. **Not done:** physical hardware,
Secure Boot/signing, bit-for-bit reproducibility (single build), window
cycles, GUI launch latency, frame pacing/GPU. A root-host gate defect was
fixed in this batch: `tests/test_store.py` now expects the direct privileged
path when the gate runs as root (as `build-iso.sh` does).

---

### B11 — Handoff and final report

**Objective:** leave a clean, reviewable change set and an honest report.

**Deliverables**
1. Coherent commits on `mission/aether-os-2026-12` (local only; no push unless
   the user asks).
2. Final gate and QEMU evidence run.
3. Concise technical report: what changed; what is VERIFIED, PARTIAL, PLANNED
   or NOT TESTED; remaining blockers; how to build, install and test.
4. Update `MISSION_LOG.md` and finish the Convio pipeline stages (test
   thoroughly, review and hand off).

**Affected files:** `MISSION_LOG.md`, `Aether_OS_Master_Build_Blueprint.md`,
`docs/IMPLEMENTATION_ROADMAP.md`, `release/**` notes, git branch
`mission/aether-os-2026-12`.

**Risks:** a claim without evidence, or a missing file in git, makes the
handoff unreproducible. Mitigation: run `tests/test_tracked_assets.py`,
`tests/test_blueprint.py` and the full host gate; cross-check every claim
against a saved command output.

**Tests:** `bash tests/run-all.sh`, `python tests/test_tracked_assets.py`,
`python tests/test_blueprint.py`, `python scripts/check-roadmap.py`, the QEMU
evidence commands from B2/B6/B8/B10, and a `git status` review of the mission
branch.

**Completion criteria:** report delivered; every claim has an evidence path or
an explicit unverified label; all files needed to reproduce the result are
tracked in git.

**Status: DONE (19 December 2026).** `TEST-PLAN.md`, `TEST-REPORT.md` and
`release/b11-2026-12-19/FINAL_REPORT.md` are written. `MISSION_LOG.md`, this
plan, the blueprint, the roadmap, `README.md` and the release notes record
B0–B11 as complete. The final Windows host gate passed 30 passed, 0 failed,
0 skipped; docs checks passed (roadmap 23 specifications / 131 paths, counts
46 claims / 16 files, blueprint, tracked assets, excluded names, release
artifacts); a fresh QEMU/KVM UEFI live desktop smoke on the candidate ISO
passed (`qa-install.sh --only live` exit 0; `check-iso.sh` all checks passed;
screendump 1280x800, 94 colours, dark 0.78). Raw outputs are in
`release/b11-2026-12-19/final/`. No image or source code changed after B10.
The working tree is clean except the pre-existing untracked `tmp/`; no
symlinks, ISOs, build outputs or temporary files are tracked. **Not done / open:**
all physical hardware and physical performance are NOT TESTED; the unsigned
baseline remains unsigned; Release 1 is not qualified; the remaining blockers
and evidence paths are listed in `release/b11-2026-12-19/FINAL_REPORT.md`.

**Secure Boot signing follow-up (19 December 2026).** Implemented key
generation, additive `sbsign` signing on GRUB and live kernels, El Torito
`efi.img` update, ISO repack, Ed25519 release signing, chain verification and a
QEMU OVMF Secure Boot driver. Plan and commands are in
`docs/SECURE_BOOT_SIGNING.md`; evidence is in
`release/secure-boot-2026-12-19/REPORT.md`. The unsigned baseline stays
unchanged; the signed copy passed 12/0 Secure Boot checks, 47 check-iso checks
and Ed25519 verify; QEMU/KVM OVMF Secure Boot reached the live desktop on both
images. Physical Secure Boot, MOK enrolment, installed-system Secure Boot and
production key custody are NOT TESTED.

---

## 7. Shared-file ownership

To avoid conflicts, parallel batches must not edit the same files at the same
time. Suggested order within a batch round: B2 → B3 → B4 → B5 → B6 → B7 → B8.

| Shared file | Owning batch | Other batches |
|---|---|---|
| `.gitignore`, `.gitattributes`, `tests/test_tracked_assets.py` | B0 | none |
| `tests/test_bootstrap.py`, count docs | B1 | only B3 for blueprint links |
| `scripts/build-iso.sh` | B2 first, then B7, B8 (sequential edits) | no parallel edit |
| `build/live/config/package-lists/*` | B8 | B5/B7 add only when needed, after B8 lands or with a small commit |
| `shell/src/app.rs` | B4 | B5/B7 rebase after B4 |
| `tests/run-all.sh` | B0/B1 | B3 adds the blueprint test; B9 adds the Kiln/Klim exclusion test (ordered commits) |
| `Aether_OS_Master_Build_Blueprint.md` | B3 | every batch appends status at its end |

Every batch ends with its focused tests and the host gate (when the host is
available), then one commit on the mission branch.

## 8. Test strategy

| Layer | Where | Command |
|---|---|---|
| Host gate | Windows host | `bash tests/run-all.sh` |
| Boot config static | Windows host | `bash scripts/check-boot-assets.sh` |
| Design lint | Windows host | `bash scripts/lint-design.sh` |
| Roadmap/blueprint | Windows host | `python scripts/check-roadmap.py`, `python tests/test_blueprint.py` |
| Rust unit/integration | Windows host + Linux CI | `cargo test --tests` (in `shell/`), crate tests in `services/aether-connect/` |
| Shell self-tests | Built binary | `aether-shell --test-connect`, `--test-store`, `--test-hardware`, `--test-recovery`, `--test-power`, `--test-interactions` |
| Clean-clone check | Windows host | `python tests/test_tracked_assets.py` |
| Linux build | WSL Debian 13 | `scripts/build-iso.sh --no-cosmic`, `scripts/check-iso.sh` |
| Boot (UEFI + BIOS) | QEMU/KVM | `scripts/qa-first-boot.sh`, `scripts/vm-run.sh` |
| Failure path | QEMU/KVM | `nomodeset` boot, check log + VT2 + no loop |
| Integration probe | QEMU guest | `scripts/qa-linux-integration.sh` |
| Store real install | QEMU guest / disposable WSL | install/remove `hello` |
| Rescue | QEMU/KVM | boot rescue entry, diagnostics; destructive paths on disposable disk only |
| Installer | QEMU/KVM | `scripts/qa-install.sh` blank disk |
| Performance | QEMU 4 GB / 8 GB | bench scripts + recorded report |
| Physical hardware | real machines | NOT TESTED — user/tester only |

## 9. Mission definition of done

- Checkpoint exists; no existing work lost; all required boot assets tracked;
  a clean clone reproduces the tracked boot configuration.
- `tests/run-all.sh` passes with 0 failures on this host; counts and docs match.
- A clean-clone Linux build produces an ISO that passes `check-iso.sh`, boots to
  the desktop in QEMU under UEFI and BIOS, and has a verified failure path and
  lock screen.
- `Aether_OS_Master_Build_Blueprint.md` exists at the repo root and records the
  true architecture, state, gaps, budgets, risks and roadmap.
- Control Centre, System Health, Focus, App Shelf, Rescue and Connect are wired
  to real Linux behaviour where testable; the `aether-connect` service exists
  and passes loopback tests; anything not testable is plainly marked.
- Installer and persistence work in QEMU (or are recorded as PARTIAL/BLOCKED
  with the exact reason); encryption status is stated honestly.
- Security review completed with no open critical/high issue; performance
  report with method and numbers exists.
- Final report separates working functionality, partial work, documentation and
  future plans. The Kiln/Klim exclusion test passes and no Kiln or Klim
  dependency exists.

## 10. Main risks

| Risk | Impact | Mitigation |
|---|---|---|
| WSL Debian cannot build or run QEMU | Linux evidence blocked | Check early (B2); keep host work moving; report BLOCKED honestly; never claim Linux results |
| Checkpoint loses or bloats work | Lost work or huge repo | Selective commit + `.runtime` archive + size review; ignore ISOs and build output |
| Build overwrites the only good ISO | Lost release evidence | Distinct output name, backup copy, checksum before/after |
| Calamares integration fails on Debian 13 | No installer in this mission | Time-box evaluation; fallback Debian installer; record partial/blocked with facts |
| Connect security flaw | Unsafe feature | Mature Noise crate, no custom crypto, loopback tests, dedicated security review; keep off unless invoked |
| Test changes break Windows-only checks | Gate regression | Run full host gate after every batch; fixture-based Linux tests |
| Docs drift as batches land | False claims | Blueprint updated in every batch; count and blueprint tests in the gate |
| Scope too large for one pass | Half-finished batches | Order B0→B2 first; each batch must end green and self-contained |
| Physical hardware absent | No compatibility claims | Keep hardware matrix NOT TESTED; QEMU labeled as QEMU; list exact physical tests needed |
