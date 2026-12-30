//! Aether Browser: AetherOS's optional external-browser and profile manager.
//!
//! This module owns Aether's local link list, bookmarks, history, downloads,
//! preferences and local-only AI grants. It detects and launches a separate
//! Gecko-based browser process. It does not embed that process, render its pages,
//! or synchronize its live tabs, navigation, downloads or per-tab performance.
//!
//! Everything that touches the user's profile is explicit: preferences are
//! merged into a delimited block in `user.js`, so the rest of that file is
//! preserved, and writing it, deleting the HTTP cache or launching the browser
//! goes through the approval card first.
//!
//! Aether never reads cookies, saved passwords, session tokens or form values.
//! A page summary is built from the tab's title and URL only, and only for a
//! site the user granted, and never for a private tab.

use crate::store::{RunOutput, Runner};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod support;

#[allow(unused_imports)]
pub use support::{demo_browser, self_test, ScriptRunner};

pub const REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const MEMORY_INTERVAL: Duration = Duration::from_secs(10);
const MAX_HISTORY: usize = 400;
const BLOCK_BEGIN: &str = "// BEGIN Aether Zen-Lite";
const BLOCK_END: &str = "// END Aether Zen-Lite";

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Section {
    Browse,
    Library,
    Performance,
    Privacy,
    Ai,
    Engine,
}

impl Section {
    pub const ALL: [Section; 6] = [Section::Browse, Section::Library, Section::Performance, Section::Privacy, Section::Ai, Section::Engine];

    pub fn label(self) -> &'static str {
        match self {
            Section::Browse => "Browse",
            Section::Library => "Library",
            Section::Performance => "Performance",
            Section::Privacy => "Privacy",
            Section::Ai => "Aether AI",
            Section::Engine => "Engine",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Section::Browse => "A local list of links and browser preferences. Websites open in a separate browser window.",
            Section::Library => "Bookmarks, history and downloads kept in the Aether profile.",
            Section::Performance => "Tab sleeping, background throttling, process count, video decoding and cache.",
            Section::Privacy => "HTTPS-only, tracking protection, cookie isolation, permissions and uBlock Origin.",
            Section::Ai => "Local payload preview and stored grants, never for private tabs.",
            Section::Engine => "The Gecko build AetherOS ships, the profile it reads and what is not inspectable.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    Vertical,
    Horizontal,
}

impl Layout {
    pub fn label(self) -> &'static str {
        match self {
            Layout::Vertical => "Sidebar tabs",
            Layout::Horizontal => "Top tabs",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Layout::Vertical => "vertical",
            Layout::Horizontal => "horizontal",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Tracking {
    Off,
    #[default]
    Standard,
    Strict,
}

impl Tracking {
    pub const ALL: [Tracking; 3] = [Tracking::Off, Tracking::Standard, Tracking::Strict];

    pub fn label(self) -> &'static str {
        match self {
            Tracking::Off => "Off",
            Tracking::Standard => "Standard",
            Tracking::Strict => "Strict",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Tracking::Off => "No tracker or fingerprint list. Sites load as they are.",
            Tracking::Standard => "Blocks known trackers and cross-site cookies without breaking most logins.",
            Tracking::Strict => "Blocks trackers, fingerprinting and cryptominers; some sites need a per-site exception.",
        }
    }
}

// ---------------------------------------------------------------------------
// Tabs
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub pinned: bool,
    pub private: bool,
    pub audible: bool,
    pub muted: bool,
    pub sleeping: bool,
    pub last_active: u64,
    pub memory_mb: f32,
    /// Largest frame time the page reported through the Gecko profiler, when a
    /// measurement exists. `None` means nobody measured it.
    pub worst_frame_ms: Option<f32>,
}

impl Default for Tab {
    fn default() -> Self {
        Self {
            id: 0,
            title: "New tab".into(),
            url: "about:newtab".into(),
            pinned: false,
            private: false,
            audible: false,
            muted: false,
            sleeping: false,
            last_active: now(),
            memory_mb: 0.0,
            worst_frame_ms: None,
        }
    }
}

impl Tab {
    pub fn display_url(&self) -> String {
        display_url(&self.url)
    }

    pub fn state_label(&self) -> &'static str {
        if self.private {
            "Private"
        } else if self.sleeping {
            "Sleeping"
        } else if self.audible && !self.muted {
            "Playing audio"
        } else if self.pinned {
            "Pinned"
        } else {
            "Awake"
        }
    }

    pub fn idle_label(&self, at: u64) -> String {
        idle_label(at.saturating_sub(self.last_active))
    }
}

pub fn idle_label(seconds: u64) -> String {
    match seconds {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min idle", seconds / 60),
        3600..=86399 => format!("{} h idle", seconds / 3600),
        _ => format!("{} d idle", seconds / 86400),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Security {
    Secure,
    Insecure,
    Local,
    Internal,
}

impl Security {
    pub fn label(self) -> &'static str {
        match self {
            Security::Secure => "HTTPS URL",
            Security::Insecure => "Not secure",
            Security::Local => "Local",
            Security::Internal => "Browser page",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Security::Secure => "This address uses HTTPS. This screen cannot inspect the live TLS connection; the external browser validates the certificate.",
            Security::Insecure => "Plain HTTP. Anyone on the path can read or change the page.",
            Security::Local => "A page served from this machine.",
            Security::Internal => "A browser-internal page; it has no network connection.",
        }
    }
}

pub fn security(url: &str) -> Security {
    let lower = url.to_lowercase();
    if lower.starts_with("https://") {
        Security::Secure
    } else if lower.starts_with("http://") {
        if is_local_host(&lower) {
            Security::Local
        } else {
            Security::Insecure
        }
    } else if lower.starts_with("file://") || lower.starts_with("localhost") {
        Security::Local
    } else {
        Security::Internal
    }
}

fn is_local_host(url: &str) -> bool {
    let rest = url.split("://").nth(1).unwrap_or("");
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.split('@').last().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host.ends_with(".localhost")
}

pub fn host(url: &str) -> String {
    if url.starts_with("about:") {
        return "aether".into();
    }
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.split('@').last().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    if host.is_empty() {
        "aether".into()
    } else {
        host.to_string()
    }
}

pub fn display_url(url: &str) -> String {
    if url.starts_with("about:") || url.starts_with("file://") {
        return url.to_string();
    }
    let trimmed = url
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/');
    if trimmed.is_empty() {
        url.to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Url(String),
    Search(String),
}

pub fn parse_input(input: &str) -> Option<Target> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    if text.contains(char::is_whitespace) {
        return Some(Target::Search(text.to_string()));
    }
    let lower = text.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("about:") || lower.starts_with("file://") {
        return Some(Target::Url(text.to_string()));
    }
    if lower.starts_with("localhost") || lower.starts_with("127.0.0.1") || lower.starts_with("[::1]") {
        return Some(Target::Url(format!("http://{text}")));
    }
    let candidate = text.split(['/', '?', '#']).next().unwrap_or(text);
    let looks_like_host = candidate.contains('.')
        && !candidate.starts_with('.')
        && !candidate.ends_with('.')
        && !candidate.contains(' ');
    if looks_like_host {
        Some(Target::Url(format!("https://{text}")))
    } else {
        Some(Target::Search(text.to_string()))
    }
}

pub fn search_url(query: &str) -> String {
    format!("https://duckduckgo.com/?q={}", encode_query(query))
}

pub fn encode_query(value: &str) -> String {
    let mut out = String::new();
    for &byte in value.as_bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    pub at: u64,
    pub folder: String,
}

impl Default for Bookmark {
    fn default() -> Self {
        Self { title: String::new(), url: String::new(), at: 0, folder: "Bookmarks".into() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub at: u64,
}

impl Default for HistoryEntry {
    fn default() -> Self {
        Self { title: String::new(), url: String::new(), at: 0 }
    }
}

impl HistoryEntry {
    pub fn when(&self, at: u64) -> String {
        let delta = at.saturating_sub(self.at);
        match delta {
            0..=59 => "just now".into(),
            60..=3599 => format!("{} min ago", delta / 60),
            3600..=86399 => format!("{} h ago", delta / 3600),
            _ => format!("{} d ago", delta / 86400),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    #[default]
    Done,
    Active,
    Blocked,
    Failed,
}

impl DownloadState {
    pub fn label(self) -> &'static str {
        match self {
            DownloadState::Done => "Saved",
            DownloadState::Active => "Downloading",
            DownloadState::Blocked => "Blocked",
            DownloadState::Failed => "Failed",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Download {
    pub name: String,
    pub url: String,
    pub at: u64,
    pub bytes: u64,
    pub state: DownloadState,
    pub note: String,
}

impl Default for Download {
    fn default() -> Self {
        Self { name: String::new(), url: String::new(), at: now(), bytes: 0, state: DownloadState::Done, note: String::new() }
    }
}

impl Download {
    pub fn size_label(&self) -> String {
        match self.bytes {
            0 => "—".into(),
            bytes if bytes < 1024 => format!("{bytes} B"),
            bytes if bytes < 1024 * 1024 => format!("{:.0} KB", bytes as f32 / 1024.0),
            bytes if bytes < 1024 * 1024 * 1024 => format!("{:.1} MB", bytes as f32 / (1024.0 * 1024.0)),
            bytes => format!("{:.2} GB", bytes as f32 / (1024.0 * 1024.0 * 1024.0)),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Risk {
    None,
    Archive,
    Executable,
    Script,
    DiskImage,
}

impl Risk {
    pub fn label(self) -> &'static str {
        match self {
            Risk::None => "Ordinary file",
            Risk::Archive => "Archive",
            Risk::Executable => "Runs on this machine",
            Risk::Script => "Script",
            Risk::DiskImage => "Disk image",
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Risk::None => "Gecko keeps its normal download handling.",
            Risk::Archive => "An archive. Extract it somewhere you can inspect before running anything inside.",
            Risk::Executable => "This file can execute. It is kept, never opened for you; Aether asks before handing it to a program.",
            Risk::Script => "A script. Open it in an editor before running it.",
            Risk::DiskImage => "A disk image. Mount it only if you trust where it came from.",
        }
    }
}

pub fn download_risk(name: &str) -> Risk {
    let lower = name.to_lowercase();
    let extension = lower.rsplit('.').next().unwrap_or("");
    match extension {
        "exe" | "msi" | "deb" | "rpm" | "appimage" | "flatpak" | "snap" | "apk" | "app" => Risk::Executable,
        "sh" | "bash" | "zsh" | "py" | "js" | "ps1" | "bat" | "cmd" | "vbs" => Risk::Script,
        "zip" | "tar" | "gz" | "xz" | "bz2" | "zst" | "7z" | "rar" => Risk::Archive,
        "iso" | "img" | "dmg" => Risk::DiskImage,
        _ => Risk::None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LibraryTab {
    Bookmarks,
    History,
    Downloads,
}

impl LibraryTab {
    pub const ALL: [LibraryTab; 3] = [LibraryTab::Bookmarks, LibraryTab::History, LibraryTab::Downloads];

    pub fn label(self) -> &'static str {
        match self {
            LibraryTab::Bookmarks => "Bookmarks",
            LibraryTab::History => "History",
            LibraryTab::Downloads => "Downloads",
        }
    }
}

// ---------------------------------------------------------------------------
// Permissions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    Camera,
    Microphone,
    Notifications,
    Location,
    Clipboard,
}

impl PermissionKind {
    /// Clipboard is deliberately absent: Gecko has no default preference for
    /// it, so a switch here would store a decision that changes nothing.
    pub const ALL: [PermissionKind; 4] = [
        PermissionKind::Camera,
        PermissionKind::Microphone,
        PermissionKind::Notifications,
        PermissionKind::Location,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PermissionKind::Camera => "Camera",
            PermissionKind::Microphone => "Microphone",
            PermissionKind::Notifications => "Notifications",
            PermissionKind::Location => "Location",
            PermissionKind::Clipboard => "Clipboard",
        }
    }

    /// The Firefox preference that carries a default decision for this kind.
    pub fn pref(self) -> Option<&'static str> {
        match self {
            PermissionKind::Camera => Some("permissions.default.camera"),
            PermissionKind::Microphone => Some("permissions.default.microphone"),
            PermissionKind::Notifications => Some("permissions.default.desktop-notification"),
            PermissionKind::Location => Some("permissions.default.geo"),
            PermissionKind::Clipboard => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PermissionState {
    Allow,
    #[default]
    Ask,
    Block,
}

impl PermissionState {
    pub const ALL: [PermissionState; 3] = [PermissionState::Allow, PermissionState::Ask, PermissionState::Block];

    pub fn label(self) -> &'static str {
        match self {
            PermissionState::Allow => "Allow",
            PermissionState::Ask => "Ask",
            PermissionState::Block => "Block",
        }
    }

    /// Firefox's `permissions.default.*` values: 0 ask, 1 allow, 2 block.
    pub fn pref_value(self) -> u8 {
        match self {
            PermissionState::Allow => 1,
            PermissionState::Ask => 0,
            PermissionState::Block => 2,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            PermissionState::Allow => PermissionState::Ask,
            PermissionState::Ask => PermissionState::Block,
            PermissionState::Block => PermissionState::Allow,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Permission {
    pub origin: String,
    pub kind: PermissionKind,
    pub state: PermissionState,
}

impl Default for Permission {
    fn default() -> Self {
        Self { origin: "all sites".into(), kind: PermissionKind::Camera, state: PermissionState::Ask }
    }
}

impl PermissionKind {
    pub fn from_key(key: &str) -> Self {
        match key {
            "microphone" => PermissionKind::Microphone,
            "notifications" => PermissionKind::Notifications,
            "location" => PermissionKind::Location,
            "clipboard" => PermissionKind::Clipboard,
            _ => PermissionKind::Camera,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            PermissionKind::Camera => "camera",
            PermissionKind::Microphone => "microphone",
            PermissionKind::Notifications => "notifications",
            PermissionKind::Location => "location",
            PermissionKind::Clipboard => "clipboard",
        }
    }
}

// ---------------------------------------------------------------------------
// Aether AI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiSite {
    pub origin: String,
    pub summaries: bool,
    pub automation: bool,
}

impl Default for AiSite {
    fn default() -> Self {
        Self { origin: String::new(), summaries: false, automation: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AuditEntry {
    pub at: u64,
    pub origin: String,
    pub action: String,
    pub allowed: bool,
}

impl Default for AuditEntry {
    fn default() -> Self {
        Self { at: 0, origin: String::new(), action: String::new(), allowed: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AiPolicy {
    pub summaries: bool,
    pub page_context: bool,
    pub automation: bool,
    pub sites: Vec<AiSite>,
    pub audit: Vec<AuditEntry>,
}

impl Default for AiPolicy {
    fn default() -> Self {
        Self { summaries: true, page_context: false, automation: false, sites: Vec::new(), audit: Vec::new() }
    }
}

impl AiPolicy {
    pub fn site(&self, origin: &str) -> Option<&AiSite> {
        self.sites.iter().find(|site| site.origin.eq_ignore_ascii_case(origin))
    }

    pub fn grant(&mut self, origin: &str, summaries: bool, automation: bool) {
        if let Some(site) = self.sites.iter_mut().find(|site| site.origin.eq_ignore_ascii_case(origin)) {
            site.summaries = summaries;
            site.automation = automation;
        } else {
            self.sites.push(AiSite { origin: origin.into(), summaries, automation });
        }
    }

    pub fn revoke(&mut self, origin: &str) {
        self.sites.retain(|site| !site.origin.eq_ignore_ascii_case(origin));
    }
}

/// What Aether AI is allowed to read for one tab. It is deliberately just the
/// title and URL: cookies, passwords, form values and tokens never leave Gecko.
pub fn ai_context(policy: &AiPolicy, tab: &Tab) -> Result<String, String> {
    if tab.private {
        return Err("Private tabs are never summarized, by any model.".into());
    }
    let origin = host(&tab.url);
    if !policy.summaries {
        return Err("Page summaries are off.".into());
    }
    let site = policy.site(&origin).ok_or_else(|| format!("{origin} has not been granted to Aether AI."))?;
    if !site.summaries {
        return Err(format!("{origin} is granted, but not for summaries."));
    }
    Ok(format!("Title: {}\nURL: {}", tab.title, tab.url))
}

pub fn ai_automation_allowed(policy: &AiPolicy, tab: &Tab) -> Result<(), String> {
    if tab.private {
        return Err("Aether never automates a private tab.".into());
    }
    let origin = host(&tab.url);
    if !policy.automation {
        return Err("Browser automation is off.".into());
    }
    let site = policy.site(&origin).ok_or_else(|| format!("{origin} has not been granted to Aether AI."))?;
    if !site.automation {
        return Err(format!("{origin} is granted, but not for automation."));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Preferences
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub layout: Layout,
    pub https_only: bool,
    pub tracking: Tracking,
    pub cookie_isolation: bool,
    pub safe_browsing: bool,
    pub download_warnings: bool,
    pub hardware_decode: bool,
    pub gpu_accel: bool,
    pub background_throttle: bool,
    pub sleep_after_min: u32,
    pub memory_limit_mb: u32,
    pub process_count: u8,
    pub cache_mb: u32,
    pub ublock: bool,
    pub private_default: bool,
    pub clear_on_exit: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            layout: Layout::Vertical,
            https_only: true,
            tracking: Tracking::Strict,
            cookie_isolation: true,
            safe_browsing: true,
            download_warnings: true,
            hardware_decode: true,
            gpu_accel: true,
            background_throttle: true,
            sleep_after_min: 30,
            memory_limit_mb: 1200,
            process_count: 4,
            cache_mb: 512,
            ublock: true,
            private_default: false,
            clear_on_exit: false,
        }
    }
}

impl Prefs {
    pub fn sleep_seconds(&self) -> u64 {
        self.sleep_after_min as u64 * 60
    }

    pub fn clamp(&mut self) {
        self.sleep_after_min = self.sleep_after_min.clamp(5, 240);
        self.memory_limit_mb = self.memory_limit_mb.clamp(400, 8192);
        self.process_count = self.process_count.clamp(1, 8);
        self.cache_mb = self.cache_mb.clamp(128, 4096);
    }
}

/// The preference lines Aether manages. They are real Gecko preferences, and
/// the section comment says where they came from.
pub fn pref_rows(prefs: &Prefs) -> Vec<(String, String)> {
    let (category, tracking, fingerprint) = match prefs.tracking {
        Tracking::Off => ("custom", false, false),
        Tracking::Standard => ("standard", false, true),
        Tracking::Strict => ("strict", true, true),
    };
    let cookie_behavior = if prefs.cookie_isolation { 5 } else { 4 };
    let mut rows = vec![
        ("browser.tabs.unloadOnLowMemory".into(), "true".into()),
        ("browser.tabs.min_inactive_duration_before_unload".into(), (prefs.sleep_seconds() * 1000).to_string()),
        ("browser.lowMemoryResponseMask".into(), "3".into()),
        ("dom.ipc.processCount".into(), prefs.process_count.to_string()),
        ("dom.min_background_timeout_value".into(), if prefs.background_throttle { "1000" } else { "4" }.into()),
        ("media.hardware-video-decoding.enabled".into(), prefs.hardware_decode.to_string()),
        ("media.ffmpeg.vaapi.enabled".into(), prefs.hardware_decode.to_string()),
        ("gfx.webrender.all".into(), prefs.gpu_accel.to_string()),
        ("browser.cache.disk.capacity".into(), (prefs.cache_mb as u64 * 1024).to_string()),
        ("dom.security.https_only_mode".into(), prefs.https_only.to_string()),
        ("browser.contentblocking.category".into(), format!("\"{category}\"")),
        ("privacy.trackingprotection.enabled".into(), tracking.to_string()),
        ("privacy.trackingprotection.pbmode.enabled".into(), "true".into()),
        ("privacy.trackingprotection.fingerprinting.enabled".into(), fingerprint.to_string()),
        ("privacy.trackingprotection.cryptomining.enabled".into(), fingerprint.to_string()),
        ("network.cookie.cookieBehavior".into(), cookie_behavior.to_string()),
        ("browser.safebrowsing.malware.enabled".into(), prefs.safe_browsing.to_string()),
        ("browser.safebrowsing.phishing.enabled".into(), prefs.safe_browsing.to_string()),
        ("browser.download.always_ask_before_handling_new_types".into(), prefs.download_warnings.to_string()),
    ];
    if prefs.private_default {
        rows.push(("browser.privatebrowsing.autostart".into(), "true".into()));
    }
    if prefs.clear_on_exit {
        rows.push(("privacy.sanitize.sanitizeOnShutdown".into(), "true".into()));
        rows.push(("privacy.clearOnShutdown.cookies".into(), "true".into()));
        rows.push(("privacy.clearOnShutdown.cache".into(), "true".into()));
        rows.push(("privacy.clearOnShutdown.sessions".into(), "true".into()));
    }
    rows
}

pub fn permission_rows(permissions: &[Permission]) -> Vec<(String, String)> {
    permissions
        .iter()
        .filter(|permission| permission.state != PermissionState::Ask)
        .filter_map(|permission| permission.kind.pref().map(|pref| (pref.to_string(), permission.state.pref_value().to_string())))
        .collect()
}

/// Render the managed block. Booleans become `true`/`false`, strings already
/// carry their quotes, numbers stay bare — all valid `user_pref` values.
pub fn managed_block(prefs: &Prefs, permissions: &[Permission]) -> String {
    let mut block = String::new();
    block.push_str(BLOCK_BEGIN);
    block.push('\n');
    block.push_str("// These preferences are regenerated by Aether when the settings change.\n");
    block.push_str("// Everything outside this block is yours and is preserved.\n");
    for (key, value) in pref_rows(prefs).into_iter().chain(permission_rows(permissions)) {
        block.push_str(&format!("user_pref(\"{key}\", {value});\n"));
    }
    block.push_str(BLOCK_END);
    block.push('\n');
    block
}

/// Replace a previous managed block, or append one, leaving the rest of the
/// user's `user.js` untouched. An empty or block-only file becomes the block.
pub fn merge_user_js(existing: &str, block: &str) -> String {
    if let Some(start) = existing.find(BLOCK_BEGIN) {
        let end = existing[start..].find(BLOCK_END).map(|offset| start + offset + BLOCK_END.len());
        if let Some(end) = end {
            let mut merged = String::new();
            merged.push_str(&existing[..start]);
            merged.push_str(block.trim_end_matches('\n'));
            let tail = existing[end..].trim_start_matches('\n');
            if !tail.is_empty() {
                merged.push('\n');
                merged.push_str(tail);
                if !merged.ends_with('\n') {
                    merged.push('\n');
                }
            } else {
                merged.push('\n');
            }
            return merged;
        }
    }
    let mut merged = existing.to_string();
    if !merged.trim().is_empty() {
        if !merged.ends_with('\n') {
            merged.push('\n');
        }
        merged.push('\n');
    }
    merged.push_str(block);
    merged
}

/// Parse the `user_pref("key", value);` and `pref("key", value);` lines from a
/// Firefox profile file. Values keep their source form; helpers below read them.
pub fn parse_prefs_file(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim();
        let rest = if let Some(rest) = line.strip_prefix("user_pref(") {
            rest
        } else if let Some(rest) = line.strip_prefix("pref(") {
            rest
        } else {
            continue;
        };
        let rest = match rest.strip_prefix('"') {
            Some(rest) => rest,
            None => continue,
        };
        let Some((key, tail)) = rest.split_once('"') else { continue };
        let Some(tail) = tail.trim_start().strip_prefix(',') else { continue };
        let value = tail.trim().trim_end_matches(';').trim_end_matches(')').trim();
        if value.is_empty() {
            continue;
        }
        map.insert(key.to_string(), value.to_string());
    }
    map
}

pub fn pref_bool(map: &BTreeMap<String, String>, key: &str) -> Option<bool> {
    map.get(key).map(|value| value.trim() == "true")
}

pub fn pref_u32(map: &BTreeMap<String, String>, key: &str) -> Option<u32> {
    map.get(key).and_then(|value| value.trim().parse().ok())
}

// ---------------------------------------------------------------------------
// Support
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Support {
    pub binary: Option<String>,
    pub candidates: Vec<String>,
    pub version: String,
    pub version_source: String,
    pub profile: Option<PathBuf>,
    pub profile_prefs: BTreeMap<String, String>,
    pub ublock: Option<String>,
    pub engine: String,
    pub os: String,
    pub session: String,
    pub gpu: String,
    pub vaapi: bool,
    pub local_model: Option<String>,
}

impl Support {
    pub fn ready(&self) -> bool {
        self.binary.is_some()
    }

    pub fn binary_label(&self) -> String {
        match &self.binary {
            Some(path) => format!("{path} · {}", if self.version.is_empty() { "version not reported" } else { &self.version }),
            None => "No supported external Gecko browser found".into(),
        }
    }

    pub fn profile_label(&self) -> String {
        match &self.profile {
            Some(path) => path.display().to_string(),
            None => "no Gecko profile yet".into(),
        }
    }

    pub fn sandbox_label(&self) -> String {
        match pref_u32(&self.profile_prefs, "security.sandbox.content.level") {
            Some(level) => format!("level {level}"),
            None => "level not reported by the profile".into(),
        }
    }

    pub fn pref(&self, key: &str) -> Option<String> {
        self.profile_prefs.get(key).cloned()
    }
}

fn profile_roots(home: &Path, binary: Option<&str>) -> Vec<PathBuf> {
    let name = binary
        .and_then(|path| Path::new(path).file_name())
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    match name {
        "zen" | "zen-bin" | "zen-lite" => vec![
            home.join(".zen"),
            home.join(".var/app/app.zen_browser.zen/.zen"),
            home.join(".var/app/app.zen_browser.zen/.mozilla/firefox"),
        ],
        "firefox" | "firefox-esr" | "firefox-bin" => vec![
            home.join(".mozilla/firefox"),
            home.join(".var/app/org.mozilla.firefox/.mozilla/firefox"),
        ],
        _ => Vec::new(),
    }
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim().to_string()
}

/// Probe the machine for a Gecko browser, its profile and the services around
/// it. All of this is read-only.
pub fn collect_support(runner: &dyn Runner) -> Support {
    let mut support = Support::default();
    support.os = std::env::consts::OS.to_string();
    support.session = match std::env::var("XDG_SESSION_TYPE") {
        Ok(value) if !value.is_empty() => value,
        _ => "not reported".into(),
    };
    // Debian installs the Firefox engine as firefox-esr.
    for name in ["zen-lite", "zen", "firefox", "firefox-esr"] {
        let found = runner
            .run("which", &[name])
            .ok()
            .filter(|out| out.code == 0)
            .map(|out| first_line(&out.stdout))
            .filter(|path| !path.is_empty());
        if let Some(path) = found {
            if support.binary.is_none() {
                support.binary = Some(path.clone());
            }
            support.candidates.push(format!("{name} → {path}"));
        }
    }

    if let Some(binary) = support.binary.clone() {
        if let Ok(out) = runner.run(&binary, &["--version"]) {
            let text = first_line(if out.stdout.trim().is_empty() { &out.stderr } else { &out.stdout });
            if !text.is_empty() {
                support.version = text;
                support.version_source = binary.clone();
            }
        }
    }

    let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/"));
    let roots = profile_roots(&home, support.binary.as_deref());
    support.profile = roots.iter().find_map(|root| find_profile(root));

    if let Some(profile) = support.profile.clone() {
        let mut text = String::new();
        for name in ["prefs.js", "user.js"] {
            if let Ok(value) = std::fs::read_to_string(profile.join(name)) {
                text.push_str(&value);
                text.push('\n');
            }
        }
        support.profile_prefs = parse_prefs_file(&text);
        let extensions = profile.join("extensions");
        if let Ok(entries) = std::fs::read_dir(&extensions) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.to_lowercase().contains("ublock") {
                    support.ublock = Some(name.trim_end_matches(".xpi").to_string());
                }
            }
        }
    }

    // The probed version is the browser's own string, so it is reported as such
    // rather than being relabelled as a Gecko version Aether did not read.
    support.engine = if support.version.is_empty() {
        "version not reported".into()
    } else {
        format!("{} (Gecko engine)", support.version)
    };

    support.gpu = runner
        .run("lspci", &[])
        .ok()
        .filter(|out| out.code == 0)
        .and_then(|out| {
            out.stdout
                .lines()
                .find(|line| line.contains("VGA") || line.contains("3D controller"))
                .map(|line| line.split(':').nth_back(0).unwrap_or(line).trim().to_string())
        })
        .unwrap_or_else(|| "not reported".into());

    support.vaapi = runner
        .run("vainfo", &[])
        .ok()
        .map(|out| out.code == 0 && out.stdout.to_lowercase().contains("vainfo"))
        .unwrap_or(false);

    support.local_model = ["aether-model", "llama-server", "ollama"]
        .iter()
        .find(|name| {
            runner
                .run("which", &[name])
                .ok()
                .map(|out| out.code == 0 && !out.stdout.trim().is_empty())
                .unwrap_or(false)
        })
        .map(|name| name.to_string());

    support
}

/// The newest `*.default*` directory with a `prefs.js` under a Firefox-style
/// root, falling back to any directory that has one.
pub fn find_profile(root: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut fallback = None;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() || !path.join("prefs.js").exists() {
            continue;
        }
        let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
        if name.contains(".default") {
            let modified = std::fs::metadata(path.join("prefs.js")).and_then(|meta| meta.modified()).unwrap_or(UNIX_EPOCH);
            if best.as_ref().map(|(at, _)| modified > *at).unwrap_or(true) {
                best = Some((modified, path.clone()));
            }
        }
        if fallback.is_none() {
            fallback = Some(path);
        }
    }
    best.map(|(_, path)| path).or(fallback)
}

// ---------------------------------------------------------------------------
// Measurements
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MemorySample {
    pub browser_mb: f32,
    pub desktop_mb: f32,
    pub total_mb: f32,
    pub browser_procs: usize,
    pub cpu_percent: f32,
    pub measured: bool,
    pub at: u64,
}

impl Default for MemorySample {
    fn default() -> Self {
        Self { browser_mb: 0.0, desktop_mb: 0.0, total_mb: 0.0, browser_procs: 0, cpu_percent: 0.0, measured: false, at: 0 }
    }
}

impl MemorySample {
    pub fn browser_label(&self) -> String {
        if self.measured {
            format!("{:.0} MB · {} procs", self.browser_mb, self.browser_procs)
        } else {
            "not measured".into()
        }
    }

    pub fn desktop_label(&self) -> String {
        if self.measured {
            format!("{:.0} MB", self.desktop_mb)
        } else {
            "not measured".into()
        }
    }
}

/// Browser processes are counted separately from the shell, so the number on
/// screen is the browser's own footprint rather than the whole desktop.
pub fn sample_memory() -> MemorySample {
    let mut system = sysinfo::System::new_all();
    system.refresh_all();
    let mut sample = MemorySample { total_mb: system.total_memory() as f32 / (1024.0 * 1024.0), measured: true, at: now(), ..MemorySample::default() };
    for process in system.processes().values() {
        let name = process.name().to_string_lossy().to_lowercase();
        let memory = process.memory() as f32 / (1024.0 * 1024.0);
        let is_shell = name.contains("aether-shell");
        let is_browser = name == "zen-lite"
            || name == "zen"
            || name == "firefox"
            || name == "firefox-esr"
            || name.contains("zen-bin")
            || name == "firefox-bin"
            || name.contains("web content")
            || name.contains("isolated web co")
            || name.contains("socket process")
            || name.contains("gpu process");
        if is_shell {
            sample.desktop_mb += memory;
        } else if is_browser {
            sample.browser_mb += memory;
            sample.browser_procs += 1;
            sample.cpu_percent += process.cpu_usage();
        }
    }
    sample
}

// ---------------------------------------------------------------------------
// Launches and approval
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
}

impl LaunchPlan {
    pub fn display(&self) -> String {
        let mut out = self.program.clone();
        for arg in &self.args {
            out.push(' ');
            if arg.contains(' ') {
                out.push_str(&format!("\"{arg}\""));
            } else {
                out.push_str(arg);
            }
        }
        out
    }
}

pub fn launch_plan(support: &Support, url: &str, private: bool) -> Result<LaunchPlan, String> {
    let program = support
        .binary
        .clone()
        .ok_or_else(|| "No supported external Gecko browser is installed, so Aether cannot open this link.".to_string())?;
    let mut args = Vec::new();
    if private {
        args.push("--private-window".to_string());
    }
    args.push(url.to_string());
    Ok(LaunchPlan { program, args })
}

#[derive(Clone, Debug, PartialEq)]
pub enum PendingAction {
    OpenUrl { url: String, private: bool },
    ApplyPrefs,
    ClearCache,
    OpenFolder { path: PathBuf, what: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub title: String,
    pub body: String,
    pub detail: String,
    pub action: PendingAction,
}

// ---------------------------------------------------------------------------
// Persistence
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SavedBrowser {
    pub prefs: Prefs,
    pub tabs: Vec<Tab>,
    pub active: Option<u64>,
    pub next_id: u64,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub downloads: Vec<Download>,
    pub permissions: Vec<Permission>,
    pub ai: AiPolicy,
    pub clean: bool,
}

pub fn config_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("AETHER_ZEN_LITE_CONFIG") {
        if !explicit.is_empty() {
            return PathBuf::from(explicit);
        }
    }
    let base = std::env::var("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|_| {
        std::env::var("HOME").map(|home| PathBuf::from(home).join(".config")).unwrap_or_else(|_| PathBuf::from(".config"))
    });
    base.join("aether/zen-lite/session.json")
}

pub fn save_to(path: &Path, saved: &SavedBrowser) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(saved).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_from(path: &Path) -> SavedBrowser {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<SavedBrowser>(&text).ok())
        .unwrap_or_default()
}

/// One earlier page in the window's own back and forward stacks. Aether only
/// tracks pages it opened; Gecko keeps its own history inside a page.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NavStep {
    pub title: String,
    pub url: String,
}

impl Default for NavStep {
    fn default() -> Self {
        Self { title: String::new(), url: String::new() }
    }
}

// ---------------------------------------------------------------------------
// Browser state
// ---------------------------------------------------------------------------

pub struct Browser {
    pub section: Section,
    pub prefs: Prefs,
    pub tabs: Vec<Tab>,
    pub active: Option<u64>,
    pub bookmarks: Vec<Bookmark>,
    pub history: Vec<HistoryEntry>,
    pub downloads: Vec<Download>,
    pub permissions: Vec<Permission>,
    pub ai: AiPolicy,
    pub support: Support,
    pub memory: MemorySample,
    pub address: String,
    pub library_tab: LibraryTab,
    pub query: String,
    pub menu: Option<u64>,
    pub pending: Option<Pending>,
    pub notice: Option<String>,
    pub restored: Option<usize>,
    pub ai_note: Option<String>,
    pub loaded: bool,
    pub loading: bool,
    pub demo: bool,
    pub last_change: String,
    /// Pages this window can go back to, newest last.
    pub nav_back: Vec<NavStep>,
    /// Pages this window can go forward to, newest last.
    pub nav_forward: Vec<NavStep>,
    /// The last tab that was closed, so it can be reopened.
    pub closed: Option<Tab>,
    /// Short feedback line for the last navigation or tab action.
    pub nav_status: Option<String>,
    saved: SavedBrowser,
    runner: Arc<dyn Runner>,
    config_path: PathBuf,
    rx: Option<Receiver<Probe>>,
    memory_rx: Option<Receiver<MemorySample>>,
    launch_rx: Option<Receiver<Result<RunOutput, String>>>,
    last_refresh: Instant,
    last_memory: Instant,
    next_id: u64,
    /// Set by `deferred`: the saved session has not been read yet.
    state_pending: bool,
    /// How many times the session file was read. Never above one.
    state_reads: u32,
}

struct Probe {
    support: Support,
    memory: MemorySample,
}

impl Browser {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let mut browser = Self::deferred(runner);
        browser.ensure_state();
        browser
    }

    /// A browser whose saved session has not been read yet. The shell uses this
    /// when the Browser module is off: no file read, no tab, bookmark or
    /// history list until the module is turned on.
    pub fn deferred(runner: Arc<dyn Runner>) -> Self {
        let path = config_path();
        let mut browser = Self::blank(runner, path, SavedBrowser::default());
        browser.state_pending = true;
        browser.restore();
        browser
    }

    /// Read the saved session once. A second call does nothing. With the
    /// module off this never runs, so the state is absent, not merely hidden.
    pub fn ensure_state(&mut self) {
        if !self.state_pending {
            return;
        }
        let saved = load_from(&self.config_path);
        let reads = self.state_reads + 1;
        let runner = self.runner.clone();
        *self = Self::blank(runner, self.config_path.clone(), saved);
        self.state_reads = reads;
        self.restore();
    }

    /// How many times the saved session was read. The test suite asserts that
    /// this stays at one however often the module is enabled.
    pub fn state_reads(&self) -> u32 {
        self.state_reads
    }

    /// True only between `deferred` and the first `ensure_state`.
    pub fn state_pending(&self) -> bool {
        self.state_pending
    }

    pub fn session_path(&self) -> &std::path::Path {
        &self.config_path
    }

    fn blank(runner: Arc<dyn Runner>, config_path: PathBuf, saved: SavedBrowser) -> Self {
        let next_id = saved.next_id.max(1);
        Self {
            section: Section::Browse,
            prefs: saved.prefs.clone(),
            tabs: saved.tabs.clone(),
            active: saved.active,
            bookmarks: saved.bookmarks.clone(),
            history: saved.history.clone(),
            downloads: saved.downloads.clone(),
            permissions: if saved.permissions.is_empty() { default_permissions() } else { saved.permissions.clone() },
            ai: saved.ai.clone(),
            support: Support::default(),
            memory: MemorySample::default(),
            address: String::new(),
            library_tab: LibraryTab::Bookmarks,
            query: String::new(),
            menu: None,
            pending: None,
            notice: None,
            restored: None,
            ai_note: None,
            loaded: false,
            loading: false,
            demo: false,
            last_change: String::new(),
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            closed: None,
            nav_status: None,
            saved,
            runner,
            config_path,
            rx: None,
            memory_rx: None,
            launch_rx: None,
            last_refresh: Instant::now() - REFRESH_INTERVAL,
            last_memory: Instant::now(),
            next_id,
            state_pending: false,
            state_reads: 0,
        }
    }

    /// A session that ended without writing a clean flag is restored, and the
    /// number of recovered tabs is shown once.
    fn restore(&mut self) {
        if self.tabs.is_empty() {
            let tab = self.new_tab_record("about:newtab", "New tab", false);
            self.active = Some(tab.id);
            self.tabs.push(tab);
            return;
        }
        if !self.saved.clean {
            self.restored = Some(self.tabs.len());
        }
        let active = self.active.filter(|id| self.tabs.iter().any(|tab| tab.id == *id));
        self.active = active.or(self.tabs.first().map(|tab| tab.id));
        self.address = self.active_tab().map(|tab| tab.url.clone()).unwrap_or_default();
    }

    fn new_tab_record(&mut self, url: &str, title: &str, private: bool) -> Tab {
        let id = self.next_id;
        self.next_id += 1;
        Tab {
            id,
            title: title.to_string(),
            url: url.to_string(),
            pinned: false,
            private,
            audible: false,
            muted: false,
            sleeping: false,
            last_active: now(),
            memory_mb: 0.0,
            worst_frame_ms: None,
        }
    }

    pub fn fixture(
        runner: Arc<dyn Runner>,
        support: Support,
        prefs: Prefs,
        tabs: Vec<Tab>,
        bookmarks: Vec<Bookmark>,
        history: Vec<HistoryEntry>,
        downloads: Vec<Download>,
        memory: MemorySample,
    ) -> Self {
        let mut browser = Self::blank(runner, std::env::temp_dir().join("aether-zen-lite-fixture.json"), SavedBrowser::default());
        browser.prefs = prefs;
        browser.tabs = tabs;
        browser.bookmarks = bookmarks;
        browser.history = history;
        browser.downloads = downloads;
        browser.memory = memory;
        browser.support = support;
        browser.next_id = browser.tabs.iter().map(|tab| tab.id).max().unwrap_or(0) + 1;
        browser.active = browser.tabs.first().map(|tab| tab.id);
        browser.address = browser.tabs.first().map(|tab| tab.url.clone()).unwrap_or_default();
        browser.loaded = true;
        browser.demo = true;
        browser
    }

    pub fn begin(&mut self) {
        if !self.loaded && !self.loading && !self.demo {
            self.refresh();
        }
    }

    pub fn refresh(&mut self) {
        if self.loading || self.demo {
            return;
        }
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        self.last_refresh = Instant::now();
        std::thread::spawn(move || {
            let support = collect_support(runner.as_ref());
            let memory = sample_memory();
            let _ = tx.send(Probe { support, memory });
        });
    }

    /// A sample is only taken while the window is open, and only every ten
    /// seconds, so a closed browser surface costs nothing.
    fn refresh_memory(&mut self) {
        if self.demo || self.memory_rx.is_some() || self.last_memory.elapsed() < MEMORY_INTERVAL {
            return;
        }
        self.last_memory = Instant::now();
        let (tx, rx) = std::sync::mpsc::channel();
        self.memory_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(sample_memory());
        });
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = self.rx.take() {
            let mut done = false;
            loop {
                match rx.try_recv() {
                    Ok(probe) => {
                        self.support = probe.support;
                        self.memory = probe.memory;
                        self.loading = false;
                        self.loaded = true;
                        changed = true;
                    }
                    Err(TryRecvError::Empty) => {
                        self.rx = Some(rx);
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        done = true;
                        break;
                    }
                }
            }
            if done {
                self.loading = false;
            }
        }
        if let Some(rx) = self.memory_rx.take() {
            match rx.try_recv() {
                Ok(sample) => {
                    self.memory = sample;
                    changed = true;
                }
                Err(TryRecvError::Empty) => self.memory_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if let Some(rx) = self.launch_rx.take() {
            match rx.try_recv() {
                Ok(result) => {
                    match result {
                        Ok(out) if out.code == 0 => {
                            self.last_change = "Handed the address to the Gecko surface.".into();
                        }
                        Ok(out) => {
                            self.notice = Some(format!("Gecko did not open the address: {}", first_line(if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr })))
                        }
                        Err(error) => self.notice = Some(format!("Gecko did not open the address: {error}")),
                    }
                    changed = true;
                }
                Err(TryRecvError::Empty) => self.launch_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    self.notice = Some("The browser hand-off stopped before reporting a result.".into());
                    changed = true;
                }
            }
        }
        changed
    }

    pub fn tick(&mut self) {
        self.refresh_memory();
        if !self.demo && self.loaded && self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
        }
        let slept = self.sleep_idle(true);
        if slept > 0 {
            self.last_change = format!("{slept} idle tab{} put to sleep.", if slept == 1 { "" } else { "s" });
            self.save();
        }
    }

    pub fn session_dirty(&self) -> bool {
        true
    }

    // -- tabs --------------------------------------------------------------

    pub fn active_tab(&self) -> Option<&Tab> {
        self.active.and_then(|id| self.tabs.iter().find(|tab| tab.id == id))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active?;
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub fn select_tab(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.sleeping = false;
            tab.last_active = now();
            self.active = Some(id);
            self.menu = None;
            self.ai_note = None;
            self.address = tab.url.clone();
        }
    }

    pub fn open_tab(&mut self, url: &str, private: bool, title: &str) -> u64 {
        self.push_history();
        let tab = self.new_tab_record(url, title, private);
        let id = tab.id;
        self.tabs.push(tab);
        self.active = Some(id);
        self.address = url.to_string();
        self.record_visit(url, title);
        self.ai_note = None;
        self.nav_status = Some(if url == "about:newtab" && !private {
            "New tab".into()
        } else {
            format!("Opened {}", display_url(url))
        });
        self.save();
        id
    }

    /// Record the active page so Back can return to it. The new-tab page is
    /// never recorded.
    fn push_history(&mut self) {
        let Some(tab) = self.active_tab().cloned() else { return };
        if tab.url == "about:newtab" {
            return;
        }
        if self.nav_back.last().map(|step| step.url == tab.url).unwrap_or(false) {
            self.nav_forward.clear();
            return;
        }
        self.nav_back.push(NavStep { title: tab.title, url: tab.url });
        if self.nav_back.len() > 64 {
            self.nav_back.remove(0);
        }
        self.nav_forward.clear();
    }

    pub fn can_go_back(&self) -> bool {
        !self.nav_back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.nav_forward.is_empty()
    }

    /// Put a recorded page into the active tab without touching the stacks.
    fn step_to(&mut self, step: NavStep) {
        if let Some(tab) = self.active_tab_mut() {
            tab.url = step.url.clone();
            tab.title = step.title.clone();
            tab.sleeping = false;
            tab.last_active = now();
        }
        self.address = step.url.clone();
        self.record_visit(&step.url, &step.title);
        self.ai_note = None;
    }

    /// Step back to the previous page in this window.
    pub fn go_back(&mut self) -> bool {
        let Some(step) = self.nav_back.pop() else { return false };
        if let Some(tab) = self.active_tab().cloned() {
            if tab.url != "about:newtab" {
                self.nav_forward.push(NavStep { title: tab.title, url: tab.url });
            }
        }
        self.step_to(step);
        self.nav_status = Some("Went back one page.".into());
        self.save();
        true
    }

    /// Step forward again after going back.
    pub fn go_forward(&mut self) -> bool {
        let Some(step) = self.nav_forward.pop() else { return false };
        if let Some(tab) = self.active_tab().cloned() {
            if tab.url != "about:newtab" {
                self.nav_back.push(NavStep { title: tab.title, url: tab.url });
            }
        }
        self.step_to(step);
        self.nav_status = Some("Went forward one page.".into());
        self.save();
        true
    }

    /// Go to an address in the active tab. The tab's previous page goes on the
    /// back stack, so Back and Forward work in this window.
    pub fn navigate(&mut self, url: &str, title: &str) {
        self.push_history();
        if let Some(tab) = self.active_tab_mut() {
            tab.url = url.to_string();
            tab.title = title.to_string();
            tab.sleeping = false;
            tab.last_active = now();
        }
        self.address = url.to_string();
        self.record_visit(url, title);
        self.ai_note = None;
        self.nav_status = Some(format!("Opened {}", display_url(url)));
        self.save();
    }

    /// Turn what a person typed into a tab. Search terms go to the configured
    /// engine; a bare host becomes HTTPS.
    pub fn submit_address(&mut self) -> Option<Target> {
        let target = parse_input(&self.address)?;
        self.address.clear();
        let (url, title) = match target.clone() {
            Target::Url(url) => {
                let title = display_url(&url);
                (url, title)
            }
            Target::Search(query) => (search_url(&query), query),
        };
        // A brand-new tab becomes the page that was asked for; a tab that
        // already shows something keeps it on the back stack and opens a new
        // tab, so a search never loses the page it started from.
        let fresh = self
            .active_tab()
            .map(|tab| tab.url == "about:newtab")
            .unwrap_or(true);
        if fresh {
            self.navigate(&url, &title);
        } else {
            let private = self.active_tab().map(|tab| tab.private).unwrap_or(self.prefs.private_default);
            self.open_tab(&url, private, &title);
        }
        Some(target)
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else { return };
        // Keep the last closed tab so it can be reopened from the tab panel.
        self.closed = Some(self.tabs.remove(index));
        if self.active == Some(id) {
            let next = self.tabs.get(index.saturating_sub(1)).or_else(|| self.tabs.get(index));
            self.active = next.map(|tab| tab.id);
            self.address = next.map(|tab| tab.url.clone()).unwrap_or_default();
        }
        self.menu = None;
        if self.tabs.is_empty() {
            let tab = self.new_tab_record("about:newtab", "New tab", false);
            self.active = Some(tab.id);
            self.tabs.push(tab);
        }
        self.save();
    }

    pub fn toggle_pin(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.pinned = !tab.pinned;
        }
        self.menu = None;
        self.save();
    }

    pub fn toggle_sleep(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.sleeping = !tab.sleeping;
        }
        self.menu = None;
        self.save();
    }

    pub fn toggle_audible(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.audible = !tab.audible;
        }
        self.save();
    }

    /// Reopen the tab that was closed last. Nothing is invented: the title,
    /// address and private flag are the ones the closed tab had.
    pub fn reopen_closed(&mut self) -> bool {
        let Some(tab) = self.closed.take() else { return false };
        let mut reopened = self.new_tab_record(&tab.url, &tab.title, tab.private);
        reopened.pinned = tab.pinned;
        let id = reopened.id;
        self.tabs.push(reopened);
        self.active = Some(id);
        self.address = tab.url.clone();
        self.nav_status = Some(format!("Reopened {}", display_url(&tab.url)));
        self.menu = None;
        self.save();
        true
    }

    /// Move a tab one place left or right among the tab list.
    pub fn move_tab(&mut self, id: u64, delta: i32) -> bool {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else { return false };
        let target = index as i32 + delta;
        if target < 0 || target as usize >= self.tabs.len() {
            return false;
        }
        self.tabs.swap(index, target as usize);
        self.menu = None;
        self.nav_status = Some(format!("Moved the tab to position {} of {}.", target as usize + 1, self.tabs.len()));
        self.save();
        true
    }

    /// Open a second tab on the same address.
    pub fn duplicate_tab(&mut self, id: u64) -> Option<u64> {
        let tab = self.tabs.iter().find(|tab| tab.id == id)?.clone();
        self.open_tab(&tab.url, tab.private, &tab.title);
        self.active
    }

    /// Sleep tabs that have been idle past the configured window. The active
    /// tab, pinned tabs, audible tabs and tabs holding a microphone are never
    /// touched, and nothing is ever closed.
    pub fn sleep_idle(&mut self, allow: bool) -> usize {
        if !allow || self.prefs.sleep_after_min == 0 {
            return 0;
        }
        let at = now();
        let timeout = self.prefs.sleep_seconds();
        let active = self.active;
        let mut slept = 0;
        for tab in self.tabs.iter_mut() {
            if Some(tab.id) == active || tab.pinned || tab.sleeping || tab.audible {
                continue;
            }
            if at.saturating_sub(tab.last_active) >= timeout {
                tab.sleeping = true;
                tab.memory_mb = 0.0;
                slept += 1;
            }
        }
        slept
    }

    pub fn pressure(&self) -> bool {
        self.memory.measured && self.memory.browser_mb >= self.prefs.memory_limit_mb as f32
    }

    /// Under memory pressure the unloader takes the longest-idle tabs first,
    /// exactly like the engine's own low-memory response.
    pub fn relieve_pressure(&mut self) -> usize {
        if !self.pressure() {
            return 0;
        }
        let active = self.active;
        let mut candidates: Vec<(u64, usize)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| Some(tab.id) != active && !tab.pinned && !tab.sleeping && !tab.audible)
            .map(|(index, tab)| (tab.last_active, index))
            .collect();
        candidates.sort_by_key(|(at, _)| *at);
        let mut slept = 0;
        for (_, index) in candidates {
            if self.tabs[index].memory_mb >= 0.1 {
                self.tabs[index].sleeping = true;
                self.tabs[index].memory_mb = 0.0;
                slept += 1;
            }
            if slept >= 3 {
                break;
            }
        }
        if slept > 0 {
            self.last_change = format!("Memory pressure: {slept} tab{} put to sleep.", if slept == 1 { "" } else { "s" });
            self.save();
        }
        slept
    }

    pub fn tab_memory_mb(&self) -> f32 {
        self.tabs.iter().map(|tab| tab.memory_mb).sum()
    }

    pub fn sleeping_count(&self) -> usize {
        self.tabs.iter().filter(|tab| tab.sleeping).count()
    }

    // -- library -----------------------------------------------------------

    fn record_visit(&mut self, url: &str, title: &str) {
        if url.starts_with("about:") {
            return;
        }
        self.history.insert(0, HistoryEntry { title: title.to_string(), url: url.to_string(), at: now() });
        self.history.truncate(MAX_HISTORY);
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.bookmarks.iter().any(|bookmark| bookmark.url == url)
    }

    pub fn toggle_bookmark(&mut self) {
        let Some(tab) = self.active_tab().cloned() else { return };
        if self.is_bookmarked(&tab.url) {
            self.bookmarks.retain(|bookmark| bookmark.url != tab.url);
            self.last_change = format!("Removed {} from bookmarks.", display_url(&tab.url));
        } else {
            self.bookmarks.insert(
                0,
                Bookmark { title: tab.title.clone(), url: tab.url.clone(), at: now(), folder: "Bookmarks".into() },
            );
            self.last_change = format!("Bookmarked {}.", display_url(&tab.url));
        }
        self.save();
    }

    pub fn remove_bookmark(&mut self, index: usize) {
        if index < self.bookmarks.len() {
            self.bookmarks.remove(index);
            self.save();
        }
    }

    pub fn remove_history(&mut self, index: usize) {
        if index < self.history.len() {
            self.history.remove(index);
            self.save();
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.last_change = "Browsing history cleared.".into();
        self.save();
    }

    pub fn open_audio_blocked(&self) -> bool {
        self.tabs.iter().any(|tab| tab.audible && !tab.muted)
    }

    pub fn filtered_history(&self) -> Vec<(usize, &HistoryEntry)> {
        let needle = self.query.trim().to_lowercase();
        self.history
            .iter()
            .enumerate()
            .filter(|(_, entry)| needle.is_empty() || entry.title.to_lowercase().contains(&needle) || entry.url.to_lowercase().contains(&needle))
            .collect()
    }

    /// Downloads that match the library filter, newest first.
    pub fn filtered_downloads(&self) -> Vec<(usize, &Download)> {
        let needle = self.query.trim().to_lowercase();
        self.downloads
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                needle.is_empty()
                    || entry.name.to_lowercase().contains(&needle)
                    || entry.url.to_lowercase().contains(&needle)
                    || entry.note.to_lowercase().contains(&needle)
            })
            .collect()
    }

    /// How many downloads are saved, still running, and refused or failed.
    pub fn download_counts(&self) -> (usize, usize, usize) {
        let done = self.downloads.iter().filter(|entry| entry.state == DownloadState::Done).count();
        let active = self.downloads.iter().filter(|entry| entry.state == DownloadState::Active).count();
        let stopped = self.downloads.len() - done - active;
        (done, active, stopped)
    }

    pub fn remove_download(&mut self, index: usize) {
        if index < self.downloads.len() {
            let entry = self.downloads.remove(index);
            self.last_change = format!("Removed {} from the download list. The file itself is untouched.", entry.name);
            self.save();
        }
    }

    /// Remove every finished record from the list. No file is deleted.
    pub fn clear_downloads(&mut self) -> usize {
        let before = self.downloads.len();
        self.downloads.retain(|entry| entry.state == DownloadState::Active);
        let removed = before - self.downloads.len();
        self.last_change = if removed == 0 {
            "No finished download to clear.".into()
        } else {
            format!("Removed {removed} finished download{} from the list. Files are untouched.", if removed == 1 { "" } else { "s" })
        };
        self.save();
        removed
    }

    /// Browsing history as day groups, for the library view: Today,
    /// Yesterday, then the date. Entry order is kept and the index still
    /// points at the real entry, so removing one works from a group.
    pub fn history_groups(&self) -> Vec<(String, Vec<(usize, &HistoryEntry)>)> {
        use chrono::TimeZone;
        let today = chrono::Local::now().date_naive();
        let mut groups: Vec<(String, Vec<(usize, &HistoryEntry)>)> = Vec::new();
        for (index, entry) in self.filtered_history() {
            let date = chrono::Local.timestamp_opt(entry.at as i64, 0).single().map(|moment| moment.date_naive());
            let label = match date {
                Some(date) if date == today => "Today".to_string(),
                Some(date) if today.pred_opt() == Some(date) => "Yesterday".to_string(),
                Some(date) => date.format("%a %-d %b %Y").to_string(),
                None => "Earlier".to_string(),
            };
            match groups.last_mut() {
                Some((last, entries)) if last == &label => entries.push((index, entry)),
                _ => groups.push((label, vec![(index, entry)])),
            }
        }
        groups
    }

    pub fn filtered_bookmarks(&self) -> Vec<(usize, &Bookmark)> {
        let needle = self.query.trim().to_lowercase();
        self.bookmarks
            .iter()
            .enumerate()
            .filter(|(_, entry)| needle.is_empty() || entry.title.to_lowercase().contains(&needle) || entry.url.to_lowercase().contains(&needle))
            .collect()
    }

    // -- permissions -------------------------------------------------------

    pub fn permission(&self, kind: PermissionKind) -> PermissionState {
        self.permissions
            .iter()
            .find(|permission| permission.origin == "all sites" && permission.kind == kind)
            .map(|permission| permission.state)
            .unwrap_or(PermissionState::Ask)
    }

    pub fn cycle_permission(&mut self, kind: PermissionKind) {
        for permission in self.permissions.iter_mut() {
            if permission.origin == "all sites" && permission.kind == kind {
                permission.state = permission.state.cycle();
                self.save();
                return;
            }
        }
        self.permissions.push(Permission { origin: "all sites".into(), kind, state: PermissionState::Allow });
        self.save();
    }

    // -- AI ----------------------------------------------------------------

    pub fn grant_ai_site(&mut self, origin: &str, summaries: bool, automation: bool) {
        let origin = origin.trim().to_lowercase();
        if origin.is_empty() {
            return;
        }
        self.ai.grant(&origin, summaries, automation);
        self.last_change = format!("Aether AI grant saved for {origin}.");
        self.save();
    }

    pub fn revoke_ai_site(&mut self, origin: &str) {
        self.ai.revoke(origin);
        self.save();
    }

    /// Build the exact payload a local assistant run would receive. No model is
    /// called here: this window has no inference path, and it makes no network
    /// request. A private tab is refused before the payload is built.
    pub fn summarise_active(&mut self) {
        let Some(tab) = self.active_tab().cloned() else {
            self.notice = Some("There is no tab to summarise.".into());
            return;
        };
        match ai_context(&self.ai, &tab) {
            Ok(context) => {
                self.ai.audit.push(AuditEntry {
                    at: now(),
                    origin: host(&tab.url),
                    action: "summary".into(),
                    allowed: true,
                });
                let model = self.support.local_model.clone().unwrap_or_else(|| "no local model runtime found".into());
                self.ai_note = Some(format!(
                    "{context}\n\nRuntime: {model}. This is the exact payload; nothing has been sent, no inference runs in this window, and no network request is made."
                ));
                self.save();
            }
            Err(error) => {
                self.ai.audit.push(AuditEntry { at: now(), origin: host(&tab.url), action: "summary".into(), allowed: false });
                self.ai_note = Some(error);
                self.save();
            }
        }
    }

    pub fn automation_allowed(&self) -> Result<(), String> {
        match self.active_tab() {
            Some(tab) => ai_automation_allowed(&self.ai, tab),
            None => Err("There is no tab to automate.".into()),
        }
    }

    // -- profile actions ---------------------------------------------------

    pub fn request_open(&mut self, url: &str, private: bool) {
        match launch_plan(&self.support, url, private) {
            Ok(plan) => {
                self.pending = Some(Pending {
                    title: format!("Open {} in the external browser?", display_url(url)),
                    body: if private {
                        "The external browser opens a separate private window and applies its own private-mode storage rules. This Aether screen does not display or synchronize that window.".into()
                    } else {
                        "The address opens in a separate external browser window. Its live page and tabs are not displayed or synchronized here.".to_string()
                    },
                    detail: plan.display(),
                    action: PendingAction::OpenUrl { url: url.to_string(), private },
                });
            }
            Err(error) => self.notice = Some(error),
        }
    }

    pub fn request_apply_prefs(&mut self) {
        let Some(profile) = self.support.profile.clone() else {
            self.notice = Some("No Gecko profile was found. Open the external browser once, then try again.".into());
            return;
        };
        let target = profile.join("user.js");
        self.pending = Some(Pending {
            title: "Write Aether preferences to this profile?".into(),
            body: format!(
                "A delimited block in {} is replaced; every line outside it is preserved. Gecko reads it at the next start.",
                target.display()
            ),
            detail: managed_block(&self.prefs, &self.permissions),
            action: PendingAction::ApplyPrefs,
        });
    }

    pub fn request_clear_cache(&mut self) {
        let Some(profile) = self.support.profile.clone() else {
            self.notice = Some("No Gecko profile was found.".into());
            return;
        };
        let cache = profile.join("cache2");
        self.pending = Some(Pending {
            title: "Clear the HTTP cache?".into(),
            body: "Only cache2 is deleted. Cookies, logins, history, bookmarks and the profile's preferences are not touched.".into(),
            detail: format!("rm -r {}", cache.display()),
            action: PendingAction::ClearCache,
        });
    }

    pub fn request_open_folder(&mut self, path: PathBuf, what: &str) {
        self.pending = Some(Pending {
            title: format!("Open {what}?"),
            body: "The file manager opens this folder. Nothing is changed.".into(),
            detail: path.display().to_string(),
            action: PendingAction::OpenFolder { path, what: what.into() },
        });
    }

    pub fn approve(&mut self) {
        let Some(pending) = self.pending.take() else { return };
        match pending.action {
            PendingAction::OpenUrl { url, private } => match launch_plan(&self.support, &url, private) {
                Ok(plan) => {
                    let runner = self.runner.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.launch_rx = Some(rx);
                    std::thread::spawn(move || {
                        let args: Vec<&str> = plan.args.iter().map(String::as_str).collect();
                        let _ = tx.send(runner.run(&plan.program, &args));
                    });
                    self.last_change = format!("Opening {}.", display_url(&url));
                }
                Err(error) => self.notice = Some(error),
            },
            PendingAction::ApplyPrefs => {
                let Some(profile) = self.support.profile.clone() else {
                    self.notice = Some("The profile disappeared before the write.".into());
                    return;
                };
                let target = profile.join("user.js");
                let existing = std::fs::read_to_string(&target).unwrap_or_default();
                let block = managed_block(&self.prefs, &self.permissions);
                let merged = merge_user_js(&existing, &block);
                match std::fs::write(&target, merged) {
                    Ok(()) => {
                        self.support.profile_prefs = parse_prefs_file(&std::fs::read_to_string(profile.join("prefs.js")).unwrap_or_default());
                        self.last_change = format!("Preferences written to {}.", target.display());
                        self.save();
                    }
                    Err(error) => self.notice = Some(format!("{}: {error}", target.display())),
                }
            }
            PendingAction::ClearCache => {
                let Some(profile) = self.support.profile.clone() else {
                    self.notice = Some("The profile disappeared before the clear.".into());
                    return;
                };
                let cache = profile.join("cache2");
                match std::fs::remove_dir_all(&cache) {
                    Ok(()) => self.last_change = format!("Cleared {}.", cache.display()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => self.last_change = "The cache was already empty.".into(),
                    Err(error) => self.notice = Some(format!("{}: {error}", cache.display())),
                }
            }
            PendingAction::OpenFolder { path, .. } => {
                let runner = self.runner.clone();
                let text = path.display().to_string();
                let (tx, rx) = std::sync::mpsc::channel();
                self.launch_rx = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(runner.run("xdg-open", &[&text]));
                });
            }
        }
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    // -- persistence -------------------------------------------------------

    pub fn save(&mut self) {
        // With the module off the session was never read, so it must not be
        // written: an empty browser would erase the saved one.
        if self.state_pending {
            return;
        }
        self.saved = SavedBrowser {
            prefs: self.prefs.clone(),
            tabs: self.tabs.clone(),
            active: self.active,
            next_id: self.next_id,
            bookmarks: self.bookmarks.clone(),
            history: self.history.clone(),
            downloads: self.downloads.clone(),
            permissions: self.permissions.clone(),
            ai: self.ai.clone(),
            clean: true,
        };
        if let Err(error) = save_to(&self.config_path, &self.saved) {
            self.notice = Some(format!("Session was not saved: {error}"));
        }
    }

    pub fn prefs_dirty(&self) -> bool {
        self.prefs != self.saved.prefs
    }

    pub fn profile_path(&self) -> Option<PathBuf> {
        self.support.profile.clone()
    }

    pub fn library_count(&self) -> String {
        format!("{} bookmarks · {} visits · {} downloads", self.bookmarks.len(), self.history.len(), self.downloads.len())
    }

    pub fn status_line(&self) -> String {
        if !self.loaded {
            "reading this machine".into()
        } else if let Some(error) = self.support.candidates.first() {
            error.clone()
        } else if self.support.ready() {
            self.support.binary_label()
        } else {
            "optional · engine not installed".into()
        }
    }
}

pub fn default_permissions() -> Vec<Permission> {
    PermissionKind::ALL
        .iter()
        .map(|kind| Permission { origin: "all sites".into(), kind: *kind, state: PermissionState::Ask })
        .collect()
}

pub fn default_bookmarks() -> Vec<Bookmark> {
    let at = now();
    [
        ("AetherOS", "https://aetheros.local/start"),
        ("Aether docs", "https://aetheros.local/docs"),
        ("DuckDuckGo", "https://duckduckgo.com/"),
        ("MDN Web Docs", "https://developer.mozilla.org/"),
    ]
    .iter()
    .map(|(title, url)| Bookmark { title: title.to_string(), url: url.to_string(), at, folder: "Bookmarks".into() })
    .collect()
}
