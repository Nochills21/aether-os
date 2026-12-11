//! Aether Hardware engine.
//!
//! Hardware is read through the interfaces Linux already maintains: `/proc`,
//! `/sys`, and the tools a distribution ships (`lspci`, `lsusb`, `lsblk`,
//! `nmcli`, `rfkill`, `aplay`, `sensors`, `smartctl`). Nothing here writes to a
//! device. A missing tool is reported as "not available", never guessed.
//!
//! Detection is throttled: a refresh runs at most once every `REFRESH_INTERVAL`
//! and only while the window asks for it, so an idle dashboard does not keep
//! every sensor awake.
//!
//! Driver installation is limited to a small allowlist of packages that the
//! distribution ships in its own signed repositories, needs an explicit
//! confirmation, and never replaces a driver that is already working.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod support;

pub use support::{demo_hardware, self_test};

use crate::hardware_compat::{self, Level};
use crate::store::{RunOutput, Runner};

/// Monitoring cadence. Sensors are read on demand, not per frame.
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(5);

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Overview,
    Devices,
    Drivers,
    Diagnostics,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Overview, Section::Devices, Section::Drivers, Section::Diagnostics];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Devices => "Devices",
            Section::Drivers => "Drivers",
            Section::Diagnostics => "Diagnostics",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum DeviceClass {
    Cpu,
    Gpu,
    Memory,
    Storage,
    Motherboard,
    Display,
    Wifi,
    Bluetooth,
    Audio,
    Input,
    Usb,
    Battery,
    Network,
}

impl DeviceClass {
    pub const ALL: [DeviceClass; 13] = [
        DeviceClass::Cpu,
        DeviceClass::Gpu,
        DeviceClass::Memory,
        DeviceClass::Storage,
        DeviceClass::Motherboard,
        DeviceClass::Display,
        DeviceClass::Wifi,
        DeviceClass::Bluetooth,
        DeviceClass::Audio,
        DeviceClass::Input,
        DeviceClass::Usb,
        DeviceClass::Battery,
        DeviceClass::Network,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DeviceClass::Cpu => "Processor",
            DeviceClass::Gpu => "Graphics",
            DeviceClass::Memory => "Memory",
            DeviceClass::Storage => "Storage",
            DeviceClass::Motherboard => "Motherboard",
            DeviceClass::Display => "Displays",
            DeviceClass::Wifi => "Wi-Fi",
            DeviceClass::Bluetooth => "Bluetooth",
            DeviceClass::Audio => "Audio",
            DeviceClass::Input => "Keyboard and pointing",
            DeviceClass::Usb => "USB",
            DeviceClass::Battery => "Battery",
            DeviceClass::Network => "Network",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DriverState {
    Loaded,
    BuiltIn,
    Proprietary,
    Missing,
    Failed,
    Unknown,
}

impl DriverState {
    pub fn label(self) -> &'static str {
        match self {
            DriverState::Loaded => "driver loaded",
            DriverState::BuiltIn => "built into the kernel",
            DriverState::Proprietary => "proprietary driver",
            DriverState::Missing => "no driver",
            DriverState::Failed => "driver failed",
            DriverState::Unknown => "driver unknown",
        }
    }

    pub fn is_issue(self) -> bool {
        matches!(self, DriverState::Missing | DriverState::Failed)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    Good,
    Aged,
    Warning,
    Failed,
    Unknown,
}

impl Health {
    pub fn label(self) -> &'static str {
        match self {
            Health::Good => "healthy",
            Health::Aged => "aged",
            Health::Warning => "check",
            Health::Failed => "reported failing",
            Health::Unknown => "not reported",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub class: DeviceClass,
    pub name: String,
    pub vendor: String,
    pub driver: String,
    pub driver_state: DriverState,
    pub detail: String,
    pub health: Health,
    pub health_note: String,
    pub temperature_c: Option<f32>,
    pub usage: Option<String>,
    /// A package the distribution ships that provides the missing driver.
    pub package: Option<&'static str>,
}

impl Device {
    pub fn new(id: &str, class: DeviceClass, name: &str) -> Self {
        Self {
            id: id.to_string(),
            class,
            name: name.to_string(),
            vendor: String::new(),
            driver: String::new(),
            driver_state: DriverState::Unknown,
            detail: String::new(),
            health: Health::Unknown,
            health_note: String::new(),
            temperature_c: None,
            usage: None,
            package: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Temperature {
    pub label: String,
    pub celsius: f32,
    pub source: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DiagState {
    Idle,
    Running,
    Pass,
    Attention,
    Unavailable,
    Failed,
}

impl DiagState {
    pub fn label(self) -> &'static str {
        match self {
            DiagState::Idle => "not run",
            DiagState::Running => "running",
            DiagState::Pass => "measured: working",
            DiagState::Attention => "measured: needs attention",
            DiagState::Unavailable => "not available",
            DiagState::Failed => "measured: failed",
        }
    }

    pub fn is_measured(self) -> bool {
        matches!(self, DiagState::Pass | DiagState::Attention | DiagState::Failed)
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub id: &'static str,
    pub name: &'static str,
    pub state: DiagState,
    pub summary: String,
    pub detail: String,
    pub suggestion: String,
    /// True only when the result came from a real reading, not an inference.
    pub measured: bool,
}

impl Diagnostic {
    pub fn idle(id: &'static str, name: &'static str) -> Self {
        Self {
            id,
            name,
            state: DiagState::Idle,
            summary: "Not run yet".into(),
            detail: String::new(),
            suggestion: String::new(),
            measured: false,
        }
    }
}

pub const DIAGNOSTICS: [(&str, &str); 11] = [
    ("wifi", "Wi-Fi connectivity"),
    ("bluetooth", "Bluetooth"),
    ("audio", "Audio devices"),
    ("microphone", "Microphone input"),
    ("speakers", "Speakers and headphones"),
    ("gpu", "Graphics availability"),
    ("display", "Display detection"),
    ("storage", "Storage health"),
    ("usb", "USB connectivity"),
    ("battery", "Battery condition"),
    ("temperature", "Temperature sensors"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Severity {
    Info,
    Attention,
    Urgent,
}

#[derive(Clone, Debug)]
pub struct Problem {
    pub id: String,
    pub title: String,
    pub body: String,
    pub severity: Severity,
    pub device: Option<String>,
    pub package: Option<&'static str>,
    pub confirmed_only: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub kernel: String,
    pub architecture: String,
    pub distro: String,
    pub board: String,
    pub bios: String,
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub system: SystemInfo,
    pub devices: Vec<Device>,
    pub temperatures: Vec<Temperature>,
    pub problems: Vec<Problem>,
    pub firmware: FirmwareState,
}

#[derive(Clone, Debug)]
pub struct HistoryItem {
    pub at: String,
    pub action: String,
    pub detail: String,
    pub ok: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    Refresh,
    Diagnostic,
    Driver,
    Firmware,
}

impl JobKind {
    pub fn label(self) -> &'static str {
        match self {
            JobKind::Refresh => "hardware scan",
            JobKind::Diagnostic => "diagnostic",
            JobKind::Driver => "driver install",
            JobKind::Firmware => "firmware",
        }
    }
}

/// What this system offers for firmware updates. `tool` is the version the
/// fwupd CLI reported; None means the tool is absent, and the window says so.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FirmwareState {
    pub tool: Option<String>,
    pub note: String,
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
    pub log: Vec<String>,
    pub status: JobStatus,
}

impl Job {
    pub fn finished(&self) -> bool {
        !matches!(self.status, JobStatus::Running)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PackageManager {
    Apt,
    Dnf,
    Pacman,
    None,
}

impl PackageManager {
    pub fn label(self) -> &'static str {
        match self {
            PackageManager::Apt => "apt",
            PackageManager::Dnf => "dnf",
            PackageManager::Pacman => "pacman",
            PackageManager::None => "no package manager",
        }
    }
}

enum Event {
    Snapshot(Box<Snapshot>),
    Diag(Box<Diagnostic>),
    Line(String),
    Progress(f32),
    Finished { ok: bool, message: String, code: i32 },
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Hardware {
    pub system: SystemInfo,
    pub devices: Vec<Device>,
    pub firmware: FirmwareState,
    pub temperatures: Vec<Temperature>,
    pub problems: Vec<Problem>,
    pub diagnostics: Vec<Diagnostic>,
    pub history: Vec<HistoryItem>,
    pub section: Section,
    pub job: Option<Job>,
    pub loaded: bool,
    pub loading: bool,
    pub notice: Option<String>,
    pub selected: Option<String>,
    pub package_manager: PackageManager,
    completed: Option<(String, bool, String)>,
    rx: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    runner: Arc<dyn Runner>,
    last_refresh: Instant,
    refreshes: usize,
}

impl Hardware {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let package_manager = detect_package_manager(runner.as_ref());
        let mut hardware = Self {
            system: SystemInfo::default(),
            devices: Vec::new(),
            firmware: FirmwareState::default(),
            temperatures: Vec::new(),
            problems: Vec::new(),
            diagnostics: DIAGNOSTICS.iter().map(|(id, name)| Diagnostic::idle(id, name)).collect(),
            history: Vec::new(),
            section: Section::Overview,
            job: None,
            loaded: false,
            loading: false,
            notice: None,
            selected: None,
            package_manager,
            completed: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            runner,
            last_refresh: Instant::now() - REFRESH_INTERVAL,
            refreshes: 0,
        };
        hardware.refresh();
        hardware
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

    pub fn device(&self, id: &str) -> Option<&Device> {
        self.devices.iter().find(|device| device.id == id)
    }

    pub fn by_class(&self, class: DeviceClass) -> Vec<&Device> {
        self.devices.iter().filter(|device| device.class == class).collect()
    }

    pub fn driver_issues(&self) -> usize {
        self.devices.iter().filter(|device| device.driver_state.is_issue()).count()
    }

    pub fn measured_temperatures(&self) -> usize {
        self.temperatures.len()
    }

    pub fn hottest(&self) -> Option<&Temperature> {
        self.temperatures.iter().max_by(|a, b| a.celsius.total_cmp(&b.celsius))
    }

    pub fn diagnostics_attention(&self) -> usize {
        self.diagnostics.iter().filter(|diag| matches!(diag.state, DiagState::Attention | DiagState::Failed)).count()
    }

    pub fn diagnostics_run(&self) -> usize {
        self.diagnostics.iter().filter(|diag| diag.state.is_measured()).count()
    }

    pub fn status_label(&self) -> String {
        if self.loading {
            return "Hardware: scanning".into();
        }
        if self.driver_issues() > 0 {
            return format!("Hardware: {} driver issue{}", self.driver_issues(), if self.driver_issues() == 1 { "" } else { "s" });
        }
        format!("Hardware: {} devices", self.devices.len())
    }

    /// One sentence for Aether AI and the overview. Never destructive.
    pub fn advice(&self) -> (String, String) {
        if !self.loaded {
            return (
                "Reading this machine".into(),
                "Aether is collecting the device list. Nothing is changed by looking.".into(),
            );
        }
        if let Some(problem) = self.problems.iter().find(|problem| problem.severity == Severity::Urgent) {
            return (problem.title.clone(), format!("{} Aether only explains and suggests; it will not change a driver without your confirmation.", problem.body));
        }
        if self.driver_issues() > 0 {
            return (
                "A driver needs attention".into(),
                "One or more devices have no working driver or a failed one. Open Drivers to see the distribution package that provides it, and what changes if you install it.".into(),
            );
        }
        if let Some(hot) = self.hottest() {
            if hot.celsius >= 85.0 {
                return (
                    "This machine is running warm".into(),
                    format!("The highest sensor reads {:.0} °C ({}). One sensor is a hint, not a verdict: check airflow and load before changing anything.", hot.celsius, hot.label),
                );
            }
        }
        (
            "Hardware looks settled".into(),
            "Every device Aether can read has a driver, and no reading asks for action. Run a diagnostic if something specific feels wrong.".into(),
        )
    }

    // -- refresh -----------------------------------------------------------

    /// Called by the window while it is open. Throttled so monitoring cannot
    /// turn into a high-frequency poll.
    pub fn tick(&mut self) {
        if self.job_running() || self.loading {
            return;
        }
        if self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
        }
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
        // Keep the receiver until the worker is done: a scan may report after
        // the frame that started it.
        let mut events: Vec<Event> = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(event) => events.push(event),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        let mut applied = false;
        let mut finished = false;
        for event in events {
            match event {
                Event::Snapshot(snapshot) => {
                    self.system = snapshot.system;
                    self.devices = snapshot.devices;
                    self.temperatures = snapshot.temperatures;
                    self.problems = snapshot.problems;
                    self.firmware = snapshot.firmware;
                    self.loaded = true;
                    self.loading = false;
                    applied = true;
                }
                Event::Diag(diag) => {
                    if let Some(slot) = self.diagnostics.iter_mut().find(|slot| slot.id == diag.id) {
                        *slot = *diag;
                    }
                    applied = true;
                }
                Event::Line(line) => {
                    if let Some(job) = &mut self.job {
                        job.log.push(line);
                        if job.log.len() > 160 {
                            job.log.remove(0);
                        }
                    }
                    applied = true;
                }
                Event::Progress(progress) => {
                    if let Some(job) = &mut self.job {
                        job.progress = job.progress.max(progress);
                    }
                    applied = true;
                }
                Event::Finished { ok, message, code } => {
                    let cancelled = code == 130 || self.cancel.load(Ordering::Relaxed);
                    let kind = self.job.as_ref().map(|job| job.kind).unwrap_or(JobKind::Refresh);
                    let name = self.job.as_ref().map(|job| job.name.clone()).unwrap_or_default();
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
                    self.history.insert(0, HistoryItem {
                        at: now_label(),
                        action: kind.label().to_string(),
                        detail: name.clone(),
                        ok,
                    });
                    if self.history.len() > 40 {
                        self.history.truncate(40);
                    }
                    self.completed = Some((name, ok, message));
                    finished = true;
                    applied = true;
                }
            }
        }
        if disconnected {
            self.loading = false;
            if let Some(job) = &mut self.job {
                if !job.finished() {
                    job.status = JobStatus::Failed("The operation stopped before it reported a result.".into());
                }
            }
            finished = true;
        }
        if finished || disconnected {
            self.rx = None;
        }
        applied
    }

    pub fn cancel_job(&mut self) {
        if self.job_running() {
            self.cancel.store(true, Ordering::Relaxed);
            if let Some(job) = &mut self.job {
                job.phase = "Cancelling".into();
            }
        }
    }

    // -- diagnostics -------------------------------------------------------

    pub fn diagnostic(&self, id: &str) -> Option<&Diagnostic> {
        self.diagnostics.iter().find(|diag| diag.id == id)
    }

    pub fn diagnose(&mut self, id: &str) -> bool {
        if self.job_running() {
            self.notice = Some("A hardware job is already running.".into());
            return false;
        }
        let Some((key, name)) = DIAGNOSTICS.iter().find(|(key, _)| *key == id).copied() else {
            return false;
        };
        let runner = self.runner.clone();
        self.begin_job(JobKind::Diagnostic, name, "Running the check");
        if let Some(slot) = self.diagnostics.iter_mut().find(|slot| slot.id == key) {
            slot.state = DiagState::Running;
            slot.summary = "Running".into();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let diag = run_diagnostic(runner.as_ref(), key);
            let ok = !matches!(diag.state, DiagState::Failed);
            let message = diag.summary.clone();
            let _ = tx.send(Event::Diag(Box::new(diag)));
            let _ = tx.send(Event::Finished { ok, message, code: 0 });
        });
        true
    }

    pub fn diagnose_all(&mut self) -> bool {
        if self.job_running() {
            self.notice = Some("A hardware job is already running.".into());
            return false;
        }
        let runner = self.runner.clone();
        self.begin_job(JobKind::Diagnostic, "All diagnostics", "Running every check");
        for slot in self.diagnostics.iter_mut() {
            slot.state = DiagState::Running;
            slot.summary = "Running".into();
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            // Sequential on purpose: these are hardware reads, and a burst of
            // probes is exactly what a laptop does not need.
            let mut ok = 0;
            for (index, (key, _)) in DIAGNOSTICS.iter().enumerate() {
                let diag = run_diagnostic(runner.as_ref(), key);
                if !matches!(diag.state, DiagState::Failed) {
                    ok += 1;
                }
                let _ = tx.send(Event::Diag(Box::new(diag)));
                let _ = tx.send(Event::Progress((index + 1) as f32 / DIAGNOSTICS.len() as f32));
            }
            let _ = tx.send(Event::Finished {
                ok: true,
                message: format!("{ok} of {} checks returned a reading", DIAGNOSTICS.len()),
                code: 0,
            });
        });
        true
    }

    // -- compatibility -----------------------------------------------------

    /// The database row for a device, matched on its own name, vendor and
    /// driver. None means the database does not describe it, which is stated.
    pub fn compat(&self, device: &Device) -> Option<&'static hardware_compat::Entry> {
        hardware_compat::lookup(&device.name, &device.vendor, &device.driver)
    }

    /// Counts in `Level` order, then the number of devices the database does
    /// not describe. Derived on every call, so it cannot drift from the list.
    pub fn compat_counts(&self) -> [usize; 5] {
        let mut counts = [0usize; 5];
        for device in &self.devices {
            match self.compat(device) {
                Some(entry) => counts[match entry.effective_level() {
                    Level::Verified => 0,
                    Level::Compatible => 1,
                    Level::Partial => 2,
                    Level::Unsupported => 3,
                }] += 1,
                None => counts[4] += 1,
            }
        }
        counts
    }

    /// One sentence for the Overview and the report. The verified count comes
    /// from records, so it stays zero until a machine is tested.
    pub fn compat_summary(&self) -> String {
        let counts = self.compat_counts();
        format!(
            "Compatibility: {} verified · {} compatible · {} partial · {} unsupported · {} not in the database. {}",
            counts[0], counts[1], counts[2], counts[3], counts[4], hardware_compat::RULE
        )
    }

    pub fn compat_rule(&self) -> &'static str {
        hardware_compat::RULE
    }

    /// The export text. Pure, so a test can read it without writing a file.
    pub fn report_text(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        lines.push("Aether hardware report".into());
        lines.push(format!("Rule: {}", hardware_compat::RULE));
        lines.push(String::new());
        lines.push("System".into());
        for (label, value) in [
            ("Kernel", &self.system.kernel),
            ("Architecture", &self.system.architecture),
            ("Distribution", &self.system.distro),
            ("Board", &self.system.board),
            ("BIOS", &self.system.bios),
        ] {
            lines.push(format!("{label}: {}", if value.is_empty() { "not exposed" } else { value }));
        }
        lines.push(format!("Package manager: {}", self.package_manager.label()));
        lines.push(format!("Firmware: {}", match &self.firmware.tool {
            Some(version) => format!("fwupd {version}"),
            None => "fwupd not installed".into(),
        }));
        lines.push(format!("Firmware note: {}", self.firmware.note));
        lines.push(String::new());
        lines.push("Compatibility".into());
        lines.push(self.compat_summary());
        for level in [Level::Verified, Level::Compatible, Level::Partial, Level::Unsupported] {
            lines.push(format!("{}: {}", level.label(), level.detail()));
        }
        lines.push(String::new());
        lines.push("Devices".into());
        if self.devices.is_empty() {
            lines.push("No device information is exposed on this system.".into());
        }
        for device in &self.devices {
            let compat = self.compat(device).map(|entry| entry.effective_level().tag()).unwrap_or("NOT IN DATABASE");
            lines.push(format!(
                "{} | {} | vendor {} | driver {} ({}) | {} | health {}",
                device.class.label(),
                device.name,
                if device.vendor.is_empty() { "unknown" } else { &device.vendor },
                if device.driver.is_empty() { "none" } else { &device.driver },
                device.driver_state.label(),
                compat,
                device.health.label()
            ));
        }
        lines.push(String::new());
        lines.push("Diagnostics".into());
        for diag in &self.diagnostics {
            lines.push(format!("{}: {} — {}", diag.name, diag.state.label(), diag.summary));
        }
        lines.push(String::new());
        lines.push("Temperatures".into());
        if self.temperatures.is_empty() {
            lines.push("No sensor is exposed on this system.".into());
        }
        for temperature in &self.temperatures {
            lines.push(format!("{}: {:.0} °C ({})", temperature.label, temperature.celsius, temperature.source));
        }
        lines.push(String::new());
        lines.push("Problems".into());
        if self.problems.is_empty() {
            lines.push("None derived from the readings.".into());
        }
        for problem in &self.problems {
            lines.push(format!("{}: {}", problem.title, problem.body));
        }
        lines.push(String::new());
        lines.push("Manufacturers with no tested machine".into());
        for (vendor, families) in hardware_compat::MANUFACTURERS {
            lines.push(format!("{vendor}: {families} — not tested"));
        }
        lines.push(String::new());
        lines.push("No physical machine has been tested by Aether for v0.0.1. Every level above comes from upstream driver support, not from an Aether test run.".into());
        lines.join("\n") + "\n"
    }

    /// Write the report where the window says it wrote it. Returns its line
    /// count, so a caller can show a real number.
    pub fn export_report(&self, path: &Path) -> Result<usize, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("Could not make {}: {error}", parent.display()))?;
        }
        let text = self.report_text();
        std::fs::write(path, &text).map_err(|error| format!("Could not write {}: {error}", path.display()))?;
        Ok(text.lines().count())
    }

    /// Ask fwupd what updates are offered. Read-only, so no approval is needed.
    pub fn firmware_check(&mut self) -> bool {
        if self.job_running() {
            self.notice = Some("A hardware job is already running.".into());
            return false;
        }
        if self.firmware.tool.is_none() {
            self.notice = Some("fwupd is not installed; firmware checks are unavailable here.".into());
            return false;
        }
        self.begin_job(JobKind::Firmware, "Checking firmware", "Asking fwupd for offered updates");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.cancel.store(false, Ordering::Relaxed);
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            match runner.run("fwupdmgr", &["get-updates", "--no-reboot-check"]) {
                Ok(output) => {
                    for line in output.stdout.lines().take(40) {
                        let _ = tx.send(Event::Line(line.to_string()));
                    }
                    let ok = output.code == 0;
                    let _ = tx.send(Event::Finished {
                        ok,
                        message: if ok { "Firmware check finished".into() } else { format!("fwupd exited with {}", output.code) },
                        code: output.code,
                    });
                }
                Err(why) => {
                    let _ = tx.send(Event::Line(why.clone()));
                    let _ = tx.send(Event::Finished { ok: false, message: why, code: 1 });
                }
            }
        });
        true
    }

    /// Write offered firmware through fwupd. Every call needs `approved`, and a
    /// system firmware write is the reason: it can stop the machine starting.
    pub fn firmware_update(&mut self, approved: bool) -> bool {
        if self.firmware.tool.is_none() {
            self.notice = Some("fwupd is not installed; firmware updates are unavailable here.".into());
            return false;
        }
        if !approved {
            self.notice = Some("A firmware change can stop this machine from starting. Confirm it first.".into());
            return false;
        }
        if self.job_running() {
            self.notice = Some("A hardware job is already running.".into());
            return false;
        }
        self.begin_job(JobKind::Firmware, "Installing firmware", "fwupd is writing the signed update");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.cancel.store(false, Ordering::Relaxed);
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Line("fwupdmgr update --no-reboot-check -y".into()));
            match runner.run("fwupdmgr", &["update", "--no-reboot-check", "-y"]) {
                Ok(output) => {
                    for line in output.stdout.lines().take(60) {
                        let _ = tx.send(Event::Line(line.to_string()));
                    }
                    let _ = tx.send(Event::Finished {
                        ok: output.code == 0,
                        message: if output.code == 0 { "Firmware written; restart to use it".into() } else { format!("fwupd exited with {}", output.code) },
                        code: output.code,
                    });
                }
                Err(why) => {
                    let _ = tx.send(Event::Line(why.clone()));
                    let _ = tx.send(Event::Finished { ok: false, message: why, code: 1 });
                }
            }
        });
        true
    }

    // -- drivers -----------------------------------------------------------

    /// A working driver is never replaced. Only a device with no driver, and a
    /// package the distribution publishes, is offered here.
    pub fn install_driver(&mut self, device_id: &str, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Installing a driver changes this system. Confirm it first.".into());
            return false;
        }
        if self.package_manager == PackageManager::None {
            self.notice = Some("No supported package manager was found, so Aether cannot install a driver here.".into());
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another hardware job is still running.".into());
            return false;
        }
        let Some(device) = self.device(device_id).cloned() else {
            self.notice = Some("That device is no longer in the list.".into());
            return false;
        };
        if !device.driver_state.is_issue() {
            self.notice = Some("This device already has a working driver. Aether will not replace it.".into());
            return false;
        }
        let Some(package) = device.package else {
            self.notice = Some("Aether has no verified distribution package for this device.".into());
            return false;
        };
        let manager = self.package_manager;
        let runner = self.runner.clone();
        self.begin_job(JobKind::Driver, &format!("Installing {package}"), "Starting the package manager");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.cancel.store(false, Ordering::Relaxed);
        std::thread::spawn(move || {
            let args: Vec<&str> = match manager {
                PackageManager::Apt => vec!["-y", "install", package],
                PackageManager::Dnf => vec!["-y", "install", package],
                PackageManager::Pacman => vec!["-S", "--noconfirm", package],
                PackageManager::None => Vec::new(),
            };
            let program = match manager {
                PackageManager::Apt => "apt-get",
                PackageManager::Dnf => "dnf",
                PackageManager::Pacman => "pacman",
                PackageManager::None => "true",
            };
            let _ = tx.send(Event::Line(format!("{program} {}", args.join(" "))));
            let result = runner.run(program, &args);
            match result {
                Ok(output) if output.code == 0 => {
                    let _ = tx.send(Event::Finished {
                        ok: true,
                        message: format!("{package} is installed. Restart the session to load the driver."),
                        code: 0,
                    });
                }
                Ok(output) => {
                    let _ = tx.send(Event::Finished {
                        ok: false,
                        message: format!("The package manager could not install {package} (exit {}).", output.code),
                        code: output.code,
                    });
                }
                Err(error) => {
                    let _ = tx.send(Event::Finished { ok: false, message: error, code: -1 });
                }
            }
        });
        true
    }

    pub fn driver_note(&self, device_id: &str) -> String {
        let Some(device) = self.device(device_id) else {
            return String::new();
        };
        if device.package.is_some() {
            return format!(
                "{} is installed from the distribution's signed repositories after you confirm. Nothing is downloaded outside them.",
                device.package.unwrap()
            );
        }
        match device.class {
            DeviceClass::Gpu if device.vendor == "NVIDIA" => {
                "NVIDIA: the proprietary driver is faster and supports CUDA; nouveau is open, needs no separate install and can be slower or lack power management. Aether will not swap a working driver.".into()
            }
            DeviceClass::Gpu if device.vendor == "AMD" => {
                "AMD: amdgpu is the maintained open driver, included in the kernel. The proprietary AMDGPU-PRO stack is optional and only helps specific compute tools.".into()
            }
            DeviceClass::Gpu => {
                "Intel graphics use the open i915 or xe driver in the kernel. There is no proprietary driver Aether would recommend.".into()
            }
            _ => "Aether only lists a verified package when the distribution publishes one for this device.".into(),
        }
    }

    // -- helpers -----------------------------------------------------------

    fn begin_job(&mut self, kind: JobKind, name: &str, phase: &str) {
        self.cancel.store(false, Ordering::Relaxed);
        self.job = Some(Job {
            kind,
            name: name.to_string(),
            phase: phase.to_string(),
            progress: 0.0,
            log: Vec::new(),
            status: JobStatus::Running,
        });
    }
}

fn now_label() -> String {
    chrono::Local::now().format("%-d %b %H:%M").to_string()
}

pub fn format_bytes(value: u64) -> String {
    let gb = value as f64 / 1_073_741_824.0;
    if gb >= 1000.0 {
        format!("{:.0} GB", gb)
    } else if gb >= 1.0 {
        format!("{gb:.1} GB")
    } else {
        format!("{:.0} MB", value as f64 / 1_048_576.0)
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

fn detect_package_manager(runner: &dyn Runner) -> PackageManager {
    for (program, manager) in [
        ("apt-get", PackageManager::Apt),
        ("dnf", PackageManager::Dnf),
        ("pacman", PackageManager::Pacman),
    ] {
        if runner.run(program, &["--version"]).map(|output| output.code == 0).unwrap_or(false) {
            return manager;
        }
    }
    PackageManager::None
}

fn collect(runner: &dyn Runner) -> Snapshot {
    let mut snapshot = Snapshot::default();
    let uname_m = text(runner, "uname", &["-m"]);
    let uname_r = text(runner, "uname", &["-r"]);
    snapshot.system.architecture = uname_m.trim().to_string();
    snapshot.system.kernel = uname_r.trim().to_string();
    snapshot.system.distro = os_release(&text(runner, "cat", &["/etc/os-release"]));
    let board = text(runner, "cat", &["/sys/class/dmi/id/board_name"]);
    let vendor = text(runner, "cat", &["/sys/class/dmi/id/sys_vendor"]);
    snapshot.system.board = format!("{} {}", vendor.trim(), board.trim()).trim().to_string();
    snapshot.system.bios = text(runner, "cat", &["/sys/class/dmi/id/bios_version"]).trim().to_string();

    if let Some(cpu) = cpu_device(&text(runner, "cat", &["/proc/cpuinfo"]), &snapshot.system.architecture) {
        snapshot.devices.push(cpu);
    }
    if let Some(memory) = memory_device(&text(runner, "cat", &["/proc/meminfo"])) {
        snapshot.devices.push(memory);
    }

    let pci = text(runner, "lspci", &["-nnk"]);
    let mut pci_devices = parse_lspci(&pci);
    snapshot.devices.append(&mut pci_devices);

    let mut usb = parse_lsusb(&text(runner, "lsusb", &[]));
    snapshot.devices.append(&mut usb);

    let mut storage = parse_lsblk(&text(runner, "lsblk", &["-b", "-d", "-o", "NAME,MODEL,SIZE,ROTA,TRAN"]));
    snapshot.devices.append(&mut storage);

    if !snapshot.system.board.is_empty() || !snapshot.system.bios.is_empty() {
        snapshot.devices.push(Device {
            id: "board".into(),
            class: DeviceClass::Motherboard,
            name: if snapshot.system.board.is_empty() { "Motherboard".into() } else { snapshot.system.board.clone() },
            vendor: String::new(),
            driver: "chipset".into(),
            driver_state: DriverState::BuiltIn,
            detail: if snapshot.system.bios.is_empty() { "Board information is not exposed by this system.".into() } else { format!("BIOS {}", snapshot.system.bios) },
            health: Health::Unknown,
            health_note: String::new(),
            temperature_c: None,
            usage: None,
            package: None,
        });
    }

    let wifi = wifi_devices(runner);
    snapshot.devices.extend(wifi);
    let bluetooth = bluetooth_device(runner);
    if let Some(device) = bluetooth {
        snapshot.devices.push(device);
    }

    let mut audio = parse_audio(&text(runner, "aplay", &["-l"]));
    let alsa_cards = audio.len();
    if alsa_cards > 0 {
        snapshot.devices.retain(|device| device.class != DeviceClass::Audio);
    }
    snapshot.devices.append(&mut audio);

    let mut input = parse_input(&text(runner, "cat", &["/proc/bus/input/devices"]));
    snapshot.devices.append(&mut input);

    let mut network = parse_ip(&text(runner, "ip", &["-brief", "link"]));
    snapshot.devices.append(&mut network);

    snapshot.temperatures = parse_sensors(&text(runner, "sensors", &[]));
    attach_temperatures(&mut snapshot.devices, &snapshot.temperatures);

    let battery = battery_device(runner);
    if let Some(device) = battery {
        snapshot.devices.push(device);
    }

    snapshot.devices.extend(display_devices(runner));

    // Storage health and free space feed the device notes and the problems.
    let root = out(runner, "df", &["-B1", "--output=size,avail", "/"]);
    let root_free = root.as_ref().and_then(|output| disk_pair(&output.stdout));
    if let Some((total, free)) = root_free {
        if let Some(disk) = snapshot.devices.iter_mut().find(|device| device.class == DeviceClass::Storage) {
            disk.detail = format!("{} free of {} on the root filesystem", format_bytes(free), format_bytes(total));
        }
        if total > 0 && free * 100 / total < 10 {
            snapshot.problems.push(Problem {
                id: "storage-full".into(),
                title: "The system disk is almost full".into(),
                body: format!("Only {} is free of {}. Updates, snapshots and temporary files need room; free some space or move large files to another drive.", format_bytes(free), format_bytes(total)),
                severity: Severity::Urgent,
                device: None,
                package: None,
                confirmed_only: false,
            });
        }
    }
    if let Some(disk) = snapshot.devices.iter().find(|device| device.class == DeviceClass::Storage).cloned() {
        let smart = text(runner, "smartctl", &["-H", &format!("/dev/{}", disk.id)]);
        if let Some(index) = snapshot.devices.iter().position(|device| device.id == disk.id) {
            let (health, note) = smart_health(&smart);
            snapshot.devices[index].health = health;
            snapshot.devices[index].health_note = note;
        }
    }

    // Problems derived from drivers, audio, battery and temperature.
    for device in snapshot.devices.iter() {
        if device.driver_state.is_issue() && device.class != DeviceClass::Bluetooth {
            let (title, body) = driver_problem(device);
            snapshot.problems.push(Problem {
                id: format!("driver-{}", device.id),
                title,
                body,
                severity: Severity::Attention,
                device: Some(device.id.clone()),
                package: device.package,
                confirmed_only: device.package.is_some(),
            });
        }
        if device.class == DeviceClass::Battery && device.health == Health::Aged {
            snapshot.problems.push(Problem {
                id: "battery-aged".into(),
                title: "The battery has aged".into(),
                body: format!("The battery reports {} of its design capacity. It may not last as long as it did; this is a measured estimate, not a failure.", device.health_note),
                severity: Severity::Info,
                device: Some(device.id.clone()),
                package: None,
                confirmed_only: false,
            });
        }
    }
    if alsa_cards == 0 && pci.contains("Audio device") {
        snapshot.problems.push(Problem {
            id: "audio-missing".into(),
            title: "An audio device is present but not detected".into(),
            body: "The audio controller is on the bus, but no sound card was listed. The kernel module may not be loaded; this is a driver or firmware question, not a broken speaker.".into(),
            severity: Severity::Attention,
            device: None,
            package: None,
            confirmed_only: false,
        });
    }
    if let Some(hot) = snapshot.temperatures.iter().max_by(|a, b| a.celsius.total_cmp(&b.celsius)) {
        if hot.celsius >= 90.0 {
            snapshot.problems.push(Problem {
                id: "hot".into(),
                title: "A sensor is reading hot".into(),
                body: format!("{} reports {:.0} °C. One sensor is a hint, not a verdict: check that vents are clear and that nothing is blocking airflow before assuming damage.", hot.label, hot.celsius),
                severity: Severity::Attention,
                device: None,
                package: None,
                confirmed_only: false,
            });
        }
    }
    if let Some(device) = snapshot.devices.iter().find(|device| device.class == DeviceClass::Bluetooth && device.driver_state == DriverState::Missing) {
        snapshot.problems.push(Problem {
            id: "bluetooth-blocked".into(),
            title: "Bluetooth is switched off".into(),
            body: format!("{} is present but blocked by a radio switch or software. Turn it back on in the panel; nothing needs reinstalling.", device.name),
            severity: Severity::Info,
            device: Some(device.id.clone()),
            package: None,
            confirmed_only: false,
        });
    }
    snapshot.problems.sort_by_key(|problem| match problem.severity {
        Severity::Urgent => 0,
        Severity::Attention => 1,
        Severity::Info => 2,
    });
    snapshot.problems.truncate(5);
    snapshot.firmware = firmware_state(runner);
    snapshot
}

/// `--compat-demo`: read this machine with the real runner, print the database
/// summary and write the export, so the release run has a captured result.
/// On a host without the Linux interfaces every reading is "unavailable",
/// which is the honest outcome and is printed as such.
pub fn demo_compat() -> Result<(), String> {
    let mut hardware = Hardware::new(Arc::new(crate::store::RealRunner));
    let start = Instant::now();
    while !hardware.loaded && start.elapsed() < Duration::from_secs(10) {
        hardware.poll();
        std::thread::sleep(Duration::from_millis(20));
    }

    let counts = hardware_compat::counts();
    println!(
        "compat: {} row(s): {} compatible, {} partial, {} unsupported, {} verified",
        hardware_compat::DATABASE.len(),
        counts[1],
        counts[2],
        counts[3],
        counts[0]
    );
    println!("compat: rule: {}", hardware_compat::RULE);
    println!("compat: {}", hardware.compat_summary());
    for (vendor, families) in hardware_compat::MANUFACTURERS {
        println!("compat: {vendor} ({families}): not tested");
    }

    let path = std::env::temp_dir().join("aether-hardware-report.txt");
    let lines = hardware.export_report(&path)?;
    let text = std::fs::read_to_string(&path).map_err(|error| format!("Could not read back {}: {error}", path.display()))?;
    println!("compat: report {} · {lines} line(s) · {} byte(s)", path.display(), text.len());
    for line in text.lines().take(6) {
        println!("compat: | {line}");
    }
    println!("compat: devices read: {} · firmware: {}", hardware.devices.len(), match &hardware.firmware.tool {
        Some(version) => format!("fwupd {version}"),
        None => "fwupd not installed".into(),
    });

    if counts[0] != 0 {
        return Err("compat: a VERIFIED row exists without a physical test record".into());
    }
    if lines < 20 || !text.contains("No physical machine has been tested") {
        return Err("compat: the exported report is incomplete".into());
    }
    Ok(())
}

/// Read whether fwupd is present. A missing tool is stated, never guessed at.
fn firmware_state(runner: &dyn Runner) -> FirmwareState {
    let version = out(runner, "fwupdmgr", &["--version"])
        .map(|output| output.stdout.lines().next().unwrap_or("").trim().to_string())
        .filter(|line| !line.is_empty());
    match version {
        Some(version) => FirmwareState {
            tool: Some(version),
            note: "Firmware comes from fwupd and the signed LVFS catalogue only. Aether asks before it runs an update, and never downloads firmware from a website.".into(),
        },
        None => FirmwareState {
            tool: None,
            note: "fwupd is not installed on this system, so firmware updates are unavailable here. Aether does not fetch firmware on its own.".into(),
        },
    }
}

fn os_release(raw: &str) -> String {
    for line in raw.lines() {
        if let Some(value) = line.strip_prefix("PRETTY_NAME=") {
            return value.trim_matches('"').to_string();
        }
    }
    String::new()
}

fn cpu_device(raw: &str, arch: &str) -> Option<Device> {
    if raw.is_empty() {
        return None;
    }
    let mut model = String::new();
    let mut cores = 0;
    for line in raw.lines() {
        if let Some(value) = line.strip_prefix("model name") {
            if model.is_empty() {
                model = value.split_once(':').map(|(_, v)| v.trim().to_string()).unwrap_or_default();
            }
        }
        if let Some(value) = line.strip_prefix("Hardware") {
            if model.is_empty() {
                model = value.split_once(':').map(|(_, v)| v.trim().to_string()).unwrap_or_default();
            }
        }
        if line.starts_with("processor") {
            cores += 1;
        }
    }
    if model.is_empty() {
        model = format!("{} processor", if arch.is_empty() { "Unknown" } else { arch });
    }
    let mut device = Device::new("cpu", DeviceClass::Cpu, &model);
    device.vendor = vendor_of(&model).to_string();
    device.driver = format!("{arch} kernel scheduler");
    device.driver_state = DriverState::BuiltIn;
    device.detail = format!("{cores} logical cores · {arch}");
    device.health = Health::Good;
    device.health_note = "Reports itself normally".into();
    device.usage = None;
    Some(device)
}

fn memory_device(raw: &str) -> Option<Device> {
    if raw.is_empty() {
        return None;
    }
    let mut total = 0u64;
    let mut available = 0u64;
    for line in raw.lines() {
        if let Some((key, value)) = line.split_once(':') {
            let kb = value.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            match key {
                "MemTotal" => total = kb * 1024,
                "MemAvailable" => available = kb * 1024,
                _ => {}
            }
        }
    }
    if total == 0 {
        return None;
    }
    let mut device = Device::new("memory", DeviceClass::Memory, "System memory");
    device.driver = "kernel memory manager".into();
    device.driver_state = DriverState::BuiltIn;
    device.detail = format!("{} installed, {} available", format_bytes(total), format_bytes(available));
    device.health = Health::Good;
    device.health_note = "Read from /proc/meminfo".into();
    device.usage = Some(format!("{:.0}% in use", (total.saturating_sub(available)) as f64 * 100.0 / total as f64));
    Some(device)
}

fn vendor_of(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.contains("intel") {
        "Intel"
    } else if lower.contains("amd") || lower.contains("advanced micro") {
        "AMD"
    } else if lower.contains("nvidia") {
        "NVIDIA"
    } else if lower.contains("qualcomm") || lower.contains("atheros") {
        "Qualcomm"
    } else if lower.contains("broadcom") {
        "Broadcom"
    } else if lower.contains("realtek") {
        "Realtek"
    } else if lower.contains("mediatek") {
        "MediaTek"
    } else if lower.contains("apple") {
        "Apple"
    } else {
        ""
    }
}

fn parse_lspci(raw: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    let mut current: Option<(String, String, String, String)> = None;
    let mut flush = |block: Option<(String, String, String, String)>, devices: &mut Vec<Device>| {
        if let Some((slot, class, name, driver)) = block {
            let class_lower = class.to_lowercase();
            let device_class = if class_lower.contains("vga") || class_lower.contains("3d") || class_lower.contains("display") {
                DeviceClass::Gpu
            } else if class_lower.contains("network") || class_lower.contains("ethernet") {
                if class_lower.contains("wireless") || name.to_lowercase().contains("wireless") || name.to_lowercase().contains("wi-fi") {
                    DeviceClass::Wifi
                } else {
                    DeviceClass::Network
                }
            } else if class_lower.contains("audio") {
                DeviceClass::Audio
            } else if class_lower.contains("usb") {
                DeviceClass::Usb
            } else {
                // Bridges, ISA and unknown classes stay out: the board row
                // already comes from DMI.
                return;
            };
            let vendor = vendor_of(&name).to_string();
            let packaged = package_for(device_class, &vendor, &driver);
            let mut device = Device::new(&format!("pci-{slot}"), device_class, &name);
            device.vendor = vendor;
            device.driver = driver.clone();
            device.driver_state = if driver.is_empty() { DriverState::Missing } else { DriverState::Loaded };
            device.package = packaged;
            device.detail = format!("{class} · {slot}");
            device.health = if driver.is_empty() { Health::Warning } else { Health::Good };
            device.health_note = if driver.is_empty() { "No kernel driver is using this device".into() } else { "Bound to a kernel driver".into() };
            devices.push(device);
        }
    };
    for line in raw.lines() {
        if !line.starts_with(char::is_whitespace) {
            flush(current.take(), &mut devices);
            let mut parts = line.splitn(2, ' ');
            let slot = parts.next().unwrap_or_default().to_string();
            let rest = parts.next().unwrap_or_default();
            let (class, name) = rest.split_once(':').unwrap_or(("", rest));
            current = Some((slot.to_string(), class.trim().to_string(), name.trim().to_string(), String::new()));
        } else if let Some((_, _, _, driver)) = current.as_mut() {
            if let Some(value) = line.trim().strip_prefix("Kernel driver in use:") {
                *driver = value.trim().to_string();
            }
        }
    }
    flush(current.take(), &mut devices);
    devices.retain(|device| device.class != DeviceClass::Motherboard || !device.name.is_empty());
    devices
}

fn package_for(class: DeviceClass, vendor: &str, driver: &str) -> Option<&'static str> {
    match class {
        DeviceClass::Gpu if vendor == "NVIDIA" && driver.is_empty() => Some("nvidia-driver"),
        DeviceClass::Gpu if vendor == "AMD" && driver.is_empty() => Some("firmware-amd-graphics"),
        DeviceClass::Wifi if vendor == "Intel" && driver.is_empty() => Some("firmware-iwlwifi"),
        _ => None,
    }
}

fn parse_lsusb(raw: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    for line in raw.lines() {
        let mut parts = line.splitn(3, ' ');
        let _bus = parts.next();
        let id = parts.next().unwrap_or_default();
        let name = parts.next().unwrap_or("USB device").trim();
        let vendor = vendor_of(name).to_string();
        let mut device = Device::new(&format!("usb-{id}"), DeviceClass::Usb, name);
        device.vendor = vendor;
        device.driver = "usb".into();
        device.driver_state = DriverState::BuiltIn;
        device.detail = format!("USB {id}");
        device.health = Health::Good;
        device.health_note = "Enumerated on the bus".into();
        devices.push(device);
    }
    devices
}

fn parse_lsblk(raw: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    for line in raw.lines().skip(1) {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.is_empty() {
            continue;
        }
        let name = columns[0];
        if name.starts_with("loop") || name.starts_with("zram") {
            continue;
        }
        // NAME MODEL... SIZE ROTA TRAN: the model may contain spaces, so read
        // the last three columns from the end.
        let (model, size, rotational) = if columns.len() >= 4 {
            let size = columns[columns.len() - 3].parse::<u64>().unwrap_or(0);
            let rotational = columns[columns.len() - 2] == "1";
            (columns[1..columns.len() - 3].join(" "), size, rotational)
        } else {
            (String::new(), 0, false)
        };
        let mut device = Device::new(name, DeviceClass::Storage, if model.trim().is_empty() { name } else { model.trim() });
        device.driver = if rotational { "rotational disk" } else { "solid state" }.into();
        device.driver_state = DriverState::BuiltIn;
        device.detail = format!("{} {}", format_bytes(size), if rotational { "HDD" } else { "SSD" });
        device.health = Health::Unknown;
        device.health_note = "Health is read from SMART when the tool is available".into();
        devices.push(device);
    }
    devices
}

fn wifi_devices(runner: &dyn Runner) -> Vec<Device> {
    let raw = text(runner, "nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"]);
    let mut devices = Vec::new();
    for line in raw.lines() {
        let columns: Vec<&str> = line.split(':').collect();
        if columns.len() < 3 {
            continue;
        }
        let (name, kind, state) = (columns[0], columns[1], columns[2]);
        if !kind.eq_ignore_ascii_case("wifi") {
            continue;
        }
        let connection = columns.get(3).copied().unwrap_or_default();
        let mut device = Device::new(&format!("wifi-{name}"), DeviceClass::Wifi, &format!("Wi-Fi adapter {name}"));
        device.vendor = String::new();
        device.driver = "kernel wireless stack".into();
        device.driver_state = DriverState::Loaded;
        device.detail = if state.contains("connected") {
            format!("Connected{}", if connection.is_empty() { String::new() } else { format!(" to {connection}") })
        } else {
            format!("{} · not connected", state)
        };
        device.health = if state.contains("unavailable") { Health::Warning } else { Health::Good };
        device.health_note = "State reported by NetworkManager".into();
        devices.push(device);
    }
    devices
}

fn bluetooth_device(runner: &dyn Runner) -> Option<Device> {
    let raw = text(runner, "rfkill", &["list", "bluetooth"]);
    if raw.trim().is_empty() {
        return None;
    }
    let blocked = raw.to_lowercase().contains("soft blocked: yes") || raw.to_lowercase().contains("hard blocked: yes");
    let mut device = Device::new("bluetooth", DeviceClass::Bluetooth, "Bluetooth radio");
    device.driver = "bluetooth".into();
    device.driver_state = if blocked { DriverState::Missing } else { DriverState::Loaded };
    device.detail = if blocked { "Switched off by a radio switch".into() } else { "Radio is on".into() };
    device.health = Health::Good;
    device.health_note = "Reported by rfkill".into();
    Some(device)
}

fn parse_audio(raw: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    for line in raw.lines() {
        if !line.starts_with("card ") {
            continue;
        }
        let name = line
            .split_once(':')
            .map(|(_, value)| value.split(',').next().unwrap_or(value).trim())
            .unwrap_or(line);
        let mut device = Device::new(&format!("audio-{}", devices.len() + 1), DeviceClass::Audio, name);
        device.driver = "snd".into();
        device.driver_state = DriverState::BuiltIn;
        device.detail = "Sound card reported by ALSA".into();
        device.health = Health::Good;
        device.health_note = "Listed by aplay".into();
        devices.push(device);
    }
    devices
}

fn parse_input(raw: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    let mut name = String::new();
    let mut handlers = String::new();
    let mut flush = |name: &str, handlers: &str, devices: &mut Vec<Device>| {
        if name.is_empty() {
            return;
        }
        let lower = name.to_lowercase();
        let class = if lower.contains("touchpad") || lower.contains("trackpad") || lower.contains("touch pad") {
            Some(("touchpad", "Touchpad"))
        } else if lower.contains("touchscreen") || lower.contains("touch screen") {
            Some(("touchscreen", "Touchscreen"))
        } else if lower.contains("keyboard") || handlers.contains("kbd") && !lower.contains("mouse") {
            Some(("keyboard", "Keyboard"))
        } else if lower.contains("mouse") || handlers.contains("mouse") {
            Some(("mouse", "Mouse"))
        } else {
            None
        };
        let Some((suffix, label)) = class else {
            return;
        };
        let mut device = Device::new(&format!("input-{}-{}", suffix, devices.len() + 1), DeviceClass::Input, name);
        device.driver = "hid".into();
        device.driver_state = DriverState::BuiltIn;
        device.detail = format!("{label} · {}", if handlers.is_empty() { "no handler" } else { handlers });
        device.health = Health::Good;
        device.health_note = "Present in the input device list".into();
        devices.push(device);
    };
    for line in raw.lines() {
        if let Some(value) = line.strip_prefix("N: Name=") {
            flush(&name, &handlers, &mut devices);
            name = value.trim_matches('"').to_string();
            handlers.clear();
        } else if let Some(value) = line.strip_prefix("H: Handlers=") {
            handlers = value.trim().to_string();
        }
    }
    flush(&name, &handlers, &mut devices);
    devices
}

fn parse_ip(raw: &str) -> Vec<Device> {
    let mut devices = Vec::new();
    for line in raw.lines() {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() < 2 || columns[0] == "lo" {
            continue;
        }
        let name = columns[0];
        let state = columns.get(1).copied().unwrap_or("unknown");
        let mut device = Device::new(&format!("net-{name}"), DeviceClass::Network, &format!("Network interface {name}"));
        device.driver = "kernel network stack".into();
        device.driver_state = DriverState::BuiltIn;
        device.detail = format!("{} · {}", state, if name.starts_with("wl") { "wireless" } else if name.starts_with("en") { "wired" } else { "virtual or bridge" });
        device.health = Health::Good;
        device.health_note = "Link state reported by ip".into();
        devices.push(device);
    }
    devices
}

fn parse_sensors(raw: &str) -> Vec<Temperature> {
    let mut temperatures = Vec::new();
    for line in raw.lines() {
        let Some((label, rest)) = line.split_once(':') else {
            continue;
        };
        if !rest.contains("°C") && !rest.contains("C)") {
            continue;
        }
        let value = rest
            .split_whitespace()
            .filter_map(|token| token.trim_start_matches('+').trim_end_matches("°C").parse::<f32>().ok())
            .next();
        if let Some(celsius) = value {
            temperatures.push(Temperature {
                label: label.trim().to_string(),
                celsius,
                source: "lm-sensors".into(),
            });
        }
    }
    temperatures
}

fn attach_temperatures(devices: &mut [Device], temperatures: &[Temperature]) {
    for temperature in temperatures {
        let label = temperature.label.to_lowercase();
        let class = if label.contains("package") || label.contains("tctl") || label.contains("core") {
            DeviceClass::Cpu
        } else if label.contains("edge") || label.contains("junction") || label.contains("amdgpu") || label.contains("nvidia") {
            DeviceClass::Gpu
        } else if label.contains("composite") || label.contains("nvme") {
            DeviceClass::Storage
        } else if label.contains("acpitz") {
            DeviceClass::Motherboard
        } else {
            continue;
        };
        if let Some(device) = devices.iter_mut().find(|device| device.class == class) {
            device.temperature_c = Some(device.temperature_c.map_or(temperature.celsius, |current| current.max(temperature.celsius)));
        }
    }
}

fn battery_device(runner: &dyn Runner) -> Option<Device> {
    let capacity = text(runner, "cat", &["/sys/class/power_supply/BAT0/capacity"]);
    if capacity.trim().is_empty() {
        return None;
    }
    let status = text(runner, "cat", &["/sys/class/power_supply/BAT0/status"]);
    let full = text(runner, "cat", &["/sys/class/power_supply/BAT0/energy_full"]).trim().parse::<u64>().ok();
    let design = text(runner, "cat", &["/sys/class/power_supply/BAT0/energy_full_design"]).trim().parse::<u64>().ok();
    let cycles = text(runner, "cat", &["/sys/class/power_supply/BAT0/cycle_count"]).trim().parse::<u64>().ok();
    let health_percent = match (full, design) {
        (Some(full), Some(design)) if design > 0 => Some(full as f64 * 100.0 / design as f64),
        _ => None,
    };
    let mut device = Device::new("battery", DeviceClass::Battery, "Battery");
    device.driver = "acpi".into();
    device.driver_state = DriverState::BuiltIn;
    device.detail = format!(
        "{} · {}{}",
        status.trim(),
        format!("{}% charge", capacity.trim()),
        cycles.map(|value| format!(" · {value} cycles")).unwrap_or_default()
    );
    device.usage = Some(format!("{}% charge", capacity.trim()));
    if let Some(percent) = health_percent {
        device.health_note = format!("{percent:.0}% of design capacity");
        device.health = if percent >= 80.0 { Health::Good } else if percent >= 70.0 { Health::Warning } else { Health::Aged };
    } else {
        device.health = Health::Unknown;
        device.health_note = "The battery does not report its design capacity".into();
    }
    Some(device)
}

fn display_devices(runner: &dyn Runner) -> Vec<Device> {
    let listing = text(runner, "ls", &["/sys/class/drm"]);
    let mut devices = Vec::new();
    for entry in listing.lines() {
        if !entry.contains('-') || entry.contains("Writeback") {
            continue;
        }
        let status = text(runner, "cat", &[&format!("/sys/class/drm/{entry}/status")]);
        let status = status.trim();
        let connected = status.eq_ignore_ascii_case("connected");
        let mut device = Device::new(&format!("display-{entry}"), DeviceClass::Display, entry);
        device.driver = "drm".into();
        device.driver_state = DriverState::BuiltIn;
        device.detail = if status.is_empty() { "No status was reported".into() } else { status.to_string() };
        device.health = if connected { Health::Good } else { Health::Unknown };
        device.health_note = if connected { "Connected according to the kernel".into() } else { "Not connected".into() };
        if connected || !status.is_empty() {
            devices.push(device);
        }
    }
    devices
}

fn smart_health(raw: &str) -> (Health, String) {
    let lower = raw.to_lowercase();
    if lower.contains("passed") {
        (Health::Good, "SMART reports PASSED".into())
    } else if lower.contains("failed") {
        (Health::Failed, "SMART reports a failing drive".into())
    } else if raw.trim().is_empty() {
        (Health::Unknown, "SMART is not available for this device".into())
    } else {
        (Health::Unknown, "SMART returned no verdict".into())
    }
}

fn disk_pair(raw: &str) -> Option<(u64, u64)> {
    for line in raw.lines().skip(1) {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() >= 2 {
            return Some((columns[0].parse().ok()?, columns[1].parse().ok()?));
        }
    }
    None
}

fn driver_problem(device: &Device) -> (String, String) {
    match device.class {
        DeviceClass::Gpu => (
            format!("No working driver for {}", device.name),
            "The kernel has not bound a graphics driver to this device. Graphics will fall back to a basic mode until a driver from the distribution is installed.".into(),
        ),
        DeviceClass::Wifi => (
            "Wi-Fi has no driver".into(),
            format!("{} has no kernel driver. The distribution package may provide the firmware the adapter needs.", device.name),
        ),
        DeviceClass::Bluetooth => (
            "Bluetooth is off".into(),
            format!("{} is present but blocked.", device.name),
        ),
        _ => (
            format!("{} has no driver", device.name),
            "No kernel driver is using this device. Aether only offers a package the distribution publishes.".into(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

pub fn run_diagnostic(runner: &dyn Runner, id: &str) -> Diagnostic {
    match id {
        "wifi" => diag_wifi(runner),
        "bluetooth" => diag_bluetooth(runner),
        "audio" => diag_audio(runner),
        "microphone" => diag_microphone(runner),
        "speakers" => diag_speakers(runner),
        "gpu" => diag_gpu(runner),
        "display" => diag_display(runner),
        "storage" => diag_storage(runner),
        "usb" => diag_usb(runner),
        "battery" => diag_battery(runner),
        "temperature" => diag_temperature(runner),
        _ => Diagnostic {
            id: "unknown",
            name: "Unknown check",
            state: DiagState::Unavailable,
            summary: "No such check".into(),
            detail: String::new(),
            suggestion: String::new(),
            measured: false,
        },
    }
}

fn result(id: &'static str, name: &'static str, state: DiagState, summary: &str, detail: String, suggestion: &str, measured: bool) -> Diagnostic {
    Diagnostic {
        id,
        name,
        state,
        summary: summary.into(),
        detail,
        suggestion: suggestion.into(),
        measured,
    }
}

fn diag_wifi(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "wifi";
    const NAME: &str = "Wi-Fi connectivity";
    let raw = text(runner, "nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"]);
    if raw.trim().is_empty() {
        return result(ID, NAME, DiagState::Unavailable, "No Wi-Fi information", "NetworkManager did not answer, so Aether cannot measure Wi-Fi on this system.".into(), "A wired connection or a different network manager may be in use.", false);
    }
    let mut adapter = None;
    for line in raw.lines() {
        let columns: Vec<&str> = line.split(':').collect();
        if columns.len() >= 3 && columns[1].eq_ignore_ascii_case("wifi") {
            adapter = Some((columns[0].to_string(), columns[2].to_string(), columns.get(3).copied().unwrap_or_default().to_string()));
            break;
        }
    }
    let Some((name, state, connection)) = adapter else {
        return result(ID, NAME, DiagState::Unavailable, "No Wi-Fi adapter", "No wireless interface was reported.".into(), "This machine may be wired only.", false);
    };
    if state.contains("connected") {
        result(ID, NAME, DiagState::Pass, "Connected", format!("{name} is connected to {}.", if connection.is_empty() { "a network" } else { connection.as_str() }), "", true)
    } else if state.contains("unavailable") {
        result(ID, NAME, DiagState::Attention, "Adapter unavailable", format!("{name} reports {state}. The radio may be switched off or the driver may not be loaded."), "Check the Wi-Fi switch in the panel and the adapter in Drivers.", true)
    } else {
        result(ID, NAME, DiagState::Attention, "Not connected", format!("{name} is {state}. The adapter works but is not on a network."), "Choose a network from the panel. This is not a hardware fault.", true)
    }
}

fn diag_bluetooth(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "bluetooth";
    const NAME: &str = "Bluetooth";
    let raw = text(runner, "rfkill", &["list", "bluetooth"]);
    if raw.trim().is_empty() {
        return result(ID, NAME, DiagState::Unavailable, "No Bluetooth radio", "rfkill listed no Bluetooth device.".into(), "This machine may not have a Bluetooth adapter.", false);
    }
    let blocked = raw.to_lowercase().contains("blocked: yes");
    let powered = text(runner, "bluetoothctl", &["show"]).to_lowercase().contains("powered: yes");
    if blocked {
        result(ID, NAME, DiagState::Attention, "Switched off", "The radio is blocked by a switch or software.".into(), "Turn Bluetooth on in the panel; no driver change is needed.", true)
    } else if powered {
        result(ID, NAME, DiagState::Pass, "Radio on", "The adapter is on and not blocked.".into(), "", true)
    } else {
        result(ID, NAME, DiagState::Attention, "Radio present, state unreadable", "The adapter exists and is not blocked, but its power state was not reported.".into(), "If pairing fails, turn Bluetooth off and on once before changing drivers.", true)
    }
}

fn diag_audio(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "audio";
    const NAME: &str = "Audio devices";
    let raw = text(runner, "aplay", &["-l"]);
    let cards = raw.lines().filter(|line| line.starts_with("card ")).count();
    if cards == 0 {
        return result(ID, NAME, DiagState::Attention, "No sound card listed", "ALSA listed no playback device.".into(), "The audio controller may need its kernel module; check Drivers before assuming a speaker fault.", true);
    }
    result(ID, NAME, DiagState::Pass, &format!("{cards} sound card{}", if cards == 1 { "" } else { "s" }), format!("ALSA reports {cards} playback card{}.", if cards == 1 { "" } else { "s" }), "", true)
}

fn diag_microphone(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "microphone";
    const NAME: &str = "Microphone input";
    let raw = text(runner, "arecord", &["-l"]);
    let devices = raw.lines().filter(|line| line.starts_with("card ")).count();
    if devices == 0 {
        result(ID, NAME, DiagState::Unavailable, "No capture device listed", "arecord found no recording device.".into(), "A desktop without a microphone reports this; it is not a fault.", true)
    } else {
        result(ID, NAME, DiagState::Pass, &format!("{devices} capture device{}", if devices == 1 { "" } else { "s" }), format!("arecord lists {devices} capture device{}.", if devices == 1 { "" } else { "s" }), "", true)
    }
}

fn diag_speakers(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "speakers";
    const NAME: &str = "Speakers and headphones";
    let raw = text(runner, "pactl", &["list", "short", "sinks"]);
    let sinks = raw.lines().filter(|line| !line.trim().is_empty()).count();
    if sinks == 0 {
        return result(ID, NAME, DiagState::Unavailable, "No audio server sink", "PipeWire or PulseAudio did not list an output.".into(), "The sound server may be stopped; this reading is unavailable, not a broken output.", false);
    }
    result(ID, NAME, DiagState::Pass, &format!("{sinks} output{}", if sinks == 1 { "" } else { "s" }), format!("The sound server lists {sinks} output sink{}.", if sinks == 1 { "" } else { "s" }), "", true)
}

fn diag_gpu(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "gpu";
    const NAME: &str = "Graphics availability";
    let raw = text(runner, "lspci", &["-nnk"]);
    if raw.trim().is_empty() {
        return result(ID, NAME, DiagState::Unavailable, "PCI bus not readable", "lspci did not answer.".into(), "Install pciutils or run this on the machine itself.", false);
    }
    let gpus = parse_lspci(&raw).into_iter().filter(|device| device.class == DeviceClass::Gpu).collect::<Vec<_>>();
    if gpus.is_empty() {
        return result(ID, NAME, DiagState::Unavailable, "No graphics device listed", "No VGA or 3D controller was found on the bus.".into(), "A virtual machine may expose a simple framebuffer only.", false);
    }
    if let Some(broken) = gpus.iter().find(|device| device.driver_state.is_issue()) {
        return result(ID, NAME, DiagState::Attention, "No driver bound", format!("{} has no kernel driver in use.", broken.name), "Open Drivers for the distribution package. Aether will not replace a working driver.", true);
    }
    let names: Vec<String> = gpus.iter().map(|device| device.driver.clone()).collect();
    result(ID, NAME, DiagState::Pass, "Driver bound", format!("{} graphics device{} using {}.", gpus.len(), if gpus.len() == 1 { "" } else { "s" }, names.join(", ")), "", true)
}

fn diag_display(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "display";
    const NAME: &str = "Display detection";
    let listing = text(runner, "ls", &["/sys/class/drm"]);
    if listing.trim().is_empty() {
        return result(ID, NAME, DiagState::Unavailable, "Display status not readable", "/sys/class/drm did not list any connector.".into(), "This is normal in some containers and virtual machines.", false);
    }
    let mut connected = 0;
    let mut ports = 0;
    for entry in listing.lines() {
        if !entry.contains('-') || entry.contains("Writeback") {
            continue;
        }
        ports += 1;
        if text(runner, "cat", &[&format!("/sys/class/drm/{entry}/status")]).trim().eq_ignore_ascii_case("connected") {
            connected += 1;
        }
    }
    if connected == 0 {
        result(ID, NAME, DiagState::Attention, "No display reports connected", format!("{ports} connector{} present, none connected.", if ports == 1 { "" } else { "s" }), "Check the cable at both ends. A virtual machine may not report a connector.", true)
    } else {
        result(ID, NAME, DiagState::Pass, &format!("{connected} display{} connected", if connected == 1 { "" } else { "s" }), format!("{connected} of {ports} connector{} report a display.", if ports == 1 { "" } else { "s" }), "", true)
    }
}

fn diag_storage(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "storage";
    const NAME: &str = "Storage health";
    let disks = parse_lsblk(&text(runner, "lsblk", &["-b", "-d", "-o", "NAME,MODEL,SIZE,ROTA,TRAN"]));
    let Some(disk) = disks.first() else {
        return result(ID, NAME, DiagState::Unavailable, "No disk listed", "lsblk returned no block device.".into(), "", false);
    };
    let raw = text(runner, "smartctl", &["-H", &format!("/dev/{}", disk.id)]);
    if raw.trim().is_empty() {
        return result(ID, NAME, DiagState::Unavailable, "SMART not available", format!("{} was found, but smartctl returned nothing.", disk.name), "Install smartmontools for a health reading. Aether will not call a drive healthy or failing without one.", false);
    }
    let lower = raw.to_lowercase();
    if lower.contains("passed") {
        result(ID, NAME, DiagState::Pass, "SMART passed", format!("{} reports PASSED. This is a measured self-assessment, not a guarantee.", disk.name), "", true)
    } else if lower.contains("failed") {
        result(ID, NAME, DiagState::Attention, "SMART reports a problem", format!("{} reports a failing self-assessment.", disk.name), "Back up now and check the full SMART report. One reading is a warning, not proof of imminent failure.", true)
    } else {
        result(ID, NAME, DiagState::Unavailable, "No SMART verdict", format!("{} answered but did not report PASSED or FAILED.", disk.name), "Some USB bridges hide SMART. Nothing is concluded from this.", false)
    }
}

fn diag_usb(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "usb";
    const NAME: &str = "USB connectivity";
    let raw = text(runner, "lsusb", &[]);
    let count = raw.lines().filter(|line| line.starts_with("Bus ")).count();
    if count == 0 {
        result(ID, NAME, DiagState::Unavailable, "No USB devices listed", "lsusb found no devices.".into(), "USB may be absent on this machine or hidden by the virtual machine.", false)
    } else {
        result(ID, NAME, DiagState::Pass, &format!("{count} USB device{}", if count == 1 { "" } else { "s" }), format!("{count} device{} enumerated on the USB bus.", if count == 1 { "" } else { "s" }), "", true)
    }
}

fn diag_battery(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "battery";
    const NAME: &str = "Battery condition";
    let capacity = text(runner, "cat", &["/sys/class/power_supply/BAT0/capacity"]);
    if capacity.trim().is_empty() {
        return result(ID, NAME, DiagState::Unavailable, "No battery", "This system does not expose a battery.".into(), "Desktops report this; it is not a fault.", false);
    }
    let full = text(runner, "cat", &["/sys/class/power_supply/BAT0/energy_full"]).trim().parse::<u64>().ok();
    let design = text(runner, "cat", &["/sys/class/power_supply/BAT0/energy_full_design"]).trim().parse::<u64>().ok();
    let status = text(runner, "cat", &["/sys/class/power_supply/BAT0/status"]);
    match (full, design) {
        (Some(full), Some(design)) if design > 0 => {
            let percent = full as f64 * 100.0 / design as f64;
            let state = if percent >= 80.0 { DiagState::Pass } else { DiagState::Attention };
            let summary = if percent >= 80.0 { "Battery in good shape" } else { "Battery has aged" };
            result(ID, NAME, state, summary, format!("{}% of design capacity · {} · {}% charge", percent.round(), status.trim(), capacity.trim()), "Capacity fade is normal. If runtime is too short, a replacement battery is the fix, not a software change.", true)
        }
        _ => result(ID, NAME, DiagState::Unavailable, "Capacity unknown", format!("{}% charge; the battery does not report design capacity.", capacity.trim()), "", true),
    }
}

fn diag_temperature(runner: &dyn Runner) -> Diagnostic {
    const ID: &str = "temperature";
    const NAME: &str = "Temperature sensors";
    let temperatures = parse_sensors(&text(runner, "sensors", &[]));
    let Some(hot) = temperatures.iter().max_by(|a, b| a.celsius.total_cmp(&b.celsius)) else {
        return result(ID, NAME, DiagState::Unavailable, "No sensor reading", "lm-sensors returned no temperature.".into(), "Install lm-sensors or load a hwmon driver. Aether will not invent a reading.", false);
    };
    let count = temperatures.len();
    if hot.celsius >= 90.0 {
        result(ID, NAME, DiagState::Attention, "Running hot", format!("Highest of {count} sensors: {} at {:.0} °C.", hot.label, hot.celsius), "Check vents and load. One sensor is a hint, not proof of damage.", true)
    } else {
        result(ID, NAME, DiagState::Pass, "Temperatures normal", format!("Highest of {count} sensors: {} at {:.0} °C.", hot.label, hot.celsius), "", true)
    }
}

