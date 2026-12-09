//! Universal command palette and system-wide search (Missions 24 and 32).
//!
//! One ranked index feeds the palette, the terminal's `search` command and the
//! launcher. The index holds applications, settings pages, shell actions,
//! workspaces, recent files and terminal commands, so a person types one query
//! and gets every kind of result in one list.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Kind {
    App,
    Setting,
    Command,
    File,
    Workspace,
    Activity,
    Terminal,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::App, Kind::Setting, Kind::Command, Kind::File, Kind::Workspace, Kind::Activity, Kind::Terminal];
    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "Applications",
            Kind::Setting => "Settings",
            Kind::Command => "Actions",
            Kind::File => "Files",
            Kind::Workspace => "Workspaces",
            Kind::Activity => "Activity",
            Kind::Terminal => "Terminal",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Kind::App => "app",
            Kind::Setting => "setting",
            Kind::Command => "command",
            Kind::File => "file",
            Kind::Workspace => "workspace",
            Kind::Activity => "activity",
            Kind::Terminal => "terminal",
        }
    }
    /// Tie-break order: an action beats a document with the same score.
    fn weight(self) -> i32 {
        match self {
            Kind::Command => 60,
            Kind::App => 50,
            Kind::Workspace => 40,
            Kind::Setting => 30,
            Kind::Terminal => 25,
            Kind::Activity => 15,
            Kind::File => 10,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Stable id the shell maps back to an action, e.g. `app:settings`.
    pub id: String,
    pub title: String,
    pub detail: String,
    pub kind: Kind,
    pub keywords: Vec<String>,
}

impl Entry {
    pub fn new(id: &str, title: &str, detail: &str, kind: Kind) -> Self {
        Self { id: id.to_string(), title: title.to_string(), detail: detail.to_string(), kind, keywords: Vec::new() }
    }
    pub fn with_keywords(mut self, words: &[&str]) -> Self {
        self.keywords = words.iter().map(|word| word.to_string()).collect();
        self
    }
}

/// One typed query. History is bounded and de-duplicated, so the same search
/// twice moves up instead of filling the list.
#[derive(Clone, Debug)]
pub struct Palette {
    pub open: bool,
    pub anim: f32,
    pub query: String,
    pub cursor: usize,
    pub filter: Option<Kind>,
    pub entries: Vec<Entry>,
    pub recent: Vec<String>,
    pub history: Vec<String>,
    /// True for one frame after the palette opens, so the text field can take
    /// keyboard focus without stealing it from a window the user clicked.
    pub focus_requested: bool,
    pub notice: Option<String>,
}

pub const MAX_RESULTS: usize = 9;
pub const MAX_RECENT: usize = 10;
pub const MAX_HISTORY: usize = 24;

impl Default for Palette {
    fn default() -> Self {
        Self::new()
    }
}

impl Palette {
    pub fn new() -> Self {
        Self {
            open: false,
            anim: 0.0,
            query: String::new(),
            cursor: 0,
            filter: None,
            entries: Vec::new(),
            recent: Vec::new(),
            history: Vec::new(),
            focus_requested: false,
            notice: None,
        }
    }

    pub fn set_entries(&mut self, entries: Vec<Entry>) {
        self.entries = entries;
        self.entries.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.title.cmp(&b.title)));
        self.entries.dedup_by(|a, b| a.id == b.id);
    }

    pub fn show(&mut self) {
        self.open = true;
        self.query.clear();
        self.cursor = 0;
        self.filter = None;
        self.focus_requested = true;
        self.notice = None;
    }

    pub fn hide(&mut self) {
        self.open = false;
        self.focus_requested = false;
    }

    /// The palette fades out over five frames, and the caller keeps repainting
    /// until it reaches zero.
    pub fn tick(&mut self) {
        let target = if self.open { 1.0 } else { 0.0 };
        let step = if self.open { 0.22 } else { 0.25 };
        if self.anim < target {
            self.anim = (self.anim + step).min(1.0);
        } else if self.anim > target {
            self.anim = (self.anim - step).max(0.0);
        }
    }

    pub fn animating(&self) -> bool {
        (self.open && self.anim < 1.0) || (!self.open && self.anim > 0.0)
    }

    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_string();
        self.cursor = 0;
    }

    pub fn cycle_filter(&mut self, forward: bool) {
        let all: Vec<Option<Kind>> = std::iter::once(None).chain(Kind::ALL.into_iter().map(Some)).collect();
        let index = all.iter().position(|kind| *kind == self.filter).unwrap_or(0);
        let next = if forward {
            (index + 1) % all.len()
        } else {
            (index + all.len() - 1) % all.len()
        };
        self.filter = all[next];
        self.cursor = 0;
    }

    pub fn ranked(&self) -> Vec<(i32, &Entry)> {
        let query = self.query.trim().to_ascii_lowercase();
        let tokens: Vec<&str> = query.split_whitespace().collect();
        let mut scored: Vec<(i32, &Entry)> = self
            .entries
            .iter()
            .filter(|entry| self.filter.is_none_or(|kind| entry.kind == kind))
            .filter_map(|entry| score(entry, &tokens).map(|score| (score, entry)))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
        scored
    }

    pub fn results(&self) -> Vec<&Entry> {
        self.ranked().into_iter().take(MAX_RESULTS).map(|(_, entry)| entry).collect()
    }

    pub fn tops(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .recent
            .iter()
            .filter_map(|id| self.entries.iter().find(|entry| &entry.id == id))
            .map(|entry| (entry.title.clone(), entry.kind.label().to_string()))
            .collect();
        for entry in self.entries.iter().filter(|entry| entry.kind == Kind::Command) {
            if out.len() >= 5 {
                break;
            }
            if !out.iter().any(|(title, _)| title == &entry.title) {
                out.push((entry.title.clone(), entry.kind.label().to_string()));
            }
        }
        out.truncate(5);
        out
    }

    pub fn move_cursor(&mut self, delta: i32, len: usize) {
        if len == 0 {
            self.cursor = 0;
            return;
        }
        let next = self.cursor as i32 + delta;
        self.cursor = next.rem_euclid(len as i32) as usize;
    }

    /// Called when a result is used: the entry moves to the front of the recent
    /// list and the typed query enters the search history.
    pub fn commit(&mut self, id: &str) -> Option<Entry> {
        let entry = self.entries.iter().find(|entry| entry.id == id)?.clone();
        self.remember(id);
        let query = self.query.clone();
        if !query.trim().is_empty() {
            self.remember_query(&query);
        }
        self.hide();
        self.query.clear();
        self.cursor = 0;
        Some(entry)
    }

    pub fn remember(&mut self, id: &str) {
        self.recent.retain(|value| value != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(MAX_RECENT);
    }

    pub fn remember_query(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            return;
        }
        self.history.retain(|value| !value.eq_ignore_ascii_case(query));
        self.history.insert(0, query.to_string());
        self.history.truncate(MAX_HISTORY);
    }

    pub fn suggestions(&self) -> Vec<String> {
        let query = self.query.trim().to_ascii_lowercase();
        if query.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<String> = self
            .history
            .iter()
            .filter(|old| old.to_ascii_lowercase() != query && old.to_ascii_lowercase().contains(&query))
            .take(3)
            .cloned()
            .collect();
        for entry in self.results().into_iter().take(3) {
            if out.len() >= 3 {
                break;
            }
            if !out.iter().any(|value| value.eq_ignore_ascii_case(&entry.title)) {
                out.push(entry.title.clone());
            }
        }
        out
    }

    pub fn render_state(&self) -> String {
        let mut out = String::from("# AetherOS palette state: recent entries and search history.\n");
        for id in &self.recent {
            out.push_str(&format!("recent|{id}\n"));
        }
        for query in &self.history {
            out.push_str(&format!("query|{query}\n"));
        }
        out
    }

    pub fn parse_state(text: &str) -> Self {
        let mut palette = Palette::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(id) = line.strip_prefix("recent|") {
                if !id.trim().is_empty() {
                    palette.remember(id.trim());
                }
            } else if let Some(query) = line.strip_prefix("query|") {
                palette.remember_query(query);
            }
        }
        palette
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Palette::parse_state(&text),
            Err(_) => Palette::new(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, self.render_state()).map_err(|error| error.to_string())?;
        std::fs::rename(&temp, path).map_err(|error| error.to_string())
    }
}

fn score(entry: &Entry, tokens: &[&str]) -> Option<i32> {
    if tokens.is_empty() {
        return Some(entry.kind.weight());
    }
    let title = entry.title.to_ascii_lowercase();
    let detail = entry.detail.to_ascii_lowercase();
    let keywords: Vec<String> = entry.keywords.iter().map(|word| word.to_ascii_lowercase()).collect();
    let initials: String = title
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .collect();
    let mut total = entry.kind.weight();
    for token in tokens {
        if !title.contains(token) && !detail.contains(token) && !keywords.iter().any(|word| word.contains(token)) && !initials.contains(token) {
            return None;
        }
        if title == *token {
            total += 1000;
        } else if title.starts_with(token) {
            total += 620;
        } else if title.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(token)) {
            total += 470;
        } else if title.contains(token) {
            total += 340;
        } else if initials.starts_with(token) {
            total += 260;
        } else if keywords.iter().any(|word| word.starts_with(token)) {
            total += 220;
        } else if detail.contains(token) {
            total += 140;
        } else {
            total += 60;
        }
    }
    // A shorter title is a closer match when two entries score the same.
    total -= (title.chars().count() as i32 / 8).min(20);
    Some(total)
}

/// Bound the file index: a palette must open in one frame, so the walk stops at
/// a fixed depth and count and skips build output, VCS data and hidden entries.
pub fn index_files(roots: &[PathBuf], max_depth: usize, max_entries: usize) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for root in roots {
        walk(root, root, 0, max_depth, max_entries, &mut out);
        if out.len() >= max_entries {
            break;
        }
    }
    out
}

fn walk(root: &Path, dir: &Path, depth: usize, max_depth: usize, max_entries: usize, out: &mut Vec<Entry>) {
    if depth > max_depth || out.len() >= max_entries {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if out.len() >= max_entries {
            return;
        }
        let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
        if name.starts_with('.') || matches!(name.as_str(), "target" | "node_modules" | "build" | "dist" | "__pycache__") {
            continue;
        }
        if path.is_dir() {
            walk(root, &path, depth + 1, max_depth, max_entries, out);
        } else {
            let title = name.clone();
            let relative = path.strip_prefix(root).unwrap_or(&path).display().to_string();
            let detail = if relative.is_empty() { path.display().to_string() } else { relative };
            let mut entry = Entry::new(&format!("file:{}", path.display()), &title, &detail, Kind::File);
            entry.keywords.push(name.to_ascii_lowercase());
            out.push(entry);
        }
    }
}

/// A palette entry for a recently used path that may no longer exist. The shell
/// shows it as unavailable instead of opening a broken file.
pub fn file_entry(path: &str) -> Entry {
    let name = Path::new(path).file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string());
    Entry::new(&format!("file:{path}"), &name, path, Kind::File)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Palette {
        let mut palette = Palette::new();
        palette.set_entries(vec![
            Entry::new("app:settings", "Settings", "Appearance, display, sound", Kind::App),
            Entry::new("app:files", "Files", "Browse the design folder", Kind::App),
            Entry::new("cmd:theme", "Switch to light theme", "Change the desktop theme", Kind::Command),
            Entry::new("ws:work", "Work", "Workspace with the browser and terminal", Kind::Workspace),
        ]);
        palette
    }

    #[test]
    fn prefix_ranks_before_contains() {
        let mut palette = sample();
        palette.set_query("set");
        assert_eq!(palette.results()[0].title, "Settings");
        palette.set_query("theme");
        assert_eq!(palette.results()[0].title, "Switch to light theme");
    }

    #[test]
    fn every_token_must_match() {
        let mut palette = sample();
        palette.set_query("browse design");
        assert_eq!(palette.results().len(), 1);
        palette.set_query("design terminal");
        assert!(palette.results().is_empty());
    }
}
