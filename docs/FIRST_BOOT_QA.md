# AetherOS first-boot QA

Two parts: the automated check on the build host, and the manual check on a
real machine. Run both before a release.

## 1. Automated check on the build host

Needs Debian 13, `qemu-system-x86_64`, `socat`, KVM and root. It does not write
to any disk or USB device.

```bash
sudo bash scripts/qa-first-boot.sh dist/aetheros-0.0.1-amd64.iso
```

It boots the ISO's kernel and initrd with a serial console, waits for
`aether login:`, logs in as `aether` / `aether`, runs the checks below, takes
screenshots and writes `/srv/aether-qa/serial.log` and `attach.log`. It then
boots the same image again with `aether.rescue=1` and checks that
`aether-rescue` is active, `greetd` is inactive, and `aether-rescue --summary`
and `--collect` work; those logs go to `/srv/aether-qa/rescue/`.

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
| Press Enter on `Live system (amd64)` | Kernel messages, then a short wait | `[ ]` |
| Wait for the desktop | Aether panel, dock, wallpaper, "Welcome to AetherOS" | `[ ]` |
| No login prompt appears | Session starts as `aether` automatically | `[ ]` |
| Keyboard | Letters appear, shortcuts work | `[ ]` |
| Touchpad and click | Pointer moves, clicks register | `[ ]` |
| Screen | Fits the panel; no cropping or wrong resolution | `[ ]` |
| Network | Wi-Fi or cable connects; panel shows the state | `[ ]` |
| Clock and date | Correct after network connects | `[ ]` |
| Audio | Test sound plays (optional) | `[ ]` |
| Shut down from the shell | Machine powers off; Windows still boots | `[ ]` |

## 4. If something fails

The image is built to explain itself.

0. If the desktop does not start, reboot and choose **AetherOS Rescue (no
desktop)** in the boot menu, or run `sudo aether-rescue` from a console.
Option 1 prints the summary and option 2 exports the logs to a directory.
1. Press **Ctrl+Alt+F2**. A console appears on VT2.
2. Log in as `aether`, password `aether`.
3. Read the session log: `cat /run/aether-session.log`.
4. Read the boot log: `journalctl -b -p err`.
5. Check the unit: `systemctl status greetd`.
6. Report the last 30 lines of the session log, the output of `journalctl -b -p err`, and the point in the checklist where it failed.

Never install or repair anything on the internal disk to make a test pass.
