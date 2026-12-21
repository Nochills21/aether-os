# AetherOS security audit — attack-surface map (21 December 2026)

Run: `prj_2e1b7ef29440bd7c283d` (Convio security audit, stage 2)
Branch: `mission/aether-os-2026-12` at `8cef926` plus this audit's docs.

## 1. System boundary

AetherOS is a Debian 13 live-build desktop image with a native Rust/egui shell
(`aether-shell`), a local-link transfer service (`aether-connect`), text and
Calamares installers, and a rescue tool. The image boots through UEFI/BIOS
GRUB or syslinux. The live session runs `greetd` -> `aether-session` ->
`labwc`/`cage` -> `/usr/lib/aether/shell-loop` -> `aether-shell`. The installed
session runs the Aether greeter first.

There is no internet-facing server, no hosted account backend, no telemetry
endpoint and no payment path in this checkout. Network exposure is limited to
opt-in `aether-connect` listening and explicit outbound requests (APT, updates,
extension repository and weather `curl`, and the local AI server on loopback).
The AI tree is protected by the mission rule (Tasky excepted) and is mapped
read-only here.

## 2. Entry points

| Entry point | Location | Reach / actor | Notes / trust |
| --- | --- | --- | --- |
| Boot media, GRUB/syslinux | `build/live/auto/config`, `build/live/config/bootloaders/` | Local boot | Live/failsafe entries; live account autologin; rescue gated by kernel arg |
| Live account and sudoers | `0100-aether-branding.hook.chroot` | Local console | Password locked (`!`), but greetd and VT2 autologin as `aether`; live-only `NOPASSWD: ALL` |
| Installed login/greeter | `calamares-post.sh`, `usr/lib/aether/greeter`, `shell/src/greeter.rs` | Local console | Aether greeter or agetty; live sudoers removed on install |
| Lock screen / PAM | `shell/src/auth.rs`, `/etc/pam.d/aether-shell` | Local user | PAM `aether-shell`; five failures trigger 30 s cooldown |
| First-run wizard | `shell/src/screens/welcome.rs`, `app.rs` | Local user | Account path: PAM on installed systems, `sudo -n chpasswd` on live |
| Text installer | `usr/bin/aether-installer` | Root (`sudo`) / scripted | Whole-disk erase, GPT, LUKS2, user creation, sudoers cleanup |
| Calamares installer | `usr/bin/aether-installer-launcher`, `etc/calamares/`, `calamares-post.sh` | Root via `pkexec` | GUI/TARGET path; shell process expansion check |
| Rescue environment | `usr/bin/aether-rescue`, `aether-rescue.service` | Root on tty1 or `sudo` | Typed confirmations, log export |
| Session startup/failure | `usr/bin/aether-session`, `shell-loop`, `display-check.sh` | Session user; root only through `sudo -n` on live | Logs session/GPU/host detail; live-only sudo |
| Shell IPC | `shell/src/shell_ipc.rs`, `$XDG_RUNTIME_DIR/aether-shell.sock` | Local processes in user session | Super-key requests for launcher/lock |
| Store / package installation | `shell/src/store.rs`, `dev.rs`, `gaming.rs` | Local user -> `pkexec`/root | Fixed argv; package/tool arguments from user input |
| Extension repositories | `shell/src/extrepo.rs` | Local user; outbound `curl` | Ed25519-signed index and SHA-256 packages; URL/scheme validation |
| Updates | `shell/src/updates.rs` | Local user; local folder channel | Ed25519 manifest, SHA-256 files, staging/rollback |
| Weather | `shell/src/weather.rs` | Local user; outbound `curl` | Third-party geocoding/forecast HTTP(S) endpoints |
| Desktop files/apps | `shell/src/apps.rs` | Local user | `.desktop` `Exec` parsing, no shell |
| Terminal | `shell/src/terminal.rs` | Local user | User-controlled shell commands by design |
| File manager/archive/trash | `fileops.rs`, `trash.rs`, screens | Local user; untrusted paths/archives | Path joins, rename/delete, archive handling |
| Browser (Zen-Lite) | `shell/src/browser.rs`, `screens/browser.rs` | Local user; untrusted URLs/downloads | Policy/wrapper layer (Firefox profile), download risk labels |
| Calendar store | `shell/src/calendar.rs`, `screens/calendar.rs` | Local user | User-supplied titles/dates/times in `calendar.json` |
| AI shell client | `shell/src/ai_client.rs` | Local user; loopback only | `AETHER_AI_SERVER` loopback host:port, no redirects |
| Tasky AI planner/meeting | `shell/src/tasky.rs`, `screens/tasky.rs` | Local user; loopback AI | Tasky is the explicit exception to the AI freeze |
| AI CLI/local server (protected) | `ai/aether_ai/`, `ai/scripts/` | Local user; AF_UNIX or loopback | Read-only audit boundary; not installed as a system unit here |
| `aether-connect` listener | `services/aether-connect/src/` | Local-link network peer while `listen` runs | Opt-in TCP/UDP listener, Noise IK pairing, file transfer |
| Build / CI / release | `scripts/`, `.github/workflows/gate.yml`, signing scripts | Maintainer/build host | Debian mirrors, cargo, ISO, optional signing |
| QA drivers | `scripts/qa-*`, `scripts/qa*.py` | Maintainer/test host | QMP/VM automation only |

## 3. Trust boundaries

1. Firmware/bootloader -> kernel -> systemd -> session services.
2. Live user `aether` (unprivileged, but passwordless sudo on live media) ->
   root through `sudo`/`pkexec`.
3. Desktop shell -> privileged package/installer/service actions through
   `pkexec`/fixed-argv helpers.
4. Untrusted file paths, archive members, `.desktop` files, calendar event
   text, browser URLs/downloads and AI prompts -> shell/AI code.
5. Network peer -> opt-in `aether-connect` listener.
6. Loopback local process -> AI HTTP server; shell -> configured loopback AI.
7. Build host and remote sources (APT, crates, extensions, weather, runtime
   downloads, CI actions) -> ISO and release artifacts.
8. Local state/logs/JSON stores -> local users and support exports.

## 4. Data stores and secrets

| Store | Location / protection | Sensitivity |
| --- | --- | --- |
| Live account | Built-in `aether` account, password locked; live-only `NOPASSWD: ALL` | Live session and disk are root-equivalent while booted |
| Installed accounts | `/etc/shadow` via installer/PAM; root locked | Login credentials |
| LUKS passphrase | Installer stdin (`--key-file -`) or 0600 file | Disk encryption secret |
| Shell prefs/state/calendar | `~/.config/aether/` JSON/TOML, `calendar.json` | User settings, schedule, history |
| Session/doctor/rescue logs | `/run/aether-session.log`, `/run/aether-doctor.log`, `/var/log/aether-rescue.log` | Host, GPU, user paths |
| Connect state | `~/.config/aether/connect` (0700 dirs, 0600 files) | Device identity, pending pairs, paired devices |
| Update/extrepo trust | Local update folder/key store, repository configs | Trusted Ed25519 keys, staged packages |
| Signing keys | Local host paths documented in `SECURE_BOOT_SIGNING.md` | Local test signing keys; production custody NOT TESTED |
| AI data (protected) | User config under AI package; redaction/broker logic | Private prompts/files; reviewed read-only |

## 5. Third parties

- Debian 13 repositories via HTTPS/APT signed metadata; Debian packages.
- Rust crates from crates.io (both lock files), including vendored
  `zbus_xml` patched to `quick-xml 0.41`.
- GitHub Actions pinned by commit SHA in `.github/workflows/gate.yml`.
- Extension repository URLs (Ed25519 + SHA-256 verified) and weather API
  endpoints via `curl`.
- Local AI runtime/model downloads documented in AI scripts (protected).
- No analytics, telemetry, cloud account provider or hosted backend is present.

## 6. Protected AI-component inventory (review only)

The mission forbids editing existing AI components, with Tasky as the stated
exception. This audit treats these as read-only evidence:

- `ai/**` (runtime, broker, policy, memory, indexing, local server, packaging,
  scripts and AI tests/docs).
- `shell/src/ai_client.rs` and `shell/src/screens/assistant.rs` (AI client/panel).
- AI-related docs `docs/AETHER_AI_*.md` and `docs/AETHER_AI_SECURITY.md`.

Tasky (`shell/src/tasky.rs`, `shell/src/screens/tasky.rs`) may be reviewed and
changed under the exception, but its security findings are still recorded.

## 7. High-risk areas for scanning and manual review

1. **Local privilege boundary and live media.** Live passwordless sudo,
   autologin, VT2 auto-login and the wizard's `chpasswd` path; installed cleanup.
2. **Installer / rescue / Calamares.** Input validation, disk selection,
   destructive confirmations, secrets on stdin, cleanup hooks.
3. **Shell privileged helpers and command execution.** `pkexec` arguments,
   store/dev/gaming install plans, `.desktop` Exec handling, terminal and
   extensions; path traversal, option injection, shell interpolation.
4. **Update and extension trust.** URL/scheme validation, redirects, Ed25519
   key lifecycle, SHA-256 checks, staging/rollback, weather `curl` handling.
5. **File and archive handling.** Canonicalisation, symlink/race exposure,
   archive extraction, trash/restore, recursive delete.
6. **Network service.** `aether-connect` listener pairing, frame bounds,
   session resource caps, receive-directory replacement, capability defaults.
7. **Browser/Zen-Lite.** URL parsing, `file://`/localhost policy, download
   classification, profile/prefs writes, external process launch.
8. **New December code.** `calendar.json` parsing/writes and desktop reminder
   display; `ai_client` loopback endpoint parsing and HTTP handling;
   `power.rs` sysfs fallback; rebuilt shell widgets and welcome flow.
9. **Logging and secrets.** Session/doctor/rescue logs, QA scripts, release
   logs, screenshots/captures and state files.
10. **Supply chain.** Lock-file advisories, CI pinning, bootstrap downloads,
    build-script cloning, release signatures and key custody.
11. **AI boundary interactions (read-only).** The shell talks only to a
    loopback AI endpoint; any finding in protected AI files is reported, not
    patched without user direction.

## 8. Tooling limits

`uv` and `trailmark` are not installed on this Windows host, so the Trailmark
graph/diagram and graph-evolution skills could not be run. The smart-contract
entry-point analyzer and website site-architecture skills do not apply to this
Rust/desktop codebase. This map comes from direct inspection of the current
tree and prior audit context, and carries open questions forward to the scan
and manual-review stages.
