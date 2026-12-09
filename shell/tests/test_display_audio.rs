//! Aether Display & Audio: parsing, approval policy, undo, immediate controls
//! and diagnostics. The tests drive the real engine with scripted `wlr-randr`,
//! `xrandr`, `pactl`, `gsettings` and `bluetoothctl` output, so they run on a
//! host with no compositor and no PipeWire.

use aether_shell::display_audio::{
    analyze_pcm, demo_display_audio, parse_brightnessctl, parse_saved_configs, parse_wlr_randr,
    parse_xrandr, save_configs_to, test_tone_wav, Change, DiagStatus, DisplayAudio, DisplayConfig,
    ScriptRunner, Transform,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

const WLR_JSON: &str = r#"[
  {"name":"eDP-1","make":"BOE","model":"0x095f","enabled":true,"scale":1.5,"transform":"normal",
   "position":{"x":0,"y":0},"adaptive_sync":false,
   "modes":[{"width":2880,"height":1800,"refresh":60000,"preferred":true,"current":true},
            {"width":1920,"height":1200,"refresh":60000,"preferred":false,"current":false}]},
  {"name":"HDMI-A-1","make":"Dell","model":"U2720Q","enabled":true,"scale":1.0,"transform":"normal",
   "position":{"x":1920,"y":0},"adaptive_sync":true,"hdr":false,
   "modes":[{"width":2560,"height":1440,"refresh":59951,"preferred":true,"current":true},
            {"width":1920,"height":1080,"refresh":60000,"preferred":false,"current":false}]}
]"#;

const XRANDR: &str = "\
Screen 0: minimum 8 x 8, current 3840 x 1080, maximum 32767 x 32767
eDP-1 connected primary 1920x1080+0+0 (normal left inverted right x axis y axis) 344mm x 194mm
   1920x1080     60.00*+  59.97
HDMI-1 connected 1920x1080+1920+0 (normal left inverted right x axis y axis) 597mm x 336mm
   1920x1080     60.00*+  50.00
";

const PACTL_INFO: &str = "\
Server Name: PulseAudio (on PipeWire 1.0.5)
Default Sink: alsa_output.pci-0000_00_1f.3.analog-stereo
Default Source: alsa_input.pci-0000_00_1f.3.analog-stereo
";

const PACTL_SINKS: &str = "\
Sink #0
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo
\tDescription: Built-in Audio Analog Stereo
\tMute: no
\tVolume: front-left: 41943 /  64% / -11.61 dB,   front-right: 41943 /  64% / -11.61 dB
\tSample Specification: s16le 2ch 48000Hz

Sink #1
\tName: bluez_output.58_18_62_AA_BB_CC.1
\tDescription: WH-1000XM4
\tMute: no
\tVolume: front-left: 26214 /  40% / -23.88 dB,   front-right: 26214 /  40% / -23.88 dB
\tSample Specification: s16le 2ch 48000Hz
";

const PACTL_SOURCES: &str = "\
Source #2
\tName: alsa_input.pci-0000_00_1f.3.analog-stereo
\tDescription: Built-in Audio Analog Stereo
\tMute: no
\tVolume: front-left: 55705 /  85% / -4.23 dB,   front-right: 55705 /  85% / -4.23 dB
\tSample Specification: s16le 2ch 48000Hz

Source #3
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

fn fixture() -> Arc<ScriptRunner> {
    let runner = Arc::new(ScriptRunner::new());
    runner.add("wlr-randr --version", 0, "wlr-randr 0.4.0\n");
    runner.add("wlr-randr --json", 0, WLR_JSON);
    runner.add("wlr-randr --output*", 0, "");
    runner.add("brightnessctl -m", 0, "intel_backlight,backlight,620,62%,1000\n");
    runner.add("brightnessctl set*", 0, "");
    runner.add("colormgr --version", 0, "colormgr 1.4.7\n");
    runner.add(
        "colormgr get-devices",
        0,
        "Device ID: xrandr-BOE-0x095f\nModel: BOE 0x095f\nProfile ID: icc-edid-boe\n\nDevice ID: xrandr-Dell-U2720Q\nModel: Dell U2720Q\nProfile ID: icc-srgb\n",
    );
    runner.add(
        "colormgr get-profiles",
        0,
        "Profile ID: icc-edid-boe\nTitle: BOE factory\n\nProfile ID: icc-srgb\nTitle: sRGB\n",
    );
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
    runner.add("bluetoothctl devices Paired", 0, "Device 58:18:62:AA:BB:CC WH-1000XM4\n");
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
    panic!("the display/audio engine did not settle");
}

fn running_state() -> (Arc<ScriptRunner>, DisplayAudio) {
    let runner = fixture();
    let mut state = DisplayAudio::new(runner.clone());
    settle(&mut state);
    (runner, state)
}

#[test]
fn parses_wlr_outputs_and_capabilities() {
    let monitors = parse_wlr_randr(WLR_JSON);
    assert_eq!(monitors.len(), 2);
    let laptop = &monitors[0];
    assert_eq!(laptop.resolution(), "2880×1800");
    assert!((laptop.refresh() - 60.0).abs() < 0.01);
    assert!((laptop.scale - 1.5).abs() < 0.001);
    assert_eq!(laptop.vrr, Some(false));
    assert_eq!(monitors[1].vrr, Some(true));
    assert_eq!(laptop.hdr, None, "HDR must not be invented");
    assert_eq!(monitors[1].hdr, Some(false));
    assert!(laptop.internal() && !monitors[1].internal());
}

#[test]
fn parses_xrandr_primary_and_rates() {
    let monitors = parse_xrandr(XRANDR);
    assert_eq!(monitors.len(), 2);
    assert!(monitors[0].primary);
    assert_eq!(monitors[0].x, 0);
    assert_eq!(monitors[1].x, 1920);
    assert!((monitors[0].refresh() - 60.0).abs() < 0.01);
}

#[test]
fn display_change_requires_approval_and_verifies_readback() {
    let (runner, mut state) = running_state();
    let before = runner.calls().len();
    state.set_scale("HDMI-A-1", 1.25);
    assert!(state.pending.is_some());
    assert_eq!(runner.calls().len(), before, "nothing may run before approval");
    state.approve();
    settle(&mut state);
    let calls = runner.calls();
    assert!(calls.iter().any(|call| call.starts_with("wlr-randr --output HDMI-A-1") && call.contains("--scale 1.25")));
    assert!(calls.iter().any(|call| call.contains("--pos 1920,0")));
    assert!(state.confirm.is_some(), "a layout change arms the undo");
    assert!(state.last_verified.contains("HDMI-A-1"), "read-back is recorded");
}

#[test]
fn unconfirmed_layout_reverts_to_previous() {
    let (runner, mut state) = running_state();
    state.set_scale("HDMI-A-1", 1.25);
    state.approve();
    settle(&mut state);
    assert!(state.confirm.is_some());
    assert!(state.check_confirm(Instant::now() + Duration::from_secs(40)));
    settle(&mut state);
    assert!(state.confirm.is_none());
    let applied = runner
        .calls()
        .iter()
        .filter(|call| call.starts_with("wlr-randr --output"))
        .count();
    assert!(applied >= 4, "the apply and the undo both ran: {applied}");
    assert!(state.notice.as_deref().unwrap_or("").contains("Restored") || state.notice.as_deref().unwrap_or("").contains("restored"));
}

#[test]
fn offline_refuses_without_running_any_display_command() {
    let runner = Arc::new(ScriptRunner::new());
    let mut state = DisplayAudio::new(runner.clone());
    settle(&mut state);
    assert!(state.monitors.is_empty());
    assert!(state.sinks.is_empty());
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
    assert!(!runner.calls().iter().any(|call| call.starts_with("wlr-randr --output") || call.starts_with("xrandr --output")));
    assert!(state.notice.as_deref().unwrap_or("").contains("No display service"));
}

#[test]
fn audio_devices_streams_and_formats_parse() {
    let (_, state) = running_state();
    assert_eq!(state.sinks.len(), 2);
    assert_eq!(state.default_sink().unwrap().volume, 64);
    assert!(state.sinks.iter().any(|sink| sink.bluetooth && sink.description == "WH-1000XM4"));
    assert!(state.noise_source().is_some_and(|source| source.name == "rnnoise_source"));
    assert!(state.apps.iter().any(|app| app.name == "Firefox" && app.volume == 50));
    let card = state.cards.first().expect("card");
    assert_eq!(card.profiles.len(), 2);
    assert!(!card.profiles[1].available);
    assert_eq!(state.sample_rate, Some(48000));
    assert_eq!(state.sources.len(), 2);
}

#[test]
fn volume_and_routing_are_immediate_and_scoped() {
    let (runner, mut state) = running_state();
    state.set_volume(35);
    settle(&mut state);
    assert!(runner.calls().iter().any(|call| call.contains("pactl set-sink-volume") && call.contains("35%")));
    state.set_app_volume(72, 20);
    settle(&mut state);
    assert!(runner.calls().iter().any(|call| call == "pactl set-sink-input-volume 72 20%"));
    state.move_app(72, 1);
    settle(&mut state);
    assert!(runner.calls().iter().any(|call| call.starts_with("pactl move-sink-input 72 bluez_output")));
}

#[test]
fn profiles_and_graph_rate_need_approval() {
    let (runner, mut state) = running_state();
    let before = runner.calls().len();
    state.set_card_profile("alsa_card.pci-0000_00_1f.3", "output:hdmi-stereo");
    assert!(state.pending.is_some());
    assert_eq!(runner.calls().len(), before);
    state.approve();
    settle(&mut state);
    assert!(runner.calls().iter().any(|call| call == "pactl set-card-profile alsa_card.pci-0000_00_1f.3 output:hdmi-stereo"));
    state.set_sample_rate(96000);
    state.approve();
    settle(&mut state);
    assert!(runner.calls().iter().any(|call| call == "pw-metadata -n settings 0 clock.rate 96000"));
}

#[test]
fn noise_suppression_uses_an_existing_source() {
    let (runner, mut state) = running_state();
    state.set_noise_suppression(true);
    assert!(state.pending.is_some());
    state.approve();
    settle(&mut state);
    assert!(runner.calls().iter().any(|call| call == "pactl set-default-source rnnoise_source"));
}

#[test]
fn ai_proposes_but_never_applies() {
    let mut state = demo_display_audio();
    state.ask = "switch to my external monitor".into();
    state.ask();
    let answer = state.answer.clone().expect("answer");
    assert!(answer.headline.contains("HDMI-A-1") || answer.headline.contains("Dell"));
    assert!(answer.change.is_some());
    assert!(state.pending.is_none());
    state.ask = "use my headphones".into();
    state.ask();
    assert!(state.answer.as_ref().unwrap().headline.contains("WH-1000XM4"));
    state.accept_answer_change();
    assert!(state.pending.is_some());
}

#[test]
fn microphone_analysis_and_test_tone_are_real() {
    let loud: Vec<u8> = (0..96_000).flat_map(|_| 16_384i16.to_le_bytes()).collect();
    let result = analyze_pcm(&loud, 1.0, "fixture");
    assert!((result.peak_dbfs + 6.02).abs() < 0.1);
    assert_eq!(result.signal(), "signal detected");
    assert_eq!(analyze_pcm(&vec![0u8; 9600], 0.1, "fixture").signal(), "silent");
    let wav = test_tone_wav();
    assert!(wav.starts_with(b"RIFF") && &wav[8..12] == b"WAVE");
    assert_eq!(wav.len(), 44 + 48_000 * 4);
}

#[test]
fn saved_layouts_round_trip() {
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
    let text = std::fs::read_to_string(&path).expect("saved file");
    let _ = std::fs::remove_file(&path);
    let parsed = parse_saved_configs(&text);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].mode, "2560x1440");
    assert_eq!(parsed[0].transform, Transform::Right);
    assert_eq!(parsed[0].vrr, Some(true));
}

#[test]
fn xrandr_scale_is_refused_not_faked() {
    let runner = Arc::new(ScriptRunner::new());
    runner.add("xrandr --version", 0, "xrandr program version 1.5.2\n");
    runner.add("xrandr --query", 0, XRANDR);
    let mut state = DisplayAudio::new(runner.clone());
    settle(&mut state);
    assert_eq!(state.backend, aether_shell::display_audio::Backend::Xrandr);
    state.set_scale("HDMI-1", 1.5);
    settle(&mut state);
    assert!(state.pending.is_none());
    assert!(!runner.calls().iter().any(|call| call.contains("--scale")));
    assert!(state.notice.as_deref().unwrap_or("").contains("fractional scaling"));
}

#[test]
fn diagnostics_classify_overlap_mute_and_rate() {
    let mut state = demo_display_audio();
    let healthy = state.evaluate();
    assert!(healthy.iter().any(|check| check.id == "output" && check.status == DiagStatus::Pass));
    assert!(healthy.iter().any(|check| check.id == "rate" && check.status == DiagStatus::Pass));
    if let Some(sink) = state.sinks.iter_mut().find(|sink| sink.default) {
        sink.muted = true;
    }
    assert!(state.evaluate().iter().any(|check| check.id == "output" && check.status == DiagStatus::Warn));
    state.sinks[0].muted = false;
    state.monitors[1].x = 0;
    assert!(state.evaluate().iter().any(|check| check.id == "arrangement" && check.status == DiagStatus::Warn));
    state.sample_rate = Some(44100);
    assert!(state.evaluate().iter().any(|check| check.id == "rate" && check.status == DiagStatus::Warn));
}

#[test]
fn brightness_control_reads_the_backlight() {
    let (runner, mut state) = running_state();
    assert_eq!(state.brightness, Some(62));
    state.preview_brightness(40);
    assert_eq!(state.brightness, Some(40));
    state.commit_brightness();
    settle(&mut state);
    assert!(runner.calls().iter().any(|call| call == "brightnessctl set 40%"));
    assert_eq!(parse_brightnessctl("intel_backlight,backlight,620,62%,1000\n"), Some(62));
}
