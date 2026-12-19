# Hardware Test Matrix — AetherOS v0.0.1

Every row is a test slot, not a support claim. A row moves to **PASS** only after
a recorded run on that exact machine, and a failure moves it to **FAIL** with the
reason. The matrix never marks a machine VERIFIED by model name alone: two units
of one model can carry different Wi-Fi cards.

Status values: `NOT TESTED`, `PASS`, `PARTIAL`, `FAIL`.

## How a run is recorded

1. Boot the live USB on the machine (UEFI, then legacy BIOS where available).
2. Open Aether Hardware, press **Run all checks**, then **Export report**.
3. Fill one row: exact model, CPU, graphics, Wi-Fi chipset, storage, RAM, BIOS
   version, kernel, and the report path.
4. Suspend and resume; connect HDMI and DisplayPort; test brightness, keyboard
   backlight, audio, microphone, headphones, webcam and touchpad.
5. Commit the report and the row together. A row without a committed report is
   `NOT TESTED`.

## Laptops

| Vendor | Family | Slot | CPU | Graphics | Wi-Fi | Status | Report |
|---|---|---|---|---|---|---|---|
| Dell | Latitude | 1 | Intel, recent generation | Intel integrated | Intel | NOT TESTED | — |
| Dell | XPS | 1 | Intel | Intel + discrete | Intel | NOT TESTED | — |
| Dell | Precision | 1 | Intel or AMD | NVIDIA discrete | Intel | NOT TESTED | — |
| HP | EliteBook | 1 | Intel | Intel integrated | Intel | NOT TESTED | — |
| HP | ProBook | 1 | Intel or AMD | Integrated | Realtek or MediaTek | NOT TESTED | — |
| HP | ZBook | 1 | Intel | NVIDIA discrete | Intel | NOT TESTED | — |
| Lenovo | ThinkPad T | 1 | Intel | Intel integrated | Intel | NOT TESTED | — |
| Lenovo | ThinkPad X | 1 | Intel or AMD | Integrated | Intel or MediaTek | NOT TESTED | — |
| Lenovo | IdeaPad | 1 | AMD | AMD integrated | Realtek | NOT TESTED | — |
| Lenovo | Legion | 1 | AMD | NVIDIA discrete | Intel | NOT TESTED | — |
| ASUS | ZenBook | 1 | Intel | Intel integrated | Intel | NOT TESTED | — |
| ASUS | ROG | 1 | AMD | NVIDIA discrete | MediaTek | NOT TESTED | — |
| Acer | Aspire | 1 | AMD | AMD integrated | Realtek | NOT TESTED | — |
| Acer | Predator | 1 | Intel | NVIDIA discrete | Intel | NOT TESTED | — |
| MSI | Modern | 1 | Intel | Intel integrated | Intel | NOT TESTED | — |
| MSI | Raider | 1 | Intel | NVIDIA discrete | Intel | NOT TESTED | — |
| Framework | Framework 13 | 1 | Intel | Intel integrated | Intel | NOT TESTED | — |
| Framework | Framework 16 | 1 | AMD | AMD + discrete module | MediaTek | NOT TESTED | — |
| System76 | Lemur | 1 | Intel | Intel integrated | Intel | NOT TESTED | — |
| System76 | Pangolin | 1 | AMD | AMD integrated | MediaTek | NOT TESTED | — |

## Desktops

| Vendor | Slot | CPU | Graphics | Wi-Fi | Status | Report |
|---|---|---|---|---|---|---|
| Custom desktop, Intel | 1 | Intel | Intel integrated | Ethernet only | NOT TESTED | — |
| Custom desktop, AMD | 1 | AMD | AMD discrete | Ethernet only | NOT TESTED | — |
| Custom desktop, NVIDIA | 1 | Intel or AMD | NVIDIA discrete, proprietary driver | Ethernet only | NOT TESTED | — |
| Custom desktop, Intel Wi-Fi card | 1 | Intel | AMD discrete | Intel PCIe card | NOT TESTED | — |

## Virtual machines (boot and regression only)

A VM proves that the image boots, installs and runs the desktop. It never proves
physical compatibility, and it can never move a row above to VERIFIED.

Secure Boot note (19 December 2026): QEMU/KVM with OVMF Secure Boot
(Microsoft and Debian keys) booted the unsigned baseline and the signed ISO
copy to the live desktop. That is virtual firmware only. **Physical Secure
Boot and MOK enrolment remain NOT TESTED**, and no physical row moves. See
`release/secure-boot-2026-12-19/REPORT.md`.

| Hypervisor | Boot | Install | Desktop | Suspend | Status |
|---|---|---|---|---|---|
| QEMU/KVM, UEFI | — | — | — | — | NOT TESTED |
| QEMU/KVM, legacy BIOS | — | — | — | — | NOT TESTED |
| VirtualBox, UEFI | — | — | — | — | NOT TESTED |

## Core functions each physical run must check

| Function | How |
|---|---|
| Boot | UEFI, then legacy BIOS |
| Desktop | Panel, dock, Hub, Hardware window draw and respond |
| CPU | Model and core count read correctly |
| Graphics | Native resolution, no flicker; discrete GPU driver state |
| Wi-Fi | Connect, disconnect, reconnect |
| Bluetooth | Pair one device, or record that no radio exists |
| Ethernet | Link and address |
| Audio | Speakers, headphones, microphone |
| Webcam | Frame in any camera test |
| Touchpad | Move, tap, two-finger scroll |
| Keyboard | Every key; brightness and media keys |
| Brightness | Up, down, minimum |
| Keyboard backlight | On, off, or "not exposed" |
| Battery | Charge, percentage, charging state |
| Suspend and resume | Suspend, wake, input, network |
| External display | HDMI and DisplayPort hotplug |
| Storage | Read, write, SMART, filesystem mount |
| Printer | Driverless IPP discovery, or "no printer" |

## Current result

No row is PASS. No physical machine has been tested for AetherOS v0.0.1. The
Hardware window prints "0 verified" for the same reason.
