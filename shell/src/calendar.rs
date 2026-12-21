//! Calendar events: one store shared by the Calendar window, the desktop
//! calendar widget and the clock panel. Events live in `calendar.json` next to
//! the shell settings, are saved atomically, and reminders become ordinary
//! desktop notifications through the shell.
//!
//! Dates are stored as `YYYY-MM-DD` and times as `HH:MM` so the file stays
//! readable and never depends on a timezone database.

use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub id: u64,
    pub title: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// `HH:MM`, or empty for an all-day event.
    #[serde(default)]
    pub time: String,
    /// `HH:MM`, or empty.
    #[serde(default)]
    pub end_time: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub notes: String,
    /// Minutes before the start (or before midnight for all-day events) to
    /// remind. 0 means no reminder.
    #[serde(default)]
    pub remind_min_before: u32,
    #[serde(default)]
    pub reminder_fired: bool,
}

impl Event {
    pub fn when_label(&self) -> String {
        if self.time.is_empty() {
            "All day".to_string()
        } else if self.end_time.is_empty() {
            self.time.clone()
        } else {
            format!("{} - {}", self.time, self.end_time)
        }
    }
    pub fn start_minutes(&self) -> u32 {
        parse_time(&self.time).unwrap_or(0)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    next_id: u64,
    #[serde(default)]
    events: Vec<Event>,
}

#[derive(Clone, Debug, Default)]
pub struct Calendar {
    events: Vec<Event>,
    next_id: u64,
    path: Option<PathBuf>,
    /// Last save or load problem, shown in the Calendar window.
    pub notice: Option<String>,
    pub saved_at: Option<String>,
}

pub fn parse_date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

/// Minutes since midnight for `HH:MM` (also accepts `H:MM`).
pub fn parse_time(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let (h, m) = text.split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some(h * 60 + m)
}

/// Normalise `9:5` or `09:05` to `09:05`. Empty stays empty.
pub fn clean_time(text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some(String::new());
    }
    parse_time(text).map(|m| format!("{:02}:{:02}", m / 60, m % 60))
}

impl Calendar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load `calendar.json` from `dir`, or start empty when there is none.
    /// A damaged file is reported and kept untouched on disk until the
    /// person changes something, so events are never silently overwritten.
    pub fn load(dir: Option<&Path>) -> Self {
        let Some(path) = dir.map(|d| d.join("calendar.json")) else { return Self::new() };
        let mut calendar = Self::new();
        calendar.path = Some(path.clone());
        let Ok(text) = std::fs::read_to_string(&path) else { return calendar };
        match serde_json::from_str::<Store>(&text) {
            Ok(store) => {
                calendar.events = store.events;
                calendar.next_id = store.next_id.max(calendar.events.iter().map(|e| e.id + 1).max().unwrap_or(1));
            }
            Err(error) => calendar.notice = Some(format!("calendar.json could not be read ({error}); it was left untouched.")),
        }
        calendar
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn save(&mut self) -> bool {
        let Some(path) = self.path.clone() else { return true };
        let store = Store { next_id: self.next_id, events: self.events.clone() };
        let text = match serde_json::to_string_pretty(&store) {
            Ok(text) => text,
            Err(error) => {
                self.notice = Some(format!("Events could not be saved: {error}"));
                return false;
            }
        };
        if let Some(parent) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                self.notice = Some(format!("Events could not be saved: {error}"));
                return false;
            }
        }
        let temp = path.with_extension("json.tmp");
        let written = std::fs::write(&temp, text).and_then(|()| std::fs::rename(&temp, &path));
        match written {
            Ok(()) => {
                self.notice = None;
                self.saved_at = Some(Local::now().format("%H:%M").to_string());
                true
            }
            Err(error) => {
                let _ = std::fs::remove_file(&temp);
                self.notice = Some(format!("Events could not be saved: {error}"));
                false
            }
        }
    }

    pub fn add(&mut self, title: &str, date: &str, time: &str) -> Option<u64> {
        let title = title.trim();
        if title.is_empty() || parse_date(date).is_none() {
            return None;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.events.push(Event {
            id,
            title: title.chars().take(120).collect(),
            date: date.trim().to_string(),
            time: clean_time(time).unwrap_or_default(),
            end_time: String::new(),
            location: String::new(),
            notes: String::new(),
            remind_min_before: 0,
            reminder_fired: false,
        });
        self.save();
        Some(id)
    }

    /// Replace the editable fields of one event. Returns false when the event
    /// is gone or its date or start time is not valid.
    pub fn update(&mut self, id: u64, edited: Event) -> bool {
        let title = edited.title.trim();
        if title.is_empty() || parse_date(&edited.date).is_none() {
            return false;
        }
        let Some(time) = clean_time(&edited.time) else { return false };
        let Some(end_time) = clean_time(&edited.end_time) else { return false };
        let Some(event) = self.events.iter_mut().find(|e| e.id == id) else { return false };
        let schedule_changed = event.date != edited.date.trim() || event.time != time || event.remind_min_before != edited.remind_min_before;
        event.title = title.chars().take(120).collect();
        event.date = edited.date.trim().to_string();
        event.time = time;
        event.end_time = end_time;
        event.location = edited.location.trim().chars().take(120).collect();
        event.notes = edited.notes.chars().take(4000).collect();
        event.remind_min_before = edited.remind_min_before.min(24 * 60);
        if schedule_changed {
            event.reminder_fired = false;
        }
        self.save();
        true
    }

    pub fn delete(&mut self, id: u64) -> bool {
        let before = self.events.len();
        self.events.retain(|e| e.id != id);
        if self.events.len() != before {
            self.save();
            true
        } else {
            false
        }
    }

    /// Events on one day, all-day events first and then by start time.
    pub fn for_day(&self, date: &str) -> Vec<Event> {
        let mut out: Vec<Event> = self.events.iter().filter(|e| e.date == date).cloned().collect();
        out.sort_by(|a, b| (a.start_minutes(), a.title.to_lowercase()).cmp(&(b.start_minutes(), b.title.to_lowercase())));
        out
    }

    pub fn has_events(&self, date: &str) -> bool {
        self.events.iter().any(|e| e.date == date)
    }

    /// The next events starting from `date` (inclusive), soonest first.
    pub fn upcoming(&self, date: &str, limit: usize) -> Vec<Event> {
        let mut out: Vec<Event> = self.events.iter().filter(|e| e.date.as_str() >= date).cloned().collect();
        out.sort_by(|a, b| (a.date.clone(), a.start_minutes()).cmp(&(b.date.clone(), b.start_minutes())));
        out.truncate(limit);
        out
    }

    /// Reminders that are due at `today`/`now_minutes`, each returned once.
    pub fn due_reminders(&self, today: &str, now_minutes: u32) -> Vec<Event> {
        self.events
            .iter()
            .filter(|e| {
                if e.remind_min_before == 0 || e.reminder_fired {
                    return false;
                }
                match e.date.as_str().cmp(today) {
                    std::cmp::Ordering::Less => true,
                    std::cmp::Ordering::Equal => now_minutes >= e.start_minutes().saturating_sub(e.remind_min_before),
                    std::cmp::Ordering::Greater => false,
                }
            })
            .cloned()
            .collect()
    }

    pub fn mark_fired(&mut self, id: u64) {
        if let Some(event) = self.events.iter_mut().find(|e| e.id == id) {
            event.reminder_fired = true;
            self.save();
        }
    }

    /// Events waiting to become notifications, with the reminder text.
    pub fn take_due(&mut self, today: &str, now_minutes: u32) -> Vec<(String, String)> {
        let due = self.due_reminders(today, now_minutes);
        let mut out = Vec::new();
        for event in due {
            self.mark_fired(event.id);
            let when = if event.date == today {
                if event.time.is_empty() { "Today".to_string() } else { format!("Today at {}", event.time) }
            } else {
                format!("{} (overdue reminder)", event.date)
            };
            let body = if event.location.is_empty() { when } else { format!("{when} · {}", event.location) };
            out.push((event.title.clone(), body));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-calendar-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn events_can_be_added_edited_and_deleted() {
        let dir = temp("crud");
        let mut calendar = Calendar::load(Some(&dir));
        let id = calendar.add("Design review", "2026-12-21", "14:30").unwrap();
        assert_eq!(calendar.for_day("2026-12-21").len(), 1);
        let mut edited = calendar.events()[0].clone();
        edited.title = "Design review with the team".into();
        edited.end_time = "15:15".into();
        edited.remind_min_before = 15;
        assert!(calendar.update(id, edited));
        let saved = calendar.for_day("2026-12-21");
        assert_eq!(saved[0].title, "Design review with the team");
        assert_eq!(saved[0].when_label(), "14:30 - 15:15");
        assert_eq!(saved[0].remind_min_before, 15);
        assert!(calendar.delete(id));
        assert!(calendar.for_day("2026-12-21").is_empty());
    }

    #[test]
    fn bad_input_is_refused_without_changing_events() {
        let mut calendar = Calendar::new();
        assert!(calendar.add("   ", "2026-12-21", "10:00").is_none());
        assert!(calendar.add("Bad date", "21-12-2026", "10:00").is_none());
        let id = calendar.add("Valid", "2026-12-21", "9:5").unwrap();
        assert_eq!(calendar.events()[0].time, "09:05");
        let mut bad = calendar.events()[0].clone();
        bad.time = "25:99".into();
        assert!(!calendar.update(id, bad));
        assert_eq!(calendar.events()[0].time, "09:05");
    }

    #[test]
    fn events_survive_a_restart() {
        let dir = temp("persist");
        {
            let mut calendar = Calendar::load(Some(&dir));
            calendar.add("Dentist", "2026-12-22", "09:00").unwrap();
            let id = calendar.add("Pay rent", "2026-12-28", "").unwrap();
            let mut all_day = calendar.events().iter().find(|e| e.id == id).unwrap().clone();
            all_day.notes = "Bank transfer".into();
            all_day.remind_min_before = 60;
            assert!(calendar.update(id, all_day));
        }
        let again = Calendar::load(Some(&dir));
        assert_eq!(again.events().len(), 2);
        let rent = again.for_day("2026-12-28");
        assert_eq!(rent[0].notes, "Bank transfer");
        assert_eq!(rent[0].when_label(), "All day");
        assert!(again.has_events("2026-12-22"));
        assert!(!again.has_events("2026-12-23"));
    }

    #[test]
    fn reminders_fire_once_and_overdue_ones_are_caught_up() {
        let mut calendar = Calendar::new();
        let id = calendar.add("Standup", "2026-12-21", "10:00").unwrap();
        let mut event = calendar.events()[0].clone();
        event.remind_min_before = 15;
        assert!(calendar.update(id, event));
        assert!(calendar.due_reminders("2026-12-21", 9 * 60 + 40).is_empty());
        assert_eq!(calendar.due_reminders("2026-12-21", 9 * 60 + 45).len(), 1);
        let due = calendar.take_due("2026-12-21", 9 * 60 + 46);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].0, "Standup");
        assert_eq!(due[0].1, "Today at 10:00");
        assert!(calendar.due_reminders("2026-12-21", 10 * 60 + 30).is_empty());
        // A reminder missed yesterday still fires once when the day rolls over.
        let late = calendar.add("Send report", "2026-12-20", "17:00").unwrap();
        let mut event = calendar.events().iter().find(|e| e.id == late).unwrap().clone();
        event.remind_min_before = 10;
        assert!(calendar.update(late, event));
        let due = calendar.take_due("2026-12-21", 8 * 60);
        assert_eq!(due.len(), 1);
        assert!(due[0].1.contains("overdue"));
    }

    #[test]
    fn broken_file_is_reported_and_not_overwritten_on_load() {
        let dir = temp("broken");
        std::fs::write(dir.join("calendar.json"), "{ not json").unwrap();
        let calendar = Calendar::load(Some(&dir));
        assert!(calendar.events().is_empty());
        assert!(calendar.notice.as_deref().unwrap_or("").contains("left untouched"));
        assert_eq!(std::fs::read_to_string(dir.join("calendar.json")).unwrap(), "{ not json");
    }

    #[test]
    fn times_and_dates_are_validated() {
        assert_eq!(parse_time("09:05"), Some(9 * 60 + 5));
        assert_eq!(parse_time("9:5"), Some(9 * 60 + 5));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("noon"), None);
        assert_eq!(clean_time("").as_deref(), Some(""));
        assert!(parse_date("2026-02-29").is_none());
        assert!(parse_date("2028-02-29").is_some());
    }
}
