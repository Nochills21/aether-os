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

#[derive(Clone, Debug)]
pub struct Console {
    lines: VecDeque<LogLine>,
    pub query: String,
    pub level: Option<Level>,
    pub target: String,
    pub notice: Option<String>,
    dropped: u64,
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

impl Console {
    pub fn new() -> Self {
        Self { lines: VecDeque::new(), query: String::new(), level: None, target: String::new(), notice: None, dropped: 0 }
    }

    pub fn log(&mut self, level: Level, target: &str, message: &str) {
        self.lines.push_front(LogLine { at_ms: now_ms(), level, target: target.into(), message: redact(message) });
        while self.lines.len() > 600 {
            self.lines.pop_back();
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
            ("Log".into(), format!("{} lines, {} dropped", self.lines.len(), self.dropped)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intel::ActionSpec;

    #[test]
    fn secrets_never_survive_redaction() {
        let text = "password=hunter2\nauthorization: Bearer abc\ntoken: xyz\nkey ghp_4f9a2b7c1d8e3f6a0b5c9d2e7f1a8b3c4d6e\nplain line";
        let safe = redact(text);
        assert!(!safe.contains("hunter2"));
        assert!(!safe.contains("xyz"));
        assert!(!safe.contains("ghp_4f9a2b7c1d8e3f6a0b5c9d2e7f1a8b3c4d6e"));
        assert!(safe.contains("plain line"));
        assert!(safe.contains("[redacted]"));
    }

    #[test]
    fn logs_filter_by_level_target_and_text() {
        let mut console = Console::new();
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
        console.error("terminal", "token=abcd1234");
        assert!(!console.lines()[0].message.contains("abcd1234"));
        assert!(console.status().contains("1 error"));
    }
}
