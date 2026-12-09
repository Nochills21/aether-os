//! Smart organization (Mission 31).
//!
//! Extends the window groups Aether Spaces already keeps per Space into
//! desktop-wide collections a person names and pins. A collection remembers
//! its windows, can belong to one virtual desktop, and can be created from a
//! suggestion when related windows are open. Nothing here restarts or closes a
//! window: a collection is a way to find and arrange work that already exists.

use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX_GROUPS: usize = 12;
pub const MAX_MEMBERS: usize = 8;
pub const NAME_LIMIT: usize = 28;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub name: String,
    /// Application keys, e.g. `files`, `terminal`.
    pub members: Vec<String>,
    pub pinned: bool,
    /// Virtual desktop this collection belongs to, when one is set.
    #[serde(default)]
    pub desktop: Option<usize>,
}

impl Collection {
    pub fn count(&self) -> usize {
        self.members.len()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Groups {
    pub collections: Vec<Collection>,
    pub next_id: u32,
    #[serde(skip)]
    pub notice: Option<String>,
}

impl Default for Groups {
    fn default() -> Self {
        Self::new()
    }
}

/// A group of applications that are used together. The table is the "smart"
/// part: it only ever suggests windows that are already open.
const AFFINITY: [(&str, &[&str]); 6] = [
    ("Writing", &["files", "assistant", "browser"]),
    ("Development", &["dev", "terminal", "browser"]),
    ("Systems", &["monitor", "hardware", "power"]),
    ("Connectivity", &["network", "connect"]),
    ("Media", &["gaming", "display"]),
    ("Updates", &["store", "recovery"]),
];

fn key_name(key: &str) -> &str {
    match key {
        "files" => "Files",
        "terminal" => "Terminal",
        "browser" => "Zen-Lite",
        "assistant" => "Aether AI",
        "dev" => "Aether Dev",
        "monitor" => "Monitor",
        "hardware" => "Hardware",
        "power" => "Power",
        "network" => "Network",
        "connect" => "Connect",
        "gaming" => "Gaming",
        "display" => "Displays",
        "store" => "Store",
        "recovery" => "Recovery",
        "settings" => "Settings",
        "spaces" => "Spaces",
        "activity" => "Activity",
        other => other,
    }
}

impl Groups {
    pub fn new() -> Self {
        Self { collections: Vec::new(), next_id: 1, notice: None }
    }

    pub fn sanitize_name(name: &str) -> Result<String, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("A collection needs a name.".into());
        }
        if trimmed.chars().count() > NAME_LIMIT {
            return Err(format!("A collection name can hold at most {NAME_LIMIT} characters."));
        }
        if trimmed.chars().any(|c| c.is_control()) {
            return Err("A collection name cannot hold control characters.".into());
        }
        Ok(trimmed.to_string())
    }

    pub fn create(&mut self, name: &str) -> Result<usize, String> {
        if self.collections.len() >= MAX_GROUPS {
            return Err(format!("At most {MAX_GROUPS} collections are kept."));
        }
        let name = Self::sanitize_name(name)?;
        if self.collections.iter().any(|collection| collection.name.eq_ignore_ascii_case(&name)) {
            return Err("Another collection already uses that name.".into());
        }
        let id = format!("collection-{}", self.next_id);
        self.next_id += 1;
        self.collections.push(Collection { id, name, members: Vec::new(), pinned: false, desktop: None });
        self.notice = None;
        Ok(self.collections.len() - 1)
    }

    pub fn create_with(&mut self, name: &str, members: Vec<String>) -> Result<usize, String> {
        let index = self.create(name)?;
        for member in members.into_iter().take(MAX_MEMBERS) {
            let _ = self.add(index, &member);
        }
        Ok(index)
    }

    pub fn rename(&mut self, index: usize, name: &str) -> Result<(), String> {
        let name = Self::sanitize_name(name)?;
        if self.collections.iter().enumerate().any(|(other, collection)| other != index && collection.name.eq_ignore_ascii_case(&name)) {
            return Err("Another collection already uses that name.".into());
        }
        let Some(collection) = self.collections.get_mut(index) else { return Err("That collection does not exist.".into()) };
        collection.name = name;
        self.notice = None;
        Ok(())
    }

    pub fn delete(&mut self, index: usize) -> bool {
        if index >= self.collections.len() {
            return false;
        }
        let removed = self.collections.remove(index);
        self.notice = Some(format!("{} removed. Its windows stay open.", removed.name));
        true
    }

    pub fn toggle_pin(&mut self, index: usize) -> bool {
        let Some(collection) = self.collections.get_mut(index) else { return false };
        collection.pinned = !collection.pinned;
        true
    }

    pub fn set_desktop(&mut self, index: usize, desktop: Option<usize>) -> bool {
        let Some(collection) = self.collections.get_mut(index) else { return false };
        collection.desktop = desktop.map(|value| value.min(7));
        true
    }

    pub fn add(&mut self, index: usize, key: &str) -> Result<(), String> {
        let Some(collection) = self.collections.get_mut(index) else { return Err("That collection does not exist.".into()) };
        if !collection.members.iter().any(|member| member == key) {
            if collection.members.len() >= MAX_MEMBERS {
                return Err(format!("A collection holds at most {MAX_MEMBERS} windows."));
            }
            collection.members.push(key.to_string());
        }
        self.notice = None;
        Ok(())
    }

    pub fn remove(&mut self, index: usize, key: &str) -> bool {
        let Some(collection) = self.collections.get_mut(index) else { return false };
        let before = collection.members.len();
        collection.members.retain(|member| member != key);
        before != collection.members.len()
    }

    pub fn contains(&self, index: usize, key: &str) -> bool {
        self.collections.get(index).is_some_and(|collection| collection.members.iter().any(|member| member == key))
    }

    pub fn desktop_of(&self, key: &str) -> Option<usize> {
        self.collections.iter().find(|collection| collection.members.iter().any(|member| member == key)).and_then(|collection| collection.desktop)
    }

    pub fn pinned(&self) -> Vec<&Collection> {
        self.collections.iter().filter(|collection| collection.pinned).collect()
    }

    /// Drop members whose application is no longer in the build, and collections
    /// that become empty, so a saved file cannot resurrect a missing window.
    pub fn purge(&mut self, known: &[&str]) -> usize {
        let mut removed = 0usize;
        for collection in self.collections.iter_mut() {
            let before = collection.members.len();
            collection.members.retain(|member| known.contains(&member.as_str()));
            removed += before - collection.members.len();
        }
        self.collections.retain(|collection| !collection.members.is_empty() || collection.pinned);
        removed
    }

    /// Windows that are open but not in any collection, grouped by how they are
    /// used together. Only pairs or larger are offered.
    pub fn suggest(&self, open: &[&str]) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = Vec::new();
        for (name, members) in AFFINITY {
            let found: Vec<String> = members
                .iter()
                .filter(|key| open.contains(key))
                .filter(|key| !self.collections.iter().any(|collection| collection.members.iter().any(|member| member == *key)))
                .map(|key| key.to_string())
                .collect();
            if found.len() >= 2 && !self.collections.iter().any(|collection| collection.name.eq_ignore_ascii_case(name)) {
                out.push((name.to_string(), found));
            }
        }
        out
    }

    /// Turn the first suggestion into a collection. Returns its index and name.
    pub fn organize(&mut self, open: &[&str]) -> Option<(usize, String)> {
        let suggestion = self.suggest(open).into_iter().next()?;
        let index = self.create_with(&suggestion.0, suggestion.1).ok()?;
        let name = self.collections[index].name.clone();
        self.notice = Some(format!("{name} groups {} related windows.", self.collections[index].count()));
        Some((index, name))
    }

    /// Members joined for a one-line summary.
    pub fn summary(&self, index: usize) -> String {
        match self.collections.get(index) {
            Some(collection) => {
                let names: Vec<&str> = collection.members.iter().map(|member| key_name(member)).collect();
                if names.is_empty() {
                    "No windows yet".into()
                } else {
                    names.join(" · ")
                }
            }
            None => String::new(),
        }
    }

    pub fn render(&self) -> String {
        let body = serde_json::json!({ "schema": 1, "next_id": self.next_id, "collections": self.collections });
        serde_json::to_string_pretty(&body).unwrap_or_else(|_| "{}".into())
    }

    pub fn parse(text: &str) -> Self {
        #[derive(Deserialize)]
        struct File {
            #[serde(default)]
            next_id: u32,
            #[serde(default)]
            collections: Vec<Collection>,
        }
        match serde_json::from_str::<File>(text) {
            Ok(file) => {
                let collections: Vec<Collection> = file.collections.into_iter().take(MAX_GROUPS).collect();
                let next_id = file.next_id.max(collections.len() as u32 + 1);
                Groups { collections, next_id, notice: None }
            }
            Err(_) => {
                let mut groups = Groups::new();
                groups.notice = Some("The saved collections could not be read.".into());
                groups
            }
        }
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Groups::parse(&text),
            Err(_) => Groups::new(),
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
    fn a_collection_keeps_unique_members_and_a_limit() {
        let mut groups = Groups::new();
        let index = groups.create("Build").unwrap();
        groups.add(index, "terminal").unwrap();
        groups.add(index, "terminal").unwrap();
        assert_eq!(groups.collections[index].count(), 1);
        for key in 0..MAX_MEMBERS {
            let _ = groups.add(index, &format!("app{key}"));
        }
        assert_eq!(groups.collections[index].count(), MAX_MEMBERS);
    }

    #[test]
    fn suggestions_only_use_open_ungrouped_windows() {
        let mut groups = Groups::new();
        assert!(groups.suggest(&["dev"]).is_empty());
        let suggestion = groups.suggest(&["dev", "terminal", "browser"]);
        assert_eq!(suggestion[0].0, "Development");
        let index = groups.create("Dev").unwrap();
        groups.add(index, "dev").unwrap();
        groups.add(index, "terminal").unwrap();
        assert!(groups.suggest(&["dev", "terminal", "browser"]).iter().all(|(_, members)| !members.contains(&"dev".to_string())));
    }
}
