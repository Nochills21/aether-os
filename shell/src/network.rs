//! Aether Network Center engine.
//!
//! Networking is read from NetworkManager (`nmcli`) and from the WireGuard and
//! OpenVPN tools a distribution ships. A missing service is reported as
//! unavailable; nothing is invented. Reads are cheap `nmcli` queries, run on a
//! worker thread at a slow cadence while the window is open, and diagnostics are
//! started by a person rather than polled.
//!
//! Changes (connecting, DNS, proxy, VPN, MAC randomization) become a
//! [`Pending`] request and only run after an explicit approval. Wi-Fi passwords
//! live in a [`Secret`] that is never printable, never logged, and is handed to
//! `nmcli` through a mode-0600 passwd-file instead of the process argument list.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::store::{RunOutput, Runner};

mod support;

#[allow(unused_imports)]
pub use support::{demo_network, self_test, ScriptRunner};

/// Read the link state every twenty seconds while the window is open. Network
/// changes are rare compared to a frame, and diagnostics are never automatic.
pub const NETWORK_INTERVAL: Duration = Duration::from_secs(20);
/// A gap between frames longer than this means the machine slept.
pub const RESUME_GAP: Duration = Duration::from_secs(45);

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Overview,
    Wifi,
    Ethernet,
    Vpn,
    Settings,
    Diagnostics,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::Overview,
        Section::Wifi,
        Section::Ethernet,
        Section::Vpn,
        Section::Settings,
        Section::Diagnostics,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Wifi => "Wi-Fi",
            Section::Ethernet => "Ethernet",
            Section::Vpn => "VPN",
            Section::Settings => "DNS & proxy",
            Section::Diagnostics => "Diagnostics",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Section::Overview => "What this machine is connected to, and what that link can actually do.",
            Section::Wifi => "Nearby networks, saved networks, and the one you are on.",
            Section::Ethernet => "Wired links, their addresses, and the speed the cable negotiates.",
            Section::Vpn => "Tunnels this machine can bring up, and what they do and do not protect.",
            Section::Settings => "DNS and proxy for this connection. Changes ask first.",
            Section::Diagnostics => "Tests you start yourself, with the numbers they returned.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinkState {
    Connected,
    Limited,
    Connecting,
    Disconnected,
    Unavailable,
}

impl LinkState {
    pub fn label(self) -> &'static str {
        match self {
            LinkState::Connected => "Connected",
            LinkState::Limited => "Connected · no internet",
            LinkState::Connecting => "Connecting",
            LinkState::Disconnected => "Disconnected",
            LinkState::Unavailable => "No networking service",
        }
    }

    pub fn is_up(self) -> bool {
        matches!(self, LinkState::Connected | LinkState::Limited)
    }

    pub fn parse(value: &str) -> Self {
        let value = value.trim().to_ascii_lowercase();
        if value.starts_with("connected") && (value.contains("(local") || value.contains("limited")) {
            LinkState::Limited
        } else if value.starts_with("connected") {
            LinkState::Connected
        } else if value.contains("connecting") || value.contains("activat") {
            LinkState::Connecting
        } else if value.contains("unavailable") || value.contains("unmanaged") {
            LinkState::Disconnected
        } else {
            LinkState::Disconnected
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Security {
    Open,
    Wep,
    Wpa2,
    Wpa3,
    Enterprise,
    Unknown,
}

impl Security {
    pub fn label(self) -> &'static str {
        match self {
            Security::Open => "Open",
            Security::Wep => "WEP",
            Security::Wpa2 => "WPA2",
            Security::Wpa3 => "WPA3",
            Security::Enterprise => "802.1X",
            Security::Unknown => "Unknown",
        }
    }

    pub fn secure(self) -> bool {
        !matches!(self, Security::Open)
    }

    pub fn parse(value: &str) -> Self {
        let value = value.trim().to_ascii_uppercase();
        if value.is_empty() || value == "--" {
            return Security::Open;
        }
        if value.contains("802.1X") || value.contains("WPA-EAP") {
            return Security::Enterprise;
        }
        if value.contains("WPA3") {
            return Security::Wpa3;
        }
        if value.contains("WPA2") || value.contains("WPA1 WPA2") {
            return Security::Wpa2;
        }
        if value.contains("WPA") {
            return Security::Wpa2;
        }
        if value.contains("WEP") {
            return Security::Wep;
        }
        Security::Unknown
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Medium {
    Wifi,
    Ethernet,
    Vpn,
    Loopback,
    Bridge,
    Other,
}

impl Medium {
    pub fn label(self) -> &'static str {
        match self {
            Medium::Wifi => "Wi-Fi",
            Medium::Ethernet => "Ethernet",
            Medium::Vpn => "VPN",
            Medium::Loopback => "Loopback",
            Medium::Bridge => "Bridge",
            Medium::Other => "Other",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "wifi" | "wifi p2p" | "802-11-wireless" => Medium::Wifi,
            "ethernet" | "802-3-ethernet" => Medium::Ethernet,
            "vpn" | "wireguard" | "tun" | "tap" => Medium::Vpn,
            "loopback" => Medium::Loopback,
            "bridge" => Medium::Bridge,
            _ => Medium::Other,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VpnKind {
    WireGuard,
    OpenVpn,
}

impl VpnKind {
    pub fn label(self) -> &'static str {
        match self {
            VpnKind::WireGuard => "WireGuard",
            VpnKind::OpenVpn => "OpenVPN",
        }
    }
}

#[derive(Clone, Debug)]
pub struct WifiNetwork {
    pub ssid: String,
    pub bssid: String,
    pub signal: u8,
    pub security: Security,
    pub channel: u32,
    pub rate_mbps: Option<u32>,
    pub saved: bool,
    pub active: bool,
}

impl WifiNetwork {
    pub fn band(&self) -> &'static str {
        match self.channel {
            1..=14 => "2.4 GHz",
            32..=68 => "5 GHz",
            96..=144 => "5 GHz",
            149..=177 => "5 GHz",
            _ if self.channel >= 181 => "6 GHz",
            _ => "unknown band",
        }
    }

    pub fn quality(&self) -> &'static str {
        match self.signal {
            75..=255 => "strong",
            50..=74 => "fair",
            25..=49 => "weak",
            _ => "very weak",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Interface {
    pub name: String,
    pub medium: Medium,
    pub state: LinkState,
    pub connection: String,
    pub mac: String,
    pub ipv4: String,
    pub ipv6: String,
    pub dns: Vec<String>,
    pub search: Vec<String>,
    pub gateway: String,
    pub link_speed_mbps: Option<u32>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub driver: String,
    pub mtu: Option<u32>,
}

impl Interface {
    pub fn has_address(&self) -> bool {
        !self.ipv4.is_empty() && self.ipv4 != "--"
    }
}

#[derive(Clone, Debug)]
pub struct SavedNetwork {
    pub name: String,
    pub medium: Medium,
    pub autoconnect: bool,
    pub active: bool,
    pub last_used: String,
}

#[derive(Clone, Debug)]
pub struct Vpn {
    pub name: String,
    pub kind: VpnKind,
    pub endpoint: String,
    pub dns: Vec<String>,
    pub active: bool,
    pub autoconnect: bool,
    pub handshake: Option<String>,
    pub rx: u64,
    pub tx: u64,
}

impl Vpn {
    /// A tunnel can be "up" and still not carry traffic. The UI says so rather
    /// than claiming a healthy VPN from the interface alone.
    pub fn healthy(&self) -> bool {
        self.active && self.handshake.as_deref().is_some_and(|value| !value.is_empty() && value != "never")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DnsMode {
    Automatic,
    Custom,
}

#[derive(Clone, Debug)]
pub struct DnsSettings {
    pub mode: DnsMode,
    pub servers: Vec<String>,
    pub search: Vec<String>,
    pub encrypted: bool,
    pub resolver: String,
}

impl Default for DnsSettings {
    fn default() -> Self {
        Self {
            mode: DnsMode::Automatic,
            servers: Vec::new(),
            search: Vec::new(),
            encrypted: false,
            resolver: "system resolver".into(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProxyMode {
    Off,
    Auto,
}

impl ProxyMode {
    pub fn label(self) -> &'static str {
        match self {
            ProxyMode::Off => "Off",
            ProxyMode::Auto => "Automatic (PAC)",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProxySettings {
    pub mode: Option<ProxyMode>,
    /// The PAC URL the automatic mode fetches. NetworkManager stores method and
    /// PAC URL only; per-protocol manual proxies are not part of its profile
    /// schema and Aether does not claim to set them.
    pub pac_url: String,
}

impl ProxySettings {
    pub fn mode(&self) -> ProxyMode {
        self.mode.unwrap_or(ProxyMode::Off)
    }
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub at: String,
    pub down_kbps: f64,
    pub up_kbps: f64,
}

#[derive(Clone, Debug)]
pub struct Measurement {
    pub at: String,
    pub ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub loss_percent: Option<f64>,
    pub down_mbps: Option<f64>,
    pub up_mbps: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Probes {
    pub gateway_ping: Option<Probe>,
    pub internet_ping: Option<Probe>,
    pub dns_query: Option<Probe>,
    pub dns_name: String,
    pub tested_at: String,
}

#[derive(Clone, Debug)]
pub struct Probe {
    pub ok: bool,
    pub avg_ms: Option<f64>,
    pub loss_percent: Option<f64>,
    pub detail: String,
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
            DiagStatus::Pass => "pass",
            DiagStatus::Warn => "attention",
            DiagStatus::Fail => "failed",
            DiagStatus::Skip => "not tested",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DiagCheck {
    pub id: &'static str,
    pub label: &'static str,
    pub status: DiagStatus,
    pub measured: String,
    pub detail: String,
    pub fix: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Support {
    pub network_manager: bool,
    pub nmcli: bool,
    pub wireguard: bool,
    pub openvpn: bool,
    pub bluetooth: bool,
    pub resolvectl: bool,
    pub curl: bool,
}

impl Support {
    pub fn any_vpn(&self) -> bool {
        self.wireguard || self.openvpn
    }
}

#[derive(Clone)]
pub struct AiAnswer {
    pub headline: String,
    pub body: String,
    pub evidence: Vec<String>,
    pub change: Option<Pending>,
}

/// A Wi-Fi password. Deliberately not `Debug`, not `Display`, and cleared when
/// dropped. It is never written to a log, a notification or the saved library.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Secret(value.into())
    }

    pub fn is_empty(&self) -> bool {
        self.0.trim().is_empty()
    }

    /// Only the command path reads the value, and only into a mode-0600 file.
    fn expose(&self) -> &str {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // `String::clear` drops the bytes; Rust does not promise zeroing, and
        // the documentation says exactly that rather than overclaiming.
        self.0.clear();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    ConnectSaved(String),
    ConnectWifi(String),
    Disconnect(String),
    Forget(String),
    Autoconnect(String, bool),
    VpnUp(String),
    VpnDown(String),
    Dns(Vec<String>),
    Proxy(ProxyMode, String),
    MacRandom(bool),
    Bluetooth(bool),
}

#[derive(Clone)]
pub struct Pending {
    pub change: Change,
    pub title: String,
    pub body: String,
    /// Present only for a new Wi-Fi password; never rendered after submission.
    pub secret: Option<Secret>,
}

impl Pending {
    pub fn needs_password(&self) -> bool {
        matches!(self.change, Change::ConnectWifi(_)) && self.secret.is_none()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub link: Option<LinkState>,
    pub primary: String,
    pub ssid: Option<String>,
    pub signal: Option<u8>,
    pub interfaces: Vec<Interface>,
    pub wifi: Vec<WifiNetwork>,
    pub saved: Vec<SavedNetwork>,
    pub vpns: Vec<Vpn>,
    pub dns: Option<DnsSettings>,
    pub proxy: Option<ProxySettings>,
    pub mac_randomization: Option<bool>,
    pub support: Support,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub connectivity: Option<String>,
    pub note: String,
}

enum Event {
    Snapshot(Box<Snapshot>),
    Done {
        ok: bool,
        message: String,
        probes: Option<Box<Probes>>,
        measurement: Option<Box<Measurement>>,
    },
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Network {
    pub section: Section,
    pub link: LinkState,
    pub primary: String,
    pub ssid: Option<String>,
    pub signal: Option<u8>,
    pub interfaces: Vec<Interface>,
    pub wifi: Vec<WifiNetwork>,
    pub saved: Vec<SavedNetwork>,
    pub vpns: Vec<Vpn>,
    pub dns: DnsSettings,
    pub proxy: ProxySettings,
    pub support: Support,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub history: Vec<Sample>,
    pub measurement: Option<Measurement>,
    pub probes: Probes,
    pub diagnostics: Vec<DiagCheck>,
    pub diagnosing: bool,
    pub measuring: bool,
    pub scanning: bool,
    pub loaded: bool,
    pub loading: bool,
    pub captured: bool,
    pub notice: Option<String>,
    pub ask: String,
    pub dns_input: String,
    pub proxy_input: String,
    pub answer: Option<AiAnswer>,
    pub pending: Option<Pending>,
    pub auth_ssid: Option<String>,
    pub auth_password: String,
    pub auth_error: Option<String>,
    pub mac_randomization: bool,
    pub bluetooth_networking: bool,
    pub resumes: u32,
    pub last_scan: String,
    pub last_change: Option<String>,
    rx: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    runner: Arc<dyn Runner>,
    last_refresh: Instant,
    last_tick: Instant,
    last_sample: Instant,
    last_rx: u64,
    last_tx: u64,
    refreshes: usize,
}

impl Network {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let mut network = Self::blank(runner);
        network.refresh();
        network
    }

    fn blank(runner: Arc<dyn Runner>) -> Self {
        Self {
            section: Section::Overview,
            link: LinkState::Disconnected,
            primary: String::new(),
            ssid: None,
            signal: None,
            interfaces: Vec::new(),
            wifi: Vec::new(),
            saved: Vec::new(),
            vpns: Vec::new(),
            dns: DnsSettings::default(),
            proxy: ProxySettings::default(),
            support: Support::default(),
            rx_bytes: 0,
            tx_bytes: 0,
            history: Vec::new(),
            measurement: None,
            probes: Probes::default(),
            diagnostics: Vec::new(),
            diagnosing: false,
            measuring: false,
            scanning: false,
            loaded: false,
            loading: false,
            captured: false,
            notice: None,
            ask: String::new(),
            dns_input: "1.1.1.1, 1.0.0.1".into(),
            proxy_input: "http://wpad/wpad.dat".into(),
            answer: None,
            pending: None,
            auth_ssid: None,
            auth_password: String::new(),
            auth_error: None,
            mac_randomization: false,
            bluetooth_networking: false,
            resumes: 0,
            last_scan: String::new(),
            last_change: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            runner,
            last_refresh: Instant::now() - NETWORK_INTERVAL,
            last_tick: Instant::now(),
            last_sample: Instant::now(),
            last_rx: 0,
            last_tx: 0,
            refreshes: 0,
        }
    }

    // -- state -------------------------------------------------------------

    pub fn active_interface(&self) -> Option<&Interface> {
        self.interfaces
            .iter()
            .find(|interface| interface.medium != Medium::Loopback && interface.has_address())
            .or_else(|| self.interfaces.iter().find(|interface| interface.medium != Medium::Loopback))
    }

    pub fn active_vpn(&self) -> Option<&Vpn> {
        self.vpns.iter().find(|vpn| vpn.active)
    }

    pub fn rx_label(&self) -> String {
        format_bytes(self.rx_bytes)
    }

    pub fn tx_label(&self) -> String {
        format_bytes(self.tx_bytes)
    }

    pub fn down_rate(&self) -> Option<f64> {
        self.history.last().map(|sample| sample.down_kbps)
    }

    pub fn up_rate(&self) -> Option<f64> {
        self.history.last().map(|sample| sample.up_kbps)
    }

    pub fn session_total(&self) -> String {
        let down: f64 = self.history.iter().map(|sample| sample.down_kbps).sum::<f64>() * 20.0 / 8.0;
        let up: f64 = self.history.iter().map(|sample| sample.up_kbps).sum::<f64>() * 20.0 / 8.0;
        format_bytes((down + up) as u64 * 1024)
    }

    pub fn signal_label(&self) -> String {
        self.signal.map(|signal| format!("{signal}% · {}", quality_label(signal))).unwrap_or_else(|| "not reported".into())
    }

    pub fn internet_speed_label(&self) -> String {
        match &self.measurement {
            Some(measure) => match (measure.down_mbps, measure.up_mbps) {
                (Some(down), Some(up)) => format!("{down:.1} / {up:.1} Mbit/s"),
                (Some(down), None) => format!("{down:.1} Mbit/s down"),
                _ => "measured, no rate".into(),
            },
            None => "not measured".into(),
        }
    }

    pub fn link_speed_label(&self) -> String {
        match self.active_interface().and_then(|interface| interface.link_speed_mbps) {
            Some(speed) => format!("{speed} Mbit/s link"),
            None => "link speed not reported".into(),
        }
    }

    pub fn subnet_label(&self) -> String {
        let interface = self.active_interface();
        match interface {
            Some(interface) if !interface.gateway.is_empty() && interface.gateway != "--" => {
                format!("{} via {}", interface.ipv4, interface.gateway)
            }
            Some(interface) if !interface.ipv4.is_empty() => interface.ipv4.clone(),
            _ => "no address".into(),
        }
    }

    pub fn saved_for(&self, ssid: &str) -> Option<&SavedNetwork> {
        self.saved.iter().find(|saved| saved.name.eq_ignore_ascii_case(ssid))
    }

    pub fn advice(&self) -> (String, String) {
        if !self.loaded {
            return (
                "Reading this machine's network state".into(),
                "Aether asks NetworkManager for the interfaces, addresses and nearby networks. Looking changes nothing.".into(),
            );
        }
        if !self.support.nmcli {
            return (
                "NetworkManager is not available".into(),
                "Aether Network Center controls links through NetworkManager. This system does not expose it, so the window only reports what the kernel shows.".into(),
            );
        }
        if let Some(failing) = self.diagnostics.iter().find(|check| check.status == DiagStatus::Fail) {
            return (
                format!("{} needs attention", failing.label),
                failing.fix.clone().unwrap_or_else(|| failing.detail.clone()),
            );
        }
        if let Some(vpn) = self.active_vpn() {
            if !vpn.healthy() {
                return (
                    "The VPN is up but not passing traffic".into(),
                    format!("{} has no recent handshake. A tunnel that cannot handshake still leaves the normal route in use; Aether does not call that protected.", vpn.name),
                );
            }
            return (
                format!("{} is carrying this connection", vpn.name),
                "Traffic to the internet goes through the tunnel. Local devices on your own network may still see this machine; a VPN is not anonymity.".into(),
            );
        }
        if self.link == LinkState::Limited {
            return (
                "The link is up but the internet is not reachable".into(),
                "Aether can check the gateway, DNS and a public address separately. Start Diagnostics to see which one is actually failing.".into(),
            );
        }
        if let Some(interface) = self.active_interface() {
            return (
                format!("Connected over {}", interface.medium.label()),
                format!(
                    "{} is up at {} with {} as its gateway. The negotiated link speed is not an internet speed; measure the internet side only when you want to.",
                    interface.name,
                    if interface.ipv4.is_empty() { "no address" } else { &interface.ipv4 },
                    if interface.gateway.is_empty() { "no gateway" } else { &interface.gateway }
                ),
            );
        }
        (
            "This machine is offline".into(),
            "No interface has an address. Saved networks can be joined from Wi-Fi; nothing is changed without asking.".into(),
        )
    }

    /// What Aether says when asked why the connection is slow. It quotes the
    /// measurement that exists and names the missing one instead of guessing.
    pub fn explain(&self) -> AiAnswer {
        let mut evidence = Vec::new();
        if let Some(interface) = self.active_interface() {
            evidence.push(format!("{} · {}", interface.name, self.subnet_label()));
        }
        evidence.push(format!("signal {}", self.signal_label()));
        evidence.push(format!("link {}", self.link_speed_label()));
        evidence.push(format!("internet {}", self.internet_speed_label()));
        if let Some(probes) = probe_evidence(&self.probes) {
            evidence.push(probes);
        }
        let failures: Vec<&DiagCheck> = self.diagnostics.iter().filter(|check| check.status == DiagStatus::Fail || check.status == DiagStatus::Warn).collect();
        if !failures.is_empty() {
            let first = failures[0];
            return AiAnswer {
                headline: format!("{} is the first thing to fix", first.label),
                body: first.fix.clone().unwrap_or_else(|| first.detail.clone()),
                evidence,
                change: None,
            };
        }
        if self.measurement.is_none() {
            return AiAnswer {
                headline: "The internet side has not been measured".into(),
                body: "Aether can see the link and the interface counters, but not what the internet path is doing. Run Diagnostics or measure internet speed; until then a slow connection is a symptom without a number.".into(),
                evidence,
                change: None,
            };
        }
        if self.signal.is_some_and(|signal| signal < 45) {
            return AiAnswer {
                headline: "The Wi-Fi signal is weak".into(),
                body: "A weak signal makes retries and latency worse even when the router has capacity. Moving closer or using 5 GHz where the router offers it usually helps more than any setting.".into(),
                evidence,
                change: None,
            };
        }
        AiAnswer {
            headline: "The link looks healthy at the numbers Aether has".into(),
            body: "Latency, packet loss and DNS responded within their thresholds. If an application still feels slow, the cause is more likely the far side or the application itself than this machine's link.".into(),
            evidence,
            change: None,
        }
    }

    pub fn ask(&mut self) {
        let text = self.ask.trim().to_string();
        if text.is_empty() {
            return;
        }
        let lower = text.to_lowercase();
        if lower.contains("dns") && (lower.contains("1.1.1.1") || lower.contains("8.8.8.8") || lower.contains("change") || lower.contains("set")) {
            let servers = if lower.contains("8.8.8.8") { vec!["8.8.8.8".to_string(), "8.8.4.4".to_string()] } else { vec!["1.1.1.1".to_string(), "1.0.0.1".to_string()] };
            let change = Change::Dns(servers.clone());
            self.answer = Some(AiAnswer {
                headline: "That changes DNS for this connection".into(),
                body: format!("Aether can set the DNS servers to {}. It needs your approval first, because a wrong resolver breaks name lookup for every application.", servers.join(", ")),
                evidence: vec![format!("current DNS: {}", if self.dns.servers.is_empty() { "automatic".into() } else { self.dns.servers.join(", ") })],
                change: Some(self.pending_for(change)),
            });
            return;
        }
        if lower.contains("vpn") && (lower.contains("connect") || lower.contains("on")) {
            if let Some(vpn) = self.vpns.iter().find(|vpn| !vpn.active) {
                let change = Change::VpnUp(vpn.name.clone());
                self.answer = Some(AiAnswer {
                    headline: format!("Bring up {}?", &vpn.name),
                    body: "Starting a tunnel changes where this machine's traffic goes, so Aether asks before it runs the command.".into(),
                    evidence: vec![format!("{} · {}", vpn.name, vpn.endpoint)],
                    change: Some(self.pending_for(change)),
                });
                return;
            }
        }
        if lower.contains("diagnos") || lower.contains("test") || lower.contains("slow") {
            self.answer = Some(self.explain());
            return;
        }
        self.answer = Some(self.explain());
    }

    fn pending_for(&self, change: Change) -> Pending {
        describe(change)
    }

    pub fn accept_answer_change(&mut self) {
        if let Some(answer) = &self.answer {
            if let Some(change) = &answer.change {
                self.pending = Some(change.clone());
                self.answer = None;
            }
        }
    }

    // -- refresh -----------------------------------------------------------

    pub fn tick(&mut self) {
        let gap = self.last_tick.elapsed();
        self.last_tick = Instant::now();
        if gap >= RESUME_GAP {
            self.resumes += 1;
            self.notice = Some("Resumed from sleep; the link is being read again.".into());
            self.refresh();
            return;
        }
        if self.loading || self.diagnosing || self.measuring {
            return;
        }
        if self.last_refresh.elapsed() >= NETWORK_INTERVAL {
            self.refresh();
        }
    }

    pub fn refresh(&mut self) {
        if self.loading || self.diagnosing || self.measuring {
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
            self.diagnosing = false;
            self.measuring = false;
            if self.notice.is_none() {
                self.notice = Some("The network query stopped before it reported a result.".into());
            }
        }
        let mut changed = false;
        for event in events {
            match event {
                Event::Snapshot(snapshot) => {
                    self.apply(*snapshot);
                    changed = true;
                }
                Event::Done { ok, message, probes, measurement } => {
                    self.loading = false;
                    self.diagnosing = false;
                    self.measuring = false;
                    if let Some(probes) = probes {
                        self.last_scan = if probes.tested_at.is_empty() { now_label() } else { probes.tested_at.clone() };
                        self.probes = *probes;
                        self.diagnostics = self.evaluate();
                    }
                    if let Some(measurement) = measurement {
                        self.measurement = Some(*measurement);
                    }
                    self.notice = Some(message.clone());
                    if ok {
                        self.last_change = Some(format!("{} · {}", now_label(), message));
                        self.refresh();
                    }
                    changed = true;
                }
            }
        }
        changed
    }

    fn apply(&mut self, snapshot: Snapshot) {
        if let Some(link) = snapshot.link {
            self.link = link;
        }
        if !snapshot.primary.is_empty() {
            self.primary = snapshot.primary.clone();
        }
        if snapshot.ssid.is_some() {
            self.ssid = snapshot.ssid.clone();
        }
        if snapshot.signal.is_some() {
            self.signal = snapshot.signal;
        }
        if !snapshot.interfaces.is_empty() {
            self.interfaces = snapshot.interfaces;
        }
        if !snapshot.wifi.is_empty() || self.wifi.is_empty() {
            self.wifi = snapshot.wifi;
        }
        if !snapshot.saved.is_empty() || self.saved.is_empty() {
            self.saved = snapshot.saved;
        }
        if !snapshot.vpns.is_empty() || self.vpns.is_empty() {
            self.vpns = snapshot.vpns;
        }
        if let Some(dns) = snapshot.dns {
            self.dns = dns;
        }
        if let Some(proxy) = snapshot.proxy {
            self.proxy = proxy;
        }
        if let Some(mac) = snapshot.mac_randomization {
            self.mac_randomization = mac;
        }
        self.support = snapshot.support;
        self.rx_bytes = snapshot.rx_bytes;
        self.tx_bytes = snapshot.tx_bytes;
        self.loaded = true;
        self.loading = false;
        if !snapshot.note.is_empty() && !self.support.nmcli {
            self.notice = Some(snapshot.note);
        }
        self.sample();
        if self.diagnostics.is_empty() && self.probes.internet_ping.is_some() {
            self.diagnostics = self.evaluate();
        }
    }

    fn sample(&mut self) {
        let elapsed = self.last_sample.elapsed().as_secs_f64().max(1.0);
        let down = self.rx_bytes.saturating_sub(self.last_rx) as f64 * 8.0 / 1000.0 / elapsed;
        let up = self.tx_bytes.saturating_sub(self.last_tx) as f64 * 8.0 / 1000.0 / elapsed;
        self.last_rx = self.rx_bytes;
        self.last_tx = self.tx_bytes;
        self.last_sample = Instant::now();
        self.history.push(Sample { at: now_label(), down_kbps: down, up_kbps: up });
        if self.history.len() > 90 {
            self.history.remove(0);
        }
    }

    // -- requests (approval required) --------------------------------------

    pub fn request(&mut self, change: Change) {
        self.pending = Some(describe(change));
        self.answer = None;
    }

    pub fn request_wifi(&mut self, ssid: &str, security: Security, password: String) {
        if security.secure() && password.trim().is_empty() {
            self.auth_error = Some("This network needs a password.".into());
            return;
        }
        let secret = if password.is_empty() { None } else { Some(Secret::new(password)) };
        self.auth_password.clear();
        self.auth_error = None;
        self.auth_ssid = None;
        self.pending = Some(Pending {
            change: Change::ConnectWifi(ssid.to_string()),
            title: format!("Join “{ssid}”?"),
            body: if security.secure() {
                format!("The {} key is passed to NetworkManager through a private file, never through the command line or a log. It is not shown again after this.", security.label())
            } else {
                "This network is open: traffic over it can be read by anyone nearby.".into()
            },
            secret,
        });
    }

    pub fn cancel_pending(&mut self) {
        self.pending = None;
        self.auth_password.clear();
        self.auth_error = None;
    }

    pub fn approve(&mut self) {
        let Some(pending) = self.pending.take() else { return };
        if self.loaded && !self.support.nmcli {
            self.auth_password.clear();
            self.notice = Some("NetworkManager is not available, so the change was not run.".into());
            return;
        }
        self.auth_password.clear();
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let result = execute(runner.as_ref(), &pending, &cancel);
            let _ = tx.send(Event::Done {
                ok: result.is_ok(),
                message: result.unwrap_or_else(|error| error),
                probes: None,
                measurement: None,
            });
        });
    }

    pub fn disconnect(&mut self) {
        let device = self.active_interface().map(|interface| interface.name.clone()).unwrap_or_default();
        if !device.is_empty() {
            self.request(Change::Disconnect(device));
        }
    }

    pub fn forget(&mut self, name: &str) {
        self.request(Change::Forget(name.to_string()));
    }

    pub fn toggle_autoconnect(&mut self, name: &str, on: bool) {
        self.request(Change::Autoconnect(name.to_string(), on));
    }

    pub fn toggle_vpn(&mut self, name: &str) {
        let active = self.vpns.iter().find(|vpn| vpn.name == name).map(|vpn| vpn.active).unwrap_or(false);
        self.request(if active { Change::VpnDown(name.to_string()) } else { Change::VpnUp(name.to_string()) });
    }

    pub fn set_dns(&mut self, servers: Vec<String>) {
        self.request(Change::Dns(servers));
    }

    pub fn set_proxy(&mut self, mode: ProxyMode, server: String) {
        self.request(Change::Proxy(mode, server));
    }

    pub fn set_mac_randomization(&mut self, on: bool) {
        self.request(Change::MacRandom(on));
    }

    pub fn set_bluetooth_networking(&mut self, on: bool) {
        self.request(Change::Bluetooth(on));
    }

    // -- diagnostics -------------------------------------------------------

    pub fn run_diagnostics(&mut self) {
        if self.diagnosing || self.loading {
            return;
        }
        let runner = self.runner.clone();
        let cancel = self.cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.diagnosing = true;
        std::thread::spawn(move || {
            let probes = probe(runner.as_ref(), &cancel);
            let _ = tx.send(Event::Done {
                ok: true,
                message: "Diagnostics finished. The numbers below are the probe output.".into(),
                probes: Some(Box::new(probes)),
                measurement: None,
            });
        });
    }

    /// Measure the internet side only when asked: one latency probe and a
    /// bounded download. The link's negotiated rate is shown separately and is
    /// never presented as an internet speed.
    pub fn measure_internet(&mut self) {
        if self.diagnosing || self.loading || self.measuring {
            return;
        }
        let runner = self.runner.clone();
        let cancel = self.cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.measuring = true;
        std::thread::spawn(move || {
            let measurement = measure(runner.as_ref(), &cancel);
            let message = match measurement.down_mbps {
                Some(mbps) => format!("Internet download measured at {mbps:.1} Mbit/s; this is not the link speed."),
                None => "The internet speed test did not return a rate; the path may be blocked or offline.".into(),
            };
            let _ = tx.send(Event::Done {
                ok: measurement.down_mbps.is_some(),
                message,
                probes: None,
                measurement: Some(Box::new(measurement)),
            });
        });
    }

    /// Turn the probes into checks. Pure, so the same rules are what the tests
    /// assert and what the window shows.
    pub fn evaluate(&self) -> Vec<DiagCheck> {
        let mut checks = Vec::new();
        let link_up = self.link.is_up();
        checks.push(DiagCheck {
            id: "link",
            label: "Link",
            status: if link_up { DiagStatus::Pass } else { DiagStatus::Fail },
            measured: match self.active_interface() {
                Some(interface) => format!("{} · {}", interface.name, interface.state.label()),
                None => "no interface".into(),
            },
            detail: if link_up {
                "An interface has a carrier and a configuration.".into()
            } else {
                "No interface is connected. Nothing above the link can be tested until one is.".to_string()
            },
            fix: if link_up { None } else { Some("Connect Wi-Fi or an Ethernet cable first.".into()) },
        });
        if !link_up {
            for (id, label) in [("gateway", "Gateway"), ("dns", "DNS"), ("internet", "Internet"), ("loss", "Packet loss"), ("latency", "Latency"), ("signal", "Signal"), ("vpn", "VPN")] {
                checks.push(DiagCheck {
                    id,
                    label,
                    status: DiagStatus::Skip,
                    measured: "not tested".into(),
                    detail: "This test needs a connected link.".into(),
                    fix: None,
                });
            }
            return checks;
        }
        checks.push(check_probe(
            "gateway",
            "Gateway",
            self.probes.gateway_ping.as_ref(),
            "The gateway did not answer. The problem is on the local link or the router, not the internet.",
            "The router answers; the local link is working.",
            "Check the cable or Wi-Fi link, then the router itself.",
        ));
        let dns = self.probes.dns_query.as_ref();
        checks.push(DiagCheck {
            id: "dns",
            label: "DNS",
            status: match dns {
                Some(probe) if probe.ok => DiagStatus::Pass,
                Some(_) => DiagStatus::Fail,
                None => DiagStatus::Skip,
            },
            measured: dns.map(|probe| probe.detail.clone()).unwrap_or_else(|| "not tested".into()),
            detail: if dns.is_some_and(|probe| probe.ok) {
                format!("A name was resolved through {}.", if self.dns.servers.is_empty() { "the system resolver" } else { &self.dns.servers[0] })
            } else if dns.is_some() {
                format!("Name lookup for {} failed. Addresses may still work; names will not.", self.probes.dns_name)
            } else {
                "No DNS query was run.".into()
            },
            fix: if dns.is_some_and(|probe| probe.ok) { None } else { Some("Try a different DNS server in DNS & proxy; Aether asks before applying it.".into()) },
        });
        checks.push(check_probe(
            "internet",
            "Internet",
            self.probes.internet_ping.as_ref(),
            "The internet address did not answer. The gateway may be fine while the uplink is not.",
            "A public address answers, so routing beyond the router works.",
            "The gateway answers, so the uplink or the far side is the problem; check the router's WAN status.",
        ));
        if let Some(probe) = &self.probes.internet_ping {
            let loss = probe.loss_percent.unwrap_or(0.0);
            checks.push(DiagCheck {
                id: "loss",
                label: "Packet loss",
                status: if loss >= 20.0 { DiagStatus::Fail } else if loss > 0.0 { DiagStatus::Warn } else { DiagStatus::Pass },
                measured: format!("{loss:.0}% of probes lost"),
                detail: if loss > 0.0 { "Lost probes cause retransmission and make everything feel slower.".into() } else { "Every probe came back.".to_string() },
                fix: if loss > 0.0 { Some("Weak Wi-Fi or a congested link is the usual cause; move closer or use Ethernet.".into()) } else { None },
            });
            checks.push(DiagCheck {
                id: "latency",
                label: "Latency",
                status: match probe.avg_ms {
                    Some(ms) if ms >= 150.0 => DiagStatus::Fail,
                    Some(ms) if ms >= 80.0 => DiagStatus::Warn,
                    Some(_) => DiagStatus::Pass,
                    None => DiagStatus::Skip,
                },
                measured: probe.avg_ms.map(|ms| format!("{ms:.0} ms average")).unwrap_or_else(|| "no timing".into()),
                detail: "Round-trip time to a public address, not to the application you are using.".into(),
                fix: Some("High latency with a healthy link is usually the path beyond this machine.".into()),
            });
        } else {
            for (id, label) in [("loss", "Packet loss"), ("latency", "Latency")] {
                checks.push(DiagCheck { id, label, status: DiagStatus::Skip, measured: "not tested".into(), detail: "Run the internet probe to measure this.".into(), fix: None });
            }
        }
        if let Some(signal) = self.signal {
            checks.push(DiagCheck {
                id: "signal",
                label: "Wi-Fi signal",
                status: if signal < 35 { DiagStatus::Fail } else if signal < 55 { DiagStatus::Warn } else { DiagStatus::Pass },
                measured: format!("{signal}% · {}", quality_label(signal)),
                detail: "Signal is the radio's own report; it is not a speed.".into(),
                fix: if signal < 55 { Some("Move closer to the access point or prefer 5 GHz.".into()) } else { None },
            });
        } else {
            checks.push(DiagCheck { id: "signal", label: "Wi-Fi signal", status: DiagStatus::Skip, measured: "wired link".into(), detail: "No radio is carrying this connection.".into(), fix: None });
        }
        match self.active_vpn() {
            None => checks.push(DiagCheck { id: "vpn", label: "VPN", status: DiagStatus::Skip, measured: "no tunnel".into(), detail: "No VPN is active, so there is no tunnel to test.".into(), fix: None }),
            Some(vpn) => checks.push(DiagCheck {
                id: "vpn",
                label: "VPN",
                status: if vpn.healthy() { DiagStatus::Pass } else { DiagStatus::Fail },
                measured: format!("{} · {}", vpn.name, vpn.handshake.clone().unwrap_or_else(|| "no handshake".into())),
                detail: if vpn.healthy() { "The tunnel reports a recent handshake.".into() } else { "The interface is up but no handshake has completed, so traffic may not be tunnelled.".to_string() },
                fix: if vpn.healthy() { None } else { Some("Bring the tunnel down and up again; check the server address and keys.".into()) },
            }),
        }
        checks
    }

    pub fn diagnostic_summary(&self) -> String {
        if self.diagnostics.is_empty() {
            return "No test has been run.".into();
        }
        let fail = self.diagnostics.iter().filter(|check| check.status == DiagStatus::Fail).count();
        let warn = self.diagnostics.iter().filter(|check| check.status == DiagStatus::Warn).count();
        let pass = self.diagnostics.iter().filter(|check| check.status == DiagStatus::Pass).count();
        if fail > 0 {
            format!("{fail} failed · {warn} attention · {pass} passed")
        } else if warn > 0 {
            format!("{warn} attention · {pass} passed")
        } else {
            format!("{pass} passed · nothing failed")
        }
    }

    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    /// Capture-only: a genuinely offline machine, so the window can be reviewed
    /// in the state a failed link actually produces.
    pub fn apply_offline_demo(&mut self) {
        self.link = LinkState::Disconnected;
        self.ssid = None;
        self.signal = None;
        self.wifi.clear();
        self.saved.clear();
        self.vpns.clear();
        for interface in &mut self.interfaces {
            interface.state = LinkState::Disconnected;
            interface.connection.clear();
            interface.ipv4.clear();
            interface.ipv6.clear();
            interface.gateway.clear();
            interface.dns.clear();
        }
        self.dns.servers.clear();
        self.measurement = None;
        self.probes = Probes::default();
        self.diagnostics = self.evaluate();
        self.last_scan = "13:20".into();
        self.notice = None;
    }

    /// Capture-only: a link that is up while DNS and the internet fail, so the
    /// diagnostics window can be reviewed with real failure states.
    pub fn apply_failure_demo(&mut self) {
        self.probes.gateway_ping = Some(Probe { ok: true, avg_ms: Some(2.0), loss_percent: Some(0.0), detail: "2 ms avg · 0% loss".into() });
        self.probes.internet_ping = Some(Probe { ok: false, avg_ms: None, loss_percent: Some(100.0), detail: "100% loss".into() });
        self.probes.dns_query = Some(Probe { ok: false, avg_ms: None, loss_percent: None, detail: "no answer from resolver".into() });
        self.diagnostics = self.evaluate();
        self.measurement = None;
        self.last_scan = "13:12".into();
        self.notice = None;
    }
}

fn check_probe(id: &'static str, label: &'static str, probe: Option<&Probe>, fail_detail: &'static str, pass_detail: &'static str, fix: &'static str) -> DiagCheck {
    let status = match probe {
        Some(probe) if probe.ok => DiagStatus::Pass,
        Some(_) => DiagStatus::Fail,
        None => DiagStatus::Skip,
    };
    DiagCheck {
        id,
        label,
        status,
        measured: probe.map(|probe| probe.detail.clone()).unwrap_or_else(|| "not tested".into()),
        detail: match status {
            DiagStatus::Pass => pass_detail.into(),
            DiagStatus::Skip => "No probe was run.".into(),
            _ => fail_detail.into(),
        },
        fix: if status == DiagStatus::Fail { Some(fix.into()) } else { None },
    }
}

fn probe_evidence(probes: &Probes) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(probe) = &probes.gateway_ping {
        parts.push(format!("gateway {}", probe.detail));
    }
    if let Some(probe) = &probes.internet_ping {
        parts.push(format!("internet {}", probe.detail));
    }
    if let Some(probe) = &probes.dns_query {
        parts.push(format!("DNS {}", probe.detail));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn describe(change: Change) -> Pending {
    match change {
        Change::ConnectSaved(name) => Pending {
            title: format!("Connect to “{name}”?"),
            body: "The saved profile is brought up with NetworkManager. Nothing else on the machine is changed.".into(),
            change: Change::ConnectSaved(name),
            secret: None,
        },
        Change::ConnectWifi(ssid) => Pending {
            title: format!("Join “{ssid}”?"),
            body: "A new profile is created for this network.".into(),
            change: Change::ConnectWifi(ssid),
            secret: None,
        },
        Change::Disconnect(device) => Pending {
            title: format!("Disconnect {device}?"),
            body: "Everything using this link stops until it connects again.".into(),
            change: Change::Disconnect(device),
            secret: None,
        },
        Change::Forget(name) => Pending {
            title: format!("Forget “{name}”?"),
            body: "The saved profile and its key material are removed from NetworkManager. This cannot be undone from Aether.".into(),
            change: Change::Forget(name),
            secret: None,
        },
        Change::Autoconnect(name, on) => Pending {
            title: if on { format!("Connect “{name}” automatically?") } else { format!("Stop connecting “{name}” automatically?") },
            body: "Automatic connection decides where this machine joins when it starts or moves.".into(),
            change: Change::Autoconnect(name, on),
            secret: None,
        },
        Change::VpnUp(name) => Pending {
            title: format!("Bring up “{name}”?"),
            body: "Traffic to the internet moves through the tunnel when the handshake succeeds. A VPN hides traffic from the local network; it does not make you anonymous.".into(),
            change: Change::VpnUp(name),
            secret: None,
        },
        Change::VpnDown(name) => Pending {
            title: format!("Bring down “{name}”?"),
            body: "Traffic returns to the normal route immediately.".into(),
            change: Change::VpnDown(name),
            secret: None,
        },
        Change::Dns(servers) => Pending {
            title: "Change DNS for this connection?".into(),
            body: format!("Name lookup will use {}. A resolver that does not answer breaks every name on this machine.", servers.join(", ")),
            change: Change::Dns(servers),
            secret: None,
        },
        Change::Proxy(mode, pac) => Pending {
            title: format!("Use the {} proxy method?", mode.label()),
            body: match (mode, pac.is_empty()) {
                (ProxyMode::Off, _) => "NetworkManager will stop handing a proxy to applications that honour it.".into(),
                (ProxyMode::Auto, true) => "Applications that honour the system proxy will use automatic discovery (WPAD).".into(),
                (ProxyMode::Auto, false) => format!("Applications that honour the system proxy will fetch the PAC file at {pac}."),
            },
            change: Change::Proxy(mode, pac),
            secret: None,
        },
        Change::MacRandom(bool) => Pending {
            title: if bool { "Randomize the Wi-Fi MAC address?" } else { "Use the hardware MAC address?" }.to_string(),
            body: "Networks that pin a device to its address may refuse it. The change applies the next time this network is joined.".into(),
            change: Change::MacRandom(bool),
            secret: None,
        },
        Change::Bluetooth(bool) => Pending {
            title: if bool { "Allow Bluetooth?" } else { "Block Bluetooth?" }.to_string(),
            body: "This asks rfkill to unblock or block the Bluetooth adapter. AetherOS does not build a PAN or share a connection itself; pairing and any Bluetooth networking are done by the Bluetooth stack.".into(),
            change: Change::Bluetooth(bool),
            secret: None,
        },
    }
}

fn execute(runner: &dyn Runner, pending: &Pending, cancel: &AtomicBool) -> Result<String, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("The change was cancelled before it ran.".into());
    }
    match &pending.change {
        Change::ConnectSaved(name) => command(runner, "nmcli", &["connection", "up", name.as_str()]).map(|_| format!("{name} is connected.")),
        Change::ConnectWifi(ssid) => {
            let Some(secret) = &pending.secret else {
                return Err("This network needs a password, and none was supplied.".into());
            };
            let path = write_passwd_file(secret)?;
            let result = command(runner, "nmcli", &["device", "wifi", "connect", ssid.as_str(), "passwd-file", path.to_str().unwrap_or_default()]);
            let _ = std::fs::remove_file(&path);
            result.map(|_| format!("Joined {ssid}."))
        }
        Change::Disconnect(device) => command(runner, "nmcli", &["device", "disconnect", device.as_str()]).map(|_| format!("{device} is disconnected.")),
        Change::Forget(name) => command(runner, "nmcli", &["connection", "delete", name.as_str()]).map(|_| format!("{name} was forgotten.")),
        Change::Autoconnect(name, on) => command(
            runner,
            "nmcli",
            &["connection", "modify", name.as_str(), "connection.autoconnect", if *on { "yes" } else { "no" }],
        )
        .map(|_| format!("{name} will {} connect automatically.", if *on { "now" } else { "no longer" })),
        Change::VpnUp(name) => command(runner, "nmcli", &["connection", "up", name.as_str()]).map(|_| format!("{name} is up.")),
        Change::VpnDown(name) => command(runner, "nmcli", &["connection", "down", name.as_str()]).map(|_| format!("{name} is down.")),
        Change::Dns(servers) => {
            let profile = profile_name(runner)?;
            let joined = servers.join(",");
            let args = ["connection", "modify", profile.as_str(), "ipv4.dns", joined.as_str(), "ipv6.dns", joined.as_str()];
            command(runner, "nmcli", &args)?;
            command(runner, "nmcli", &["connection", "up", profile.as_str()])?;
            Ok(if servers.is_empty() {
                "DNS returned to the servers the connection provides.".to_string()
            } else {
                format!("DNS set to {}.", servers.join(", "))
            })
        }
        Change::Proxy(mode, pac) => {
            let profile = profile_name(runner)?;
            let method = match mode {
                ProxyMode::Off => "none",
                ProxyMode::Auto => "auto",
            };
            command(
                runner,
                "nmcli",
                &["connection", "modify", profile.as_str(), "proxy.method", method, "proxy.pac-url", pac.as_str()],
            )?;
            Ok(format!("Proxy method set to {}.", mode.label()))
        }
        Change::MacRandom(on) => {
            let profile = profile_name(runner)?;
            command(
                runner,
                "nmcli",
                &["connection", "modify", profile.as_str(), "wifi.cloned-mac-address", if *on { "random" } else { "permanent" }],
            )?;
            Ok(if *on { "The next join uses a random MAC address.".into() } else { "The hardware address will be used.".to_string() })
        }
        Change::Bluetooth(on) => {
            command(runner, "rfkill", &[if *on { "unblock" } else { "block" }, "bluetooth"])
                .map(|_| if *on { "Bluetooth networking is allowed.".into() } else { "Bluetooth is blocked.".to_string() })
        }
    }
}

fn command(runner: &dyn Runner, program: &str, args: &[&str]) -> Result<RunOutput, String> {
    let output = runner.run(program, args)?;
    if output.code == 0 {
        Ok(output)
    } else {
        let message = output.stderr.trim();
        Err(if message.is_empty() {
            format!("{program} exited with {}", output.code)
        } else {
            short_error(message)
        })
    }
}

fn short_error(message: &str) -> String {
    const MAX: usize = 160;
    let line = message.lines().last().unwrap_or(message).trim();
    if line.chars().count() <= MAX {
        line.to_string()
    } else {
        format!("{}…", line.chars().take(MAX).collect::<String>())
    }
}

/// The profile (connection) name, which is what `nmcli connection modify` and
/// `connection up` take — not the device name.
fn profile_name(runner: &dyn Runner) -> Result<String, String> {
    let name = runner
        .run("nmcli", &["-t", "-f", "NAME,DEVICE", "connection", "show", "--active"])
        .ok()
        .and_then(|output| {
            output.stdout.lines().find_map(|line| {
                let fields = split_terse(line);
                (fields.len() >= 2 && fields[1] != "lo" && !fields[1].is_empty()).then(|| fields[0].clone())
            })
        });
    match name {
        Some(name) if !name.is_empty() => Ok(name),
        _ => Err("No active connection profile to change.".into()),
    }
}

fn active_device(runner: &dyn Runner) -> String {
    runner
        .run("nmcli", &["-t", "-f", "DEVICE,STATE", "device", "status"])
        .ok()
        .and_then(|output| {
            output
                .stdout
                .lines()
                .find_map(|line| {
                    let fields = split_terse(line);
                    (fields.len() >= 2 && fields[1].starts_with("connected") && fields[0] != "lo").then(|| fields[0].clone())
                })
        })
        .unwrap_or_else(|| "".into())
}

/// Write the Wi-Fi key to a private file for `nmcli passwd-file`. The path is
/// unique per call, mode 0600 on Unix, and removed by the caller.
fn write_passwd_file(secret: &Secret) -> Result<std::path::PathBuf, String> {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!(
        "aether-wifi-{}-{}.passwd",
        std::process::id(),
        chrono::Local::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path).map_err(|error| format!("secret file: {error}"))?;
    writeln!(file, "802-11-wireless-security.psk:{}", secret.expose()).map_err(|error| format!("secret file: {error}"))?;
    Ok(path)
}

// ---------------------------------------------------------------------------
// Reading the system
// ---------------------------------------------------------------------------

fn collect(runner: &dyn Runner) -> Snapshot {
    let mut snapshot = Snapshot::default();
    let version = runner.run("nmcli", &["--version"]);
    let Ok(version) = version else {
        snapshot.link = Some(LinkState::Unavailable);
        snapshot.note = "NetworkManager is not installed, so links cannot be read or changed here.".into();
        return snapshot;
    };
    snapshot.support.network_manager = version.code == 0;
    snapshot.support.nmcli = version.code == 0;
    if version.code != 0 {
        snapshot.link = Some(LinkState::Unavailable);
        snapshot.note = "nmcli did not answer; NetworkManager may not be running.".into();
        return snapshot;
    }
    snapshot.support.wireguard = runner.run("wg", &["--version"]).is_ok_and(|out| out.code == 0);
    snapshot.support.openvpn = runner.run("openvpn", &["--version"]).is_ok_and(|out| out.code == 0);
    snapshot.support.resolvectl = runner.run("resolvectl", &["--version"]).is_ok_and(|out| out.code == 0);
    snapshot.support.bluetooth = runner.run("rfkill", &["--version"]).is_ok_and(|out| out.code == 0) || std::path::Path::new("/sys/class/bluetooth").exists();

    let devices = runner.run("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device", "status"]).map(|out| out.stdout).unwrap_or_default();
    let active = runner.run("nmcli", &["-t", "-f", "NAME,TYPE,DEVICE", "connection", "show", "--active"]).map(|out| out.stdout).unwrap_or_default();
    let saved = runner.run("nmcli", &["-t", "-f", "NAME,TYPE,AUTOCONNECT", "connection", "show"]).map(|out| out.stdout).unwrap_or_default();
    let wifi = runner.run("nmcli", &["-t", "-f", "IN-USE,SSID,BSSID,SIGNAL,SECURITY,CHAN,RATE", "device", "wifi", "list"]).map(|out| out.stdout).unwrap_or_default();

    let active_connections = parse_active_connections(&active);
    for line in devices.lines() {
        let fields = split_terse(line);
        if fields.len() < 4 {
            continue;
        }
        let interface = Interface {
            name: fields[0].clone(),
            medium: Medium::parse(&fields[1]),
            state: LinkState::parse(&fields[2]),
            connection: fields[3].clone(),
            mac: String::new(),
            ipv4: String::new(),
            ipv6: String::new(),
            dns: Vec::new(),
            search: Vec::new(),
            gateway: String::new(),
            link_speed_mbps: None,
            rx_bytes: 0,
            tx_bytes: 0,
            driver: String::new(),
            mtu: None,
        };
        snapshot.interfaces.push(interface);
    }
    for interface in &mut snapshot.interfaces {
        if interface.medium == Medium::Loopback {
            continue;
        }
        let show = runner
            .run("nmcli", &["-t", "-f", "GENERAL.HWADDR,GENERAL.DRIVER,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP4.DOMAIN,IP6.ADDRESS,MTU", "device", "show", interface.name.as_str()])
            .map(|out| out.stdout)
            .unwrap_or_default();
        let fields = parse_device_show(&show);
        if let Some(mac) = fields.get("GENERAL.HWADDR") {
            interface.mac = mac.clone();
        }
        if let Some(driver) = fields.get("GENERAL.DRIVER") {
            interface.driver = driver.clone();
        }
        if let Some(address) = fields.get("IP4.ADDRESS") {
            interface.ipv4 = address.split(',').next().unwrap_or(address).to_string();
        }
        if let Some(gateway) = fields.get("IP4.GATEWAY") {
            interface.gateway = gateway.clone();
        }
        if let Some(dns) = fields.get("IP4.DNS") {
            interface.dns = dns.split(',').map(|server| server.trim().to_string()).filter(|server| !server.is_empty()).collect();
        }
        if let Some(address) = fields.get("IP6.ADDRESS") {
            interface.ipv6 = address.split(',').next().unwrap_or(address).to_string();
        }
        if let Some(mtu) = fields.get("MTU") {
            interface.mtu = mtu.parse().ok();
        }
        // nmcli reports search domains as IP4.DOMAIN or IP4.DOMAIN[1], IP4.DOMAIN[2]…
        for (key, value) in &fields {
            if key.starts_with("IP4.DOMAIN") {
                interface.search.extend(value.split(',').map(|domain| domain.trim().to_string()).filter(|domain| !domain.is_empty()));
            }
        }
        if interface.medium == Medium::Ethernet {
            interface.link_speed_mbps = ethernet_speed(&interface.name);
        }
    }

    // DNS-over-TLS is read from the resolver's own status, not inferred from the
    // DNS server address: a local stub resolver alone proves nothing.
    let dot = if snapshot.support.resolvectl {
        runner.run("resolvectl", &["status"]).ok().map(|out| out.stdout).unwrap_or_default()
    } else {
        String::new()
    };
    let encrypted = dot.contains("+DNSOverTLS") || dot.contains("DNSOverTLS=yes");

    snapshot.primary = snapshot
        .interfaces
        .iter()
        .find(|interface| interface.medium != Medium::Loopback && !interface.ipv4.is_empty())
        .map(|interface| interface.name.clone())
        .unwrap_or_default();
    if let Some(primary) = snapshot.interfaces.iter().find(|interface| interface.name == snapshot.primary) {
        snapshot.link = Some(primary.state);
        snapshot.rx_bytes = read_u64(&format!("/sys/class/net/{}/statistics/rx_bytes", primary.name));
        snapshot.tx_bytes = read_u64(&format!("/sys/class/net/{}/statistics/tx_bytes", primary.name));
        snapshot.dns = Some(DnsSettings {
            mode: if primary.dns.is_empty() { DnsMode::Automatic } else { DnsMode::Custom },
            servers: primary.dns.clone(),
            search: primary.search.clone(),
            encrypted,
            resolver: if snapshot.support.resolvectl { "systemd-resolved".into() } else { "system DNS".into() },
        });
        // Proxy and MAC state are read back from the active profile rather than
        // assumed; NetworkManager stores the proxy method and PAC URL only.
        if !primary.connection.is_empty() {
            let name = primary.connection.as_str();
            if let Ok(output) = runner.run("nmcli", &["-t", "-f", "proxy.method,proxy.pac-url", "connection", "show", name]) {
                let fields = parse_device_show(&output.stdout);
                snapshot.proxy = Some(ProxySettings {
                    mode: Some(match fields.get("proxy.method").map(String::as_str) {
                        Some("auto") => ProxyMode::Auto,
                        _ => ProxyMode::Off,
                    }),
                    pac_url: fields.get("proxy.pac-url").cloned().unwrap_or_default(),
                });
            }
            if primary.medium == Medium::Wifi {
                if let Ok(output) = runner.run("nmcli", &["-t", "-f", "802-11-wireless.cloned-mac-address", "connection", "show", name]) {
                    let value = parse_device_show(&output.stdout)
                        .get("802-11-wireless.cloned-mac-address")
                        .cloned()
                        .unwrap_or_default();
                    snapshot.mac_randomization = Some(matches!(value.as_str(), "random" | "stable"));
                }
            }
        }
        if primary.medium == Medium::Wifi {
            snapshot.ssid = Some(primary.connection.clone());
            snapshot.signal = snapshot.wifi.iter().find(|network| network.active).map(|network| network.signal);
        }
    } else {
        snapshot.link = Some(LinkState::Disconnected);
    }

    snapshot.wifi = parse_wifi_list(&wifi);
    snapshot.saved = parse_connections(&saved, &active_connections);
    for network in &mut snapshot.wifi {
        network.saved = snapshot.saved.iter().any(|saved| saved.name.eq_ignore_ascii_case(&network.ssid));
        network.active = network.active || snapshot.ssid.as_deref() == Some(network.ssid.as_str());
    }
    // Wi-Fi reports the rate of the active BSS; the link-speed label says it is
    // the rate the radio reported, never an internet measurement.
    if let Some(rate) = snapshot.wifi.iter().find(|network| network.active).and_then(|network| network.rate_mbps) {
        if let Some(interface) = snapshot
            .interfaces
            .iter_mut()
            .find(|interface| interface.name == snapshot.primary && interface.medium == Medium::Wifi)
        {
            interface.link_speed_mbps = Some(rate);
        }
    }
    snapshot.vpns = parse_vpns(&saved, &active_connections);
    snapshot.connectivity = runner
        .run("nmcli", &["networking", "connectivity", "check"])
        .ok()
        .map(|out| out.stdout.trim().to_string());
    if snapshot.connectivity.as_deref() == Some("limited") {
        snapshot.link = Some(LinkState::Limited);
    }
    snapshot
}

fn ethernet_speed(name: &str) -> Option<u32> {
    std::fs::read_to_string(format!("/sys/class/net/{name}/speed"))
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|speed| *speed > 0)
}

fn read_u64(path: &str) -> u64 {
    std::fs::read_to_string(path).ok().and_then(|value| value.trim().parse().ok()).unwrap_or(0)
}

/// Split one `nmcli -t` line. NetworkManager escapes `:` and `\` with a
/// backslash, so a naive split corrupts every SSID with a colon.
pub fn split_terse(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for character in line.trim_end_matches('\r').chars() {
        if escaped {
            current.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == ':' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(character);
        }
    }
    if escaped {
        current.push('\\');
    }
    fields.push(current);
    fields
}

pub fn parse_wifi_list(output: &str) -> Vec<WifiNetwork> {
    let mut networks = Vec::new();
    for line in output.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let fields = split_terse(line);
        if fields.len() < 7 {
            continue;
        }
        let channel: u32 = fields[5].parse().unwrap_or(0);
        let rate = fields[6].split_whitespace().next().and_then(|value| value.parse::<u32>().ok());
        let signal = fields[3].parse::<i32>().unwrap_or(0).clamp(0, 100) as u8;
        networks.push(WifiNetwork {
            ssid: fields[1].clone(),
            bssid: fields[2].clone(),
            signal,
            security: Security::parse(&fields[4]),
            channel,
            rate_mbps: rate,
            saved: false,
            active: fields[0].trim() == "*",
        });
    }
    networks.sort_by(|a, b| b.active.cmp(&a.active).then(b.signal.cmp(&a.signal)).then(a.ssid.cmp(&b.ssid)));
    networks.dedup_by(|a, b| a.ssid == b.ssid);
    networks
}

pub fn parse_active_connections(output: &str) -> BTreeMap<String, (String, String)> {
    let mut map = BTreeMap::new();
    for line in output.lines() {
        let fields = split_terse(line);
        if fields.len() >= 3 {
            map.insert(fields[0].clone(), (fields[1].clone(), fields[2].clone()));
        }
    }
    map
}

pub fn parse_connections(output: &str, active: &BTreeMap<String, (String, String)>) -> Vec<SavedNetwork> {
    let mut saved = Vec::new();
    for line in output.lines() {
        let fields = split_terse(line);
        if fields.len() < 3 {
            continue;
        }
        let name = fields[0].trim().to_string();
        if name.is_empty() {
            continue;
        }
        let medium = Medium::parse(&fields[1]);
        saved.push(SavedNetwork {
            autoconnect: fields[2].eq_ignore_ascii_case("yes"),
            active: active.get(&name).is_some_and(|(_, device)| !device.is_empty()),
            last_used: if active.get(&name).is_some_and(|(_, device)| !device.is_empty()) { "active now".into() } else { "saved profile".into() },
            name,
            medium,
        });
    }
    saved.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.cmp(&b.name)));
    saved
}

fn parse_vpns(output: &str, active: &BTreeMap<String, (String, String)>) -> Vec<Vpn> {
    let mut vpns = Vec::new();
    for line in output.lines() {
        let fields = split_terse(line);
        if fields.len() < 2 {
            continue;
        }
        let kind = match fields[1].trim().to_ascii_lowercase().as_str() {
            "wireguard" => VpnKind::WireGuard,
            "vpn" => VpnKind::OpenVpn,
            _ => continue,
        };
        let name = fields[0].trim().to_string();
        vpns.push(Vpn {
            active: active.get(&name).is_some_and(|(_, device)| !device.is_empty()),
            name,
            kind,
            endpoint: String::new(),
            dns: Vec::new(),
            autoconnect: fields.get(2).is_some_and(|value| value.eq_ignore_ascii_case("yes")),
            handshake: None,
            rx: 0,
            tx: 0,
        });
    }
    vpns
}

pub fn parse_device_show(output: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in output.lines() {
        let fields = split_terse(line);
        if fields.len() >= 2 {
            map.insert(fields[0].clone(), fields[1..].join(":"));
        }
    }
    map
}

// ---------------------------------------------------------------------------
// Probes
// ---------------------------------------------------------------------------

fn probe(runner: &dyn Runner, cancel: &AtomicBool) -> Probes {
    let mut probes = Probes { tested_at: now_label(), ..Probes::default() };
    let device = active_device(runner);
    let gateway = runner
        .run("nmcli", &["-t", "-f", "IP4.GATEWAY", "device", "show", device.as_str()])
        .ok()
        .and_then(|out| parse_device_show(&out.stdout).get("IP4.GATEWAY").cloned())
        .unwrap_or_default();
    if cancel.load(Ordering::Relaxed) {
        return probes;
    }
    if !gateway.is_empty() {
        probes.gateway_ping = Some(ping(runner, &gateway));
    }
    probes.internet_ping = Some(ping(runner, "1.1.1.1"));
    let dns_name = "example.com";
    probes.dns_name = dns_name.into();
    probes.dns_query = Some(match runner.run("getent", &["hosts", dns_name]) {
        Ok(output) if output.code == 0 && !output.stdout.trim().is_empty() => Probe {
            ok: true,
            avg_ms: None,
            loss_percent: Some(0.0),
            detail: "resolved".into(),
        },
        Ok(output) => Probe { ok: false, avg_ms: None, loss_percent: None, detail: short_error(if output.stderr.trim().is_empty() { "no answer" } else { &output.stderr }) },
        Err(_) => Probe { ok: false, avg_ms: None, loss_percent: None, detail: "resolver not available".into() },
    });
    probes
}

/// The internet-side measurement, run only from an explicit button press. It
/// uses one latency probe and a bounded download; upload is left unmeasured
/// rather than estimated.
fn measure(runner: &dyn Runner, cancel: &AtomicBool) -> Measurement {
    let ping = ping(runner, "1.1.1.1");
    let mut down = None;
    if !cancel.load(Ordering::Relaxed) {
        let output = runner.run(
            "curl",
            &[
                "-sS",
                "-o",
                "/dev/null",
                "-w",
                "%{speed_download}",
                "--max-time",
                "8",
                "https://speed.cloudflare.com/__down?bytes=5000000",
            ],
        );
        down = output
            .ok()
            .filter(|output| output.code == 0)
            .and_then(|output| output.stdout.trim().parse::<f64>().ok())
            .filter(|bytes_per_second| *bytes_per_second > 0.0)
            .map(|bytes_per_second| bytes_per_second * 8.0 / 1_000_000.0);
    }
    Measurement {
        at: now_label(),
        ping_ms: ping.avg_ms,
        jitter_ms: None,
        loss_percent: ping.loss_percent,
        down_mbps: down,
        up_mbps: None,
    }
}

/// Parse `ping -c 4 -W 2` output. The average and loss come from ping itself;
/// an unreachable address with 100% loss is a failed probe, not a zero.
pub fn ping(runner: &dyn Runner, target: &str) -> Probe {
    let output = match runner.run("ping", &["-c", "4", "-W", "2", target]) {
        Ok(output) => output,
        Err(error) => return Probe { ok: false, avg_ms: None, loss_percent: None, detail: short_error(&error) },
    };
    match parse_ping(&output.stdout, output.code == 0) {
        Some(probe) => probe,
        None => Probe { ok: false, avg_ms: None, loss_percent: None, detail: "ping produced no readable timing".into() },
    }
}

pub fn parse_ping(stdout: &str, code_zero: bool) -> Option<Probe> {
    let mut loss = None;
    let mut avg = None;
    for line in stdout.lines() {
        if line.contains("packet loss") {
            loss = line
                .split(',')
                .find_map(|part| part.trim().strip_suffix("% packet loss"))
                .and_then(|value| value.trim().parse::<f64>().ok());
        }
        if line.contains("min/avg/max") {
            if let Some(values) = line.split('=').nth(1) {
                avg = values.trim().split('/').nth(1).and_then(|value| value.parse::<f64>().ok());
            }
        }
    }
    if loss.is_none() && avg.is_none() {
        return None;
    }
    let ok = code_zero && loss.unwrap_or(0.0) < 100.0 && avg.is_some();
    Some(Probe {
        ok,
        avg_ms: avg,
        loss_percent: loss,
        detail: match (avg, loss) {
            (Some(avg), Some(loss)) => format!("{avg:.0} ms avg · {loss:.0}% loss"),
            (Some(avg), None) => format!("{avg:.0} ms avg"),
            (None, Some(loss)) => format!("{loss:.0}% loss"),
            (None, None) => "no timing".into(),
        },
    })
}

// ---------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn format_rate(kbps: f64) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} Mbit/s", kbps / 1024.0)
    } else {
        format!("{kbps:.0} kbit/s")
    }
}

pub fn quality_label(signal: u8) -> &'static str {
    match signal {
        75..=255 => "strong",
        50..=74 => "fair",
        25..=49 => "weak",
        _ => "very weak",
    }
}

fn now_label() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

