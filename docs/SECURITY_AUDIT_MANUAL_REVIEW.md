# Aether OS — Security Audit Stage 4: Manual Review

Date: 2026-12-19
Run: `prj_e736bf0639a2f96fe0c6`
Stage 5 status: see `SECURITY-REVIEW.md` for fixes, verification and residual risks.
Baseline: branch `mission/aether-os-2026-12`

This stage reviews the high-risk paths found in the Stage 2 map by hand.
It does not replace runtime, hardware, or penetration testing. Results from QEMU-only checks are marked as such. Physical hardware, Secure Boot and MOK enrollment remain **NOT TESTED**.

## Scope reviewed by hand

- Live image and boot: `build/live/auto/config`, `build/live/config/hooks/live/0100-aether-branding.hook.chroot`, `build/live/config/hooks/live/0200-aether-defaults.hook.chroot`, live-config credentials and autologin.
- Session and failure handling: `build/live/config/includes.chroot/usr/bin/aether-session`, `aether-doctor`, `etc/tmpfiles.d/aether-session.conf`, PAM `/etc/pam.d/aether-shell`, rescue `aether-rescue`.
- Installer: `aether-installer`, Calamares module configs and `usr/lib/aether/calamares-post.sh`.
- First-boot wizard and shell: `shell/src/screens/welcome.rs`, `shell/src/app.rs`, `shell/src/auth.rs`, `shell/src/prefs.rs`.
- Local services and privileged operations: `shell/src/store.rs`, `terminal.rs`, `clipboard.rs`, `library.rs`, `extrepo.rs`, `updates.rs`, `network.rs`, `connect/engine.rs`.
- Aether Connect: `services/aether-connect/src/server.rs`, `main.rs`, `naming.rs`, `transfer.rs`, `transport.rs`.
- AI runtime and tools: `ai/aether_ai/local_server.py`, `netguard.py`, `policy.py`, `runtime.py`, `inference.py`, `ai/scripts/fetch-runtime.py`, `ai/packaging/`.
- Build and supply chain: `scripts/build-iso.sh`, `scripts/bootstrap-debian.sh`, `.github/workflows/gate.yml`, dependency lock files, AppArmor profile, firewall defaults.
- Prior review context: `SECURITY-REVIEW.md`, `docs/THREAT_MODEL.md`, `docs/SECURE_BOOT_SIGNING.md`.

## Existing controls that held up

- The installed text installer and Calamares post script remove the live passwordless sudoers rule, lock root, and remove the live user when a different user is created. They validate usernames, hostnames and passwords (installer minimum 8 characters). Secrets are read from stdin, not from the process list.
- The rescue tool uses typed confirmations, refuses `fsck` on mounted filesystems, and does not use `eval`.
- Aether Connect uses Noise IK (`Noise_IK_25519_ChaChaPoly_BLAKE2s`), bounded frames, handshake/session timeouts, verified hashes and sizes, O_NOFOLLOW `.part` files, safe file names, and 0700/0600 state files.
- Update and extension indexes are Ed25519-verified over exact bytes, and package hashes are checked before use. File names reject path traversal.
- The AI daemon keeps inference local: llama-server is started with `--host 127.0.0.1`, the HTTP client rejects non-loopback hosts, and the runtime has no cloud-provider fallback. The netguard is explicitly a process-local socket guard, not a firewall.
- The default nftables policy drops inbound traffic except the mDNS allow set. Shell command use is limited: the terminal intentionally runs user commands; clipboard helpers use fixed command strings; software-store commands use fixed argv.
- The AI policy rejects model-supplied approvals, binds approval tokens to the argument hash, and makes tokens single-use.

## Findings

Severity uses Critical / High / Medium / Low / Info. A finding is a risk found by review. It is not a claim that an exploit was run.

| ID | Severity | Area | Summary |
| --- | --- | --- | --- |
| M-01 | Critical | Live credentials | The live ISO ships a fixed password (`aether`), passwordless sudo, autologin, and password hints in boot arguments, issue files and test scripts. |
| M-02 | High | Aether Connect pairing | The pairing code is computed from public handshake data and sent to the client, so a network peer can self-pair. `files` is enabled by default and the listener binds all interfaces. |
| M-03 | High | Shell dependencies | `quick-xml 0.30.0` has high-severity DoS advisories via `zbus_xml`/`zbus`; several crates are unmaintained. |
| M-04 | High | First-boot wizard | On an installed system the account step calls a live-only function that returns success without creating or changing an account. The wizard accepts 4-character passwords, has no confirmation field, and does not apply language, keyboard, privacy, appearance or AI choices. |
| M-05 | Medium | Session logs and failure path | Session and doctor logs are mode 0666. The session failure path writes a predictable `/tmp/aether-fail.txt` that root reads and appends to `/etc/issue`. |
| M-06 | Medium | AI runtime download | `fetch-runtime.py` downloads a llama.cpp archive without a pinned SHA-256 and extracts it with `zipfile.extractall`, which has no path-traversal filter. |
| M-07 | Medium | Aether Connect availability | One unauthenticated connection blocks the single-threaded listener; a paired peer can fill disk up to 16 GB and replace files in the receive directory without a per-transfer prompt. |
| M-08 | Medium | CI and build supply chain | GitHub Actions are referenced by mutable tags; `build-iso.sh` clones desktop-portal source from a moving branch; bootstrap fetches rustup without a checksum. |
| M-09 | Low | AI daemon local exposure | The local inference HTTP server has no authentication and is reachable by any local process. The shipped AppArmor profile is not installed and names `/usr/bin/aether`, while packaging uses `aether`. |
| M-10 | Low | Live test credentials | QA scripts and tests contain hardcoded live credentials and boot arguments that mirror the shipped live default. |
| M-11 | Low | Calamares shell process | `shellprocess.conf` expands `${USER}` into a shell command string. Calamares username validation reduces the risk, but quoting the value is safer. |
| M-12 | Info | Firewall/AppArmor management | The firewall allow set exists but the shell has no working control to add or remove rules. AppArmor is enabled only if present; no Aether-specific profile is installed by the live build. |

### M-01 — Fixed live credentials and passwordless root escalation (Critical)

Locations:
- `build/live/auto/config` lines 35-36: `username=aether user-password=aether` in live and failsafe boot arguments.
- `build/live/config/hooks/live/0100-aether-branding.hook.chroot`: creates `aether` with a fixed SHA-512 password hash of `aether`, writes `aether ALL=(ALL) NOPASSWD: ALL`, enables greetd autologin as `aether`, enables VT2 getty, and prints an auto-login banner.
- `build/live/config/includes.chroot/usr/bin/aether-session`: failure text prints `Log in as aether, password aether`.
- `scripts/qa-b2.py`, `qa-first-boot.sh`, `qa_install_driver.py`, `qa_perf_driver.py`, and `tests/test_rescue.py`: repeat the live credential and boot argument.
- `scripts/check-boot-assets.sh`: asserts that the live password is set.

Impact: anyone who boots the ISO gets a local account, passwordless sudo, and root control of the live system and any attached disks. The password is public and is not a secret. This violates the production prompt's rules against shipped default credentials and exposed root access. The installed system removes the live sudoers rule and sets a new password, but the live ISO is still an open root environment for installation and rescue.

Variants: the same credential appears in the issue banner, session failure banner, QA drivers and a rescue test fixture. Fixing only the hash or only the boot argument is not enough.

### M-02 — Aether Connect pairing can be completed by the peer (High)

Locations:
- `services/aether-connect/src/server.rs`: PAIR computes the code with `pairing_code(handshake_hash, client_pub, local_pub)` and sends `code=...` to the client. CONFIRM compares the client-sent code with the same computed value. No server-side user approval exists.
- `services/aether-connect/src/naming.rs`: `default_enabled()` returns `battery` and `files`; the pairing code is a SHA-256 derivation of handshake data and both static keys modulo 1,000,000.
- `services/aether-connect/src/main.rs`: `cmd_pair` requires the server reply and prints it to the user; `cmd_confirm` sends the code back.
- Listener binds TCP and UDP `0.0.0.0` (`server.rs`).

Impact: a host on the same network can complete the handshake, compute the same code, confirm pairing and save itself as a paired device. The default `files` capability then allows file push and replacement into the receive directory. The pairing code proves possession of the transcript, not approval by a person at the server.

Mitigating controls: the default firewall drops unsolicited inbound connections; the server is only useful when a user starts it or opens the port; file names are restricted and received data is hash-verified. Those controls do not fix the pairing design.

### M-03 — Shell dependency advisories and unmaintained crates (High)

Locations: `shell/Cargo.lock`, `services/aether-connect/Cargo.lock` (OSV-Scanner Stage 3 evidence).

- `quick-xml 0.30.0`: RUSTSEC-2026-0194 and RUSTSEC-2026-0195, CVSS 7.5, reached through `zbus_xml 4.0` / `zbus 4.4` and Linux accessibility. Fixed in 0.41.0, which is an API break for the current chain.
- `curve25519-dalek 4.1.3`: RUSTSEC-2026-0620. The AVX-512 bug does not affect X25519; fixed in 5.1.0.
- `snow 0.10.0` in Aether Connect: RUSTSEC-2026-0626, CVSS 4.8, fixed in 0.10.2; `Cargo.toml` pins `=0.10.0`.
- Unmaintained crates: `chrono 0.4.45` (direct), `paste 1.0.15` (Windows accesskit), `ttf-parser 0.25.1` (egui), `zbus_names 3.0.0`, `zvariant 4.2.0`, `zvariant_derive 4.2.0` (accesskit_unix/zbus).

The quick-xml advisories matter because malformed D-Bus introspection XML is parsed by the accessibility stack in the desktop session. A fix needs a compatible zbus/accesskit update or a patched dependency, not only a lock-file bump.

### M-04 — Wizard success does not mean account or settings are applied (High)

Locations:
- `shell/src/screens/welcome.rs`: `apply_account` only changes the live account with `sudo -n chpasswd`; on a non-live system it returns `Ok` without creating or changing anything. The account step accepts a 4-character password and has no confirmation field.
- Completion stores `Prefs::default()` to the default path and ignores the language, keyboard, Wi-Fi, privacy, AI and appearance selections.
- `shell/src/app.rs`: `welcome_open` is true when no state path is supplied or the default prefs file is missing; `Cmd::Welcome` closes the wizard. This gives a one-time lifecycle on a clean install, but it records completion without proving mandatory steps succeeded.
- Privacy step: the accept action does not set a real privacy state.

Impact: on an installed system the wizard can report a successful account step while leaving the installer-created account and password unchanged. Users get no real account recovery from the wizard, weak passwords are accepted, and most selections are decorative. This is both a correctness and a security issue: a setup flow that claims to create credentials but does nothing can leave the user with credentials they did not intend.

Live mode: the wizard can run `chpasswd` for `aether` because the live sudoers rule is passwordless. That path hardens the live password only; it does not create a user.

### M-05 — World-writable logs and predictable root temp file (Medium)

Locations:
- `build/live/config/includes.chroot/etc/tmpfiles.d/aether-session.conf`: `/run/aether-session.log` and `/run/aether-doctor.log` mode `0666`.
- `build/live/config/includes.chroot/usr/bin/aether-session`: writes the log if it is writable; on failure writes `/tmp/aether-fail.txt` and runs `sudo -n sh -c 'cat /tmp/aether-fail.txt >> /etc/issue'`; the fallback path sleeps forever if the root shell cannot start.
- `build/live/config/includes.chroot/usr/bin/aether-doctor`: runs `sudo -n sh -c ': > /run/aether-doctor.log && chmod 0666 ...'`.

Impact: any local process can rewrite or fill the session and doctor logs, and can pre-create `/tmp/aether-fail.txt` (for example as a symlink) before the root append reads it. The log write also runs as root through a shell, so the temp path is the part that crosses a privilege boundary. The infinite sleep fallback hides failures and can strand a user on a blank console instead of presenting recovery.

Mitigating controls: a symlink read from `/tmp` only appends file content to `/etc/issue` (information disclosure, not code execution), and only when the session failure path runs with passwordless sudo available. The log files are diagnostic, not authentication data.

### M-06 — Unpinned AI runtime archive and unsafe extraction (Medium)

Locations: `ai/scripts/fetch-runtime.py` lines 68 and 83 use dynamic `urllib` URLs (Semgrep warnings), fetch a llama.cpp release archive, and call `zipfile.extractall` without filtering member paths. The llama.cpp tag (`b13004`) and model SHA-256 are pinned; the archive hash is not.

Impact: a compromised GitHub release asset, a redirected download or a malicious archive member could write outside the runtime directory. The release host and tag are fixed in code, so this is a supply-chain integrity gap rather than an unauthenticated remote attack.

Note: the Semgrep warnings are "dynamic urllib" rules. The URLs are constructed from fixed release coordinates, so they are not classic user-input SSRF. The real risk is the missing hash pin and zip-slip extraction.

### M-07 — Aether Connect availability and receive-directory replacement (Medium)

Locations: `services/aether-connect/src/server.rs` (single-thread session loop), `transfer.rs` (16 GB cap, O_NOFOLLOW `.part`, final-file replacement after hash verification), `main.rs` (state and outbox handling).

Impact: while the listener runs, one peer that opens a handshake and stalls can block other pairings until the 10-second handshake timeout, and a malformed or slow peer can hold the session slot for the 60-second session timeout. A paired device with `files` can send files without a per-transfer prompt; verified files replace an existing file of the same safe name in the receive directory. Disk space is bounded only per file (16 GB), not across a session. No files were observed to escape the receive directory because names use `is_safe_name` and the outbox is canonicalized.

### M-08 — CI and build supply chain uses mutable references (Medium)

Locations:
- `.github/workflows/gate.yml`: `actions/checkout@v4`, `dtolnay/rust-toolchain@stable`, `actions/cache@v4`.
- `scripts/build-iso.sh`: clones `https://github.com/pop-os/cosmic-epoch.git` and `https://github.com/pop-os/xdg-desktop-portal-cosmic.git` at a moving branch when the COSMIC path is built. Core Aether shell/connect binaries are built from this repository and compared by SHA-256, which limits the impact to the optional portal/cosmic path.
- `scripts/bootstrap-debian.sh`: downloads `https://sh.rustup.rs` and runs it without a checksum. This is a developer bootstrap script, not the live image build.

Impact: a moved tag or branch can change what CI or the optional desktop-portal build runs. The ISO build itself records SHA-256 checksums for the shell and Aether Connect binaries it installs.

### M-09 — AI local server and AppArmor coverage (Low)

Locations: `ai/aether_ai/local_server.py` (`ServerProcess.start` passes `--host 127.0.0.1`; the client pins loopback), `ai/packaging/apparmor/usr.bin.aether-ai`, `ai/packaging/`.

The server is loopback-only, which is the right boundary, but it has no per-process authentication; any local process can send prompts and consume CPU. The AppArmor profile is not installed by the live build and its executable name (`/usr/bin/aether`) does not match the packaging command (`aether` / `aether-ai`). AppArmor runtime policy for the AI daemon is therefore **NOT TESTED** and effectively absent unless an operator installs and fixes it.

### M-10 — Hardcoded live test credentials (Low, test-only)

`scripts/qa-b2.py` line 274 and the QA drivers repeat the live login. These are host test helpers, not shipped applications, but they keep the weak live credential alive in test configuration and are a true-positive Semgrep secret warning. They must change together with M-01, not be treated as a false positive.

### M-11 — Calamares shell process expansion (Low)

`shellprocess.conf` runs `/usr/lib/aether/calamares-post.sh ${USER}` as a shell command string. The post script uses the argument safely, and Calamares validates usernames, but the expanded value should be quoted and passed as one argument to avoid relying on validation in another component.

### M-12 — Firewall and AppArmor management (Info / gap)

`0200-aether-defaults.hook.chroot` enables nftables with a default-deny inbound policy and an mDNS allow set, and enables AppArmor only if present. The live build does not install a profile for the shell or Aether Connect. The shell has no firewall-rule control that corresponds to the allow set. This is a functional gap, not a discovered bypass; the default firewall still blocks unsolicited inbound traffic.

## Reviewed code with no confirmed issue

- `shell/src/auth.rs` and `etc/pam.d/aether-shell`: PAM account authentication, empty password refused, 5 failures then 30-second cooldown.
- `shell/src/extrepo.rs`: Ed25519 signature check over exact index bytes and package SHA-256; file names restricted. It allows `http://` but the signed index and hash check still gate package content; transport metadata can be observed.
- `shell/src/updates.rs`: local signed channel with Ed25519 TOFU key, package name checks, staging/ready/apply with `.old` rollback; QA fixture key is test-only.
- `shell/src/terminal.rs`: `/bin/sh -c` is the intended terminal behavior.
- `shell/src/clipboard.rs` and `shell/src/library.rs`: fixed command strings or `xdg-open`/`cmd /C start` with a path argument, not a shell.
- `shell/src/store.rs` runner: fixed program and argument arrays; stdin is `/dev/null`; environment sets non-interactive package manager mode.
- `build/live/config/includes.chroot/usr/bin/aether-installer`: stdin secrets, LUKS2 option, GPT/ESP/boot/root checks, user in sudo group, root locked on installed system.
- `aether-rescue`: root-only menu, typed confirmations, no eval, log export includes session/doctor logs.
- `ai/aether_ai/policy.py`: approval binding to argument hash, single-use tokens, model approvals rejected.
- `ai/aether_ai/netguard.py`: process-local socket monkeypatch only; not a firewall or child sandbox (documented by the code).

## Not tested and limitations

- Physical hardware, Secure Boot/MOK enrollment, real keyboard/network/audio hardware, and suspend/resume: **NOT TESTED**.
- No live attack was run against Aether Connect on a network. The pairing issue is a code-path finding from review.
- No runtime test of the AI AppArmor profile; it is not installed by the build.
- No runtime test of a malicious AI runtime archive; the finding is from code review.
- Semgrep Pro and Trailmark were unavailable; variant search was manual. Rust files were not covered by the Semgrep language packs.
- Stage 3 raw scans are in `release/security-audit-2026-12-19/`; the untracked `tmp/` VM dump flagged by raw Gitleaks stays outside the repository.

## Stage 4 done-when

Every high-risk area in the Stage 2 map has now been reviewed by hand. Confirmed findings are listed above with locations, impact and variants. Fixes and retests belong to Stage 5.
