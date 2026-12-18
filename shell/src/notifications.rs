//! Notification centre (Mission 28).
//!
//! Every message the shell raises goes through one store, so the panel, the
//! terminal and the AI surface share one history. Items carry a category, a
//! read flag, a real timestamp and optional actions; nothing is invented.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const HISTORY_LIMIT: usize = 120;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Category {
    System,
    Apps,
    Security,
    Transfer,
    Ai,
}

impl Category {
    pub const ALL: [Category; 5] = [Category::System, Category::Apps, Category::Security, Category::Transfer, Category::Ai];
    pub fn label(self) -> &'static str {
        match self {
            Category::System => "System",
            Category::Apps => "Applications",
            Category::Security => "Security",
            Category::Transfer => "Transfers",
            Category::Ai => "Aether AI",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Category::System => "system",
            Category::Apps => "apps",
            Category::Security => "security",
            Category::Transfer => "transfer",
            Category::Ai => "ai",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Category::ALL.into_iter().find(|category| category.key() == value.trim().to_ascii_lowercase())
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Action {
    /// Stable id the shell maps to a command, e.g. `open:settings`.
    pub id: String,
    pub label: String,
}

impl Action {
    pub fn new(id: &str, label: &str) -> Self {
        Self { id: id.to_string(), label: label.to_string() }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Notification {
    pub id: u64,
    pub title: String,
    pub body: String,
    pub category: Category,
    /// Seconds since the Unix epoch, in local time.
    pub at: i64,
    pub read: bool,
    #[serde(default)]
    pub actions: Vec<Action>,
}

impl Notification {
    /// "now", "4 min", "2 h" or the date. The panel uses one form, so two
    /// notices raised together cannot show different ages.
    pub fn age(&self, now: i64) -> String {
        let seconds = (now - self.at).max(0);
        match seconds {
            0..=59 => "now".into(),
            60..=3599 => format!("{} min", seconds / 60),
            3600..=86_399 => format!("{} h", seconds / 3600),
            86_400..=604_799 => format!("{} d", seconds / 86_400),
            _ => chrono::DateTime::from_timestamp(self.at, 0)
                .map(|at| at.format("%d %b").to_string())
                .unwrap_or_else(|| "earlier".into()),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Center {
    pub items: Vec<Notification>,
    pub next_id: u64,
    /// Do Not Disturb keeps the history and stops banners.
    pub dnd: bool,
    /// Focus "Only important ones": banners stay off for Apps, Transfers and AI.
    #[serde(default)]
    pub important_only: bool,
    #[serde(skip)]
    pub notice: Option<String>,
}

impl Default for Center {
    fn default() -> Self {
        Self::new()
    }
}

impl Center {
    pub fn new() -> Self {
        Self { items: Vec::new(), next_id: 1, dnd: false, important_only: false, notice: None }
    }

    pub fn push(&mut self, category: Category, title: &str, body: &str, at: i64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.items.insert(
            0,
            Notification {
                id,
                title: title.to_string(),
                body: body.to_string(),
                category,
                at,
                read: false,
                actions: Vec::new(),
            },
        );
        self.prune();
        id
    }

    pub fn with_actions(&mut self, id: u64, actions: Vec<Action>) -> bool {
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else { return false };
        item.actions = actions;
        true
    }

    fn prune(&mut self) {
        if self.items.len() > HISTORY_LIMIT {
            self.items.truncate(HISTORY_LIMIT);
            self.notice = Some(format!("Only the newest {HISTORY_LIMIT} notifications are kept."));
        }
    }

    pub fn banner(&self) -> bool {
        !self.dnd
    }

    /// Whether a banner for this category is allowed right now.
    pub fn banner_for(&self, category: Category) -> bool {
        if self.dnd {
            return false;
        }
        !self.important_only || matches!(category, Category::System | Category::Security)
    }

    pub fn unread(&self) -> usize {
        self.items.iter().filter(|item| !item.read).count()
    }

    pub fn unread_in(&self, category: Category) -> usize {
        self.items.iter().filter(|item| !item.read && item.category == category).count()
    }

    pub fn mark_read(&mut self, id: u64) -> bool {
        if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
            item.read = true;
            true
        } else {
            false
        }
    }

    pub fn mark_all_read(&mut self) {
        for item in self.items.iter_mut() {
            item.read = true;
        }
    }

    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        before != self.items.len()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.notice = None;
    }

    pub fn clear_category(&mut self, category: Category) -> usize {
        let before = self.items.len();
        self.items.retain(|item| item.category != category);
        before - self.items.len()
    }

    pub fn in_category(&self, category: Category) -> Vec<&Notification> {
        self.items.iter().filter(|item| item.category == category).collect()
    }

    pub fn find(&self, id: u64) -> Option<&Notification> {
        self.items.iter().find(|item| item.id == id)
    }

    pub fn latest(&self) -> Option<&Notification> {
        self.items.first()
    }

    pub fn render(&self) -> String {
        let body = serde_json::json!({
            "schema": 1,
            "next_id": self.next_id,
            "dnd": self.dnd,
            "important_only": self.important_only,
            "items": self.items,
        });
        serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".into())
    }

    pub fn parse(text: &str) -> Self {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            next_id: u64,
            #[serde(default)]
            dnd: bool,
            #[serde(default)]
            important_only: bool,
            #[serde(default)]
            items: Vec<Notification>,
        }
        match serde_json::from_str::<File>(text) {
            Ok(file) => {
                let next_id = file.next_id.max(file.items.iter().map(|item| item.id + 1).max().unwrap_or(1));
                Center { items: file.items, next_id, dnd: file.dnd, important_only: file.important_only, notice: None }
            }
            Err(_) => {
                let mut center = Center::new();
                center.notice = Some("The saved notification history could not be read.".into());
                center
            }
        }
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Center::parse(&text),
            Err(_) => Center::new(),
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
    fn history_keeps_unread_state() {
        let mut center = Center::new();
        let first = center.push(Category::System, "Update ready", "A restart finishes it.", 1_000);
        center.push(Category::Security, "Firewall blocked a port", "Nothing changed.", 1_010);
        assert_eq!(center.unread(), 2);
        center.mark_read(first);
        assert_eq!(center.unread(), 1);
        assert!(center.find(first).is_some_and(|item| item.read));
    }

    #[test]
    fn ages_are_stable() {
        let mut center = Center::new();
        center.push(Category::Apps, "Store", "Installed", 1_000);
        let item = center.items[0].clone();
        assert_eq!(item.age(1_030), "now");
        assert_eq!(item.age(1_240), "4 min");
        assert_eq!(item.age(4_600), "1 h");
    }

    #[test]
    fn state_round_trips() {
        let mut center = Center::new();
        center.push(Category::Ai, "Skill finished", "3 files summarised.", 5_000);
        let back = Center::parse(&center.render());
        assert_eq!(back.items.len(), 1);
        assert_eq!(back.items[0].title, "Skill finished");
    }
}
