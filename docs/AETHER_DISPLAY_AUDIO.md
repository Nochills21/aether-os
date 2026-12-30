# Aether Display & Audio

Aether Display & Audio is the one place AetherOS reads and changes its screens
and its sound: monitor arrangement, resolution, refresh rate, scaling,
orientation, colour, brightness and session policy, plus PipeWire outputs,
inputs, volume, per-application levels, device profiles and Bluetooth audio.

It is a front end over the services the distribution already runs. Displays come
from the compositor (`wlr-randr` on wlroots Wayland, `xrandr` on X11), the
backlight from the kernel class through `brightnessctl`, colour from `colord`,
session policy from the desktop's own GSettings schemas, and audio from PipeWire
through its PulseAudio-compatible interface (`pactl`). Aether does not implement
its own compositor, mixer, resampler or Bluetooth stack. A missing service is a
visible state, and no device or capability is invented.

```text
cargo run -- --screen display-audio     # the Display & Audio window
cargo run -- --test-display-audio       # scripted self-test, exits 0/1
cargo test --test test_display_audio    # parsers, approval policy, undo
```

The window has six sections: **Overview**, **Displays**, **Color & power**,
**Audio**, **Mixing**, **Diagnostics**. The left rail names the display and audio
services behind the controls.

## 1. What backs each control

| Area | Read from | Changed through |
| --- | --- | --- |
| Outputs, modes, refresh, scale, rotation, position, adaptive sync | `wlr-randr --json` (Wayland) or `xrandr --query` (X11) | `wlr-randr --output …` / `xrandr --output …` |
| Primary output | the `primary` flag in `xrandr --query` | `xrandr --output … --primary` |
| Backlight | `brightnessctl -m`, then writable `/sys/class/backlight/*` if needed | `brightnessctl set …%`, or a bounded write to the selected kernel backlight device |
| Ambient light sensor | `/sys/bus/iio/devices/*/in_illuminance*` | — |
| ICC / colour profile | `colormgr get-devices`, `colormgr get-profiles` | `colormgr device-add-profile` |
| Screen timeout, lid action, adaptive brightness | `gsettings get …` on the desktop schemas | `gsettings set …` |
| Sinks and sources, volume, mute, format | `pactl info`, `pactl list sinks/sources` | `pactl set-default-sink`, `set-sink-volume`, `set-sink-mute` |
| Per-application streams | `pactl list sink-inputs` | `pactl set-sink-input-volume/-mute`, `move-sink-input` |
| Device profiles and channels | `pactl list cards` | `pactl set-card-profile` |
| Graph sample rate | `pw-metadata -n settings 0 clock.rate` | `pw-metadata -n settings 0 clock.rate <rate>` |
| Bluetooth devices | `bluetoothctl devices Paired` | `bluetoothctl connect <mac>` |
| Night light | wlroots `wlr-gamma-control-unstable-v1` via a session-owned `gammastep` process | `gammastep -m wayland -l 0:0 -t 4000:4000 -r`; stopping the process releases gamma control and restores the original output ramp |

The interface is `pactl` because PipeWire ships the PulseAudio-compatible
interface as its stable, scriptable surface; the window reports the server line
(`PulseAudio (on PipeWire x.y.z)`) rather than claiming a private protocol.
PipeWire's own tools are still detected for the parts only they provide: the
graph clock rate, recording and playback.

## 2. Displays

Each connected output has a card with:

- **On/off** — disabling an output applies `--off` to that connector.
- **Resolution** — chips for every mode the compositor reported.
- **Refresh rate** — the rates reported for the chosen resolution.
- **Scale** — 100/125/150/175/200 % per output. This is exposed only when the
  interface reports per-output scale (`wlr-randr`). `xrandr --scale` is a
  framebuffer transform, not logical scaling, so Aether does **not** present it
  as fractional scaling; the card says the interface cannot carry it.
- **Orientation** — normal, 90° left, 180°, 90° right.
- **Placement** — left/right/above/below the current primary output, computed
  from the reported geometry, with the resulting `x, y` shown.
- **Primary** — only on X11, where a primary output exists. wlroots has no
  primary concept, so the button is not shown on Wayland instead of faking one.
- **Variable refresh rate** — a switch only when the compositor reports
  `adaptive_sync` for that output. When the field is absent, VRR is not
  reported and no control is shown.
- **HDR** — read-only state. `wlr-randr` has no portable HDR switch, so HDR is
  displayed when the compositor reports it and never presented as a working
  toggle.

A layout is applied as one change: all outputs in one command sequence, so a
half-applied arrangement cannot leave the desktop split between two layouts.

### Recovery from an unreadable layout

Applying a layout starts a **20-second confirmation window** with a visible
countdown card. Press **Keep** to save it, or **Revert now**. If the timer
expires — the usual symptom of a mode the panel cannot display — Aether runs the
previous arrangement again automatically. The countdown keeps running even if
the window is closed, because it is driven by the shell tick, not by the window's
redraw.

The last confirmed layout is written as plain text to
`$XDG_CONFIG_HOME/aether/displays.conf` (or `~/.config/aether/displays.conf`).
The **Displays** section shows it with **Apply saved** and **Save current
layout**. Saved connectors that no longer exist or modes the compositor no longer
reports fall back to that output's current mode instead of applying a stale
identifier.

## 3. Colour and power

- **Brightness** is the panel backlight, read back from `brightnessctl -m` and
  written with `brightnessctl set`. It is explicitly separated from colour
  temperature.
- **Night light** runs a session-owned `gammastep` process over the
  wlroots `wlr-gamma-control-unstable-v1` protocol. It holds gamma control for
  the whole session, affecting the entire output and every application window.
  When disabled, the process is stopped; the protocol restores the original
  ramp when its gamma-control client disconnects. The setting is persisted and
  reapplied at session start. If `gammastep` is missing or no output accepts
  gamma control, the process is stopped and Aether reports the failure instead
  of claiming the tint was applied.
- **Adaptive brightness** appears only when both an ambient light sensor is
  present under `/sys/bus/iio/devices` and the desktop exposes
  `ambient-enabled`; the toggle writes that key. Aether does not poll the sensor
  itself.
- **ICC profiles** are listed per colord device with the currently assigned
  profile. Clicking another profile is an approval; `colord` assigns it. Without
  `colord`, colour assignment is not exposed.
- **Screen timeout** and **Laptop lid** use the desktop's GSettings keys
  (`org.gnome.desktop.session idle-delay`, and both
  `lid-close-ac-action` / `lid-close-battery-action`). If those schemas are not
  present, the section says so and shows no controls.

Session policy changes become approval cards; firmware can still override a lid
action, which the card says.

## 4. Audio

**Outputs** and **inputs** are the sinks and sources PipeWire reports. Clicking a
device makes it the default for new streams. Each row shows volume, mute state,
format (`channels`, `Hz`) and whether it is Bluetooth. Mute and volume on the
current output run immediately, because they are reversible and expected to be
direct.

**Device profiles** come from `pactl list cards`. A profile decides the connector
layout, channel count and available rates (for example analog stereo versus an
HDMI profile), so it is presented as the channel/format control it actually is.
Profile changes ask first because audio on that card can stop briefly.

**Application streams** in **Mixing** are per-stream levels and routes:
`pactl set-sink-input-volume`, `set-sink-input-mute` and `move-sink-input`. They
never change the device level or another application's stream.

**Bluetooth audio** appears as a PipeWire output once connected and is labelled
as such. Paired devices are listed with **Reconnect** (`bluetoothctl connect`),
which asks first. Pairing and PIN entry stay in the system Bluetooth applet; this
window does not invent a pairing flow.

## 5. Audio quality

- **Graph sample rate** is the PipeWire clock rate, read and written through
  `pw-metadata`. The section explains that a device whose own rate differs is
  resampled by PipeWire; Aether adds no stage of its own.
- **Channels and device rate** are read from the stream's sample specification
  and are shaped by the device profile, which is why the two live together.
- **Speaker test** writes a one-second 440 Hz stereo WAV to a temporary file and
  plays it through `pw-cat --playback` (falling back to `paplay`). The file is
  removed afterwards.
- **Microphone test** records two seconds of 48 kHz mono through `pw-record`
  (falling back to `parecord`), with a watchdog that stops the recorder, then
  computes peak and RMS dBFS from the raw samples. It reports **silent**,
  **signal detected** or **clipping**. The audio is never stored after the test.
- **Noise suppression** is shown only when PipeWire already provides a filtered
  source (for example an RNNoise source). The switch changes which source is the
  default; it does not load a filter and does not claim to remove noise by
  itself. If no filtered source exists, the control is absent.

Aether inserts no limiter, spatialiser, resampler or other DSP. Latency and
distortion introduced by the distribution's graph are not hidden by a
processing stage of this window.

## 6. Approval and verification

Quick controls run immediately: output/input selection, device and per-app
volume, mute, per-app routing, brightness and night light.

These become an approval card and run nothing until **Apply**:

- a display layout (and the automatic undo),
- an ICC profile assignment,
- a device profile,
- the graph sample rate,
- adaptive brightness, screen timeout and lid action,
- noise-suppressed input selection,
- Bluetooth reconnect.

After every completed command the window re-reads the service. The Overview and
Diagnostics show the verified read-back (for example
`eDP-1 2880×1800 @ 60 Hz · 150%`), not the value Aether asked for. A failed
command leaves the reported state untouched and shows the exit and the service's
first error line. If the service is missing, approval is refused before any
command runs.

## 7. Aether AI

The AI card answers from the same state and can propose, never perform:

- “Switch to my external monitor” — picks a non-internal connected output,
  enables it at its current mode and places it beside the primary. The result is
  an approval card.
- “Use my headphones” — finds a headphone/Bluetooth sink and proposes making it
  the default.
- “Why is there no sound?” — reports the default output, mute, volume and graph
  rate; it does not guess.
- “Make text bigger / scale it” — proposes the next scale step where the
  compositor reports per-output scale, and says when it cannot.
- “Dim the screen” — proposes a backlight value.

Every proposal goes through the same approval path, so asking changes nothing.
After approval the state is re-read and shown as verified.

## 8. Control Center

Control Center has a compact **Display & audio** block with the default output's
volume slider, the panel brightness slider where a backlight exists, an output
selector that cycles reported sinks, and an Open button for this window. The
sliders preview locally while the thumb moves and send one command on release,
so dragging does not spawn a command per frame. Night light is the same switch in
both places.

## 9. Testing

`cargo test --test test_display_audio` covers:

| Test | What it proves |
| --- | --- |
| `parses_wlr_outputs_and_capabilities` | outputs, mHz→Hz, scale, rotation, VRR presence, HDR not invented |
| `parses_xrandr_primary_and_rates` | X11 primary, geometry and current rate |
| `display_change_requires_approval_and_verifies_readback` | pending before commands, scale/position args, undo armed, read-back |
| `unconfirmed_layout_reverts_to_previous` | the 20-second undo runs the previous layout |
| `offline_refuses_without_running_any_display_command` | no service means no command and a stated reason |
| `audio_devices_streams_and_formats_parse` | sinks, Bluetooth, sources, apps, cards, rate |
| `volume_and_routing_are_immediate_and_scoped` | immediate volume, per-stream volume and move |
| `profiles_and_graph_rate_need_approval` | profile and graph rate wait for approval |
| `noise_suppression_uses_an_existing_source` | filtered source selection, no invented DSP |
| `ai_proposes_but_never_applies` | AI proposals are pending, not actions |
| `microphone_analysis_and_test_tone_are_real` | dBFS arithmetic and a valid 1 s WAV |
| `saved_layouts_round_trip` | connector/mode/rate/scale/rotation/position/VRR survive the file |
| `xrandr_scale_is_refused_not_faked` | no fractional control on X11 |
| `diagnostics_classify_overlap_mute_and_rate` | overlap, mute and resample warnings |
| `brightness_control_reads_the_backlight` | backlight read and write |

`cargo run -- --test-display-audio` runs the same policy against scripted
`wlr-randr`, `xrandr`, `pactl`, `gsettings`, `colormgr` and `bluetoothctl`
output, so it is safe on any host.

`cargo test --tests` includes this file and reports **786 tests across 25 test
binaries, 0 failed**. `cargo build --release` exits 0.

Captured states from `--capture-all` include every section at 1280×800 and
1920×1080, an approval card, the keep/revert countdown, and a host where neither
service answered. All 17 display/audio frames were rendered and inspected; that
inspection caught and fixed five text/control collisions.

## 10. What is verified here, and what needs hardware

This checkout is built and tested on a Windows host with **no wlroots
compositor, PipeWire daemon or GSettings session**. The distinction matters:

| Verified on this host | How |
| --- | --- |
| `wlr-randr --json`, `xrandr --query`, `pactl`, `colormgr`, `gsettings` and `bluetoothctl` parsing | Fixture text matching the real commands' output |
| Approval-before-command, the 20 s revert, immediate scoped audio, per-app routing, AI that only proposes | 15 integration tests + 83-check self-test |
| Saved-layout round trip, PCM peak/RMS maths, generated test-tone WAV | Unit-level tests and self-test |
| All six sections, approval card, keep/revert card and both no-service states | 17 offscreen frames at 1280×800 and 1920×1080, visually inspected |
| Full test suite and release binary | `cargo test --tests` 58/0, `cargo build --release` exit 0 |

| Needs a real AetherOS machine | Why it cannot be proven here |
| --- | --- |
| Applying a resolution/scale/arrangement, and the 20 s revert actually restoring a readable layout | Requires a real panel and compositor; an unreadable mode is the failure being recovered from |
| wlroots reporting per-output scale, adaptive sync and HDR | Fixtures encode the fields; only the compositor decides what it exposes |
| Real sinks/sources, device profiles, per-application streams and resampling | Requires a running PipeWire graph |
| Bluetooth audio reconnection, including **after suspend/resume** | Requires the Bluetooth stack and a real device |
| Screen timeout, lid action and adaptive brightness | Requires the GNOME-style GSettings schemas, and a sensor for adaptive brightness |
| Speaker tone actually audible, microphone gain and noise floor, clipping behaviour | **Acoustics cannot be asserted from a file**; only that a valid WAV/PCM was produced |

Design limits that remain even on real hardware:
- **wlroots has no primary output.** Primary selection is X11-only, by design.
- **HDR and VRR** are only shown when the compositor reports them. There is no
  portable HDR switch in the tools Aether drives, so HDR is not a working
  control.
- **Night light is a compositor tint**, not a gamma/ICC change and not a claim
  about colour accuracy.
- **Screen timeout and lid behaviour** require a desktop that exposes them
  through these GSettings schemas (GNOME-style). Without them the controls are
  absent, not simulated.
- **Adaptive brightness** needs an ambient light sensor; desktops without one
  do not show the switch.
- **Per-application streams** exist only while an application is playing audio.
  A stream that has not been created cannot be routed.
- **Bluetooth pairing** is not part of this window; only reconnecting an
  already-paired device is.
- **The graph sample rate is global.** Per-device rates are set by the device
  profile; Aether does not force a rate onto a device behind PipeWire's back.
- **Saved layouts are per user**, in the config directory, and are not a
  system-wide display manager configuration.

These limits are deliberate: a control that would be a lie is not drawn.


## Batch B4 note

- The integration map probes `wlr-randr`, `xrandr`, `brightnessctl`, `pactl`
  and `wpctl` with `--version`. Settings -> System lists the display and audio
  areas with the answering tool or the reason they are off.
- Focus profiles apply their volume to the shell volume and, on Linux, to the
  system output through `pactl` with fixed arguments.
- The WSL Linux probe is recorded in `MISSION_LOG.md` Batch B4. Audio hardware,
  external displays and brightness on physical hardware stay NOT TESTED.
