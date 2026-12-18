# Aether Hardware

Aether Hardware makes the machine itself legible: what is installed, which
driver is running each part, what a check actually measured, and what to do
about the problems that ordinary hardware presents. It is a first-class part of
AetherOS, alongside Aether Store and Aether Recovery.

It is deliberately conservative. It reads, it explains, and it asks before it
changes anything. No component is ever declared defective because one sensor
returned one number.

- Engine: `shell/src/hardware.rs`
- Scripted backend and `--test-hardware`: `shell/src/hardware/support.rs`
- Window: `shell/src/screens/hardware.rs`
- Tests: `tests/test_hardware.py`, `--test-hardware`
- Entry points: launcher, desktop menu, dock menu, Settings → Apps, `--screen hardware`

## 1. Detection

Every reading comes from an interface Linux already maintains. A missing tool is
reported as unavailable; nothing is guessed from its absence.

| Area | Source | Notes |
|---|---|---|
| CPU and architecture | `/proc/cpuinfo`, `uname -m` | Model, vendor and logical core count |
| Kernel and distribution | `uname -r`, `/etc/os-release` | Shown in the sidebar |
| Motherboard | `/sys/class/dmi/id/board_name`, `sys_vendor`, `bios_version` | Only shown when DMI exposes it |
| Graphics | `lspci -nnk` | Driver in use, or "no driver" when none is bound |
| Memory | `/proc/meminfo` | Total and available |
| Storage | `lsblk -b -d -o NAME,MODEL,SIZE,ROTA,TRAN` | Model, size, SSD/HDD; `loop` and `zram` skipped |
| Storage health | `smartctl -H /dev/<disk>` | PASSED / failing / not available |
| Free space | `df -B1 --output=size,avail /` | Feeds the "disk nearly full" problem |
| Displays | `/sys/class/drm/*/status` | Connector name and connected state |
| Wi-Fi | `nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device` | State and network name |
| Bluetooth | `rfkill list bluetooth`, `bluetoothctl show` | Present, blocked, powered |
| Audio | `aplay -l`, `arecord -l`, `pactl list short sinks` | Cards, capture devices, outputs |
| Keyboard, touchpad, mouse | `/proc/bus/input/devices` | Classified by name and handler |
| USB | `lsusb` | Bus devices |
| Battery | `/sys/class/power_supply/BAT0/*` | Charge, status, design capacity, cycles |
| Network interfaces | `ip -brief link` | Wired, wireless, virtual |
| Temperatures | `sensors` | Per-label readings, attached to the device they describe |

One device row is produced per physical thing. When ALSA reports sound cards,
the raw PCI audio controller row is dropped so the same card is not counted
twice; when ALSA reports nothing but the controller is on the bus, that absence
becomes its own problem.

## 2. Drivers

For each device Aether records the driver bound to it and classifies it:

- **loaded** — a kernel driver is in use
- **built into the kernel** — the subsystem is not a separate module
- **proprietary** — recorded for completeness
- **no driver** — the device is on the bus but nothing is bound
- **driver failed** — reserved for a reported failure
- **unknown** — the tool did not answer

### What Aether will install

Installation is restricted to an allowlist of packages that the distribution
ships in its own signed repositories:

| Device | Package |
|---|---|
| NVIDIA graphics with no driver | `nvidia-driver` |
| AMD graphics with no driver | `firmware-amd-graphics` |
| Intel Wi-Fi with no driver | `firmware-iwlwifi` |

The manager is detected once (`apt-get`, `dnf`, `pacman`); the command is a
fixed argument list, never a shell string. Three things are always true:

1. A working driver is never replaced. The engine refuses, and the screen does
   not offer the button.
2. Without explicit confirmation the install does not start.
3. Without a supported package manager, or without a verified package, nothing
   is offered at all.

### Open versus proprietary

The Drivers section states the tradeoff in plain language instead of picking a
side:

- **Intel** — `i915`/`xe` are in the kernel; there is no proprietary driver
  Aether would recommend.
- **AMD** — `amdgpu` is the maintained open driver. AMDGPU-PRO is optional and
  only helps specific compute tools.
- **NVIDIA** — the proprietary driver is faster and supports CUDA; `nouveau` is
  open, needs no separate install, and can be slower or lack power management.

## 3. Dashboard

One window (`WindowId::Hardware`, 960×640) with four sections:

- **Overview** — device count, driver issues, sensor count, diagnostics run;
  one Aether AI sentence; the problems that need attention; and an explicit note
  on what is measured, estimated or unavailable.
- **Devices** — every part grouped by class, with name, vendor, detail, the
  driver bound to it, temperature where one is attached, and health.
- **Drivers** — what is missing, the verified package, an install button behind
  a confirmation dialog, the tradeoff note, and the list of drivers in use.
- **Diagnostics** — all eleven checks with their state, the reading behind the
  state, and a Run button each, plus Run all.

No decorative cards: every card carries a number, a state or an action.

**Export report** writes the same readings to `hardware-report.txt` in the
config directory: system, package manager, firmware state, every device with
driver and compatibility level, diagnostics, temperatures, problems and the
untested manufacturer list. That file is step one of the diagnostic collection
guide in `docs/AETHER_HARDWARE_COMPAT.md`.

### Firmware

The Drivers section shows the fwupd version, or says fwupd is not installed.
**Check** runs `fwupdmgr get-updates --no-reboot-check` and is read-only.
**Write…** opens a confirmation dialog first; the engine refuses an unapproved
write, and after approval runs `fwupdmgr update --no-reboot-check -y`. fwupd
writes only offers that match signed LVFS metadata, and Aether never fetches
firmware from a website.

## 4. Diagnostics

Eleven checks, each of which reports one of four honest outcomes: **measured:
working**, **measured: needs attention**, **measured: failed**, or **not
available**. A check that could not read the hardware says so; it never
substitutes a guess.

| Check | What it reads | If it cannot |
|---|---|---|
| Wi-Fi connectivity | NetworkManager adapter state | unavailable |
| Bluetooth | `rfkill` blocked state, power state | unavailable (no radio) |
| Audio devices | ALSA playback cards | attention (controller present, nothing listed) |
| Microphone input | `arecord` capture devices | unavailable, explicitly "not a fault" |
| Speakers and headphones | sound-server sinks | unavailable |
| Graphics availability | PCI graphics devices and their drivers | unavailable (no PCI bus) |
| Display detection | DRM connector status | unavailable (no connectors) |
| Storage health | SMART self-assessment | unavailable without smartmontools |
| USB connectivity | `lsusb` device count | unavailable |
| Battery condition | design vs. full capacity | unavailable on desktops |
| Temperature sensors | `lm-sensors` labels | unavailable without sensors |

Wording is deliberate. A failing SMART verdict says "one reading is a warning,
not proof of imminent failure". A hot sensor says "a hint, not a verdict". A
missing microphone says that a desktop without one reports this and it is not a
fault. No diagnostic string contains "defective".

## 5. Repair assistance

Problems are derived from the readings, not from a static list:

- Wi-Fi or graphics device with no driver → the distribution package that
  provides it, and what changes if it is installed.
- Audio controller present but no sound card → "a driver or firmware question,
  not a broken speaker".
- Storage below 10% free → urgent, with the actual free space.
- Any sensor at 90 °C or above → check vents and airflow before assuming damage.
- Battery below 80% of design capacity → aged, "a measured estimate, not a
  failure".
- Bluetooth blocked → "turn it back on; nothing needs reinstalling".

Aether AI may explain a reading and suggest a repair. It cannot install a
driver, and the window states that in the advice card.

## 6. Compatibility database

Mission 58 moved the database into code: `shell/src/hardware_compat.rs` holds
the rows, the four levels and the evidence rule, and every device row in the
window shows its level. The overview prints the counts, including an explicit
"0 verified" while no machine has been tested. The full compatibility contract
is `docs/AETHER_HARDWARE_COMPAT.md`; the per-model test plan is
`docs/HARDWARE_TEST_MATRIX.md`.

| Level | Meaning |
|---|---|
| VERIFIED | Tested on that physical machine, with the report committed. A row carries a `TestRecord` or it cannot say VERIFIED. |
| COMPATIBLE | An upstream driver supports it; Aether has not tested it. |
| PARTIAL | Works, with a named feature missing or unreliable. |
| UNSUPPORTED | Known problems prevent reliable use. |

This is the honest state of it, on 6 December 2026:

| Hardware | Kernel | Driver | Firmware | Working | Known problems | Configuration |
|---|---|---|---|---|---|---|
| Scripted laptop (Intel i7-1165G7, Iris Xe, NVIDIA GA107, Intel AX211, Samsung 980, 16 GB) | 6.9.4-aether | `i915`, `nouveau`, `iwlwifi`, `snd_hda_intel` | none installed | detection, all eleven diagnostics, throttling, install rules | Wi-Fi firmware absent by design in the fixture | `--test-hardware`, Windows host |
| Scripted ARM board (NVIDIA GA106, eMMC, blocked radio, 95 °C sensor) | 6.8.0 | none bound to graphics | — | problem detection, cautious wording, unavailable outcomes | — | `--test-hardware` |
| Empty host (no tools, no sysfs) | — | — | — | every reading reported unavailable; nothing invented | — | `--test-hardware` |

**These are fixtures, not physical machines.** No physical hardware has been
qualified for AetherOS yet, and QEMU is not installed on this host (Windows, no
WSL, no virtualisation platform available to the build). Nothing in this table
is labelled fully compatible, and nothing outside it may be. A machine enters
this table only after a recorded run on that machine with the kernel, driver and
firmware versions written down.

## 7. Resource efficiency

- A scan runs at most once every **5 seconds** (`REFRESH_INTERVAL`).
- It runs only while the Hardware window is open; a hidden window polls nothing.
- `tick()` skips while a scan or job is already running.
- Diagnostics run one at a time, sequentially, on a worker thread.
- The window polls the channel each frame with `try_recv`; that is a channel
  check, not a hardware read.
- `--test-hardware` proves the throttle: after construction, two `tick()` calls
  in the same interval leave the refresh counter unchanged.

## 8. Testing

`aether-shell --test-hardware` drives the real engine against a scripted
`Runner`, so it runs on any host: **105 checks, 0 failures** on 11 December 2026.

Seventeen of those checks run firmware end to end against a fake `fwupdmgr`
executable: `src/bin/fwupdmgr-stub.rs` is built only with
`cargo build --release --features test-tools --bin fwupdmgr-stub`, copied into a
temporary folder as `fwupdmgr`, and put first on PATH for the test process only.
The binary declares `required-features = ["test-tools"]`, so a plain release
build cannot produce it and cargo refuses to build it by name without the
feature. `scripts/check-release-artifacts.sh` builds the release set the normal
way, removes any stale stub, fails if a `*fwupdmgr*` file is present, and
confirms cargo's refusal; `tests/run-all.sh` runs it before the hardware test. The test
proves that a missing fwupd is stated, a check runs `get-updates` read-only, a
write without approval runs no `update` command, an approved write calls
`update --no-reboot-check -y` and shows its result, and a stub that exits 3
leaves the job failed and the history not ok. The folder is removed and PATH is
restored before the test returns; the stub is never installed.

Coverage:

- Empty host: nothing invented, no problems, every diagnostic unavailable, no
  package manager, install refused.
- Populated laptop: kernel, architecture, distribution, board, CPU vendor and
  cores, memory, two GPUs, `i915` and `nouveau`, the NVIDIA tradeoff note, a
  Wi-Fi adapter with a missing driver and its package, two sound cards, keyboard,
  touchpad and mouse, USB, two disks with SMART, display connectors, battery
  capacity, four temperatures, the derived problem, and the advice text.
- All eleven diagnostics on the healthy machine: every one measured, none asking
  for attention, and a count of eleven.
- Driver rules: refused without confirmation, refused for a working driver,
  refused for an unknown device, no package command on a refusal, accepted with
  confirmation, and the exact `apt-get -y install firmware-iwlwifi` command.
- Throttling and manual refresh.
- Failure paths: full disk, 95 °C sensor, aged battery, blocked radio, failing
  drive, no package manager.
- Wording: no "defective", heat and SMART are hints, battery ageing is not a
  failure.
- Unavailable outcomes for USB, display, speakers and microphone.
- A final scan of every command the run issued: no `mkfs`, `wipefs`, `shred`,
  `rm -`, `pacman -R`, or `dd if=`.

`tests/test_hardware.py` runs the self-test and asserts the required scenarios
appear, then checks the source and document exist. It is part of
`tests/run-all.sh`.

## 9. What this build cannot do

- It cannot read hardware on Windows, in a container without these tools, or in
  a VM that hides the bus. Those cases produce "unavailable", not fabricated
  values.
- It cannot qualify a physical machine. No laptop or desktop has been tested.
- It cannot install an arbitrary driver: only the three verified packages above.
- It cannot repair a device. It explains and, where the distribution provides a
  package, offers the install behind a confirmation.
- It cannot measure GPU usage or per-process hardware counters; the dashboard
  shows temperature and driver state, not an invented utilisation figure.
- It cannot update firmware when fwupd is absent, and it never downloads
  firmware or drivers from outside the distribution's signed repositories.
- It is drawn, not captured: `capture.rs::render_offscreen` still returns "not
  implemented" on this host, so no screenshot proves the window. The layout is
  checked instead by tests that call the real rect computation:
  `screens::hardware::tests::the_firmware_card_and_its_buttons_fit_a_960x640_window`
  and `...::the_export_and_rescan_buttons_do_not_overlap_at_960x640`. They assert
  the firmware card and both buttons sit inside 960×640, inside the card, do not
  overlap, and leave room for the note. No pixel-level check exists.
- It cannot mark a device VERIFIED. Only a recorded run on that physical machine
  can, and none exists for v0.0.1.


## Batch B4 note

- The integration map (`docs/LINUX_INTEGRATION.md`) probes `smartctl`, `lsblk`
  and `udisksctl` with `--version` and disables the hardware rows when they are
  missing.
- System Health reads the GPU driver from `/sys/class/drm`, temperatures from
  `/sys/class/hwmon` and SMART health from `smartctl -H` (read-only, at most
  four disks). A missing file or tool leaves the row empty.
- These are fixtures, not physical machines. No physical hardware has been
  tested in B4 either.
