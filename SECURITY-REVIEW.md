# AetherOS Security Review (Batch B9)

Date: 18 December 2026
Branch: `mission/aether-os-2026-12`
Scope: first-party root paths added in B4–B8 and released earlier — installer
(partitioning, LUKS2, users, Calamares configuration), rescue environment,
package installation and privilege prompts, firewall/AppArmor/telemetry
defaults, and the `aether-connect` service (discovery, pairing keys, transfers).

This review follows the Convio Security review stage and its
`convio/web-security-review` skill: map the attack surface, scan secrets
(`gitleaks git` + `gitleaks dir`), scan dependencies (`osv-scanner`), review the
checklist, fix or record each finding with severity, owner and mitigation.

## Result

**No open critical or high finding.** Seven findings were fixed in this batch,
two scanner findings are explained false positives, and the remaining open
items are medium/low or informational with a named owner and mitigation. The
Kiln/Klim exclusion check passes and the host gate is green.

## Method and tools

| Check | Tool / version | Result |
|---|---|---|
| Secrets in history | `gitleaks git` 8.30.1, 48 commits | 6 findings before fixes (1 fixture token in test code, 2 kernel log lines); clean after fixes and allowlists |
| Secrets in tree | `gitleaks dir` on `ai bench build design docs evidence release scripts services shell/src shell/tests tests` | 0 findings outside `tmp/` (untracked scratch) |
| Dependencies | `osv-scanner` 2.8.0 (`scan source -r .`) | 10 packages, 11 advisories: 0 Critical, 2 High, 1 Medium, 0 Low, 8 Unknown; all classified below |
| Shell scripts | `shellcheck` 0.12.0 via host gate | 0 warnings at severity warning |
| Kiln/Klim exclusion | `tests/test_no_kiln_klim.py` (new), wired into `tests/run-all.sh` | PASS — no excluded name outside Markdown documentation |
| Existing secrets gate | `tests/run-all.sh` section 6 | PASS |
| Unit/integration | `cargo test` (shell + connect), `tests/test_*.py`, `aether-shell --test-security` | PASS (see MISSION_LOG Batch B9) |

`cargo audit` and `semgrep` were not installed on this host; `osv-scanner`
covers RustSec advisories for both `Cargo.lock` files, and the manual review
below covers the static-analysis checklist. No fresh full live-build was run
for B9, so the QEMU ISO evidence predates these source fixes.

## Findings

| ID | Severity | Location | Finding | Fix / status |
|---|---|---|---|---|
| F-01 | Medium (CVSS 4.8) | `services/aether-connect/Cargo.toml`, `Cargo.lock` | `snow` 0.10.0 RUSTSEC-2026-0626: handshake error rollback does not restore the cipher state — tampered unauthenticated input can cause a DoS; sealed public-key disclosure is possible only when encryption is re-attempted with chosen input (e.g. XX). | **Open — mitigated.** Fixed upstream in `snow` 0.10.2, which requires rustc 1.87; both hosts are 1.85.1 (WSL Debian 13.5 build host, the image toolchain). Mitigations: the service uses `Noise_IK_25519_ChaChaPoly_BLAKE2s` with one fresh `HandshakeState` per connection that is dropped on error (no retry with chosen input, so the disclosure precondition is absent); a code attempt needs a new handshake; listener is opt-in and short-lived; pairing entries now expire after 120 s and are capped at 32; each wrong code adds a 250 ms delay. Owner: build toolchain upgrade (rustc ≥ 1.87), then `snow = "=0.10.3"` (also moves `curve25519-dalek` to 5.1). Planned before release qualification. |
| F-02 | High by CVSS (7.5), not reachable | `shell/Cargo.lock` (quick-xml 0.30.0 via `zbus_xml` ← `zbus-lockstep` / `zbus-lockstep-macros` ← `atspi-common` ← `accesskit_unix` ← `egui-winit` ← `eframe` 0.29.1) | RUSTSEC-2026-0194 (quadratic attribute-name checking) and RUSTSEC-2026-0195 (unbounded namespace allocation in `NsReader`) — CPU/memory DoS on hostile XML. | **Closed — not reachable at runtime.** `zbus_xml`/`quick-xml` is called only by the proc-macro `zbus-lockstep-macros::validate` at build time (parsing the crate's bundled AT-SPI XML files) and by `zbus-lockstep` inside `atspi-common`'s `#[cfg(test)]` unit tests. `atspi-common`, `atspi`, `atspi-proxies` and `accesskit_unix` contain no runtime `zbus_xml`/`Node::from_reader` call, so no attacker-supplied XML reaches `quick-xml` in the shipped shell. Upgrading `quick-xml` to 0.41.0 needs a newer egui/accesskit/atspi stack; tracked for B10. |
| F-03 | Low (build-configuration dependent) | `services/aether-connect/Cargo.lock`, `shell/Cargo.lock` (curve25519-dalek 4.1.3) | RUSTSEC-2026-0620: AVX-512 backend arithmetic bug in `curve25519-dalek` 1.1.0–5.0.0, fixed in 5.1.0. For 4.0.0–4.1.3 the affected backend is compiled only with a nightly rustc and selected at run time on AVX-512 CPUs. | **Open — not affected in current builds.** Release and test builds use stable rustc (1.85.1 WSL, 1.100.1 Windows), where the AVX-512 backend is never compiled. A shell upgrade to `ed25519-dalek` 3.0.0 (dalek 5.1.0) was attempted and rejected because it requires `sha2` 0.11 (rustc 1.88), above the WSL build host's 1.85.1; the attempt was reverted. Owner: build toolchain upgrade (same as F-01). Never build release artefacts with nightly or `target-cpu=native` on AVX-512 hosts until fixed. |
| F-04 | Medium | `services/aether-connect/src/discovery.rs` | A UDP beacon was accepted when its payload address was private, even if the packet came from an off-link source, allowing a routed/spoofed beacon to inject a device entry. | **Fixed.** `discover()` now drops beacons whose packet source address fails the local-link guard (`beacon_source_is_on_link`); test `only_on_link_sources_are_trusted_for_beacons` added. |
| F-05 | Medium | `services/aether-connect/src/server.rs` | Pending pairings were kept in an unbounded map with no expiry, and wrong-code attempts had no cross-handshake throttle, so a local attacker could brute-force the six-digit code or exhaust memory. | **Fixed.** Pending entries expire after 120 s (pruned on each `PAIR`, rechecked on `CONFIRM`), at most 32 may exist at once, and every wrong `CONFIRM` waits 250 ms before replying. Tests `expired_pairing_entries_are_pruned` and `pending_constants_are_bounded` added. Residual: no per-IP ban; at 5 attempts per handshake and ≥ 250 ms per wrong code, guessing costs ≥ 1.25 s per handshake while the listener runs. Low residual, accepted. |
| F-06 | Low | `services/aether-connect/src/transfer.rs` | `.part` files were opened with plain `OpenOptions`; a symlink pre-planted at `<name>.part` in the receive directory (same user only) could redirect the write. | **Fixed.** Both receive paths use `open_receive_file`, which sets `O_NOFOLLOW` on Unix (`custom_flags(0o400000)`); test `receive_file_refuses_a_symlink_at_the_part_path` added. Final rename replaces a symlink rather than following it. |
| F-07 | Low | `services/aether-connect/src/link.rs` | `is_on_link` accepted any hostname starting with `aether-` as on-link. | **Fixed.** Only private/link-local/loopback IPs, `.local`/`.lan` names, and the `bluetooth:`/`qr:` transport prefixes are accepted; tests updated (`aether-peer` rejected). |
| F-08 | False positive (scanner) | `shell/src/clipboard.rs`, `shell/src/devconsole.rs` (and history) | `gitleaks` reported a GitHub-PAT-shaped string (`ghp_…`) in redaction test fixtures. It is a synthetic fixture, not a credential. | **Closed.** Fixtures now build the string at run time so no token-shaped literal sits in the tree; the historical fixture value is allowlisted in `.gitleaks.toml` with its explanation. History was not rewritten. |
| F-09 | False positive (scanner) | `evidence/qemu-*.log`, `evidence/qemu-*-serial-clean.txt`, `release/b2-2026-12-17/qa/failure/serial.log` | `gitleaks` flagged `autogenerated kernel key: …` lines in VM serial logs. This is the Linux kernel's boot-time keyring id, not a secret or credential. | **Closed.** Allowlisted in `.gitleaks.toml` for the evidence paths only. |
| F-10 | Informational (unmaintained) | `shell/Cargo.lock` | RUSTSEC-2026-0543 `chrono` (direct shell dependency), RUSTSEC-2024-0436 `paste`, RUSTSEC-2026-0192 `ttf-parser`, RUSTSEC-2026-0371 `zbus_names`, RUSTSEC-2026-0370 `zvariant`, RUSTSEC-2026-0372 `zvariant_derive` (transitive via egui/accesskit/atspi). No known vulnerability, "unmaintained" warnings only. | **Open — informational.** Not exploitable by itself. Mitigation: `chrono` only formats timestamps in the shell; transitive crates come from the pinned egui/atspi stack and are not reachable with untrusted input. Owner: dependency refresh with the egui/accesskit stack in B10. |
| F-11 | Low | `docs/THREAT_MODEL.md`, firewall/AppArmor defaults | `docs/THREAT_MODEL.md` did not describe the installer, rescue environment, package-install privilege prompts or B9 Connect hardening. The nftables hook comment referred to a non-existent `aether-firewall.service`. | **Fixed.** Threat model extended; hook comment corrected to describe the firewall UI toggle. |
| F-12 | Low (residual) | image defaults | AppArmor service is enabled by the defaults hook when `/etc/apparmor.d` exists, but only base-system profiles plus the written-but-unloaded AI profile exist; no profile ships for `aether-connect`, `aether-rescue` or `aether-installer`. | **Recorded.** Those commands run as the user (connect) or as explicit short-lived root tools with fixed argv; AppArmor enforcement and the printing/firewall UI toggle were not exercised in a fresh guest. Owner: B10 release hardening. |
| F-13 | Low (residual) | Connect listener | The listener handles one session at a time with 10 s handshake / 60 s read timeouts; a stalled client can block pairing while `listen` runs. | **Recorded.** Listener is short-lived and opt-in, never a daemon; timeouts bound each stall. Owner: connect maintainer if a persistent service is ever added. |

## Manual checklist (verified controls)

- **Fixed argument lists, no shell strings.** `aether-installer`,
  `aether-rescue`, `calamares-post.sh`, `aether-installer-launcher`,
  `shell/src/store.rs` (APT via `pkexec` with fixed argv), Welcome
  `apply_account` (`sudo -n chpasswd`, password on stdin), and
  `services/aether-connect` commands use `Command::new(program).args([...])`
  with no string shell. The user-facing terminal and the fixed literal
  `sh -c "command -v xdpyinfo …"` in capture-studio probing are the only `sh`
  uses and take no untrusted input; scripted self-tests assert no action runs
  through `sh -c`/`bash -c`.
- **Path traversal.** Connect names must be one plain basename (`is_safe_name`),
  device ids are validated (`is_valid_id`), fetch canonicalises and requires
  `starts_with(outbox)`, rescue refuses mounted devices and validates its export
  directory, installer refuses partitions/mounted/live/undersized disks.
- **Permissions.** Connect identity, pending and device files are 0600 in 0700
  directories (atomic temp-file writes, checked by test). Installer secret
  files must be 0600; `/etc/crypttab` is 0600; the generated nftables config is
  0644.
- **No secrets in logs or process lists.** LUKS passphrase goes to
  `cryptsetup --key-file -` on stdin; `chpasswd` reads stdin; installer/connect
  never print passphrases; Connect prints the pairing code to stdout as the
  documented UI channel, not to a log file; clipboard/devconsole redact
  secrets; shell self-tests and AI privacy tests check logging policy.
- **No telemetry.** No analytics, crash upload or usage ping exists in
  first-party code; the AI package has no network client (AI tests); outbound
  network actions are explicit user commands (`apt-get`, `curl` for signed
  extension repositories, package downloads). `tests/run-all.sh` secrets scan
  and `scripts/check-release-artifacts.sh` pass.
- **Secure defaults.** Installed system: live passwordless sudoers file
  `010-live-user` and any `NOPASSWD` files are removed and sudoers is checked
  with `visudo -cf` before removal; live user is removed when a different user
  is created; root is locked; Calamares users use the `sudo` group with no
  autologin. Live media keeps passwordless sudo for the live user only, as
  designed. nftables default-deny input/forward is written to
  `/etc/nftables.conf` and `nftables.service` is enabled by the defaults hook;
  the B7 guest probe saw its drop log for UDP 41337.
- **Package verification.** APT uses signed `Release`/`InRelease` metadata; no
  `trusted=yes`, `AllowUnauthenticated`, `allow-unauthenticated` or `apt-key`
  is present in `build/`, `scripts/`, `docs/INSTALL.md` or
  `docs/THREAT_MODEL.md`; the shell Store never passes insecure flags and
  reports unauthenticated origins honestly.
- **Kiln/Klim exclusion.** `tests/test_no_kiln_klim.py` scans tracked
  non-Markdown files for `kiln` or `klim` (case-insensitive, whole words) and
  is wired into `tests/run-all.sh`.

## Residual risks and what was not tested

- The B9 source changes (Connect hardening, fixture change, hook comment) are
  not in the repacked `/srv/aether-b8/aetheros-b8.iso`; the WSL Linux build and
  QEMU evidence predate them. The Connect crate tests pass on WSL Debian 13.5
  (25 unit tests including the new symlink test + 2 loopback tests) and the
  host gate runs them on Windows.
- Firewall policy enforcement was observed indirectly in the B7 guest (drop
  log); the printing/mDNS toggle UI, AppArmor enforcement and a fresh image
  with B9 changes are TARGET-UNVERIFIED.
- Secure Boot signing follow-up (19 December 2026): the vendor chain
  (Microsoft-signed shim -> Debian-signed GRUB/kernel) is verified; the signed
  ISO copy adds local AetherOS MOK signatures on GRUB/kernel/`efi.img` plus a
  detached Ed25519 release signature. QEMU/KVM OVMF Secure Boot passed on both
  the unsigned baseline and the signed copy. Physical Secure Boot, the MOK
  enrolment screen, installed-system Secure Boot and production key custody
  remain NOT TESTED; the unsigned baseline stays unsigned. Evidence:
  `release/secure-boot-2026-12-19/REPORT.md`, `docs/SECURE_BOOT_SIGNING.md`.
- No real second device, phone, avahi daemon or opened firewall port was
  exercised for Connect; Bluetooth/mDNS/inter-machine behaviour is NOT TESTED.
- The dependency advisories F-01, F-03 and F-10 stay open until the build
  toolchain (rustc ≥ 1.87/1.88) and the egui/accesskit stack are refreshed;
  none is critical or high in the shipped configuration.
