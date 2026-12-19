# AetherOS Master Build Blueprint

Status: current as of the Secure Boot signing follow-up (19 December 2026),
branch `mission/aether-os-2026-12`. Batch B11 remains the last full handoff;
this follow-up adds signing and verification only. This is the single evidence-based source of truth
for what AetherOS is, what is built, what is verified, and what is planned.
Where this document and an older page disagree, this document and the newest
`MISSION_LOG.md` entry win until the older page is updated.

Evidence labels used in this document and in the status matrix:

| Label | Meaning |
|---|---|
| **VERIFIED** | A command or QEMU run executed and its result is recorded. QEMU results say so and are never physical-hardware results. |
| **HOST-VERIFIED** | Verified on the Windows development host only (unit tests, offscreen rendering, scripted runners). |
| **TARGET-UNVERIFIED** | Code and host tests exist, but it has not run on the Linux target image or a real service. |
| **PARTIAL** | Some parts work and a named part is missing or unverified. |
| **PLANNED/BLOCKED** | Specified, not built; or blocked by a missing environment, hardware or account. |

**No physical machine has been tested.** Physical boot, Wi-Fi, Bluetooth,
suspend, audio, touchpad, external displays, Secure Boot, webcam, battery and
printer stay **NOT TESTED**.

## Vision

AetherOS is a lightweight, honest, Debian 13 based Linux desktop. It keeps
mature upstream components instead of rewriting them, draws its own native shell
from one token file, runs a local AI assistant with an explicit permission
broker, and refuses to present planned work as working. Every claim in this
blueprint names the evidence that supports it.

The mission keeps the current stack: Debian 13 (trixie), Linux 6.12, Rust/egui
shell, greetd, cage, systemd, NetworkManager, PipeWire/WirePlumber, APT,
Flatpak (optional), nftables and AppArmor. COSMIC stays an optional future
session and is not built by default. No Kiln or Klim integration is allowed.

## Hardware tiers

The tiers are design targets, not verified support. No tier has a physical
machine result yet; the hardware test matrix has 0 verified rows.

| Tier | Description | Target | State |
|---|---|---|---|
| Reference VM | 4 vCPU, 4096 MiB RAM, `-vga std` bochs-drm, UEFI OVMF and SeaBIOS | Boot, desktop, wizard, lock screen, failure console | **VERIFIED in QEMU only** (B2) |
| Tier 1 laptop/desktop | x86-64, 4 GB RAM or more, integrated Intel/AMD graphics, Intel/Realtek/MediaTek Wi-Fi, Ethernet, SATA/NVMe | Live desktop, installer, suspend, audio, touchpad | **NOT TESTED** |
| Tier 2 | Dedicated GPU (AMD/NVIDIA), multiple displays, printer, webcam, Bluetooth | Driver state, hotplug, peripherals | **NOT TESTED** |
| Tier 3 | Secure Boot firmware, signed boot chain, recovery media | Signed boot and verified updates | **PARTIAL** — vendor shim chain plus local AetherOS MOK and release signatures verified in QEMU only; physical Secure Boot NOT TESTED; no Microsoft-signed AetherOS shim or A/B updates |

## Foundation

- Base: Debian 13.5 trixie amd64, Debian 6.12 LTS kernel; the B2 image kernel
  is `6.12.117+deb13-amd64`.
- Build system: live-build 1:20250505+deb13u1 on a WSL2 Debian 13.5 trixie
  host with QEMU 10.0.13 and KVM. Bootstrap: `bootstrap: 22 passed, 0 failed`.
- Source control: branch `mission/aether-os-2026-12`; pre-mission checkpoint tag
  `checkpoint/pre-mission-2026-12-17`; clean-clone boot-configuration test
  `tests/test_tracked_assets.py`.
- Native shell: one Rust binary `shell/target/release/aether-shell`, built with
  eframe/egui 0.29 on glow (ADR-0016). It supplies the desktop, screens, engines
  and offscreen captures.
- AI: Python package `ai/aether_ai` with a local llama.cpp runtime; the daemon,
  AF_UNIX socket, AppArmor profile and systemd units exist in `ai/packaging`
  but are not installed or tested on Linux.
- Gate: `bash tests/run-all.sh` on the Windows host covers unit tests, clean
  clone, design lint, AI suite, counts, syntax, ShellCheck, structure and
  secrets. B3 adds `tests/test_blueprint.py` to the gate.

## Architecture

```
Firmware (UEFI GRUB or BIOS isolinux)
  -> Linux 6.12 kernel + initramfs
  -> systemd
  -> live-config autologin on tty1 (live user aether; installer entries on
     the desktop, dock and Welcome screen)
  -> greetd -> /usr/bin/aether-session
  -> cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml

Installed disk (B8)
  -> UEFI GRUB or BIOS GRUB -> Linux 6.12 + initramfs in /boot
  -> optional LUKS2 unlock (cryptsetup-initramfs) -> systemd
  -> greetd + agreety on VT1 -> /usr/bin/aether-session
  -> cage -s -- /usr/bin/aether-shell --tokens /etc/aether/theme.toml
```

- **Shell and engines.** The native egui shell owns the windows, screens and
  engines: `shell/src/app.rs` and the modules under `shell/src/` (health, focus,
  store, recovery, hardware, power, network, display_audio, connect, dev,
  gaming, browser, organization, builder, security, updates and others).
- **Session.** `build/live/config/includes.chroot/usr/bin/aether-session` is the
  greetd session wrapper. It logs to `/run/aether-session.log`, tries software
  renderers when hardware GL fails, runs `aether-doctor` on failure, writes the
  recovery message to VT1/VT2 with `sudo -n tee`, and switches to VT2 with
  `sudo -n chvt 2`. The QEMU session log names `virtual-gpu-llvmpipe`, `cage`
  and `aether-shell 0.1.0 size=1280x800` (evidence:
  `release/b2-2026-12-17/B2_REPORT.md`).
- **Diagnostics.** `build/live/config/includes.chroot/usr/bin/aether-doctor`
  writes `/run/aether-doctor.log`; the B2 failure run produced 224 lines with
  `cage-with-true status=1` and `cage-with-shell status=1` on a guest with no
  DRM device.
- **AI control plane.** `ai/aether_ai` runs as short-lived CLI processes; there
  is no installed daemon on Linux. The capability broker, tool registry,
  grammar-constrained tool choice, loopback-only inference client, audit log
  and planner exist and are HOST-VERIFIED (`ai/tests/`); the daemon is
  PLANNED/BLOCKED until installed on Linux (gap G3).
- **Optional session.** COSMIC 1.12 from pinned source is the target desktop of
  ADR-0005 but is not built by default; the B2 image is `--no-cosmic` and uses
  cage. COSMIC stays PLANNED/BLOCKED.

## Boot chain

| Stage | Live image | Installed system (B8) |
|---|---|---|
| Firmware | UEFI GRUB (`grub-efi`) and BIOS isolinux, both captured in B2 | UEFI first with a 512 MiB ESP + GRUB; BIOS best effort with `grub-pc-bin` |
| Bootloader entry | Normal entry, failsafe (`nomodeset`) entry, `AetherOS Rescue (no desktop)` in GRUB and syslinux (B6), and the persistence entry (B8, `AetherOS (persistent)` / syslinux `aether-persistent`) | GRUB with the normal entry and `AetherOS Rescue (no desktop)` |
| Kernel | Debian 6.12 LTS with initramfs | Same kernel and initramfs in the unencrypted 1 GiB `/boot` ext4 partition; `cryptsetup-initramfs` is included when LUKS2 is chosen |
| Init | systemd | systemd |
| User session | greetd `initial_session` and an agetty VT2 autologin start the live user `aether`; its password is locked (no default credential) | greetd + `agreety` on VT1 with the created user and password; the live passwordless sudo rule is removed and root is locked |
| Desktop | greetd -> `aether-session` -> cage + `aether-shell` | Same greetd -> `aether-session` chain |

QEMU UEFI and BIOS firmware boots of the live image reached the desktop and
Welcome wizard at 1280x800 in B2. Session and failure guest checks used direct
`-kernel`/`-initrd` boot of the same ISO; the B2 report states that distinction.
The B8 installer and installed-system results are recorded in `MISSION_LOG.md`
Batch B8; the table states the built boot chain, not a physical-hardware result.

## Disk layouts

**Live image (B2 base, B8 repack).** Hybrid ISO/USB (`iso-hybrid`), BIOS
isolinux plus UEFI GRUB El Torito. B8 removed the `--debian-installer none`
restriction from `build/live/auto/config` and added Calamares 3.3.14,
squashfs-tools, grub-pc-bin and pkexec to the package lists. The live squashfs
also carries `/usr/bin/aether-installer`, its launcher, Calamares configuration
and branding under `/etc/calamares/`, and the `Install AetherOS` desktop entry.
The live user `aether` keeps a RAM-backed home unless a persistence medium is
present. A separate ext4 volume labelled `persistence` with `persistence.conf`
containing `/ union` is used by the `AetherOS (persistent)` GRUB entry and the
syslinux `aether-persistent` entry, both passing
`persistence persistence-label=persistence`.

The B2 final ISO remains
`8b9d117b1d0b4cfe3d2e642db1c0aeda33225fc458e0403ae1ce3a2f940e760c`
(1,375,731,712 bytes), built `--no-cosmic`, with 1011 entries in
`live/filesystem.packages`. The B8 ISO was produced by installing the added
packages into the B7 squashfs tree, copying the repository includes and the
new Linux shell into it, repacking `filesystem.squashfs` with `mksquashfs` and
repacking the B7 ISO with `xorriso` (not a fresh full `live-build`); its hash,
size and check results are in `MISSION_LOG.md` Batch B8.

**Installed system (B8).** The text installer `aether-installer` (and the
Calamares configuration, whose graphical flow is TARGET-UNVERIFIED) creates:

| Partition | Size | Filesystem | Mount |
|---|---|---|---|
| 1 | 1 MiB | none (`bios_grub` flag) | not mounted |
| 2 | 512 MiB | FAT32 ESP | `/boot/efi` |
| 3 | 1 GiB | ext4 | `/boot` |
| 4 | rest | ext4, or LUKS2 (argon2id) + ext4 with `--encrypt` | `/` |

`/home` lives inside `/`. `/boot` and the ESP stay unencrypted so GRUB can load
the kernel and initramfs; Debian's `cryptsetup-initramfs` unlocks the root
filesystem. ADR-0017 records this layout and the decision to use Calamares
3.3.14 plus the tested text installer; ADR-0004 records the longer-term target
of LUKS2 over btrfs subvolumes for A/B updates, which remains PLANNED, as do
snapshots and rollback. QEMU blank-disk install results are in `MISSION_LOG.md`
Batch B8; physical installs are NOT TESTED.

## Service inventory

The inventory lists what the live image installs and what was actually observed.
Unless a row names another batch, observed states are from B2 QEMU guest checks;
B6, B7 and B8 rows name their own evidence in `MISSION_LOG.md`.

| Component / unit | State in image | Observed | Notes |
|---|---|---|---|
| `systemd`, journald, udevd, logind | Installed | QEMU booted to systemd; `systemctl --failed` reported 0 loaded units | Base |
| `greetd` 0.10.3-4 | Installed | Active in QEMU session and failure runs | Starts `aether-session` |
| `getty@tty2` | Enabled on failure path | Active (running) in the failure run | Used as the recovery console |
| `cage` 0.2.0-2 | Installed | Session process chain shows cage + aether-shell | Compositor fallback when COSMIC is absent |
| `NetworkManager`, `iw`, `rfkill` | Installed | Not probed in QEMU | Wi-Fi/Ethernet real use TARGET-UNVERIFIED |
| `pipewire`, `wireplumber`, `bluez` | Installed | Not probed in QEMU | Audio/Bluetooth TARGET-UNVERIFIED |
| `udisks2`, `snapper`, `cryptsetup`, `btrfs-progs` | Installed | LUKS2 root boot is exercised by the B8 QEMU encrypted-install stage; snapshots and btrfs are not exercised | Storage/snapshot TARGET-UNVERIFIED; ADR-0004 btrfs layout PLANNED |
| `nftables`, `apparmor`, `polkitd`, `sudo`, `flatpak` | Installed; defaults hook writes `/etc/nftables.conf`, enables `nftables.service` and `apparmor.service` | Guest probe saw the nftables drop log for UDP 41337 (B7); AppArmor enforcement and the printing toggle not probed | Partial; AppArmor TARGET-UNVERIFIED |
| `cups` | Installed | Not probed | Printer TARGET-UNVERIFIED |
| `systemd-timesyncd`, `systemd-zram-generator` | Installed | Not measured | zram not measured |
| `aether-session`, `aether-doctor`, `aether-shell` | Installed in the image | QEMU session and failure runs | `kbd` 2.7.1-2 provides `chvt` and `fgconsole` |
| `aether-connect` | Installed (B7) | Crate tests (24 unit + 2 loopback, B9), WSL and QEMU guest probe of a repacked image (`--version`, `devices`) passed; fresh full live-build not run | Real second device NOT TESTED; B9 review in `SECURITY-REVIEW.md`; B9 fixes not in the repacked ISO |
| `aether-rescue` | Installed (B6) | QEMU rescue boot: unit active, no desktop session, summary and 12-file log export | Repair branches TARGET-UNVERIFIED |
| `aether-installer`, launcher, `calamares-post.sh` | Installed (B8) | Text installer blank-disk QEMU results in `MISSION_LOG.md` Batch B8; static checks in `scripts/check-iso.sh` | Calamares GUI flow TARGET-UNVERIFIED; physical installs NOT TESTED |
| `calamares` 3.3.14, `squashfs-tools` | Installed in the B8 image | Static configuration checks in `scripts/check-iso.sh` (`/etc/calamares/**`) | GUI flow TARGET-UNVERIFIED |
| `live-boot` 1:20250815~deb13u1 | Installed (B8 image) | Persistence boot results in `MISSION_LOG.md` Batch B8 | Needs a separate ext4 volume labelled `persistence` |
| `aether-ai` daemon | Not installed | CLI only | Packaging exists, not installed (G3) |
| `cosmic-session` | Not built | Absent in `--no-cosmic` | PLANNED/BLOCKED (ADR-0005) |

## Desktop

- The native shell in `shell/src/` draws every window: desktop, dock, panel,
  launcher, lock screen, notifications, windows/workspaces, palette, terminal,
  Hub sections, Control Center, Settings, Files, Store, Recovery, Hardware,
  Power, Network, Display & Audio, Assistant, Connect, Organization, Builder,
  Gaming, Developer and Browser surfaces. Captures: 248 live captures in
  `design/renders/live/`.
- Desktop behaviours covered by the 395-assertion interaction suite on Windows
  (392 on Linux): window move/resize/snap/tile, up to 8 virtual desktops, dock
  on four edges, notifications, calendar, OSD, Alt+Tab, lock screen, palette,
  terminal, clipboard history and session restore. These are **HOST-VERIFIED**.
- On the live image, B2 verified in QEMU that the desktop and Welcome wizard
  appear under UEFI and BIOS, the wizard completes the account step, and the
  lock screen rejects a wrong password through Linux PAM and unlocks with the
  new password. Evidence: `release/b2-2026-12-17/B2_REPORT.md`.
- COSMIC integration (shell embedded in or launched from a real COSMIC session)
  is PLANNED/BLOCKED (gap G2).

## Design system

Quiet Precision: warm graphite and paper surfaces, one copper accent, IBM Plex
Sans and Plex Mono, 1 px borders instead of shadow stacks. `design/theme.toml`
is the only source of colour, type, spacing, radii and motion;
`design/materials.toml` owns Aether Flow opacity, border, blur and fallback.
`scripts/lint-design.sh` passes 195 checks with 0 warnings, `design/renders/`
holds 57 SVG layout proofs and `design/renders/live/` holds 248 compiled
captures (HOST-VERIFIED). The live image ships copies under
`build/live/config/includes.chroot/etc/aether/theme.toml` and `materials.toml`
that match `design/` (checked by `tests/test_tracked_assets.py`).

## Applications

Core applications exist as shell windows and engines; offscreen captures prove
layout, not Linux service behaviour. B4–B8 and B10 convert the partial ones to
real Linux functionality and record what cannot act.

### Mission ecosystem additions

| Item | Purpose | Priority | Real state | Delivery batch |
|---|---|---|---|---|
| Control Centre | One quick panel and Settings coverage for appearance, display, audio, network, power, services, privacy | P1 | B4: quick panel shows Wi-Fi/Bluetooth/power availability and reasons; Settings → System lists all 15 areas and disables controls whose tool is missing (`shell/src/integration.rs`, `shell/src/screens/control.rs`, `shell/src/screens/settings.rs`); HOST-VERIFIED, WSL Linux probe recorded, QEMU guest probe TARGET-UNVERIFIED | B4 |
| System Health | CPU, memory, GPU, temperature, battery, disk, failed units and recent errors with bounded history | P1 | B4: real readers for `/proc`, `/sys`, `df`, `systemctl`, `journalctl`, `systemd-analyze`, `smartctl`; sampling only while the surface is open (`shell/src/health.rs`, `tests/fixtures/linux/`); HOST-VERIFIED, WSL Linux probe recorded, QEMU guest probe TARGET-UNVERIFIED | B4 |
| App Shelf | Curated app catalog and package management | P1 | B5: APT backend in `shell/src/store.rs` with fixed argv, `pkexec` authentication, `apt-cache search/policy/show`, repository origin and signature state, failure messages and wrong-id refusal; `shell/src/screens/store.rs` shows live search and trust rows; Flatpak stays optional. HOST-VERIFIED and WSL Debian 13.5 `--store-probe` install/remove; QEMU guest TARGET-UNVERIFIED | B5 |
| Rescue | Offline recovery menu and boot entry without the desktop | P1 | B6: `/usr/bin/aether-rescue` POSIX menu (`build/live/config/includes.chroot/usr/bin/aether-rescue`), `aether-rescue.service` gated on `aether.rescue=1`, greetd drop-in, GRUB and syslinux rescue entries; QEMU guest rescue boot ran summary and log export with no desktop session; repair branches TARGET-UNVERIFIED; physical hardware NOT TESTED | B6 |
| Focus | Profiles applied to notifications, volume, theme, workspaces and shortcuts | P1 | B4: profiles apply to the real notification store (`dnd`, `important_only`), shell volume and Linux `pactl`, theme, desktop and shortcuts; optional schedule off by default writes one local user timer (`shell/src/focus.rs`, `shell/src/app.rs`); HOST-VERIFIED, Linux apply TARGET-UNVERIFIED | B4 |
| Connect | Discover, pair, connect and transfer files with another Aether device | P1 | B7: native `aether-connect` crate (`services/aether-connect/src/main.rs`): local-link discovery, Noise IK pairing through `snow` with a six-digit handshake code, send/fetch with resume, cancel and SHA-256 verification, per-device capabilities and revoke; 24 unit tests and a two-process loopback test pass on the host and WSL Debian 13.5 with rustc 1.85.1 (B9 adds three); shell engine/window and 130 checks unchanged | B7/B9 |
| Welcome | First-boot wizard for language, account, Wi-Fi, privacy and personalisation | P0 | `shell/src/screens/welcome.rs` exists; **VERIFIED in QEMU** (B2 wizard captures and account step) | Done (B2); polish in B4/B8 |
| Quick Settings | Fast access to theme, volume, brightness, connectivity and display from the notification footer | P1 | Shares Control Center state (`shell/src/screens/control.rs`, `shell/src/screens/menus.rs`); B4 adds the service availability block and a link to Settings → System; HOST-VERIFIED, real services TARGET-UNVERIFIED | B4 |
| Search | Universal search across apps, settings, actions, desktops, files and terminal | P1 | `shell/src/palette.rs`; HOST-VERIFIED; file walk is shallow (depth 2, 240 entries) | B4 |
| Files | File manager operations, search, removable media | P0 | `shell/src/fileops.rs`, `shell/src/screens/files.rs` and Hub file views exist; HOST-VERIFIED, Linux disk/portal behaviour TARGET-UNVERIFIED | B4 |
| Notifications | Bounded history, categories, actions and quick settings footer | P0 | `shell/src/notifications.rs` and panel footer exist; B4 adds the `important_only` focus filter; HOST-VERIFIED, Linux session bus TARGET-UNVERIFIED | B4 |
| Clipboard | Clipboard history and copy/paste control | P1 | `shell/src/clipboard.rs`; HOST-VERIFIED; Flatpak portal clipboard gap documented in ADR-0008 | B4/B9 |
| Capture | Screenshot/screen recording studio with bounded store | P1 | `shell/src/capture.rs`, `shell/src/capture_studio.rs`; HOST-VERIFIED, Linux screencast TARGET-UNVERIFIED | B4/B10 |
| Backup | Backup targets, snapshots and restore | P1 | Backup/snapshot engine in `shell/src/recovery.rs`; HOST-VERIFIED scripted, restore not proven on Linux | B8 |
| Update | Update channel views, schedule and rollback UI | P1 | `shell/src/updates.rs` and recovery update views; HOST-VERIFIED, A/B `systemd-sysupdate` not implemented | B8/B10 |
| Network Tools | Wi-Fi/Ethernet/VPN/DNS diagnosis and state | P0 | `shell/src/network.rs`, `shell/src/screens/network.rs`, NetworkManager in image; B4 adds `nmcli radio wifi on|off` and `bluetoothctl power on|off` actions with fixed argv; HOST-VERIFIED, no radio in QEMU | B4 |
| Themes | Token-driven light/dark, glass modes and runtime theme studio | P1 | `design/theme.toml`, `shell/src/theme_studio.rs`; **VERIFIED** host lint and captures; runtime reload NOT IMPLEMENTED per ADR-0014 | B10 |

## Security

- **Authentication.** The lock screen uses real Windows `LogonUserW` or Linux
  PAM through `build/live/config/includes.chroot/etc/pam.d/aether-shell`. Empty
  passwords are refused and five failures start a 30-second cooldown. The Linux
  PAM path was exercised in B2 QEMU: a wrong password showed the error and
  `/run/aether-session.log` recorded `auth: pam_authenticate failed: 7:
  Authentication failure`; the new password unlocked. Physical PAM remains
  NOT TESTED.
- **Firewall and sandboxing.** The image installs nftables, AppArmor, polkitd,
  bubblewrap and Flatpak; ADR-0008 and ADR-0009 specify the sandbox and
  default-deny firewall. The defaults hook writes a default-deny inbound
  policy to `/etc/nftables.conf` and enables `nftables.service` and
  `apparmor.service`; the B7 guest probe saw the nftables drop log for
  UDP 41337. AppArmor enforcement, the printing/mDNS toggle and full policy
  enforcement are not probed (gap G10, recorded in `SECURITY-REVIEW.md`).
- **Secure Boot.** shim-signed and signed GRUB packages are installed. The
  unsigned baseline stays unsigned. A signed copy adds an AetherOS MOK
  signature to GRUB and the live kernels while keeping the Microsoft-signed
  shim and Debian-signed chain, plus a detached Ed25519 release signature.
  QEMU/KVM OVMF Secure Boot booted both images to the live desktop. Physical
  Secure Boot, MOK enrolment and installed-system Secure Boot are NOT TESTED;
  ADR-0010 remains PARTIAL (`docs/SECURE_BOOT_SIGNING.md`).
- **AI security.** The capability broker in `ai/aether_ai/broker.py` enforces
  grants, protected paths and symlink/mount boundaries; the tool registry has
  no shell, exec or file-write tool; inference is loopback-only. These are
  HOST-VERIFIED by 143 AI tests. Linux AppArmor and daemon confinement are
  TARGET-UNVERIFIED.
- **Installer, rescue and package paths (B9).** Fixed argv only, secrets on
  stdin (LUKS via `cryptsetup --key-file -`, password via `chpasswd`), 0600
  secret files, live passwordless sudo and `NOPASSWD` files removed on install
  (`visudo -cf` checked first), root locked, live user removed, signed APT
  metadata, no telemetry. Details and residual risks: `SECURITY-REVIEW.md`.
- **Connect (B9).** UDP beacons are accepted only from on-link sources,
  pairing entries expire after 120 s (cap 32) with a 250 ms delay per wrong
  code, `.part` files open with `O_NOFOLLOW` on Unix, and `aether-*` hostnames
  are no longer treated as on-link. Open medium `snow` 0.10.0 advisory is
  mitigated and owned by the build-toolchain upgrade (`SECURITY-REVIEW.md`).
- **Updates.** Update operations are a recovery-engine and UI surface only;
  no signed artifact, no A/B systemd-sysupdate slot and no secure-boot chain
  exist yet. State: PLANNED/BLOCKED.

## Permission model

- **Linux layer.** The live image uses the `aether` live user. In the B2
  failure run the session wrapper used `sudo -n tee` and `sudo -n chvt 2`,
  which proves the live user has non-interactive sudo in the live image only;
  the B8 installer removes that rule and every `NOPASSWD` file, locks root and
  uses polkit/sudo with a password on the installed system (verified in QEMU).
  PAM controls the lock screen.
- **Shell layer.** The shell's Intelligence Layer is an action registry with
  argument checks and grants; `shell/src/skills.rs` carries the capability
  contract. Many hub modules require approval before actions.
- **AI layer.** `ai/aether_ai/broker.py` is the single capability broker for AI
  tools: explicit grants, protected paths, exclusions, approval-gated
  consequential steps and an append-only audit log. Host-tested; not installed
  on Linux.
- **Organization layer.** Organization Mode defines 17 permissions and 8
  least-privilege roles, signed policy envelopes verified with a pinned Ed25519
  key, and fail-closed offline cache. These are engine-level guarantees;
  OS-layer enforcement is the remaining gap G10.
- **Live permission evidence.** `release/b2-2026-12-17/B2_REPORT.md` records
  that VT1/VT2 writes and `chvt` worked through `sudo -n` in the failure path.

## Privacy and no-telemetry policy

No telemetry, no ads, and no uploads without an explicit user action (ADR-0015).
The image installs no telemetry or crash-upload service; the gate's secrets
check rejects private key and API key patterns in shipped trees. AI history,
memory and the activity log stay local; memory is opt-in and the audit log has
no delete API. The AI forms one model runtime and loopback-only inference
client; a real second device or external network path is not used. The Linux
image has not had an independent network-capture audit, so "no unexpected
network traffic" is TARGET-UNVERIFIED.

## Updates and recovery

- **Package updates.** APT is the package manager; `shell/src/updates.rs` and
  `shell/src/store.rs` construct package-manager actions. Batch B5 wired the
  Store to APT with fixed argv, `pkexec` authentication, `apt-cache` metadata
  (origin repository, signature state, size, Maintainer) and clear failure
  messages. The real install/remove path was probed on WSL Debian 13.5
  (`aether-shell --store-probe`); the QEMU guest probe and physical hardware
  are not run. OS update/rollback stays PLANNED (B10).
- **OS updates and rollback.** ADR-0003 specifies `systemd-sysupdate` with A/B
  slots and signed transfer files. Not implemented; there is no installed
  system, no sysupdate config and no rollback test. State: PLANNED/BLOCKED.
- **Snapshots and backup.** `shell/src/recovery.rs` models snapper/restic
  engines, backup targets and restore views; `--test-recovery` (117 checks) is
  HOST-VERIFIED with a scripted runner. Restore has not been proven on a
  disposable Linux system.
- **Recovery UI and AetherOS Rescue.** `shell/src/screens/recovery.rs` detects
  `/usr/bin/aether-rescue` and names the rescue menu (`sudo aether-rescue`).
  B6 adds the offline rescue script, `aether-rescue.service` (tty1, gated on
  `aether.rescue=1`), the greetd drop-in that skips the desktop in rescue mode,
  and "AetherOS Rescue (no desktop)" entries in GRUB and syslinux
  (`build/live/config/includes.chroot/usr/bin/aether-rescue`,
  `tests/test_rescue.py`, `MISSION_LOG.md` Batch B6). The repacked ISO booted
  in QEMU to the rescue unit with no desktop session, ran `--summary` and
  exported 12 log files; filesystem, bootloader, package, snapshot and backup
  repair branches were not run in the guest and stay TARGET-UNVERIFIED.
- **Failure recovery.** The live image already handles a session failure: it
  writes `/run/aether-session.log` and `/run/aether-doctor.log`, prints the
  reason and log path on VT1/VT2, moves to VT2 and keeps one session start (B2
  QEMU evidence in `release/b2-2026-12-17/B2_REPORT.md`).

## Installability plan

B8 implements the installability deliverables; the exact observed results and
any unfinished step are recorded in `MISSION_LOG.md` Batch B8 and
`docs/INSTALL.md`. Physical installs are NOT TESTED.

- **Persistence (8A).** `0400-aether-persistence.hook.binary` adds
  `AetherOS (persistent)` to GRUB and `aether-persistent` to syslinux with
  `persistence persistence-label=persistence`. The persistence volume is a
  separate ext4 filesystem labelled `persistence` with `persistence.conf`
  (`/ union`); `live-boot` 1:20250815~deb13u1 is installed in the image. The QEMU
  persistence stage writes a file, a NetworkManager profile and
  `~/.config/aether/shell.toml`, reboots and reads them back; see the log.
- **Installer (8B).** ADR-0017 records Calamares 3.3.14 on Debian 13 with an
  AetherOS configuration under `/etc/calamares/` (branding, locale, keyboard,
  partition with erase-disk and manual page, users, unpackfs from
  `/run/live/medium/live/filesystem.squashfs`, fstab, bootloader, packages and
  finish script) and the tested text front-end `/usr/bin/aether-installer`.
  Desktop, dock and Welcome entries open Aether Terminal with the installer
  command; `build/live/auto/config` no longer passes `--debian-installer none`.
- **Partitioning and user creation (8B).** The text installer creates GPT with a
  1 MiB BIOS boot partition, a 512 MiB FAT32 ESP, a 1 GiB ext4 `/boot` and an
  ext4 `/` with `/home` inside. It writes fstab, hostname, a real user and
  password, removes the live user, the live login banner/marker and the
  passwordless sudo rule, locks root, starts `greetd` (`agreety` on VT1) from
  `graphical.target`, updates initramfs, installs UEFI GRUB
  (`grub-install --removable` plus `EFI/BOOT/BOOTX64.EFI`) and best-effort BIOS
  GRUB (`i386-pc`). The Calamares graphical flow is TARGET-UNVERIFIED.
- **LUKS2 (8C).** Optional LUKS2 (argon2id) root encryption in both
  front-ends; `/boot` and the ESP stay unencrypted and `cryptsetup-initramfs`
  unlocks root. The QEMU encrypted-install stage records whether the installed
  disk boots with the passphrase. Calamares' own LUKS flow is TARGET-UNVERIFIED.
- **Recovery alignment (8D).** Installed GRUB gains
  `AetherOS Rescue (no desktop)`; `/usr/bin/aether-rescue` (live media entry and
  script from B6) provides read-only diagnostics, log export, guarded
  filesystem/bootloader/package repair and backup. Destructive repair branches
  remain TARGET-UNVERIFIED and are tested only on disposable QEMU disks.
  Snapshots, A/B slots and rollback are PLANNED, not provided by the 0.0.1
  installer; the supported recovery path is rescue plus backups on separate
  media.
- **Acceptance gate.** `scripts/qa-install.sh` runs the QEMU blank-disk UEFI and
  BIOS installs, installed-disk boots without the ISO, user login and sudo,
  reboot persistence, LUKS2 passphrase boot, live persistence reboots and a
  live desktop screendump. Its log, including anything not run or not passing,
  is in `MISSION_LOG.md` Batch B8.

## Performance budgets

Batch B10 measured the fresh ISO in QEMU/KVM with 4 vCPU and two RAM profiles
(4096 MiB and 8192 MiB, `virtio-vga`, direct kernel boot). Method, raw output,
the cage/llvmpipe fallback and caveats are in
`design/renders/perf/LINUX_BASELINE.md`; raw files are under
`design/renders/perf/b10-4gb/` and `design/renders/perf/b10-8gb/`. QEMU
measurements are kept separate from host-only measurements and from physical
hardware targets. **Physical hardware was not tested.**

| Item | QEMU/KVM measurement (B10) | Host measurement | Physical target | State |
|---|---|---|---|---|
| ISO size and hash | 1,413,529,600 bytes, SHA-256 `c9ce2080…` | — | — | VERIFIED (fresh full build) |
| Boot to painted desktop (wall clock, direct kernel boot) | 46.00 s (4 GB) / 46.51 s (8 GB) | — | Not yet budgeted with a measured target | MEASURED IN QEMU ONLY |
| Boot (`systemd-analyze` total) | 25.156 s (4 GB) / 25.513 s (8 GB) | — | Not yet budgeted | MEASURED IN QEMU ONLY |
| Login to desktop (installed disk, OVMF + agreety, QMP sendkeys) | 12.50 s password Enter → first desktop frame (2 s poll); 18.67 s from username Enter; installed boot `systemd-analyze` 35.587 s (OVMF + GRUB + kernel + userspace) | — | Not yet budgeted | MEASURED IN QEMU ONLY, one boot (physical login NOT TESTED) |
| Idle RAM after 5-minute window (`MemTotal - MemAvailable`) | 577 MB (4 GB) / 603 MB (8 GB); sum PSS 337 / 332 MB | shell development ladder in `design/renders/perf/MEMORY.md` | Target ≤ 550 MB; hard gate < 1024 MB on 4 GB/4 vCPU | **PARTIAL in QEMU**: above target, under hard gate; physical NOT TESTED |
| Idle CPU (300 s, `/proc/stat`) | 1.81 % (4 GB) / 1.93 % (8 GB) | — | Target ≤ 3 %; hard gate < 10 % | **PASS in QEMU** (physical NOT TESTED) |
| Disk activity during idle window | 82 KiB read, 0 KiB written (`sr0` 76, `vda` 6) | — | No physical target | MEASURED IN QEMU ONLY |
| First-party command launch | `aether-shell --dump-theme` 10–16 ms; `aether-connect --version` 8–18 ms | — | No physical target | MEASURED IN QEMU ONLY; GUI window launch NOT MEASURED |
| Window cycles | NOT MEASURED: `bench/window-cycles.sh` exits 2 (`cosmic-term not found`; image has no COSMIC) | — | Stable latency, ≤ 5 % PSS growth over 100 cycles | NOT MEASURED (needs COSMIC or a shell-view input harness) |
| AI control plane memory | idle AI daemon 0 MB (no daemon installed) | 26.8 MB working set (gate: `ai/scripts/measure-control-plane.py`; `release/b10-2026-12-18/host/gate.log`) | Under 50 MB control plane; model memory reported separately | HOST-VERIFIED; Linux daemon NOT TESTED |
| Frame pacing and GPU | NOT MEASURED; QEMU used software `kms_swrast` after the first llvmpipe attempt segfaulted | tools and tables in `design/renders/perf/FRAME_PACING.md` and `design/renders/perf/GPU.md` | Responsive compositor at 60 Hz on reference hardware | Host measurements only; physical NOT TESTED |
| QEMU functional run | 4 vCPU, 4096/8192 MiB RAM, KVM, `virtio-vga`; painted desktop 1280x800 in both profiles; both profiles exit 0 | — | Boots to a painted desktop | VERIFIED in QEMU (fresh B10 ISO) |

Budget changes in B10: the 550 MB idle-RAM target and 3 % idle-CPU target
stay as stated in `bench/README.md`; the measured 577/603 MB is recorded as
PARTIAL rather than moving the target. No earlier Linux baseline exists, so no
regression delta can be computed; the gap to the ~455 MB `ARCHITECTURE.md`
estimate is the software-rendered compositor stack (`aether-shell` 112 MB PSS,
`cage` 82 MB, `Xwayland` 51 MB) plus the Debian service set in
`design/renders/perf/b10-4gb/bench-idle.txt`. Physical targets are unchanged
and NOT TESTED.

## Build

1. Host preparation: `scripts/bootstrap-debian.sh` on Debian 13.5 trixie; it
   checks packages and tools and reported `bootstrap: 22 passed, 0 failed` in
   B2 (evidence `release/b2-2026-12-17/B2_REPORT.md` and
   `release/b2-2026-12-17/host/host-check.txt`).
2. Gate first: `scripts/build-iso.sh` runs `tests/run-all.sh`,
   `scripts/check-boot-assets.sh` (96 passed) and `scripts/lint-design.sh`
   (195 checks).
3. Image build: live-build config in `build/live/auto/config` with package
   lists `build/live/config/package-lists/aether-core.list.chroot` and
   `aether-desktop.list.chroot`, branding/defaults hooks in
   `build/live/config/hooks/live/`, boot assets in
   `build/live/config/includes.chroot/`. The B2 build used
   `scripts/build-iso.sh --no-cosmic` on a clean clone; the final ISO was an
   incremental rebuild after the failure-path fix.
4. Output: ISO plus SHA-256 sidecar in the build output directory (`dist`,
   created on the first build); the script backs up the previous ISO instead of
   overwriting it silently (B2 change in `scripts/build-iso.sh`).
5. Structure check: `scripts/check-iso.sh` checks sidecar, BIOS and UEFI El
   Torito, hybrid MBR, kernel and initrd; it passed on both B2 ISOs.
6. COSMIC source build remains optional and excluded by `--no-cosmic`; it has
   not been run on the B2 host.
7. Batch B10 repeated a full fresh build from the B9 tree
   (`scripts/build-iso.sh --no-cosmic --clean`) and produced ISO `c9ce2080…`
   (1,413,529,600 bytes, 1093 packages, kernel `6.12.117+deb13-amd64`); the
   log, raw verification and record are in `release/b10-2026-12-18/`.
8. Secure Boot signing (19 December 2026) added a signed copy
   dist/aetheros-0.0.1-amd64-signed.iso (SHA-256 `7ffe0f30…`, 1,428,029,440
   bytes) while the unsigned baseline `c9ce2080…` stays unchanged.
   `scripts/build-iso.sh --sign` needs `AETHER_SIGNING_DIR`; without it the
   script prints the UNSIGNED baseline message. Evidence:
   `release/secure-boot-2026-12-19/REPORT.md`.

## Quality assurance

- **Host gate.** `bash tests/run-all.sh` covers unit tests, clean-clone boot
  assets, design layout proofs, shell token tests, interaction suite, store,
  recovery, release artifacts, hardware, power, connect, design lint, AI suite
  and CLI smoke, documented counts, syntax, ShellCheck, structure, secrets,
  the B3 blueprint test and the Secure Boot files/release-signature checks.
  Current result on this host after the Secure Boot signing follow-up: 31
  passed, 0 failed, 1 skipped (2 AI symlink tests skipped on Windows;
  `release/secure-boot-2026-12-19/gate.txt`). Historical records: B11 30, B9
  30, B8 29, B7 28, B1/B2 25 before B3, B3 26, B4–B6 27–28. The WSL build
  gate of B10: 30 passed, 0 failed, 1 skipped (5 AI real-runtime tests,
  runtime not fetched).
- **Documented counts.** `tests/check_counts.py` recomputes every quoted number
  and fails on drift. `scripts/check-roadmap.py` checks all 23 specifications
  and cited paths. `tests/test_blueprint.py` checks this document's headings,
  linked paths, required ecosystem items, status labels and positive-claim
  evidence links.
- **QEMU regression.** `scripts/qa-b2.py` drives QEMU/KVM with QMP input for the
  UEFI, BIOS, session/wizard/lock-screen and `nomodeset` failure modes, asserts
  the captured guest state and saves screenshots and logs. Evidence lives in
  `release/b2-2026-12-17/qa/`. Batch B10 added `scripts/qa-perf.sh` (4 GB and
  8 GB profiles, bench-idle, diskstats, launch times, window-cycles result)
  and reran `scripts/qa-install.sh` on the fresh ISO; evidence is in
  `release/b10-2026-12-18/` and `design/renders/perf/LINUX_BASELINE.md`.
  The Secure Boot follow-up added `scripts/qa-secure-boot.sh` (OVMF 2025.02
  with Microsoft and Debian keys); both the unsigned baseline and the signed
  copy reached a live desktop in QEMU/KVM; evidence is in
  `release/secure-boot-2026-12-19/`.
- **Host self-tests.** `aether-shell --test-connect`, `--test-hardware`,
  `--test-power`, `--test-store`, `--test-recovery`, `--test-organization`,
  `--test-builder`, `--test-gaming`, `--test-dev`, `--test-security` and the 395 synthetic-input
  assertions run on Windows: HOST-VERIFIED.
- **Not covered or only partly covered.** Physical hardware, physical Secure
  Boot (MOK enrolment and installed-system boot included), COSMIC, Linux AI
  daemon, AppArmor enforcement, the firewall printing toggle,
  shutdown/reboot, Wi-Fi, Bluetooth, audio, suspend, external displays,
  multidisk and restore are NOT TESTED. Installer, persistence and LUKS2 boot
  were exercised in QEMU on the fresh B10 ISO (text installer; Calamares
  GUI/LUKS flow not clicked); Store APT install/remove ran on WSL, not in the
  QEMU guest; GUI window launch, window cycles, physical frame pacing and any
  physical performance NOT TESTED or NOT MEASURED.

## Status matrix

| Area | Status | Evidence | Open item |
|---|---|---|---|
| Clean-clone Linux build and ISO structure | **VERIFIED (QEMU host)** | `release/b2-2026-12-17/B2_REPORT.md`; `release/b10-2026-12-18/BUILD_MANIFEST.md`; `release/b10-2026-12-18/build/build.log`; `scripts/check-iso.sh`; `release/secure-boot-2026-12-19/REPORT.md` | B10 fresh full build passed (ISO `c9ce2080…`, 47 checks); unsigned baseline preserved; signed copy passed 47 checks; bit-for-bit reproducibility not measured |
| Boot to desktop under UEFI and BIOS | **VERIFIED in QEMU only** | `release/b2-2026-12-17/B2_REPORT.md`; `release/b2-2026-12-17/qa/uefi/uefi-desktop.png`; `release/b2-2026-12-17/qa/bios/bios-desktop.png`; `release/b10-2026-12-18/regression/qa-results.txt`; `release/secure-boot-2026-12-19/REPORT.md` | Physical boot NOT TESTED; B10 fresh ISO ran UEFI live desktop, UEFI install/boot and best-effort BIOS in the regression; QEMU OVMF Secure Boot live desktop passed for unsigned baseline and signed copy |
| Session chain greetd -> cage -> aether-shell | **VERIFIED in QEMU only** | `release/b2-2026-12-17/B2_REPORT.md`; `release/b2-2026-12-17/qa/session/session-guest-checks.txt`; `design/renders/perf/LINUX_BASELINE.md` | COSMIC session PLANNED/BLOCKED; under QEMU `virtio-vga` the first llvmpipe attempt segfaults and the `hardware-gles2` attempt paints the desktop via `kms_swrast` |
| Welcome wizard and lock-screen PAM | **VERIFIED in QEMU only** | `release/b2-2026-12-17/B2_REPORT.md`; `release/b2-2026-12-17/qa/session/lock-wrong-password.png` | Physical PAM NOT TESTED |
| `nomodeset` failure path and VT2 | **VERIFIED in QEMU only** | `release/b2-2026-12-17/B2_REPORT.md`; `release/b2-2026-12-17/qa/failure/failure-vt2.png`; `release/b2-2026-12-17/qa/failure/failure-result.txt` | Physical failure path NOT TESTED |
| Native shell and interaction suite | **HOST-VERIFIED** | `shell/tests/`; `tests/test_interactions.py`; `README.md` | Linux interaction pass limited to B2 wizard/lock; real service actions TARGET-UNVERIFIED |
| Design tokens and lint | **HOST-VERIFIED** | `scripts/lint-design.sh`; `design/renders/live/` | Runtime theme watcher not implemented (ADR-0014) |
| AI control plane and local inference | **HOST-VERIFIED** | `ai/tests/`; `ai/README.md`; `docs/AETHER_AI_TESTS.md` | Linux daemon, socket and AppArmor TARGET-UNVERIFIED (G3) |
| Engines for control, health, focus, store, network, power, display, hardware, recovery | **HOST-VERIFIED** | `docs/IMPLEMENTATION_ROADMAP.md`; `shell/tests/`; `docs/V0_1_IMPLEMENTATION_MATRIX.md` | Real Linux service actions TARGET-UNVERIFIED; Store APT path probed on WSL, QEMU guest not run |
| Linux integration map, health readers and focus schedule (B4) | **HOST-VERIFIED; Linux probe on WSL; QEMU guest TARGET-UNVERIFIED** | `docs/LINUX_INTEGRATION.md`; `tests/test_linux_integration.py`; `tests/fixtures/linux/`; `scripts/qa-linux-integration.sh`; `MISSION_LOG.md` Batch B4 | QEMU guest probe of a rebuilt ISO not run; Wi-Fi, Bluetooth, battery, audio and temperature hardware NOT TESTED |
| Store APT backend: search, trust metadata, real install/remove (B5) | **HOST-VERIFIED; WSL probe passed; QEMU guest TARGET-UNVERIFIED** | `shell/src/store.rs`; `shell/tests/test_store.rs`; `tests/fixtures/apt/`; `tests/test_store.py`; `docs/AETHER_STORE.md`; `MISSION_LOG.md` Batch B5 | QEMU guest probe of a rebuilt ISO not run; offline and lock failures tested with scripted output, not by cutting a guest's network; physical hardware NOT TESTED |
| Organization Mode and Image Builder | **HOST-VERIFIED** | `shell/tests/test_organization.rs`; `shell/tests/test_builder.rs` | Transport, IdP, deployment PLANNED/BLOCKED |
| ISO, live user, session, wizard, lock and failure path | **VERIFIED in QEMU only; PARTIAL overall** | `release/b2-2026-12-17/B2_REPORT.md`; `release/b10-2026-12-18/regression/qa-results.txt`; `release/secure-boot-2026-12-19/REPORT.md` | Fresh B10 ISO boots live and installed in QEMU; QEMU OVMF Secure Boot live desktop passed for unsigned baseline and signed copy; physical Secure Boot, shutdown/reboot and physical hardware NOT TESTED |
| `aether-connect` service (B7/B9) | **HOST-VERIFIED; WSL loopback and QEMU guest probe of a repacked image passed; real device NOT TESTED** | `services/aether-connect/src/main.rs`; `services/aether-connect/tests/loopback.rs`; `tests/test_connect.py`; `docs/AETHER_CONNECT.md`; `SECURITY-REVIEW.md`; `MISSION_LOG.md` Batch B7/B9 | Fresh B10 ISO contains the B9 source (`16b8f8ed…`); window click-through not run; no phone or second computer was paired; Connect hardening not re-probed in the guest; open `snow` medium advisory awaits a newer build toolchain |
| Aether Rescue environment (B6) | **PARTIAL: QEMU rescue boot passed; repair branches TARGET-UNVERIFIED** | `build/live/config/includes.chroot/usr/bin/aether-rescue`; `tests/test_rescue.py`; `MISSION_LOG.md` Batch B6 | Run repair branches on a disposable installed QEMU disk; physical hardware NOT TESTED |
| Installer, persistence, LUKS2, users | **VERIFIED in QEMU only on the fresh B10 ISO; PARTIAL overall** | `release/b10-2026-12-18/regression/qa-results.txt`; `docs/INSTALL.md`; `scripts/qa-install.sh` | Text installer and all five regression stages ran on the fresh ISO; Calamares GUI/LUKS flow, installed-system Secure Boot and physical installs NOT TESTED |
| Security review (B9) | **HOST-VERIFIED + WSL scans; no open critical/high finding** | `SECURITY-REVIEW.md`; `.gitleaks.toml`; `tests/test_no_kiln_klim.py`; `MISSION_LOG.md` Batch B9 | `snow` medium and dependency advisories await a rustc ≥ 1.87 build toolchain; AppArmor enforcement and printing toggle TARGET-UNVERIFIED; the fresh B10 ISO now carries the B9 source fixes |
| Performance, regression and release qualification (B10) | **QEMU/KVM measured; fresh ISO regression passed; physical NOT TESTED; unsigned baseline** | `design/renders/perf/LINUX_BASELINE.md`; `release/b10-2026-12-18/B10_REPORT.md`; `release/b10-2026-12-18/BUILD_MANIFEST.md`; `MISSION_LOG.md` Batch B10 | Physical hardware and performance NOT TESTED; window cycles and GUI launch NOT MEASURED; idle RAM PARTIAL (577/603 MB vs 550 MB target); signed copy exists separately in `release/secure-boot-2026-12-19/REPORT.md` |
| Secure Boot signing (19 December 2026) | **PARTIAL: signatures VERIFIED and QEMU OVMF Secure Boot PASS; physical NOT TESTED** | `release/secure-boot-2026-12-19/REPORT.md`; `docs/SECURE_BOOT_SIGNING.md`; `scripts/check-secure-boot.sh`; `scripts/qa-secure-boot.sh`; `tests/test_secure_boot.py` | Vendor chain: Microsoft-signed shim, Debian-signed GRUB/kernel; additive AetherOS MOK signature (RSA-3072) and detached Ed25519 release signature; unsigned baseline unchanged; physical Secure Boot, MOK enrolment screen, installed-system boot and production key custody NOT TESTED |
| Physical hardware | **NOT TESTED** | `docs/HARDWARE_TEST_MATRIX.md` | 0 verified rows; out of scope on this host |
| Handoff and final report (B11) | **COMPLETE (documentation and evidence only; no image change)** | `release/b11-2026-12-19/FINAL_REPORT.md`; `TEST-PLAN.md`; `TEST-REPORT.md`; `MISSION_LOG.md` Batch B11 | Release 1 remains unqualified: physical hardware NOT TESTED, unsigned image and open items recorded in the final report |
| Release 1 qualification | **PLANNED/BLOCKED** | `docs/RELEASE_v0.0.1.md`; `release/b10-2026-12-18/B10_REPORT.md`; `release/b11-2026-12-19/FINAL_REPORT.md`; `release/secure-boot-2026-12-19/REPORT.md` | Physical matrix, production key custody, MOK enrolment and installed-system Secure Boot remain open; signed copy and QEMU OVMF evidence exist; B11 final gate and QEMU live smoke passed; Release 1 not qualified |

## Hardware test status

Every hardware row stays **NOT TESTED**; no physical machine was used.

| Hardware / function | Status | Evidence |
|---|---|---|
| Physical UEFI boot | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Physical BIOS boot | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Wi-Fi and Bluetooth | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Suspend and resume | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Audio and microphone | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Touchpad and keyboard | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| External displays (HDMI/DisplayPort) | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Secure Boot | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Battery and charging | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Webcam, printer, storage SMART | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| QEMU/KVM UEFI and BIOS desktop boot | **VERIFIED in QEMU only** | `release/b2-2026-12-17/B2_REPORT.md` |
| QEMU/KVM install and installed-disk boot (B8; rerun on the fresh B10 ISO) | **VERIFIED in QEMU only** | `release/b10-2026-12-18/regression/qa-results.txt`; `scripts/qa-install.sh` |
| QEMU/KVM 4 GB and 8 GB performance profiles (B10) | **VERIFIED in QEMU only** | `design/renders/perf/LINUX_BASELINE.md` |
| QEMU/KVM OVMF Secure Boot live desktop (unsigned baseline and signed copy) | VERIFIED in QEMU only | `release/secure-boot-2026-12-19/REPORT.md` |
| Physical Secure Boot / MOK enrolment | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| QEMU/KVM suspend | NOT TESTED | No suspend test exists |

## Known limitations

1. No physical hardware has been tested; 0 hardware matrix rows are verified.
2. Installer, persistence, partitioning, LUKS2 and installed-system boot were
   verified in QEMU only: B8 on a repacked ISO, and B10 reran all five
   `scripts/qa-install.sh` stages on the fresh ISO. No Calamares GUI/LUKS
   click-through and no physical install was run.
3. Secure Boot is PARTIAL: the unsigned baseline stays unsigned, and a signed
   copy adds a local AetherOS MOK signature to GRUB/kernel (vendor Debian
   signatures preserved) plus a detached Ed25519 release signature. There is no
   Microsoft-signed AetherOS shim, private keys are local test keys (not
   production custody), and physical Secure Boot, the MOK enrolment screen and
   installed-system Secure Boot are NOT TESTED. See
   `docs/SECURE_BOOT_SIGNING.md`.
4. COSMIC is not built; the desktop runs in cage with the shell as one window.
   `bench/window-cycles.sh` exits with `cosmic-term not found` in the guest,
   so window cycles are NOT MEASURED; GUI window open latency is not
   measured either.
5. The live image is live-only (`--debian-installer none`) and has passwordless
   sudo for the live user; the B8 installer removes that rule, the live user
   and all `NOPASSWD` files and locks root on the installed system (verified in
   QEMU).
6. Most shell engines are verified only against scripted/Windows backends;
   B4 added the Linux integration map, real health readers and the focus
   schedule, but Linux service actions (NetworkManager, PipeWire, UPower,
   polkit, nftables, AppArmor, APT, Flatpak) are still TARGET-UNVERIFIED on
   the target image, and the QEMU guest probe was not run in B4.
7. The AI daemon installation and the A/B update model are not implemented.
   B6 adds `aether-rescue` and the live rescue boot entries; its destructive
   repair branches were not run in the guest. B7 adds the `aether-connect`
   service with loopback tests and a QEMU guest probe of a repacked image; no
   real second device was paired, the guest window was not clicked and a fresh
   full live-build was not run. B8 adds the installer, persistence, LUKS2 and
   installed GRUB rescue entry, verified in QEMU only on a repacked ISO. B9
   adds the security review (`SECURITY-REVIEW.md`), Connect hardening and the
   Kiln/Klim exclusion test. B10 made one fresh full live-build from the B9
   tree (ISO `c9ce2080…`) and ran the five-stage install regression and both
   QEMU performance profiles on it; under QEMU `virtio-vga` the first session
   attempt segfaults in `libgallium` and the second attempt paints the desktop
   through `kms_swrast`. The Connect hardening was not re-probed in the guest.
8. Browser has no web engine; voice and screen control are not implemented.
9. Arabic localisation (shaping, bidi, RTL, font) is missing.
10. Linux boot, installed login, idle RAM/CPU, disk activity and command
    launch are measured in QEMU/KVM only (B10, 4 GB and 8 GB profiles);
    physical performance, frame pacing, GUI window launch and window cycles
    are NOT MEASURED. Idle RAM 577/603 MB is PARTIAL against the 550 MB
    target (under the 1024 MB hard gate).
11. B10 made one fresh full live-build; no second build was compared, so
    bit-for-bit reproducibility is not claimed. The B2 final ISO had been an
    incremental rebuild over the clean-clone build.
12. Session and failure guest checks used direct kernel boot of the same ISO;
    firmware-boot serial checks were not taken.
13. The offscreen renderer reports "not implemented" on the Windows host; live
    captures are produced in the environment where the renderer works.

## Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Documentation drifts from the tree | False status claims | `tests/check_counts.py`, `scripts/check-roadmap.py`, `tests/test_blueprint.py`, update this file in every batch commit |
| Blueprint goes stale as later batches land | Misleading source of truth | B4–B11 must update the status matrix and roadmap here before their commit |
| QEMU functional runs mistaken for hardware support | Unsafe claims | QEMU label on every result; hardware matrix stays NOT TESTED |
| Privilege prompts or service mutation in headless tests | Hung tests, broken host state | Disposable QEMU guests only; fixed argv lists; scripted runners for host tests |
| COSMIC build fails on trixie toolchain | Optional session blocked | Keep cage path as default and working; COSMIC stays optional |
| Installer or LUKS2 work breaks the live boot | Regression of the only bootable path | Run B2 QEMU regression after B8 changes; test installs on disposable disks |
| Secrets in logs or package lists | Leakage | No telemetry ADR-0015; gate secrets check; never log network secrets |
| Incremental build uses stale tree | Wrong image | `scripts/build-iso.sh` clears stage markers and replaces copied config (B2 fix); clean-clone build remains the reference |
| Signing key leak or loss | Forged release or lost update path | Keys live outside the repo (0600, gitignored); detached release signature; public cert/key in `release/secure-boot-2026-12-19/`; production needs offline/HSM custody (NOT TESTED) |

## Dependencies

- **Build host:** Debian 13.5 trixie (WSL2 works), live-build, debootstrap,
  squashfs-tools, xorriso, rustc/cargo 1.85.1, QEMU 10.0.13 with KVM, OVMF
  2025.02 and SeaBIOS. Recorded in `release/b2-2026-12-17/B2_REPORT.md`.
- **Host gate:** Python 3.11+ with `tomllib`, git, ShellCheck 0.12.0, Rust
  toolchain, and the Windows release binary for self-tests. Recorded in
  `docs/HOST_INSPECTION.md` and `README.md`.
- **Runtime packages:** lists in `build/live/config/package-lists/`;
  `scripts/check-packages.sh` checks package names against trixie.
- **External blockers:** physical hardware (Tier 1–3), a second device for
  Connect, a production signing host/HSM (local test keys cover only the
  evidence run), a management server/IdP, and a COSMIC build host.

## Decision log

The accepted decisions live in `docs/ADR.md` (16 records). Summary:

| ADR | Decision | Status |
|---|---|---|
| ADR-0001 | Base: Debian 13 trixie | Accepted |
| ADR-0002 | Kernel: Debian 6.12 LTS, no custom kernel | Accepted |
| ADR-0003 | Updates: APT + systemd-sysupdate A/B | Accepted; A/B not implemented |
| ADR-0004 | Filesystem: btrfs subvolumes in LUKS2 | Accepted target; installer plan in B8 decides exact format in ADR-0017 |
| ADR-0005 | Desktop: COSMIC 1.12 from pinned source | Optional; not built; cage fallback used |
| ADR-0006 | Rust + iced/libcosmic for future apps; native shell is egui (ADR-0016) | Accepted |
| ADR-0007 | Apps: ship COSMIC's with a thin Aether layer | Superseded in practice by native shell screens; not claimed on Linux |
| ADR-0008 | Sandboxing: Flatpak + bubblewrap + portals, AppArmor | Accepted; runtime untested |
| ADR-0009 | Firewall: nftables default-deny inbound | Accepted; policy untested |
| ADR-0010 | Secure Boot: Debian shim + MOK, honestly scoped | PARTIAL: local MOK + release signing verified; physical Secure Boot NOT TESTED |
| ADR-0011 | AI runtime: llama.cpp, on-demand, memory-capped; current tree Python CLI | Accepted; daemon not installed |
| ADR-0012 | Voice: whisper.cpp + Piper (R2) | Not started |
| ADR-0013 | Browser: Zen optional Flatpak (R2) | Not started; Zen-Lite shell exists |
| ADR-0014 | Theme pipeline: one TOML, generated per toolkit | Partly built; build step and runtime watcher are PLANNED (`docs/ADR.md`) |
| ADR-0015 | No telemetry, ads or crash uploads by default | Accepted and gated |
| ADR-0016 | Native shell Rust + egui/glow, offscreen captures | Accepted; shell runs in QEMU under cage |

B3 records no new ADR; ADR-0017 is reserved for the B8 installer evaluation.

## Release qualification checklist

Release 1 is **not qualified**. Each item is checked only with recorded
evidence.

| Item | Status | Evidence |
|---|---|---|
| Clean-clone Linux build produces an ISO whose structure check passes | Done in B2 (QEMU host) and repeated as a fresh full build in B10 (47 `check-iso.sh` checks); bit-for-bit reproducibility not measured | `release/b10-2026-12-18/BUILD_MANIFEST.md`; `release/b2-2026-12-17/B2_REPORT.md` |
| ISO boots to desktop under UEFI and BIOS in QEMU | Done in B2; B10 fresh ISO ran the UEFI live desktop, UEFI install/boot and best-effort BIOS in QEMU | `release/b10-2026-12-18/regression/qa-results.txt`; `release/b2-2026-12-17/B2_REPORT.md` |
| Wizard, lock screen and `nomodeset` failure path in QEMU | Done in B2 (QEMU only) | `release/b2-2026-12-17/B2_REPORT.md` |
| Host gate green with documented counts, roadmap and blueprint checks | Done on host: 31 passed, 0 failed, 1 skipped after Secure Boot signing (2 AI symlink tests skipped on Windows; B10/B11 recorded 30; WSL build gate 30 passed, 0 failed, 1 justified AI skip) | `tests/run-all.sh`; `release/secure-boot-2026-12-19/gate.txt`; `MISSION_LOG.md` |
| Blueprint exists with evidence-based status and passes its test | Done in B3 | `tests/test_blueprint.py`; this file |
| Installer installs to a blank QEMU disk and boots without the ISO | Done in B8 on a repacked ISO and rerun in B10 on the fresh ISO (QEMU UEFI + best-effort BIOS, greetd login, cold reboot); Calamares GUI/LUKS flow not run | `release/b10-2026-12-18/regression/qa-results.txt`; `scripts/qa-install.sh` |
| Persistence survives reboot; real user login; no passwordless sudo | Done in B8 and rerun in B10 on the fresh ISO (live persistence, installed login, passwordless sudo refused, root locked, live user removed) | `release/b10-2026-12-18/regression/qa-results.txt` |
| Optional LUKS2 install boots with passphrase | Done in B8 and rerun in B10 on the fresh ISO (LUKS2 argon2id unlock, `/dev/mapper/aether-root`); Calamares LUKS flow not clicked | `release/b10-2026-12-18/regression/qa-results.txt` |
| AetherOS Rescue entry boots and exports diagnostics | Done in QEMU on a repacked B2 ISO (B6): `aether-rescue.service` active on tty1, `greetd` inactive, no desktop session, `--summary` and `--collect` exported 12 files; repair branches not run | `build/live/config/includes.chroot/usr/bin/aether-rescue`; `tests/test_rescue.py`; `MISSION_LOG.md` Batch B6 |
| Real package install/remove/update through the Store | Done on WSL Debian 13.5 with `aether-shell --store-probe` (real `hello` install and removal, search, detail, origin and signature state, wrong-id refusal); QEMU guest probe not run | `shell/src/store.rs`; `tests/fixtures/apt/`; `MISSION_LOG.md` Batch B5 |
| Linux integration probe for control, health, focus, network, power, audio, display | Done on host and WSL Linux; QEMU guest probe not run | `docs/LINUX_INTEGRATION.md`; `scripts/qa-linux-integration.sh`; `MISSION_LOG.md` Batch B4 |
| Connect service loopback pair/transfer tests in the image | Done on host and WSL Debian 13.5 (24 unit + 2 loopback tests, B9 adds three; pair, connect, send/fetch digest, cancel/resume, revoke, beacon source filter, pending expiry, symlink refusal); repacked ISO check-iso passed 35 checks and QEMU guest ran `--version`/`devices`; fresh full live-build and real device NOT TESTED | `services/aether-connect/tests/loopback.rs`; `tests/test_connect.py`; `SECURITY-REVIEW.md`; `MISSION_LOG.md` Batch B7/B9 |
| Security review, firewall/AppArmor/sandbox checks and no-telemetry audit | Done in B9: `SECURITY-REVIEW.md` (no open critical/high; scanner findings fixed or explained); firewall default-deny config installed and drop log seen in the B7 guest; AppArmor enforcement and printing toggle not probed in a guest | `SECURITY-REVIEW.md`; `tests/test_no_kiln_klim.py`; `MISSION_LOG.md` Batch B9 |
| Performance numbers (boot, login, idle memory, launch) on the target | Done in QEMU/KVM in B10 (4 GB and 8 GB profiles, installed-disk login, bench-idle, diskstats, command launch); idle RAM PARTIAL (577/603 MB vs 550 MB target); physical hardware, window cycles, GUI launch and frame pacing NOT MEASURED / NOT TESTED | `design/renders/perf/LINUX_BASELINE.md`; `release/b10-2026-12-18/B10_REPORT.md` |
| Physical hardware matrix, physical boot and hardware functions | NOT TESTED | `docs/HARDWARE_TEST_MATRIX.md` |
| Secure Boot signing and QEMU OVMF boot | Done on the signed ISO copy and unsigned baseline in QEMU/KVM only: vendor Debian/Microsoft chain verified; additive AetherOS MOK signature; detached Ed25519 release signature; OVMF Secure Boot live desktop PASS on both; physical Secure Boot, MOK enrolment and installed-system boot NOT TESTED; no production key custody | `release/secure-boot-2026-12-19/REPORT.md`; `docs/SECURE_BOOT_SIGNING.md` |

## Roadmap

Status after the Secure Boot signing follow-up on branch `mission/aether-os-2026-12`:

| Batch | Name | Status |
|---|---|---|
| B0 | Checkpoint and source-control integrity | Done |
| B1 | Host gate fixes and documentation truth | Done |
| B2 | Linux build, boot and session verification | Done (QEMU only; no physical hardware) |
| B3 | Master blueprint and truth pass | Done (this document, `tests/test_blueprint.py`, doc truth pass) |
| B4 | Control Centre, System Health and Focus integration | Done on host and WSL Linux; QEMU guest probe not run |
| B5 | App Shelf / Store real package backend | Done on host and WSL Linux; QEMU guest probe not run |
| B6 | Aether Rescue offline environment | Done on host, WSL script run and QEMU rescue boot of a repacked ISO; repair branches TARGET-UNVERIFIED; no physical hardware |
| B7 | Aether Connect service | Done on host, WSL Linux and QEMU guest probe of a repacked image (crate tests + loopback pair/transfer + `--version`/`devices`); fresh full live-build and real device NOT TESTED; B9 security review recorded in `SECURITY-REVIEW.md` |
| B8 | Installer, persistence, encryption, users | Done in QEMU on a repacked ISO: UEFI + best-effort BIOS install, installed greetd/agreety desktop, cold reboot, live persistence, LUKS2 boot, users/root policy, rescue entry and live desktop; fresh full live-build, Calamares GUI/LUKS flow, Secure Boot and physical installs NOT TESTED |
| B9 | Security hardening and security review | Done: `SECURITY-REVIEW.md`, Connect hardening, gitleaks allowlists, osv-scanner advisories explained with owners, Kiln/Klim exclusion test, host gate green; no open critical/high finding |
| B10 | Performance, regression and release qualification | Done in QEMU/KVM: fresh full build ISO `c9ce2080…`, 4 GB and 8 GB perf profiles and installed-disk login measured, five-stage install regression passed on the fresh ISO, release artefacts in `release/b10-2026-12-18/`; physical hardware NOT TESTED, unsigned artifact, window cycles/GUI launch NOT MEASURED |
| B11 | Handoff and final report | Done: `release/b11-2026-12-19/FINAL_REPORT.md`, `TEST-PLAN.md`, `TEST-REPORT.md`; final gate 30 passed / 0 failed / 0 skipped, docs checks and QEMU/KVM live desktop smoke passed; no image change; physical hardware NOT TESTED, Release 1 not qualified |
| Secure Boot signing (19 Dec 2026) | Signing plan and implementation | Done in QEMU/KVM only on the signed copy and unsigned baseline: vendor chain verified, AetherOS MOK signature added to GRUB/kernel/`efi.img`, Ed25519 release signature, 12 Secure Boot checks and 47 check-iso checks passed, OVMF Secure Boot live desktop PASS; unsigned baseline unchanged; physical Secure Boot, MOK enrolment and installed-system boot NOT TESTED |

B11 and every later batch must update this blueprint, re-run
`python tests/test_blueprint.py`, and keep hardware rows NOT TESTED until a
physical run is recorded.

## Evidence index

- `release/b2-2026-12-17/B2_REPORT.md` — B2 host, build, QEMU results, evidence
  index and open items.
- `release/b10-2026-12-18/B10_REPORT.md` — B10 fresh build, QEMU performance
  profiles, install regression, release artefacts and reproducibility record.
- `release/b11-2026-12-19/FINAL_REPORT.md` — B11 final handoff report; raw
  final gate, docs checks and QEMU live smoke outputs are in
  `release/b11-2026-12-19/final/`.
- `release/secure-boot-2026-12-19/REPORT.md` — Secure Boot signing report:
  public MOK certificate and release key, chain checks, Ed25519 signature,
  QEMU OVMF Secure Boot results for the unsigned baseline and signed copy,
  and the physical/installed-system limits.
- `docs/SECURE_BOOT_SIGNING.md` — signing plan, trust chain, commands and
  limits; scripts `scripts/secure-boot-keygen.sh`, `scripts/sign-iso.sh`,
  `scripts/sign-release.sh`, `scripts/check-secure-boot.sh`,
  `scripts/qa-secure-boot.sh`, `scripts/qa_secure_boot_driver.py` and test
  `tests/test_secure_boot.py`.
- `TEST-PLAN.md`, `TEST-REPORT.md` — final test plan and test report.
- `design/renders/perf/LINUX_BASELINE.md` — B10 QEMU/KVM baseline with method,
  raw outputs and NOT TESTED physical hardware statement.
- `docs/ENGINEERING_PLAN.md` — mission constraints, batch definitions and B0–B2
  records.
- `docs/IMPLEMENTATION_ROADMAP.md` — 23 specifications, milestones, gap
  register and blocked-item inventory.
- `docs/V0_1_IMPLEMENTATION_MATRIX.md` — reconciled implementation matrix.
- `docs/HARDWARE_TEST_MATRIX.md` — hardware slots, all NOT TESTED.
- `docs/RUNBOOK_BUILD_HOST.md` — build host setup and first-run guidance.
- `docs/RELEASE_v0.0.1.md` — release notes with B2, B10, B11 and Secure Boot
  signing update banners; the 15 December image stays preserved.
- `BOOT_READINESS.md`, `BOOT_REPORT.md` — boot readiness history and 15
  December report.
- `ARCHITECTURE.md` — architecture, service table and memory estimates.
- `docs/ADR.md` — architecture decision records.
- `docs/THREAT_MODEL.md` — assets, adversaries, mitigations and residual risk.
- `MISSION_LOG.md` — chronological record including B0 through B11 and the
  Secure Boot signing follow-up.
- `docs/AETHER_CONNECT.md` — Connect design, the native `aether-connect`
  service, its commands, key store and loopback tests.
- `docs/AETHER_RECOVERY.md` — recovery design and the AetherOS Rescue menu.
- `docs/LINUX_INTEGRATION.md` — B4 feature → service → command → fallback map
  and engine audit.
- `scripts/qa-linux-integration.sh`, `tests/test_linux_integration.py`,
  `tests/fixtures/linux/` — B4 Linux probe, checks and recorded fixtures.
- `README.md` — front page summary and documented counts.
- `tests/run-all.sh` — host gate that runs the blueprint test.
- `scripts/qa-b2.py` — QEMU B2 driver used for the committed evidence.
- `scripts/check-iso.sh`, `scripts/check-boot-assets.sh`,
  `scripts/lint-design.sh`, `scripts/check-roadmap.py`,
  `tests/check_counts.py`, `tests/test_blueprint.py` — automated checks.
