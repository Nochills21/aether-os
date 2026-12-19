# AetherOS first-boot QA

Two parts: the automated check on the build host, and the manual check on a
real machine. Run both before a release.

## 1. Automated check on the build host

Needs Debian 13, `qemu-system-x86_64`, `socat`, KVM and root. It does not write
to any disk or USB device.

```bash
sudo bash scripts/qa-first-boot.sh dist/aetheros-0.0.1-amd64.iso
```

It boots the ISO's kernel and initrd with a serial console and `aether.qa=1`.
The live image has no password; that kernel argument enables a gated serial
autologin drop-in for QA only. It waits for the `aether@aether` shell, runs the
checks below, takes screenshots and writes `/srv/aether-qa/serial.log` and
`attach.log`. It then boots the same image again with `aether.rescue=1` and
checks that `aether-rescue` is active, `greetd` is inactive, and
`aether-rescue --summary` and `--collect` work; those logs go to
`/srv/aether-qa/rescue/`. The installed-system finish scripts remove the QA
drop-in and the live VT2 autologin.

Pass criteria:

- `uid=1000(aether)` and the expected groups.
- `systemctl is-active greetd` prints `active`.
- `loginctl` shows an `aether` session on `tty1`.
- `/run/aether-session.log` ends with a running session, not a panic.
- `systemctl --failed` lists no units.
- The screenshot shows the Aether panel and the "Welcome to AetherOS" window.

Then convert the screenshot:

```bash
python3 tmp/ppm2png.py /srv/aether-qa/shot-desktop.ppm /tmp/desktop.png
```

## 1a. Batch 6 lifecycle driver

`scripts/qa_batch6.py` runs on the Debian/WSL KVM build host as root:

```bash
python3 scripts/qa_batch6.py uefi dist/aetheros-0.0.1-amd64.iso /srv/aether-batch6/qa/uefi
python3 scripts/qa_batch6.py live dist/aetheros-0.0.1-amd64.iso /srv/aether-batch6/qa/live
python3 scripts/qa_batch6.py installed dist/aetheros-0.0.1-amd64.iso /srv/aether-batch6/qa/installed --disk /srv/aether-batch6/install/disk-uefi.qcow2
```

- `uefi`: boots the real ISO under OVMF/GRUB, captures the boot menu, presses
  Enter, waits for the 1280x800 desktop (an 800x600 menu cannot count), and
  captures the VT2 console.
- `live`: boots with a persistence volume and `aether.qa=1`, runs the serial
  checks, completes the Welcome wizard with QMP input, checks the new hash and
  saved state, then cold-reboots and checks that the wizard stays closed.
- `installed`: boots an installed disk, logs in at the installed login, checks
  the installed PAM wrong/right password path and reboot persistence. Batch 6
  is **BLOCKED** at the installed text login (QMP input did not register); see
  `docs/LAUNCH_CHECKLIST.md`.

Results and screenshots are saved under the work directory. Batch 6 raw output
is in `release/batch6-2026-12-19/`.

## 1b. Automated install and persistence check (Batch B8)

`scripts/qa-install.sh ISO [WORK]` runs on a Linux KVM host (WSL Debian 13)
as root and only touches disposable images under `WORK`. It is the
installer/persistence counterpart to `qa-first-boot.sh`:

- runs `scripts/check-iso.sh` on the ISO;
- boots the live ISO with a blank qcow2 disk as `/dev/vda`, runs
  `sudo aether-installer --auto --disk /dev/vda --erase-disk --user alice
  --hostname aether --password-file ... --efi` (and `--bios` as best effort);
- boots the installed disk under OVMF UEFI without the ISO: login as `alice`,
  `sudo -n` refused, `sudo` accepts the password, root locked, live `aether`
  removed, greetd active, agreety desktop login with cage + aether-shell,
  `AetherOS Rescue (no desktop)` in `/boot/grub/grub.cfg`, `apt-get update`,
  cold reboot keeps a created user file;
- tests persistence: ext4 image labelled `persistence` with `persistence.conf`
  (`/ union`), boot with `persistence-label=persistence`, then reboot and
  check a saved file, NetworkManager profile and `~/.config/aether/shell.toml`;
- tests LUKS2: `--encrypt --passphrase-file`, boot the installed disk, enter
  the passphrase on the serial console, login and check
  `/dev/mapper/aether-root`;
- takes and checks OVMF VGA screendumps of the installed desktop (after the
  agreety login) and of the live desktop: the GRUB menu is selected with one
  Enter key, and a stage passes only when the frame is at least 1024x768 with
  varied colour and is not mostly black, so a GRUB menu or text console does
  not count as a desktop.

Results are written to `WORK/qa-results.txt` and `MISSION_LOG.md` Batch B8.
The Calamares graphical flow is configured but NOT clicked through by this
script, and physical installs remain NOT TESTED.

## 2. Write the USB stick

1. Insert an 8 GB or larger stick. Identify it with `lsblk -o NAME,SIZE,MODEL,TRAN`.
2. Write in DD mode, not ISO mode: `dd if=dist/aetheros-0.0.1-amd64.iso of=/dev/sdX bs=8M status=progress conv=fsync`.
   On Windows use Rufus in DD mode or balenaEtcher.
3. Check the written data against `dist/aetheros-0.0.1-amd64.iso.sha256`.

This erases the stick. It does not touch internal disks.

## 3. Manual first-boot checklist

Firmware: Secure Boot off, USB boot on, Fast Boot off.

| Step | Expected result | Pass |
|---|---|---|
| Power on with the stick, open the boot menu | AetherOS entry or `UEFI: <stick>` | `[ ]` |
| Choose the USB device | GRUB (UEFI) or syslinux (BIOS) menu | `[ ]` |
| Choose `AetherOS Rescue (no desktop)` | Rescue menu appears on tty1; no desktop starts | `[ ]` |
| Press 0 to exit rescue, then reboot into the live entry | Desktop starts as before | `[ ]` |
| Press Enter on `AetherOS Live (amd64)` | Kernel messages, then a short wait | `[ ]` |
| Wait for the desktop | Aether panel, dock, wallpaper, "Welcome to AetherOS" | `[ ]` |
| No login prompt appears | Session starts as `aether` automatically | `[ ]` |
| Keyboard | Letters appear, shortcuts work | `[ ]` |
| Touchpad and click | Pointer moves, clicks register | `[ ]` |
| Screen | Fits the panel; no cropping or wrong resolution | `[ ]` |
| Network | Wi-Fi or cable connects; panel shows the state | `[ ]` |
| Clock and date | Correct after network connects | `[ ]` |
| Audio | Test sound plays (optional) | `[ ]` |
| Shut down from the shell | Machine powers off; Windows still boots | `[ ]` |

## 3b. Manual installed-system checklist (physical hardware, NOT TESTED)

After a physical install from the live desktop entry `Install AetherOS`
(Calamares) or the text installer `sudo aether-installer`, remove the USB
stick and check:

| Step | Expected result | Pass |
|---|---|---|
| Power on with only the installed disk | GRUB menu lists AetherOS and `AetherOS Rescue (no desktop)` | `[ ]` |
| Choose the normal entry | greetd shows a login prompt on VT1 | `[ ]` |
| Log in with the created user and password | cage + Aether shell desktop starts | `[ ]` |
| Run `sudo -n true` then `sudo true` | First fails; second asks for your password | `[ ]` |
| Create a file in your home, reboot | The file is still there | `[ ]`
| Choose `AetherOS Rescue (no desktop)` | Rescue menu appears on tty1, no desktop session | `[ ]`
| If LUKS2 was chosen | Initramfs asks for the passphrase; login works after entry | `[ ]`
| Boot live USB with a persistence medium | `AetherOS (persistent)` keeps saved files, Wi-Fi profile and shell setting after reboot | `[ ]`

Do not attempt disk encryption without a recorded passphrase: there is no
recovery key, and AetherOS Rescue cannot decrypt the disk.

## 4. If something fails

The image is built to explain itself.

0. If the desktop does not start, reboot and choose **AetherOS Rescue (no
desktop)** in the boot menu, or run `sudo aether-rescue` from a console.
Option 1 prints the summary and option 2 exports the logs to a directory.
1. Press **Ctrl+Alt+F2**. A console appears on VT2 and logs in as `aether`
   automatically on the live image.
2. Read the session log: `cat /run/aether-session.log`.
4. Read the boot log: `journalctl -b -p err`.
5. Check the unit: `systemctl status greetd`.
6. Report the last 30 lines of the session log, the output of `journalctl -b -p err`, and the point in the checklist where it failed.

Never install or repair anything on the internal disk to make a test pass.
