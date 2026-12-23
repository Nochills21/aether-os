//! Aether Display & Audio engine.
//!
//! Displays are read from the compositor the session already runs
//! (`wlr-randr` on wlroots Wayland, `xrandr` on X11), brightness from the
//! kernel backlight class through `brightnessctl`, colour management from
//! colord, and session policy from the desktop's own GSettings schemas.
//! Audio is read from PipeWire through its PulseAudio-compatible interface
//! (`pactl`), which is what PipeWire itself ships. A missing service is a
//! visible state; Aether never invents a monitor, a sink or a capability.
//!
//! Quick controls (volume, mute, output selection, brightness, night light) run
//! immediately because they are reversible and expected to feel direct.
//! Configuration changes (display layout, device profile, graph sample rate,
//! colour profile, session power policy, Bluetooth reconnect) become a
//! [`Pending`] request and only run after approval. Every completed command is
//! followed by a fresh read-back so the window reports hardware state, not the
//! state Aether asked for.
//!
//! A display mode change starts a twenty-second confirmation window. If nobody
//! confirms it — the usual symptom of an unreadable mode — the previous layout
//! is restored automatically. The last confirmed layout is saved as plain text
//! under the user's config directory.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::store::{RunOutput, Runner};

mod support;

#[allow(unused_imports)]
pub use support::{demo_display_audio, demo_no_support, self_test, ScriptRunner};

/// Read display and audio state every thirty seconds while the window is open.
pub const DISPLAY_AUDIO_INTERVAL: Duration = Duration::from_secs(30);
/// A gap between frames longer than this means the machine slept.
pub const RESUME_GAP: Duration = Duration::from_secs(45);
/// How long a new display layout has to be confirmed before it is reverted.
pub const CONFIRM_SECONDS: u64 = 20;

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Overview,
    Displays,
    Color,
    Audio,
    Mixing,
    Diagnostics,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::Overview,
        Section::Displays,
        Section::Color,
        Section::Audio,
        Section::Mixing,
        Section::Diagnostics,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Displays => "Displays",
            Section::Color => "Color & power",
            Section::Audio => "Audio",
            Section::Mixing => "Mixing",
            Section::Diagnostics => "Diagnostics",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Section::Overview => "What this machine is showing and playing, and the controls that change it.",
            Section::Displays => "Arrangement, resolution, refresh rate, scaling and orientation.",
            Section::Color => "Brightness, colour profiles, night light and what closing the lid does.",
            Section::Audio => "Outputs, inputs, volume, device profiles and Bluetooth audio.",
            Section::Mixing => "Per-application volume, routing, and the microphone Aether uses.",
            Section::Diagnostics => "Checks with the values they read, and the last verified changes.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Backend {
    #[default]
    None,
    WlrRandr,
    Xrandr,
}

impl Backend {
    pub fn label(self) -> &'static str {
        match self {
            Backend::None => "no display service",
            Backend::WlrRandr => "wlr-randr",
            Backend::Xrandr => "xrandr",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transform {
    Normal,
    Left,
    Right,
    Inverted,
}

impl Transform {
    pub const ALL: [Transform; 4] = [Transform::Normal, Transform::Left, Transform::Right, Transform::Inverted];

    pub fn label(self) -> &'static str {
        match self {
            Transform::Normal => "Normal",
            Transform::Left => "90° left",
            Transform::Right => "90° right",
            Transform::Inverted => "180°",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Transform::Normal => Transform::Left,
            Transform::Left => Transform::Inverted,
            Transform::Inverted => Transform::Right,
            Transform::Right => Transform::Normal,
        }
    }

    pub fn parse(value: &str) -> Self {
        let value = value.trim().to_ascii_lowercase();
        if value.contains("90") || value == "left" {
            Transform::Left
        } else if value.contains("270") || value == "right" {
            Transform::Right
        } else if value.contains("180") || value == "inverted" {
            Transform::Inverted
        } else {
            Transform::Normal
        }
    }

    /// wlr-randr accepts a rotation angle or `flipped-*`; Aether rotates only.
    pub fn wlr(self) -> &'static str {
        match self {
            Transform::Normal => "normal",
            Transform::Left => "90",
            Transform::Right => "270",
            Transform::Inverted => "180",
        }
    }

    pub fn xrandr(self) -> &'static str {
        match self {
            Transform::Normal => "normal",
            Transform::Left => "left",
            Transform::Right => "right",
            Transform::Inverted => "inverted",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh: f64,
    pub current: bool,
    pub preferred: bool,
}

impl DisplayMode {
    pub fn resolution(&self) -> String {
        format!("{}×{}", self.width, self.height)
    }

    pub fn label(&self) -> String {
        format!("{} · {:.0} Hz", self.resolution(), self.refresh)
    }

    pub fn key(&self) -> String {
        format!("{}x{}", self.width, self.height)
    }
}

#[derive(Clone, Debug)]
pub struct Monitor {
    pub connector: String,
    pub make: String,
    pub model: String,
    pub enabled: bool,
    pub primary: bool,
    pub modes: Vec<DisplayMode>,
    pub scale: f64,
    pub transform: Transform,
    pub x: i32,
    pub y: i32,
    /// `Some` only when the compositor reports adaptive sync at all.
    pub vrr: Option<bool>,
    /// `Some` only when the compositor reports HDR at all.
    pub hdr: Option<bool>,
}

impl Monitor {
    pub fn current_mode(&self) -> Option<&DisplayMode> {
        self.modes.iter().find(|mode| mode.current).or_else(|| self.modes.iter().find(|mode| mode.preferred))
    }

    pub fn resolution(&self) -> String {
        self.current_mode().map(DisplayMode::resolution).unwrap_or_else(|| "off".into())
    }

    pub fn refresh(&self) -> f64 {
        self.current_mode().map(|mode| mode.refresh).unwrap_or(0.0)
    }

    pub fn name(&self) -> String {
        if self.model.is_empty() {
            self.connector.clone()
        } else {
            format!("{} · {}", self.connector, self.model)
        }
    }

    pub fn internal(&self) -> bool {
        let lower = self.connector.to_ascii_lowercase();
        lower.starts_with("edp") || lower.starts_with("lvds") || lower.starts_with("dsi")
    }

    pub fn config(&self) -> DisplayConfig {
        DisplayConfig {
            connector: self.connector.clone(),
            enabled: self.enabled,
            mode: self.current_mode().map(DisplayMode::key).unwrap_or_else(|| self.resolution()),
            refresh: self.refresh(),
            scale: self.scale,
            transform: self.transform,
            x: self.x,
            y: self.y,
            primary: self.primary,
            vrr: self.vrr,
        }
    }

    pub fn resolutions(&self) -> Vec<String> {
        let mut seen = Vec::new();
        for mode in &self.modes {
            if !seen.contains(&mode.key()) {
                seen.push(mode.key());
            }
        }
        seen
    }

    pub fn refreshes(&self, resolution: &str) -> Vec<f64> {
        let mut rates: Vec<f64> = self
            .modes
            .iter()
            .filter(|mode| mode.key() == resolution)
            .map(|mode| mode.refresh)
            .collect();
        rates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        rates.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        rates
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayConfig {
    pub connector: String,
    pub enabled: bool,
    pub mode: String,
    pub refresh: f64,
    pub scale: f64,
    pub transform: Transform,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
    pub vrr: Option<bool>,
}

impl DisplayConfig {
    pub fn summary(&self) -> String {
        if !self.enabled {
            return format!("{} off", self.connector);
        }
        let mut text = format!("{} {} · {:.0} Hz · scale {}", self.connector, self.mode.replace('x', "×"), self.refresh, format_scale(self.scale));
        if self.transform != Transform::Normal {
            text.push_str(&format!(" · {}", self.transform.label()));
        }
        if self.primary {
            text.push_str(" · primary");
        }
        text
    }
}

pub fn format_scale(scale: f64) -> String {
    if (scale - 1.0).abs() < 0.001 {
        "100%".into()
    } else {
        format!("{:.0}%", scale * 100.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    Left,
    Right,
    Above,
    Below,
}

impl Placement {
    pub const ALL: [Placement; 4] = [Placement::Left, Placement::Right, Placement::Above, Placement::Below];

    pub fn label(self) -> &'static str {
        match self {
            Placement::Left => "Left of",
            Placement::Right => "Right of",
            Placement::Above => "Above",
            Placement::Below => "Below",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LidAction {
    Suspend,
    Hibernate,
    Ignore,
    Lock,
}

impl LidAction {
    pub const ALL: [LidAction; 4] = [LidAction::Suspend, LidAction::Hibernate, LidAction::Ignore, LidAction::Lock];

    pub fn label(self) -> &'static str {
        match self {
            LidAction::Suspend => "Suspend",
            LidAction::Hibernate => "Hibernate",
            LidAction::Ignore => "Keep running",
            LidAction::Lock => "Lock screen",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            LidAction::Suspend => "suspend",
            LidAction::Hibernate => "hibernate",
            LidAction::Ignore => "nothing",
            LidAction::Lock => "lock",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim().trim_matches('\'').trim_matches('"').to_ascii_lowercase();
        Self::ALL.into_iter().find(|action| action.key() == value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sink {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub volume: u8,
    pub muted: bool,
    pub default: bool,
    pub bluetooth: bool,
    pub channels: u8,
    pub rate: u32,
}

impl Sink {
    pub fn label(&self) -> String {
        if self.description.is_empty() {
            self.name.clone()
        } else {
            self.description.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceDevice {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub volume: u8,
    pub muted: bool,
    pub default: bool,
    pub bluetooth: bool,
    pub channels: u8,
    pub rate: u32,
    pub noise_suppressed: bool,
}

impl SourceDevice {
    pub fn label(&self) -> String {
        if self.description.is_empty() {
            self.name.clone()
        } else {
            self.description.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppStream {
    pub id: u32,
    pub name: String,
    pub sink: u32,
    pub volume: u8,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CardProfile {
    pub name: String,
    pub description: String,
    pub available: bool,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub name: String,
    pub description: String,
    pub active_profile: String,
    pub profiles: Vec<CardProfile>,
}

impl Card {
    pub fn current(&self) -> Option<&CardProfile> {
        self.profiles.iter().find(|profile| profile.active)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BluetoothDevice {
    pub mac: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IccProfile {
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorDevice {
    pub id: String,
    pub model: String,
    pub profile_id: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Support {
    pub wlr_randr: bool,
    pub xrandr: bool,
    pub brightness: bool,
    pub colord: bool,
    pub gsettings: bool,
    pub ambient_sensor: bool,
    pub pactl: bool,
    pub pipewire: bool,
    pub pw_metadata: bool,
    pub pw_record: bool,
    pub parecord: bool,
    pub pw_cat: bool,
    pub paplay: bool,
    pub bluetooth: bool,
}

impl Support {
    pub fn displays(&self) -> bool {
        self.wlr_randr || self.xrandr
    }
    pub fn audio(&self) -> bool {
        self.pactl
    }
    pub fn fractional_scale(&self) -> bool {
        self.wlr_randr
    }
    pub fn primary(&self) -> bool {
        self.xrandr
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiagStatus {
    Pass,
    Warn,
    Fail,
    Skip,
}

impl DiagStatus {
    pub fn label(self) -> &'static str {
        match self {
            DiagStatus::Pass => "Pass",
            DiagStatus::Warn => "Warn",
            DiagStatus::Fail => "Fail",
            DiagStatus::Skip => "Skipped",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Check {
    pub id: &'static str,
    pub label: String,
    pub status: DiagStatus,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MicResult {
    pub at: String,
    pub seconds: f32,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub tool: String,
}

impl MicResult {
    pub fn signal(&self) -> &'static str {
        if self.peak_dbfs > -1.0 {
            "clipping"
        } else if self.peak_dbfs > -45.0 {
            "signal detected"
        } else {
            "silent"
        }
    }
}

#[derive(Clone)]
pub struct AiAnswer {
    pub headline: String,
    pub body: String,
    pub evidence: Vec<String>,
    pub change: Option<Pending>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Display(Vec<DisplayConfig>),
    Revert(Vec<DisplayConfig>),
    Brightness(u8),
    Icc { device: String, profile: String, title: String },
    AdaptiveBrightness(bool),
    ScreenTimeout(u32),
    Lid(LidAction),
    SinkDefault(String),
    SourceDefault(String),
    SinkVolume(String, u8),
    SinkMute(String, bool),
    AppVolume { id: u32, volume: u8 },
    AppMute { id: u32, muted: bool },
    MoveApp { id: u32, sink: String },
    CardProfile { card: String, profile: String },
    SampleRate(u32),
    NoiseSuppression { on: bool, target: String, restore: String },
    BluetoothConnect(String),
}

impl Change {
    pub fn needs_approval(&self) -> bool {
        !matches!(
            self,
            Change::Brightness(_)
                | Change::SinkDefault(_)
                | Change::SourceDefault(_)
                | Change::SinkVolume(_, _)
                | Change::SinkMute(_, _)
                | Change::AppVolume { .. }
                | Change::AppMute { .. }
                | Change::MoveApp { .. }
        )
    }
}

#[derive(Clone)]
pub struct Pending {
    pub change: Change,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Debug)]
pub struct Confirm {
    pub previous: Vec<DisplayConfig>,
    pub next: Vec<DisplayConfig>,
    pub deadline: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verify {
    Display,
    Audio,
    Brightness,
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub backend: Backend,
    pub monitors: Vec<Monitor>,
    pub brightness: Option<u8>,
    pub color_devices: Vec<ColorDevice>,
    pub icc_profiles: Vec<IccProfile>,
    pub ambient: Option<bool>,
    pub screen_timeout: Option<u32>,
    pub lid: Option<LidAction>,
    pub sinks: Vec<Sink>,
    pub sources: Vec<SourceDevice>,
    pub apps: Vec<AppStream>,
    pub cards: Vec<Card>,
    pub paired: Vec<BluetoothDevice>,
    pub sample_rate: Option<u32>,
    pub server: String,
    pub support: Support,
    pub note: String,
}

struct Applied {
    previous: Vec<DisplayConfig>,
    next: Vec<DisplayConfig>,
    revert: bool,
}

enum Event {
    Snapshot(Box<Snapshot>),
    Done {
        ok: bool,
        message: String,
        verify: Verify,
        applied: Option<Box<Applied>>,
    },
    Mic(Result<MicResult, String>),
    Speaker(Result<String, String>),
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct DisplayAudio {
    pub section: Section,
    pub backend: Backend,
    pub monitors: Vec<Monitor>,
    pub draft: Vec<DisplayConfig>,
    pub saved: Vec<DisplayConfig>,
    pub brightness: Option<u8>,
    pub night_light: bool,
    pub color_devices: Vec<ColorDevice>,
    pub icc_profiles: Vec<IccProfile>,
    pub ambient: bool,
    pub screen_timeout: Option<u32>,
    pub lid: Option<LidAction>,
    pub sinks: Vec<Sink>,
    pub sources: Vec<SourceDevice>,
    pub apps: Vec<AppStream>,
    pub cards: Vec<Card>,
    pub paired: Vec<BluetoothDevice>,
    pub sample_rate: Option<u32>,
    pub server: String,
    pub support: Support,
    pub loaded: bool,
    pub loading: bool,
    pub captured: bool,
    pub pending: Option<Pending>,
    pub confirm: Option<Confirm>,
    pub notice: Option<String>,
    pub last_change: Option<String>,
    pub last_verified: String,
    pub log: Vec<String>,
    pub checks: Vec<Check>,
    pub last_scan: String,
    pub ask: String,
    pub answer: Option<AiAnswer>,
    pub mic: Option<MicResult>,
    pub mic_error: Option<String>,
    pub testing_mic: bool,
    pub testing_speaker: bool,
    pub resumes: u32,
    pub noise_previous: Option<String>,
    verify: Option<Verify>,
    rx: Option<Receiver<Event>>,
    runner: Arc<dyn Runner>,
    last_refresh: Instant,
    last_tick: Instant,
    refreshes: usize,
}

impl DisplayAudio {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let mut state = Self::blank(runner);
        state.saved = load_saved_configs();
        state.refresh();
        state
    }

    fn blank(runner: Arc<dyn Runner>) -> Self {
        Self {
            section: Section::Overview,
            backend: Backend::None,
            monitors: Vec::new(),
            draft: Vec::new(),
            saved: Vec::new(),
            brightness: None,
            night_light: false,
            color_devices: Vec::new(),
            icc_profiles: Vec::new(),
            ambient: false,
            screen_timeout: None,
            lid: None,
            sinks: Vec::new(),
            sources: Vec::new(),
            apps: Vec::new(),
            cards: Vec::new(),
            paired: Vec::new(),
            sample_rate: None,
            server: String::new(),
            support: Support::default(),
            loaded: false,
            loading: false,
            captured: false,
            pending: None,
            confirm: None,
            notice: None,
            last_change: None,
            last_verified: String::new(),
            log: Vec::new(),
            checks: Vec::new(),
            last_scan: String::new(),
            ask: String::new(),
            answer: None,
            mic: None,
            mic_error: None,
            testing_mic: false,
            testing_speaker: false,
            resumes: 0,
            noise_previous: None,
            verify: None,
            rx: None,
            runner,
            last_refresh: Instant::now() - DISPLAY_AUDIO_INTERVAL,
            last_tick: Instant::now(),
            refreshes: 0,
        }
    }

    // -- state -------------------------------------------------------------

    pub fn default_sink(&self) -> Option<&Sink> {
        self.sinks.iter().find(|sink| sink.default).or_else(|| self.sinks.first())
    }

    pub fn default_source(&self) -> Option<&SourceDevice> {
        self.sources.iter().find(|source| source.default).or_else(|| self.sources.first())
    }

    pub fn primary_monitor(&self) -> Option<&Monitor> {
        self.monitors.iter().find(|monitor| monitor.primary).or_else(|| self.monitors.iter().find(|monitor| monitor.enabled))
    }

    pub fn noise_source(&self) -> Option<&SourceDevice> {
        self.sources.iter().find(|source| source.noise_suppressed)
    }

    pub fn volume_label(&self) -> String {
        self.default_sink().map(|sink| format!("{}%", sink.volume)).unwrap_or_else(|| "no output".into())
    }

    pub fn brightness_label(&self) -> String {
        self.brightness.map(|value| format!("{value}%")).unwrap_or_else(|| "not reported".into())
    }

    pub fn monitor(&self, connector: &str) -> Option<&Monitor> {
        self.monitors.iter().find(|monitor| monitor.connector == connector)
    }

    pub fn draft_for(&self, connector: &str) -> Option<&DisplayConfig> {
        self.draft.iter().find(|config| config.connector == connector)
    }

    pub fn current_configs(&self) -> Vec<DisplayConfig> {
        self.monitors.iter().map(Monitor::config).collect()
    }

    pub fn layout_changed(&self) -> bool {
        if self.draft.len() != self.monitors.len() {
            return true;
        }
        self.draft.iter().any(|config| self.monitors.iter().find(|monitor| monitor.connector == config.connector).map(Monitor::config).as_ref() != Some(config))
    }

    pub fn confirm_remaining(&self, now: Instant) -> u64 {
        self.confirm
            .as_ref()
            .map(|confirm| confirm.deadline.saturating_duration_since(now).as_secs())
            .unwrap_or(0)
    }

    pub fn readback(&self) -> String {
        if !self.monitors.is_empty() {
            let displays: Vec<String> = self
                .monitors
                .iter()
                .filter(|monitor| monitor.enabled)
                .map(|monitor| format!("{} {} @ {:.0} Hz · {}", monitor.connector, monitor.resolution(), monitor.refresh(), format_scale(monitor.scale)))
                .collect();
            if !displays.is_empty() {
                return displays.join(" · ");
            }
        }
        match self.default_sink() {
            Some(sink) => format!("{} · {}%{}", sink.label(), sink.volume, if sink.muted { " muted" } else { "" }),
            None => "no state reported".into(),
        }
    }

    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    // -- reads -------------------------------------------------------------

    pub fn refresh(&mut self) {
        if self.loading {
            return;
        }
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        self.last_refresh = Instant::now();
        self.refreshes += 1;
        std::thread::spawn(move || {
            let snapshot = collect(runner.as_ref());
            let _ = tx.send(Event::Snapshot(Box::new(snapshot)));
        });
    }

    pub fn poll(&mut self) -> bool {
        let mut events: Vec<Event> = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = self.rx.take() {
            loop {
                match rx.try_recv() {
                    Ok(event) => events.push(event),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        self.rx = Some(rx);
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        let got_snapshot = events.iter().any(|event| matches!(event, Event::Snapshot(_)));
        if disconnected && !got_snapshot {
            self.loading = false;
            if self.notice.is_none() {
                self.notice = Some("The display and audio query stopped before it reported a result.".into());
            }
        }
        let mut changed = false;
        for event in events {
            match event {
                Event::Snapshot(snapshot) => {
                    self.apply(*snapshot);
                    changed = true;
                }
                Event::Done { ok, message, verify, applied } => {
                    self.loading = false;
                    self.notice = Some(message.clone());
                    if ok {
                        self.verify = Some(verify);
                        self.last_change = Some(format!("{} · {}", now_label(), message));
                        self.log.push(format!("{} {}", now_label(), message));
                        if self.log.len() > 24 {
                            self.log.remove(0);
                        }
                        if let Some(applied) = applied {
                            if applied.revert {
                                self.confirm = None;
                            } else {
                                self.confirm = Some(Confirm {
                                    previous: applied.previous.clone(),
                                    next: applied.next.clone(),
                                    deadline: Instant::now() + Duration::from_secs(CONFIRM_SECONDS),
                                });
                                self.notice = Some(format!("{message} — confirm this layout within {CONFIRM_SECONDS} seconds or Aether restores the previous one."));
                            }
                        }
                        self.refresh();
                    } else {
                        self.notice = Some(format!("Nothing changed. {message}"));
                    }
                    changed = true;
                }
                Event::Mic(result) => {
                    self.testing_mic = false;
                    match result {
                        Ok(mic) => {
                            self.mic_error = None;
                            self.mic = Some(mic);
                            self.log.push(format!("{} microphone test: {}", now_label(), self.mic.as_ref().map(|m| m.signal().to_string()).unwrap_or_default()));
                        }
                        Err(error) => {
                            self.mic = None;
                            self.mic_error = Some(error.clone());
                            self.notice = Some(error);
                        }
                    }
                    changed = true;
                }
                Event::Speaker(result) => {
                    self.testing_speaker = false;
                    match result {
                        Ok(message) => {
                            self.log.push(format!("{} {}", now_label(), message));
                            self.notice = Some(message);
                        }
                        Err(error) => self.notice = Some(error),
                    }
                    changed = true;
                }
            }
        }
        changed
    }

    fn apply(&mut self, snapshot: Snapshot) {
        self.backend = snapshot.backend;
        self.support = snapshot.support;
        if snapshot.backend != Backend::None {
            self.monitors = snapshot.monitors;
        }
        if self.pending.is_none() && self.confirm.is_none() {
            self.draft = self.current_configs();
        }
        if snapshot.brightness.is_some() {
            self.brightness = snapshot.brightness;
        }
        self.color_devices = snapshot.color_devices;
        self.icc_profiles = snapshot.icc_profiles;
        if snapshot.ambient.is_some() {
            self.ambient = snapshot.ambient.unwrap_or(false);
        }
        self.screen_timeout = snapshot.screen_timeout;
        self.lid = snapshot.lid;
        if self.support.pactl {
            self.sinks = snapshot.sinks;
            self.sources = snapshot.sources;
            self.apps = snapshot.apps;
            self.cards = snapshot.cards;
        }
        self.paired = snapshot.paired;
        self.sample_rate = snapshot.sample_rate;
        self.server = snapshot.server;
        self.loaded = true;
        self.loading = false;
        if let Some(verify) = self.verify.take() {
            self.last_verified = match verify {
                Verify::Display => self.readback(),
                Verify::Audio => self
                    .default_sink()
                    .map(|sink| format!("{} · {}% · {} ch @ {} Hz", sink.label(), sink.volume, sink.channels, sink.rate))
                    .unwrap_or_else(|| "no output reported".into()),
                Verify::Brightness => format!("backlight at {}", self.brightness_label()),
                Verify::Other => "state re-read".into(),
            };
            self.notice = Some(format!("{} · verified: {}", self.last_change.clone().unwrap_or_default(), self.last_verified));
        } else if !snapshot.note.is_empty() {
            self.notice = Some(snapshot.note);
        }
        if self.checks.is_empty() {
            self.checks = self.evaluate();
        }
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        let gap = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        if gap >= RESUME_GAP {
            self.resumes += 1;
            self.notice = Some("Resumed from sleep; displays and audio are being read again.".into());
            self.refresh();
            return;
        }
        self.check_confirm(now);
        if self.loading {
            return;
        }
        if self.last_refresh.elapsed() >= DISPLAY_AUDIO_INTERVAL {
            self.refresh();
        }
    }

    // -- confirmation and persistence -------------------------------------

    pub fn save_current_layout(&mut self) {
        let configs = self.current_configs();
        if configs.is_empty() {
            self.notice = Some("No display layout is reported, so there is nothing to save.".into());
            return;
        }
        save_configs(&configs);
        self.saved = configs;
        self.notice = Some("Current display layout saved.".into());
        self.log.push(format!("{} display layout saved", now_label()));
    }

    pub fn keep_settings(&mut self) {
        if let Some(confirm) = self.confirm.take() {
            save_configs(&confirm.next);
            self.saved = confirm.next;
            self.last_change = Some(format!("{} display layout confirmed", now_label()));
            self.notice = Some("Display layout confirmed and saved. Aether will offer it again next session.".into());
            self.log.push(format!("{} display layout confirmed", now_label()));
        }
    }

    pub fn revert_now(&mut self) {
        if let Some(confirm) = self.confirm.take() {
            self.run_now(Change::Revert(confirm.previous));
            self.notice = Some("Restoring the previous display layout.".into());
        }
    }

    pub fn check_confirm(&mut self, now: Instant) -> bool {
        let expired = self.confirm.as_ref().is_some_and(|confirm| now >= confirm.deadline);
        if expired {
            if let Some(confirm) = self.confirm.take() {
                self.notice = Some("The new display layout was not confirmed; the previous one is being restored.".into());
                self.log.push(format!("{} display layout reverted after {CONFIRM_SECONDS} s without confirmation", now_label()));
                self.run_now(Change::Revert(confirm.previous));
            }
        }
        expired
    }

    pub fn apply_saved(&mut self) {
        if self.saved.is_empty() {
            self.notice = Some("No saved display layout exists yet.".into());
            return;
        }
        let mut configs = self.saved.clone();
        for config in configs.iter_mut() {
            if let Some(monitor) = self.monitor(&config.connector).cloned() {
                if !monitor.modes.is_empty() && !monitor.modes.iter().any(|mode| mode.key() == config.mode) {
                    if let Some(mode) = monitor.current_mode() {
                        config.mode = mode.key();
                        config.refresh = mode.refresh;
                    }
                }
            }
        }
        self.draft = configs;
        self.queue_layout("Apply the saved layout?");
    }

    // -- display edits -----------------------------------------------------

    pub fn set_enabled(&mut self, connector: &str, on: bool) {
        if let Some(config) = self.draft.iter_mut().find(|config| config.connector == connector) {
            config.enabled = on;
            self.queue_layout("Change which displays are on?");
        }
    }

    pub fn set_mode(&mut self, connector: &str, mode: &str, refresh: f64) {
        if let Some(config) = self.draft.iter_mut().find(|config| config.connector == connector) {
            config.mode = mode.to_string();
            if refresh > 0.0 {
                config.refresh = refresh;
            }
            self.queue_layout("Change this display mode?");
        }
    }

    pub fn set_scale(&mut self, connector: &str, scale: f64) {
        if !self.support.fractional_scale() {
            self.notice = Some("This session does not report fractional scaling over its display interface.".into());
            return;
        }
        if let Some(config) = self.draft.iter_mut().find(|config| config.connector == connector) {
            config.scale = scale;
            self.queue_layout("Change this display scale?");
        }
    }

    pub fn set_transform(&mut self, connector: &str, transform: Transform) {
        if let Some(config) = self.draft.iter_mut().find(|config| config.connector == connector) {
            config.transform = transform;
            self.queue_layout("Rotate this display?");
        }
    }

    pub fn set_primary(&mut self, connector: &str) {
        if !self.support.primary() {
            self.notice = Some("This compositor has no primary-output concept; nothing was changed.".into());
            return;
        }
        for config in self.draft.iter_mut() {
            config.primary = config.connector == connector;
        }
        self.queue_layout("Change the primary display?");
    }

    pub fn set_vrr(&mut self, connector: &str, on: bool) {
        if let Some(config) = self.draft.iter_mut().find(|config| config.connector == connector) {
            if config.vrr.is_none() {
                self.notice = Some("This compositor does not report adaptive sync, so Aether does not expose it.".into());
                return;
            }
            config.vrr = Some(on);
            self.queue_layout("Change variable refresh rate?");
        }
    }

    pub fn place(&mut self, connector: &str, side: Placement) {
        let Some(primary) = self.primary_monitor().cloned() else { return };
        let primary_cfg = self.draft_for(&primary.connector).cloned().unwrap_or_else(|| primary.config());
        let Some(config) = self.draft.iter_mut().find(|config| config.connector == connector) else { return };
        let (width, height) = parse_mode(&config.mode).unwrap_or((1920, 1080));
        let scale = config.scale.max(0.1);
        let w = (width as f64 / scale).round() as i32;
        let h = (height as f64 / scale).round() as i32;
        let (pw, ph) = parse_mode(&primary_cfg.mode).unwrap_or((1920, 1080));
        let pscale = primary_cfg.scale.max(0.1);
        let pw = (pw as f64 / pscale).round() as i32;
        let ph = (ph as f64 / pscale).round() as i32;
        match side {
            Placement::Left => {
                config.x = primary_cfg.x - w;
                config.y = primary_cfg.y;
            }
            Placement::Right => {
                config.x = primary_cfg.x + pw;
                config.y = primary_cfg.y;
            }
            Placement::Above => {
                config.x = primary_cfg.x;
                config.y = primary_cfg.y - h;
            }
            Placement::Below => {
                config.x = primary_cfg.x;
                config.y = primary_cfg.y + ph;
            }
        }
        self.queue_layout("Move this display in the arrangement?");
    }

    pub fn reset_layout(&mut self) {
        self.draft = self.current_configs();
        self.pending = None;
        self.notice = Some("Draft reset to the layout the compositor reports.".into());
    }

    fn queue_layout(&mut self, title: &str) {
        let body = format!(
            "{} Aether applies the whole layout as one change, then keeps a {CONFIRM_SECONDS}-second undo. If you do not confirm, the previous layout returns.",
            self.layout_summary()
        );
        self.pending = Some(Pending { change: Change::Display(self.draft.clone()), title: title.into(), body });
        self.answer = None;
    }

    pub fn layout_summary(&self) -> String {
        let current = self.current_configs();
        let mut parts = Vec::new();
        for config in &self.draft {
            let before = current.iter().find(|item| item.connector == config.connector);
            if before != Some(config) {
                let detail = |config: &DisplayConfig| {
                    if !config.enabled {
                        "off".to_string()
                    } else {
                        format!("{} @ {:.0} Hz · scale {}", config.mode.replace('x', "×"), config.refresh, format_scale(config.scale))
                    }
                };
                parts.push(match before {
                    Some(before) => format!("{}: {} → {}", config.connector, detail(before), detail(config)),
                    None => format!("{}: new display", config.connector),
                });
            }
        }
        if parts.is_empty() {
            "The layout matches what the compositor already reports.".into()
        } else {
            parts.join("  ·  ")
        }
    }

    // -- approval ----------------------------------------------------------

    pub fn request(&mut self, change: Change) {
        if change.needs_approval() {
            self.pending = Some(describe(change));
            self.answer = None;
        } else {
            self.run_now(change);
        }
    }

    pub fn cancel_pending(&mut self) {
        let was_layout = self.pending.as_ref().is_some_and(|pending| matches!(pending.change, Change::Display(_)));
        self.pending = None;
        if was_layout {
            self.draft = self.current_configs();
        }
    }

    pub fn approve(&mut self) {
        let Some(pending) = self.pending.take() else { return };
        if self.loaded && !self.change_supported(&pending.change) {
            self.notice = Some(self.unsupported_reason(&pending.change));
            return;
        }
        let previous = self.current_configs();
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        std::thread::spawn(move || {
            match execute(runner.as_ref(), &pending.change) {
                Ok(message) => {
                    let applied = match &pending.change {
                        Change::Display(next) => Some(Box::new(Applied { previous, next: next.clone(), revert: false })),
                        Change::Revert(next) => Some(Box::new(Applied { previous: previous, next: next.clone(), revert: true })),
                        _ => None,
                    };
                    let verify = verify_for(&pending.change);
                    let _ = tx.send(Event::Done { ok: true, message, verify, applied });
                }
                Err(error) => {
                    let _ = tx.send(Event::Done { ok: false, message: error, verify: Verify::Other, applied: None });
                }
            }
        });
    }

    fn run_now(&mut self, change: Change) {
        if self.loaded && !self.change_supported(&change) {
            self.notice = Some(self.unsupported_reason(&change));
            return;
        }
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        std::thread::spawn(move || match execute(runner.as_ref(), &change) {
            Ok(message) => {
                let _ = tx.send(Event::Done { ok: true, message, verify: verify_for(&change), applied: None });
            }
            Err(error) => {
                let _ = tx.send(Event::Done { ok: false, message: error, verify: Verify::Other, applied: None });
            }
        });
    }

    fn change_supported(&self, change: &Change) -> bool {
        match change {
            Change::Display(_) | Change::Revert(_) => self.support.displays(),
            Change::Brightness(_) => self.support.brightness,
            Change::Icc { .. } => self.support.colord,
            Change::AdaptiveBrightness(_) => self.support.gsettings && self.support.ambient_sensor,
            Change::ScreenTimeout(_) | Change::Lid(_) => self.support.gsettings,
            Change::SinkDefault(_)
            | Change::SourceDefault(_)
            | Change::SinkVolume(_, _)
            | Change::SinkMute(_, _)
            | Change::AppVolume { .. }
            | Change::AppMute { .. }
            | Change::MoveApp { .. }
            | Change::CardProfile { .. } => self.support.pactl,
            Change::SampleRate(_) => self.support.pw_metadata,
            Change::NoiseSuppression { .. } => self.support.pactl && self.noise_source().is_some(),
            Change::BluetoothConnect(_) => self.support.bluetooth,
        }
    }

    fn unsupported_reason(&self, change: &Change) -> String {
        match change {
            Change::Display(_) | Change::Revert(_) => "No display service (wlr-randr or xrandr) answered, so the layout was not changed.".into(),
            Change::Brightness(_) => "This screen's brightness can't be changed from AetherOS, so nothing was changed.".into(),
            Change::Icc { .. } => "colord is not available, so no ICC profile was assigned.".into(),
            Change::AdaptiveBrightness(_) => "Adaptive brightness needs both an ambient light sensor and the desktop's power schema; one is missing.".into(),
            Change::ScreenTimeout(_) | Change::Lid(_) => "This desktop does not expose its session power settings through GSettings.".into(),
            Change::SampleRate(_) => "pw-metadata is not available, so the PipeWire graph rate was not changed.".into(),
            Change::NoiseSuppression { .. } => "No noise-suppressed PipeWire source was found, so the default input was not changed.".into(),
            Change::BluetoothConnect(_) => "bluetoothctl is not available, so the device was not contacted.".into(),
            _ => "PipeWire's PulseAudio interface (pactl) is not available, so nothing was changed.".into(),
        }
    }

    // -- quick controls ----------------------------------------------------

    pub fn set_brightness(&mut self, percent: u8) {
        let percent = percent.clamp(1, 100);
        self.brightness = Some(percent);
        self.run_now(Change::Brightness(percent));
    }

    /// Slider feedback while the thumb moves; no command is spawned per frame.
    pub fn preview_brightness(&mut self, percent: u8) {
        self.brightness = Some(percent.clamp(1, 100));
    }

    /// Apply the value the slider last previewed.
    pub fn commit_brightness(&mut self) {
        if let Some(percent) = self.brightness {
            self.run_now(Change::Brightness(percent));
        }
    }

    pub fn set_volume(&mut self, percent: u8) {
        let percent = percent.min(100);
        let Some(sink) = self.default_sink().cloned() else { return };
        if let Some(entry) = self.sinks.iter_mut().find(|entry| entry.id == sink.id) {
            entry.volume = percent;
            entry.muted = false;
        }
        self.run_now(Change::SinkVolume(sink.name, percent));
    }

    /// Slider feedback while the thumb moves; no command is spawned per frame.
    pub fn preview_volume(&mut self, percent: u8) {
        let percent = percent.min(100);
        let Some(sink) = self.default_sink().cloned() else { return };
        if let Some(entry) = self.sinks.iter_mut().find(|entry| entry.id == sink.id) {
            entry.volume = percent;
            entry.muted = false;
        }
    }

    /// Apply the volume the slider last previewed.
    pub fn commit_volume(&mut self) {
        if let Some(sink) = self.default_sink().cloned() {
            self.run_now(Change::SinkVolume(sink.name, sink.volume));
        }
    }

    pub fn toggle_mute(&mut self) {
        let Some(sink) = self.default_sink().cloned() else { return };
        let muted = !sink.muted;
        if let Some(entry) = self.sinks.iter_mut().find(|entry| entry.id == sink.id) {
            entry.muted = muted;
        }
        self.run_now(Change::SinkMute(sink.name, muted));
    }

    pub fn set_default_sink(&mut self, id: u32) {
        let Some(sink) = self.sinks.iter().find(|sink| sink.id == id).cloned() else { return };
        for entry in self.sinks.iter_mut() {
            entry.default = entry.id == id;
        }
        self.run_now(Change::SinkDefault(sink.name));
    }

    pub fn set_default_source(&mut self, id: u32) {
        let Some(source) = self.sources.iter().find(|source| source.id == id).cloned() else { return };
        for entry in self.sources.iter_mut() {
            entry.default = entry.id == id;
        }
        self.run_now(Change::SourceDefault(source.name));
    }

    pub fn next_sink(&mut self) {
        if self.sinks.len() < 2 {
            return;
        }
        let index = self.sinks.iter().position(|sink| sink.default).unwrap_or(0);
        let next = self.sinks[(index + 1) % self.sinks.len()].id;
        self.set_default_sink(next);
    }

    pub fn set_app_volume(&mut self, id: u32, percent: u8) {
        let percent = percent.min(100);
        if let Some(app) = self.apps.iter_mut().find(|app| app.id == id) {
            app.volume = percent;
            app.muted = false;
        }
        self.run_now(Change::AppVolume { id, volume: percent });
    }

    /// Slider feedback for an application stream while the thumb moves.
    pub fn preview_app_volume(&mut self, id: u32, percent: u8) {
        if let Some(app) = self.apps.iter_mut().find(|app| app.id == id) {
            app.volume = percent.min(100);
            app.muted = false;
        }
    }

    /// Apply the level the application slider last previewed.
    pub fn commit_app_volume(&mut self, id: u32) {
        if let Some(app) = self.apps.iter().find(|app| app.id == id).cloned() {
            self.run_now(Change::AppVolume { id, volume: app.volume });
        }
    }

    pub fn toggle_app_mute(&mut self, id: u32) {
        let Some(app) = self.apps.iter().find(|app| app.id == id).cloned() else { return };
        let muted = !app.muted;
        if let Some(entry) = self.apps.iter_mut().find(|entry| entry.id == id) {
            entry.muted = muted;
        }
        self.run_now(Change::AppMute { id, muted });
    }

    pub fn move_app(&mut self, id: u32, sink_id: u32) {
        let Some(sink) = self.sinks.iter().find(|sink| sink.id == sink_id).cloned() else { return };
        self.run_now(Change::MoveApp { id, sink: sink.name });
    }

    pub fn next_app_sink(&mut self, id: u32) {
        let Some(app) = self.apps.iter().find(|app| app.id == id).cloned() else { return };
        if self.sinks.len() < 2 {
            return;
        }
        let index = self.sinks.iter().position(|sink| sink.id == app.sink).unwrap_or(0);
        let next = self.sinks[(index + 1) % self.sinks.len()].id;
        self.move_app(id, next);
    }

    pub fn set_card_profile(&mut self, card: &str, profile: &str) {
        self.request(Change::CardProfile { card: card.to_string(), profile: profile.to_string() });
    }

    pub fn set_sample_rate(&mut self, rate: u32) {
        self.request(Change::SampleRate(rate));
    }

    pub fn set_noise_suppression(&mut self, on: bool) {
        let target = if on {
            self.noise_source().map(|source| source.name.clone())
        } else {
            self.noise_previous.clone()
        };
        let Some(target) = target else {
            self.notice = Some(if on {
                "No noise-suppressed source is reported, so the control is not offered.".into()
            } else {
                "The suppressed input was not selected by Aether, so there is nothing to restore.".into()
            });
            return;
        };
        let restore = self.default_source().map(|source| source.name.clone()).unwrap_or_default();
        if on {
            self.noise_previous = Some(restore.clone());
        }
        self.request(Change::NoiseSuppression { on, target, restore });
    }

    pub fn set_screen_timeout(&mut self, seconds: u32) {
        self.request(Change::ScreenTimeout(seconds));
    }

    pub fn set_lid(&mut self, action: LidAction) {
        self.request(Change::Lid(action));
    }

    pub fn set_adaptive_brightness(&mut self, on: bool) {
        self.request(Change::AdaptiveBrightness(on));
    }

    pub fn apply_icc(&mut self, device: &str, profile: &str, title: &str) {
        self.request(Change::Icc {
            device: device.to_string(),
            profile: profile.to_string(),
            title: title.to_string(),
        });
    }

    pub fn connect_bluetooth(&mut self, mac: &str) {
        self.request(Change::BluetoothConnect(mac.to_string()));
    }

    // -- tests -------------------------------------------------------------

    pub fn test_microphone(&mut self) {
        if self.testing_mic {
            return;
        }
        let program = if self.support.pw_record {
            "pw-record"
        } else {
            "parecord"
        };
        if !self.support.pw_record && !self.support.parecord {
            self.mic_error = Some("Neither pw-record nor parecord is installed, so the microphone cannot be recorded.".into());
            return;
        }
        self.testing_mic = true;
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let path = std::env::temp_dir().join(format!("aether-mic-{}.raw", std::process::id()));
            let cancel = Arc::new(AtomicBool::new(false));
            let stopper = cancel.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(2));
                stopper.store(true, Ordering::Relaxed);
            });
            let args: Vec<String> = if program == "pw-record" {
                vec!["--rate", "48000", "--channels", "1", "--format", "s16"]
                    .into_iter()
                    .map(str::to_string)
                    .chain(std::iter::once(path.to_string_lossy().to_string()))
                    .collect()
            } else {
                vec![
                    "--rate=48000".to_string(),
                    "--channels=1".to_string(),
                    "--format=s16le".to_string(),
                    "--file-format=raw".to_string(),
                    path.to_string_lossy().to_string(),
                ]
            };
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut read = 0usize;
            let result = runner.run_stream(program, &refs, &cancel, &mut |_| {
                read += 1;
            });
            let bytes = std::fs::read(&path).unwrap_or_default();
            let _ = std::fs::remove_file(&path);
            let outcome = match result {
                Ok(_) if bytes.len() >= 2 => Ok(analyze_pcm(&bytes, 2.0, program)),
                Ok(_) => Err(format!(
                    "{program} recorded no samples ({} output lines). Check the input device and its volume.",
                    read
                )),
                Err(error) => Err(error),
            };
            let _ = tx.send(Event::Mic(outcome));
        });
    }

    pub fn test_speaker(&mut self) {
        if self.testing_speaker {
            return;
        }
        let Some(sink) = self.default_sink().cloned() else {
            self.notice = Some("No output is available for a test tone.".into());
            return;
        };
        let program = if self.support.pw_cat { "pw-cat" } else { "paplay" };
        if !self.support.pw_cat && !self.support.paplay {
            self.notice = Some("Neither pw-cat nor paplay is installed, so no test tone can be played.".into());
            return;
        }
        self.testing_speaker = true;
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let path = std::env::temp_dir().join(format!("aether-test-tone-{}.wav", std::process::id()));
            if let Err(error) = std::fs::write(&path, test_tone_wav()) {
                let _ = tx.send(Event::Speaker(Err(format!("could not write the test tone: {error}"))));
                return;
            }
            let args: Vec<String> = if program == "pw-cat" {
                vec!["--playback".into(), "--target".into(), sink.name.clone(), path.to_string_lossy().to_string()]
            } else {
                vec![format!("--device={}", sink.name), path.to_string_lossy().to_string()]
            };
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let result = runner.run(program, &refs);
            let _ = std::fs::remove_file(&path);
            let outcome = match result {
                Ok(output) if output.code == 0 => Ok(format!("Played a 1-second 440 Hz tone on {}.", sink.label())),
                Ok(output) => Err(format!("{} could not play the tone: {}", program, first_line(&output.stderr))),
                Err(error) => Err(error),
            };
            let _ = tx.send(Event::Speaker(outcome));
        });
    }

    pub fn run_checks(&mut self) {
        self.checks = self.evaluate();
        self.last_scan = now_label();
    }

    // -- AI ----------------------------------------------------------------

    pub fn ask(&mut self) {
        let question = self.ask.trim().to_string();
        if question.is_empty() {
            return;
        }
        let lower = question.to_ascii_lowercase();
        self.answer = Some(self.answer_for(&lower));
    }

    pub fn accept_answer_change(&mut self) {
        if let Some(answer) = &self.answer {
            if let Some(change) = &answer.change {
                self.pending = Some(change.clone());
            }
        }
    }

    fn answer_for(&mut self, lower: &str) -> AiAnswer {
        if (lower.contains("switch") || lower.contains("use") || lower.contains("move"))
            && (lower.contains("monitor") || lower.contains("display") || lower.contains("screen"))
        {
            if let Some(monitor) = self
                .monitors
                .iter()
                .find(|monitor| !monitor.internal() && monitor.enabled)
                .or_else(|| self.monitors.iter().find(|monitor| !monitor.internal()))
                .cloned()
            {
                let mut config = monitor.config();
                config.enabled = true;
                if let Some(mode) = monitor.current_mode() {
                    config.mode = mode.key();
                    config.refresh = mode.refresh;
                }
                if let Some(primary) = self.primary_monitor().cloned() {
                    if primary.connector != monitor.connector {
                        let (pw, _) = parse_mode(&primary.config().mode).unwrap_or((1920, 1080));
                        let scale = primary.config().scale.max(0.1);
                        config.x = primary.config().x + (pw as f64 / scale).round() as i32;
                        config.y = primary.config().y;
                    }
                }
                let change = Change::Display(vec![config]);
                return AiAnswer {
                    headline: format!("Switch to {}", monitor.name()),
                    body: format!(
                        "{} is enabled at {} and placed to the right of the current primary display. Nothing changes until you approve, and the layout reverts automatically if it is not confirmed.",
                        monitor.connector,
                        monitor.resolution()
                    ),
                    evidence: vec![
                        format!("reported connector: {}", monitor.connector),
                        format!("reported mode: {} at {:.0} Hz", monitor.resolution(), monitor.refresh()),
                    ],
                    change: Some(describe(change)),
                };
            }
            return AiAnswer {
                headline: "No external display is connected".into(),
                body: "The compositor reports no connected external output. Plug the display in, then read the window again.".into(),
                evidence: self.monitors.iter().map(|monitor| format!("{}: {}", monitor.connector, monitor.resolution())).collect(),
                change: None,
            };
        }

        if lower.contains("headphone") || lower.contains("headset") || lower.contains("earbud") || lower.contains("bluetooth speaker") {
            if let Some(sink) = self
                .sinks
                .iter()
                .find(|sink| {
                    let text = format!("{} {}", sink.name, sink.description).to_ascii_lowercase();
                    text.contains("headphone") || text.contains("headset") || text.contains("bluez") || text.contains("bluetooth")
                })
                .cloned()
            {
                let change = Change::SinkDefault(sink.name.clone());
                return AiAnswer {
                    headline: format!("Use {}", sink.label()),
                    body: "This output is reported by PipeWire. Approving makes it the default for new streams; applications with their own chosen device can keep their route until moved in Mixing.".into(),
                    evidence: vec![format!("sink: {}", sink.name), format!("volume: {}%", sink.volume)],
                    change: Some(describe(change)),
                };
            }
            return AiAnswer {
                headline: "No headphones are reported".into(),
                body: "PipeWire lists no headphone or Bluetooth output. Connect the device first; Bluetooth audio appears as an output once the device connects.".into(),
                evidence: self.sinks.iter().map(|sink| sink.label()).collect(),
                change: None,
            };
        }

        if lower.contains("no sound") || lower.contains("not working") || lower.contains("can't hear") || lower.contains("cannot hear") {
            let mut evidence = Vec::new();
            if let Some(sink) = self.default_sink() {
                evidence.push(format!("default output: {} at {}%{}", sink.label(), sink.volume, if sink.muted { " (muted)" } else { "" }));
            } else {
                evidence.push("no output is reported".into());
            }
            evidence.push(format!("PipeWire/pactl: {}", if self.support.pactl { "present" } else { "missing" }));
            evidence.push(format!("graph rate: {}", self.sample_rate.map(|rate| format!("{rate} Hz")).unwrap_or_else(|| "not reported".into())));
            let body = match self.default_sink() {
                Some(sink) if sink.muted => "The default output is muted. Unmute it in Audio; no restart is needed.".to_string(),
                Some(sink) if sink.volume < 10 => format!("The default output is at {}%. Raise it in Audio or with the Control Center slider.", sink.volume),
                Some(_) => "The output is present and unmuted. If an application is silent, check its own stream volume in Mixing; PipeWire keeps per-application levels separate from the device level.".into(),
                None => "No output is reported. Without PipeWire's pactl interface, Aether cannot select or unmute a device.".into(),
            };
            return AiAnswer {
                headline: if self.default_sink().is_some_and(|sink| sink.muted) { "The output is muted".into() } else { "Audio state read".into() },
                body,
                evidence,
                change: None,
            };
        }

        if lower.contains("scale") || lower.contains("too big") || lower.contains("too small") || lower.contains("text") {
            if let Some(monitor) = self.primary_monitor().cloned() {
                let mut config = monitor.config();
                config.scale = if config.scale < 1.25 { 1.25 } else if config.scale < 1.5 { 1.5 } else { 1.0 };
                let label = format_scale(config.scale);
                let change = Change::Display(vec![config]);
                return AiAnswer {
                    headline: format!("Set {} scaling to {label}", monitor.connector),
                    body: if self.support.fractional_scale() {
                        "The compositor reports fractional scaling, so this is applied per output. Existing windows are re-laid out, and the layout reverts if it is not confirmed.".into()
                    } else {
                        "This session does not expose fractional scaling over its display interface, so approving will be refused rather than pretend it worked.".into()
                    },
                    evidence: vec![format!("reported scale: {}", format_scale(monitor.scale))],
                    change: Some(describe(change)),
                };
            }
        }

        if lower.contains("bright") || lower.contains("dim") {
            if let Some(brightness) = self.brightness {
                let target = if lower.contains("dim") || lower.contains("dark") {
                    brightness.saturating_sub(20).max(5)
                } else if lower.contains("brighter") || lower.contains("too dark") {
                    brightness.saturating_add(20).min(100)
                } else {
                    brightness
                };
                let change = Change::Brightness(target);
                return AiAnswer {
                    headline: format!("Set brightness to {target}%"),
                    body: "Brightness is the panel backlight, changed through brightnessctl. It is not colour temperature; night light is a compositor tint and is separate.".into(),
                    evidence: vec![format!("reported backlight: {brightness}%")],
                    change: Some(describe(change)),
                };
            }
        }

        AiAnswer {
            headline: "Display and audio state".into(),
            body: format!(
                "{} display{} and {} audio output{} are reported. Ask for a display switch, headphones, volume, scaling or a silent output and Aether will propose the change; hardware state is re-read after every operation.",
                self.monitors.len(),
                if self.monitors.len() == 1 { "" } else { "s" },
                self.sinks.len(),
                if self.sinks.len() == 1 { "" } else { "s" },
            ),
            evidence: {
                let mut evidence: Vec<String> = self
                    .monitors
                    .iter()
                    .map(|monitor| format!("{}: {} at {:.0} Hz", monitor.connector, monitor.resolution(), monitor.refresh()))
                    .collect();
                if let Some(sink) = self.default_sink() {
                    evidence.push(format!("default output: {} at {}%", sink.label(), sink.volume));
                }
                evidence
            },
            change: None,
        }
    }

    // -- diagnostics -------------------------------------------------------

    pub fn evaluate(&self) -> Vec<Check> {
        let mut checks = Vec::new();
        checks.push(if self.monitors.is_empty() {
            Check { id: "display", label: "Display".into(), status: DiagStatus::Fail, detail: "No display service reported any output.".into() }
        } else {
            Check {
                id: "display",
                label: "Display".into(),
                status: DiagStatus::Pass,
                detail: format!("{} output{} reported by {}.", self.monitors.len(), if self.monitors.len() == 1 { "" } else { "s" }, self.backend.label()),
            }
        });

        let enabled: Vec<&Monitor> = self.monitors.iter().filter(|monitor| monitor.enabled).collect();
        let overlap = enabled.iter().enumerate().find_map(|(index, a)| {
            let a_mode = a.current_mode();
            let (aw, ah) = (a_mode.map(|m| m.width).unwrap_or(0), a_mode.map(|m| m.height).unwrap_or(0));
            let ascale = a.scale.max(0.1);
            let aw = (aw as f64 / ascale).round() as i32;
            let ah = (ah as f64 / ascale).round() as i32;
            enabled.iter().skip(index + 1).find_map(|b| {
                let b_mode = b.current_mode();
                let bscale = b.scale.max(0.1);
                let bw = (b_mode.map(|m| m.width).unwrap_or(0) as f64 / bscale).round() as i32;
                let bh = (b_mode.map(|m| m.height).unwrap_or(0) as f64 / bscale).round() as i32;
                if aw > 0 && ah > 0 && b.x < a.x + aw && a.x < b.x + bw && b.y < a.y + ah && a.y < b.y + bh {
                    Some(format!("{} and {} overlap in the reported arrangement", a.connector, b.connector))
                } else {
                    None
                }
            })
        });
        checks.push(match overlap {
            Some(detail) => Check { id: "arrangement", label: "Arrangement".into(), status: DiagStatus::Warn, detail },
            None if enabled.len() > 1 => Check {
                id: "arrangement",
                label: "Arrangement".into(),
                status: DiagStatus::Pass,
                detail: format!("{} enabled outputs do not overlap.", enabled.len()),
            },
            None => Check { id: "arrangement", label: "Arrangement".into(), status: DiagStatus::Skip, detail: "Only one output is enabled.".into() },
        });

        let mut unsupported = Vec::new();
        for monitor in &self.monitors {
            if monitor.enabled {
                if let Some(mode) = monitor.current_mode() {
                    if !monitor.modes.iter().any(|candidate| candidate.key() == mode.key()) {
                        unsupported.push(monitor.connector.clone());
                    }
                }
            }
        }
        checks.push(if unsupported.is_empty() {
            Check { id: "modes", label: "Supported modes".into(), status: DiagStatus::Pass, detail: "Every enabled output is on a mode it reported.".into() }
        } else {
            Check { id: "modes", label: "Supported modes".into(), status: DiagStatus::Fail, detail: format!("{} is on a mode it did not list.", unsupported.join(", ")) }
        });

        checks.push(if self.support.fractional_scale() {
            Check { id: "scale", label: "Fractional scaling".into(), status: DiagStatus::Pass, detail: "The compositor reports scale per output; scaling is available for every display.".into() }
        } else if self.support.displays() {
            Check { id: "scale", label: "Fractional scaling".into(), status: DiagStatus::Skip, detail: "This display interface reports no per-output scale, so Aether does not expose it.".into() }
        } else {
            Check { id: "scale", label: "Fractional scaling".into(), status: DiagStatus::Skip, detail: "No display service.".into() }
        });

        checks.push(if self.support.pactl {
            Check { id: "audio", label: "Audio service".into(), status: DiagStatus::Pass, detail: format!("pactl reports {}.", if self.server.is_empty() { "an audio server" } else { self.server.as_str() }) }
        } else {
            Check { id: "audio", label: "Audio service".into(), status: DiagStatus::Fail, detail: "PipeWire's PulseAudio interface (pactl) did not answer.".into() }
        });

        checks.push(match self.default_sink() {
            None => Check { id: "output", label: "Default output".into(), status: DiagStatus::Skip, detail: "No output is reported.".into() },
            Some(sink) if sink.muted => Check { id: "output", label: "Default output".into(), status: DiagStatus::Warn, detail: format!("{} is muted.", sink.label()) },
            Some(sink) if sink.volume < 10 => Check { id: "output", label: "Default output".into(), status: DiagStatus::Warn, detail: format!("{} is at {}%.", sink.label(), sink.volume) },
            Some(sink) => Check { id: "output", label: "Default output".into(), status: DiagStatus::Pass, detail: format!("{} is active at {}%.", sink.label(), sink.volume) },
        });

        checks.push(match self.default_source() {
            None => Check { id: "input", label: "Default input".into(), status: DiagStatus::Skip, detail: "No input is reported.".into() },
            Some(source) if source.muted => Check { id: "input", label: "Default input".into(), status: DiagStatus::Warn, detail: format!("{} is muted.", source.label()) },
            Some(source) => Check { id: "input", label: "Default input".into(), status: DiagStatus::Pass, detail: format!("{} is active at {}%.", source.label(), source.volume) },
        });

        let format = match (self.sample_rate, self.default_sink()) {
            (Some(rate), Some(sink)) if sink.rate != 0 && sink.rate != rate => Check {
                id: "rate",
                label: "Sample rate".into(),
                status: DiagStatus::Warn,
                detail: format!("Graph runs at {rate} Hz while {} reports {} Hz; PipeWire resamples between them.", sink.label(), sink.rate),
            },
            (Some(rate), _) => Check { id: "rate", label: "Sample rate".into(), status: DiagStatus::Pass, detail: format!("PipeWire graph is {rate} Hz.") },
            (None, _) => Check { id: "rate", label: "Sample rate".into(), status: DiagStatus::Skip, detail: "pw-metadata is not available, so the graph rate is not reported.".into() },
        };
        checks.push(format);

        checks.push(match &self.mic {
            Some(mic) if mic.peak_dbfs > -1.0 => Check {
                id: "mic",
                label: "Microphone level".into(),
                status: DiagStatus::Warn,
                detail: format!("Last test clipped at {:.1} dBFS peak; lower the input gain.", mic.peak_dbfs),
            },
            Some(mic) if mic.peak_dbfs > -45.0 => Check {
                id: "mic",
                label: "Microphone level".into(),
                status: DiagStatus::Pass,
                detail: format!("Last test: {} at {:.1} dBFS peak.", mic.signal(), mic.peak_dbfs),
            },
            Some(mic) => Check {
                id: "mic",
                label: "Microphone level".into(),
                status: DiagStatus::Warn,
                detail: format!("Last test was silent ({:.1} dBFS peak); check the input device and gain.", mic.peak_dbfs),
            },
            None => Check { id: "mic", label: "Microphone level".into(), status: DiagStatus::Skip, detail: "No microphone test has run.".into() },
        });

        checks.push(match self.noise_source() {
            Some(source) => Check {
                id: "noise",
                label: "Noise suppression".into(),
                status: DiagStatus::Pass,
                detail: format!("PipeWire already provides {}; Aether can make it the default input.", source.label()),
            },
            None => Check {
                id: "noise",
                label: "Noise suppression".into(),
                status: DiagStatus::Skip,
                detail: "No filtered source is installed, so the control is not shown.".into(),
            },
        });

        if let Some(card) = self.cards.first() {
            let available = card.profiles.iter().filter(|profile| profile.available).count();
            checks.push(Check {
                id: "profiles",
                label: "Device profiles".into(),
                status: if available > 0 { DiagStatus::Pass } else { DiagStatus::Warn },
                detail: format!("{} lists {} available profile{}.", card.description, available, if available == 1 { "" } else { "s" }),
            });
        } else {
            checks.push(Check { id: "profiles", label: "Device profiles".into(), status: DiagStatus::Skip, detail: "No card is reported by pactl.".into() });
        }

        checks
    }

    pub fn diagnostic_summary(&self) -> String {
        let passed = self.checks.iter().filter(|check| check.status == DiagStatus::Pass).count();
        let warned = self.checks.iter().filter(|check| check.status == DiagStatus::Warn).count();
        let failed = self.checks.iter().filter(|check| check.status == DiagStatus::Fail).count();
        let skipped = self.checks.iter().filter(|check| check.status == DiagStatus::Skip).count();
        format!("{passed} passed · {warned} warnings · {failed} failed · {skipped} skipped")
    }
}


// ---------------------------------------------------------------------------
// Parsers
// ---------------------------------------------------------------------------

pub fn parse_wlr_randr(json: &str) -> Vec<Monitor> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str(json) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let connector = item.get("name")?.as_str()?.to_string();
            let modes: Vec<DisplayMode> = item
                .get("modes")
                .and_then(|modes| modes.as_array())
                .map(|modes| {
                    modes
                        .iter()
                        .filter_map(|mode| {
                            Some(DisplayMode {
                                width: mode.get("width")?.as_u64()? as u32,
                                height: mode.get("height")?.as_u64()? as u32,
                                refresh: mode.get("refresh").and_then(|value| value.as_f64()).unwrap_or(0.0) / 1000.0,
                                current: mode.get("current").and_then(|value| value.as_bool()).unwrap_or(false),
                                preferred: mode.get("preferred").and_then(|value| value.as_bool()).unwrap_or(false),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            let position = item.get("position");
            Some(Monitor {
                connector,
                make: item.get("make").and_then(|value| value.as_str()).unwrap_or("").to_string(),
                model: item.get("model").and_then(|value| value.as_str()).unwrap_or("").to_string(),
                enabled: item.get("enabled").and_then(|value| value.as_bool()).unwrap_or(true),
                primary: false,
                modes,
                scale: item.get("scale").and_then(|value| value.as_f64()).unwrap_or(1.0),
                transform: Transform::parse(item.get("transform").and_then(|value| value.as_str()).unwrap_or("normal")),
                x: position.and_then(|value| value.get("x")).and_then(|value| value.as_i64()).unwrap_or(0) as i32,
                y: position.and_then(|value| value.get("y")).and_then(|value| value.as_i64()).unwrap_or(0) as i32,
                vrr: item.get("adaptive_sync").and_then(|value| value.as_bool()),
                hdr: item.get("hdr").and_then(|value| value.as_bool()),
            })
        })
        .collect()
}

pub fn parse_xrandr(text: &str) -> Vec<Monitor> {
    let mut monitors: Vec<Monitor> = Vec::new();
    for line in text.lines() {
        if line.starts_with(' ') || line.starts_with('\t') {
            // Mode line for the monitor just parsed: `1920x1080  60.00*+ 59.94`
            let Some(monitor) = monitors.last_mut() else { continue };
            let fields: Vec<&str> = line.split_whitespace().collect();
            let Some(resolution) = fields.first() else { continue };
            let Some((width, height)) = resolution.split_once('x') else { continue };
            let Ok(width) = width.parse::<u32>() else { continue };
            let Ok(height) = height.parse::<u32>() else { continue };
            for field in fields.iter().skip(1) {
                let current = field.contains('*');
                let preferred = field.contains('+');
                let number: String = field.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                if let Ok(refresh) = number.parse::<f64>() {
                    if refresh > 0.0 && !monitor.modes.iter().any(|mode| mode.width == width && mode.height == height && (mode.refresh - refresh).abs() < 0.01) {
                        monitor.modes.push(DisplayMode { width, height, refresh, current, preferred });
                    }
                }
            }
            continue;
        }
        let mut fields = line.split_whitespace();
        let Some(connector) = fields.next() else { continue };
        let rest: Vec<&str> = fields.collect();
        if !rest.iter().any(|field| *field == "connected" || *field == "disconnected") {
            continue;
        }
        let connected = !rest.iter().any(|field| *field == "disconnected");
        let primary = rest.iter().any(|field| *field == "primary");
        let geometry = rest.iter().find(|field| parse_geometry(field).is_some());
        let (enabled, width, height, x, y) = match geometry.and_then(|field| parse_geometry(field)) {
            Some((width, height, x, y)) => (connected, width, height, x, y),
            None => (false, 0, 0, 0, 0),
        };
        let transform = rest
            .iter()
            .find_map(|field| field.strip_prefix('('))
            .map(Transform::parse)
            .unwrap_or(Transform::Normal);
        let mut monitor = Monitor {
            connector: connector.to_string(),
            make: String::new(),
            model: String::new(),
            enabled,
            primary,
            modes: Vec::new(),
            scale: 1.0,
            transform,
            x,
            y,
            vrr: None,
            hdr: None,
        };
        if enabled && width > 0 {
            monitor.modes.push(DisplayMode { width, height, refresh: 0.0, current: true, preferred: false });
        }
        monitors.push(monitor);
    }
    // xrandr lists modes after each output line; drop the placeholder refresh
    // once a real rate for that geometry is known.
    for monitor in monitors.iter_mut() {
        if let Some(placeholder) = monitor.modes.iter().position(|mode| mode.refresh == 0.0) {
            if let Some(real) = monitor.modes.iter().find(|mode| mode.current && mode.refresh > 0.0).cloned() {
                monitor.modes[placeholder] = real;
            }
        }
    }
    monitors
}

fn parse_geometry(token: &str) -> Option<(u32, u32, i32, i32)> {
    let plus = token.find('+')?;
    let (size, rest) = token.split_at(plus);
    let (width, height) = size.split_once('x')?;
    let (x, y) = rest[1..].split_once('+')?;
    Some((width.parse().ok()?, height.parse().ok()?, x.parse().ok()?, y.parse().ok()?))
}

pub fn parse_brightnessctl(output: &str) -> Option<u8> {
    crate::backlight::parse_brightnessctl_percent(output)
}

pub fn parse_pactl_info(text: &str) -> (String, String, String) {
    let mut sink = String::new();
    let mut source = String::new();
    let mut server = String::new();
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("Default Sink: ") {
            sink = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("Default Source: ") {
            source = value.trim().to_string();
        } else if let Some(value) = line.strip_prefix("Server Name: ") {
            server = value.trim().to_string();
        }
    }
    (sink, source, server)
}

fn pactl_blocks<'a>(text: &'a str, prefix: &str) -> Vec<Vec<&'a str>> {
    text.split("\n\n")
        .filter(|block| block.trim_start().starts_with(prefix))
        .map(|block| block.lines().collect())
        .collect()
}

fn first_percent(line: &str) -> Option<u8> {
    let index = line.find('%')?;
    let digits: String = line[..index]
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    digits.parse().ok()
}

fn parse_sample_spec(line: &str) -> (u8, u32) {
    let spec = line.split(':').nth(1).unwrap_or("").trim();
    let mut channels = 0;
    let mut rate = 0;
    for token in spec.split_whitespace() {
        if let Some(value) = token.strip_suffix("ch") {
            channels = value.parse().unwrap_or(0);
        } else if let Some(value) = token.strip_suffix("Hz") {
            rate = value.parse().unwrap_or(0);
        }
    }
    (channels, rate)
}

pub fn parse_sinks(text: &str, default: &str) -> Vec<Sink> {
    pactl_blocks(text, "Sink #")
        .into_iter()
        .filter_map(|block| {
            let mut id = 0;
            let mut name = String::new();
            let mut description = String::new();
            let mut volume = 0;
            let mut muted = false;
            let mut channels = 0;
            let mut rate = 0;
            for line in &block {
                let line = line.trim();
                if let Some(value) = line.strip_prefix("Sink #") {
                    id = value.parse().unwrap_or(0);
                } else if let Some(value) = line.strip_prefix("Name: ") {
                    name = value.to_string();
                } else if let Some(value) = line.strip_prefix("Description: ") {
                    description = value.to_string();
                } else if let Some(value) = line.strip_prefix("Mute: ") {
                    muted = value.trim() == "yes";
                } else if line.starts_with("Volume:") {
                    volume = first_percent(line).unwrap_or(0);
                } else if line.starts_with("Sample Specification:") {
                    let (c, r) = parse_sample_spec(line);
                    channels = c;
                    rate = r;
                }
            }
            let bluetooth = name.to_ascii_lowercase().contains("bluez") || description.to_ascii_lowercase().contains("bluetooth");
            Some(Sink { id, name: name.clone(), description, volume, muted, default: !default.is_empty() && name == default, bluetooth, channels, rate })
        })
        .collect()
}

pub fn parse_sources(text: &str, default: &str) -> Vec<SourceDevice> {
    pactl_blocks(text, "Source #")
        .into_iter()
        .filter_map(|block| {
            let mut id = 0;
            let mut name = String::new();
            let mut description = String::new();
            let mut volume = 0;
            let mut muted = false;
            let mut channels = 0;
            let mut rate = 0;
            for line in &block {
                let line = line.trim();
                if let Some(value) = line.strip_prefix("Source #") {
                    id = value.parse().unwrap_or(0);
                } else if let Some(value) = line.strip_prefix("Name: ") {
                    name = value.to_string();
                } else if let Some(value) = line.strip_prefix("Description: ") {
                    description = value.to_string();
                } else if let Some(value) = line.strip_prefix("Mute: ") {
                    muted = value.trim() == "yes";
                } else if line.starts_with("Volume:") {
                    volume = first_percent(line).unwrap_or(0);
                } else if line.starts_with("Sample Specification:") {
                    let (c, r) = parse_sample_spec(line);
                    channels = c;
                    rate = r;
                }
            }
            let lower = format!("{} {}", name.to_ascii_lowercase(), description.to_ascii_lowercase());
            Some(SourceDevice {
                id,
                name: name.clone(),
                description,
                volume,
                muted,
                default: !default.is_empty() && name == default,
                bluetooth: lower.contains("bluez") || lower.contains("bluetooth"),
                channels,
                rate,
                noise_suppressed: lower.contains("rnnoise") || lower.contains("noise suppression") || lower.contains("noise-suppression"),
            })
        })
        .collect()
}

pub fn parse_sink_inputs(text: &str, sinks: &[Sink]) -> Vec<AppStream> {
    pactl_blocks(text, "Sink Input #")
        .into_iter()
        .filter_map(|block| {
            let mut id = 0;
            let mut app = String::new();
            let mut binary = String::new();
            let mut sink = 0;
            let mut volume = 0;
            let mut muted = false;
            for line in &block {
                let trimmed = line.trim();
                if let Some(value) = trimmed.strip_prefix("Sink Input #") {
                    id = value.parse().unwrap_or(0);
                } else if let Some(value) = trimmed.strip_prefix("Sink: ") {
                    sink = value.parse().unwrap_or(0);
                } else if let Some(value) = trimmed.strip_prefix("Mute: ") {
                    muted = value.trim() == "yes";
                } else if trimmed.starts_with("Volume:") {
                    volume = first_percent(trimmed).unwrap_or(0);
                } else if let Some(value) = trimmed.strip_prefix("application.name = ") {
                    app = value.trim_matches('"').to_string();
                } else if let Some(value) = trimmed.strip_prefix("application.process.binary = ") {
                    binary = value.trim_matches('"').to_string();
                }
            }
            let name = if app.trim().is_empty() { binary } else { app };
            let _ = sinks;
            Some(AppStream { id, name: if name.is_empty() { "Unnamed stream".into() } else { name }, sink, volume, muted })
        })
        .collect()
}

pub fn parse_cards(text: &str) -> Vec<Card> {
    pactl_blocks(text, "Card #")
        .into_iter()
        .filter_map(|block| {
            let mut name = String::new();
            let mut description = String::new();
            let mut active = String::new();
            let mut profiles = Vec::new();
            let mut in_profiles = false;
            for line in &block {
                let trimmed = line.trim();
                if trimmed == "Profiles:" {
                    in_profiles = true;
                    continue;
                }
                if let Some(value) = trimmed.strip_prefix("Active Profile: ") {
                    active = value.to_string();
                    in_profiles = false;
                    continue;
                }
                if in_profiles {
                    if let Some((head, tail)) = trimmed.rsplit_once(" (sinks: ") {
                        if let Some((key, desc)) = head.rsplit_once(": ") {
                            profiles.push(CardProfile {
                                name: key.to_string(),
                                description: desc.to_string(),
                                available: tail.contains("available: yes"),
                                active: key == active,
                            });
                        }
                    }
                    continue;
                }
                if let Some(value) = trimmed.strip_prefix("Name: ") {
                    name = value.to_string();
                } else if let Some(value) = trimmed.strip_prefix("Description: ") {
                    description = value.to_string();
                }
            }
            for profile in profiles.iter_mut() {
                profile.active = profile.name == active;
            }
            Some(Card { name, description, active_profile: active, profiles })
        })
        .collect()
}

pub fn parse_bluetooth_devices(text: &str) -> Vec<BluetoothDevice> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("Device ")?;
            let (mac, name) = rest.split_once(' ')?;
            Some(BluetoothDevice { mac: mac.to_string(), name: name.trim().to_string() })
        })
        .collect()
}

pub fn parse_icc_profiles(text: &str) -> Vec<IccProfile> {
    text.split("\n\n")
        .filter_map(|block| {
            let mut id = String::new();
            let mut title = String::new();
            for line in block.lines() {
                if let Some(value) = line.trim().strip_prefix("Profile ID: ") {
                    id = value.trim().to_string();
                } else if let Some(value) = line.trim().strip_prefix("Title: ") {
                    title = value.trim().to_string();
                }
            }
            if id.is_empty() {
                None
            } else {
                Some(IccProfile { id, title: if title.is_empty() { "Untitled profile".into() } else { title } })
            }
        })
        .collect()
}

pub fn parse_color_devices(text: &str) -> Vec<ColorDevice> {
    text.split("\n\n")
        .filter_map(|block| {
            let mut id = String::new();
            let mut model = String::new();
            let mut profile = String::new();
            for line in block.lines() {
                if let Some(value) = line.trim().strip_prefix("Device ID: ") {
                    id = value.trim().to_string();
                } else if let Some(value) = line.trim().strip_prefix("Model: ") {
                    model = value.trim().to_string();
                } else if let Some(value) = line.trim().strip_prefix("Profile ID: ") {
                    profile = value.trim().to_string();
                }
            }
            if id.is_empty() {
                None
            } else {
                Some(ColorDevice { id, model: if model.is_empty() { "Display".into() } else { model }, profile_id: profile })
            }
        })
        .collect()
}

pub fn parse_screen_timeout(value: &str) -> Option<u32> {
    value.split_whitespace().find_map(|token| token.parse().ok())
}

pub fn parse_sample_rate(value: &str) -> Option<u32> {
    let start = value.find(|c: char| c.is_ascii_digit())?;
    let digits: String = value[start..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

pub fn parse_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

pub fn analyze_pcm(bytes: &[u8], seconds: f32, tool: &str) -> MicResult {
    let mut peak = 0i32;
    let mut sum = 0f64;
    let mut count = 0f64;
    for sample in bytes.chunks_exact(2) {
        let value = i16::from_le_bytes([sample[0], sample[1]]) as i32;
        peak = peak.max(value.abs());
        sum += (value as f64) * (value as f64);
        count += 1.0;
    }
    let peak_ratio = (peak as f64) / 32768.0;
    let rms_ratio = if count > 0.0 { (sum / count).sqrt() / 32768.0 } else { 0.0 };
    MicResult {
        at: now_label(),
        seconds,
        peak_dbfs: if peak_ratio > 0.0 { (20.0 * peak_ratio.log10()) as f32 } else { -120.0 },
        rms_dbfs: if rms_ratio > 0.0 { (20.0 * rms_ratio.log10()) as f32 } else { -120.0 },
        tool: tool.to_string(),
    }
}

/// A one-second 440 Hz stereo tone as a PCM WAV, written without a dependency.
pub fn test_tone_wav() -> Vec<u8> {
    const RATE: u32 = 48_000;
    const CHANNELS: u16 = 2;
    let frames = RATE as usize;
    let data_len = (frames * CHANNELS as usize * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&CHANNELS.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * CHANNELS as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(CHANNELS * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for frame in 0..frames {
        let envelope = (frame as f32 / RATE as f32 * std::f32::consts::PI).sin().abs().min(0.05) / 0.05;
        let sample = ((frame as f32 / RATE as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.28 * envelope * 32767.0) as i16;
        for _ in 0..CHANNELS {
            out.extend_from_slice(&sample.to_le_bytes());
        }
    }
    out
}

fn parse_mode(value: &str) -> Option<(u32, u32)> {
    let (width, height) = value.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

fn verify_for(change: &Change) -> Verify {
    match change {
        Change::Display(_) | Change::Revert(_) => Verify::Display,
        Change::Brightness(_) => Verify::Brightness,
        Change::SinkDefault(_)
        | Change::SourceDefault(_)
        | Change::SinkVolume(_, _)
        | Change::SinkMute(_, _)
        | Change::AppVolume { .. }
        | Change::AppMute { .. }
        | Change::MoveApp { .. }
        | Change::CardProfile { .. }
        | Change::SampleRate(_)
        | Change::NoiseSuppression { .. } => Verify::Audio,
        _ => Verify::Other,
    }
}

fn describe(change: Change) -> Pending {
    let (title, body) = match &change {
        Change::Display(_) => (
            "Apply this display layout?".into(),
            format!("Aether applies the whole layout in one step and keeps a {CONFIRM_SECONDS}-second undo. If the result is not confirmed, the previous layout is restored automatically."),
        ),
        Change::Revert(_) => (
            "Restore the previous display layout?".into(),
            "This is the automatic undo for a display change that was not confirmed.".into(),
        ),
        Change::Brightness(percent) => (
            format!("Set brightness to {percent}%?"),
            "The panel backlight is changed through brightnessctl; this does not affect colour temperature.".into(),
        ),
        Change::Icc { title, device, .. } => (
            format!("Assign “{title}” to {device}?"),
            "colord applies this ICC profile to the display. A profile that does not match the panel can tint it; you can assign another at any time.".into(),
        ),
        Change::AdaptiveBrightness(on) => (
            format!("Turn adaptive brightness {}?", if *on { "on" } else { "off" }),
            "This uses the desktop's power schema and the ambient light sensor it already reads. Aether does not poll the sensor.".into(),
        ),
        Change::ScreenTimeout(seconds) => (
            format!("Set the screen timeout to {}?", if *seconds == 0 { "never".to_string() } else { format!("{} minute{}", seconds / 60, if seconds / 60 == 1 { "" } else { "s" }) }),
            "This writes the desktop's idle-delay key, which its screen blanking already follows.".into(),
        ),
        Change::Lid(action) => (
            format!("When the lid closes: {}?", action.label()),
            "This writes both the AC and battery lid actions in the desktop power schema. Firmware policies can still override it.".into(),
        ),
        Change::SinkDefault(name) => (
            "Use this output for new audio?".into(),
            format!("pactl makes “{name}” the default sink. Streams that already chose a device keep their route until moved in Mixing."),
        ),
        Change::SourceDefault(name) => (
            "Use this input for new recordings?".into(),
            format!("pactl makes “{name}” the default source. Applications that hold a stream keep it until reopened."),
        ),
        Change::SinkVolume(name, percent) => (
            format!("Set “{name}” to {percent}%?"),
            "The device volume is changed on the server; per-application volumes are separate.".into(),
        ),
        Change::SinkMute(name, muted) => (
            format!("{} “{name}”?", if *muted { "Mute" } else { "Unmute" }),
            "The default output is muted or unmuted on the audio server.".into(),
        ),
        Change::AppVolume { volume, .. } => (
            format!("Set this application to {volume}%?"),
            "Only that application's stream changes; the device level and other applications keep theirs.".into(),
        ),
        Change::AppMute { muted, .. } => (
            format!("{} this application?", if *muted { "Mute" } else { "Unmute" }),
            "Only that application's stream is muted.".into(),
        ),
        Change::MoveApp { id, sink } => (
            "Move this application to another output?".into(),
            format!("Stream {id} is routed to “{sink}”. Other applications are not moved."),
        ),
        Change::CardProfile { card, profile } => (
            format!("Switch “{card}” to {profile}?"),
            "The device profile decides its connector layout, channel count and available sample rates. Audio on that card may stop briefly while it switches.".into(),
        ),
        Change::SampleRate(rate) => (
            format!("Set the PipeWire graph to {rate} Hz?"),
            "This changes the graph clock rate with pw-metadata. Devices whose own rate differs are resampled by PipeWire; it does not add a filter of its own.".into(),
        ),
        Change::NoiseSuppression { on, .. } => (
            if *on { "Use the noise-suppressed microphone?".into() } else { "Return to the normal microphone?".into() },
            "The filtered source is provided by the distribution's PipeWire graph; Aether only changes which source is the default. It does not load filters or add its own processing.".into(),
        ),
        Change::BluetoothConnect(mac) => (
            "Reconnect this Bluetooth device?".into(),
            format!("bluetoothctl connects {mac}. Audio from it appears as a PipeWire output once the device joins."),
        ),
    };
    Pending { change, title, body }
}

// ---------------------------------------------------------------------------
// Execution
// ---------------------------------------------------------------------------

fn execute(runner: &dyn Runner, change: &Change) -> Result<String, String> {
    match change {
        Change::Display(configs) => apply_displays(runner, configs, false),
        Change::Revert(configs) => apply_displays(runner, configs, true),
        Change::Brightness(percent) => {
            let percent = (*percent).clamp(1, 100);
            match run_checked(runner, "brightnessctl", &["set", &format!("{percent}%")]) {
                Ok(()) => Ok(format!("Brightness set to {percent}%")),
                Err(command_error) => match crate::backlight::set_percent_with(
                    std::path::Path::new("/sys/class/backlight"),
                    percent,
                    |path| runner.can_write_file(path),
                    |path, value| runner.write_file(path, value),
                ) {
                    Ok(device) => Ok(format!("Brightness set to {percent}% using the {} kernel backlight", device.name)),
                    Err(sysfs_error) => Err(format!("{command_error}; sysfs fallback: {sysfs_error}")),
                },
            }
        }
        Change::Icc { device, profile, title } => {
            run_checked(runner, "colormgr", &["device-add-profile", device, profile])?;
            Ok(format!("Assigned ICC profile “{title}”"))
        }
        Change::AdaptiveBrightness(on) => {
            run_checked(
                runner,
                "gsettings",
                &["set", "org.gnome.settings-daemon.plugins.power", "ambient-enabled", if *on { "true" } else { "false" }],
            )?;
            Ok(format!("Adaptive brightness {}", if *on { "enabled" } else { "disabled" }))
        }
        Change::ScreenTimeout(seconds) => {
            run_checked(
                runner,
                "gsettings",
                &["set", "org.gnome.desktop.session", "idle-delay", &format!("{seconds}")],
            )?;
            Ok(format!(
                "Screen timeout set to {}",
                if *seconds == 0 { "never".to_string() } else { format!("{} s", seconds) }
            ))
        }
        Change::Lid(action) => {
            run_checked(
                runner,
                "gsettings",
                &["set", "org.gnome.settings-daemon.plugins.power", "lid-close-ac-action", action.key()],
            )?;
            run_checked(
                runner,
                "gsettings",
                &["set", "org.gnome.settings-daemon.plugins.power", "lid-close-battery-action", action.key()],
            )?;
            Ok(format!("Lid close action set to {}", action.label()))
        }
        Change::SinkDefault(name) => {
            run_checked(runner, "pactl", &["set-default-sink", name])?;
            Ok(format!("Default output: {name}"))
        }
        Change::SourceDefault(name) => {
            run_checked(runner, "pactl", &["set-default-source", name])?;
            Ok(format!("Default input: {name}"))
        }
        Change::SinkVolume(name, percent) => {
            run_checked(runner, "pactl", &["set-sink-volume", name, &format!("{percent}%")])?;
            Ok(format!("“{name}” set to {percent}%"))
        }
        Change::SinkMute(name, muted) => {
            run_checked(runner, "pactl", &["set-sink-mute", name, if *muted { "1" } else { "0" }])?;
            Ok(format!("“{name}” {}", if *muted { "muted" } else { "unmuted" }))
        }
        Change::AppVolume { id, volume } => {
            run_checked(runner, "pactl", &["set-sink-input-volume", &id.to_string(), &format!("{volume}%")])?;
            Ok(format!("Application stream {id} set to {volume}%"))
        }
        Change::AppMute { id, muted } => {
            run_checked(runner, "pactl", &["set-sink-input-mute", &id.to_string(), if *muted { "1" } else { "0" }])?;
            Ok(format!("Application stream {id} {}", if *muted { "muted" } else { "unmuted" }))
        }
        Change::MoveApp { id, sink } => {
            run_checked(runner, "pactl", &["move-sink-input", &id.to_string(), sink])?;
            Ok(format!("Application stream {id} routed to {sink}"))
        }
        Change::CardProfile { card, profile } => {
            run_checked(runner, "pactl", &["set-card-profile", card, profile])?;
            Ok(format!("Profile {profile} selected on {card}"))
        }
        Change::SampleRate(rate) => {
            run_checked(runner, "pw-metadata", &["-n", "settings", "0", "clock.rate", &rate.to_string()])?;
            Ok(format!("PipeWire graph rate set to {rate} Hz"))
        }
        Change::NoiseSuppression { on, target, .. } => {
            run_checked(runner, "pactl", &["set-default-source", target])?;
            Ok(if *on { "Noise-suppressed input selected".into() } else { "Default input restored".into() })
        }
        Change::BluetoothConnect(mac) => {
            run_checked(runner, "bluetoothctl", &["connect", mac])?;
            Ok(format!("Requested a connection to {mac}"))
        }
    }
}

fn apply_displays(runner: &dyn Runner, configs: &[DisplayConfig], revert: bool) -> Result<String, String> {
    if configs.is_empty() {
        return Err("No display configuration was supplied.".into());
    }
    let wlr = runner.run("wlr-randr", &["--version"]).map(|output| output.code == 0).unwrap_or(false);
    let xrandr = !wlr && runner.run("xrandr", &["--version"]).map(|output| output.code == 0).unwrap_or(false);
    if !wlr && !xrandr {
        return Err("No display service (wlr-randr or xrandr) answered.".into());
    }
    let mut applied = Vec::new();
    for config in configs {
        let mut args: Vec<String> = vec!["--output".into(), config.connector.clone()];
        if !config.enabled {
            args.push("--off".into());
        } else if wlr {
            args.push("--mode".into());
            args.push(format!("{}@{}Hz", config.mode, refresh_text(config.refresh)));
            args.push("--scale".into());
            args.push(format!("{}", config.scale));
            args.push("--transform".into());
            args.push(config.transform.wlr().into());
            args.push("--pos".into());
            args.push(format!("{},{}", config.x, config.y));
            if let Some(vrr) = config.vrr {
                args.push("--adaptive-sync".into());
                args.push(if vrr { "enabled" } else { "disabled" }.into());
            }
        } else {
            args.push("--mode".into());
            args.push(config.mode.clone());
            if config.refresh > 0.0 {
                args.push("--rate".into());
                args.push(format!("{:.2}", config.refresh));
            }
            args.push("--pos".into());
            args.push(format!("{},{}", config.x, config.y));
            args.push("--rotate".into());
            args.push(config.transform.xrandr().into());
            if config.primary {
                args.push("--primary".into());
            }
        }
        let program = if wlr { "wlr-randr" } else { "xrandr" };
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        run_checked(runner, program, &refs)
            .map_err(|error| format!("{} {}: {}", config.connector, if config.enabled { "mode" } else { "disable" }, error))?;
        applied.push(config.summary());
    }
    let names: Vec<&str> = applied.iter().take(3).map(String::as_str).collect();
    Ok(format!(
        "{} display layout{}",
        if revert { "Restored the previous" } else { "Applied the" },
        if names.is_empty() { String::new() } else { format!(": {}", names.join("; ")) }
    ))
}

fn refresh_text(refresh: f64) -> String {
    if (refresh - refresh.round()).abs() < 0.01 {
        format!("{:.0}", refresh)
    } else {
        format!("{:.3}", refresh)
    }
}

fn run_checked(runner: &dyn Runner, program: &str, args: &[&str]) -> Result<(), String> {
    match runner.run(program, args) {
        Ok(output) if output.code == 0 => Ok(()),
        Ok(output) => {
            let detail = if output.stderr.trim().is_empty() { first_line(&output.stdout) } else { first_line(&output.stderr) };
            Err(format!("{program} exited {}: {}", output.code, if detail.is_empty() { "no detail" } else { detail.as_str() }))
        }
        Err(error) => Err(error),
    }
}

fn first_line(value: &str) -> String {
    value.lines().find(|line| !line.trim().is_empty()).unwrap_or("").trim().to_string()
}

// ---------------------------------------------------------------------------
// Collection
// ---------------------------------------------------------------------------

fn collect(runner: &dyn Runner) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.support.wlr_randr = ok(runner, "wlr-randr", &["--version"]);
    snapshot.support.xrandr = ok(runner, "xrandr", &["--version"]);
    snapshot.backend = if snapshot.support.wlr_randr {
        Backend::WlrRandr
    } else if snapshot.support.xrandr {
        Backend::Xrandr
    } else {
        Backend::None
    };
    if snapshot.support.wlr_randr {
        if let Ok(output) = runner.run("wlr-randr", &["--json"]) {
            snapshot.monitors = parse_wlr_randr(&output.stdout);
        }
    } else if snapshot.support.xrandr {
        if let Ok(output) = runner.run("xrandr", &["--query"]) {
            snapshot.monitors = parse_xrandr(&output.stdout);
        }
    }

    if let Ok(output) = runner.run("brightnessctl", &["-m"]) {
        if output.code == 0 {
            snapshot.brightness = crate::backlight::parse_brightnessctl_percent(&output.stdout);
            snapshot.support.brightness = snapshot.brightness.is_some();
        }
    }
    // Some AMD laptop backlights are exposed directly by the kernel even when
    // brightnessctl does not enumerate them. Fall back to the writable sysfs
    // class, and expose the slider only when that path can actually be opened.
    if !snapshot.support.brightness {
        if let Some(device) = crate::backlight::discover_with(
            std::path::Path::new("/sys/class/backlight"),
            |path| runner.can_write_file(path),
        ) {
            snapshot.brightness = Some(device.percent());
            snapshot.support.brightness = device.writable;
        }
    }

    snapshot.support.colord = ok(runner, "colormgr", &["--version"]);
    if snapshot.support.colord {
        if let Ok(output) = runner.run("colormgr", &["get-devices"]) {
            snapshot.color_devices = parse_color_devices(&output.stdout);
        }
        if let Ok(output) = runner.run("colormgr", &["get-profiles"]) {
            snapshot.icc_profiles = parse_icc_profiles(&output.stdout);
        }
    }

    let idle = runner.run("gsettings", &["get", "org.gnome.desktop.session", "idle-delay"]);
    if let Ok(output) = idle {
        if output.code == 0 {
            snapshot.support.gsettings = true;
            snapshot.screen_timeout = parse_screen_timeout(&output.stdout);
        }
    }
    snapshot.support.ambient_sensor = ambient_sensor_present();
    if snapshot.support.gsettings {
        if let Ok(output) = runner.run(
            "gsettings",
            &["get", "org.gnome.settings-daemon.plugins.power", "ambient-enabled"],
        ) {
            if output.code == 0 {
                snapshot.ambient = parse_bool(&output.stdout);
            }
        }
        if let Ok(output) = runner.run(
            "gsettings",
            &["get", "org.gnome.settings-daemon.plugins.power", "lid-close-ac-action"],
        ) {
            if output.code == 0 {
                snapshot.lid = LidAction::parse(&output.stdout);
            }
        }
    }

    snapshot.support.pipewire = ok(runner, "pipewire", &["--version"]);
    snapshot.support.pw_metadata = ok(runner, "pw-metadata", &["--version"]);
    snapshot.support.pw_record = ok(runner, "pw-record", &["--version"]);
    snapshot.support.parecord = ok(runner, "parecord", &["--version"]);
    snapshot.support.pw_cat = ok(runner, "pw-cat", &["--version"]);
    snapshot.support.paplay = ok(runner, "paplay", &["--version"]);
    snapshot.support.bluetooth = ok(runner, "bluetoothctl", &["--version"]);

    if let Ok(output) = runner.run("pactl", &["info"]) {
        if output.code == 0 {
            snapshot.support.pactl = true;
            let (default_sink, default_source, server) = parse_pactl_info(&output.stdout);
            snapshot.server = server;
            if let Ok(sinks) = runner.run("pactl", &["list", "sinks"]) {
                snapshot.sinks = parse_sinks(&sinks.stdout, &default_sink);
            }
            if let Ok(sources) = runner.run("pactl", &["list", "sources"]) {
                snapshot.sources = parse_sources(&sources.stdout, &default_source);
            }
            if let Ok(inputs) = runner.run("pactl", &["list", "sink-inputs"]) {
                snapshot.apps = parse_sink_inputs(&inputs.stdout, &snapshot.sinks);
            }
            if let Ok(cards) = runner.run("pactl", &["list", "cards"]) {
                snapshot.cards = parse_cards(&cards.stdout);
            }
        }
    }

    if snapshot.support.bluetooth {
        if let Ok(output) = runner.run("bluetoothctl", &["devices", "Paired"]) {
            snapshot.paired = parse_bluetooth_devices(&output.stdout);
        }
    }

    if snapshot.support.pw_metadata {
        if let Ok(output) = runner.run("pw-metadata", &["-n", "settings", "0", "clock.rate"]) {
            snapshot.sample_rate = parse_sample_rate(&output.stdout);
        }
    }

    if !snapshot.support.displays() && !snapshot.support.pactl {
        snapshot.note = "No display service and no PipeWire interface answered; the window shows nothing rather than guessing.".into();
    } else if !snapshot.support.displays() {
        snapshot.note = "No display service (wlr-randr or xrandr) answered; display controls are unavailable.".into();
    } else if !snapshot.support.pactl {
        snapshot.note = "PipeWire's PulseAudio interface (pactl) did not answer; audio controls are unavailable.".into();
    }
    snapshot
}

fn ok(runner: &dyn Runner, program: &str, args: &[&str]) -> bool {
    runner.run(program, args).map(|output| output.code == 0).unwrap_or(false)
}

fn ambient_sensor_present() -> bool {
    let Ok(entries) = std::fs::read_dir("/sys/bus/iio/devices") else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(devices) = std::fs::read_dir(entry.path()) else { continue };
        if devices.flatten().any(|device| {
            let name = device.file_name();
            let name = name.to_string_lossy();
            name.starts_with("in_illuminance")
        }) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Saved layouts
// ---------------------------------------------------------------------------

pub fn config_path() -> std::path::PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(|home| std::path::PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| std::env::temp_dir().join("aether-config"));
    base.join("aether").join("displays.conf")
}

pub fn parse_saved_configs(text: &str) -> Vec<DisplayConfig> {
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 8 {
                return None;
            }
            Some(DisplayConfig {
                connector: fields[0].to_string(),
                enabled: fields[1] == "enabled",
                mode: fields[2].to_string(),
                refresh: fields[3].parse().unwrap_or(60.0),
                scale: fields[4].parse().unwrap_or(1.0),
                transform: Transform::parse(fields[5]),
                x: fields[6].parse().unwrap_or(0),
                y: fields[7].parse().unwrap_or(0),
                primary: fields.get(8).is_some_and(|value| *value == "primary"),
                vrr: match fields.get(9) {
                    Some(&"on") => Some(true),
                    Some(&"off") => Some(false),
                    _ => None,
                },
            })
        })
        .collect()
}

pub fn save_configs_to(path: &std::path::Path, configs: &[DisplayConfig]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut text = String::from("# Aether display layout. Written after a confirmed change.\n");
    for config in configs {
        text.push_str(&format!(
            "{} {} {} {} {} {} {} {} {} {}\n",
            config.connector,
            if config.enabled { "enabled" } else { "disabled" },
            config.mode,
            config.refresh,
            config.scale,
            config.transform.wlr(),
            config.x,
            config.y,
            if config.primary { "primary" } else { "secondary" },
            match config.vrr {
                Some(true) => "on",
                Some(false) => "off",
                None => "-",
            }
        ));
    }
    let _ = std::fs::write(path, text);
}

fn save_configs(configs: &[DisplayConfig]) {
    save_configs_to(&config_path(), configs);
}

fn load_saved_configs() -> Vec<DisplayConfig> {
    std::fs::read_to_string(config_path())
        .map(|text| parse_saved_configs(&text))
        .unwrap_or_default()
}

fn now_label() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}
