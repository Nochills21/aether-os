# Aether OS security audit — attack-surface map

Date: 19 December 2026. Branch: `mission/aether-os-2026-12` (HEAD `3cdd6c4`).
Scope: local Aether OS repository, build scripts, release artifacts, and local
WSL/QEMU test environment. No deployed URLs, no git remotes, no hosted service.

Method: source and configuration inspection using the Convio audit-context,
STRIDE and security-model guidance. Trailmark/uv were not installed on this host;
the map comes from direct file inspection and search.

## 1. System boundary

Aether OS is a local Linux desktop image built with live-build on Debian 13.
The product surface is the native Rust `aether-shell` (running under cage, with
COSMIC optional and excluded from the current build), the Aether installer and
rescue tools, the first-boot/welcome flow, the local AI Python CLI, and the
optional `aether-connect` transfer command. There is no internet-facing server,
no hosted account system, no telemetry service and no payment path.

Trust flows from firmware and bootloader, to the live/installed kernel,
to systemd and the session, to the unprivileged user session, and through
fixed-argv privilege prompts (`sudo`/`pkexec`) for installer, store and service
actions. A remote peer can reach only the opt-in `aether-connect` listener or
explicit outbound package/repository requests.

## 2. Entry points

| Entry point | Location | Reach / actor | Notes |
|---|---|---|---|
| ISO boot / GRUB / isolinux | `build/live/`, `scripts/build-iso.sh` | Local boot media | Live entries, persistent entry, rescue entry; Secure Boot signed copy optional |
| Live autologin session | `build/live/config/hooks/live/0100-aether-branding.hook.chroot`, `usr/bin/aether-session` | Local console | greetd autologin as `aether`; VT2 console also auto-logs in |
| Installed login | `usr/bin/aether-installer`, `agent`/greetd config | Local console | `agreety` login on VT1 after install; root locked |
| Lock screen / PAM | `shell/src/auth.rs`, `etc/pam.d/aether-shell` | Local user | PAM `aether-shell`, five failures start 30 s cooldown |
| First-boot/welcome wizard | `shell/src/screens/welcome.rs`, `app.rs` | Local user | Language, account, Wi-Fi and privacy steps; account path calls `apply_account` |
| Installer CLI | `build/live/config/includes.chroot/usr/bin/aether-installer` | Root (`sudo`) or scripted | Whole-disk erase, GPT, ext4/LUKS2, user, GRUB, sudoers cleanup; typed `ERASE` confirmation |
| Calamares GUI installer | `usr/bin/aether-installer-launcher`, `etc/calamares/` | Root via `pkexec` | Aether-branded Calamares modules; GUI flow TARGET-UNVERIFIED |
| Rescue environment | `usr/bin/aether-rescue`, `etc/systemd/system/aether-rescue.service` | Root on tty1 / kernel cmdline `aether.rescue=1` | Summary, log collector, repair menu; destructive actions require typed confirmation |
| Store / package install | `shell/src/store.rs`, `shell/src/store/support.rs` | Local user → `pkexec`/root | APT fixed argv, search/policy/show/install/remove |
| Extension repositories | `shell/src/extrepo.rs` | Local user | Remote metadata/files fetched over `curl`; verify in manual review |
| Update Center | `shell/src/updates.rs` | Local user | Local folder channel, Ed25519 manifest signature, SHA-256 file checks |
| Terminal / browser / files / apps | `shell/src/terminal.rs`, `browser.rs`, `fileops.rs`, screens | Local user | User terminal executes commands; browser is Zen-Lite policy layer; file ops user-owned |
| AI CLI and local server | `ai/aether_ai/` | Local user | Capability broker, tool registry, local model over AF_UNIX or 127.0.0.1; packaging units not installed |
| `aether-connect` listener | `services/aether-connect/src/server.rs`, `discovery.rs`, `transfer.rs` | Network peer while `listen` runs | Opt-in short-lived TCP/UDP listener on `0.0.0.0`; pairing and file transfer |
| Local AI inference server | `ai/aether_ai/local_server.py`, `inference.py` | Local user | Loopback HTTP guard or AF_UNIX; no cloud fallback |
| Build / release / CI | `scripts/`, `.github/workflows/gate.yml`, `build/live/auto/config` | Maintainer/build host | Debian mirror, cargo build, ISO, optional signing and release signature |
| QA drivers | `scripts/qa-*.sh`, `scripts/qa*.py` | Maintainer/test host | QMP/virtual disk control; test-only tooling |

## 3. Trust boundaries

1. Firmware/bootloader → kernel → systemd → session services.
2. Live user `aether` (UNPRIVILEGED but with passwordless `sudo` on live media)
   → root through `sudo`/`pkexec`.
3. Desktop shell → local system services and package manager through fixed-argv
   helpers or polkit prompts.
4. Untrusted file paths, archive names, package names, browser URLs and AI
   prompts → shell/AI/file code.
5. Network peer → opt-in `aether-connect` listener (UDP discovery, TCP pair and
   transfer).
6. Build host / remote package and model sources → ISO and release artifact.
7. Signing host (`/srv/aether-sb-2026-12-19/keys`) → signed ISO/release; private
   keys must stay outside the repository and production custody is not tested.
8. Local logs/state (`/run/aether-session.log`, `/run/aether-doctor.log`,
   rescue log, shell state, AI history, Connect state) → local users and support
   exports.

## 4. Data stores and secrets

| Store | Location / protection | Sensitivity |
|---|---|---|
| Live account | Hardcoded SHA-512 hash in `0100-aether-branding.hook.chroot`; live password also appears on live boot cmdline (`user-password=aether`) | Shared live credential; live-only sudoers `NOPASSWD: ALL` |
| Installed account | `/etc/shadow` via installer/wizard; password supplied on stdin or 0600 file | Account authentication; root locked |
| LUKS passphrase | Installer `--passphrase-file` (0600) or terminal; passed to `cryptsetup --key-file -` on stdin | Disk encryption secret |
| Shell prefs/state | User home / local config; `/etc/aether/theme.toml` | User settings and local history |
| Session/doctor/rescue logs | `/run/aether-session.log` and `/run/aether-doctor.log` mode 0666; `/var/log/aether-rescue.log` | Diagnostics; may contain host/GPU/user details |
| AI history/memory/audit | Local AI data under user configuration; redaction logic in package | Private prompts, file references, activity log |
| Connect identity/pending/devices | 0600 files in 0700 directories under user state | Pairing and device identity |
| Update trust record | Local update folder/state (`updates.txt`, staging) | Trusted Ed25519 channel key and staged packages |
| Secure Boot MOK/release keys | `/srv/aether-sb-2026-12-19/keys` (0600 private keys), public cert/key in `release/secure-boot-2026-12-19/` | Signing keys; local evidence keys only |
| Build host packages | Debian APT signed metadata; cargo crates; model/runtime downloads | Supply chain |

## 5. External dependencies and third parties

- Debian 13 repositories via `deb.debian.org` (HTTPS/APT signed metadata) and
  installed Debian packages (kernel, GRUB, shim, Calamares, packages listed in
  `build/live/config/package-lists/`).
- APT package repositories used by Aether Store.
- Optional Flatpak.
- Extension repository URLs fetched with `curl` in `shell/src/extrepo.rs`.
- Local AI runtime/model fetch: GitHub release (llama.cpp Windows zip) and
  HuggingFace model (`MODEL_SHA256` pinned before use).
- Rust crates from crates.io in `shell/Cargo.lock` and
  `services/aether-connect/Cargo.lock`.
- GitHub Actions (`actions/checkout@v4`, `dtolnay/rust-toolchain@stable`,
  `actions/cache@v4`) in CI.
- Open-source fonts/assets with licence files; no analytics, telemetry or
  cloud AI service exists in the tree.

## 6. High-risk areas for the next stages

1. **Live credentials and wizard account flow.** Fixed `aether` password hash
   baked into the image, password advertised on the live kernel command line,
   live `NOPASSWD: ALL`, and the welcome/account path that updates the existing
   account through `sudo -n chpasswd`. Confirm there is no wizard auth gate, no
   hidden/default credential, and check first-boot lifecycle/persistence and
   installed-user creation.
2. **Privileged scripts.** `aether-installer`, `aether-rescue`,
   `calamares-post.sh`, `aether-installer-launcher` and `aether-session` run as
   root or call `sudo -n`; review argument validation, disk/mount handling,
   symlink/race exposure, log output, sudoers cleanup and destructive-operation
   guards.
3. **Session and authentication reliability/security.** greetd autologin, VT2
   autologin, PAM lock screen, 0666 `/run` log files, failure handling and
   restart-loop prevention; verify no secret is written to logs.
4. **Network listener and crypto.** `aether-connect` binds `0.0.0.0` for TCP
   and UDP when requested, has pairing/trial limits, discovery filtering,
   receive-path checks and dependency advisories (`snow`, `curve25519-dalek`);
   review file transfer names, permissions and listener lifetime.
5. **Privileged package/update paths.** Store APT invocation via `pkexec`,
   package-name validation, extrepo `curl` use, Update Center Ed25519/SHA-256
   verification and trust-on-first-use key handling, and build/release supply
   chain (unpinned CI action tags, runtime fetch checks, local signing keys).
6. **AI boundaries.** Capability broker grants, protected paths/symlinks, tool
   registry, prompt-injection handling, activity-log redaction, local-server
   host guard, and the fact that AI systemd units/AppArmor profile are authored
   but not installed or enforced.
7. **Desktop file and browser surfaces.** File manager path/permission checks,
   archive extraction, terminal execution, Zen-Lite URL policy, clipboard/dev
   console redaction, and shell privileged actions.
8. **Firewall/AppArmor defaults.** Default-deny nftables config, AppArmor
   service enabled with base profiles only, no first-party profiles for
   installer/rescue/connect, printing/mDNS toggle not exercised.
9. **Privacy and logging.** No telemetry exists; verify local logs, diagnostic
   exports, AI history and Connect state do not leak secrets or user data.
10. **Release and hardware limits.** Safe Boot signed copy uses local evidence
    keys; unsigned baseline remains; physical Secure Boot, MOK enrolment and
    physical hardware are NOT TESTED.

## 7. Open questions for manual review

- Does the welcome wizard ever require or contain a separate access password,
  and does it persist completion on an installed system?
- Are the live credentials and autologin acceptable only on live media, and are
  they fully removed or made unreachable on the installed system?
- Can any unprivileged argument reach a root shell, disk/device path, `curl`
  target or package name without validation?
- Does the `aether-connect` listener validate all peer input and bound resource
  use under a hostile local-network peer?
- Do the update channel trust rules, extension fetch and runtime download
  verify integrity before use?
