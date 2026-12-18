# Aether Power

Aether Power is the power and performance surface of AetherOS. It reads the
interfaces Linux already maintains, offers four profiles, explains what is
draining the battery, and changes only what the machine's own services support.
It never overrides firmware or thermal limits, and it never prints a wattage it
did not measure.

Files:

- `shell/src/power.rs` — the engine: detection, profiles, history, hints, plans.
- `shell/src/power/support.rs` — scripted harness, `--test-power`, demo state.
- `shell/src/screens/power.rs` — the four-section native window.
- `shell/src/app.rs` — window, commands, confirmation dialogs, throttled polling.

## 1. Profiles

Four profiles, each mapped to `power-profiles-daemon` where it exists:

| Profile | Behaviour | Confirmation |
| --- | --- | --- |
| Battery Saver | lowers clocks, quiets background work, longest runtime | none |
| Balanced | everyday speed that respects heat and charge | none |
| Performance | higher clocks sooner, louder fans, faster drain | none |
| Maximum Performance | no cap the firmware allows; hottest and loudest | required |

A profile change is one short command (`powerprofilesctl set <name>`). Aether
does not write cpufreq sysfs directly: the distribution's service already owns
that file, its permissions and its interaction with the firmware. When the
service is missing, the window still shows the current governor and energy
preference and says plainly that it cannot change them.

Automatic switching follows the charger. The AC and battery profile are chosen
separately, cycling through Saver, Balanced and Performance (Maximum
Performance never auto-applies). A full battery or unplugged cable is detected
from `/sys/class/power_supply/AC/online` (falling back to `ADP1`, `ACAD`,
`AC0`). If no adapter is exposed, switching is skipped rather than guessed.

## 2. Battery

Read from `/sys/class/power_supply/BAT0` (and `BAT1`, `BAT2` when present):

- percentage and charging state;
- remaining time — `energy_now / power_now` while discharging, marked
  **estimate** because it is a rate, not a countdown;
- draw and voltage when the battery reports them, marked **measured**;
- health — `energy_full / energy_full_design`, only when the battery exposes
  design capacity;
- cycle count and battery temperature where present.

If a field is absent the window says so: `not reported`, `not available`. Aether
does not estimate health from voltage or age.

Battery history is a session ring buffer of 120 samples, one per scan, drawn as
bars and a trend line with the first and last timestamp. It is not written to
disk, so it cannot outlive a reboot or pretend to be long-term telemetry.

Low battery:

- warning threshold configurable at 10, 15, 20, 25, 30 or 40% (default 20);
- critical is fixed at 5%, where the firmware's own policy takes over;
- when automatic dimming is on and the charge falls below the warning
  threshold on battery, the display dims to 40% through `brightnessctl` and the
  previous brightness is restored on AC. Dimming is reversible and announced,
  so it does not ask first.

## 3. Hardware control

| Interface | Path | Aether's behaviour |
| --- | --- | --- |
| CPU frequency scaling | `/sys/devices/system/cpu/cpu0/cpufreq/*` | reads governor, available governors, min/cur/max clock |
| CPU energy preference | `energy_performance_preference` | reads current and available EPP values |
| GPU power | `/sys/class/drm/card0/device/power/*`, `power_dpm_force_performance_level` | reads driver, runtime state, level; leaves policy to the driver |
| Display refresh | `/sys/class/drm/card0-eDP-1/modes` | reads the mode list and current rate |
| Brightness | `/sys/class/backlight/*`, `brightnessctl` | reads current/max; sets brightness through brightnessctl |
| Automatic dimming | brightnessctl | applies at the low-battery threshold and restores on AC |
| Sleep | `systemctl suspend` | confirmation required every time |
| Thermal | `sensors` | lists every sensor it reports; never converts one reading into a verdict |
| Background limits | `systemctl set-property user.slice CPUQuota=` | confirmation required; ends with the session |

None of these paths is written by Aether. Profiles go through the daemon,
brightness through brightnessctl, suspend and the CPU cap through systemd. When
a service is absent the control is shown as unavailable instead of replaced
with a private write.

## 4. Smart optimization

The Optimize section lists the processes `ps` reports above half a percent of
one CPU, with their measured CPU and memory share. The power cost of a process
is labelled **estimate**: CPU share is measured, but watts per process are not.

Application preferences ("Pause on battery" / "Run normally") are stored for the
session and applied by AetherOS' session manager; Aether does not send signals
to a process on its own.

A background CPU cap of 25, 50 or 75% can be applied to `user.slice`. Because it
changes how every application runs, it asks first and is forgotten when the
session ends.

Aether AI turns a request into a plan. "Prepare my laptop for a long trip"
produces concrete steps — Battery Saver until the charger returns, dimming
below the threshold, a background cap, a charge target, suspend between stops —
each with the command behind it. The plan is inert until **Review & apply**,
which opens the confirmation dialog. Unknown requests fall back to a generic
"reduce power use" plan rather than inventing machine-specific actions.

## 5. Battery-preserving design

- One scan every ten seconds, and only while the Power window is open.
- A scan is a short list of `cat`, `ls`, `ps` and `sensors` reads executed once
  on a worker thread; no command runs per frame.
- Profile, brightness and suspend commands are single invocations, never loops.
- History is capped at 120 samples; the window holds no timers of its own.
- Nothing polls in the background when the window is closed.

## 6. Interface

Aether Flow, four sections:

- **Overview** — charge, time left, draw, profile; the session charge graph; the
  four profile cards; automatic switching; the two most important warnings; the
  Aether AI sentence.
- **Battery** — the hero reading, health or an explanation of why it is absent,
  the discharge graph, low-battery threshold chips and dimming toggle, and the
  last six samples.
- **Performance** — processor governor/EPP/clocks/package temperature, display
  brightness and refresh, GPU power state, thermals, suspend.
- **Optimize** — the request field, the proposed plan with its commands,
  background activity with per-app preferences, the background cap, and the last
  change made.

Measured, estimate and unavailable are printed next to the reading they
describe.

## 7. Testing

`--test-power` drives the real engine against scripted command replies, so it
runs on any host and never suspends, dims or changes a profile outside the
script. It covers:

- an empty host: no battery, no wattage, no health, no invented hints;
- a laptop on battery: percentage, state, remaining time, watts, voltage,
  health, cycles, temperature, governor, EPP, clocks, brightness, refresh,
  thermals, background processes;
- profile changes, including Maximum Performance refused without confirmation
  and applied with it;
- automatic switching on AC and battery, and turning it off;
- automatic dimming at the threshold and restoring brightness on AC;
- a long frame gap counted as resume, with the dim state cleared;
- a desktop with no battery: no warnings, no invented health;
- a machine without `power-profiles-daemon`, `brightnessctl` or `systemd`:
  each action declined with an explanation;
- an aged battery and a hot sensor, with the wording "hint, not a verdict" and
  no "defective";
- a plan that cannot run before approval, and runs each step once approved;
- command safety: no shell, no sysfs writes, no firmware or module changes.

`tests/test_power.py` runs the harness and checks the source files and this
document; `tests/run-all.sh` runs it with the rest of the suite.

## 8. Measured or not

- Wattage is shown only from the battery's own `power_now` (or voltage ×
  current). It is marked **measured**.
- Remaining time is derived from that rate and marked **estimate**.
- Battery health is the battery's own full/design ratio, marked **measured**;
  absent design capacity means no health line at all.
- Per-process energy is a CPU-share estimate, never presented as watts.
- Wall power was not measured: this build was developed on a Windows host with
  no battery, no Linux kernel and no measurement equipment. Detection,
  transitions, suspend/resume and dimming are exercised against the scripted
  harness; they have not been observed on physical hardware.


## 9. Batch B4 note

- Settings -> System shows whether `powerprofilesctl` and `upower` answered the
  probe. The power profile buttons run `powerprofilesctl set power-saver`,
  `balanced` or `performance` with fixed arguments only when the tool is
  present; otherwise they are disabled with the reason.
- System Health reads battery capacity and status from
  `/sys/class/power_supply` and raises a warning below 10% while discharging.
- The Linux probe on the WSL host is recorded in `MISSION_LOG.md` Batch B4.
  Battery, suspend and power-profile behaviour on physical hardware have not
  been observed on physical hardware and stay NOT TESTED.
