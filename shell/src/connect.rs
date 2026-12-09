//! Aether Connect engine.
//!
//! Discovery and transfers go through the Aether Connect service, which owns
//! the encrypted transport (Noise IK with per-device keys over Wi-Fi, Bluetooth
//! or the local link) and the QR pairing handshake. Aether reads its line
//! protocol, keeps every capability separately configurable, refuses off-link
//! peers, and never puts a credential into a capability.
//!
//! When the service is not installed the window says so and changes nothing.
//! Transfers are one streamed command each; progress, the receiver's digest and
//! the exit status are read as they arrive.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::store::{RunOutput, Runner};

/// Devices are re-listed slowly: discovery is a network scan, not a frame job.
pub const CONNECT_INTERVAL: Duration = Duration::from_secs(15);

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Overview,
    Devices,
    Transfers,
    Security,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Overview, Section::Devices, Section::Transfers, Section::Security];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Devices => "Devices",
            Section::Transfers => "Transfers",
            Section::Security => "Security",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transport {
    Wifi,
    Bluetooth,
    Lan,
    Qr,
}

impl Transport {
    pub fn label(self) -> &'static str {
        match self {
            Transport::Wifi => "Wi-Fi",
            Transport::Bluetooth => "Bluetooth",
            Transport::Lan => "Local network",
            Transport::Qr => "QR",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.trim() {
            "wifi" => Transport::Wifi,
            "bluetooth" | "bt" => Transport::Bluetooth,
            "lan" | "local" => Transport::Lan,
            "qr" => Transport::Qr,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceKind {
    Phone,
    Tablet,
    Laptop,
    Desktop,
    Unknown,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            DeviceKind::Phone => "Phone",
            DeviceKind::Tablet => "Tablet",
            DeviceKind::Laptop => "Laptop",
            DeviceKind::Desktop => "Desktop",
            DeviceKind::Unknown => "Device",
        }
    }

    fn parse(value: &str) -> Self {
        match value.trim() {
            "phone" => DeviceKind::Phone,
            "tablet" => DeviceKind::Tablet,
            "laptop" => DeviceKind::Laptop,
            "desktop" => DeviceKind::Desktop,
            _ => DeviceKind::Unknown,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    Android,
    Ios,
    Linux,
    Windows,
    Macos,
    Unknown,
}

impl Os {
    pub fn label(self) -> &'static str {
        match self {
            Os::Android => "Android",
            Os::Ios => "iOS / iPadOS",
            Os::Linux => "Linux",
            Os::Windows => "Windows",
            Os::Macos => "macOS",
            Os::Unknown => "Unknown system",
        }
    }

    /// iOS keeps background clipboard, message and media-control APIs closed to
    /// third-party desktop clients. Aether states that instead of pretending.
    pub fn restricted(self, capability: Capability) -> bool {
        self == Os::Ios
            && matches!(
                capability,
                Capability::Clipboard | Capability::Messages | Capability::MediaControls | Capability::Notifications
            )
    }

    pub fn restriction_note(self, capability: Capability) -> &'static str {
        if self.restricted(capability) {
            "iOS does not allow this in the background; the adapter can only offer it while the app is open"
        } else {
            ""
        }
    }

    fn parse(value: &str) -> Self {
        match value.trim() {
            "android" => Os::Android,
            "ios" | "ipados" => Os::Ios,
            "linux" => Os::Linux,
            "windows" => Os::Windows,
            "macos" | "osx" => Os::Macos,
            _ => Os::Unknown,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkState {
    Available,
    Pairing,
    Paired,
    Connected,
    Unreachable,
}

impl LinkState {
    pub fn label(self) -> &'static str {
        match self {
            LinkState::Available => "Available",
            LinkState::Pairing => "Pairing",
            LinkState::Paired => "Paired",
            LinkState::Connected => "Connected",
            LinkState::Unreachable => "Offline",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Capability {
    Clipboard,
    Notifications,
    Battery,
    Files,
    Links,
    Media,
    MediaControls,
    Messages,
}

impl Capability {
    pub const ALL: [Capability; 8] = [
        Capability::Clipboard,
        Capability::Notifications,
        Capability::Battery,
        Capability::Files,
        Capability::Links,
        Capability::Media,
        Capability::MediaControls,
        Capability::Messages,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Capability::Clipboard => "Clipboard",
            Capability::Notifications => "Notifications",
            Capability::Battery => "Battery status",
            Capability::Files => "File transfer",
            Capability::Links => "Shared links",
            Capability::Media => "Media library",
            Capability::MediaControls => "Media controls",
            Capability::Messages => "Messages",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Capability::Clipboard => "Text you copy on one device can be pasted on the other. Credentials are filtered out.",
            Capability::Notifications => "Mirrors notifications while this device is connected.",
            Capability::Battery => "Shows the other device's charge level.",
            Capability::Files => "Send, receive and share folders with an integrity check.",
            Capability::Links => "Open a link on the other device.",
            Capability::Media => "Browse photos and audio from the other device.",
            Capability::MediaControls => "Play, pause and skip what the other device is playing.",
            Capability::Messages => "Optional device-to-device messages inside Aether.",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.trim() {
            "clipboard" => Capability::Clipboard,
            "notifications" => Capability::Notifications,
            "battery" => Capability::Battery,
            "files" => Capability::Files,
            "links" => Capability::Links,
            "media" => Capability::Media,
            "controls" => Capability::MediaControls,
            "messages" => Capability::Messages,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Cap {
    pub capability: Capability,
    pub enabled: bool,
    pub available: bool,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: DeviceKind,
    pub os: Os,
    pub address: String,
    /// Key fingerprint the service authenticated. Shown so two screens can be
    /// compared; Aether never derives it from the device name.
    pub fingerprint: String,
    pub quality: u8,
    pub transports: Vec<Transport>,
    pub state: LinkState,
    pub caps: Vec<Cap>,
    pub battery: Option<u8>,
}

impl Device {
    pub fn cap(&self, capability: Capability) -> Option<&Cap> {
        self.caps.iter().find(|cap| cap.capability == capability)
    }

    pub fn cap_enabled(&self, capability: Capability) -> bool {
        self.cap(capability).is_some_and(|cap| cap.enabled && cap.available)
    }

    pub fn enabled_caps(&self) -> usize {
        self.caps.iter().filter(|cap| cap.enabled).count()
    }

    pub fn quality_label(&self) -> &'static str {
        match self.quality {
            80..=100 => "Excellent",
            60..=79 => "Good",
            35..=59 => "Fair",
            _ => "Weak",
        }
    }

    pub fn transport_labels(&self) -> String {
        self.transports.iter().map(|transport| transport.label()).collect::<Vec<_>>().join(" · ")
    }

    pub fn is_paired(&self) -> bool {
        matches!(self.state, LinkState::Paired | LinkState::Connected)
    }

    pub fn is_connected(&self) -> bool {
        self.state == LinkState::Connected
    }
}

#[derive(Clone, Debug)]
pub struct Pairing {
    pub device_id: String,
    pub device_name: String,
    pub code: String,
    pub attempts: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Send,
    Receive,
}

impl Direction {
    pub fn label(self) -> &'static str {
        match self {
            Direction::Send => "Sending",
            Direction::Receive => "Receiving",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TransferState {
    Queued,
    Running,
    Paused,
    Done,
    Cancelled,
    Failed(String),
}

impl TransferState {
    pub fn label(&self) -> &'static str {
        match self {
            TransferState::Queued => "Queued",
            TransferState::Running => "Transferring",
            TransferState::Paused => "Paused",
            TransferState::Done => "Complete",
            TransferState::Cancelled => "Cancelled",
            TransferState::Failed(_) => "Failed",
        }
    }

    pub fn finished(&self) -> bool {
        matches!(self, TransferState::Done | TransferState::Cancelled | TransferState::Failed(_))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Integrity {
    Pending,
    Verified,
    Failed,
}

impl Integrity {
    pub fn label(self) -> &'static str {
        match self {
            Integrity::Pending => "not verified",
            Integrity::Verified => "verified",
            Integrity::Failed => "digest mismatch",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Transfer {
    pub id: u64,
    pub device_id: String,
    pub device_name: String,
    pub name: String,
    pub path: String,
    pub direction: Direction,
    pub bytes: u64,
    pub total: u64,
    pub state: TransferState,
    pub integrity: Integrity,
    pub resumed: u32,
    pub resume: bool,
    pub note: String,
}

impl Transfer {
    pub fn percent(&self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        (self.bytes as f32 / self.total as f32).clamp(0.0, 1.0)
    }

    pub fn size_label(&self) -> String {
        if self.total > 0 {
            format!("{} of {}", format_bytes(self.bytes), format_bytes(self.total))
        } else {
            "size not reported".into()
        }
    }

    pub fn resumable(&self) -> bool {
        self.bytes > 0 && matches!(self.state, TransferState::Failed(_) | TransferState::Cancelled | TransferState::Paused)
    }
}

#[derive(Clone, Debug)]
pub struct EventItem {
    pub at: String,
    pub action: String,
    pub detail: String,
    pub ok: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub request: String,
    pub device_id: String,
    pub device_name: String,
    pub files: Vec<String>,
    pub sensitive: bool,
    pub body: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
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
    pub severity: Severity,
}

enum Event {
    Discovery(Box<Discovery>),
    Line { id: u64, line: String },
    Exit { id: u64, code: i32 },
}

#[derive(Clone, Debug, Default)]
pub struct Discovery {
    pub service: bool,
    pub devices: Vec<Device>,
    pub outbox: Vec<String>,
    pub rejected: usize,
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Connect {
    pub section: Section,
    pub service: bool,
    pub devices: Vec<Device>,
    pub pairing: Option<Pairing>,
    pub transfers: Vec<Transfer>,
    pub events: Vec<EventItem>,
    pub hints: Vec<Hint>,
    pub outbox: Vec<String>,
    pub notice: Option<String>,
    pub qr: String,
    pub ask: String,
    pub plan: Option<Plan>,
    pub code_input: String,
    pub rejections: u32,
    pub loaded: bool,
    pub loading: bool,
    pub clipboard_guard: bool,
    refreshes: usize,
    next_id: u64,
    completed: Option<(String, bool, String)>,
    rx: Option<Receiver<Event>>,
    runner: Arc<dyn Runner>,
    cancel: Arc<AtomicBool>,
    active: Option<u64>,
    pausing: bool,
    last_refresh: Instant,
    last_tick: Instant,
}

impl Connect {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let mut connect = Self {
            section: Section::Overview,
            service: false,
            devices: Vec::new(),
            pairing: None,
            transfers: Vec::new(),
            events: Vec::new(),
            hints: Vec::new(),
            outbox: Vec::new(),
            notice: None,
            qr: String::new(),
            ask: String::new(),
            plan: None,
            code_input: String::new(),
            rejections: 0,
            loaded: false,
            loading: false,
            clipboard_guard: true,
            refreshes: 0,
            next_id: 1,
            completed: None,
            rx: None,
            runner,
            cancel: Arc::new(AtomicBool::new(false)),
            active: None,
            pausing: false,
            last_refresh: Instant::now() - CONNECT_INTERVAL,
            last_tick: Instant::now(),
        };
        connect.refresh();
        connect
    }

    pub fn device(&self, id: &str) -> Option<&Device> {
        self.devices.iter().find(|device| device.id == id)
    }

    fn device_mut(&mut self, id: &str) -> Option<&mut Device> {
        self.devices.iter_mut().find(|device| device.id == id)
    }

    pub fn connected(&self) -> usize {
        self.devices.iter().filter(|device| device.is_connected()).count()
    }

    pub fn paired(&self) -> usize {
        self.devices.iter().filter(|device| device.is_paired()).count()
    }

    pub fn active_transfers(&self) -> usize {
        self.transfers.iter().filter(|transfer| !transfer.state.finished()).count()
    }

    pub fn verified(&self) -> usize {
        self.transfers
            .iter()
            .filter(|transfer| transfer.integrity == Integrity::Verified)
            .count()
    }

    pub fn job_running(&self) -> bool {
        self.active.is_some()
    }

    pub fn take_completion(&mut self) -> Option<(String, bool, String)> {
        self.completed.take()
    }

    pub fn tick(&mut self) {
        let gap = self.last_tick.elapsed();
        self.last_tick = Instant::now();
        if gap >= Duration::from_secs(120) {
            self.recompute();
        }
        if self.loading {
            return;
        }
        if self.last_refresh.elapsed() >= CONNECT_INTERVAL {
            self.refresh();
        }
    }

    pub fn refresh(&mut self) {
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        self.last_refresh = Instant::now();
        self.refreshes += 1;
        std::thread::spawn(move || {
            let discovery = engine::collect(runner.as_ref());
            let _ = tx.send(Event::Discovery(Box::new(discovery)));
        });
    }

    pub fn poll(&mut self) -> bool {
        let mut events = Vec::new();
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
        let got_discovery = events.iter().any(|event| matches!(event, Event::Discovery(_)));
        if disconnected && !got_discovery && self.active.is_none() {
            self.loading = false;
        }
        let mut changed = false;
        for event in events {
            match event {
                Event::Discovery(discovery) => {
                    self.service = discovery.service;
                    self.devices = merge(discovery.devices, &self.devices);
                    self.outbox = discovery.outbox;
                    self.rejections += discovery.rejected as u32;
                    self.loaded = true;
                    self.loading = false;
                    self.recompute();
                    changed = true;
                }
                Event::Line { id, line } => {
                    if self.apply_line(id, &line) {
                        changed = true;
                    }
                }
                Event::Exit { id, code } => {
                    self.finish(id, code);
                    changed = true;
                }
            }
        }
        self.start_next();
        changed
    }

    // -- discovery ---------------------------------------------------------

    fn apply_line(&mut self, id: u64, line: &str) -> bool {
        let Some(transfer) = self.transfers.iter_mut().find(|transfer| transfer.id == id) else {
            return false;
        };
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("progress ") {
            let mut parts = rest.split_whitespace();
            let sent = parts.next().and_then(|value| value.parse::<u64>().ok());
            let total = parts.next().and_then(|value| value.parse::<u64>().ok());
            if let Some(sent) = sent {
                transfer.bytes = sent;
                if let Some(total) = total {
                    transfer.total = total;
                }
                transfer.state = TransferState::Running;
                return true;
            }
        } else if let Some(rest) = line.strip_prefix("sha256 ") {
            let mut parts = rest.split_whitespace();
            let local = parts.next().unwrap_or_default();
            let remote = parts.next().unwrap_or_default();
            if !local.is_empty() && local == remote {
                transfer.integrity = Integrity::Verified;
            } else {
                transfer.integrity = Integrity::Failed;
                transfer.note = "The receiver's digest differs from the source".into();
            }
            return true;
        } else if let Some(rest) = line.strip_prefix("error ") {
            transfer.state = TransferState::Failed(rest.to_string());
            transfer.note = rest.to_string();
            return true;
        } else if line == "done" {
            if transfer.integrity == Integrity::Pending {
                transfer.note = "The receiver did not report a digest, so this file is not verified".into();
            }
            return true;
        }
        false
    }

    fn finish(&mut self, id: u64, code: i32) {
        let pausing = self.pausing;
        self.pausing = false;
        let Some(transfer) = self.transfers.iter_mut().find(|transfer| transfer.id == id) else {
            self.active = None;
            return;
        };
        let name = transfer.name.clone();
        let device = transfer.device_name.clone();
        if code == 0 {
            if transfer.integrity == Integrity::Failed {
                transfer.state = TransferState::Failed("Integrity check failed".into());
            } else {
                transfer.state = TransferState::Done;
                if transfer.integrity == Integrity::Verified {
                    transfer.note = "Digest matched at the receiver".into();
                }
            }
        } else if code == 130 {
            transfer.state = if pausing { TransferState::Paused } else { TransferState::Cancelled };
        } else if !matches!(transfer.state, TransferState::Failed(_)) {
            transfer.state = TransferState::Failed(format!("The transfer exited with {code}"));
        }
        let ok = transfer.integrity == Integrity::Verified && matches!(transfer.state, TransferState::Done);
        let integrity = transfer.integrity;
        self.events.insert(0, EventItem {
            at: now_label(),
            action: "transfer".into(),
            detail: format!("{name} to {device} · {}", integrity.label()),
            ok,
        });
        self.events.truncate(40);
        self.completed = Some((format!("{name} · {device}"), ok, if ok { "Digest verified".into() } else { "Transfer did not complete cleanly".into() }));
        self.active = None;
        self.cancel.store(false, Ordering::Relaxed);
        self.recompute();
    }

    fn start_next(&mut self) {
        if self.active.is_some() {
            return;
        }
        let Some(transfer) = self.transfers.iter().find(|transfer| transfer.state == TransferState::Queued) else {
            return;
        };
        let id = transfer.id;
        let device = transfer.device_id.clone();
        let path = transfer.path.clone();
        let direction = transfer.direction;
        let resume = transfer.resume;
        let runner = self.runner.clone();
        let cancel = self.cancel.clone();
        cancel.store(false, Ordering::Relaxed);
        self.active = Some(id);
        if let Some(transfer) = self.transfers.iter_mut().find(|transfer| transfer.id == id) {
            transfer.state = TransferState::Running;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let mut args = vec![
                match direction {
                    Direction::Send => "send".to_string(),
                    Direction::Receive => "fetch".to_string(),
                },
                "--id".to_string(),
                device,
            ];
            if direction == Direction::Send {
                args.push("--file".into());
                args.push(path);
            } else {
                args.push("--name".into());
                args.push(path);
            }
            if resume {
                args.push("--resume".into());
            }
            let refs: Vec<&str> = args.iter().map(|arg| arg.as_str()).collect();
            let sender = tx.clone();
            let result = runner.run_stream("aether-connect", &refs, &cancel, &mut |line| {
                let _ = sender.send(Event::Line { id, line: line.to_string() });
            });
            let code = result.unwrap_or(1);
            let _ = tx.send(Event::Exit { id, code });
        });
    }
}

fn merge(fresh: Vec<Device>, old: &[Device]) -> Vec<Device> {
    fresh
        .into_iter()
        .map(|mut device| {
            if let Some(previous) = old.iter().find(|previous| previous.id == device.id) {
                for cap in &mut device.caps {
                    if let Some(before) = previous.cap(cap.capability) {
                        cap.enabled = before.enabled;
                    }
                }
            }
            device
        })
        .collect()
}

fn now_label() -> String {
    chrono::Local::now().format("%-d %b %H:%M").to_string()
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    let value = bytes as f64;
    if value < KIB {
        format!("{bytes} B")
    } else if value < KIB * KIB {
        format!("{:.0} KB", value / KIB)
    } else if value < KIB * KIB * KIB {
        format!("{:.1} MB", value / (KIB * KIB))
    } else {
        format!("{:.2} GB", value / (KIB * KIB * KIB))
    }
}

mod engine;
mod support;

pub use engine::{contains_credential, is_on_link, sensitive_path};
pub use support::{demo_connect, self_test};
