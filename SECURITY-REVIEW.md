# Aether OS Security Review

Date: 2026-12-19
Run: `prj_e736bf0639a2f96fe0c6` (Convio security audit, stages 1-5)
Branch: `mission/aether-os-2026-12`
Baseline: `3cdd6c4` plus the uncommitted audit changes described below

This review covers the local repository, build scripts, live-image configuration, privileged scripts, Aether Connect, AI runtime, update/extension paths, dependency lock files and CI. It records every finding from Stage 4 with severity, evidence, impact and fix/status. Physical hardware, Secure Boot/MOK enrollment, a fresh ISO build and a second network device were **not** available; anything that needs them is marked **NOT TESTED**.

Earlier B9 context is preserved in the repository history and `docs/THREAT_MODEL.md`. The Stage 1-4 artifacts are `docs/SECURITY_AUDIT_MAP.md`, `docs/SECURITY_AUDIT_SCANS.md` and `docs/SECURITY_AUDIT_MANUAL_REVIEW.md`.

## Result

- **Critical: 1 found, 1 fixed at source.**
- **High: 3 found, 3 fixed at source.**
- **Medium: 4 found, 2 fixed, 1 partly fixed, 1 mostly fixed with one developer-bootstrap residual.**
- **Low/Info: 4 found; 2 fixed, 2 accepted residuals.**
- **Remaining dependency risk: medium (snow, CVSS 4.8) and informational (unmaintained crates); no High or Critical advisory remains in the lock files.**

Source fixes are verified by the checks below. **Batch 6 update (19 December 2026):** a fresh ISO was built from the committed tree and booted in QEMU/KVM. Live and UEFI runtime checks passed; the installed wizard/PAM runtime path is **BLOCKED** at the installed text login. See `docs/LAUNCH_CHECKLIST.md` and `release/batch6-2026-12-19/`. Hardware remains NOT TESTED.

## Tools and evidence

Stage 3 evidence is in `release/security-audit-2026-12-19/`; the after-fix OSV output is `release/security-audit-2026-12-19/osv-results-after-fix.json`.

| Check | Command / tool | Result |
| --- | --- | --- |
| Secrets in history | `gitleaks git --redact -v .` (8.30.1) | 53 commits scanned, **no leaks found** |
| Secrets in changed files | `gitleaks dir --redact -v` on a clean copy of all changed files and new vendor/docs files | **no leaks found** |
| Working tree whole scan | Stage 3 raw scan flagged untracked `tmp/` VM dump only; it is not committed | local-only, out of repository; not included |
| Dependencies before | OSV-Scanner 2.8.0 on both lock files | 8 advisories across both locks |
| Dependencies after | `osv-scanner scan source -r .` | **9 package entries, 0 Critical, 0 High, 1 Medium, 8 Unknown**; `quick-xml 0.30.0` advisories are gone |
| Shell scripts before | ShellCheck on 28 scripts (Stage 3) | 0 warnings/errors at warning severity |
| Shell scripts changed | ShellCheck on changed hook/session/doctor/Calamares/installer/QA scripts | **0 findings** |
| Semgrep before | 372 tracked files, `p/secrets` + `p/security-audit` | 3 warnings; all triaged in Stage 3 |
| Semgrep after | Changed Python files (`fetch-runtime.py`, QA drivers) | **0 findings**; dynamic-urllib warnings are annotated after explicit HTTPS/host allowlist validation |
| Trivy before | Clean tracked export, `vuln,misconfig,secret` | 0 dependency vulns, 0 misconfigs, 5 secret flags all triaged (expired public build-log URL and synthetic fixture) |
| Shell syntax | `sh -n` on POSIX scripts; `bash -n` on bash scripts | pass |
| Python syntax | `py_compile` on changed Python files | pass |

Targeted behaviour checks after the fixes:

- `cargo test --manifest-path services/aether-connect/Cargo.toml`: **24 unit tests + 2 loopback integration tests passed** (including new pairing flow and battery-only default).
- `cargo test --quiet --manifest-path shell/Cargo.toml`: passed (exit 0).
- `cargo check` and `cargo build --release` for the shell on the Windows host: passed.
- `aether-shell --test-interactions`: **393 passed, 0 failed** (assertion count unchanged; includes the new 8-character password, confirmation-mismatch and valid-account tests).
- `aether-shell --test-connect`: **130 passed, 0 failed**.
- `bash scripts/check-boot-assets.sh`: **197 passed, 0 failed** at audit time; **218 passed, 0 failed** after Batch 6 boot-branding and QA-serial checks.
- `python -m unittest tests.test_install tests.test_rescue tests.test_connect`: **34 tests OK**.
- `python -m unittest tests.test_state_persistence tests.test_blueprint`: **10 tests OK**.
- `fetch-runtime.py` archive self-check: hash match true, byte size match true, safe extraction produced `llama-server.exe`.
- Vendored `zbus_xml` crate: `cargo check --manifest-path vendor/zbus_xml/Cargo.toml` passed against `quick-xml 0.41`.
- Linux-target compilation of the shell with the vendored crate was **not run** (the local Windows toolchain has no `x86_64-unknown-linux-gnu` Rust target). The vendored crate is platform-independent and was compiled on the host; CI is the first Linux compile check.

## Findings

| ID | Severity | Area | Evidence | Impact | Fix / status |
| --- | --- | --- | --- | --- | --- |
| M-01 | Critical | Live credentials | `build/live/auto/config` lines 35-36 had `user-password=aether`; `0100-aether-branding.hook.chroot` wrote a fixed SHA-512 hash of `aether` and `NOPASSWD: ALL`; `aether-session` printed the password; QA scripts repeated it | Anyone booting the ISO got a public password, desktop autologin and passwordless sudo; a shipped default credential and root-equivalent live control | **Fixed at source.** Removed the fixed hash and `user-password=` from both live and failsafe arguments. The live account is locked with `usermod -p '!'`. greetd still starts the desktop by `initial_session`; the VT2 recovery console gets an explicit `agetty --autologin aether` drop-in. Removed the password hint from `aether-session`. Removed hardcoded live passwords from QA helpers (they now require `AETHER_QA_PASSWORD` for a test image). Updated `check-boot-assets.sh`, `tests/test_rescue.py`, `docs/AETHER_CONNECT.md` and related tests. **Verified:** 197 boot-asset checks pass; Gitleaks clean. **NOT TESTED:** a fresh ISO boot; the live-only `NOPASSWD` sudo remains by design for the installer/doctor on the auto-logged-in live user, and is removed on install. |
| M-02 | High | Aether Connect pairing | `server.rs` derived the code from public handshake data and sent `code=...` to the client; `naming.rs` enabled `files` by default; listener bound all interfaces | A LAN peer could self-pair and, with default `files`, push or replace files without a person at the listening device approving | **Fixed at source.** The listener now generates a random six-digit code from the OS RNG (`getrandom`), prints it only on the listener terminal and never sends it over the connection. `pair` returns `pairing=started`; the user reads the code on the listening device and types it into `confirm`. Off-link peers are rejected at accept time. Default capabilities are now `battery` only; file transfer needs separate opt-in on both sides. Shell UI/engine no longer display or auto-compare a client-supplied code. **Verified:** loopback test asserts no code in client output, wrong-code refusal, right-code pairing, battery-only default and explicit peer file enablement; 24 unit + 2 loopback + 130 self-test checks pass. **NOT TESTED:** real second device, phone, Bluetooth/mDNS, or an opened firewall port. |
| M-03 | High | Shell dependencies (`quick-xml`) | OSV/RUSTSEC-2026-0194 and -0195, CVSS 7.5, `quick-xml 0.30.0` via `zbus_xml 4.0.0` / `zbus-lockstep` / `atspi-common` / `accesskit_unix` | High-severity XML parser DoS if hostile XML reaches the parser; B9 judged the runtime path unreachable, but the vulnerable version remained in the lock | **Fixed at source.** Vendored `vendor/zbus_xml` (MIT, source 4.0.0 unchanged except error enum addition) and changed its `quick-xml` dependency to 0.41; added `[patch.crates-io]` in `shell/Cargo.toml`. `shell/Cargo.lock` now contains only `quick-xml 0.41.0`; OSV reports no `quick-xml` advisory. **Verified:** vendored crate compiles; shell check/build passes on host; OSV after-fix scan has 0 High. **NOT TESTED:** full Linux-target build of the shell (target not installed locally; run CI/ISO build). |
| M-04 | High | First-boot wizard account step | `welcome.rs` accepted 4-character passwords, had no confirmation field, and `apply_account` returned `Ok` without change on an installed system; completion stored `Prefs::default()`; privacy Accept did not record anything | Users could believe an account password was set or changed when nothing happened; a weak password could be accepted; social/UX false assurance | **Fixed for the security impact; product gaps remain.** Minimum password is 8 characters; added a Confirm password field with mismatch blocking; completion saves the loaded preferences rather than silently resetting them; privacy Accept records `privacy_accepted = true`. Installer and Calamares now write `/etc/aether/installed`. On an installed marked system the wizard requires the current account name and verifies the password through PAM (`auth::verify_account_password`) instead of claiming to change it; on live it still uses `sudo -n chpasswd` on stdin. `WelcomeState` starts with the real current account name. **Verified:** 393 interaction checks pass including short password, mismatch, valid advance; boot assets and install tests pass. **NOT TESTED:** PAM verification on a real installed system (no new ISO/VM run). **Remaining product gaps:** language, keyboard, Wi-Fi, privacy/AI and appearance choices are still not applied to system configuration; installed account creation is done by the installer, not the wizard. |
| M-05 | Medium | Session logs and failure temp file | `tmpfiles.d` created logs mode `0666`; `aether-session` wrote `/tmp/aether-fail.txt` then root read and appended it to `/etc/issue`; `aether-doctor` ran `chmod 0666` | Any local user could tamper with/fill logs; predictable temp path could be pre-created/symlinked before the root append; diagnostic logs were world-readable/writable | **Fixed at source.** Logs are now `0660 root:aether` (only the live user group can write; installed users fall back to their XDG runtime log). The failure path pipes text directly to `sudo -n tee -a /etc/issue`; the `/tmp` file is gone. Doctor truncation no longer runs `chmod 0666`. **Verified:** shellcheck clean, boot assets pass, 197 checks; `sh -n` passes. **NOT TESTED:** live boot log permissions in a fresh guest. |
| M-06 | Medium | AI runtime download | `ai/scripts/fetch-runtime.py` had no archive SHA-256/byte pin, called dynamic `urllib` URLs and `zipfile.extractall` | A compromised or redirected release asset, or a malicious archive member, could write outside the runtime directory | **Fixed at source.** One asset is pinned by name, byte size (`25,611,578`) and SHA-256 (computed from the existing local runtime archive); URLs must be HTTPS on `github.com` or `huggingface.co`; new `safe_extract` rejects absolute paths, `..`, backslashes, drive/colon names and symlinks, and checks each resolved target stays under the destination. **Verified:** local hash/byte check and extraction self-check pass; changed-file Semgrep 0; py_compile passes. **Note:** the hash is pinned from the local artifact; an independent fetch from GitHub was not re-run in this pass. |
| M-07 | Medium | Aether Connect availability / receive directory | Single-threaded session loop; 16 GB per-file cap; paired device can replace a same-named verified file in `received/` without a per-transfer prompt | One stalled peer can block the listener until timeout; a paired file-enabled peer can consume disk up to the per-file cap or overwrite a same-named received file | **Partly fixed / accepted residual.** Off-link peers are rejected; file transfer is now opt-in on both sides (`battery` only by default), reducing the default exposed surface. The single-threaded listener and per-transfer prompt/disk quota remain open design residuals. **NOT TESTED:** DoS or disk-fill against a live listener. |
| M-08 | Medium | CI and build supply chain | `.github/workflows/gate.yml` used mutable action tags; `bootstrap-debian.sh` fetches rustup via script without a checksum; `build-iso.sh` clones COSMIC repos at version tags | A moved tag/script could change what CI or an optional build path runs | **Mostly fixed.** Pinned `actions/checkout@11d5960a...` (v4), `actions/cache@0057852b...` (v4) and `dtolnay/rust-toolchain@e3de266d...` (stable branch commit) after resolving with `git ls-remote`. Confirmed `build-iso.sh` already uses version tags `epoch-1.12.0` and `1.12.0` (not moving branches); corrected the Stage 4 note. **Residual:** developer bootstrap still downloads `sh.rustup.rs` without a checksum; record as low/medium supply-chain residual for developer hosts, not the ISO build. |
| M-09 | Low | AI local server and AppArmor | llama-server binds `127.0.0.1` with no local auth; `ai/packaging/apparmor/usr.bin.aether-ai` names `/usr/bin/aether` and is not installed by the live build | Any local process can consume local model CPU; AppArmor does not confine the AI daemon in the image | **Open / residual.** Loopback-only binding is the correct network boundary; no authentication added. AppArmor profile packaging/path mismatch remains **NOT TESTED** and effectively absent unless installed and fixed. |
| M-10 | Low | QA test helpers | `qa-b2.py` line 274 default login and QA drivers repeated live credentials/boot arguments | Hardcoded live credentials lived in test scripts and were a true Semgrep secret warning; stale tests could mask the live credential fix | **Fixed at source.** Removed `user-password=aether` from QA boot arguments and hardcoded live passwords from drivers; QA helpers read `AETHER_QA_PASSWORD`/`AETHER_QA_USER` and return failure without a test image credential. **NOT TESTED:** QA scripts were not run; the new live image has no password, so serial-login QA scripts need rework or a separate test image before live QA can run again. |
| M-11 | Low | Calamares shell process | `shellprocess.conf` expanded `${USER}` unquoted into a shell command string | Relied on Calamares username validation to prevent shell interpretation | **Fixed at source.** `shellprocess.conf` now passes `"${USER}"` quoted. **Verified:** `tests.test_install` passes (11 tests). |
| M-12 | Info | Firewall/AppArmor management | Default nftables drops unsolicited inbound; mDNS allow set exists; shell has no firewall-rule UI; AppArmor only enabled if present | Operational gap, not a bypass: users cannot open/close a trusted port from Aether Settings, and app confinement is thin | **Open gap, recorded.** Firewall default-deny remains; no firewall UI or Aether AppArmor profile was added in this security pass. |

## Dependency advisories after fixes

From `osv-results-after-fix.json`: 9 package entries, 0 Critical, 0 High, 1 Medium, 8 Unknown.

- `services/aether-connect`: `snow 0.10.0` RUSTSEC-2026-0626, CVSS 4.8 (fixed upstream 0.10.2). **Open medium, mitigated.** The service pins `=0.10.0`; the WSL ISO build host has rustc 1.85.1 and B9 recorded the fixed release requires rustc 1.87, so the pin was not bumped in this pass. Mitigations: one fresh Noise IK handshake per connection dropped on error (no chosen-input retry), listener is short-lived/opt-in, pending entries expire after 120 s and cap at 32, wrong codes are delayed and server-authoritative, pairing now requires the listener's random code, and file transfer is opt-in. Next step: upgrade the build toolchain and bump snow to 0.10.2/0.10.3 before release qualification.
- `curve25519-dalek 4.1.3` RUSTSEC-2026-0620 (both lock files): AVX-512-only backend bug; current stable builds do not compile that backend, X25519 is unaffected. **Open low**; fixed only through the same toolchain/dependency refresh.
- Unmaintained crates: `chrono 0.4.45`, `paste 1.0.15`, `ttf-parser 0.25.1`, `zbus_names 3.0.0`, `zvariant 4.2.0`, `zvariant_derive 4.2.0` (8 entries). **Open informational**; no known exploit, from the pinned egui/accesskit stack.

## Batch 6 runtime verification (19 December 2026)

- Fresh image: `dist/aetheros-0.0.1-amd64.iso`, 1,413,529,600 bytes, SHA-256
  `179c912f6c86596af0594995ee87bf0bde8bce19562b06826cc1a8351b1b5fad`.
- **M-01 live credential:** `check-iso` confirms no `user-password=` in boot
  entries; live QA shows account locked (`aether L`) before the wizard, greetd
  active, wizard sets a yescrypt hash, and the password persists after reboot.
- **M-03 Linux target:** shell and Aether Connect built in WSL with vendored
  `quick-xml 0.41`; clean-clone gate passed 31/0/1; OSV still has no
  `quick-xml` advisory.
- **M-04 live wizard:** six steps complete through QMP input; state saved;
  wizard stays closed after reboot. **Installed PAM path is BLOCKED:** the
  installed text login appeared, but QMP keys did not register in two input
  configurations; installed PAM wrong/right feedback and reboot state were not
  verified. `qa-install.sh --only uefi` reached `greetd is active` after
  installing and booting the disk (14 checks passed) before the wrapper
  stopped with no exit code and NUL-corrupted log tail.
- **Branding and boot:** Debian boot splash/labels were replaced with AetherOS
  artwork (`config/bootloaders/splash.svg` plus
  `0500-aether-boot-branding.hook.binary`); UEFI boot menu and desktop are
  AetherOS. VT2 recovery console still shows the kernel's Debian packager
  suffix in the login line.
- **QA-only serial autologin:** gated on `aether.qa=1`; needs the working VT2
  agetty shape (no login option override) because the locked live account
  rejects `login -f` after the stock override. Installed finish scripts remove
  it; runtime removal was not completed because installed QA is blocked.
- **Residual dependency risk is unchanged:** `snow 0.10.0` RUSTSEC-2026-0626
  (medium; rustc 1.85.1), `curve25519-dalek` low and unmaintained crates.
- M-05 runtime log permissions were not separately measured in Batch 6.

## What remains NOT TESTED or incomplete

- Batch 6 verified the live and UEFI desktop paths; the installed wizard/PAM path is BLOCKED and installed cleanup/state runtime checks were not completed. M-05 live/installed log-permission behaviour is source- and unit-checked only.
- No physical hardware, Secure Boot/MOK enrollment, suspend/resume, audio/network/GPU hardware, or production signing keys were tested.
- Aether Connect real two-device, phone, Bluetooth, mDNS, firewall-opened-port and DoS behaviour remain **NOT TESTED**; only loopback and unit tests ran.
- Linux-target shell compilation with the vendored `quick-xml 0.41` path was not run on this host; CI/ISO build must confirm it.
- M-04 still has non-security functional gaps: wizard language/keyboard/Wi-Fi/privacy/AI/appearance choices are not applied to system configuration.
- M-07, M-08 developer bootstrap checksum, M-09 AppArmor/AI local auth, and M-12 firewall UI remain residual or open.
- Live media still auto-logs in the live user (desktop and VT2) with live-only passwordless sudo so installation/rescue work without a credential; the installed system removes the passwordless rule and locks root. This is the designed live-media trust model, not a shipped password, but it means physical access to a booted live ISO is root-equivalent.

## Stage 5 done-when

The report is delivered in this file and the final response. All Critical and High findings (M-01, M-02, M-03, M-04 security impact) have source fixes with regression checks and fresh scan evidence, with the explicit caveats above that no rebuilt image, Linux-target build, or hardware was available to test them end to end. No finding is marked verified beyond what the listed commands actually showed.
