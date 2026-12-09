//! Application library (mission 37).
//!
//! Aether applications come from the shell itself; everything else is found by
//! reading the real Start Menu (Windows) or the XDG application folders
//! (Linux). Launching an external entry uses the platform opener and reports a
//! failure instead of pretending.
//!
//! Favourites, recents and collections are user data and are saved.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    pub detail: String,
    /// Shell window key, or the full path of an external launcher.
    pub target: String,
    pub external: bool,
    pub keywords: Vec<String>,
}

impl AppEntry {
    pub fn new(id: &str, name: &str, category: &str, target: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            detail: String::new(),
            target: target.into(),
            external: false,
            keywords: Vec::new(),
        }
    }
    pub fn detail(mut self, detail: &str) -> Self {
        self.detail = detail.into();
        self
    }
    pub fn keywords(mut self, words: &[&str]) -> Self {
        self.keywords = words.iter().map(|word| word.to_string()).collect();
        self
    }
    pub fn external(mut self, path: &Path) -> Self {
        self.target = path.display().to_string();
        self.external = true;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collection {
    pub id: u64,
    pub name: String,
    pub members: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Library {
    apps: Vec<AppEntry>,
    favorites: BTreeSet<String>,
    recents: Vec<(String, u64)>,
    collections: Vec<Collection>,
    next_collection: u64,
    pub query: String,
    pub category: Option<String>,
    pub cursor: usize,
    pub notice: Option<String>,
}

impl Default for Library {
    fn default() -> Self {
        Self::new()
    }
}

impl Library {
    /// The shell's own applications. The list matches `WindowId::all`.
    pub fn new() -> Self {
        let mut apps = Vec::new();
        for (key, name, category, detail) in [
            ("files", "Files", "Work", "Browse, organise and preview local files."),
            ("files-tab", "Files (tab)", "Work", "A second Files window."),
            ("settings", "Settings", "System", "Appearance, motion, displays and apps."),
            ("monitor", "System Monitor", "System", "Live resource use for this machine."),
            ("assistant", "Aether Assistant", "Intelligence", "Ask the local assistant for help."),
            ("store", "Aether Store", "Apps", "Install and update supported packages."),
            ("recovery", "Recovery", "System", "Snapshots, backups and rollback."),
            ("hardware", "Hardware", "System", "Devices and capability report."),
            ("power", "Power", "System", "Battery and power profiles."),
            ("connect", "Connect", "Network", "Paired devices and transfers."),
            ("network", "Network", "Network", "Interfaces, addresses and DNS."),
            ("display-audio", "Display & Audio", "System", "Screens, sound and levels."),
            ("dev", "Developer", "Developer", "Build and run local projects."),
            ("gaming", "Gaming", "Play", "Game library and launch options."),
            ("browser", "Browser", "Network", "The built-in web surface."),
            ("spaces", "Aether Spaces", "Work", "Per-space window groups."),
            ("skills", "Skills", "Intelligence", "Automations the assistant can run."),
            ("organization", "Organization", "Work", "Folders, tags and rules."),
            ("builder", "Builder", "Developer", "Compose and preview documents."),
            ("terminal", "Aether Terminal", "Developer", "Run commands with real output."),
            ("activity", "Activity Timeline", "System", "What happened on this machine."),
        ] {
            apps.push(AppEntry::new(&format!("app:{key}"), name, category, key).detail(detail).keywords(&["app", "open"]));
        }
        let mut library = Self {
            apps,
            favorites: BTreeSet::new(),
            recents: Vec::new(),
            collections: Vec::new(),
            next_collection: 1,
            query: String::new(),
            category: None,
            cursor: 0,
            notice: None,
        };
        library.favorites.insert("app:files".into());
        library.favorites.insert("app:terminal".into());
        library
    }

    pub fn apps(&self) -> &[AppEntry] {
        &self.apps
    }

    pub fn categories(&self) -> Vec<String> {
        let mut names: Vec<String> = self.apps.iter().map(|app| app.category.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    pub fn add_external(&mut self, entry: AppEntry) -> bool {
        if self.apps.iter().any(|app| app.id == entry.id) || self.apps.len() >= 500 {
            return false;
        }
        self.apps.push(entry);
        true
    }

    pub fn is_favorite(&self, id: &str) -> bool {
        self.favorites.contains(id)
    }

    pub fn toggle_favorite(&mut self, id: &str) -> bool {
        if self.apps.iter().all(|app| app.id != id) {
            return false;
        }
        if self.favorites.remove(id) {
            false
        } else {
            self.favorites.insert(id.into());
            true
        }
    }

    pub fn favorites(&self) -> Vec<&AppEntry> {
        self.apps.iter().filter(|app| self.favorites.contains(&app.id)).collect()
    }

    pub fn launch(&mut self, id: &str) -> Result<String, String> {
        let app = self.apps.iter().find(|app| app.id == id).cloned().ok_or_else(|| format!("\"{id}\" is not in the library."))?;
        self.recents.retain(|(key, _)| key != &app.id);
        self.recents.insert(0, (app.id.clone(), now_ms()));
        self.recents.truncate(12);
        if app.external {
            crate::library::open_path(Path::new(&app.target)).map_err(|why| format!("{} did not start: {why}", app.name))?;
            Ok(format!("{} started.", app.name))
        } else {
            Ok(app.target.clone())
        }
    }

    pub fn note_launch(&mut self, id: &str) {
        self.recents.retain(|(key, _)| key != id);
        self.recents.insert(0, (id.into(), now_ms()));
        self.recents.truncate(12);
    }

    pub fn recents(&self) -> Vec<(&AppEntry, u64)> {
        self.recents
            .iter()
            .filter_map(|(id, at)| self.apps.iter().find(|app| &app.id == id).map(|app| (app, *at)))
            .collect()
    }

    pub fn collections(&self) -> &[Collection] {
        &self.collections
    }

    pub fn create_collection(&mut self, name: &str) -> Result<u64, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A collection needs a name.".into());
        }
        if self.collections.iter().any(|collection| collection.name.eq_ignore_ascii_case(name)) {
            return Err(format!("\"{name}\" already exists."));
        }
        if self.collections.len() >= 20 {
            return Err("This build keeps up to 20 collections.".into());
        }
        let id = self.next_collection;
        self.next_collection += 1;
        self.collections.push(Collection { id, name: name.chars().take(32).collect(), members: Vec::new() });
        Ok(id)
    }

    pub fn remove_collection(&mut self, id: u64) -> bool {
        let before = self.collections.len();
        self.collections.retain(|collection| collection.id != id);
        before != self.collections.len()
    }

    pub fn add_to_collection(&mut self, id: u64, app: &str) -> bool {
        if self.apps.iter().all(|entry| entry.id != app) {
            return false;
        }
        match self.collections.iter_mut().find(|collection| collection.id == id) {
            Some(collection) if !collection.members.iter().any(|member| member == app) => {
                collection.members.push(app.into());
                true
            }
            _ => false,
        }
    }

    pub fn remove_from_collection(&mut self, id: u64, app: &str) -> bool {
        match self.collections.iter_mut().find(|collection| collection.id == id) {
            Some(collection) => {
                let before = collection.members.len();
                collection.members.retain(|member| member != app);
                before != collection.members.len()
            }
            None => false,
        }
    }

    pub fn filtered(&self) -> Vec<&AppEntry> {
        let needle = self.query.trim().to_ascii_lowercase();
        let mut apps: Vec<&AppEntry> = self
            .apps
            .iter()
            .filter(|app| self.category.as_ref().map(|category| &app.category == category).unwrap_or(true))
            .filter(|app| {
                needle.is_empty()
                    || app.name.to_ascii_lowercase().contains(&needle)
                    || app.detail.to_ascii_lowercase().contains(&needle)
                    || app.keywords.iter().any(|word| word.contains(&needle))
            })
            .collect();
        apps.sort_by(|a, b| {
            let pinned = self.favorites.contains(&b.id).cmp(&self.favorites.contains(&a.id));
            pinned.then(a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        apps
    }

    pub fn move_cursor(&mut self, delta: i32) {
        let len = self.filtered().len();
        if len == 0 {
            self.cursor = 0;
            return;
        }
        let next = self.cursor as i32 + delta;
        self.cursor = next.clamp(0, len as i32 - 1) as usize;
    }

    pub fn selected(&self) -> Option<&AppEntry> {
        self.filtered().get(self.cursor).copied()
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether library\n");
        for (id, at) in &self.recents {
            out.push_str(&format!("R|{id}|{at}\n"));
        }
        for id in &self.favorites {
            out.push_str(&format!("F|{id}\n"));
        }
        for collection in &self.collections {
            out.push_str(&format!("C|{}|{}|{}\n", collection.id, collection.name.replace('|', "/"), collection.members.join(",")));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut library = Library::new();
        library.favorites.clear();
        library.next_collection = 1;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            match parts.as_slice() {
                ["R", id, at] => {
                    if library.apps.iter().any(|app| app.id == *id) {
                        library.recents.push(((*id).to_string(), at.parse().unwrap_or(0)));
                    }
                }
                ["F", id] => {
                    if library.apps.iter().any(|app| app.id == *id) {
                        library.favorites.insert((*id).to_string());
                    }
                }
                ["C", id, name, members] => {
                    if let Ok(id) = id.parse::<u64>() {
                        let members: Vec<String> = members.split(',').filter(|member| !member.is_empty() && library.apps.iter().any(|app| app.id == *member)).map(str::to_string).collect();
                        library.collections.push(Collection { id, name: (*name).to_string(), members });
                        library.next_collection = library.next_collection.max(id + 1);
                    }
                }
                _ => {}
            }
        }
        library.recents.truncate(12);
        library
    }
}

/// Discover real launchers. A missing folder is not an error; a folder that
/// cannot be read is reported.
pub fn discover(roots: &[PathBuf]) -> (Vec<AppEntry>, Vec<String>) {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    for root in roots {
        if !root.exists() {
            continue;
        }
        walk(root, 0, &mut found, &mut errors);
        if found.len() >= 400 {
            break;
        }
    }
    found.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    found.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    (found, errors)
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<AppEntry>, errors: &mut Vec<String>) {
    if depth > 4 || out.len() >= 400 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            errors.push(format!("{}: {error}", dir.display()));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, depth + 1, out, errors);
            continue;
        }
        let extension = path.extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(extension.as_str(), "lnk" | "desktop" | "exe") {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|value| value.to_str()) else { continue };
        if name.trim().is_empty() || name.to_ascii_lowercase().contains("uninstall") {
            continue;
        }
        let id = format!("ext:{}", crate::focus::slug(name));
        if out.iter().any(|entry| entry.id == id) {
            continue;
        }
        out.push(AppEntry::new(&id, name, "Installed", &path.display().to_string()).detail("Found on this computer").external(&path));
    }
}

pub fn default_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(program_data) = std::env::var("ProgramData") {
            roots.push(PathBuf::from(program_data).join("Microsoft/Windows/Start Menu/Programs"));
        }
        if let Ok(appdata) = std::env::var("APPDATA") {
            roots.push(PathBuf::from(appdata).join("Microsoft/Windows/Start Menu/Programs"));
        }
    }
    #[cfg(not(windows))]
    {
        roots.push(PathBuf::from("/usr/share/applications"));
        if let Ok(home) = std::env::var("HOME") {
            roots.push(PathBuf::from(home).join(".local/share/applications"));
        }
    }
    roots
}

pub fn open_path(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::process::Command;
        // `start` needs an empty title argument before the path.
        Command::new("cmd")
            .args(["/C", "start", "", &path.display().to_string()])
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(not(windows))]
    {
        use std::process::Command;
        Command::new("xdg-open").arg(path).spawn().map(|_| ()).map_err(|error| error.to_string())
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_apps_are_listed_and_searchable() {
        let library = Library::new();
        assert!(library.apps().len() >= 20);
        assert!(library.categories().contains(&"System".to_string()));
        assert!(library.filtered().iter().any(|app| app.id == "app:terminal"));
    }

    #[test]
    fn favourites_sort_first_and_toggle() {
        let mut library = Library::new();
        assert!(library.is_favorite("app:files"));
        library.toggle_favorite("app:files");
        assert!(!library.is_favorite("app:files"));
        library.toggle_favorite("app:gaming");
        assert_eq!(library.favorites().first().map(|app| app.id.as_str()), Some("app:gaming"));
        assert!(!library.toggle_favorite("nope"));
    }

    #[test]
    fn collections_accept_known_apps_only() {
        let mut library = Library::new();
        assert!(library.create_collection("").is_err());
        let id = library.create_collection("Writing").unwrap();
        assert!(library.create_collection("writing").is_err());
        assert!(library.add_to_collection(id, "app:assistant"));
        assert!(!library.add_to_collection(id, "app:assistant"));
        assert!(!library.add_to_collection(id, "missing"));
        assert!(library.remove_from_collection(id, "app:assistant"));
        assert!(library.remove_collection(id));
    }

    #[test]
    fn launching_records_recent_and_unknown_fails() {
        let mut library = Library::new();
        assert!(library.launch("missing").is_err());
        assert_eq!(library.launch("app:terminal").unwrap(), "terminal");
        assert_eq!(library.recents().first().map(|(app, _)| app.id.as_str()), Some("app:terminal"));
        library.launch("app:files").unwrap();
        assert_eq!(library.recents().len(), 2);
    }

    #[test]
    fn keyboard_cursor_stays_inside_the_results() {
        let mut library = Library::new();
        library.move_cursor(1);
        assert_eq!(library.cursor, 1);
        library.move_cursor(-5);
        assert_eq!(library.cursor, 0);
        library.query = "terminal".into();
        library.move_cursor(5);
        assert_eq!(library.cursor, 0);
        assert_eq!(library.selected().map(|app| app.id.as_str()), Some("app:terminal"));
        library.query = "nothing-like-this".into();
        assert!(library.selected().is_none());
    }

    #[test]
    fn state_round_trips() {
        let mut library = Library::new();
        library.toggle_favorite("app:gaming");
        let id = library.create_collection("Dev").unwrap();
        library.add_to_collection(id, "app:dev");
        library.launch("app:terminal").unwrap();
        let text = library.render();
        let back = Library::parse(&text);
        assert!(back.is_favorite("app:gaming"));
        assert_eq!(back.collections().len(), 1);
        assert!(back.collections()[0].members.contains(&"app:dev".to_string()));
        assert_eq!(back.recents().len(), 1);
        assert!(back.next_collection > 1);
    }

    #[test]
    fn discovery_reads_a_real_folder() {
        let dir = std::env::temp_dir().join(format!("aether-library-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Anvil Notes.desktop"), "[Desktop Entry]\nName=Anvil\n").unwrap();
        std::fs::write(dir.join("ignore.txt"), "x").unwrap();
        let (found, errors) = discover(&[dir.clone()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Anvil Notes");
        assert!(found[0].external);
        assert!(errors.is_empty());
        let (missing, errors) = discover(&[dir.join("gone")]);
        assert!(missing.is_empty());
        assert!(errors.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
