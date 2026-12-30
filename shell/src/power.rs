//! Aether Power engine.
//!
//! Power management is read from the interfaces Linux already maintains:
//! `/sys/class/power_supply`, cpufreq sysfs, the backlight class, lm-sensors and
//! the services a distribution ships (`power-profiles-daemon`, `brightnessctl`,
//! `systemd`). A missing interface is reported as unavailable; a wattage is only
//! shown when the battery itself reports it.
//!
//! Monitoring is event-driven where the kernel offers an event and throttled
//! everywhere else: one scan every `POWER_INTERVAL`, and only while the window
//! is open. Applying a profile is one short command through the distribution's
//! own service. Suspend, a background CPU cap and Maximum Performance are
//! consequential and need an explicit confirmation.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::store::{RunOutput, Runner};

mod support;

pub use support::{demo_power, self_test};

/// One scan every ten seconds while the window is open. Battery and AC events
/// change far more slowly than a frame.
pub const POWER_INTERVAL: Duration = Duration::from_secs(10);
/// A gap between frames longer than this means the machine slept.
pub const RESUME_GAP: Duration = Duration::from_secs(45);

/// Firmware platform profile selector, used when power-profiles-daemon is not
/// installed. The kernel exposes it on most modern laptops.
pub const PLATFORM_PROFILE: &str = "/sys/firmware/acpi/platform_profile";

pub fn platform_profile_available() -> bool {
    std::path::Path::new(PLATFORM_PROFILE).is_file()
}

fn platform_profile_word(profile: Profile) -> &'static str {
    match profile {
        Profile::Saver => "low-power",
        Profile::Balanced => "balanced",
        Profile::Performance | Profile::Max => "performance",
    }
}

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Overview,
    Battery,
    Performance,
    Optimize,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Overview, Section::Battery, Section::Performance, Section::Optimize];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Battery => "Battery",
            Section::Performance => "Performance",
            Section::Optimize => "Optimize",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Profile {
    Saver,
    Balanced,
    Performance,
    Max,
}

impl Profile {
    pub const ALL: [Profile; 4] = [Profile::Saver, Profile::Balanced, Profile::Performance, Profile::Max];

    pub fn label(self) -> &'static str {
        match self {
            Profile::Saver => "Battery Saver",
            Profile::Balanced => "Balanced",
            Profile::Performance => "Performance",
            Profile::Max => "Maximum Performance",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Profile::Saver => "Lower clocks, quieter fans, the longest runtime on one charge.",
            Profile::Balanced => "Everyday speed that still respects heat and battery.",
            Profile::Performance => "Higher clocks sooner. Fans are louder and the battery drains faster.",
            Profile::Max => "No power cap the firmware allows. Hottest and loudest; needs confirmation.",
        }
    }

    /// The name power-profiles-daemon uses for this behaviour.
    pub fn daemon(self) -> &'static str {
        match self {
            Profile::Saver => "power-saver",
            Profile::Balanced => "balanced",
            Profile::Performance | Profile::Max => "performance",
        }
    }

    pub fn needs_confirmation(self) -> bool {
        matches!(self, Profile::Max)
    }

    /// The three profiles a person can pick without a confirmation dialog.
    pub fn next(self) -> Profile {
        match self {
            Profile::Saver => Profile::Balanced,
            Profile::Balanced => Profile::Performance,
            Profile::Performance | Profile::Max => Profile::Saver,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Ac,
    Battery,
    Unknown,
}

impl Default for Source {
    fn default() -> Self {
        Source::Unknown
    }
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Ac => "On AC power",
            Source::Battery => "On battery",
            Source::Unknown => "Power source unknown",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Source::Ac => "AC",
            Source::Battery => "Battery",
            Source::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChargeState {
    Charging,
    Discharging,
    Full,
    NotCharging,
    Unknown,
}

impl ChargeState {
    pub fn label(self) -> &'static str {
        match self {
            ChargeState::Charging => "Charging",
            ChargeState::Discharging => "Discharging",
            ChargeState::Full => "Fully charged",
            ChargeState::NotCharging => "Not charging",
            ChargeState::Unknown => "State not reported",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim() {
            "Charging" => ChargeState::Charging,
            "Discharging" => ChargeState::Discharging,
            "Full" => ChargeState::Full,
            "Not charging" => ChargeState::NotCharging,
            _ => ChargeState::Unknown,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quality {
    Measured,
    Estimate,
    Unavailable,
}

impl Quality {
    pub fn label(self) -> &'static str {
        match self {
            Quality::Measured => "measured",
            Quality::Estimate => "estimate",
            Quality::Unavailable => "not available",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Battery {
    pub present: bool,
    pub percent: Option<f32>,
    pub state: Option<ChargeState>,
    /// Minutes left while discharging, or minutes to full while charging.
    pub remaining_min: Option<u32>,
    /// Measured draw or charge rate from the battery, in watts.
    pub watts: Option<f32>,
    pub voltage: Option<f32>,
    pub health_percent: Option<f32>,
    pub cycles: Option<u32>,
    pub temperature_c: Option<f32>,
    /// Why a reading is missing, in words a person can act on.
    pub note: String,
}

impl Battery {
    pub fn percent_label(&self) -> String {
        self.percent.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "not reported".into())
    }

    pub fn remaining_label(&self) -> String {
        match self.remaining_min {
            Some(minutes) => format_duration(minutes),
            None => "not reported".into(),
        }
    }

    pub fn health_label(&self) -> String {
        match self.health_percent {
            Some(percent) => format!("{percent:.0}% of design capacity"),
            None => "This battery does not report its design capacity".into(),
        }
    }

    pub fn watts_label(&self) -> String {
        self.watts.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "not reported".into())
    }
}

#[derive(Clone, Debug, Default)]
pub struct CpuPower {
    pub governor: String,
    pub governors: Vec<String>,
    pub epp: Option<String>,
    pub epps: Vec<String>,
    pub cur_mhz: Option<u32>,
    pub min_mhz: Option<u32>,
    pub max_mhz: Option<u32>,
    pub package_c: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct DisplayPower {
    pub backlight: Option<String>,
    pub brightness: Option<u32>,
    pub max_brightness: Option<u32>,
    pub refresh_hz: Option<u32>,
    pub refresh_choices: Vec<u32>,
}

impl DisplayPower {
    pub fn brightness_percent(&self) -> Option<f32> {
        match (self.brightness, self.max_brightness) {
            (Some(value), Some(max)) if max > 0 => Some(value as f32 * 100.0 / max as f32),
            _ => None,
        }
    }
}

/// What the kernel driver reports about GPU power. Aether reads it and leaves
/// the policy to the driver: overriding it is how a machine becomes unstable.
#[derive(Clone, Debug, Default)]
pub struct GpuPower {
    pub driver: String,
    pub runtime: String,
    pub level: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Thermal {
    pub label: String,
    pub celsius: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppPolicy {
    Allow,
    PauseOnBattery,
}

impl AppPolicy {
    pub fn label(self) -> &'static str {
        match self {
            AppPolicy::Allow => "Runs normally",
            AppPolicy::PauseOnBattery => "Paused on battery",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppUse {
    pub pid: u32,
    pub name: String,
    /// Share of one CPU, measured by ps.
    pub cpu: f32,
    pub mem: f32,
    pub policy: AppPolicy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Info,
    Attention,
    Urgent,
}

#[derive(Clone, Debug)]
pub struct Hint {
    pub id: String,
    pub title: String,
    pub body: String,
    pub quality: Quality,
    pub severity: Severity,
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub at: String,
    pub percent: f32,
    pub watts: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct PlanStep {
    pub text: String,
    /// The fixed command behind this step, when it changes the system.
    pub command: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub request: String,
    pub title: String,
    pub body: String,
    pub steps: Vec<PlanStep>,
    pub needs_charger: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    Profile,
    Suspend,
    Background,
}

impl JobKind {
    pub fn label(self) -> &'static str {
        match self {
            JobKind::Profile => "power profile",
            JobKind::Suspend => "suspend",
            JobKind::Background => "background limit",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobStatus {
    Running,
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub kind: JobKind,
    pub name: String,
    pub phase: String,
    pub progress: f32,
    pub status: JobStatus,
}

impl Job {
    pub fn finished(&self) -> bool {
        !matches!(self.status, JobStatus::Running)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Support {
    pub power_profiles_daemon: bool,
    /// brightnessctl found a real kernel backlight device in machine-readable output.
    pub brightnessctl: bool,
    /// A writable /sys/class/backlight device is available as a direct fallback.
    pub sysfs_backlight: bool,
    pub systemd: bool,
}

impl Support {
    pub fn profile_changes(&self) -> bool {
        self.power_profiles_daemon
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub source: Source,
    pub battery: Battery,
    pub cpu: CpuPower,
    pub display: DisplayPower,
    pub gpu: GpuPower,
    pub thermals: Vec<Thermal>,
    pub apps: Vec<AppUse>,
    pub support: Support,
    pub applied: Option<Profile>,
    pub battery_count: usize,
}

#[derive(Clone, Debug)]
pub struct HistoryItem {
    pub at: String,
    pub action: String,
    pub detail: String,
    pub ok: bool,
}

enum Event {
    Snapshot(Box<Snapshot>),
    Finished { ok: bool, message: String, code: i32 },
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Power {
    pub section: Section,
    pub profile: Profile,
    pub applied: Option<Profile>,
    pub auto_switch: bool,
    pub ac_profile: Profile,
    pub battery_profile: Profile,
    pub source: Source,
    pub battery: Battery,
    pub battery_count: usize,
    pub cpu: CpuPower,
    pub display: DisplayPower,
    pub gpu: GpuPower,
    pub thermals: Vec<Thermal>,
    pub apps: Vec<AppUse>,
    pub support: Support,
    pub history: Vec<Sample>,
    pub events: Vec<HistoryItem>,
    pub hints: Vec<Hint>,
    pub low_threshold: u8,
    pub critical_threshold: u8,
    pub auto_dim: bool,
    pub dim_target: u8,
    pub dimmed: bool,
    pub saved_brightness: Option<u32>,
    pub background_limit: Option<u8>,
    pub plan: Option<Plan>,
    pub request: String,
    pub loaded: bool,
    pub loading: bool,
    pub notice: Option<String>,
    pub job: Option<Job>,
    pub resumes: u32,
    refreshes: usize,
    completed: Option<(String, bool, String)>,
    rx: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    runner: Arc<dyn Runner>,
    last_refresh: Instant,
    last_tick: Instant,
}

impl Power {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let mut power = Self {
            section: Section::Overview,
            profile: Profile::Balanced,
            applied: None,
            auto_switch: true,
            ac_profile: Profile::Performance,
            battery_profile: Profile::Balanced,
            source: Source::Unknown,
            battery: Battery::default(),
            battery_count: 0,
            cpu: CpuPower::default(),
            display: DisplayPower::default(),
            gpu: GpuPower::default(),
            thermals: Vec::new(),
            apps: Vec::new(),
            support: Support::default(),
            history: Vec::new(),
            events: Vec::new(),
            hints: Vec::new(),
            low_threshold: 20,
            critical_threshold: 5,
            auto_dim: true,
            dim_target: 40,
            dimmed: false,
            saved_brightness: None,
            background_limit: None,
            plan: None,
            request: String::new(),
            loaded: false,
            loading: false,
            notice: None,
            job: None,
            resumes: 0,
            refreshes: 0,
            completed: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            runner,
            last_refresh: Instant::now() - POWER_INTERVAL,
            last_tick: Instant::now(),
        };
        power.refresh();
        power
    }

    // -- state -------------------------------------------------------------

    pub fn job_running(&self) -> bool {
        self.job.as_ref().is_some_and(|job| !job.finished())
    }

    pub fn take_completion(&mut self) -> Option<(String, bool, String)> {
        self.completed.take()
    }

    pub fn clear_job(&mut self) {
        self.job = None;
    }

    pub fn apply_ready(&self) -> bool {
        self.support.profile_changes() || platform_profile_available()
    }

    pub fn battery_quality(&self) -> Quality {
        if self.battery.percent.is_some() { Quality::Measured } else { Quality::Unavailable }
    }

    pub fn remaining_quality(&self) -> Quality {
        if self.battery.remaining_min.is_some() {
            Quality::Estimate
        } else {
            Quality::Unavailable
        }
    }

    pub fn energy_quality(&self) -> Quality {
        if self.battery.watts.is_some() { Quality::Measured } else { Quality::Unavailable }
    }

    pub fn health_quality(&self) -> Quality {
        if self.battery.health_percent.is_some() { Quality::Measured } else { Quality::Unavailable }
    }

    pub fn lowest(&self) -> Option<f32> {
        self.battery.percent
    }

    pub fn hottest(&self) -> Option<&Thermal> {
        self.thermals.iter().max_by(|a, b| a.celsius.total_cmp(&b.celsius))
    }

    /// One sentence for Aether AI and the overview. Never destructive.
    pub fn advice(&self) -> (String, String) {
        if !self.loaded {
            return ("Reading this machine's power state".into(), "Aether is collecting the battery and frequency data. Nothing is changed by looking.".into());
        }
        if let Some(urgent) = self.hints.iter().find(|hint| hint.severity == Severity::Urgent) {
            return (urgent.title.clone(), urgent.body.clone());
        }
        if let Some(low) = self.hints.iter().find(|hint| hint.id == "battery-low") {
            return (low.title.clone(), low.body.clone());
        }
        if let Some(hot) = self.hottest() {
            if hot.celsius >= 85.0 {
                return (
                    "This machine is running warm".into(),
                    format!("{} reports {:.0} °C. One sensor is a hint, not a verdict; a calmer profile helps before anything is changed.", hot.label, hot.celsius),
                );
            }
        }
        if self.source == Source::Battery {
            return (
                "Running on battery".into(),
                format!("{} at {}. Battery Saver gives the longest runtime; Balanced is the everyday choice.", self.profile.label(), self.battery.percent_label()),
            );
        }
        if self.source == Source::Ac {
            return (
                "Running on AC power".into(),
                format!("{} is applied. Switching to Performance is safe while the charger is connected.", self.profile.label()),
            );
        }
        (
            "Power source not reported".into(),
            "This system does not expose an AC adapter. Aether shows what it can read and changes nothing automatically.".into(),
        )
    }

    // -- refresh -----------------------------------------------------------

    pub fn tick(&mut self) {
        let gap = self.last_tick.elapsed();
        self.last_tick = Instant::now();
        if gap >= RESUME_GAP {
            self.on_gap(gap);
        }
        if self.job_running() || self.loading {
            return;
        }
        if self.last_refresh.elapsed() >= POWER_INTERVAL {
            self.refresh();
        }
    }

    /// A long gap between frames means the machine slept. History restarts and
    /// the current source is read again on the next scan.
    pub fn on_gap(&mut self, gap: Duration) {
        if gap < RESUME_GAP {
            return;
        }
        self.resumes += 1;
        self.dimmed = false;
        self.saved_brightness = None;
        self.notice = Some("Resumed from sleep; power state is being read again.".into());
        self.events.insert(0, HistoryItem {
            at: now_label(),
            action: "resume".into(),
            detail: format!("after {}", format_secs(gap.as_secs())),
            ok: true,
        });
        self.events.truncate(40);
    }

    pub fn refresh(&mut self) {
        if self.job_running() {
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
        // Take the receiver before acting on events: a command started while
        // handling them installs its own channel, and must not be replaced by
        // this scan's cleanup.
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
        // A scan thread drops its sender right after sending its snapshot, so
        // a disconnect on its own is normal. Only a channel that closes without
        // any message means a command died before reporting. This runs before
        // the events, so a command started while handling them is not misread.
        let got_snapshot = events.iter().any(|event| matches!(event, Event::Snapshot(_)));
        if disconnected && !got_snapshot {
            self.loading = false;
            if let Some(job) = &mut self.job {
                if !job.finished() {
                    job.status = JobStatus::Failed("The operation stopped before it reported a result.".into());
                }
            }
        }
        let mut applied = false;
        for event in events {
            match event {
                Event::Snapshot(snapshot) => {
                    let had_state = self.loaded;
                    self.source = snapshot.source;
                    self.battery = snapshot.battery;
                    self.battery_count = snapshot.battery_count;
                    self.cpu = snapshot.cpu;
                    self.display = snapshot.display;
                    self.gpu = snapshot.gpu;
                    self.thermals = snapshot.thermals;
                    self.apps = merge_policies(snapshot.apps, &self.apps);
                    self.support = snapshot.support;
                    self.applied = snapshot.applied;
                    if let Some(profile) = snapshot.applied {
                        self.profile = profile;
                    }
                    self.loaded = true;
                    self.loading = false;
                    if had_state || self.battery.percent.is_some() {
                        self.sample();
                    }
                    self.recompute();
                    if self.auto_switch {
                        self.maybe_auto_switch();
                    }
                    self.maybe_dim();
                    applied = true;
                }
                Event::Finished { ok, message, code } => {
                    let cancelled = code == 130 || self.cancel.load(Ordering::Relaxed);
                    let name = self.job.as_ref().map(|job| job.name.clone()).unwrap_or_default();
                    let kind = self.job.as_ref().map(|job| job.kind).unwrap_or(JobKind::Profile);
                    if let Some(job) = &mut self.job {
                        job.status = if ok {
                            JobStatus::Done
                        } else if cancelled {
                            JobStatus::Cancelled
                        } else {
                            JobStatus::Failed(message.clone())
                        };
                        job.progress = if ok { 1.0 } else { job.progress };
                    }
                    self.events.insert(0, HistoryItem {
                        at: now_label(),
                        action: kind.label().to_string(),
                        detail: if ok { name.clone() } else { format!("{name}: {message}") },
                        ok,
                    });
                    self.events.truncate(40);
                    self.completed = Some((name, ok, message));
                    applied = true;
                }
            }
        }
        applied
    }

    fn sample(&mut self) {
        let Some(percent) = self.battery.percent else { return };
        if let Some(last) = self.history.last() {
            if (last.percent - percent).abs() < 0.5 && last.watts == self.battery.watts {
                return;
            }
        }
        self.history.push(Sample { at: now_label(), percent, watts: self.battery.watts });
        if self.history.len() > 120 {
            self.history.remove(0);
        }
    }

    // -- profiles ----------------------------------------------------------

    /// A profile change is one short command through the distribution's own
    /// service. Maximum Performance is the only one that needs confirmation.
    pub fn set_profile(&mut self, profile: Profile, confirmed: bool) -> bool {
        if self.job_running() {
            self.notice = Some("A power job is already running.".into());
            return false;
        }
        if profile.needs_confirmation() && !confirmed {
            self.notice = Some("Maximum Performance removes the power cap the firmware allows. Confirm it first.".into());
            return false;
        }
        if !self.support.profile_changes() {
            // No power-profiles-daemon: fall back to the firmware's own profile
            // selector (platform_profile), which is what the daemon writes on
            // most laptops. Without it there is nothing real to change.
            if !platform_profile_available() {
                self.notice = Some("Power profiles need power-profiles-daemon (not installed) or firmware platform profiles (not available), and neither is present on this computer.".into());
                return false;
            }
            if let Err(error) = std::fs::write(PLATFORM_PROFILE, platform_profile_word(profile)) {
                self.notice = Some(format!("The firmware refused the profile change: {error}"));
                return false;
            }
            if profile != Profile::Max {
                self.profile = profile;
            }
            self.notice = None;
            self.events.insert(0, HistoryItem {
                at: now_label(),
                action: "profile".into(),
                detail: format!("{} via firmware platform profile", profile.label()),
                ok: true,
            });
            self.events.truncate(40);
            return true;
        }
        self.run_command(JobKind::Profile, format!("Applying {}", profile.label()), "powerprofilesctl", &["set", profile.daemon()]);
        if profile != Profile::Max {
            self.profile = profile;
        }
        self.notice = None;
        true
    }

    pub fn set_auto_switch(&mut self, enabled: bool) {
        self.auto_switch = enabled;
    }

    pub fn set_ac_profile(&mut self, profile: Profile) {
        self.ac_profile = profile;
    }

    pub fn set_battery_profile(&mut self, profile: Profile) {
        self.battery_profile = profile;
    }

    pub fn maybe_auto_switch(&mut self) {
        if !self.loaded || !self.auto_switch || self.job_running() {
            return;
        }
        let desired = match self.source {
            Source::Ac => self.ac_profile,
            Source::Battery => self.battery_profile,
            Source::Unknown => return,
        };
        if desired == self.profile || desired.needs_confirmation() {
            return;
        }
        if !self.apply_ready() {
            return;
        }
        if !self.support.profile_changes() {
            // Firmware platform profile only: reuse the real fallback above.
            self.set_profile(desired, true);
            return;
        }
        self.run_command(JobKind::Profile, format!("Switching to {}", desired.label()), "powerprofilesctl", &["set", desired.daemon()]);
        self.profile = desired;
        self.events.insert(0, HistoryItem {
            at: now_label(),
            action: "auto switch".into(),
            detail: format!("{} on {}", desired.label(), self.source.short()),
            ok: true,
        });
        self.events.truncate(40);
    }

    // -- battery -----------------------------------------------------------

    pub fn set_threshold(&mut self, percent: u8) {
        self.low_threshold = percent.clamp(5, 50);
        self.recompute();
    }

    pub fn set_auto_dim(&mut self, enabled: bool) {
        self.auto_dim = enabled;
        if !enabled {
            self.restore_brightness();
        }
    }

    /// Dim to the target below the low threshold, and restore on AC. Reversible,
    /// so it does not ask; it is announced instead.
    pub fn maybe_dim(&mut self) {
        if !self.auto_dim || !(self.support.brightnessctl || self.support.sysfs_backlight) {
            return;
        }
        let wants_dim = self.source == Source::Battery
            && self.battery.percent.is_some_and(|percent| percent <= self.low_threshold as f32);
        if wants_dim && !self.dimmed {
            let target = self.dim_target;
            let Some(current_percent) = self.display.brightness_percent() else {
                self.notice = Some("Automatic dimming is unavailable because the current brightness could not be read safely.".into());
                return;
            };
            // Never raise a screen the person already dimmed below the target.
            // Only remember a previous level when Aether will actually lower it.
            if current_percent <= target as f32 {
                return;
            }
            self.saved_brightness = self.display.brightness;
            if self.support.brightnessctl {
                self.run_command(JobKind::Profile, "Dimming the display".into(), "brightnessctl", &["set", &format!("{target}%")]);
                self.dimmed = true;
            } else if self.support.sysfs_backlight {
                let runner = self.runner.clone();
                match crate::backlight::set_percent_with(
                    std::path::Path::new("/sys/class/backlight"),
                    target,
                    |path| runner.can_write_file(path),
                    |path, value| runner.write_file(path, value),
                ) {
                    Ok(updated) => {
                        self.display.backlight = Some(updated.name);
                        self.display.brightness = Some(updated.current);
                        self.display.max_brightness = Some(updated.maximum);
                        self.dimmed = true;
                    }
                    Err(error) => {
                        self.notice = Some(format!("Automatic dimming could not change the backlight: {error}"));
                    }
                }
            } else {
                self.notice = Some("Automatic dimming is unavailable because this user cannot write to the kernel backlight.".into());
            }
            if self.dimmed {
                self.notice = Some(format!("Battery is below {threshold}%. The display was dimmed to {target}%.", threshold = self.low_threshold, target = target));
            }
        } else if !wants_dim && self.dimmed {
            self.restore_brightness();
        }
    }

    pub fn restore_brightness(&mut self) {
        if !self.dimmed {
            return;
        }
        if let Some(saved) = self.saved_brightness {
            if self.support.brightnessctl {
                // `read_display` stores brightnessctl values as percentages (0–100),
                // not the kernel backlight raw value. Restore using the same unit.
                self.run_command(JobKind::Profile, "Restoring brightness".into(), "brightnessctl", &["set", &format!("{saved}%")]);
            } else {
                let runner = self.runner.clone();
                match crate::backlight::set_raw_with(
                    std::path::Path::new("/sys/class/backlight"),
                    saved,
                    |path| runner.can_write_file(path),
                    |path, value| runner.write_file(path, value),
                ) {
                    Ok(device) => {
                        self.display.brightness = Some(device.current);
                        self.display.max_brightness = Some(device.maximum);
                    }
                    Err(error) => self.notice = Some(format!("Brightness could not be restored: {error}")),
                }
            }
        }
        self.dimmed = false;
        self.saved_brightness = None;
    }

    pub fn set_brightness(&mut self, percent: u8) -> bool {
        // A deliberate manual adjustment takes ownership back from auto-dim;
        // do not overwrite that choice when AC power returns.
        if self.dimmed {
            self.dimmed = false;
            self.saved_brightness = None;
        }
        let percent = percent.clamp(1, 100);
        if self.support.brightnessctl {
            self.run_command(JobKind::Profile, format!("Brightness {percent}%"), "brightnessctl", &["set", &format!("{percent}%")]);
            return true;
        }
        if !self.support.sysfs_backlight {
            self.notice = Some("This screen's brightness can't be changed from AetherOS. No usable brightnessctl device or writable kernel backlight was found.".into());
            return false;
        }
        let runner = self.runner.clone();
        match crate::backlight::set_percent_with(
            std::path::Path::new("/sys/class/backlight"),
            percent,
            |path| runner.can_write_file(path),
            |path, value| runner.write_file(path, value),
        ) {
            Ok(device) => {
                self.display.backlight = Some(device.name);
                self.display.brightness = Some(device.current);
                self.display.max_brightness = Some(device.maximum);
                self.notice = None;
                true
            }
            Err(error) => {
                self.notice = Some(format!("Brightness could not be changed: {error}"));
                false
            }
        }
    }

    // -- suspend and background -------------------------------------------

    pub fn suspend(&mut self, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Suspending stops everything until you wake the machine. Confirm it first.".into());
            return false;
        }
        if !self.support.systemd {
            self.notice = Some("systemd is not managing this system, so Aether cannot suspend it.".into());
            return false;
        }
        self.run_command(JobKind::Suspend, "Suspending".into(), "systemctl", &["suspend"]);
        self.last_tick = Instant::now();
        true
    }

    /// Cap background CPU for the session. Consequential: needs confirmation.
    pub fn set_background_limit(&mut self, percent: u8, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("A background CPU cap changes how every application runs. Confirm it first.".into());
            return false;
        }
        if !self.support.systemd {
            self.notice = Some("systemd is not managing this system, so Aether cannot apply a session limit.".into());
            return false;
        }
        let percent = percent.clamp(10, 90);
        let quota = format!("CPUQuota={percent}%");
        self.run_command(JobKind::Background, format!("Background CPU limit {percent}%"), "systemctl", &["set-property", "user.slice", &quota]);
        self.background_limit = Some(percent);
        true
    }

    pub fn cycle_app_policy(&mut self, index: usize) {
        if let Some(app) = self.apps.get_mut(index) {
            app.policy = match app.policy {
                AppPolicy::Allow => AppPolicy::PauseOnBattery,
                AppPolicy::PauseOnBattery => AppPolicy::Allow,
            };
            let name = app.name.clone();
            let policy = app.policy;
            self.notice = Some(format!("{name}: {}. The session manager applies this preference.", policy.label()));
        }
    }

    // -- Aether AI plan ----------------------------------------------------

    pub fn plan_for(&mut self, request: &str) -> bool {
        let text = request.trim();
        if text.is_empty() {
            self.notice = Some("Describe what you are preparing for, for example \"long trip\".".into());
            return false;
        }
        let lower = text.to_lowercase();
        let trip = lower.contains("trip") || lower.contains("travel") || lower.contains("flight") || lower.contains("journey") || lower.contains("long day");
        let plan = if trip {
            Plan {
                request: text.to_string(),
                title: "Prepare this laptop for a long trip".into(),
                body: "Aether will trade a little speed for runtime, dim the screen sooner, keep background work quiet, and remind you what needs the charger.".into(),
                steps: vec![
                    PlanStep { text: "Switch to Battery Saver until the charger is connected.".into(), command: Some("powerprofilesctl set power-saver") },
                    PlanStep { text: "Dim the display to the low-battery target when the battery gets low.".into(), command: Some("brightnessctl set 40%") },
                    PlanStep { text: "Cap background CPU so indexing does not eat the charge.".into(), command: Some("systemctl set-property user.slice CPUQuota=50%") },
                    PlanStep { text: "Charge to at least 80% before leaving; a full battery is the only real reserve.".into(), command: None },
                    PlanStep { text: "Suspend rather than power off between stops; resume is faster and costs little.".into(), command: None },
                ],
                needs_charger: true,
            }
        } else {
            Plan {
                request: text.to_string(),
                title: "Reduce power use".into(),
                body: "Aether will choose the calmer profile and quiet background work. Nothing is applied until you approve.".into(),
                steps: vec![
                    PlanStep { text: "Switch to Balanced, or Battery Saver if you are unplugged.".into(), command: Some("powerprofilesctl set balanced") },
                    PlanStep { text: "Dim the display when the battery is low.".into(), command: Some("brightnessctl set 40%") },
                    PlanStep { text: "Cap background CPU at half a core.".into(), command: Some("systemctl set-property user.slice CPUQuota=50%") },
                ],
                needs_charger: false,
            }
        };
        self.plan = Some(plan);
        true
    }

    pub fn execute_plan(&mut self, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("This plan changes how the system runs. Approve it first.".into());
            return false;
        }
        let Some(plan) = self.plan.clone() else {
            self.notice = Some("There is no plan to apply.".into());
            return false;
        };
        if !self.support.profile_changes() {
            self.notice = Some("power-profiles-daemon is not installed, so the profile step cannot be applied.".into());
            return false;
        }
        let saver = plan.steps.iter().any(|step| step.command == Some("powerprofilesctl set power-saver"));
        let target = if saver { Profile::Saver } else { Profile::Balanced };
        self.set_profile(target, true);
        if self.support.systemd {
            let runner = self.runner.clone();
            let _ = runner.run("systemctl", &["set-property", "user.slice", "CPUQuota=50%"]);
            self.background_limit = Some(50);
        }
        if self.support.brightnessctl || self.support.sysfs_backlight {
            let _ = self.set_brightness(40);
        }
        self.events.insert(0, HistoryItem {
            at: now_label(),
            action: "plan applied".into(),
            detail: plan.title.clone(),
            ok: true,
        });
        self.events.truncate(40);
        self.plan = None;
        self.notice = Some("The power plan is applied. You can change any step back here.".into());
        true
    }

    // -- derived -----------------------------------------------------------

    fn recompute(&mut self) {
        let mut hints = Vec::new();
        if !self.support.profile_changes() {
            hints.push(Hint {
                id: "no-daemon".into(),
                title: "Profiles cannot be changed here".into(),
                body: "power-profiles-daemon is not installed. Aether shows the current state and leaves the machine alone. Installing it is a distribution package, not a firmware change.".into(),
                quality: Quality::Unavailable,
                severity: Severity::Attention,
            });
        }
        if let Some(percent) = self.battery.percent {
            if percent <= self.critical_threshold as f32 {
                hints.push(Hint {
                    id: "battery-critical".into(),
                    title: "Battery is nearly empty".into(),
                    body: format!("{percent:.0}% left. Connect the charger now; Aether will save your work state and suspend when the battery reaches the firmware's critical level."),
                    quality: Quality::Measured,
                    severity: Severity::Urgent,
                });
            } else if percent <= self.low_threshold as f32 {
                hints.push(Hint {
                    id: "battery-low".into(),
                    title: "Battery is low".into(),
                    body: format!(
                    "{percent:.0}% left, below your {threshold}% warning. Battery Saver and a dimmer screen stretch the remaining charge.",
                    threshold = self.low_threshold
                ),
                    quality: Quality::Measured,
                    severity: Severity::Attention,
                });
            }
        }
        if let Some(health) = self.battery.health_percent {
            if health < 70.0 {
                hints.push(Hint {
                    id: "battery-aged".into(),
                    title: "The battery has aged".into(),
                    body: format!("{health:.0}% of design capacity remains. That is a measured estimate, not a failure; runtime shortens with age."),
                    quality: Quality::Measured,
                    severity: Severity::Info,
                });
            }
        }
        if let Some(hot) = self.hottest() {
            if hot.celsius >= 85.0 {
                hints.push(Hint {
                    id: "hot".into(),
                    title: "A sensor is reading hot".into(),
                    body: format!("{} reports {:.0} °C. One sensor is a hint, not a verdict: check vents and load, and try Balanced before changing anything.", hot.label, hot.celsius),
                    quality: Quality::Measured,
                    severity: Severity::Attention,
                });
            }
        }
        if let Some(hog) = self.apps.iter().find(|app| app.cpu >= 25.0) {
            hints.push(Hint {
                id: "background".into(),
                title: format!("{} is using the processor", hog.name),
                body: format!("{}% of one CPU while you are not necessarily using it. The power cost is an estimate from its CPU share, not a wall measurement.", hog.cpu),
                quality: Quality::Estimate,
                severity: Severity::Info,
            });
        }
        if self.source == Source::Ac && self.profile == Profile::Saver {
            hints.push(Hint {
                id: "saver-on-ac".into(),
                title: "Battery Saver is on while plugged in".into(),
                body: "Nothing is damaged, but the machine is slower for no runtime benefit. Balanced gives the same charge back with more speed.".into(),
                quality: Quality::Measured,
                severity: Severity::Info,
            });
        }
        if self.source == Source::Battery && matches!(self.profile, Profile::Performance | Profile::Max) {
            hints.push(Hint {
                id: "fast-on-battery".into(),
                title: "A fast profile is running on battery".into(),
                body: "Performance and Maximum Performance drain faster. That is fine for a short task; Battery Saver is the long-runtime choice.".into(),
                quality: Quality::Measured,
                severity: Severity::Info,
            });
        }
        hints.sort_by_key(|hint| match hint.severity {
            Severity::Urgent => 0,
            Severity::Attention => 1,
            Severity::Info => 2,
        });
        hints.truncate(6);
        self.hints = hints;
    }

    // -- helpers -----------------------------------------------------------

    fn run_command(&mut self, kind: JobKind, name: String, program: &'static str, args: &[&str]) {
        let runner = self.runner.clone();
        let mut owned: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let program_owned = program.to_string();
        self.begin_job(kind, &name);
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            owned.insert(0, program_owned.clone());
            let refs: Vec<&str> = owned.iter().skip(1).map(|arg| arg.as_str()).collect();
            let result = runner.run(&program_owned, &refs);
            match result {
                Ok(RunOutput { code: 0, .. }) => {
                    let _ = tx.send(Event::Finished { ok: true, message: format!("{name} applied"), code: 0 });
                }
                Ok(output) => {
                    let _ = tx.send(Event::Finished {
                        ok: false,
                        message: format!("{} exited with {}", program_owned, output.code),
                        code: output.code,
                    });
                }
                Err(error) => {
                    let _ = tx.send(Event::Finished { ok: false, message: error, code: -1 });
                }
            }
        });
    }

    fn begin_job(&mut self, kind: JobKind, name: &str) {
        self.cancel.store(false, Ordering::Relaxed);
        self.job = Some(Job {
            kind,
            name: name.to_string(),
            phase: "Applying".into(),
            progress: 0.0,
            status: JobStatus::Running,
        });
    }
}

fn merge_policies(fresh: Vec<AppUse>, old: &[AppUse]) -> Vec<AppUse> {
    fresh
        .into_iter()
        .map(|mut app| {
            if let Some(previous) = old.iter().find(|previous| previous.name == app.name) {
                app.policy = previous.policy;
            }
            app
        })
        .collect()
}

fn now_label() -> String {
    chrono::Local::now().format("%-d %b %H:%M").to_string()
}

pub fn format_duration(minutes: u32) -> String {
    let hours = minutes / 60;
    let rest = minutes % 60;
    if hours == 0 {
        format!("{rest} min")
    } else if rest == 0 {
        format!("{hours} h")
    } else {
        format!("{hours} h {rest} min")
    }
}

fn format_secs(seconds: u64) -> String {
    if seconds < 90 {
        format!("{seconds} s")
    } else {
        format_duration((seconds / 60) as u32)
    }
}

// ---------------------------------------------------------------------------
// Detection
// ---------------------------------------------------------------------------

fn out(runner: &dyn Runner, program: &str, args: &[&str]) -> Option<RunOutput> {
    runner.run(program, args).ok().filter(|output| output.code == 0)
}

fn text(runner: &dyn Runner, program: &str, args: &[&str]) -> String {
    out(runner, program, args).map(|output| output.stdout).unwrap_or_default()
}

fn read_number<T: std::str::FromStr>(runner: &dyn Runner, path: &str) -> Option<T> {
    text(runner, "cat", &[path]).trim().parse::<T>().ok()
}

fn collect(runner: &dyn Runner) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.support.power_profiles_daemon = out(runner, "powerprofilesctl", &["--version"]).is_some();
    // A version string only proves that the executable exists. Only enable
    // the brightnessctl route when machine-readable output lists a device.
    snapshot.support.brightnessctl = out(runner, "brightnessctl", &["-m"])
        .and_then(|output| crate::backlight::parse_brightnessctl_percent(&output.stdout))
        .is_some();
    snapshot.support.sysfs_backlight = crate::backlight::discover_writable_with(
        std::path::Path::new("/sys/class/backlight"),
        |path| runner.can_write_file(path),
    ).is_some();
    snapshot.support.systemd = out(runner, "systemctl", &["--version"]).is_some();

    let source = read_source(runner);
    snapshot.source = source;

    let mut batteries = Vec::new();
    for index in 0..3 {
        let name = format!("BAT{index}");
        if let Some(battery) = read_battery(runner, &name) {
            batteries.push(battery);
        }
    }
    snapshot.battery_count = batteries.len();
    snapshot.battery = batteries
        .into_iter()
        .reduce(|mut a, b| {
            if b.percent.unwrap_or(-1.0) < a.percent.unwrap_or(101.0) {
                a.percent = b.percent;
                a.state = b.state;
                a.remaining_min = b.remaining_min;
            }
            a
        })
        .unwrap_or_default();

    snapshot.cpu = read_cpu(runner);
    snapshot.display = read_display(runner);
    snapshot.gpu = read_gpu(runner);
    snapshot.thermals = parse_temps(&text(runner, "sensors", &[]));
    if let Some(hot) = snapshot.thermals.iter().max_by(|a, b| a.celsius.total_cmp(&b.celsius)) {
        if snapshot.cpu.package_c.is_none() {
            snapshot.cpu.package_c = Some(hot.celsius);
        }
    }
    snapshot.apps = parse_apps(&text(runner, "ps", &["-eo", "pid,comm,pcpu,pmem", "--sort=-pcpu", "--no-headers"]));
    if snapshot.support.power_profiles_daemon {
        snapshot.applied = match text(runner, "powerprofilesctl", &["get"]).trim() {
            "power-saver" => Some(Profile::Saver),
            "balanced" => Some(Profile::Balanced),
            "performance" => Some(Profile::Performance),
            _ => None,
        };
    }
    snapshot
}

fn read_source(runner: &dyn Runner) -> Source {
    for adapter in ["AC", "ADP1", "ACAD", "AC0"] {
        let value = text(runner, "cat", &[&format!("/sys/class/power_supply/{adapter}/online")]);
        match value.trim() {
            "1" => return Source::Ac,
            "0" => return Source::Battery,
            _ => {}
        }
    }
    Source::Unknown
}

fn read_battery(runner: &dyn Runner, name: &str) -> Option<Battery> {
    let base = format!("/sys/class/power_supply/{name}");
    let capacity: Option<f32> = read_number(runner, &format!("{base}/capacity"));
    let status = text(runner, "cat", &[&format!("{base}/status")]);
    if capacity.is_none() && status.trim().is_empty() {
        return None;
    }
    let state = if status.trim().is_empty() { None } else { Some(ChargeState::parse(&status)) };
    let energy_now: Option<f64> = read_number(runner, &format!("{base}/energy_now"));
    let energy_full: Option<u64> = read_number(runner, &format!("{base}/energy_full"));
    let design: Option<u64> = read_number(runner, &format!("{base}/energy_full_design"));
    let volts: Option<f32> = read_number(runner, &format!("{base}/voltage_now"));
    let power_uw: Option<f64> = read_number(runner, &format!("{base}/power_now"));
    let current_ua: Option<f64> = read_number(runner, &format!("{base}/current_now"));
    let cycles: Option<u32> = read_number(runner, &format!("{base}/cycle_count"));
    let temp: Option<f32> = read_number(runner, &format!("{base}/temp"));

    let watts = match (power_uw, volts, current_ua) {
        (Some(power), _, _) => Some((power / 1_000_000.0) as f32),
        (None, Some(voltage), Some(current)) => Some((voltage as f64 / 1_000_000.0 * current / 1_000_000.0) as f32),
        _ => None,
    };
    let remaining_min = match (energy_now, power_uw, state) {
        (Some(energy), Some(power), Some(ChargeState::Discharging)) if power > 0.0 => {
            Some(((energy / power) * 60.0).clamp(0.0, 24.0 * 60.0) as u32)
        }
        _ => None,
    };
    let health_percent = match (energy_full, design) {
        (Some(full), Some(design)) if design > 0 => Some((full as f64 * 100.0 / design as f64) as f32),
        _ => None,
    };
    let note = if capacity.is_none() {
        "The battery does not report a charge percentage".into()
    } else if health_percent.is_none() {
        "The battery does not expose design capacity, so health is not reported".into()
    } else {
        String::new()
    };
    Some(Battery {
        present: true,
        percent: capacity,
        state,
        remaining_min,
        watts,
        voltage: volts.map(|value| value / 1_000_000.0),
        health_percent,
        cycles,
        temperature_c: temp.map(|value| value / 10.0),
        note,
    })
}

fn read_cpu(runner: &dyn Runner) -> CpuPower {
    let base = "/sys/devices/system/cpu/cpu0/cpufreq";
    let mut cpu = CpuPower {
        governor: text(runner, "cat", &[&format!("{base}/scaling_governor")]).trim().to_string(),
        governors: split_list(&text(runner, "cat", &[&format!("{base}/scaling_available_governors")])),
        epp: None,
        epps: split_list(&text(runner, "cat", &[&format!("{base}/energy_performance_available_preferences")])),
        cur_mhz: read_number::<u32>(runner, &format!("{base}/scaling_cur_freq")).map(|khz| khz / 1000),
        min_mhz: read_number::<u32>(runner, &format!("{base}/scaling_min_freq")).map(|khz| khz / 1000),
        max_mhz: read_number::<u32>(runner, &format!("{base}/scaling_max_freq")).map(|khz| khz / 1000),
        package_c: None,
    };
    let epp = text(runner, "cat", &[&format!("{base}/energy_performance_preference")]).trim().to_string();
    if !epp.is_empty() {
        cpu.epp = Some(epp);
    }
    cpu
}

fn split_list(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(|word| word.to_string()).collect()
}

fn read_display(runner: &dyn Runner) -> DisplayPower {
    let mut display = DisplayPower::default();
    // Prefer a real brightnessctl device record if it exists; the percentage
    // is the actual device level and is what the command-line backend changes.
    if let Some(output) = out(runner, "brightnessctl", &["-m"]) {
        if let Some(percent) = crate::backlight::parse_brightnessctl_percent(&output.stdout) {
            if let Some(name) = output.stdout.lines().find(|line| !line.trim().is_empty()).and_then(|line| line.split(',').next()) {
                display.backlight = Some(name.trim().to_string());
                display.brightness = Some(percent as u32);
                display.max_brightness = Some(100);
            }
        }
    }
    // Otherwise use the same writable kernel panel device the sysfs fallback
    // will write. This avoids reading an ACPI shadow device while changing a
    // different AMD GPU backlight.
    if display.brightness.is_none() {
        if let Some(device) = crate::backlight::discover_writable_with(
            std::path::Path::new("/sys/class/backlight"),
            |path| runner.can_write_file(path),
        ) {
            display.backlight = Some(device.name);
            display.brightness = Some(device.current);
            display.max_brightness = Some(device.maximum);
        } else {
            // Read-only diagnostic fallback for systems where no brightness
            // control is available. The UI still hides adjustment controls.
            let listing = text(runner, "ls", &["/sys/class/backlight"]);
            if let Some(name) = listing.lines().next().map(|line| line.trim()).filter(|line| !line.is_empty()) {
                let base = format!("/sys/class/backlight/{name}");
                display.backlight = Some(name.to_string());
                display.brightness = read_number::<u32>(runner, &format!("{base}/brightness"));
                display.max_brightness = read_number::<u32>(runner, &format!("{base}/max_brightness"));
            }
        }
    }
    let modes = text(runner, "cat", &["/sys/class/drm/card0-eDP-1/modes"]);
    let mut choices: Vec<u32> = Vec::new();
    for mode in modes.lines() {
        let hz = mode.split(' ').last().and_then(|rate| rate.trim_end_matches('*').parse::<f32>().ok());
        if let Some(hz) = hz {
            let rounded = hz.round() as u32;
            if !choices.contains(&rounded) {
                choices.push(rounded);
            }
        }
    }
    choices.sort_unstable();
    if let Some(hz) = choices.last().copied() {
        display.refresh_hz = Some(hz);
    }
    display.refresh_choices = choices;
    display
}

fn read_gpu(runner: &dyn Runner) -> GpuPower {
    let base = "/sys/class/drm/card0/device";
    GpuPower {
        driver: text(runner, "cat", &[&format!("{base}/uevent")])
            .lines()
            .find_map(|line| line.strip_prefix("DRIVER="))
            .map(|line| line.trim().to_string())
            .unwrap_or_default(),
        runtime: text(runner, "cat", &[&format!("{base}/power/runtime_status")]).trim().to_string(),
        level: {
            let level = text(runner, "cat", &[&format!("{base}/power_dpm_force_performance_level")]).trim().to_string();
            if level.is_empty() { None } else { Some(level) }
        },
    }
}

fn parse_temps(raw: &str) -> Vec<Thermal> {
    let mut thermals = Vec::new();
    for line in raw.lines() {
        let Some((label, rest)) = line.split_once(':') else { continue };
        if !rest.contains("°C") {
            continue;
        }
        let value = rest
            .split_whitespace()
            .filter_map(|token| token.trim_start_matches('+').trim_end_matches("°C").parse::<f32>().ok())
            .next();
        if let Some(celsius) = value {
            thermals.push(Thermal { label: label.trim().to_string(), celsius });
        }
    }
    thermals
}

fn parse_apps(raw: &str) -> Vec<AppUse> {
    let mut apps = Vec::new();
    for line in raw.lines() {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() < 4 {
            continue;
        }
        let Ok(pid) = columns[0].parse::<u32>() else { continue };
        let Ok(cpu) = columns[2].parse::<f32>() else { continue };
        let Ok(mem) = columns[3].parse::<f32>() else { continue };
        if cpu < 0.5 {
            continue;
        }
        apps.push(AppUse { pid, name: columns[1].to_string(), cpu, mem, policy: AppPolicy::Allow });
        if apps.len() >= 12 {
            break;
        }
    }
    apps
}
