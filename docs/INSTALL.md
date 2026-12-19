# Installing AetherOS, persistence and recovery

AetherOS 0.0.1 boots as a live system from the ISO/USB image and can install
itself to a disk. This page describes both install paths, live persistence,
encryption limits, and the supported recovery path. Every disk operation in
this page erases the chosen disk. Test installs run only on disposable QEMU
disks; physical installs are NOT TESTED.

## 1. Installer options (Batch B8)

ADR-0017 records the decision. Two front-ends share the same layout and rules:

- **Calamares 3.3.14 (graphical).** The image includes Calamares from Debian 13
  trixie and an AetherOS configuration under `/etc/calamares/`: branding,
  welcome, locale, keyboard, partition (erase-disk and manual partitioning),
  users, summary, mount, unpackfs from
  `/run/live/medium/live/filesystem.squashfs`, fstab, bootloader,
  packages (removes live-only packages), shellprocess finish script and
  finished. The desktop application entry `Install AetherOS` starts it through
  `aether-installer-launcher`. Calamares has no answer-file mode and was not
  clicked through in the headless QEMU test; the graphical flow is
  TARGET-UNVERIFIED.
- **Text installer `aether-installer` (tested path).** Fixed-argv shell
  installer with the same layout and account rules. Run it with
  `sudo aether-installer` from a live console or from the desktop or Welcome
  screen entry `Install AetherOS` (it opens Aether Terminal with the command
  ready; press Enter).

### Layout (automatic erase-disk)

GPT with four partitions (the first is a standard 1 MiB BIOS boot partition
so best-effort BIOS GRUB can embed `core.img` on GPT; UEFI ignores it):

| Partition | Size | Filesystem | Mount |
| --- | --- | --- | --- |
| 1 | 1 MiB | none (`bios_grub` flag) | not mounted |
| 2 | 512 MiB | FAT32 (ESP) | `/boot/efi` |
| 3 | 1 GiB | ext4 | `/boot` |
| 4 | rest | ext4 (or LUKS2 + ext4 with `--encrypt`) | `/` |

`/home` lives inside `/`. The separate `/boot` stays unencrypted with LUKS2 so
GRUB can load the kernel and initramfs; Debian's `cryptsetup-initramfs` then
unlocks the root filesystem. Manual partitioning with confirmation is
available in the Calamares partition page. The text installer erases the whole
chosen disk and asks for typed confirmation (`ERASE <disk>`) in interactive
mode.

### Text installer commands

```bash
sudo aether-installer --list-disks
# Interactive: lists disks, asks user/hostname/password, optional LUKS2
# passphrase, and requires typing ERASE /dev/vdX.
sudo aether-installer

# Scripted install (destructive: --erase-disk is required):
printf '%s' 'correct-horse-battery' > /root/pw.txt && chmod 600 /root/pw.txt
sudo aether-installer --auto --disk /dev/vda --erase-disk \
  --user alice --hostname aether --password-file /root/pw.txt --efi

# Encrypted install:
printf '%s' 'another-long-passphrase' > /root/luks.txt && chmod 600 /root/luks.txt
sudo aether-installer --auto --disk /dev/vda --erase-disk \
  --user alice --hostname aether --password-file /root/pw.txt \
  --encrypt --passphrase-file /root/luks.txt --efi
```

The installer:

- refuses the live medium disk, partition devices, mounted disks and disks
  smaller than 6 GiB;
- unpacks the live squashfs into the target, writes fstab, hostname, user
  groups, `agreety` login on VT1 (`greetd`, explicitly wanted by
  `graphical.target` and with the live-only `live-config` drop-in removed),
  removes the live login banner and `/etc/debian_chroot` marker, removes the
  live account when a different user is chosen, removes the live passwordless
  rule and any `NOPASSWD` sudoers file, locks the root account and checks
  sudoers with `visudo`;
- removes `live-boot`, `live-config`, `live-tools` and live task packages,
  updates initramfs, installs GRUB (UEFI first with the removable
  `EFI/BOOT/BOOTX64.EFI` fallback; BIOS best effort with `grub-pc-bin`) and
  adds the installed GRUB entry `AetherOS Rescue (no desktop)`.

Account policy: lower-case user names, 1–32 characters (`[a-z0-9_-]`,
not `root`); hostname 1–63 characters (`[a-z0-9-]`); password or passphrase
8–128 characters, no whitespace, and different from the user name. Secrets are
read from mode-0600 files or from the terminal; they are never put on a command
line. The installed system has no passwordless sudo and no live autologin.

### Secure Boot note

The live ISO keeps Debian's Microsoft-signed shim and Debian-signed GRUB and
kernel. The signed copy adds an additive AetherOS MOK signature on GRUB and
live kernels plus a detached Ed25519 release signature. AetherOS has no
Microsoft-signed shim of its own, and the installed GRUB written by the
installer was not tested under Secure Boot. **Physical Secure Boot, MOK
enrolment and installed-system Secure Boot are NOT TESTED.** Do not assume
Secure Boot firmware accepts the installed bootloader without a physical test.
See `docs/SECURE_BOOT_SIGNING.md`.

### First boot of the installed disk

Remove the ISO and boot the disk. GRUB starts the installed kernel; `greetd`
shows `agreety` on VT1 and runs `/usr/bin/aether-session` after the real
account password is entered. Kernel command line includes
`console=tty0 console=ttyS0,115200`, so a serial console also gets a login
prompt for diagnostics.

## 2. Disk encryption (LUKS2)

- Optional with the text installer: `--encrypt --passphrase-file FILE`
  formats partition 3 with `cryptsetup luksFormat --type luks2 --pbkdf argon2id`
  and unlocks it through `/etc/crypttab` in the initramfs.
- Calamares offers LUKS2 on the partition page (`luksGeneration: luks2`); the
  whole-root encrypted layout with Argon2id can fail to boot through GRUB if
  `/boot` is inside the encrypted root. Use a manual separate `/boot` or the
  text installer. The Calamares encryption flow was not clicked through in
  QEMU.
- **There is no recovery key.** A forgotten passphrase means the data cannot
  be read. AetherOS Rescue cannot decrypt the disk. Keep the passphrase in a
  safe place and keep restic backups on a separate disk.
- `/boot` is unencrypted, so kernel and initramfs are readable; it contains no
  user data.

## 3. Live persistence (8A)

The live image uses Debian `live-boot` `1:20250815~deb13u1` in trixie. Its
persistence file is `persistence.conf`, its default partition label is
`persistence`, and the kernel argument is `persistence`
(`persistence-label=persistence` selects that label). No extra package is
needed: `live-boot` is already installed in the live image.

Both bootloaders gain an `AetherOS (persistent)` entry (syslinux for BIOS,
GRUB for UEFI). Normal live and rescue entries are unchanged.

Create a persistence medium (this erases the stick or partition):

1. On a second USB stick or spare partition, create an ext4 filesystem with
   label `persistence`: `sudo mkfs.ext4 -L persistence /dev/sdX1`.
2. Mount it and write `persistence.conf` with one line:
   `/ union`
   (`union` overlays the whole live root; `/home` alone would persist only
   home, not NetworkManager profiles).
3. Unmount it, attach it to the machine and choose `AetherOS (persistent)`
   in the boot menu.

Saved files under `/home/aether`, NetworkManager profiles in
`/etc/NetworkManager/system-connections/`, and shell settings in
`~/.config/aether/shell.toml` then survive a reboot on the same persistence
medium. Without a persistence medium the persistent entry still boots as a
normal live system. Limits: the persistence medium is not encrypted by this
setup, it is not a backup, and it is tied to this image version.

## 4. Recovery and rollback (8D)

The installed GRUB menu has `AetherOS Rescue (no desktop)`. It boots the
installed kernel with `aether.rescue=1`; the `aether-rescue.service` unit owns
tty1 and `greetd` is skipped. The same menu as live media provides summary,
log export, read-only `fsck -n`, confirmed filesystem/bootloader/package
repair, network check and rsync user-data backup.

Snapshots and A/B image rollback (`systemd-sysupdate`, btrfs subvolumes,
snapper) are **PLANNED and not implemented** for this release. ADR-0003 and
ADR-0004 record the intended design; do not rely on them. The supported
recovery path in 0.0.1 is AetherOS Rescue plus restic backups on a separate
disk (Aether Recovery window).

## 5. Security defaults after install

Verified by static review and the Batch B8 QEMU install stages (details in
`SECURITY-REVIEW.md`):

- The installed system has no passwordless sudo: the live rule
  `/etc/sudoers.d/010-live-user` and any `NOPASSWD` sudoers file are removed,
  sudoers is checked with `visudo -cf` first, the root account stays locked,
  and the live user is removed when a different account is created.
- Secrets never appear on a command line. The LUKS passphrase goes to
  `cryptsetup --key-file -` on stdin and the account password to `chpasswd` on
  stdin; secret files given to the installer must be mode 0600.
- `nftables.service` is enabled with a default-deny inbound policy; no inbound
  port is open by default. There is no telemetry and no crash uploader.
- APT uses signed repository metadata; no insecure APT flags are configured.
- There is no recovery key for LUKS2, and `/boot` is not encrypted.

## 6. Verification status

Recorded in `MISSION_LOG.md` Batch B8 and `docs/ENGINEERING_PLAN.md`:

- Host static checks and installer self-test: see Batch B8 log.
- QEMU/KVM install tests run only on disposable qcow2 disks; results are
  recorded in Batch B8.
- **NOT TESTED:** physical installs, Secure Boot, real hardware, a fresh full
  live-build with the new package list, the Calamares graphical flow,
  Calamares LUKS flow, and BIOS install unless the Batch B8 log names it.
