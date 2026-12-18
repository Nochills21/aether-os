# Aether OS — Linux integration map (Batch B4)

Date: 18 December 2026
Branch: `mission/aether-os-2026-12`
Plan: `docs/ENGINEERING_PLAN.md`, Batch B4

This document is the audit the plan asks for: for each engine and surface, the
Linux interface it calls, the fixed command it runs, and what happens when the
service is missing. A control whose tool is missing is disabled and says why.
No mutation runs through a shell string. No password or secret is an argument
or a log line.

Status labels follow `docs/ENGINEERING_PLAN.md`:

- **HOST-VERIFIED** — unit tests, scripted runners and fixture parsers passed on
  the Windows host.
- **TARGET-UNVERIFIED** — code exists and host tests pass, but it has not run
  on a Linux target image.
- **PARTIAL** — some parts work; the missing part is named.
- **PLANNED** — specified, not built.

## 1. Feature → service → command → fallback

| Feature | Service | Command (fixed argv) | Fallback when missing |
|---|---|---|---|
| Display layout, scale, rotation, VRR | wlroots compositor (`cage`) | `wlr-randr --json`, `wlr-randr --output <name> ...` | `xrandr --query` / `xrandr --output ...`; fractional scaling refused with a reason; no display service = empty list, no invented monitors |
| Brightness | sysfs backlight via `brightnessctl` | `brightnessctl -m`, `brightnessctl set <n>%` | No slider; "No backlight exposed" |
| Night light and colour profiles | colord (`colormgr`) | `colormgr get-devices`, `colormgr get-profiles`, `colormgr device-add-profile ...` | Tint overlay only; ICC list empty |
| Audio output, volume, mute, streams | PipeWire / PulseAudio | `pactl info`, `pactl list sinks`, `pactl set-sink-volume`, `pactl set-default-sink`, `pactl move-sink-input`, `pactl set-card-profile` | `wpctl` status probe in the integration map; no sinks = "No audio service" |
| Graph sample rate | PipeWire metadata | `pw-metadata -n settings 0 clock.rate <n>` | Refused with a reason |
| Microphone test | PipeWire capture | `pw-record` / `parecord` (short capture) | Test disabled with a reason |
| Bluetooth devices and power | BlueZ | `bluetoothctl devices Paired`, `bluetoothctl connect <mac>`, `bluetoothctl power on|off` | Bluetooth rows hidden; action disabled with "bluetoothctl is not installed" |
| Wi-Fi, Ethernet, VPN, DNS, proxy | NetworkManager | `nmcli -t -f ... device status`, `nmcli device wifi list`, `nmcli connection ...`, `nmcli radio wifi on|off` | No networks invented; link state "No networking service"; Wi-Fi password goes through a mode-0600 passwd-file, never argv |
| DNS resolution probe | systemd-resolved | `resolvectl --version`, `getent hosts <name>` | Probe skipped with a reason |
| VPN tools | WireGuard / OpenVPN | `wg --version`, `openvpn --version` | VPN section says the tool is missing |
| Power profiles | power-profiles-daemon | `powerprofilesctl set power-saver|balanced|performance` | Profile buttons disabled with a reason |
| Battery and AC | UPower / sysfs | `/sys/class/power_supply/*/capacity`, `status`, `upower --version` | "No battery exposed"; health only when design capacity exists |
| Suspend, lid, idle | systemd-logind / gsettings | `systemctl suspend`, `gsettings get/set org.gnome.desktop.session idle-delay`, `lid-close-*` | Confirmation dialog; refusal reported |
| System services | systemd | `systemctl --failed --no-legend --plain`, `systemctl --version`, `loginctl --version` | Failed-unit list empty; no invented failures |
| Privileged actions | polkit | `pkexec <tool> <fixed args>` when not root and `pkexec` is present | Action disabled with the missing tool name |
| Firewall | nftables | `nft --version` (status only; rules are read-only here) | Privacy row says nft is not installed |
| Keyboard and locale | localectl / gsettings | `localectl --version`, `gsettings --version` | Row disabled with a reason |
| Storage | udisks2 / lsblk / df | `lsblk --version`, `udisksctl --version`, `df -kP` | Disk list empty; no invented mounts |
| SMART health | smartctl (read-only) | `smartctl -H /dev/<dev>` | No SMART row; one reading is never a verdict |
| Boot time | systemd-analyze | `systemd-analyze` | Boot row absent |
| Recent errors | journald | `journalctl -p err -b -n 20 --no-pager -o short-iso` | Error list empty |
| CPU, memory, load | `/proc` | read `/proc/stat`, `/proc/meminfo`, `/proc/loadavg` | Value stays `None`; surface says unknown |
| GPU driver | DRM sysfs | read link `/sys/class/drm/card*/device/driver` | No GPU row |
| Temperatures | hwmon sysfs | read `/sys/class/hwmon/hwmon*/temp*_input` and `_label` | No temperature row |
| Network interface state | net sysfs | read `/sys/class/net/*/operstate` | No interface row |
| Focus notifications | shell notification store | in-process `notices.dnd`, `notices.important_only` | Always available; no external service |
| Focus volume | PipeWire / PulseAudio | `pactl set-sink-volume @DEFAULT_SINK@ <n>%` on Linux | Shell volume only; refusal ignored and reported by the audio surface |
| Focus theme, workspaces, shortcuts | shell state | in-process theme mode, desktop switch, shortcut set | Always available |
| Focus schedule | systemd user timer | writes `aether-focus.service` and `aether-focus.timer`; timer runs `aether-shell --focus-schedule-tick` | Off by default; no timer file exists until enabled |
| Appearance | theme tokens / gsettings | `gsettings get/set` where present | Shell tokens always work |
| Accessibility | shell settings / gsettings | in-process settings | Always available |
| Accounts | logind | `loginctl --version` (session list) | Row disabled with a reason |
| Startup apps | XDG autostart | in-process list of `~/.config/autostart` entries | Empty list, no invented entries |
| Notifications | shell store | in-process | Always available |
| Updates | APT / Flatpak | `apt-cache`, `apt-get` (Batch B5) | Update surface reports the missing manager |

## 2. Engine audit

| Engine | Linux interfaces already called | Gaps found in B4 | B4 change |
|---|---|---|---|
| `shell/src/display_audio.rs` | `wlr-randr`, `xrandr`, `brightnessctl`, `colormgr`, `gsettings`, `pactl`, `pw-metadata`, `pw-record`, `pw-cat`, `bluetoothctl` | No capability map for the Control Centre; no "not available" row for missing tools | Control Centre and Settings read `integration::Integration`; unsupported rows show the missing tool |
| `shell/src/network.rs` | `nmcli`, `wg`, `openvpn`, `resolvectl`, `rfkill`, `ping`, `getent` | No Bluetooth power switch; no capability row | Integration map adds `nmcli radio wifi on|off`, `bluetoothctl power on|off`; secrets stay out of argv and logs |
| `shell/src/power.rs` | `powerprofilesctl`, `upower`, `systemctl`, `brightnessctl`, `gsettings` | No quick power profile action in Settings | Settings System section runs `powerprofilesctl set ...` only when available |
| `shell/src/hardware.rs` | `lspci`, `lsusb`, `smartctl`, `rfkill`, `nmcli`, package manager | No shared capability map | Integration map probes `smartctl`, `lsblk`, `udisksctl`; hardware summary row |
| `shell/src/health.rs` | `/proc/stat`, `/proc/meminfo`, `df -kP` | Missing loadavg, GPU, temperatures, battery, SMART, boot time, failed units, recent errors, network state; sampling was not gated on the surface being open | New parsers and readers; `Health::set_active` gates sampling; `--test-health` and `--health-probe` |
| `shell/src/focus.rs` | in-process notifications, volume, theme, workspaces | No shortcuts, no schedule, "Important" did not filter banners | `shortcuts` field, `Schedule`, `in_window`, `timer_units`, `write_timer`; `apply_focus` writes the real store and Linux volume |
| `shell/src/prefs.rs` | shell state file | No Linux service call | Unchanged; state stays local |
| `shell/src/updates.rs` | update channel and package manager | No change in B4 | B5 owns the real APT backend |
| `shell/src/security.rs`, `security_support.rs` | in-process policy and checks | No change in B4 | B9 owns the security review |
| `shell/src/integration.rs` (new) | probes 26 tools with `--version` | New | Capability map, area reasons, fixed-argv actions with `pkexec` when not root |

## 3. Control Centre and Settings coverage

The Control Centre quick panel shows the appearance, motion, glass, contrast,
display and audio controls it already had, plus a **System services** block:
Wi-Fi, Bluetooth and power-profile availability, the network name, and a
reason line naming the missing tools. Its **Open** button goes to
Settings → System.

Settings → System lists all 15 areas. Each row shows a green dot and the
answering tool, or a grey dot and the reason it is off:

| Area | Service |
|---|---|
| Displays and scaling | wlr-randr / xrandr / DRM sysfs |
| Audio | PipeWire / PulseAudio |
| Wi-Fi and Ethernet | NetworkManager |
| Bluetooth | BlueZ |
| Power | power-profiles-daemon / UPower / logind |
| System services | systemd / polkit |
| Keyboard and mouse | libinput / xkb / localectl |
| Appearance | gsettings / theme.toml |
| Accessibility | gsettings / shell settings |
| Accounts | AccountsService / logind |
| Privacy and firewall | nftables |
| Notifications | shell notification store |
| Storage | udisks2 / lsblk |
| Startup apps | XDG autostart |
| Hardware summary | sysfs / lspci / lsusb | The quick actions (Wi-Fi on/off, Bluetooth
on/off, power saver/balanced/performance) are enabled only when their tool
answered the probe; a disabled action never runs a command.

## 4. System Health readers

`shell/src/health.rs` now reads, on Linux:

- CPU percent from two `/proc/stat` reads, memory from `/proc/meminfo`, load
  averages from `/proc/loadavg`;
- disks from `df -kP`;
- GPU card and driver from `/sys/class/drm/card*/device/driver`;
- temperatures from `/sys/class/hwmon/hwmon*/temp*_input` and `_label`;
- battery capacity and status from `/sys/class/power_supply/*`;
- network interface state from `/sys/class/net/*/operstate`;
- failed units from `systemctl --failed --no-legend --plain`;
- recent errors from `journalctl -p err -b -n 20 --no-pager -o short-iso`;
- boot stages from `systemd-analyze`;
- SMART health from `smartctl -H /dev/<dev>` (read-only, at most four disks).

History stays bounded at 180 samples. Sampling runs only while the Hub System
section is on screen (`Health::set_active`); there is no daemon. A missing file
or tool leaves the value empty and the surface says so. Alerts cover CPU,
memory, low disk space, high temperature, low battery and failed units.

## 5. Focus

Profiles apply to the real notification store (`dnd` for "Silence them",
`important_only` for "Only important ones"), the shell volume and, on Linux,
the system output through `pactl`, the theme mode, the desktop, and the
shortcut set. The optional schedule is off by default. When enabled it writes
one local systemd user timer pair (`aether-focus.service` and
`aether-focus.timer`) under the config directory; the timer runs
`aether-shell --focus-schedule-tick`, which applies the profile inside the
window and leaves it outside. Disabling the schedule removes both files.

## 6. Verification

| Check | Result |
|---|---|
| `cargo test --tests` (host) | see `MISSION_LOG.md` Batch B4 for the measured total |
| `aether-shell --test-health` | 36 passed, 0 failed (fixtures under `tests/fixtures/linux/`) |
| `aether-shell --test-integration` | 21 passed, 0 failed (scripted runner; no real service touched) |
| `python tests/test_linux_integration.py` | runs both self-tests and checks this document |
| `scripts/qa-linux-integration.sh` on the WSL Debian host | recorded in `MISSION_LOG.md` Batch B4 |
| QEMU guest probe of a rebuilt ISO | not run in B4; the B2 ISO predates these flags, so the guest probe stays TARGET-UNVERIFIED |
| Physical hardware | **NOT TESTED** — no Wi-Fi, Bluetooth, battery, audio or temperature hardware was tested |

The fixtures are recorded file formats, not physical machines. No physical
hardware has been tested.
