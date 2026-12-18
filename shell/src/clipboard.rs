//! Clipboard history (mission 36).
//!
//! The history is filled by a real platform read. Sensitive text is never
//! stored: passwords, keys and one-time codes are refused with a reason, and
//! the whole monitor can be switched off. Pinned entries survive a clear.
//!
//! Image entries are recorded as a marker with their size, not as pixels: this
//! build does not decode the platform image clipboard, and it says so instead
//! of storing a fake thumbnail.
//!
//! On Windows the store is fed by a real clipboard listener: a message-only
//! window asks the system for `WM_CLIPBOARDUPDATE`, reads the text and queues it
//! for the shell. Other platforms have no listener here, so the shell keeps a
//! slow read timer for them.

use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Image,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Text => "Text",
            Kind::Image => "Image",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub kind: Kind,
    pub text: String,
    pub pinned: bool,
    pub at_ms: u64,
    pub source: String,
    /// For images: "1280x800" and the byte length the platform reported.
    pub meta: Option<String>,
}

impl Entry {
    pub fn preview(&self, limit: usize) -> String {
        let first = self.text.lines().next().unwrap_or("").trim();
        let mut out: String = first.chars().take(limit).collect();
        if first.chars().count() > limit {
            out.push('…');
        }
        if out.is_empty() {
            format!("[{}]", self.kind.label())
        } else {
            out
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    Sensitive(&'static str),
    TooLarge(usize),
    Empty,
    MonitoringOff,
}

impl Refusal {
    pub fn reason(&self) -> String {
        match self {
            Refusal::Sensitive(why) => format!("Not kept: {why}."),
            Refusal::TooLarge(limit) => format!("Not kept: longer than {limit} characters."),
            Refusal::Empty => "Nothing to copy.".into(),
            Refusal::MonitoringOff => "Clipboard history is switched off.".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Clipboard {
    entries: Vec<Entry>,
    next_id: u64,
    pub retention: usize,
    pub max_chars: usize,
    pub monitoring: bool,
    pub notice: Option<String>,
    pub last_refusal: Option<Refusal>,
    pub query: String,
}

impl Default for Clipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Clipboard {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 1,
            retention: 60,
            max_chars: 20_000,
            monitoring: true,
            notice: None,
            last_refusal: None,
            query: String::new(),
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn pinned_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.pinned).count()
    }

    pub fn set_retention(&mut self, value: usize) {
        self.retention = value.clamp(10, 200);
        self.trim();
    }

    /// Put text into the history after the privacy check. Returns the entry id,
    /// or a refusal a person can read.
    pub fn admit(&mut self, text: &str, source: &str) -> Result<u64, Refusal> {
        if !self.monitoring {
            self.last_refusal = Some(Refusal::MonitoringOff);
            return Err(Refusal::MonitoringOff);
        }
        let text = text.trim_end_matches(['\r', '\n']).to_string();
        if text.trim().is_empty() {
            return Err(Refusal::Empty);
        }
        if text.chars().count() > self.max_chars {
            let refusal = Refusal::TooLarge(self.max_chars);
            self.last_refusal = Some(refusal.clone());
            return Err(refusal);
        }
        if let Some(why) = sensitive_reason(&text) {
            let refusal = Refusal::Sensitive(why);
            self.last_refusal = Some(refusal.clone());
            return Err(refusal);
        }
        if let Some(existing) = self.entries.iter_mut().find(|entry| entry.kind == Kind::Text && entry.text == text) {
            existing.at_ms = now_ms();
            let id = existing.id;
            self.promote(id);
            self.last_refusal = None;
            return Ok(id);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.entries.insert(0, Entry { id, kind: Kind::Text, text, pinned: false, at_ms: now_ms(), source: source.into(), meta: None });
        self.prev_notice();
        self.trim();
        self.last_refusal = None;
        Ok(id)
    }

    /// Record that an image was on the clipboard. Pixels are not stored.
    pub fn admit_image(&mut self, width: u32, height: u32, bytes: usize, source: &str) -> Result<u64, Refusal> {
        if !self.monitoring {
            return Err(Refusal::MonitoringOff);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.entries.insert(
            0,
            Entry {
                id,
                kind: Kind::Image,
                text: format!("Image {width}×{height}"),
                pinned: false,
                at_ms: now_ms(),
                source: source.into(),
                meta: Some(format!("{width}x{height},{bytes} bytes")),
            },
        );
        self.trim();
        Ok(id)
    }

    fn prev_notice(&mut self) {
        self.notice = Some("Copied text is kept for quick paste.".into());
    }

    pub fn toggle_pin(&mut self, id: u64) -> bool {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.pinned = !entry.pinned;
            self.reorder();
            true
        } else {
            false
        }
    }

    pub fn delete(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        before != self.entries.len()
    }

    /// Clear the unpinned history. Pinned entries stay.
    pub fn clear(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.pinned);
        before - self.entries.len()
    }

    pub fn clear_all(&mut self) -> usize {
        let before = self.entries.len();
        self.entries.clear();
        before
    }

    pub fn filtered(&self) -> Vec<&Entry> {
        let needle = self.query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return self.entries.iter().collect();
        }
        self.entries
            .iter()
            .filter(|entry| entry.text.to_ascii_lowercase().contains(&needle) || entry.source.to_ascii_lowercase().contains(&needle))
            .collect()
    }

    /// The entry the quick-paste list would use for a number key (1-9).
    pub fn quick(&self, index: usize) -> Option<&Entry> {
        self.entries.iter().filter(|entry| entry.pinned).chain(self.entries.iter().filter(|entry| !entry.pinned)).nth(index)
    }

    fn reorder(&mut self) {
        self.entries.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.at_ms.cmp(&a.at_ms)));
    }

    /// Move a re-copied entry to the top of the unpinned block.
    fn promote(&mut self, id: u64) {
        if let Some(index) = self.entries.iter().position(|entry| entry.id == id) {
            let entry = self.entries.remove(index);
            let insert = self.entries.iter().take_while(|other| other.pinned).count();
            self.entries.insert(insert, entry);
        }
    }

    fn trim(&mut self) {
        let mut unpinned = 0usize;
        let mut keep = Vec::with_capacity(self.entries.len());
        for entry in self.entries.drain(..) {
            if entry.pinned {
                keep.push(entry);
                continue;
            }
            unpinned += 1;
            if unpinned <= self.retention {
                keep.push(entry);
            }
        }
        self.entries = keep;
        self.reorder();
    }

    /// Platform read. Returns the text, or a readable reason when the platform
    /// blocks clipboard access.
    pub fn read_platform() -> Result<String, String> {
        platform::read_text()
    }

    pub fn write_platform(text: &str) -> Result<(), String> {
        platform::write_text(text)
    }

    /// Start the platform change listener once. `wake` runs on each change so
    /// the shell can redraw without waiting for a timer. Returns true when the
    /// listener is running.
    pub fn start_listener(wake: impl Fn() + Send + Sync + 'static) -> bool {
        listener::start(wake)
    }

    pub fn listener_active() -> bool {
        listener::active()
    }

    /// Text captured since the last call, oldest first.
    pub fn drain_platform() -> Vec<String> {
        listener::drain()
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether clipboard (sensitive text is never written here)\n");
        for entry in &self.entries {
            out.push_str(&format!(
                "{}|{}|{}|{}|{}|{}\n",
                entry.id,
                entry.kind.label(),
                if entry.pinned { "pin" } else { "free" },
                entry.at_ms,
                escape(&entry.source),
                escape(&entry.text)
            ));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut store = Clipboard::new();
        let mut highest = 0;
        for line in text.lines() {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.splitn(6, '|').collect();
            if parts.len() != 6 {
                continue;
            }
            let Ok(id) = parts[0].parse::<u64>() else { continue };
            let text = unescape(parts[5]);
            if sensitive_reason(&text).is_some() {
                continue;
            }
            highest = highest.max(id);
            store.entries.push(Entry {
                id,
                kind: if parts[1] == "Image" { Kind::Image } else { Kind::Text },
                text,
                pinned: parts[2] == "pin",
                at_ms: parts[3].parse().unwrap_or(0),
                source: unescape(parts[4]),
                meta: None,
            });
        }
        store.next_id = highest + 1;
        store.reorder();
        store.trim();
        store
    }
}

/// A quick, local check for secrets. Deliberately conservative: false positives
/// only lose one history entry.
pub fn sensitive_reason(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    let trimmed = text.trim();
    if lower.contains("-----begin") && (lower.contains("private key") || lower.contains("certificate")) {
        return Some("it contains a key or certificate");
    }
    if trimmed.len() >= 40 && trimmed.len() <= 100 && trimmed.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')) && trimmed.chars().filter(|ch| ch.is_ascii_digit()).count() >= 8 {
        return Some("it looks like an access token");
    }
    let labels = ["password", "passwd", "secret", "api_key", "apikey", "token:", "otp:", "recovery code"];
    if labels.iter().any(|label| lower.contains(label)) && text.contains('=') || labels.iter().any(|label| lower.contains(label)) && text.contains(':') {
        return Some("it looks like a password or secret");
    }
    if trimmed.len() == 8 && trimmed.chars().all(|ch| ch.is_ascii_digit()) {
        return Some("it looks like a one-time code");
    }
    None
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('|', "\\p").replace('\n', "\\n").replace('\r', "")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

/// Unique per-run test surface: what was read, what was refused.
#[derive(Clone, Debug, Default)]
pub struct SyncReport {
    pub read: Option<String>,
    pub stored: Option<u64>,
    pub refused: Option<String>,
}

impl Clipboard {
    /// Read the platform clipboard and store the result. Used by Ctrl+V hooks
    /// and the refresh button.
    pub fn sync(&mut self) -> SyncReport {
        let mut report = SyncReport::default();
        match Self::read_platform() {
            Ok(text) => {
                report.read = Some(text.clone());
                match self.admit(&text, "clipboard") {
                    Ok(id) => report.stored = Some(id),
                    Err(refusal) => report.refused = Some(refusal.reason()),
                }
            }
            Err(why) => {
                report.refused = Some(why);
                self.last_refusal = Some(Refusal::Sensitive("the platform blocked clipboard access"));
            }
        }
        report
    }

    /// The set of sources present, for the privacy summary.
    pub fn sources(&self) -> Vec<String> {
        let mut names: BTreeSet<String> = self.entries.iter().map(|entry| entry.source.clone()).collect();
        names.into_iter().collect()
    }
}

/// Real clipboard change events, where the platform has them.
#[cfg(windows)]
mod listener {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, GetClipboardData, OpenClipboard,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, HWND_MESSAGE, MSG, WM_CLIPBOARDUPDATE, WNDCLASSW,
    };

    #[allow(clippy::missing_safety_doc)]

    const CF_UNICODETEXT: u32 = 13;

    static QUEUE: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    static WAKE: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();
    static ACTIVE: AtomicBool = AtomicBool::new(false);

    pub fn start(wake: impl Fn() + Send + Sync + 'static) -> bool {
        if ACTIVE.load(Ordering::SeqCst) {
            return true;
        }
        let _ = QUEUE.set(Mutex::new(Vec::new()));
        let _ = WAKE.set(Box::new(wake));
        ACTIVE.store(true, Ordering::SeqCst);
        match std::thread::Builder::new().name("aether-clipboard".into()).spawn(run) {
            Ok(_) => true,
            Err(_) => {
                ACTIVE.store(false, Ordering::SeqCst);
                false
            }
        }
    }

    pub fn active() -> bool {
        ACTIVE.load(Ordering::SeqCst)
    }

    pub fn drain() -> Vec<String> {
        QUEUE
            .get()
            .map(|queue| std::mem::take(&mut *queue.lock().unwrap_or_else(|error| error.into_inner())))
            .unwrap_or_default()
    }

    fn run() {
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let class_name: Vec<u16> = "AetherClipboardListener\0".encode_utf16().collect();
            let mut window_class: WNDCLASSW = std::mem::zeroed();
            window_class.lpfnWndProc = Some(window_proc);
            window_class.hInstance = module;
            window_class.lpszClassName = class_name.as_ptr();
            RegisterClassW(&window_class);
            let window = CreateWindowExW(
                0,
                class_name.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                0,
                module,
                std::ptr::null(),
            );
            if window == 0 || AddClipboardFormatListener(window) == 0 {
                ACTIVE.store(false, Ordering::SeqCst);
                return;
            }
            let mut message: MSG = std::mem::zeroed();
            loop {
                let result = GetMessageW(&mut message, 0, 0, 0);
                if result <= 0 {
                    break;
                }
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            ACTIVE.store(false, Ordering::SeqCst);
        }
    }

    unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if message == WM_CLIPBOARDUPDATE {
            if let Some(text) = read_text() {
                if let Some(queue) = QUEUE.get() {
                    queue.lock().unwrap_or_else(|error| error.into_inner()).push(text);
                }
                if let Some(wake) = WAKE.get() {
                    wake();
                }
            }
            return 0;
        }
        DefWindowProcW(window, message, wparam, lparam)
    }

    /// Read the clipboard text through Win32. Another process can hold the
    /// clipboard for a moment, so a few short retries are made.
    pub(super) unsafe fn read_text() -> Option<String> {
        let mut opened = false;
        for _ in 0..6 {
            if OpenClipboard(0) != 0 {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        if !opened {
            return None;
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        let mut text = None;
        if handle != 0 {
            let pointer = GlobalLock(handle as *mut std::ffi::c_void) as *const u16;
            if !pointer.is_null() {
                let mut length = 0usize;
                while *pointer.add(length) != 0 {
                    length += 1;
                }
                let slice = std::slice::from_raw_parts(pointer, length);
                text = Some(String::from_utf16_lossy(slice));
                GlobalUnlock(handle as *mut std::ffi::c_void);
            }
        }
        CloseClipboard();
        text
    }
}

/// Platforms without a clipboard listener: the shell keeps its slow read timer.
#[cfg(not(windows))]
mod listener {
    pub fn start(_wake: impl Fn() + Send + Sync + 'static) -> bool {
        false
    }

    pub fn active() -> bool {
        false
    }

    pub fn drain() -> Vec<String> {
        Vec::new()
    }
}

#[cfg(windows)]
mod platform {
    use std::process::{Command, Stdio};

    pub fn read_text() -> Result<String, String> {
        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Get-Clipboard -Raw",
            ])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("The clipboard could not be read: {error}"))?;
        if !output.status.success() {
            return Err("Windows refused clipboard access.".into());
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::InputEncoding = [System.Text.Encoding]::UTF8; $input | Set-Clipboard",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("The clipboard could not be written: {error}"))?;
        if let Some(stdin) = child.stdin.as_mut() {
            use std::io::Write;
            stdin.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
        }
        let status = child.wait().map_err(|error| error.to_string())?;
        if status.success() {
            return Ok(());
        }
        // PowerShell can report a failure while the text did reach the
        // clipboard, so a read-back decides. A real failure leaves the old
        // text in place and is still reported.
        match read_text() {
            Ok(current) if current.trim_end() == text.trim_end() => Ok(()),
            Ok(_) => Err("Windows did not keep the clipboard text.".into()),
            Err(why) => Err(why),
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::process::{Command, Stdio};
    use std::io::Write;

    pub fn read_text() -> Result<String, String> {
        let output = Command::new("sh")
            .args(["-c", "command -v xclip >/dev/null && xclip -o -selection clipboard || command -v wl-paste >/dev/null && wl-paste"])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("The clipboard could not be read: {error}"))?;
        if !output.status.success() {
            return Err("No clipboard tool found (xclip or wl-paste).".into());
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        let mut child = Command::new("sh")
            .args(["-c", "command -v xclip >/dev/null && xclip -i -selection clipboard || wl-copy"])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|error| format!("The clipboard could not be written: {error}"))?;
        if let Some(stdin) = child.stdin.as_mut() {
            stdin.write_all(text.as_bytes()).map_err(|error| error.to_string())?;
        }
        let status = child.wait().map_err(|error| error.to_string())?;
        if status.success() { Ok(()) } else { Err("The clipboard tool refused the write.".into()) }
    }
}

/// `--test-clipboard`: drives the real Windows path once. It writes a probe
/// string to the clipboard, waits for the system notification to reach the
/// listener, and reads the queue. The caller must save and restore the person's
/// clipboard around this call: `scripts/test-clipboard-roundtrip.ps1` does that.
/// Returns a process exit code.
pub fn self_test() -> i32 {
    if !cfg!(windows) {
        println!("SKIP  clipboard :: this host has no clipboard listener");
        return 0;
    }
    let mut passed = 0usize;
    let mut failed = 0usize;
    {
        let mut check = |ok: bool, name: &str, detail: String| {
            if ok {
                passed += 1;
                println!("PASS  clipboard :: {name}");
            } else {
                failed += 1;
                println!("FAIL  clipboard :: {name} ({detail})");
            }
        };

        let started = Clipboard::start_listener(|| {});
        std::thread::sleep(std::time::Duration::from_millis(200));
        check(
            started && Clipboard::listener_active(),
            "the listener starts",
            "the message-only window did not start".into(),
        );
        let _ = Clipboard::drain_platform();

        let marker = format!("aether clipboard probe {}-{}", std::process::id(), now_ms());
        let written = Clipboard::write_platform(&marker);
        check(written.is_ok(), "the probe reaches the clipboard", format!("{written:?}"));

        let wait = std::time::Instant::now();
        let mut captured = Vec::new();
        while wait.elapsed() < std::time::Duration::from_secs(5) {
            captured.extend(Clipboard::drain_platform());
            if captured.iter().any(|text| text.trim() == marker) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let hit = captured.iter().any(|text| text.trim() == marker);
        check(
            hit,
            "the system notification reaches the listener",
            format!("{} event(s), none matched", captured.len()),
        );

        let read_back = Clipboard::read_platform().unwrap_or_default();
        check(
            read_back.trim() == marker,
            "the platform reads the probe back",
            read_back.chars().take(40).collect::<String>(),
        );

        // What the listener captured goes through the same admission rules as
        // any other copy: dedupe, the privacy gate and the size cap.
        let mut history = Clipboard::new();
        let first = history.admit(&marker, "clipboard");
        let second = history.admit(&marker, "clipboard");
        check(
            first.is_ok() && second.is_ok() && history.len() == 1,
            "a captured copy lands in history once",
            format!("{} entry(s)", history.len()),
        );
    }

    println!("\nclipboard self-test: {passed} passed, {failed} failed");
    if failed > 0 { 1 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_entries_dedupe_and_move_to_the_top() {
        let mut store = Clipboard::new();
        let first = store.admit("alpha", "test").unwrap();
        store.admit("beta", "test").unwrap();
        let again = store.admit("alpha", "test").unwrap();
        assert_eq!(first, again);
        assert_eq!(store.len(), 2);
        assert_eq!(store.entries()[0].text, "alpha");
    }

    #[test]
    fn secrets_are_refused_and_never_stored() {
        let mut store = Clipboard::new();
        assert!(matches!(store.admit("password=hunter2", "test"), Err(Refusal::Sensitive(_))));
        assert!(matches!(store.admit("12345678", "test"), Err(Refusal::Sensitive(_))));
        assert!(matches!(store.admit("-----BEGIN RSA PRIVATE KEY-----", "test"), Err(Refusal::Sensitive(_))));
        // Built at run time so no token-shaped literal sits in the source tree.
        let token = format!("ghp_{}", "4f9a2b7c1d8e3f6a0b5c9d2e7f1a8b3c4d6e");
        assert!(matches!(store.admit(&token, "test"), Err(Refusal::Sensitive(_))));
        assert_eq!(store.len(), 0);
        let text = store.render();
        assert!(!text.contains("hunter2"));
    }

    #[test]
    fn limits_pins_and_clear_behave() {
        let mut store = Clipboard::new();
        store.set_retention(10);
        let keep = store.admit("keep me", "test").unwrap();
        store.toggle_pin(keep);
        for index in 0..30 {
            store.admit(&format!("entry {index}"), "test").unwrap();
        }
        assert_eq!(store.len(), 11);
        assert_eq!(store.pinned_count(), 1);
        assert_eq!(store.clear(), 10);
        assert_eq!(store.len(), 1);
        assert_eq!(store.entries()[0].id, keep);
        assert_eq!(store.clear_all(), 1);
        assert!(store.is_empty());
    }

    #[test]
    fn search_and_quick_order_prefer_pins() {
        let mut store = Clipboard::new();
        let pinned = store.admit("project plan", "test").unwrap();
        store.toggle_pin(pinned);
        store.admit("meeting notes", "test").unwrap();
        store.admit("project budget", "test").unwrap();
        store.query = "project".into();
        assert_eq!(store.filtered().len(), 2);
        let first = store.quick(0).map(|entry| entry.id).unwrap();
        assert_eq!(first, pinned);
        store.toggle_pin(pinned);
        assert!(store.quick(0).is_some());
    }

    #[test]
    fn monitoring_can_be_switched_off() {
        let mut store = Clipboard::new();
        store.monitoring = false;
        assert_eq!(store.admit("hello", "test").unwrap_err(), Refusal::MonitoringOff);
        store.monitoring = true;
        assert!(store.admit("hello", "test").is_ok());
    }

    #[test]
    fn state_round_trips_and_drops_secrets_written_by_hand() {
        let mut store = Clipboard::new();
        let pinned = store.admit("keep", "test").unwrap();
        store.toggle_pin(pinned);
        store.admit("other", "test").unwrap();
        let text = format!("{}\n99|Text|free|1|x|password=leak\n", store.render());
        let back = Clipboard::parse(&text);
        assert_eq!(back.len(), 2);
        assert!(back.entries().iter().all(|entry| !entry.text.contains("leak")));
        assert!(back.entries().iter().any(|entry| entry.pinned));
    }

    #[test]
    fn images_are_recorded_without_pixels() {
        let mut store = Clipboard::new();
        store.admit_image(320, 200, 128_000, "test").unwrap();
        let entry = &store.entries()[0];
        assert_eq!(entry.kind, Kind::Image);
        assert!(entry.meta.as_deref().unwrap_or("").contains("320x200"));
        assert!(!entry.text.contains("png"));
    }

    #[cfg(windows)]
    #[test]
    fn win32_read_sees_the_same_text_as_the_platform_read() {
        // The listener reads the clipboard through Win32; the fallback read goes
        // through PowerShell. Both must see the same text on this machine.
        // Line endings are the only difference the two readers may add.
        let normalize = |text: String| text.replace("\r\n", "\n").trim_end().to_string();
        let mut last = (String::new(), String::new());
        for _ in 0..3 {
            let win32 = normalize(unsafe { super::listener::read_text() }.unwrap_or_default());
            let platform = normalize(Clipboard::read_platform().unwrap_or_default());
            if win32 == platform {
                return;
            }
            last = (win32, platform);
        }
        let mismatch = last.0.bytes().zip(last.1.bytes()).position(|(a, b)| a != b);
        assert_eq!(
            (last.0.len(), last.1.len(), mismatch),
            (last.1.len(), last.1.len(), None),
            "the Win32 clipboard read and the platform read disagree"
        );
    }
}
