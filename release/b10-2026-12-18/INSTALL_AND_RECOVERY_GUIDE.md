# AetherOS 0.0.1 — install and recovery guide (Batch B10)

This guide describes the B10 ISO
(`c9ce2080bee5a620aa95b5406021a95b824dcf71cb4e85d089cd24492c88763f`,
1,413,529,600 bytes). It summarises the full guides in `docs/INSTALL.md` and
`docs/AETHER_RECOVERY.md`. **Every disk operation below erases the chosen
disk. Physical installs and USB media are NOT TESTED.**

## Before you start

- Verify the image:

  ```bash
  sha256sum -c aetheros-0.0.1-amd64.iso.sha256
  ```

- Boot the ISO in UEFI or BIOS mode. The live desktop starts by itself as user
  `aether` (password `aether` on the serial console). The live user has
  passwordless sudo on the live medium only.
- Live persistence is available with a partition labelled `persistence`
  holding `persistence.conf` with `/ union` (verified in QEMU in B8 and again
  on this ISO in the B10 regression).

## Install

### Text installer (tested path)

1. From the live desktop open `Install AetherOS`, or on a console run
   `sudo aether-installer --list-disks` and then `sudo aether-installer`.
2. The installer erases the chosen disk and writes a GPT layout: 1 MiB
   `bios_grub`, 512 MiB ESP, 1 GiB `/boot`, and the rest as ext4 `/` (or
   LUKS2 + ext4 with `--encrypt`).
3. It creates the user you name, locks the root account, removes the live user
   and every `NOPASSWD` sudoers rule, points greetd at `agreety` on VT1 and
   installs GRUB with an `AetherOS Rescue (no desktop)` entry.
4. Scripted form (destructive, `--erase-disk` is required):

   ```bash
   printf '%s' 'a-long-password' > /root/pw.txt && chmod 600 /root/pw.txt
   sudo aether-installer --auto --disk /dev/vda --erase-disk \
     --user alice --hostname aether --password-file /root/pw.txt --efi
   ```

   Add `--encrypt --passphrase-file /root/luks.txt` for LUKS2 root. Use
   `--bios` instead of `--efi` for best-effort BIOS GRUB.

### Graphical installer (Calamares)

The image carries Calamares 3.3.14 with AetherOS branding and modules for
erase-disk/manual partitioning, users, LUKS2 option, unpackfs, bootloader and
finish script. **The Calamares click-through and its LUKS flow were not
clicked in the headless QEMU tests: TARGET-UNVERIFIED.**

### Installed system defaults

- greetd runs `agreety` on VT1; log in with the user and password you created.
- No passwordless sudo; root is locked; the live user `aether` is removed.
- GRUB has a normal entry and `AetherOS Rescue (no desktop)`.
- The live-only packages and `live-config` dependency are removed.
- `apt-get update` works over QEMU user-mode networking (verified in QEMU).

## Recovery

- **Boot menu:** select `AetherOS Rescue (no desktop)` (installed GRUB) or the
  `AetherOS Rescue` live entry. `aether-rescue.service` runs on tty1 with no
  desktop and no greetd. `aether-rescue --summary` prints the state;
  `aether-rescue --collect` exports diagnostics to a target folder.
- **A failed desktop:** `/run/aether-session.log` records each renderer
  attempt, `aether-doctor` writes graphics facts, the console moves to VT2
  (log in there), and `sudo systemctl restart greetd` retries.
- **From the live ISO:** mount the installed root, inspect logs, back up files
  with `aether-rescue --collect`, then reboot. The destructive repair
  branches of `aether-rescue` (`--repair-*`) were not run in the guest and are
  TARGET-UNVERIFIED.
- **Encrypted installs:** unlock the LUKS2 root with the passphrase at boot;
  `/boot` stays unencrypted so GRUB can load the kernel and initramfs.
- **Aether Recovery window:** snapshots (snapper/Btrfs), restic backups and
  update rollback; engine tests pass on the host. Actions against real
  snapper/restic on the target image are TARGET-UNVERIFIED.

## What was verified on this ISO (QEMU/KVM only)

The `scripts/qa-install.sh` regression on the fresh B10 ISO ran the five
stages (UEFI install/boot/cold reboot, persistence, encrypted LUKS2, BIOS best
effort, live OVMF desktop). Results are in
`release/b10-2026-12-18/regression/qa-results.txt`. The earlier B8 run on a
repacked ISO is in `MISSION_LOG.md` Batch B8. No physical install, USB write
or Calamares click-through was run.
