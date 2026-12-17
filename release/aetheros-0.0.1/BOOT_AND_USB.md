# Boot AetherOS 0.0.1

## 1. In VMware Workstation

The VM used for testing is ready at `tmp/vmware-aether/vm2/aether-uefi.vmx`.
It has the ISO attached as an IDE CD-ROM and EFI firmware. To make a new VM
instead:

1. **File > New Virtual Machine > Custom.**
2. Guest operating system: **Linux**, version **Debian 12 or later, 64-bit**.
3. Firmware: **UEFI**. Secure Boot: **off**.
4. Memory: **4096 MB** or more. CPUs: **2** or more.
5. Network: **NAT** (or Bridged if the host is on a wired network).
6. Disk: **20 GB** or more. The live session does not write to it.
7. When the wizard asks for the installer image, choose **Use an ISO image**
   and select `aetheros-0.0.1-amd64.iso`.
8. Finish, then start the VM.

If the VM boots from the disk instead of the ISO, open the VM settings,
select **CD/DVD**, tick **Connect at power on**, then start the VM and press
`Esc` for the boot menu, or set **Power on to Firmware** and pick the CD-ROM.

The live system starts by itself and logs in as `aether` with no password
prompt. Expect the Aether desktop with the "Welcome to AetherOS" wizard. The
first boot takes about one to two minutes in a virtual machine, because the
session falls back to software OpenGL when the virtual GPU rejects the
compositor's buffers.

To shut down, close the wizard, open the power control in the desktop and
choose shut down, or send an ACPI shutdown from VMware. The image has no
persistence: a reboot returns to a clean desktop.

### Tested configuration

| Item | Value |
|---|---|
| VMware Workstation | 26.0.1 |
| Firmware | EFI, Secure Boot off |
| CPU / RAM | 4 vCPU / 4096 MB |
| CD-ROM | IDE, connected at power on |
| Network | NAT, `e1000` |
| Disk | 20 GB LSI Logic SCSI (unused) |

## 2. Write a USB stick

**This erases the target device. Check the device name twice.**

The ISO is a hybrid image: it boots from a USB stick on both UEFI and BIOS
machines. Use a stick of 2 GB or more.

### Linux

```bash
lsblk -o NAME,SIZE,MODEL,TRAN
# The stick is the device with TRAN=usb, for example /dev/sdb. Never a partition.
sudo dd if=aetheros-0.0.1-amd64.iso of=/dev/sdX bs=8M status=progress oflag=direct conv=fsync
sync
```

### Windows

Use **Rufus** in **DD mode**, or **balenaEtcher** with "Flash from file".
Do not use ISO mode: it drops the hybrid MBR.

### macOS

```bash
diskutil list
sudo dd if=aetheros-0.0.1-amd64.iso of=/dev/rdiskX bs=8m
```

### After writing

Read the stick back and compare it with the checksum:

```bash
sudo dd if=/dev/sdX bs=8M count=$(( $(stat -c%s aetheros-0.0.1-amd64.iso) / 8388608 + 1 )) | sha256sum
```

The value must equal the one in `aetheros-0.0.1-amd64.iso.sha256`.

## 3. If the desktop does not start

The image has no login prompt. If the screen stays black, the session failed.
The reason is written to `/run/aether-session.log`. To read it:

1. Press **Ctrl+Alt+F2** for a text console. It logs in as `aether`
   automatically; there is no password at boot.
2. Run `cat /run/aether-session.log`.
3. Press **Ctrl+Alt+F1** to return to the desktop.

The usual cause is that the kernel has no graphics driver for the machine
(`Found 0 GPUs`, `Failed to open any DRM device`). A Wayland desktop cannot
start without one. Send the last 30 lines of the log when you report this.

## 4. Boot a physical machine

1. Enter the firmware setup and disable Secure Boot, or choose the stick from
   the one-time boot menu.
2. Pick the USB device. The AetherOS menu appears.
3. Choose **AetherOS live** and press Enter.
4. The desktop appears after the live system starts.

The image does not write to internal disks, so nothing on the machine is
changed. Remove the stick and reboot to return to the installed system.
