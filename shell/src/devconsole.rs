//! Developer console (mission 54).
//!
//! One place to read what the shell did: action calls, events, extension
//! failures and screen changes. The log is bounded, searchable and filtered by
//! level and target. Every line and every export passes through [`redact`], so a
//! password, token or bearer header can never be copied out by accident.

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::intel::Intel;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub at_ms: u64,
    pub level: Level,
    pub target: String,
    pub message: String,
}

impl LogLine {
    pub fn text(&self) -> String {
        format!("{:>8}  {:<5}  {:<14}  {}", clock(self.at_ms), self.level.label(), self.target, self.message)
    }
}

/// The most lines the console keeps.
pub const MAX_LINES: usize = 600;
/// The most characters a single line keeps; the rest is cut with a marker.
pub const MAX_LINE: usize = 4096;
/// The most bytes the whole log keeps.
pub const MAX_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Console {
    lines: VecDeque<LogLine>,
    pub query: String,
    pub level: Option<Level>,
    pub target: String,
    pub notice: Option<String>,
    dropped: u64,
    /// True while the console is open or pinned. Off means every line is
    /// dropped at the door, so a closed console holds nothing.
    capturing: bool,
    /// Lines that were refused because recording was off.
    withheld: u64,
    /// Bytes held by the messages that are kept.
    bytes: usize,
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

impl Console {
    pub fn new() -> Self {
        Self {
            lines: VecDeque::new(),
            query: String::new(),
            level: None,
            target: String::new(),
            notice: None,
            dropped: 0,
            capturing: false,
            withheld: 0,
            bytes: 0,
        }
    }

    /// Turn recording on or off. Off returns the held memory to the system:
    /// the log is cleared, so a closed console keeps no line and no string.
    pub fn set_capture(&mut self, on: bool) {
        if on == self.capturing {
            return;
        }
        self.capturing = on;
        if !on {
            self.lines.clear();
            self.bytes = 0;
            self.dropped = 0;
        }
    }

    pub fn capturing(&self) -> bool {
        self.capturing
    }

    /// Lines refused because recording was off.
    pub fn withheld(&self) -> u64 {
        self.withheld
    }

    /// Bytes held by the kept messages.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn log(&mut self, level: Level, target: &str, message: &str) {
        // With recording off, nothing is formatted, redacted or kept.
        if !self.capturing {
            self.withheld += 1;
            return;
        }
        let mut text = redact(message);
        if text.chars().count() > MAX_LINE {
            text = text.chars().take(MAX_LINE).collect::<String>() + "… [cut]";
        }
        let size = text.len() + target.len();
        self.bytes += size;
        self.lines.push_front(LogLine { at_ms: now_ms(), level, target: target.into(), message: text });
        while self.lines.len() > MAX_LINES || (self.bytes > MAX_BYTES && self.lines.len() > 1) {
            if let Some(old) = self.lines.pop_back() {
                self.bytes = self.bytes.saturating_sub(old.message.len() + old.target.len());
            }
            self.dropped += 1;
        }
    }

    pub fn info(&mut self, target: &str, message: &str) {
        self.log(Level::Info, target, message);
    }

    pub fn warn(&mut self, target: &str, message: &str) {
        self.log(Level::Warn, target, message);
    }

    pub fn error(&mut self, target: &str, message: &str) {
        self.log(Level::Error, target, message);
    }

    pub fn lines(&self) -> &VecDeque<LogLine> {
        &self.lines
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    pub fn clear(&mut self) -> usize {
        let count = self.lines.len();
        self.lines.clear();
        self.bytes = 0;
        count
    }

    pub fn filtered(&self) -> Vec<&LogLine> {
        let needle = self.query.trim().to_ascii_lowercase();
        let target = self.target.trim().to_ascii_lowercase();
        self.lines
            .iter()
            .filter(|line| self.level.map(|level| line.level == level).unwrap_or(true))
            .filter(|line| target.is_empty() || line.target.to_ascii_lowercase().contains(&target))
            .filter(|line| needle.is_empty() || line.message.to_ascii_lowercase().contains(&needle) || line.target.to_ascii_lowercase().contains(&needle))
            .collect()
    }

    pub fn targets(&self) -> Vec<String> {
        let mut names: Vec<String> = self.lines.iter().map(|line| line.target.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        let info = self.lines.iter().filter(|line| line.level == Level::Info).count();
        let warn = self.lines.iter().filter(|line| line.level == Level::Warn).count();
        let error = self.lines.iter().filter(|line| line.level == Level::Error).count();
        (info, warn, error)
    }

    /// A copyable report: log, registry and event tail. Everything is redacted.
    pub fn export(&self, intel: &Intel) -> String {
        let mut out = String::from("# Aether developer report\n\n## Log\n\n");
        for line in self.lines.iter().take(200) {
            out.push_str(&format!("{}\n", line.text()));
        }
        out.push_str("\n## Actions\n\n");
        for spec in intel.actions() {
            out.push_str(&format!("{} — {} [{}]\n", spec.signature(), spec.label, if spec.builtin { "built-in" } else { "extension" }));
        }
        out.push_str("\n## Recent events\n\n");
        for event in intel.bus.events().iter().rev().take(60) {
            out.push_str(&format!("{}  {}  {}\n", event.seq, event.topic, event.summary()));
        }
        out.push_str("\n## Diagnostics\n\n");
        for (key, value) in self.diagnostics(intel) {
            out.push_str(&format!("{key}: {value}\n"));
        }
        redact(&out)
    }

    pub fn diagnostics(&self, intel: &Intel) -> Vec<(String, String)> {
        vec![
            ("Version".into(), env!("CARGO_PKG_VERSION").to_string()),
            ("Actions".into(), format!("{} registered", intel.actions().len())),
            ("Events".into(), format!("{} kept, {} refused to break a loop", intel.bus.events().len(), intel.bus.refused())),
            ("Listeners".into(), format!("{}", intel.bus.subscriptions().len())),
            ("Action calls".into(), format!("{}", intel.calls())),
            ("Last error".into(), intel.last_error().unwrap_or("none").to_string()),
            (
                "Log".into(),
                format!(
                    "{} lines, {} kept bytes, {} dropped, {} withheld (recording {})",
                    self.lines.len(),
                    self.bytes,
                    self.dropped,
                    self.withheld,
                    if self.capturing { "on" } else { "off" }
                ),
            ),
            ("Platform".into(), std::env::consts::OS.to_string()),
        ]
    }

    pub fn status(&self) -> String {
        let (info, warn, error) = self.counts();
        format!("{info} info, {warn} warning, {error} error")
    }
}

/// Remove secret-looking values from text. Deliberately aggressive.
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let lower = line.to_ascii_lowercase();
        let secret_label = ["password", "passwd", "token", "secret", "api_key", "apikey", "authorization", "bearer", "private key"]
            .iter()
            .any(|label| lower.contains(label));
        if secret_label {
            if let Some(index) = line.find(['=', ':']) {
                out.push_str(&line[..=index]);
                out.push_str(" [redacted]");
                out.push('\n');
                continue;
            }
            out.push_str("[redacted line]\n");
            continue;
        }
        out.push_str(&mask_tokens(line));
        out.push('\n');
    }
    if !text.ends_with('\n') {
        out.pop();
    }
    out
}

fn mask_tokens(line: &str) -> String {
    let mut result = String::new();
    for word in line.split_inclusive(' ') {
        let trimmed = word.trim_end();
        let looks_like_key = trimmed.len() >= 32
            && trimmed.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
            && trimmed.chars().filter(|ch| ch.is_ascii_digit()).count() >= 6;
        if looks_like_key {
            result.push_str("[redacted] ");
        } else {
            result.push_str(word);
        }
    }
    result.trim_end().to_string()
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

fn clock(ms: u64) -> String {
    let seconds = (ms / 1000) % 86_400;
    format!("{:02}:{:02}:{:02}", seconds / 3600, (seconds / 60) % 60, seconds % 60)
}

/// `--console-demo`: log while recording is off, on and off again, and print
/// what the console really keeps.
pub fn demo() -> Result<(), String> {
    let mut console = Console::new();
    println!("console: caps {} line(s), {} byte(s), {} character(s) per line", MAX_LINES, MAX_BYTES, MAX_LINE);
    println!("console: recording {}", console.capturing());
    for index in 0..10_000 {
        console.info("shell", &format!("action {index} ran while the console was closed"));
    }
    println!(
        "console: 10000 line(s) while off: kept {}, {} byte(s) held, {} withheld",
        console.lines().len(),
        console.bytes(),
        console.withheld()
    );
    console.set_capture(true);
    for index in 0..10_000 {
        console.info("shell", &format!("action {index} ran while the console was open"));
    }
    println!(
        "console: 10000 line(s) while on: kept {}, {} byte(s) held, {} dropped",
        console.lines().len(),
        console.bytes(),
        console.dropped()
    );
    console.set_capture(false);
    console.set_capture(true);
    let long = "x".repeat(100_000);
    console.warn("test", &long);
    let kept = console.lines().front().map(|line| line.message.chars().count()).unwrap_or(0);
    println!("console: one 100000-character line: kept {kept} character(s) with the cut marker");
    console.error("terminal", "token=abcd1234 and password=hunter2");
    let line = console.lines().front().map(|line| line.message.clone()).unwrap_or_default();
    println!("console: a secret line is stored as {line:?}");
    if line.contains("abcd1234") || line.contains("hunter2") {
        return Err("a secret survived the console".into());
    }
    console.set_capture(false);
    println!(
        "console: after closing: kept {}, {} byte(s) held, withheld {}",
        console.lines().len(),
        console.bytes(),
        console.withheld()
    );
    if console.lines().len() != 0 || console.bytes() != 0 {
        return Err("the closed console still holds lines".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intel::ActionSpec;

    #[test]
    fn recording_off_keeps_nothing_and_off_again_releases_it() {
        let mut console = Console::new();
        assert!(!console.capturing());
        for _ in 0..100 {
            console.info("shell", "hidden");
        }
        assert_eq!(console.lines().len(), 0);
        assert_eq!(console.bytes(), 0);
        assert_eq!(console.withheld(), 100);
        console.set_capture(true);
        console.info("shell", "shown");
        assert_eq!(console.lines().len(), 1);
        assert!(console.bytes() > 0);
        console.set_capture(false);
        assert_eq!(console.lines().len(), 0, "a closed console keeps no line");
        assert_eq!(console.bytes(), 0, "a closed console keeps no byte");
    }

    #[test]
    fn a_long_line_is_cut_and_the_log_stays_under_its_byte_cap() {
        let mut console = Console::new();
        console.set_capture(true);
        console.warn("test", &"y".repeat(MAX_LINE * 4));
        assert!(console.lines().front().unwrap().message.chars().count() <= MAX_LINE + 8);
        for _ in 0..2_000 {
            console.info("test", &"z".repeat(MAX_LINE));
        }
        assert!(console.lines().len() <= MAX_LINES);
        assert!(console.bytes() <= MAX_BYTES, "{} bytes are held", console.bytes());
    }

    #[test]
    fn secrets_never_survive_redaction() {
        // Built at run time so no token-shaped literal sits in the source tree.
        let token = format!("ghp_{}", "4f9a2b7c1d8e3f6a0b5c9d2e7f1a8b3c4d6e");
        let text = format!("password=hunter2\nauthorization: Bearer abc\ntoken: xyz\nkey {token}\nplain line");
        let safe = redact(&text);
        assert!(!safe.contains("hunter2"));
        assert!(!safe.contains("xyz"));
        assert!(!safe.contains(&token));
        assert!(safe.contains("plain line"));
        assert!(safe.contains("[redacted]"));
    }

    #[test]
    fn logs_filter_by_level_target_and_text() {
        let mut console = Console::new();
        console.set_capture(true);
        console.info("shell", "opened files");
        console.warn("network", "link is slow");
        console.error("terminal", "command failed");
        assert_eq!(console.filtered().len(), 3);
        console.level = Some(Level::Warn);
        assert_eq!(console.filtered().len(), 1);
        console.level = None;
        console.query = "command".into();
        assert_eq!(console.filtered().len(), 1);
        console.query.clear();
        console.target = "net".into();
        assert_eq!(console.filtered().len(), 1);
        assert_eq!(console.counts(), (1, 1, 1));
        assert!(console.targets().contains(&"shell".to_string()));
    }

    #[test]
    fn the_log_is_bounded_and_reports_drops() {
        let mut console = Console::new();
        console.set_capture(true);
        for index in 0..650 {
            console.info("test", &format!("line {index}"));
        }
        assert_eq!(console.lines().len(), 600);
        assert_eq!(console.dropped(), 50);
        assert_eq!(console.clear(), 600);
    }

    #[test]
    fn export_includes_registry_events_and_no_secrets() {
        let mut intel = Intel::new();
        intel.register(ActionSpec::new("app.open", "Open", "apps")).unwrap();
        let mut console = Console::new();
        console.set_capture(true);
        console.info("shell", "password=secret123");
        let report = console.export(&intel);
        assert!(report.contains("app.open"));
        assert!(report.contains("Diagnostics"));
        assert!(!report.contains("secret123"));
        assert!(report.contains("[redacted]"));
    }

    #[test]
    fn messages_are_redacted_on_the_way_in() {
        let mut console = Console::new();
        console.set_capture(true);
        console.error("terminal", "token=abcd1234");
        assert!(!console.lines()[0].message.contains("abcd1234"));
        assert!(console.status().contains("1 error"));
    }
}
