//! Tasky: the task manager, kept on this computer.
//!
//! The model follows the Tasky web app: tasks with notes, a due day, a list, a
//! priority, subtasks, a repeat rule and a star; user lists; and the smart
//! views Inbox, Today, Upcoming, Starred and Completed. Everything is saved in
//! one file, `tasky.json`, next to the other Aether settings. Nothing is sent
//! anywhere: there is no account and no sync in this build.

use chrono::{Datelike, Duration, Months, NaiveDate};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    Day,
    Week,
    Month,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeat {
    pub every: u32,
    pub unit: Unit,
}

impl Repeat {
    pub fn label(&self) -> String {
        let name = match self.unit {
            Unit::Day => "day",
            Unit::Week => "week",
            Unit::Month => "month",
        };
        if self.every == 1 {
            format!("Every {name}")
        } else {
            format!("Every {} {name}s", self.every)
        }
    }

    /// The day after `from` that this rule asks for.
    pub fn next_after(&self, from: NaiveDate) -> NaiveDate {
        let n = self.every.max(1);
        match self.unit {
            Unit::Day => from + Duration::days(n as i64),
            Unit::Week => from + Duration::days(7 * n as i64),
            Unit::Month => from.checked_add_months(Months::new(n)).unwrap_or(from),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Subtask {
    pub id: String,
    pub title: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub starred: bool,
    /// A calendar day, `YYYY-MM-DD`.
    #[serde(default)]
    pub due: Option<String>,
    /// A list id; none means the Inbox.
    #[serde(default)]
    pub list: Option<String>,
    /// 0 none, 1 low, 2 medium, 3 high.
    #[serde(default)]
    pub priority: u8,
    #[serde(default)]
    pub subtasks: Vec<Subtask>,
    #[serde(default)]
    pub repeat: Option<Repeat>,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub completed: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TaskList {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Data {
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub lists: Vec<TaskList>,
    #[serde(default)]
    pub next_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum View {
    Inbox,
    Today,
    Upcoming,
    Starred,
    Completed,
    List(String),
    /// The local model builds a plan from the open tasks.
    AiPlanner,
    /// The local model turns meeting notes into a summary and action items.
    AiMeeting,
}

pub struct Tasky {
    pub data: Data,
    path: Option<PathBuf>,
    pub view: View,
    pub selected: Option<String>,
    pub draft: String,
    pub subtask_draft: String,
    pub list_draft: String,
    pub notice: Option<String>,
    pub scroll: f32,
    /// Text boxes in the detail pane, tied to the task they were loaded from.
    pub title_buf: String,
    pub notes_buf: String,
    pub buf_for: Option<String>,
}

pub fn parse_day(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

pub fn day_text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

/// A short, human label for a due day relative to `today`.
pub fn due_label(due: &str, today: NaiveDate) -> String {
    let Some(day) = parse_day(due) else { return due.to_string() };
    let diff = (day - today).num_days();
    match diff {
        0 => "Today".to_string(),
        1 => "Tomorrow".to_string(),
        -1 => "Yesterday".to_string(),
        d if d < -1 => format!("{} days ago", -d),
        d if d < 7 => day.format("%A").to_string(),
        _ => {
            if day.year() == today.year() {
                day.format("%-d %b").to_string()
            } else {
                day.format("%-d %b %Y").to_string()
            }
        }
    }
}

fn now_seconds() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl Tasky {
    pub fn new() -> Self {
        Tasky {
            data: Data::default(),
            path: None,
            view: View::Inbox,
            selected: None,
            draft: String::new(),
            subtask_draft: String::new(),
            list_draft: String::new(),
            notice: None,
            scroll: 0.0,
            title_buf: String::new(),
            notes_buf: String::new(),
            buf_for: None,
        }
    }

    /// Read `tasky.json` from `dir`. A missing file starts empty; a file that
    /// cannot be read is left untouched and reported, so it is never
    /// overwritten by an empty list.
    pub fn load(dir: Option<&Path>) -> Self {
        let mut tasky = Tasky::new();
        let Some(dir) = dir else { return tasky };
        let path = dir.join("tasky.json");
        match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Data>(&text) {
                Ok(data) => {
                    tasky.data = data;
                    tasky.path = Some(path);
                }
                Err(why) => {
                    tasky.notice = Some(format!("tasky.json could not be read ({why}). It was left as it is and changes are not saved."));
                }
            },
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => tasky.path = Some(path),
            Err(why) => tasky.notice = Some(format!("tasky.json could not be opened: {why}")),
        }
        tasky
    }

    pub fn save(&mut self) {
        let Some(path) = &self.path else { return };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let result = serde_json::to_string_pretty(&self.data)
            .map_err(|e| e.to_string())
            .and_then(|text| {
                let tmp = path.with_extension("json.tmp");
                std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
                std::fs::rename(&tmp, path).map_err(|e| e.to_string())
            });
        self.notice = result.err().map(|why| format!("Could not save tasks: {why}"));
    }

    fn fresh_id(&mut self, prefix: &str) -> String {
        self.data.next_id += 1;
        format!("{prefix}{}", self.data.next_id)
    }

    /// Add a task from the add bar. The current view decides where it lands:
    /// Today gets today's date, a list gets that list, Starred gets the star.
    pub fn add(&mut self, title: &str, today: NaiveDate) -> Option<String> {
        let title = title.trim();
        if title.is_empty() {
            return None;
        }
        let id = self.fresh_id("t");
        let mut task = Task {
            id: id.clone(),
            title: title.to_string(),
            notes: String::new(),
            done: false,
            starred: false,
            due: None,
            list: None,
            priority: 0,
            subtasks: Vec::new(),
            repeat: None,
            created: now_seconds(),
            completed: None,
        };
        match &self.view {
            View::Today => task.due = Some(day_text(today)),
            View::Upcoming => task.due = Some(day_text(today + Duration::days(1))),
            View::Starred => task.starred = true,
            View::List(list) => task.list = Some(list.clone()),
            View::Inbox | View::Completed | View::AiPlanner | View::AiMeeting => {}
        }
        self.data.tasks.push(task);
        self.save();
        Some(id)
    }

    pub fn task(&self, id: &str) -> Option<&Task> {
        self.data.tasks.iter().find(|t| t.id == id)
    }

    fn task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.data.tasks.iter_mut().find(|t| t.id == id)
    }

    /// Tick or untick a task. Ticking a repeating task also creates its next
    /// occurrence, dated by the rule from the task's own day (or today).
    pub fn toggle(&mut self, id: &str, today: NaiveDate) {
        let Some(task) = self.task_mut(id) else { return };
        task.done = !task.done;
        task.completed = if task.done { Some(now_seconds()) } else { None };
        let spawn = if task.done { task.repeat.map(|rule| (task.clone(), rule)) } else { None };
        if let Some((original, rule)) = spawn {
            let base = original.due.as_deref().and_then(parse_day).unwrap_or(today);
            let mut next_day = rule.next_after(base);
            while next_day <= today && original.due.is_some() {
                next_day = rule.next_after(next_day);
            }
            let new_id = self.fresh_id("t");
            let mut next = original;
            next.id = new_id;
            next.done = false;
            next.completed = None;
            next.created = now_seconds();
            next.due = Some(day_text(next_day));
            for sub in &mut next.subtasks {
                sub.done = false;
            }
            self.data.tasks.push(next);
        }
        self.save();
    }

    pub fn remove(&mut self, id: &str) {
        self.data.tasks.retain(|t| t.id != id);
        if self.selected.as_deref() == Some(id) {
            self.selected = None;
        }
        self.save();
    }

    pub fn toggle_star(&mut self, id: &str) {
        if let Some(task) = self.task_mut(id) {
            task.starred = !task.starred;
        }
        self.save();
    }

    pub fn set_due(&mut self, id: &str, due: Option<NaiveDate>) {
        if let Some(task) = self.task_mut(id) {
            task.due = due.map(day_text);
        }
        self.save();
    }

    pub fn cycle_priority(&mut self, id: &str) {
        if let Some(task) = self.task_mut(id) {
            task.priority = (task.priority + 1) % 4;
        }
        self.save();
    }

    pub fn set_repeat(&mut self, id: &str, repeat: Option<Repeat>) {
        if let Some(task) = self.task_mut(id) {
            task.repeat = repeat;
        }
        self.save();
    }

    pub fn set_title(&mut self, id: &str, title: &str) {
        let title = title.trim();
        if title.is_empty() {
            return;
        }
        if let Some(task) = self.task_mut(id) {
            task.title = title.to_string();
        }
        self.save();
    }

    pub fn set_notes(&mut self, id: &str, notes: &str) {
        if let Some(task) = self.task_mut(id) {
            if task.notes != notes {
                task.notes = notes.to_string();
                self.save();
            }
        }
    }

    pub fn add_subtask(&mut self, id: &str, title: &str) {
        let title = title.trim().to_string();
        if title.is_empty() {
            return;
        }
        let sub_id = self.fresh_id("s");
        if let Some(task) = self.task_mut(id) {
            task.subtasks.push(Subtask { id: sub_id, title, done: false });
        }
        self.save();
    }

    pub fn toggle_subtask(&mut self, id: &str, sub: &str) {
        if let Some(task) = self.task_mut(id) {
            if let Some(item) = task.subtasks.iter_mut().find(|s| s.id == sub) {
                item.done = !item.done;
            }
        }
        self.save();
    }

    pub fn remove_subtask(&mut self, id: &str, sub: &str) {
        if let Some(task) = self.task_mut(id) {
            task.subtasks.retain(|s| s.id != sub);
        }
        self.save();
    }

    pub fn add_list(&mut self, name: &str) -> Option<String> {
        let name = name.trim();
        if name.is_empty() || self.data.lists.iter().any(|l| l.name.eq_ignore_ascii_case(name)) {
            return None;
        }
        let id = self.fresh_id("l");
        self.data.lists.push(TaskList { id: id.clone(), name: name.to_string() });
        self.save();
        Some(id)
    }

    /// Delete a list. Its tasks are kept and move to the Inbox.
    pub fn remove_list(&mut self, id: &str) {
        self.data.lists.retain(|l| l.id != id);
        for task in &mut self.data.tasks {
            if task.list.as_deref() == Some(id) {
                task.list = None;
            }
        }
        if self.view == View::List(id.to_string()) {
            self.view = View::Inbox;
        }
        self.save();
    }

    /// Remove every completed task.
    pub fn clear_completed(&mut self) {
        self.data.tasks.retain(|t| !t.done);
        if let Some(id) = &self.selected {
            if self.task(id).is_none() {
                self.selected = None;
            }
        }
        self.save();
    }

    fn in_view(&self, task: &Task, view: &View, today: NaiveDate) -> bool {
        if *view == View::Completed {
            return task.done;
        }
        if task.done {
            return false;
        }
        let due = task.due.as_deref().and_then(parse_day);
        match view {
            View::Inbox => task.list.is_none(),
            View::Today => due.is_some_and(|d| d <= today),
            View::Upcoming => due.is_some_and(|d| d > today),
            View::Starred => task.starred,
            View::List(id) => task.list.as_deref() == Some(id.as_str()),
            View::Completed => unreachable!(),
            View::AiPlanner | View::AiMeeting => false,
        }
    }

    /// Ids of the tasks a view shows, in display order: dated tasks first by
    /// day, then higher priority, then oldest first. Completed shows the most
    /// recently finished first.
    pub fn visible(&self, view: &View, today: NaiveDate) -> Vec<String> {
        let mut tasks: Vec<&Task> = self.data.tasks.iter().filter(|t| self.in_view(t, view, today)).collect();
        if *view == View::Completed {
            tasks.sort_by_key(|t| std::cmp::Reverse(t.completed.unwrap_or(0)));
        } else {
            tasks.sort_by(|a, b| {
                let da = a.due.as_deref().and_then(parse_day);
                let db = b.due.as_deref().and_then(parse_day);
                match (da, db) {
                    (Some(x), Some(y)) if x != y => x.cmp(&y),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    _ => b.priority.cmp(&a.priority).then(a.created.cmp(&b.created)),
                }
            });
        }
        tasks.into_iter().map(|t| t.id.clone()).collect()
    }

    pub fn count(&self, view: &View, today: NaiveDate) -> usize {
        self.data.tasks.iter().filter(|t| self.in_view(t, view, today)).count()
    }

    pub fn view_title(&self, view: &View) -> String {
        match view {
            View::Inbox => "Inbox".into(),
            View::Today => "Today".into(),
            View::Upcoming => "Upcoming".into(),
            View::Starred => "Starred".into(),
            View::Completed => "Completed".into(),
            View::List(id) => self.data.lists.iter().find(|l| &l.id == id).map(|l| l.name.clone()).unwrap_or_else(|| "List".into()),
            View::AiPlanner => "AI Planner".into(),
            View::AiMeeting => "AI Meeting Summary".into(),
        }
    }
}

const PLANNER_SYSTEM: &str = "You are the planning part of Tasky, a task manager on AetherOS. You plan real work from a list of real tasks. Use plain text with short lines. Never invent tasks that are not in the list.";
const MEETING_SYSTEM: &str = "You are the meeting summariser inside Tasky on AetherOS. You use only facts from the notes you are given and answer in plain text.";

fn priority_word(priority: u8) -> &'static str {
    match priority {
        1 => "low",
        2 => "medium",
        3 => "high",
        _ => "none",
    }
}

/// Prompt for the AI Planner: today's date and every open task, with the list,
/// due day, priority and star. Closed tasks are left out so the plan is about
/// work that is still to do.
pub fn planner_prompt(tasky: &Tasky, today: NaiveDate) -> String {
    let mut lines = vec![format!(
        "Today is {} ({}).",
        day_text(today),
        today.format("%A")
    )];
    let mut open: Vec<&Task> = tasky.data.tasks.iter().filter(|task| !task.done).collect();
    open.sort_by_key(|task| (task.due.clone().unwrap_or_else(|| "9999-99-99".into()), std::cmp::Reverse(task.priority)));
    if open.is_empty() {
        lines.push("There are no open tasks.".into());
    } else {
        lines.push("Open tasks (title | list | due | priority | starred):".into());
        for task in open.iter().take(40) {
            let list = task
                .list
                .as_ref()
                .and_then(|id| tasky.data.lists.iter().find(|l| &l.id == id))
                .map(|l| l.name.clone())
                .unwrap_or_else(|| "Inbox".into());
            lines.push(format!(
                "- {} | {} | {} | {} | {}",
                task.title.replace('\n', " "),
                list,
                task.due.clone().unwrap_or_else(|| "none".into()),
                priority_word(task.priority),
                if task.starred { "yes" } else { "no" }
            ));
        }
    }
    format!(
        "{}\n\nBuild a realistic plan for today. Put the two or three most important tasks first, then give a short ordered schedule with rough time blocks, then name what to defer. Keep it under 220 words.",
        lines.join("\n")
    )
}

/// Prompt for the Meeting Summary: the notes go in whole, untouched.
pub fn meeting_prompt(notes: &str) -> String {
    format!(
        "Read the meeting notes between the markers and answer with exactly these four headings:\nSummary: two to four sentences.\nDecisions: bullet points, or \"None recorded\".\nAction items: bullet points, each starting with \"- [ ] \" and naming an owner or due date only if the notes give one.\nFollow-ups: bullet points, or \"None\".\n\n--- BEGIN NOTES ---\n{}\n--- END NOTES ---",
        notes.trim()
    )
}

fn heading_key(line: &str) -> String {
    line.trim()
        .trim_start_matches(['#', '*', ' '])
        .trim_end_matches(['*', ':', ' '])
        .trim()
        .to_ascii_lowercase()
}

fn is_bullet(line: &str) -> bool {
    let text = line.trim_start();
    if text.starts_with('-') || text.starts_with('*') || text.starts_with('•') {
        return true;
    }
    let digits: String = text.chars().take_while(|c| c.is_ascii_digit()).collect();
    !digits.is_empty() && matches!(text[digits.len()..].chars().next(), Some('.') | Some(')'))
}

fn clean_item(line: &str) -> Option<String> {
    let mut text = line.trim();
    if !is_bullet(text) {
        return None;
    }
    // Drop one bullet marker, then an optional checkbox or number.
    text = text.trim_start_matches(['-', '*', '•']).trim_start();
    let digits: String = text.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let rest = &text[digits.len()..];
        if let Some(after) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            text = after.trim_start();
        }
    }
    for box_mark in ["[ ]", "[x]", "[X]"] {
        if let Some(rest) = text.strip_prefix(box_mark) {
            text = rest.trim_start();
        }
    }
    text = text.trim_start_matches(['-', '*', '•']).trim();
    let text = text.replace("**", "");
    let text = text.trim().trim_matches('"').trim();
    if text.len() < 3 || text.eq_ignore_ascii_case("none") || text.to_ascii_lowercase().starts_with("none recorded") || text.to_ascii_lowercase().starts_with("none given") {
        return None;
    }
    Some(text.chars().take(120).collect())
}

/// Pull the action items out of a model answer. Bullets under the "Action
/// items" heading win; when the model leaves the heading out, checkbox lines
/// (`- [ ] ...`) anywhere in the answer are used. Duplicates are dropped.
/// Returns at most 15 items, each at most 120 characters.
pub fn parse_action_items(reply: &str) -> Vec<String> {
    let headings = ["summary", "decisions", "action items", "actions", "follow-ups", "follow ups", "followups", "notes"];
    let lines: Vec<&str> = reply.lines().collect();
    let has_heading = lines.iter().any(|line| heading_key(line) == "action items" || heading_key(line) == "actions");
    let mut out: Vec<String> = Vec::new();
    if has_heading {
        let mut inside = false;
        for line in &lines {
            let key = heading_key(line);
            if key == "action items" || key == "actions" {
                inside = true;
                continue;
            }
            if inside {
                if headings.contains(&key.as_str()) {
                    break;
                }
                if let Some(item) = clean_item(line) {
                    out.push(item);
                }
            }
        }
    } else {
        for line in &lines {
            if line.contains("[ ]") || line.trim_start().starts_with("- [x]") || line.trim_start().starts_with("- [X]") {
                if let Some(item) = clean_item(line) {
                    out.push(item);
                }
            }
        }
    }
    let mut unique: Vec<String> = Vec::new();
    for item in out {
        if !unique.iter().any(|existing| existing.eq_ignore_ascii_case(&item)) {
            unique.push(item);
        }
    }
    unique.truncate(15);
    unique
}

/// System prompt for the AI Planner job.
pub fn planner_system() -> &'static str {
    PLANNER_SYSTEM
}

/// System prompt for the Meeting Summary job.
pub fn meeting_system() -> &'static str {
    MEETING_SYSTEM
}

#[cfg(test)]
mod ai_tests {
    use super::*;
    use chrono::NaiveDate;

    fn tasky_with_tasks() -> Tasky {
        let mut t = Tasky::new();
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let a = t.add("Pay the electricity bill", today).unwrap();
        let b = t.add("Write the release notes", today).unwrap();
        t.toggle(&b, today);
        t.set_due(&a, Some(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
        t.cycle_priority(&a);
        t
    }

    #[test]
    fn planner_prompt_lists_open_tasks_only() {
        let t = tasky_with_tasks();
        let prompt = planner_prompt(&t, NaiveDate::from_ymd_opt(2026, 12, 21).unwrap());
        assert!(prompt.contains("Today is 2026-12-21 (Monday)"));
        assert!(prompt.contains("Pay the electricity bill | Inbox | 2026-12-22 | low | no"), "{prompt}");
        assert!(!prompt.contains("Write the release notes"), "closed tasks must not be planned");
    }

    #[test]
    fn action_items_are_read_under_their_heading() {
        let reply = "Summary: The team agreed on the launch date.\nDecisions:\n- Launch on 12 January\nAction items:\n- [ ] **Maya** sends the press kit by Friday\n* [ ] Sam books the venue\n2. [ ] Update the pricing page\n- [ ] Maya sends the press kit by Friday\nFollow-ups:\n- Confirm the caterer";
        let items = parse_action_items(reply);
        assert_eq!(items, vec!["Maya sends the press kit by Friday".to_string(), "Sam books the venue".to_string(), "Update the pricing page".to_string()]);
    }

    #[test]
    fn checkbox_lines_work_without_a_heading_and_junk_is_skipped() {
        let reply = "Here is what I found:\n- [ ] Send the invoice\n- [ ] Send the invoice\n- [x] Book the room\n- None\n-";
        assert_eq!(parse_action_items(reply), vec!["Send the invoice".to_string(), "Book the room".to_string()]);
        assert!(parse_action_items("No tasks here.").is_empty());
        let long = format!("Action items:\n- [ ] {}", "x".repeat(300));
        assert_eq!(parse_action_items(&long)[0].chars().count(), 120);
        let many: String = (1..=25).map(|n| format!("- [ ] Task number {n}\n")).collect();
        assert_eq!(parse_action_items(&many).len(), 15);
    }

    #[test]
    fn meeting_prompt_keeps_the_notes_between_markers() {
        let prompt = meeting_prompt("  We chose the violet theme.\nMaya sends the kit.  ");
        assert!(prompt.contains("--- BEGIN NOTES ---\nWe chose the violet theme.\nMaya sends the kit.\n--- END NOTES ---"));
        assert!(prompt.contains("Action items:"));
    }

    #[test]
    fn ai_views_are_titled_and_hold_no_tasks() {
        let mut t = tasky_with_tasks();
        let today = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        t.view = View::AiPlanner;
        assert_eq!(t.view_title(&View::AiPlanner), "AI Planner");
        assert_eq!(t.view_title(&View::AiMeeting), "AI Meeting Summary");
        assert!(t.visible(&View::AiPlanner, today).is_empty());
        assert_eq!(t.count(&View::AiMeeting, today), 0);
        let id = t.add("Added from a meeting", today).unwrap();
        assert_eq!(t.task(&id).unwrap().list, None, "tasks added from AI views land in the Inbox");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-tasky-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn adding_follows_the_current_view() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        assert!(t.add("   ", today).is_none());
        let inbox = t.add("Buy milk", today).unwrap();
        assert!(t.task(&inbox).unwrap().due.is_none());
        t.view = View::Today;
        let a = t.add("Call Sam", today).unwrap();
        assert_eq!(t.task(&a).unwrap().due.as_deref(), Some("2026-12-20"));
        t.view = View::Upcoming;
        let b = t.add("Dentist", today).unwrap();
        assert_eq!(t.task(&b).unwrap().due.as_deref(), Some("2026-12-21"));
        t.view = View::Starred;
        let c = t.add("Gift", today).unwrap();
        assert!(t.task(&c).unwrap().starred);
        let list = t.add_list("Work").unwrap();
        t.view = View::List(list.clone());
        let d = t.add("Report", today).unwrap();
        assert_eq!(t.task(&d).unwrap().list.as_deref(), Some(list.as_str()));
    }

    #[test]
    fn views_show_the_right_tasks_in_order() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        let late = t.add("Overdue", today).unwrap();
        t.set_due(&late, Some(day(2026, 12, 18)));
        let now = t.add("Now", today).unwrap();
        t.set_due(&now, Some(today));
        let later = t.add("Later", today).unwrap();
        t.set_due(&later, Some(day(2026, 12, 25)));
        let none = t.add("Someday", today).unwrap();
        assert_eq!(t.visible(&View::Today, today), vec![late.clone(), now.clone()]);
        assert_eq!(t.visible(&View::Upcoming, today), vec![later.clone()]);
        assert_eq!(t.visible(&View::Inbox, today), vec![late.clone(), now.clone(), later.clone(), none.clone()]);
        t.toggle_star(&none);
        assert_eq!(t.visible(&View::Starred, today), vec![none.clone()]);
        t.toggle(&now, today);
        assert_eq!(t.visible(&View::Completed, today), vec![now.clone()]);
        assert!(!t.visible(&View::Today, today).contains(&now));
        assert_eq!(t.count(&View::Inbox, today), 3);
    }

    #[test]
    fn priority_orders_undated_tasks() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        let a = t.add("A", today).unwrap();
        let b = t.add("B", today).unwrap();
        t.cycle_priority(&b);
        t.cycle_priority(&b);
        t.cycle_priority(&b);
        assert_eq!(t.task(&b).unwrap().priority, 3);
        assert_eq!(t.visible(&View::Inbox, today), vec![b.clone(), a]);
        t.cycle_priority(&b);
        assert_eq!(t.task(&b).unwrap().priority, 0);
    }

    #[test]
    fn ticking_a_repeating_task_makes_the_next_one() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        let id = t.add("Water plants", today).unwrap();
        t.set_due(&id, Some(today));
        t.set_repeat(&id, Some(Repeat { every: 1, unit: Unit::Week }));
        t.add_subtask(&id, "Kitchen");
        t.toggle_subtask(&id, &t.task(&id).unwrap().subtasks[0].id.clone());
        t.toggle(&id, today);
        assert_eq!(t.data.tasks.len(), 2);
        let next = &t.data.tasks[1];
        assert!(!next.done);
        assert_eq!(next.due.as_deref(), Some("2026-12-27"));
        assert!(!next.subtasks[0].done, "the next occurrence starts with fresh subtasks");
        assert!(t.task(&id).unwrap().done);
        // Unticking does not create another one.
        t.toggle(&id, today);
        assert_eq!(t.data.tasks.len(), 2);
    }

    #[test]
    fn a_late_repeating_task_skips_to_a_future_day() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        let id = t.add("Pay rent", today).unwrap();
        t.set_due(&id, Some(day(2026, 10, 31)));
        t.set_repeat(&id, Some(Repeat { every: 1, unit: Unit::Month }));
        t.toggle(&id, today);
        let next = t.data.tasks[1].due.clone().unwrap();
        assert!(parse_day(&next).unwrap() > today, "{next}");
    }

    #[test]
    fn repeat_rules_have_plain_labels_and_dates() {
        assert_eq!(Repeat { every: 1, unit: Unit::Day }.label(), "Every day");
        assert_eq!(Repeat { every: 2, unit: Unit::Week }.label(), "Every 2 weeks");
        assert_eq!(Repeat { every: 1, unit: Unit::Month }.next_after(day(2026, 1, 31)), day(2026, 2, 28));
    }

    #[test]
    fn deleting_a_list_keeps_its_tasks() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        let list = t.add_list("Home").unwrap();
        assert!(t.add_list("home").is_none(), "names are unique, ignoring case");
        t.view = View::List(list.clone());
        let id = t.add("Fix tap", today).unwrap();
        t.remove_list(&list);
        assert_eq!(t.view, View::Inbox);
        assert!(t.task(&id).unwrap().list.is_none());
        assert_eq!(t.visible(&View::Inbox, today), vec![id]);
    }

    #[test]
    fn subtasks_and_notes_change_the_task() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        let id = t.add("Trip", today).unwrap();
        t.add_subtask(&id, "  Book hotel ");
        t.add_subtask(&id, "");
        assert_eq!(t.task(&id).unwrap().subtasks.len(), 1);
        assert_eq!(t.task(&id).unwrap().subtasks[0].title, "Book hotel");
        let sub = t.task(&id).unwrap().subtasks[0].id.clone();
        t.toggle_subtask(&id, &sub);
        assert!(t.task(&id).unwrap().subtasks[0].done);
        t.set_notes(&id, "Passport!");
        assert_eq!(t.task(&id).unwrap().notes, "Passport!");
        t.set_title(&id, "   ");
        assert_eq!(t.task(&id).unwrap().title, "Trip", "an empty title is ignored");
        t.remove_subtask(&id, &sub);
        assert!(t.task(&id).unwrap().subtasks.is_empty());
    }

    #[test]
    fn tasks_survive_a_restart() {
        let dir = temp_dir("save");
        let today = day(2026, 12, 20);
        let mut a = Tasky::load(Some(&dir));
        let list = a.add_list("Work").unwrap();
        a.view = View::List(list.clone());
        let id = a.add("Ship it", today).unwrap();
        a.set_due(&id, Some(today));
        a.add_subtask(&id, "Test");
        let b = Tasky::load(Some(&dir));
        assert_eq!(b.data.tasks.len(), 1);
        assert_eq!(b.data.tasks[0].title, "Ship it");
        assert_eq!(b.data.tasks[0].subtasks.len(), 1);
        assert_eq!(b.data.lists[0].name, "Work");
        // New ids do not collide with saved ones.
        let mut b = b;
        let second = b.add("Next", today).unwrap();
        assert_ne!(second, id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_file_is_not_overwritten() {
        let dir = temp_dir("broken");
        std::fs::write(dir.join("tasky.json"), "{ this is not json").unwrap();
        let mut t = Tasky::load(Some(&dir));
        assert!(t.notice.is_some());
        t.add("Anything", day(2026, 12, 20));
        assert_eq!(std::fs::read_to_string(dir.join("tasky.json")).unwrap(), "{ this is not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn due_dates_read_naturally() {
        let today = day(2026, 12, 20);
        assert_eq!(due_label("2026-12-20", today), "Today");
        assert_eq!(due_label("2026-12-21", today), "Tomorrow");
        assert_eq!(due_label("2026-12-19", today), "Yesterday");
        assert_eq!(due_label("2026-12-10", today), "10 days ago");
        assert_eq!(due_label("2026-12-23", today), "Wednesday");
        assert_eq!(due_label("2027-01-15", today), "15 Jan 2027");
        assert_eq!(due_label("2026-12-30", today), "30 Dec");
    }

    #[test]
    fn clearing_completed_removes_only_finished_tasks() {
        let today = day(2026, 12, 20);
        let mut t = Tasky::new();
        let a = t.add("Done", today).unwrap();
        let b = t.add("Open", today).unwrap();
        t.toggle(&a, today);
        t.clear_completed();
        assert!(t.task(&a).is_none());
        assert!(t.task(&b).is_some());
    }
}
