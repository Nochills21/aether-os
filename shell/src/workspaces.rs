//! Virtual desktops (Mission 27).
//!
//! A desktop keeps its own windows and their frames, so switching hides work
//! instead of closing it. The set is saved with the session, and a desktop can
//! be created, renamed or removed while the shell runs.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_DESKTOPS: usize = 8;
pub const NAME_LIMIT: usize = 24;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rect4 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect4 {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn clamped(self, screen: (f32, f32)) -> Self {
        let w = self.w.clamp(320.0, screen.0.max(320.0));
        let h = self.h.clamp(220.0, screen.1.max(220.0));
        Self { x: self.x.clamp(0.0, (screen.0 - w).max(0.0)), y: self.y.clamp(0.0, (screen.1 - h).max(0.0)), w, h }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct DesktopWindow {
    /// Application id, e.g. `files` or `terminal`.
    pub id: String,
    pub frame: Rect4,
    #[serde(default)]
    pub maximized: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Desktop {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub windows: Vec<DesktopWindow>,
}

impl Desktop {
    pub fn count(&self) -> usize {
        self.windows.len()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workspaces {
    pub desktops: Vec<Desktop>,
    pub current: usize,
    /// Set when a saved set was repaired, e.g. an out-of-range index.
    #[serde(skip)]
    pub notice: Option<String>,
}

impl Default for Workspaces {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspaces {
    pub fn new() -> Self {
        let desktops = (1..=4)
            .map(|index| Desktop { id: format!("desktop-{index}"), name: format!("Desktop {index}"), windows: Vec::new() })
            .collect();
        Self { desktops, current: 0, notice: None }
    }

    pub fn len(&self) -> usize {
        self.desktops.len()
    }

    pub fn is_empty(&self) -> bool {
        self.desktops.is_empty()
    }

    pub fn active(&self) -> &Desktop {
        &self.desktops[self.current.min(self.desktops.len() - 1)]
    }

    pub fn active_mut(&mut self) -> &mut Desktop {
        let index = self.current.min(self.desktops.len() - 1);
        &mut self.desktops[index]
    }

    pub fn name(&self) -> &str {
        &self.active().name
    }

    pub fn sanitize_name(name: &str) -> Result<String, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("A desktop needs a name.".into());
        }
        if trimmed.chars().count() > NAME_LIMIT {
            return Err(format!("A desktop name can hold at most {NAME_LIMIT} characters."));
        }
        if trimmed.chars().any(|c| c.is_control()) {
            return Err("A desktop name cannot hold control characters.".into());
        }
        Ok(trimmed.to_string())
    }

    pub fn create(&mut self, name: &str) -> Result<usize, String> {
        if self.desktops.len() >= MAX_DESKTOPS {
            return Err(format!("This desktop supports at most {MAX_DESKTOPS} workspaces."));
        }
        let mut name = Workspaces::sanitize_name(name)?;
        if self.desktops.iter().any(|desktop| desktop.name.eq_ignore_ascii_case(&name)) {
            let mut suffix = 2;
            loop {
                let candidate = format!("{name} {suffix}");
                if !self.desktops.iter().any(|desktop| desktop.name.eq_ignore_ascii_case(&candidate)) {
                    name = candidate;
                    break;
                }
                suffix += 1;
            }
        }
        let id = format!("desktop-{}-{}", self.desktops.len() + 1, name.to_ascii_lowercase().replace(' ', "-"));
        self.desktops.push(Desktop { id, name, windows: Vec::new() });
        self.notice = None;
        Ok(self.desktops.len() - 1)
    }

    pub fn rename(&mut self, index: usize, name: &str) -> Result<(), String> {
        let name = Workspaces::sanitize_name(name)?;
        if self.desktops.iter().enumerate().any(|(other, desktop)| other != index && desktop.name.eq_ignore_ascii_case(&name)) {
            return Err("Another desktop already uses that name.".into());
        }
        let Some(desktop) = self.desktops.get_mut(index) else { return Err("That desktop does not exist.".into()) };
        desktop.name = name;
        self.notice = None;
        Ok(())
    }

    /// Remove a desktop. Its windows move to the desktop that takes its place,
    /// so no open application is lost by removing a workspace.
    pub fn delete(&mut self, index: usize) -> Result<usize, String> {
        if self.desktops.len() <= 1 {
            return Err("The last desktop cannot be removed.".into());
        }
        if index >= self.desktops.len() {
            return Err("That desktop does not exist.".into());
        }
        let removed = self.desktops.remove(index);
        let target = index.min(self.desktops.len() - 1);
        let moved = removed.windows.len();
        for window in removed.windows {
            let destination = &mut self.desktops[target];
            if !destination.windows.iter().any(|other| other.id == window.id) {
                destination.windows.push(window);
            }
        }
        if self.current > index || self.current >= self.desktops.len() {
            self.current = self.current.saturating_sub(1);
        }
        self.current = self.current.min(self.desktops.len() - 1);
        self.notice = Some(format!("{} removed; {moved} window(s) moved to {}", removed.name, self.desktops[target].name));
        Ok(target)
    }

    pub fn switch(&mut self, index: usize) -> bool {
        if index < self.desktops.len() && index != self.current {
            self.current = index;
            true
        } else {
            false
        }
    }

    pub fn next(&mut self) -> bool {
        let next = (self.current + 1) % self.desktops.len();
        self.switch(next)
    }

    pub fn previous(&mut self) -> bool {
        let next = (self.current + self.desktops.len() - 1) % self.desktops.len();
        self.switch(next)
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.desktops.iter().position(|desktop| desktop.id == id)
    }

    /// Record a window's live frame on the desktop it belongs to.
    pub fn observe(&mut self, desktop: usize, id: &str, frame: Rect4, maximized: bool) {
        let Some(target) = self.desktops.get_mut(desktop) else { return };
        if let Some(window) = target.windows.iter_mut().find(|window| window.id == id) {
            window.frame = frame;
            window.maximized = maximized;
        } else {
            target.windows.push(DesktopWindow { id: id.to_string(), frame, maximized });
        }
    }

    /// Move a window from one desktop to another. It keeps its frame.
    pub fn move_window(&mut self, id: &str, to: usize) -> bool {
        if to >= self.desktops.len() {
            return false;
        }
        let Some(from) = self.desktops.iter().position(|desktop| desktop.windows.iter().any(|window| window.id == id)) else {
            return false;
        };
        if from == to {
            return false;
        }
        let Some(window) = self.desktops[from].windows.iter().position(|window| window.id == id) else { return false };
        let window = self.desktops[from].windows.remove(window);
        self.desktops[to].windows.retain(|other| other.id != window.id);
        self.desktops[to].windows.push(window);
        self.notice = Some(format!("{id} moved to {}", self.desktops[to].name));
        true
    }

    pub fn window_frame(&self, desktop: usize, id: &str) -> Option<(Rect4, bool)> {
        self.desktops
            .get(desktop)
            .and_then(|desktop| desktop.windows.iter().find(|window| window.id == id))
            .map(|window| (window.frame, window.maximized))
    }

    /// Compact rows for the workspace overview in the panel and the palette.
    pub fn overview(&self) -> Vec<(String, usize, bool)> {
        self.desktops.iter().enumerate().map(|(index, desktop)| (desktop.name.clone(), desktop.count(), index == self.current)).collect()
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# AetherOS desktops: id|name|window id,frame\n");
        for desktop in &self.desktops {
            let windows = desktop
                .windows
                .iter()
                .map(|window| format!("{}@{}:{:.1},{:.1},{:.1},{:.1}", window.id, if window.maximized { 1 } else { 0 }, window.frame.x, window.frame.y, window.frame.w, window.frame.h))
                .collect::<Vec<_>>()
                .join(";");
            out.push_str(&format!("{}|{}|{}\n", desktop.id, desktop.name, windows));
        }
        out.push_str(&format!("current|{}\n", self.current + 1));
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut desktops: Vec<Desktop> = Vec::new();
        let mut current = 0usize;
        let mut notice = None;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(index) = line.strip_prefix("current|") {
                if let Ok(value) = index.parse::<usize>() {
                    current = value.saturating_sub(1);
                }
                continue;
            }
            let mut parts = line.splitn(3, '|');
            let (Some(id), Some(name), Some(rest)) = (parts.next(), parts.next(), parts.next()) else {
                notice = Some("A saved desktop row could not be read and was skipped.".into());
                continue;
            };
            if desktops.len() >= MAX_DESKTOPS {
                notice = Some(format!("Saved desktops past {MAX_DESKTOPS} were skipped."));
                break;
            }
            let Ok(name) = Workspaces::sanitize_name(name) else {
                notice = Some("A saved desktop name was invalid and was skipped.".into());
                continue;
            };
            let mut windows = Vec::new();
            for item in rest.split(';').filter(|item| !item.trim().is_empty()) {
                let Some((spec, rest)) = item.split_once('@') else { continue };
                let (maximized, frame) = match rest.split_once(':') {
                    Some((flag, coords)) => (flag.trim() == "1", coords),
                    None => (false, rest),
                };
                let mut numbers = frame.split(',').filter_map(|value| value.parse::<f32>().ok());
                let (Some(x), Some(y), Some(w), Some(h)) = (numbers.next(), numbers.next(), numbers.next(), numbers.next()) else {
                    continue;
                };
                windows.push(DesktopWindow { id: spec.to_string(), frame: Rect4::new(x, y, w, h), maximized });
            }
            desktops.push(Desktop { id: id.to_string(), name, windows });
        }
        if desktops.is_empty() {
            return Workspaces::new();
        }
        let mut set = Workspaces { desktops, current, notice };
        if set.current >= set.desktops.len() {
            set.current = 0;
            set.notice = Some("The saved current desktop was out of range; desktop 1 is active.".into());
        }
        set
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Workspaces::parse(&text),
            Err(_) => Workspaces::new(),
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
    fn a_removed_desktop_keeps_its_windows() {
        let mut set = Workspaces::new();
        let index = set.create("Build").unwrap();
        set.switch(index);
        set.observe(index, "terminal", Rect4::new(10.0, 20.0, 400.0, 300.0), false);
        let target = set.delete(index).unwrap();
        assert!(set.desktops[target].windows.iter().any(|window| window.id == "terminal"));
    }

    #[test]
    fn names_are_validated_and_unique() {
        let mut set = Workspaces::new();
        assert!(set.create("  ").is_err());
        assert!(set.rename(0, "Desktop 2").is_err());
        set.rename(0, "Focus").unwrap();
        assert_eq!(set.desktops[0].name, "Focus");
    }

    #[test]
    fn state_round_trips() {
        let mut set = Workspaces::new();
        set.create("Build").unwrap();
        set.observe(0, "files", Rect4::new(1.0, 2.0, 300.0, 200.0), false);
        let text = set.render();
        let back = Workspaces::parse(&text);
        assert_eq!(back.desktops.len(), set.desktops.len());
        assert_eq!(back.desktops[0].windows.len(), 1);
    }
}
