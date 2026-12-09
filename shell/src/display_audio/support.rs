//! Scripted display and audio backend, the capture fixture and the
//! `--test-display-audio` harness.
//!
//! Nothing here runs in a normal session. `demo_display_audio` fills the window
//! for screenshots and `--test-display-audio` drives the real parsers, approval
//! policy, undo timer and diagnostics against scripted command output, so the
//! logic can be checked on a host with no wlroots compositor and no PipeWire.

use super::*;
use std::sync::Mutex;

#[derive(Clone)]
struct Reply {
    command: String,
    code: i32,
    stdout: String,
    stderr: String,
}

pub struct ScriptRunner {
    replies: Mutex<Vec<Reply>>,
    calls: Mutex<Vec<String>>,
}

impl ScriptRunner {
    pub fn new() -> Self {
        Self { replies: Mutex::new(Vec::new()), calls: Mutex::new(Vec::new()) }
    }

    pub fn add(&self, command: &str, code: i32, stdout: &str) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: stdout.to_string(),
            stderr: String::new(),
        });
    }

    pub fn add_error(&self, command: &str, code: i32, stderr: &str) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: String::new(),
            stderr: stderr.to_string(),
        });
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn reply(&self, command: &str) -> Option<Reply> {
        self.replies
            .lock()
            .unwrap()
            .iter()
            .find(|reply| {
                reply.command == command
                    || reply
                        .command
                        .strip_suffix('*')
                        .is_some_and(|prefix| command.starts_with(prefix))
            })
            .cloned()
    }
}

fn key(program: &str, args: &[&str]) -> String {
    if args.is_empty() {
        program.to_string()
    } else {
        format!("{program} {}", args.join(" "))
    }
}

impl Runner for ScriptRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String> {
        let command = key(program, args);
        self.calls.lock().unwrap().push(command.clone());
        match self.reply(&command) {
            Some(reply) => Ok(RunOutput { code: reply.code, stdout: reply.stdout, stderr: reply.stderr }),
            None => Ok(RunOutput { code: 1, stdout: String::new(), stderr: format!("{command}: not scripted") }),
        }
    }

    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        _cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let output = self.run(program, args)?;
        for line in output.stdout.lines() {
            on_line(line);
        }
        Ok(output.code)
    }
}

struct Checks {
    passed: usize,
    failed: usize,
}

impl Checks {
    fn check(&mut self, label: &str, ok: bool, detail: impl std::fmt::Display) {
        if ok {
            self.passed += 1;
            println!("  ok   {label}");
        } else {
            self.failed += 1;
            println!("  FAIL {label} — {detail}");
        }
    }
}

const WLR_JSON: &str = r#"[
  {
    "name": "eDP-1",
    "make": "BOE",
    "model": "0x095f",
    "enabled": true,
    "scale": 1.5,
    "transform": "normal",
    "position": { "x": 0, "y": 0 },
    "adaptive_sync": false,
    "modes": [
      { "width": 2880, "height": 1800, "refresh": 60000, "preferred": true, "current": true },
      { "width": 1920, "height": 1200, "refresh": 60000, "preferred": false, "current": false }
    ]
  },
  {
    "name": "HDMI-A-1",
    "make": "Dell",
    "model": "U2720Q",
    "enabled": true,
    "scale": 1.0,
    "transform": "normal",
    "position": { "x": 1920, "y": 0 },
    "adaptive_sync": true,
    "hdr": false,
    "modes": [
      { "width": 2560, "height": 1440, "refresh": 59951, "preferred": true, "current": true },
      { "width": 1920, "height": 1080, "refresh": 60000, "preferred": false, "current": false }
    ]
  }
]"#;

const XRANDR: &str = "\
Screen 0: minimum 8 x 8, current 3840 x 1080, maximum 32767 x 32767
eDP-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis) 344mm x 194mm
   1920x1080     60.00*+  59.97
   1680x1050     59.95
HDMI-1 connected 1920x1080+1920+0 (normal left inverted right x axis y axis) 597mm x 336mm
   1920x1080     60.00*+  50.00
";

const PACTL_INFO: &str = "\
Server Name: PulseAudio (on PipeWire 1.0.5)
Server Version: 15.0.0
Default Sink: alsa_output.pci-0000_00_1f.3.analog-stereo
Default Source: alsa_input.pci-0000_00_1f.3.analog-stereo
";

const PACTL_SINKS: &str = "\
Sink #0
\tState: RUNNING
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo
\tDescription: Built-in Audio Analog Stereo
\tMute: no
\tVolume: front-left: 41943 /  64% / -11.61 dB,   front-right: 41943 /  64% / -11.61 dB
\tSample Specification: s16le 2ch 48000Hz

Sink #1
\tState: SUSPENDED
\tName: bluez_output.58_18_62_AA_BB_CC.1
\tDescription: WH-1000XM4
\tMute: no
\tVolume: front-left: 26214 /  40% / -23.88 dB,   front-right: 26214 /  40% / -23.88 dB
\tSample Specification: s16le 2ch 48000Hz
";

const PACTL_SOURCES: &str = "\
Source #2
\tState: RUNNING
\tName: alsa_input.pci-0000_00_1f.3.analog-stereo
\tDescription: Built-in Audio Analog Stereo
\tMute: no
\tVolume: front-left: 55705 /  85% / -4.23 dB,   front-right: 55705 /  85% / -4.23 dB
\tSample Specification: s16le 2ch 48000Hz

Source #3
\tState: SUSPENDED
\tName: rnnoise_source
\tDescription: Noise Cancellation Source
\tMute: no
\tVolume: mono: 65536 / 100% / 0.00 dB
\tSample Specification: float32le 1ch 48000Hz
";

const PACTL_INPUTS: &str = "\
Sink Input #72
\tSink: 0
\tMute: no
\tVolume: front-left: 32768 /  50% / -18.06 dB,   front-right: 32768 /  50% / -18.06 dB
\tProperties:
\t\tapplication.name = \"Firefox\"
\t\tapplication.process.binary = \"firefox\"

Sink Input #73
\tSink: 0
\tMute: no
\tVolume: front-left: 65536 / 100% / 0.00 dB,   front-right: 65536 / 100% / 0.00 dB
\tProperties:
\t\tapplication.name = \"Spotify\"
";

const PACTL_CARDS: &str = "\
Card #0
\tName: alsa_card.pci-0000_00_1f.3
\tDescription: Built-in Audio
\tProfiles:
\t\toutput:analog-stereo: Analog Stereo Output (sinks: 1, sources: 0, priority: 6500, available: yes)
\t\toutput:hdmi-stereo: Digital Stereo (HDMI) Output (sinks: 1, sources: 0, priority: 5900, available: no)
\tActive Profile: output:analog-stereo
";

const COLORMGR_DEVICES: &str = "\
Object Path: /org/freedesktop/ColorManager/devices/xrandr_BOE_0x095f_1

Device ID: xrandr-BOE-0x095f
Model: BOE 0x095f
Profile ID: icc-edid-boe

Object Path: /org/freedesktop/ColorManager/devices/xrandr_Dell_U2720Q_2

Device ID: xrandr-Dell-U2720Q
Model: Dell U2720Q
Profile ID: icc-srgb
";

const COLORMGR_PROFILES: &str = "\
Profile ID: icc-edid-boe
Title: BOE factory
Qualifier: RGB.Plain

Profile ID: icc-srgb
Title: sRGB
Qualifier: RGB.Plain
";

fn fixture_runner() -> Arc<ScriptRunner> {
    let runner = Arc::new(ScriptRunner::new());
    runner.add("wlr-randr --version", 0, "wlr-randr 0.4.0\n");
    runner.add("wlr-randr --json", 0, WLR_JSON);
    runner.add("wlr-randr --output*", 0, "");
    runner.add("brightnessctl -m", 0, "intel_backlight,backlight,620,62%,1000\n");
    runner.add("brightnessctl set*", 0, "");
    runner.add("colormgr --version", 0, "colormgr 1.4.7\n");
    runner.add("colormgr get-devices", 0, COLORMGR_DEVICES);
    runner.add("colormgr get-profiles", 0, COLORMGR_PROFILES);
    runner.add("colormgr device-add-profile*", 0, "");
    runner.add("gsettings get org.gnome.desktop.session idle-delay", 0, "uint32 300\n");
    runner.add("gsettings get org.gnome.settings-daemon.plugins.power ambient-enabled", 0, "false\n");
    runner.add("gsettings get org.gnome.settings-daemon.plugins.power lid-close-ac-action", 0, "'suspend'\n");
    runner.add("gsettings set*", 0, "");
    runner.add("pipewire --version", 0, "pipewire 1.0.5\n");
    runner.add("pw-metadata --version", 0, "pw-metadata 1.0.5\n");
    runner.add("pw-metadata -n settings 0 clock.rate", 0, "Found \"clock.rate\" = \"48000\"\n");
    runner.add("pw-metadata -n settings 0 clock.rate*", 0, "");
    runner.add("pw-record --version", 0, "pw-record 1.0.5\n");
    runner.add("pw-cat --version", 0, "pw-cat 1.0.5\n");
    runner.add("pw-cat --playback*", 0, "");
    runner.add("bluetoothctl --version", 0, "bluetoothctl: 5.72\n");
    runner.add(
        "bluetoothctl devices Paired",
        0,
        "Device 58:18:62:AA:BB:CC WH-1000XM4\nDevice D4:3A:2C:11:22:33 MX Keys\n",
    );
    runner.add("bluetoothctl connect*", 0, "Attempting to connect\n");
    runner.add("pactl info", 0, PACTL_INFO);
    runner.add("pactl list sinks", 0, PACTL_SINKS);
    runner.add("pactl list sources", 0, PACTL_SOURCES);
    runner.add("pactl list sink-inputs", 0, PACTL_INPUTS);
    runner.add("pactl list cards", 0, PACTL_CARDS);
    runner.add("pactl set-*", 0, "");
    runner.add("pactl move-sink-input*", 0, "");
    runner
}

fn settle(state: &mut DisplayAudio) {
    for _ in 0..400 {
        state.poll();
        if !state.loading {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Capture data: a laptop display at 150%, an external monitor with adaptive
/// sync, PipeWire on the built-in output with Bluetooth headphones, two
/// application streams, a noise-suppressed source and a completed mic test.
pub fn demo_display_audio() -> DisplayAudio {
    let mut state = DisplayAudio::blank(Arc::new(ScriptRunner::new()));
    state.captured = true;
    state.loaded = true;
    state.loading = false;
    state.last_refresh = Instant::now();
    state.last_tick = Instant::now();
    state.rx = None;
    state.backend = Backend::WlrRandr;
    state.support = Support {
        wlr_randr: true,
        xrandr: false,
        brightness: true,
        colord: true,
        gsettings: true,
        ambient_sensor: true,
        pactl: true,
        pipewire: true,
        pw_metadata: true,
        pw_record: true,
        parecord: false,
        pw_cat: true,
        paplay: false,
        bluetooth: true,
    };
    state.monitors = vec![
        Monitor {
            connector: "eDP-1".into(),
            make: "BOE".into(),
            model: "0x095f".into(),
            enabled: true,
            primary: false,
            modes: vec![
                DisplayMode { width: 2880, height: 1800, refresh: 60.0, current: true, preferred: true },
                DisplayMode { width: 1920, height: 1200, refresh: 60.0, current: false, preferred: false },
            ],
            scale: 1.5,
            transform: Transform::Normal,
            x: 0,
            y: 0,
            vrr: Some(false),
            hdr: Some(false),
        },
        Monitor {
            connector: "HDMI-A-1".into(),
            make: "Dell".into(),
            model: "U2720Q".into(),
            enabled: true,
            primary: false,
            modes: vec![
                DisplayMode { width: 2560, height: 1440, refresh: 59.951, current: true, preferred: true },
                DisplayMode { width: 1920, height: 1080, refresh: 60.0, current: false, preferred: false },
            ],
            scale: 1.0,
            transform: Transform::Normal,
            x: 1920,
            y: 0,
            vrr: Some(true),
            hdr: Some(false),
        },
    ];
    state.draft = state.current_configs();
    state.saved = state.current_configs();
    state.brightness = Some(62);
    state.night_light = false;
    state.color_devices = vec![
        ColorDevice { id: "xrandr-BOE-0x095f".into(), model: "BOE 0x095f".into(), profile_id: "icc-edid-boe".into() },
        ColorDevice { id: "xrandr-Dell-U2720Q".into(), model: "Dell U2720Q".into(), profile_id: "icc-srgb".into() },
    ];
    state.icc_profiles = vec![
        IccProfile { id: "icc-edid-boe".into(), title: "BOE factory".into() },
        IccProfile { id: "icc-srgb".into(), title: "sRGB".into() },
    ];
    state.ambient = false;
    state.screen_timeout = Some(300);
    state.lid = Some(LidAction::Suspend);
    state.sinks = vec![
        Sink {
            id: 0,
            name: "alsa_output.pci-0000_00_1f.3.analog-stereo".into(),
            description: "Built-in Audio Analog Stereo".into(),
            volume: 64,
            muted: false,
            default: true,
            bluetooth: false,
            channels: 2,
            rate: 48000,
        },
        Sink {
            id: 1,
            name: "bluez_output.58_18_62_AA_BB_CC.1".into(),
            description: "WH-1000XM4".into(),
            volume: 40,
            muted: false,
            default: false,
            bluetooth: true,
            channels: 2,
            rate: 48000,
        },
        Sink {
            id: 2,
            name: "alsa_output.pci-0000_00_1f.3.hdmi-stereo".into(),
            description: "HDMI / DisplayPort".into(),
            volume: 0,
            muted: true,
            default: false,
            bluetooth: false,
            channels: 2,
            rate: 48000,
        },
    ];
    state.sources = vec![
        SourceDevice {
            id: 2,
            name: "alsa_input.pci-0000_00_1f.3.analog-stereo".into(),
            description: "Built-in Audio Analog Stereo".into(),
            volume: 85,
            muted: false,
            default: true,
            bluetooth: false,
            channels: 2,
            rate: 48000,
            noise_suppressed: false,
        },
        SourceDevice {
            id: 3,
            name: "rnnoise_source".into(),
            description: "Noise Cancellation Source".into(),
            volume: 100,
            muted: false,
            default: false,
            bluetooth: false,
            channels: 1,
            rate: 48000,
            noise_suppressed: true,
        },
    ];
    state.apps = vec![
        AppStream { id: 72, name: "Firefox".into(), sink: 0, volume: 50, muted: false },
        AppStream { id: 73, name: "Spotify".into(), sink: 0, volume: 100, muted: false },
    ];
    state.cards = vec![Card {
        name: "alsa_card.pci-0000_00_1f.3".into(),
        description: "Built-in Audio".into(),
        active_profile: "output:analog-stereo".into(),
        profiles: vec![
            CardProfile { name: "output:analog-stereo".into(), description: "Analog Stereo Output".into(), available: true, active: true },
            CardProfile { name: "output:hdmi-stereo".into(), description: "Digital Stereo (HDMI) Output".into(), available: true, active: false },
        ],
    }];
    state.paired = vec![
        BluetoothDevice { mac: "58:18:62:AA:BB:CC".into(), name: "WH-1000XM4".into() },
        BluetoothDevice { mac: "D4:3A:2C:11:22:33".into(), name: "MX Keys".into() },
    ];
    state.sample_rate = Some(48000);
    state.server = "PulseAudio (on PipeWire 1.0.5)".into();
    state.mic = Some(MicResult {
        at: "14:02".into(),
        seconds: 2.0,
        peak_dbfs: -12.4,
        rms_dbfs: -27.8,
        tool: "pw-record".into(),
    });
    state.last_scan = "14:04".into();
    state.last_change = Some("14:04 Applied the display layout: HDMI-A-1 2560×1440 · 60 Hz · scale 100%".into());
    state.last_verified = "eDP-1 2880×1800 @ 60 Hz · 150% · HDMI-A-1 2560×1440 @ 60 Hz · 100%".into();
    let checks = state.evaluate();
    state.checks = checks;
    state.notice = None;
    state
}

/// Capture data for a host where neither service answered: the window must
/// show that state rather than a set of invented devices.
pub fn demo_no_support() -> DisplayAudio {
    let mut state = DisplayAudio::blank(Arc::new(ScriptRunner::new()));
    state.captured = true;
    state.loaded = true;
    state.loading = false;
    state.last_refresh = Instant::now();
    state.last_tick = Instant::now();
    state.rx = None;
    state.backend = Backend::None;
    state.notice = Some("No display service and no PipeWire interface answered; the window shows nothing rather than guessing.".into());
    let checks = state.evaluate();
    state.checks = checks;
    state
}

/// `--test-display-audio`: drive the real parsers and policy with scripted output.
pub fn self_test() -> i32 {
    println!("display and audio self-test");
    let mut checks = Checks { passed: 0, failed: 0 };

    // 1. wlr-randr JSON: outputs, modes, scale, rotation and capability reporting.
    {
        let monitors = parse_wlr_randr(WLR_JSON);
        checks.check("two outputs are parsed", monitors.len() == 2, monitors.len());
        let laptop = monitors.first().expect("laptop");
        checks.check("the current mode is marked", laptop.current_mode().is_some_and(|mode| mode.width == 2880 && mode.height == 1800), "wrong mode");
        checks.check("mHz is converted to Hz", (laptop.refresh() - 60.0).abs() < 0.01, laptop.refresh());
        checks.check("scale is read", (laptop.scale - 1.5).abs() < 0.001, laptop.scale);
        checks.check("adaptive sync is only reported when present", laptop.vrr == Some(false) && monitors[1].vrr == Some(true), format!("{:?}", monitors.iter().map(|m| m.vrr).collect::<Vec<_>>()));
        checks.check("HDR is not invented", laptop.hdr.is_none() && monitors[1].hdr == Some(false), "invented");
        checks.check("the internal panel is recognised", laptop.internal() && !monitors[1].internal(), "wrong class");
        checks.check("a refresh list is derived per resolution", monitors[1].refreshes("1920x1080") == vec![60.0], format!("{:?}", monitors[1].refreshes("1920x1080")));
    }

    // 2. xrandr text: primary, geometry, rates.
    {
        let monitors = parse_xrandr(XRANDR);
        checks.check("xrandr outputs are parsed", monitors.len() == 2, monitors.len());
        let laptop = monitors.first().expect("laptop");
        checks.check("primary is read from xrandr", laptop.primary, "not primary");
        checks.check("position is read", laptop.x == 0 && monitors[1].x == 1920, format!("{} {}", laptop.x, monitors[1].x));
        checks.check("the current refresh is read", (laptop.refresh() - 60.0).abs() < 0.01, laptop.refresh());
        checks.check("the current mode is enabled", laptop.enabled && laptop.resolution() == "1920×1080", laptop.resolution());
    }

    // 3. Brightness and session keys.
    {
        checks.check("brightness percent is parsed", parse_brightnessctl("intel_backlight,backlight,620,62%,1000\n") == Some(62), "wrong");
        checks.check("a uint32 idle delay is parsed", parse_screen_timeout("uint32 300\n") == Some(300), "wrong");
        checks.check("a quoted lid action is parsed", LidAction::parse("'suspend'\n") == Some(LidAction::Suspend), "wrong");
        checks.check("an unknown lid action is not guessed", LidAction::parse("'explode'").is_none(), "guessed");
    }

    // 4. Live collection through the scripted compositor and PipeWire.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        checks.check("the backend is reported", state.backend == Backend::WlrRandr, format!("{:?}", state.backend));
        checks.check("both displays are listed", state.monitors.len() == 2, state.monitors.len());
        checks.check("the default sink is read", state.default_sink().is_some_and(|sink| sink.volume == 64), "wrong sink");
        checks.check("the Bluetooth sink is marked", state.sinks.iter().any(|sink| sink.bluetooth && sink.description == "WH-1000XM4"), "not marked");
        checks.check("the noise-suppressed source is detected", state.noise_source().is_some_and(|source| source.name == "rnnoise_source"), "not detected");
        checks.check("application streams are named", state.apps.iter().any(|app| app.name == "Firefox" && app.volume == 50), format!("{:?}", state.apps));
        checks.check("card profiles are read with availability", state.cards.first().is_some_and(|card| card.profiles.len() == 2 && card.profiles[1].available == false), "wrong profiles");
        checks.check("the graph sample rate is read", state.sample_rate == Some(48000), format!("{:?}", state.sample_rate));
        checks.check("colour devices and ICC profiles are read", state.color_devices.len() == 2 && state.icc_profiles.len() == 2, "missing colour data");
        checks.check("the screen timeout is read", state.screen_timeout == Some(300), "wrong timeout");
        checks.check("paired Bluetooth devices are listed", state.paired.len() == 2, state.paired.len());
        checks.check("nothing is pending on a read", state.pending.is_none(), "pending");
    }

    // 5. Display changes ask first and carry the whole layout.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        let before = runner.calls().len();
        state.set_scale("HDMI-A-1", 1.25);
        checks.check("a scale change becomes an approval", state.pending.is_some(), "no pending");
        checks.check("nothing runs before approval", runner.calls().len() == before, "ran a command");
        let body = state.pending.as_ref().map(|pending| pending.body.clone()).unwrap_or_default();
        checks.check("the approval names the undo", body.contains("20-second undo") || body.contains("previous layout"), body);
        state.approve();
        settle(&mut state);
        let calls = runner.calls();
        checks.check("the compositor command carries the scale", calls.iter().any(|call| call.starts_with("wlr-randr --output HDMI-A-1") && call.contains("--scale 1.25")), format!("{calls:?}"));
        checks.check("the compositor command carries the position", calls.iter().any(|call| call.contains("--pos 1920,0")), format!("{calls:?}"));
        checks.check("a successful layout arms the undo", state.confirm.is_some(), "no undo");
        checks.check("the read-back is verified", state.last_verified.contains("HDMI-A-1"), state.last_verified.clone());
    }

    // 6. An unconfirmed layout is reverted automatically.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        state.set_scale("HDMI-A-1", 1.25);
        state.approve();
        settle(&mut state);
        let armed = state.confirm.is_some();
        let expired = state.check_confirm(Instant::now() + Duration::from_secs(CONFIRM_SECONDS + 5));
        settle(&mut state);
        checks.check("the undo arms after a change", armed, "not armed");
        checks.check("an expired undo is reported", expired, "not expired");
        checks.check("the undo runs the previous layout", runner.calls().iter().filter(|call| call.starts_with("wlr-randr --output")).count() >= 4, format!("{:?}", runner.calls()));
        checks.check("the undo clears the confirmation", state.confirm.is_none(), "still armed");
    }

    // 7. A refused display command leaves the layout alone and says why.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("wlr-randr --version", 0, "wlr-randr 0.4.0\n");
        runner.add("wlr-randr --json", 0, WLR_JSON);
        runner.add_error("wlr-randr --output*", 1, "unknown mode");
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        state.set_mode("HDMI-A-1", "1920x1080", 60.0);
        state.approve();
        settle(&mut state);
        checks.check("a failed layout is not confirmed", state.confirm.is_none(), "confirmed");
        checks.check("the failure is reported", state.notice.as_ref().is_some_and(|notice| notice.contains("unknown mode") || notice.contains("Nothing changed")), state.notice.clone().unwrap_or_default());
        checks.check("the reported mode is unchanged", state.monitor("HDMI-A-1").is_some_and(|monitor| monitor.resolution() == "2560×1440"), "changed");
    }

    // 8. Without a display service nothing is invented and nothing runs.
    {
        let runner = Arc::new(ScriptRunner::new());
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        checks.check("a missing compositor is a visible state", state.backend == Backend::None && state.monitors.is_empty(), "invented displays");
        checks.check("no audio service is a visible state", !state.support.pactl && state.sinks.is_empty(), "invented audio");
        state.request(Change::Display(vec![DisplayConfig {
            connector: "eDP-1".into(),
            enabled: true,
            mode: "1920x1080".into(),
            refresh: 60.0,
            scale: 1.0,
            transform: Transform::Normal,
            x: 0,
            y: 0,
            primary: false,
            vrr: None,
        }]));
        state.approve();
        settle(&mut state);
        checks.check("approval is refused without a service", !runner.calls().iter().any(|call| call.starts_with("wlr-randr --output") || call.starts_with("xrandr --output")), format!("{:?}", runner.calls()));
        checks.check("the refusal says what is missing", state.notice.as_ref().is_some_and(|notice| notice.contains("No display service")), state.notice.clone().unwrap_or_default());
    }

    // 9. Volume and output selection are immediate and verified by a read.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        state.set_volume(35);
        settle(&mut state);
        checks.check("volume runs without an approval", runner.calls().iter().any(|call| call.contains("pactl set-sink-volume") && call.contains("35%")), format!("{:?}", runner.calls()));
        state.set_default_sink(1);
        settle(&mut state);
        checks.check("output selection runs on the server", runner.calls().iter().any(|call| call.starts_with("pactl set-default-sink bluez_output")), format!("{:?}", runner.calls()));
        checks.check("the state is re-read after the change", state.last_verified.contains("WH-1000XM4") || state.notice.as_deref().unwrap_or("").contains("verified"), state.last_verified.clone());
    }

    // 10. Per-application volume and routing stay per stream.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        state.set_app_volume(72, 20);
        settle(&mut state);
        checks.check("application volume targets the stream id", runner.calls().iter().any(|call| call == "pactl set-sink-input-volume 72 20%"), format!("{:?}", runner.calls()));
        state.move_app(72, 1);
        settle(&mut state);
        checks.check("routing moves only that stream", runner.calls().iter().any(|call| call.starts_with("pactl move-sink-input 72 bluez_output")), format!("{:?}", runner.calls()));
        state.toggle_app_mute(73);
        settle(&mut state);
        checks.check("application mute is separate", runner.calls().iter().any(|call| call == "pactl set-sink-input-mute 73 1"), format!("{:?}", runner.calls()));
    }

    // 11. Device profiles and graph rate are approved, not applied on click.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        let before = runner.calls().len();
        state.set_card_profile("alsa_card.pci-0000_00_1f.3", "output:hdmi-stereo");
        checks.check("a profile switch asks first", state.pending.is_some(), "no pending");
        checks.check("a profile switch runs nothing yet", runner.calls().len() == before, "ran");
        state.approve();
        settle(&mut state);
        checks.check("the profile is set on approval", runner.calls().iter().any(|call| call == "pactl set-card-profile alsa_card.pci-0000_00_1f.3 output:hdmi-stereo"), format!("{:?}", runner.calls()));
        state.set_sample_rate(96000);
        state.approve();
        settle(&mut state);
        checks.check("the graph rate is set through pw-metadata", runner.calls().iter().any(|call| call == "pw-metadata -n settings 0 clock.rate 96000"), format!("{:?}", runner.calls()));
    }

    // 12. Noise suppression and Bluetooth reconnect only use existing services.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        state.set_noise_suppression(true);
        checks.check("noise suppression asks first", state.pending.is_some(), "no pending");
        state.approve();
        settle(&mut state);
        checks.check("the filtered source becomes the default", runner.calls().iter().any(|call| call == "pactl set-default-source rnnoise_source"), format!("{:?}", runner.calls()));
        state.connect_bluetooth("58:18:62:AA:BB:CC");
        state.approve();
        settle(&mut state);
        checks.check("Bluetooth reconnect uses bluetoothctl", runner.calls().iter().any(|call| call == "bluetoothctl connect 58:18:62:AA:BB:CC"), format!("{:?}", runner.calls()));
    }

    // 13. Session policy changes are approved and write both lid keys.
    {
        let runner = fixture_runner();
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        state.set_screen_timeout(600);
        state.approve();
        settle(&mut state);
        checks.check("the screen timeout is written", runner.calls().iter().any(|call| call.contains("idle-delay 600")), format!("{:?}", runner.calls()));
        state.set_lid(LidAction::Ignore);
        state.approve();
        settle(&mut state);
        checks.check("the lid action writes both keys", runner.calls().iter().filter(|call| call.contains("lid-close-") && call.ends_with("nothing")).count() == 2, format!("{:?}", runner.calls()));
    }

    // 14. Microphone analysis is real arithmetic, and the test tone is a WAV.
    {
        let loud: Vec<u8> = (0..96000).flat_map(|_| 16384i16.to_le_bytes()).collect();
        let result = analyze_pcm(&loud, 1.0, "fixture");
        checks.check("peak level is computed in dBFS", (result.peak_dbfs + 6.02).abs() < 0.1, result.peak_dbfs);
        checks.check("a loud signal is called signal", result.signal() == "signal detected", result.signal());
        let silence = vec![0u8; 9600];
        checks.check("silence is reported as silence", analyze_pcm(&silence, 0.1, "fixture").signal() == "silent", "not silent");
        let wav = test_tone_wav();
        checks.check("the test tone has a RIFF/WAVE header", wav.starts_with(b"RIFF") && &wav[8..12] == b"WAVE", "bad header");
        checks.check("the test tone is one second of 48 kHz stereo", u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]) == 48000 && u16::from_le_bytes([wav[22], wav[23]]) == 2 && wav.len() == 44 + 48000 * 4, wav.len());
    }

    // 15. Saved layouts round-trip through plain text.
    {
        let configs = vec![DisplayConfig {
            connector: "HDMI-A-1".into(),
            enabled: true,
            mode: "2560x1440".into(),
            refresh: 59.951,
            scale: 1.0,
            transform: Transform::Right,
            x: 1920,
            y: 0,
            primary: false,
            vrr: Some(true),
        }];
        let path = std::env::temp_dir().join(format!("aether-display-test-{}.conf", std::process::id()));
        save_configs_to(&path, &configs);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        let parsed = parse_saved_configs(&text);
        checks.check("saved layouts parse back", parsed.len() == 1 && parsed[0].mode == "2560x1440" && parsed[0].transform == Transform::Right, format!("{parsed:?}"));
        checks.check("saved vrr is preserved", parsed.first().is_some_and(|config| config.vrr == Some(true)), "lost vrr");
    }

    // 16. Aether AI proposes hardware changes but never applies them itself.
    {
        let mut state = demo_display_audio();
        state.ask = "switch to my external monitor".into();
        state.ask();
        let answer = state.answer.clone().expect("answer");
        checks.check("an external-monitor request finds the monitor", answer.headline.contains("HDMI-A-1") || answer.headline.contains("Dell"), answer.headline.clone());
        checks.check("the AI change is an approval, not an action", answer.change.is_some() && state.pending.is_none(), "applied");
        state.ask = "use my headphones".into();
        state.ask();
        checks.check("a headphones request finds a Bluetooth output", state.answer.as_ref().is_some_and(|answer| answer.headline.contains("WH-1000XM4")), state.answer.as_ref().map(|answer| answer.headline.clone()).unwrap_or_default());
        checks.check("asking changes no hardware state", state.pending.is_none(), "pending");
        state.accept_answer_change();
        checks.check("accepting queues the change for approval", state.pending.is_some(), "not queued");
    }

    // 17. Diagnostics read the same state and do not guess.
    {
        let mut state = demo_display_audio();
        let healthy = state.evaluate();
        checks.check("a healthy machine passes display and audio", healthy.iter().filter(|check| check.status == DiagStatus::Pass).count() >= 5, format!("{:?}", healthy.iter().map(|check| (check.id, check.status)).collect::<Vec<_>>()));
        checks.check("the arrangement check passes when nothing overlaps", healthy.iter().any(|check| check.id == "arrangement" && check.status == DiagStatus::Pass), "not passed");
        checks.check("the graph rate matches the device", healthy.iter().any(|check| check.id == "rate" && check.status == DiagStatus::Pass), "wrong rate status");
        if let Some(sink) = state.sinks.iter_mut().find(|sink| sink.default) {
            sink.muted = true;
        }
        let muted = state.evaluate();
        checks.check("a muted output is a warning", muted.iter().any(|check| check.id == "output" && check.status == DiagStatus::Warn), "not warned");
        state.sinks[0].muted = false;
        state.monitors[1].x = 0;
        let overlap = state.evaluate();
        checks.check("an overlapping arrangement is a warning", overlap.iter().any(|check| check.id == "arrangement" && check.status == DiagStatus::Warn), "not warned");
        checks.check("the summary counts every state", state.diagnostic_summary().contains("passed") && state.diagnostic_summary().contains("skipped"), state.diagnostic_summary());
    }

    // 18. Fractional scaling is not offered where the interface cannot carry it.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("xrandr --version", 0, "xrandr program version 1.5.2\n");
        runner.add("xrandr --query", 0, XRANDR);
        let mut state = DisplayAudio::new(runner.clone());
        settle(&mut state);
        checks.check("xrandr-only sessions report their backend", state.backend == Backend::Xrandr, format!("{:?}", state.backend));
        let before = runner.calls().len();
        state.set_scale("HDMI-1", 1.5);
        settle(&mut state);
        checks.check("scaling is refused instead of faked", state.pending.is_none() && !runner.calls().iter().any(|call| call.contains("--scale")), format!("{:?}", runner.calls()));
        checks.check("the refusal explains the interface limit", state.notice.as_ref().is_some_and(|notice| notice.contains("fractional scaling")), state.notice.clone().unwrap_or_default());
        let _ = before;
    }

    println!("\ndisplay and audio self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}
