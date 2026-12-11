# Aether Hardware Compatibility

This is the compatibility contract for AetherOS v0.0.1. It says what the
release targets, how a device earns a compatibility level, and what has actually
been tested. It does not promise universal compatibility.

Engine: `shell/src/hardware_compat.rs` (database), `shell/src/hardware.rs`
(detection, firmware, export). Window: `shell/src/screens/hardware.rs`.
Report: the Hardware window's **Export report** button writes
`hardware-report.txt` into the config directory.

## 1. Target architecture

- **x86_64 Intel and AMD PCs and laptops** are the v0.0.1 target.
- The kernel is the distribution's maintained kernel (Debian 13 / trixie for
  v0.0.1), with upstream drivers. Aether adds no out-of-tree kernel patches.
- Hardware is detected through standard interfaces, never by machine name:
  PCI (`lspci`), USB (`lsusb`), ACPI and DMI (`/sys/class/dmi/id/*`), `/proc`,
  `/sys/class/*`, DRM, ALSA and NetworkManager.
- No row in the database is keyed to one laptop or one vendor. A row matches a
  component family: a driver, a chipset series, a standard class.
- ARM64 is out of scope for v0.0.1. The architecture keeps it addable: the
  database is keyed by component, not by instruction set, and detection is
  interface-based, so a future ARM64 target adds rows instead of branching code.

## 2. Compatibility levels

| Level | Meaning | How it is earned |
|---|---|---|
| **VERIFIED** | Tested successfully on physical hardware. | A recorded run on that machine: date, kernel, driver, firmware, every core function, and the log file. The database row carries the record. |
| **COMPATIBLE** | An upstream Linux driver supports it. Aether has not tested it. | Driver documentation and the distribution's package contents. No test claim. |
| **PARTIAL** | Works, but a feature is missing or unreliable. | The row names the missing feature. |
| **UNSUPPORTED** | Known problems prevent reliable use. | The row names the problem. |

The rule is structural, not editorial. `Entry::effective_level` returns
VERIFIED only when the row holds a `TestRecord`. Today no row holds one, so the
verified list is empty and every surface prints "0 verified". A unit test fails
if a verified count ever appears without a record.

## 3. Component support

The full table is `DATABASE` in `shell/src/hardware_compat.rs`. It covers the
components a release must validate:

| Component | Upstream driver | Firmware | Level |
|---|---|---|---|
| Intel CPU (Core, Xeon) | kernel | `intel-microcode` | COMPATIBLE |
| AMD CPU (Ryzen, EPYC) | kernel, `amd_pstate` | `amd64-microcode` | COMPATIBLE |
| Intel graphics | `i915` / `xe` | `firmware-linux-free` | COMPATIBLE |
| AMD graphics | `amdgpu` | `firmware-amd-graphics` | COMPATIBLE |
| NVIDIA, open driver | `nouveau` | in kernel | PARTIAL |
| NVIDIA, proprietary | `nvidia-driver` | in the package | PARTIAL |
| Intel Wi-Fi (AX200/201/210/211) | `iwlwifi` | `firmware-iwlwifi` | COMPATIBLE |
| MediaTek Wi-Fi (MT7921/7922) | `mt7921e` | `firmware-mediatek` | COMPATIBLE |
| Realtek Wi-Fi (rtw88/rtw89) | `rtw88` / `rtw89` | `firmware-realtek` | PARTIAL |
| Broadcom Wi-Fi (bcm43xx) | `brcmfmac` | `firmware-brcm80211` | PARTIAL |
| Intel Ethernet | `e1000e` / `igb` / `igc` | none | COMPATIBLE |
| Realtek Ethernet | `r8169` | some models | COMPATIBLE |
| Audio (Intel, AMD) | `snd_hda_intel`, SOF | `firmware-sof-signed` | COMPATIBLE |
| USB (xHCI) | `xhci_hcd` | none | COMPATIBLE |
| Bluetooth | `btusb` | shared with Wi-Fi | COMPATIBLE |
| Touchpad, keyboard | `i2c_hid_acpi`, `psmouse`, `atkbd` | none | COMPATIBLE |
| Webcam | `uvcvideo` | none | COMPATIBLE |
| NVMe, SATA | `nvme`, `ahci` | device firmware via fwupd | COMPATIBLE |
| Printer | CUPS, driverless IPP | none | COMPATIBLE |
| Fingerprint reader | `libfprint` | device specific | PARTIAL |
| Keyboard backlight | vendor platform driver | none | PARTIAL |

Filesystems: ext4, btrfs, xfs, vfat and exFAT are supported; NTFS is read and
written through `ntfs3`.

A device the database does not describe is shown as **not in the database**. It
gets no invented level.

## 4. Manufacturer coverage

The priority list is Dell, HP, Lenovo, ASUS, Acer, MSI, Framework, System76 and
custom-built desktops. `MANUFACTURERS` holds the families a test run should
cover, for example Lenovo ThinkPad T/X/L and Legion, Dell Latitude and XPS.

**No machine from any of these vendors has been tested. The list is a test plan,
not a support claim.** The per-model matrix is `docs/HARDWARE_TEST_MATRIX.md`.

## 5. Boot and recovery

- **UEFI and legacy BIOS**: `build/live/auto/config` sets
  `--bootloader "syslinux grub-efi"` and `--binary-images iso-hybrid`, so one
  USB image boots on UEFI systems and on legacy-BIOS systems. Debian 13 still
  supports the legacy path; the config does not remove it.
- **Fallback graphics**: live-build writes a failsafe entry with
  `nomodeset noapic noapm nodma nosmp nosplash vga=normal` next to the normal
  entry. The normal entry keeps kernel modesetting for Intel and AMD.
- **Live USB without install**: the image is a live system with the installer
  present. It boots to the Aether desktop with no disk change.
- **Missing hardware does not stop the desktop**: detection reports
  "unavailable" for a missing tool or bus, and the Hardware window, panel and
  dock keep working. This is tested on the empty-host fixture, where no device,
  sensor or package manager exists and the shell still draws.
- **Graphics driver failure**: the failsafe entry boots with `nomodeset`, and
  Aether Recovery runs from the same media. Recovery instructions are in
  `docs/AETHER_RECOVERY.md`.

## 6. Firmware

- Aether detects fwupd through `fwupdmgr --version`. When it is absent, the
  Drivers section says "fwupd is not installed" and offers no firmware action.
- **Check** runs `fwupdmgr get-updates --no-reboot-check` and shows the output.
  It is read-only; no approval is needed.
- **Write** needs an explicit confirmation dialog first. The engine refuses
  without it (`firmware_update(false)`), and a test proves no `fwupdmgr update`
  command is issued. After approval it runs
  `fwupdmgr update --no-reboot-check -y`.
- fwupd installs only firmware that matches signed LVFS metadata. Aether never
downloads firmware from a website, and never installs a driver outside the
distribution's signed repositories.

**End-to-end proof.** `--test-hardware` runs the real firmware code against a
fake `fwupdmgr` executable built from `src/bin/fwupdmgr-stub.rs`. That binary
sits behind the `test-tools` cargo feature (`required-features`), so a plain
release build cannot produce it; the stub is copied into a temporary folder,
that folder goes first on PATH for the test process, and it records every
invocation. `scripts/check-release-artifacts.sh` proves the release set carries
only the shell. The test proves: absent fwupd is
stated and a check is refused; the stub is detected and `get-updates` lists the
offered system firmware; a write without approval issues no `update` command;
an approved write issues exactly `update --no-reboot-check -y` and shows
"Successfully installed"; and a stub that exits 3 leaves the job failed and the
history not ok. The folder is removed and PATH restored before the test returns.
No real fwupd is needed, and the stub is never installed.

## 7. Driver management

Drivers come from the distribution's signed repositories, through the detected
package manager (`apt-get`, `dnf`, `pacman`), with a fixed argument list. Three
rules hold:

1. A working driver is never replaced.
2. Nothing is installed without confirmation.
3. Without a verified package, nothing is offered.

Unavailable drivers are stated with the reason, never guessed. The full rules
and the allowlist are in `docs/AETHER_HARDWARE.md`.

## 8. Diagnostic collection

The guide a support request follows:

1. Open **Aether Hardware** and press **Export report**. The file is
   `hardware-report.txt` in the config directory; the toast shows its path and
   line count.
2. Press **Run all checks** in Diagnostics and export again. The report lists
   every check with its state and reading.
3. Attach the report to the report. It contains the kernel, distribution,
   board, BIOS, package manager, firmware state, every device with its driver
   and level, temperatures and derived problems. It contains no user files, no
   serial numbers are collected by Aether, and no network call is made.
4. On a machine that does not boot, boot the failsafe entry and copy the report
   from the live session.

A machine becomes VERIFIED only after that report is recorded with the test, per
`docs/HARDWARE_TEST_MATRIX.md`.

## 9. What this release cannot claim

- No physical machine has been tested. The verified list is empty.
- The window has no screenshot: the offscreen renderer returns "not
  implemented" on the build host. The layout at 960×640 is verified by tests on
  the real rect computation (the firmware card fits, its two buttons sit inside
  it without overlap, and the header buttons do not collide), not by pixels.
- Virtual machines prove boot, install and regression only; they never prove
  physical compatibility. `docs/HARDWARE_TEST_MATRIX.md` keeps VM rows separate.
- Suspend, resume, brightness keys and keyboard backlight are driver- and
  vendor-dependent. The database marks the backlight PARTIAL; resume is untested
  on every machine.
- Fingerprint readers are PARTIAL: libfprint supports some models, not all.
- ARM64, Thunderbolt docks and vendor-only peripherals are out of scope for
  v0.0.1.
