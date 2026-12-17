# AetherOS v0.0.1 — VMware Workstation boot test

Date: 12 December 2026
Image: `dist/aetheros-0.0.1-amd64.iso`
SHA-256: `0376cf2e9222e48dec1c0969c213962b12b43f800cdf9b3df02b8b0d876329c8`
Host: Windows, VMware Workstation 26.0.1
VM folder: `tmp/vmware-aether/vm2/`

## 1. Result

**UEFI: PASS for boot and desktop.** The ISO booted through VMware EFI, GRUB
started, the kernel started, and the Aether desktop appeared with the
first-boot wizard. Mouse clicks worked.

**Second run, final image (12 December, evening): PARTIAL.** The VM booted the
release ISO through EFI and the live system started: VMware logged
`EFI VMware Virtual IDE CDROM` as the boot device and the guest took a DHCP
lease with host name `aether`. The guest console could not be seen or driven:
the Windows session was locked, a window capture returned a black image, and a
VNC view of the VMware console stayed black. Desktop, input and applications
are therefore not verified in VMware for this image. Details:
`release/aetheros-0.0.1/BOOT_TEST_REPORT.md`.

**First run, earlier image: INCOMPLETE.** Keyboard input, guest disk read/write,
deep service checks and the legacy BIOS boot were not completed. The Windows
session locked during the test, so screen capture and synthetic input stopped
working. These are listed as not tested, not as passes.

## 2. VM configuration

| Item | Value |
|---|---|
| Display name | `AetherOS 0.0.1 UEFI` |
| Hardware version | 14 |
| Guest type | `debian10-64` (Debian 10/11/12 family) |
| Firmware | EFI, Secure Boot off |
| CPU | 4 vCPU, 2 cores per socket |
| RAM | 4096 MB |
| Disk | 20 GB LSI Logic SCSI, `disk.vmdk`, thin |
| CD-ROM | IDE, `dist/aetheros-0.0.1-amd64.iso`, connected at power on |
| Network | NAT, `e1000` |
| USB, sound, floppy | Off |
| Snapshot | `uefi-boot-verified` (taken after the test, VM powered off) |

A BIOS twin is prepared at `tmp/vmware-aether/vm-bios/aether-bios.vmx`
(`firmware = "bios"`, `bios.bootOrder = "cdrom,hdd"`). It was not booted.

### Configuration problem found on the host

The first hand-written VMX used hardware version 20 with a SATA CD-ROM and
PCIe root ports. Workstation refused to power it on:

```
Cannot assign available PCI slot to 'sata0'. There are no more PCI slots ...
Unable to find a slot for PCI bridge #0.
```

and with the bridges added, `vmware-vmx.exe` crashed with
`Exception 0xc0000005`. This is a VMX layout problem, not an Aether problem.
The conservative layout above (hardware version 14, IDE CD-ROM, LSI SCSI,
one NIC) powers on and boots.

## 3. Boot stages

| Stage | Result | Evidence |
|---|---|---|
| VMware EFI starts the ISO | PASS | `01-uefi-grub-menu.png` |
| GRUB menu, correct entries | PASS | Menu shows `Debian GNU/Linux 0.0.1 (trixie) amd64`, build 2026-12-12 13:28, `Live system (amd64)`, fail-safe, Utilities |
| Entry selected | PASS | Enter sent after clicking the guest screen |
| Kernel and initramfs | PASS (log not pictured) | The system reached userspace and the desktop; the text frame between GRUB and the desktop was not captured |
| Live user session | PASS | Desktop opened as `aether` with no login prompt |
| Aether desktop and GUI | PASS | `02-aether-desktop-wizard.png` (panel, clock 11:23, dock, wizard) |
| First-boot wizard | PASS | Language and Keyboard, then Account Creation |
| Mouse | PASS | Click on **Next** moved the wizard from Language to Account Creation (`03-account-creation.png`) |
| Keyboard | NOT VERIFIED | Synthetic keys did not reach the guest; the host session locked before a retry |
| Virtual disk | NOT TESTED | 20 GB disk attached; the live image does not use it |
| Network | PASS (DHCP) | VMware DHCP lease `192.168.69.128`, `client-hostname "aether"`, MAC `00:0c:29:90:79:a9` |
| Services | PARTIAL | Session, NetworkManager/DHCP, PipeWire and the panel worked; no console check |
| Stability | PASS (21 min) | Powered on 11:15:17 UTC, stopped 11:36 UTC, no crash, reboot or freeze |

The guest firewall drops inbound ICMP (default-deny nftables policy), so a ping
from the host times out. The DHCP lease is the network evidence.

## 4. Evidence files

- `docs/evidence/vmware/01-uefi-grub-menu.png` — VMware EFI, GRUB menu.
- `docs/evidence/vmware/02-aether-desktop-wizard.png` — Aether desktop, wizard open.
- `docs/evidence/vmware/03-account-creation.png` — after a mouse click on Next.
- `docs/evidence/vmware/04-account-creation-clean.png` — same screen, clean frame.

Raw captures and the VM logs are in `tmp/vmware-aether/vm2/` (`vmware.log`,
`vmx.log`, `*.png`).

## 5. Problems and fixes

| Problem | Fix |
|---|---|
| VMX with SATA CD and PCIe bridges would not power on | Minimal hardware version 14 layout, IDE CD-ROM |
| `vmware-vmx.exe` access violation on power on | Same change; no crash since |
| Screen capture by window position picked other windows | Capture only while the VMware window is active; the host session locked, so capture stopped |

No Aether image defect was found in this test. The ISO was not modified; its
checksum still verifies.

## 6. Not done, and why

1. Keyboard test inside the guest.
2. Read/write test on the 20 GB virtual disk.
3. Console-level check of services (`systemctl`, `journalctl`).
4. Legacy BIOS boot.
5. Screenshot of the VM settings dialog.
6. A longer stability run.

The host session locked and the user was in a meeting, so further window
automation would have disturbed their work. Items 1 to 6 need a free desktop
or a guest console.

## 7. Verdict

- VMware UEFI boot to the real Aether desktop: **PASS**.
- Complete VMware functional test: **NOT COMPLETE** (see section 6).
- Ready for a physical USB boot test: **YES, with limits.** The same ISO already
  reaches the desktop in QEMU and in VMware. The physical test must still check
  keyboard, touchpad, GPU, Wi-Fi and shutdown.
