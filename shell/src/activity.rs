//! Activity timeline (Mission 33).
//!
//! The shell records what it actually did: windows opened, files opened,
//! desktops switched to and commands run. Recording can be stopped and the
//! history cleared; nothing is sent anywhere and the file is local.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const ACTIVITY_LIMIT: usize = 400;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    App,
    File,
    Workspace,
    Search,
    Command,
    Session,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::App, Kind::File, Kind::Workspace, Kind::Search, Kind::Command, Kind::Session];
    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "Application",
            Kind::File => "File",
            Kind::Workspace => "Workspace",
            Kind::Search => "Search",
            Kind::Command => "Command",
            Kind::Session => "Session",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Kind::App => "app",
            Kind::File => "file",
            Kind::Workspace => "workspace",
            Kind::Search => "search",
            Kind::Command => "command",
            Kind::Session => "session",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Kind::ALL.into_iter().find(|kind| kind.key() == value.trim().to_ascii_lowercase())
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Event {
    pub at: i64,
    pub kind: Kind,
    /// Stable target id, e.g. `app:files` or `/home/me/report.pdf`.
    pub id: String,
    pub label: String,
}

impl Event {
    pub fn age(&self, now: i64) -> String {
        let seconds = (now - self.at).max(0);
        match seconds {
            0..=59 => "now".into(),
            60..=3599 => format!("{} min", seconds / 60),
            3600..=86_399 => format!("{} h", seconds / 3600),
            86_400..=604_799 => format!("{} d", seconds / 86_400),
            _ => chrono::DateTime::from_timestamp(self.at, 0)
                .map(|at| at.format("%d %b %H:%M").to_string())
                .unwrap_or_else(|| "earlier".into()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timeline {
    pub events: Vec<Event>,
    /// Privacy control: a person can stop recording without clearing history.
    pub recording: bool,
    #[serde(skip)]
    pub notice: Option<String>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Timeline {
    pub fn new() -> Self {
        Self { events: Vec::new(), recording: true, notice: None }
    }

    pub fn record(&mut self, kind: Kind, id: &str, label: &str, at: i64) -> bool {
        if !self.recording {
            return false;
        }
        let label = label.trim();
        if label.is_empty() || id.trim().is_empty() {
            return false;
        }
        // Two identical events inside one minute describe one action.
        if let Some(first) = self.events.first() {
            if first.kind == kind && first.id == id && (at - first.at).abs() < 60 {
                return false;
            }
        }
        self.events.insert(0, Event { at, kind, id: id.to_string(), label: label.chars().take(160).collect() });
        if self.events.len() > ACTIVITY_LIMIT {
            self.events.truncate(ACTIVITY_LIMIT);
        }
        true
    }

    pub fn search(&self, query: &str) -> Vec<&Event> {
        let query = query.trim().to_ascii_lowercase();
        if query.is_empty() {
            return self.events.iter().collect();
        }
        self.events.iter().filter(|event| event.label.to_ascii_lowercase().contains(&query) || event.id.to_ascii_lowercase().contains(&query)).collect()
    }

    pub fn search_kind(&self, query: &str, kind: Kind) -> Vec<&Event> {
        self.search(query).into_iter().filter(|event| event.kind == kind).collect()
    }

    /// Most recent distinct targets for a kind, newest first.
    pub fn recent(&self, kind: Kind, limit: usize) -> Vec<&Event> {
        let mut out: Vec<&Event> = Vec::new();
        for event in self.events.iter().filter(|event| event.kind == kind) {
            if !out.iter().any(|seen| seen.id == event.id) {
                out.push(event);
            }
            if out.len() >= limit {
                break;
            }
        }
        out
    }

    pub fn clear(&mut self) {
        self.events.clear();
        self.notice = Some("Activity history cleared on this device.".into());
    }

    pub fn clear_kind(&mut self, kind: Kind) -> usize {
        let before = self.events.len();
        self.events.retain(|event| event.kind != kind);
        before - self.events.len()
    }

    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
    }

    pub fn render(&self) -> String {
        let body = serde_json::json!({
            "schema": 1,
            "recording": self.recording,
            "events": self.events,
        });
        serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".into())
    }

    pub fn parse(text: &str) -> Self {
        #[derive(Deserialize)]
        struct File {
            #[serde(default = "default_true")]
            recording: bool,
            #[serde(default)]
            events: Vec<Event>,
        }
        fn default_true() -> bool {
            true
        }
        match serde_json::from_str::<File>(text) {
            Ok(file) => Timeline { events: file.events.into_iter().take(ACTIVITY_LIMIT).collect(), recording: file.recording, notice: None },
            Err(_) => Timeline::new(),
        }
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Timeline::parse(&text),
            Err(_) => Timeline::new(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, self.render()).map_err(|error| error.to_string())?;
        std::fs::rename(&temp, path).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_rows_collapse() {
        let mut timeline = Timeline::new();
        assert!(timeline.record(Kind::App, "app:files", "Opened Files", 1_000));
        assert!(!timeline.record(Kind::App, "app:files", "Opened Files", 1_020));
        assert_eq!(timeline.events.len(), 1);
    }

    #[test]
    fn recording_can_pause_and_history_survives() {
        let mut timeline = Timeline::new();
        timeline.record(Kind::Search, "search:rust", "Searched for rust", 2_000);
        timeline.set_recording(false);
        timeline.record(Kind::Search, "search:shell", "Searched for shell", 2_010);
        assert_eq!(timeline.events.len(), 1);
        assert_eq!(timeline.search("rust").len(), 1);
    }

    #[test]
    fn state_round_trips() {
        let mut timeline = Timeline::new();
        timeline.record(Kind::Workspace, "desktop-2", "Switched to Desktop 2", 3_000);
        let back = Timeline::parse(&timeline.render());
        assert_eq!(back.events.len(), 1);
        assert!(back.recording);
    }
}
