# AetherOS security audit — manual review (21 December 2026)

Run: `prj_2e1b7ef29440bd7c283d` (Convio security audit, stage 4)
Branch: `mission/aether-os-2026-12` at `8cef926` (baseline), plus this audit's docs.
Scope and map: `docs/SECURITY_AUDIT_SCOPE_2026-12-21.md`,
`docs/SECURITY_AUDIT_MAP_2026-12-21.md`.

This is a hand review of the current tree for logic, authorisation, input,
cryptography and configuration issues that the scanners in Stage 3 could not
see. Prior-audit residuals in `SECURITY-REVIEW.md` were rechecked against the
current code. The protected AI tree (`ai/**`, `shell/src/ai_client.rs`,
`shell/src/screens/assistant.rs`, AI docs) was read only and not edited.

> **Stage 5 update:** MR-01–MR-07 fixes and their after-fix evidence are recorded
> in the 21 December 2026 section of `SECURITY-REVIEW.md`. The working tree also
> wires the local account module into the shell UI (`app.rs`,
> `screens/accounts.rs`); MR-05 was re-reviewed as a local profile boundary, not
> PAM, and its guards were applied.

## 1. Coverage of the high-risk areas

| # | Area | What was inspected | Result |
| --- | --- | --- | --- |
| 1 | Local privilege boundary and live media | `build/live/config/hooks/live/0100-aether-branding.hook.chroot`, `0200-aether-defaults.hook.chroot`, `usr/bin/aether-session`, `usr/bin/aether-doctor`, `usr/lib/aether/greeter`, `shell-loop`, `shell/src/screens/welcome.rs`, `shell/src/auth.rs` | Live account is locked (`!`) but auto-logged in on VT1/VT2 with live-only `NOPASSWD: ALL`; that is the documented live-media trust model. Installed paths remove `NOPASSWD`, lock root and route wizard verification through PAM (`aether-shell`). `chpasswd` is stdin-only. One input-validation defect found (MR-04, newline in wizard password). No installed-system privilege bypass found. |
| 2 | Installer, rescue and Calamares | `usr/bin/aether-installer`, `usr/bin/aether-rescue`, `usr/lib/aether/calamares-post.sh`, `usr/bin/aether-installer-launcher`, `etc/calamares/modules/*.conf`, `settings.conf` | Disk validation, live-medium refusal, mounted-disk refusal, typed confirmations, fixed argv, LUKS2 passphrase on stdin, sudoers cleanup and root lock all hold. `shellprocess.conf` keeps `${USER}` quoted (prior M-11). Rescue is root-only with typed confirmations; its arbitrary absolute backup target is an accidental-destruction risk, recorded as low residual (MR-08). |
| 3 | Shell privileged helpers and command execution | `shell/src/store.rs` + `support.rs`, `dev.rs`, `gaming.rs`, `integration.rs`, `apps.rs`, `fileops.rs`, `trash.rs`, `extensions` call path, `shell/src/shell_ipc.rs` | Package IDs, remote names and search terms are validated (no leading `-`, bounded character set, max length); privileged calls use fixed argv through `pkexec`/root with no shell string. `.desktop` Exec parsing/launch and trash/rename/delete path checks hold. No shell interpolation or option injection found. |
| 4 | Update and extension trust | `shell/src/updates.rs`, `extrepo.rs`, `weather.rs`, `build/live/config/hooks/live/0200-aether-defaults.hook.chroot` (`sysupdate` transfer) | Ed25519 strict verification and SHA-256 checks are applied before staging/installing; bad signature/hash refusals pass tests. `systemd-sysupdate` is `Verify=true` with a placeholder `.invalid` source, so it fails closed. Two hardening gaps found: unbounded `curl` output buffered before the size check (MR-03), and `version`/`pending.txt` path components are not validated inside the local update store (MR-06). |
| 5 | File and archive handling | `shell/src/fileops.rs`, `trash.rs`, archive-related code, `shell/src/apps.rs` | No product archive-extraction path was found in the shell; copy/move/delete use collision-safe destinations and undo; trash validates names and refuses traversal in `delete_forever`. Browser downloads are classified/labelled and never auto-extracted or auto-run by the shell. No new finding. |
| 6 | Network service (`aether-connect`) | `services/aether-connect/src/{server,transport,transfer,naming,state,discovery,main}.rs`, `Cargo.toml`, `Cargo.lock` | Noise IK (`Noise_IK_25519_ChaChaPoly_BLAKE2s`), per-connection handshake, frame cap 65,535, read/write timeouts, off-link peer rejection, random server-side 6-digit pairing code, 5-attempt limit, 120 s TTL, 32 pending cap, battery-only default capabilities, O_NOFOLLOW receive `.part` writes, digest verification and 0600/0700 state permissions all hold. Findings: `snow 0.10.0` advisory (MR-01), client-fetch missing `MAX_FILE_SIZE` enforcement (MR-02). Residual M-07 (single-threaded listener, same-name replacement by a file-enabled paired peer) remains open by design. |
| 7 | Browser / Zen-Lite | `shell/src/browser.rs`, `browser/support.rs`, `shell/src/screens/browser.rs` | URL parsing prefixes targets and rejects option-like input; launch uses argv (no shell); open-url/apply-prefs/clear-cache require confirmation; cache clear targets only `<profile>/cache2`; profile selection only reads `prefs.js`/`user.js`; AI grants refuse private tabs and do not expose cookies/passwords. `file://` is accepted as an explicit URL scheme, matching the browser's own URL handling. No new finding. |
| 8 | December code (calendar, AI client, power, welcome) | `shell/src/calendar.rs`, `shell/src/ai_client.rs` (read-only), `shell/src/power.rs`, `shell/src/screens/welcome.rs`, `shell/src/tasky.rs` | Calendar validates dates/times, caps title/notes, atomic temp+rename save and preserves damaged files. AI client accepts loopback hosts only, caps request/read timeouts, but reads reply to EOF (local-only residual, protected file, MR-11). Power sysfs writes are clamped and target fixed sysfs paths. Tasky has no subprocess/shell path. Welcome account defect MR-04. |
| 9 | Logging and secrets | `aether-session`, `aether-doctor`, `aether-rescue`, `tmpfiles.d/aether-session.conf`, live hook, logs in `release/**`, QA scripts | Prior M-05 fix holds: logs are `0660 root:aether`, failure text is piped to `tee`, no predictable `/tmp` failure file. Session/doctor logs contain host/GPU details, not credentials; rescue logs are admin-only. QR/QA scripts were scanned in Stage 3 (no live secrets; one stale historical snapshot password, non-shipped). No new secret exposure found. |
| 10 | Supply chain and CI | `.github/workflows/gate.yml`, `scripts/bootstrap-debian.sh`, `build` scripts, both lock files, `args` in workflows | Workflow actions are pinned by commit SHA (prior M-08 still holds). Both lock files were scanned by OSV in Stage 3. `snow` is the only actionable advisory (MR-01); unmaintained crates and the rustup bootstrap checksum residual remain tracked. |
| 11 | AI boundary (read-only) | `shell/src/ai_client.rs`, `shell/src/screens/assistant.rs`, AI inventory listing | Shell AI traffic is loopback HTTP only with no cloud fallback and no redirects; prompts are not passed to a shell. No edits were made to protected AI files. `ai/` scanner findings remain as triaged in Stage 3 (none actionable without editing protected code). |

## 2. Findings from manual review

Severity uses the prior audit's scale. Status is what this stage established;
fixes are carried to Stage 5 (Report and fix).

| ID | Severity | Area | Evidence | Impact | Suggested fix / status |
| --- | --- | --- | --- | --- | --- |
| MR-01 | Medium | Aether Connect dependency | `services/aether-connect/Cargo.toml` pins `snow = "=0.10.0"`; OSV RUSTSEC-2026-0626 / GHSA-hxgq-9wwm-g797 (CVSS 4.8), fixed in 0.10.2 | Handshake error rollback can cause unauthenticated DoS and leak a sealed public key on the opt-in listener | **Open, carried from Stage 3.** Bump pin and lockfile to a fixed 0.10.x in Stage 5 and rerun build/tests; if MSRV blocks it, record the toolchain requirement honestly. |
| MR-02 | Medium-Low | Aether Connect file transfer | `services/aether-connect/src/transfer.rs::client_fetch` parses `total` from the peer's `READY` reply and only checks `offset <= total`; it never applies `MAX_FILE_SIZE` (16 GiB) on the receiving client. `serve_fetch` and `serve_send` do enforce it. | A paired peer with the `files` capability can declare an enormous `total` and stream past the 16 GiB cap, filling the receiver's disk (`received == total` is the only stop condition). Requires an already-paired, file-enabled peer. | **Confirmed.** Enforce `total <= MAX_FILE_SIZE` (and sane `offset`) in `client_fetch` before opening the `.part` file; add a unit/loopback regression check. Variant check: `client_send`, `serve_send` and `serve_fetch` already bound size; no other transfer path found. |
| MR-03 | Low | Extension repository and weather `curl` | `shell/src/extrepo.rs::curl` and `shell/src/weather.rs::curl` use `Command::new("curl").output()` and compare `stdout.len()` only after curl exits. `MAX_BYTES` is 512 KiB in extrepo; weather has no pre-check. `--max-time` is set (20 s / 15 s), but a fast local/misbehaving server can return a very large body first. | User-initiated fetch can spike shell memory; no integrity bypass because signed index/hash verification still applies. | **Confirmed.** Add curl `--max-filesize` (512 KiB for extrepo; a fixed cap for weather) so the transfer aborts before buffering beyond the limit; keep the post-check as defence in depth. Variant search found no other non-AI `curl` wrapper in `shell/src`. |
| MR-04 | Low | First-run wizard password input | `shell/src/screens/welcome.rs::validate_password` checks only character count; `apply_account` writes `"{name}:{password}\n"` to `sudo -n chpasswd` on live media. A newline or other control character passes validation and is interpreted by `chpasswd`'s line format. | Malformed password (won't match later) and possible injection of additional `chpasswd` lines. On live media the user already has passwordless root sudo, so this does not cross a privilege boundary; installed systems use PAM verification and do not call `chpasswd`. The text installer already rejects all whitespace. | **Confirmed.** Reject control characters (at least `\n`, `\r`, `\0`) in wizard `validate_password`; keep tests for mismatch/short password. Variant check found `chpasswd` only in the installer (whitespace-rejecting) and this wizard. |
| MR-05 | Low | Unwired local accounts module | `shell/src/accounts.rs`: SHA-256 repeated 20,000 times with a non-CSPRNG salt; `remove(id, "")` skips `verify` whenever the supplied password is empty; `set_initial_password` overwrites any account's password without checking it has none. | If this module is wired into a real sign-in boundary later, it would allow password reset/removal without the current password and weak offline hashing. Review-time note: `screens/accounts.rs` appeared unwired at `8cef926`; Stage 5 found the working tree wires it into the shell as a local profile sign-in/user menu, separate from PAM (`auth.rs`), greetd and OS sessions. Guards were added; the weak KDF remains a local-UI residual. | **Fixed guards; KDF residual accepted.** `remove` verifies whenever the account has a password; `set_initial_password` only accepts passwordless accounts; first-run setup uses an internal `sync_verified_password` after PAM/system verification. The SHA-256 KDF remains a local-profile residual, not an OS authentication boundary; migrate to Argon2id before it gates privileged actions. |
| MR-06 | Low | Local update store path handling | `shell/src/updates.rs`: `parse_packages` rejects `/`, `\`, `..` in `file` but not in `version`; `fetch`/`promote` build paths from `version`; `pending()` reads `version`/`file`/`sha256` from `pending.txt` with no validation and `apply()` joins them into `ready/` and the install dir. No current caller elevates this store. | A local write to the user's update store (or a signed channel with a crafted version) can cause `apply`/`promote` to write outside the intended ready directory or remove an unintended directory. Same-user only today; would matter if wired to a privileged updater. | **Confirmed.** Validate version/file components (plain slashes-free names, no `..`) and 64-hex `sha256` in both `parse_packages` and `pending()`. Variant check: `extrepo` already restricts file names; `systemd-sysupdate` uses a fixed pattern and `Verify=true`. |
| MR-07 | Low | Greeter wrapper marker | `build/live/config/includes.chroot/usr/lib/aether/greeter`: when `XDG_RUNTIME_DIR` is unset it uses `/tmp` for `AETHER_GREETER_OK` (`/tmp/aether-greeter-ok`). greetd normally sets `XDG_RUNTIME_DIR`; a manually launched greeter or a broken service environment falls back to `/tmp`. | A local user can pre-create the marker in sticky `/tmp`, causing a quickly-crashed greeter to be treated as a successful sign-in and skipping the renderer/agetty fallbacks (graphical sign-in DoS, not privilege escalation). | **Confirmed low.** Use a private `mktemp -d` runtime directory for the marker (0700, cleaned on exit) instead of falling back to `/tmp`. |
| MR-08 | Low | Rescue backup/collect targets | `build/live/config/includes.chroot/usr/bin/aether-rescue`: `backup_user_data` accepts any absolute path outside `/home` (e.g. `/etc`, `/usr`) as the rsync target; `collect_logs` writes fixed files into a user-supplied root directory and follows existing symlinks there. | Root-operated recovery tool only; a mistyped target or malicious symlink inside a chosen export directory can overwrite files outside the intended backup/log folder. Requires an administrator to run the rescue menu and confirm. | **Accepted low residual** unless Stage 5 fixes it cheaply (restrict backup target prefixes to `/media`, `/mnt`, `/run/media`; use a fresh temp dir for logs). Not a privilege boundary bypass. |
| MR-09 | Info | Aether Connect listener limits | `server.rs` accepts and handles one session synchronously; `serve_send` replaces an existing same-named received file after digest verification. | Prior M-07 residual: a stalled on-link handshake can delay other peers until the 10 s handshake timeout; a file-enabled paired peer can replace a same-named received file. Mitigated by off-link rejection, opt-in `files`, short handshake timeout, read/write timeouts and digest check. | **Open/design residual**, unchanged. No code change planned in this pass. |
| MR-10 | Info | AI client reply buffering | `shell/src/ai_client.rs::request` reads the loopback HTTP reply to EOF with no byte cap (read timeout 180 s for completions). | A local process that can bind the loopback AI port can return a large reply and consume shell memory. Same-user local boundary; protected AI file, read-only. | **Open residual, protected file — no edit.** Recorded for the AI owners. |
| MR-11 | Info | AppArmor and firewall management | Prior M-09/M-12 residuals: no custom Aether AppArmor profile; firewall default-deny exists but no shell rule editor; AI AppArmor path mismatch. | Confinement and user-facing port control remain thin; no bypass of the default-deny nftables policy found. | **Open product gap**, unchanged. |

## 3. Prior-audit residuals rechecked

- **M-01/M-04/M-05/M-11 fixes are present** in the current tree. No regression
  found in the live password removal, PAM wizard path, session log permissions
  or quoted Calamares shellprocess command.
- **M-07** remains open (see MR-09). **M-08** developer bootstrap checksum
  residual remains. **M-09/M-12** remain (MR-11). **M-10** stale release
  snapshot remains non-shipped and is not a current secret.
- **`snow 0.10.0`** remains the one real dependency advisory (MR-01). Prior
  `quick-xml` remediation (only 0.41 in the lock) still holds.

## 4. Limits

- No Linux runtime, VM, ISO, hardware, Secure Boot, network peer or deployed
  backend was available on this Windows host. Runtime behaviour of installers,
  PAM, firewall, AppArmor and Aether Connect was not exercised; only source,
  static checks, unit tests and earlier evidence were reviewed.
- Semgrep OSS does not provide Rust/shell taint analysis and Trailmark/`uv`
  were unavailable, so the hand review above is the primary evidence for Rust
  logic and path issues.
- Protected AI files were not modified. Tasky was reviewed under the stated
  exception and had no subprocess path found.

## 5. Stage 4 done check

All eleven high-risk areas in the map have been reviewed by hand. Issues MR-01
through MR-07 are carried to Stage 5 for ranking and fixes; MR-08 through MR-11
are recorded as low/info residuals with reasons.
