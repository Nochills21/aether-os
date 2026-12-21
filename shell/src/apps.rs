//! Installed applications, read from freedesktop `.desktop` entries.
//!
//! The launcher lists Aether's own apps and every application installed on
//! the system (Debian packages, Flatpaks and per-user entries). Launching runs
//! the entry's command as a separate process under the compositor; the shell
//! never pretends an app opened: a failure to start is reported.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct DesktopApp {
    /// The entry's file name without `.desktop`, which is its stable id.
    pub id: String,
    pub name: String,
    pub comment: String,
    pub exec: String,
    pub icon: String,
    pub categories: Vec<String>,
    pub keywords: Vec<String>,
    pub terminal: bool,
    pub path: PathBuf,
}

/// Broad groups the launcher shows, in this order.
pub const GROUPS: [&str; 7] = ["Internet", "Office", "Graphics", "Media", "Development", "System", "Other"];

impl DesktopApp {
    pub fn group(&self) -> &'static str {
        let has = |c: &str| self.categories.iter().any(|x| x == c);
        if has("Network") || has("WebBrowser") || has("Email") {
            "Internet"
        } else if has("Office") || has("TextEditor") || has("Calculator") {
            "Office"
        } else if has("Graphics") || has("Photography") {
            "Graphics"
        } else if has("AudioVideo") || has("Audio") || has("Video") || has("Game") {
            "Media"
        } else if has("Development") {
            "Development"
        } else if has("System") || has("Settings") || has("Utility") {
            "System"
        } else {
            "Other"
        }
    }

    pub fn matches(&self, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        self.matches_lower(&needle.to_lowercase())
    }

    /// Same test as `matches` when the caller already has a lower-case needle.
    pub fn matches_lower(&self, n: &str) -> bool {
        if n.is_empty() {
            return true;
        }
        contains_folded(&self.name, n)
            || contains_folded(&self.comment, n)
            || self.keywords.iter().any(|k| contains_folded(k, n))
            || self.categories.iter().any(|c| equals_folded(c, n))
    }
}

/// Case-insensitive substring check with a lower-case needle. ASCII names and
/// needles compare without allocating; other text falls back to lowercasing.
pub fn contains_folded(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        haystack
            .as_bytes()
            .windows(needle_lower.len())
            .any(|window| window.eq_ignore_ascii_case(needle_lower.as_bytes()))
    } else {
        haystack.to_lowercase().contains(needle_lower)
    }
}

/// Case-insensitive prefix check with a lower-case needle.
pub fn starts_with_folded(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if haystack.is_ascii() && needle_lower.is_ascii() {
        haystack
            .as_bytes()
            .get(..needle_lower.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(needle_lower.as_bytes()))
    } else {
        haystack.to_lowercase().starts_with(needle_lower)
    }
}

fn equals_folded(haystack: &str, needle_lower: &str) -> bool {
    if haystack.is_ascii() && needle_lower.is_ascii() {
        haystack.eq_ignore_ascii_case(needle_lower)
    } else {
        haystack.to_lowercase() == needle_lower
    }
}

fn locale_key<'a>(map: &'a HashMap<String, String>, key: &str, lang: &str) -> Option<&'a String> {
    if !lang.is_empty() {
        if let Some(v) = map.get(&format!("{key}[{lang}]")) {
            return Some(v);
        }
        if let Some(short) = lang.split('_').next() {
            if let Some(v) = map.get(&format!("{key}[{short}]")) {
                return Some(v);
            }
        }
    }
    map.get(key)
}

/// Parse one entry. Returns `None` for anything a launcher must not show:
/// links, hidden or NoDisplay entries, entries for another desktop and
/// entries whose TryExec program is missing.
pub fn parse_entry(id: &str, source: &str, lang: &str, path: &Path) -> Option<DesktopApp> {
    let mut map = HashMap::new();
    let mut in_main = false;
    for line in source.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let truthy = |k: &str| map.get(k).is_some_and(|v| v == "true");
    if map.get("Type").map(String::as_str) != Some("Application") || truthy("NoDisplay") || truthy("Hidden") {
        return None;
    }
    if let Some(only) = map.get("OnlyShowIn") {
        if !only.split(';').any(|d| d == "Aether" || d == "wlroots" || d == "labwc") {
            return None;
        }
    }
    if map.get("NotShowIn").is_some_and(|v| v.split(';').any(|d| d == "Aether")) {
        return None;
    }
    let exec = map.get("Exec")?.clone();
    if let Some(try_exec) = map.get("TryExec") {
        if !program_exists(try_exec) {
            return None;
        }
    }
    let list = |k: &str| -> Vec<String> {
        locale_key(&map, k, lang)
            .map(|v| v.split(';').filter(|s| !s.is_empty()).map(str::to_string).collect())
            .unwrap_or_default()
    };
    Some(DesktopApp {
        id: id.to_string(),
        name: locale_key(&map, "Name", lang)?.clone(),
        comment: locale_key(&map, "Comment", lang).or_else(|| locale_key(&map, "GenericName", lang)).cloned().unwrap_or_default(),
        exec,
        icon: map.get("Icon").cloned().unwrap_or_default(),
        categories: map.get("Categories").map(|v| v.split(';').filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default(),
        keywords: list("Keywords"),
        terminal: truthy("Terminal"),
        path: path.to_path_buf(),
    })
}

fn program_exists(program: &str) -> bool {
    let p = Path::new(program);
    if p.is_absolute() {
        return p.exists();
    }
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).exists()))
        .unwrap_or(false)
}

/// Directories searched, highest priority first: the user's own entries win
/// over Flatpak exports, which win over system packages.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let data_home = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    if let Some(d) = data_home {
        dirs.push(d.join("applications"));
        dirs.push(d.join("flatpak/exports/share/applications"));
    }
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for d in data_dirs.split(':').filter(|d| !d.is_empty()) {
        dirs.push(PathBuf::from(d).join("applications"));
    }
    dirs.dedup();
    dirs
}

/// Entries that belong to the shell itself or to session plumbing.
/// Entries that are not listed as applications. Firefox ESR is the Gecko engine
/// behind Zen-Lite, the AetherOS browser, and is reached through it; listing
/// both would show two browsers.
const SKIP: [&str; 8] = ["aether-shell", "aether-installer", "debian-uxterm", "debian-xterm", "org.freedesktop.IBus.Setup", "qt6ct", "firefox-esr", "firefox"];

pub fn scan_dirs(dirs: &[PathBuf], lang: &str) -> Vec<DesktopApp> {
    let mut seen = std::collections::HashSet::new();
    let mut apps = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "desktop")).collect();
        files.sort();
        for path in files {
            let id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if !seen.insert(id.clone()) || SKIP.contains(&id.as_str()) {
                continue; // a higher-priority directory already provided it
            }
            let Ok(source) = std::fs::read_to_string(&path) else { continue };
            if let Some(app) = parse_entry(&id, &source, lang, &path) {
                apps.push(app);
            }
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

pub fn scan() -> Vec<DesktopApp> {
    let lang = std::env::var("LANG").unwrap_or_default();
    let lang = lang.split('.').next().unwrap_or("").to_string();
    scan_dirs(&search_dirs(), &lang)
}

/// Split an Exec line into argv, honouring double quotes and dropping the
/// field codes (%f, %U, ...) a launcher fills only when opening files.
pub fn exec_argv(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                has = true;
            }
            '\\' if quoted => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ' ' | '\t' if !quoted => {
                if has || !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            '%' => match chars.next() {
                Some('%') => cur.push('%'),
                Some(_) | None => {}
            },
            _ => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        args.push(cur);
    }
    args.retain(|a| !a.is_empty());
    args
}

/// Start an application. Its output goes to the session log, not the shell.
pub fn launch(app: &DesktopApp) -> Result<u32, String> {
    let mut argv = exec_argv(&app.exec);
    if argv.is_empty() {
        return Err(format!("{} has no command to run", app.name));
    }
    if app.terminal {
        // The Aether terminal is in-shell; a real terminal emulator runs
        // console programs in their own window.
        let term = ["foot", "x-terminal-emulator"].into_iter().find(|t| program_exists(t)).ok_or_else(|| format!("{} needs a terminal window, and none is installed", app.name))?;
        argv.splice(0..0, [term.to_string(), "-e".to_string()]);
    }
    let mut cmd = std::process::Command::new(&argv[0]);
    cmd.args(&argv[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let child = cmd.spawn().map_err(|e| format!("Could not start {}: {e}", app.name))?;
    Ok(child.id())
}

/// The PNG file for an entry's `Icon=` value, if one is installed. Absolute
/// paths are used as they are; names are looked up in the hicolor theme and
/// in /usr/share/pixmaps, preferring sizes near 64 px. SVG-only icons are not
/// decoded here; the launcher draws a lettered tile for them.
pub fn icon_file(icon: &str) -> Option<PathBuf> {
    if icon.is_empty() {
        return None;
    }
    let path = Path::new(icon);
    if path.is_absolute() {
        return (path.extension().and_then(|e| e.to_str()) == Some("png") && path.is_file()).then(|| path.to_path_buf());
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/icons"));
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    for dir in data_dirs.split(':').filter(|d| !d.is_empty()).chain(["/usr/local/share", "/usr/share", "/var/lib/flatpak/exports/share"]) {
        roots.push(PathBuf::from(dir).join("icons"));
    }
    for size in ["64x64", "72x72", "96x96", "48x48", "128x128", "256x256", "32x32"] {
        for root in &roots {
            for theme in ["hicolor", "Adwaita"] {
                let candidate = root.join(theme).join(size).join("apps").join(format!("{icon}.png"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    let pixmap = PathBuf::from("/usr/share/pixmaps").join(format!("{icon}.png"));
    pixmap.is_file().then_some(pixmap)
}

/// Launch counts, so the launcher can show recent and frequent apps first.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Usage {
    /// id -> (count, last launch as unix seconds)
    pub entries: HashMap<String, (u32, u64)>,
}

impl Usage {
    pub fn parse(text: &str) -> Self {
        let mut entries = HashMap::new();
        for line in text.lines() {
            let mut parts = line.split('|');
            if let (Some(id), Some(count), Some(last)) = (parts.next(), parts.next(), parts.next()) {
                if let (Ok(count), Ok(last)) = (count.parse(), last.parse()) {
                    entries.insert(id.to_string(), (count, last));
                }
            }
        }
        Self { entries }
    }

    pub fn render(&self) -> String {
        let mut rows: Vec<_> = self.entries.iter().collect();
        rows.sort_by(|a, b| a.0.cmp(b.0));
        rows.into_iter().map(|(id, (c, l))| format!("{id}|{c}|{l}\n")).collect()
    }

    pub fn record(&mut self, id: &str, now: u64) {
        let entry = self.entries.entry(id.to_string()).or_insert((0, 0));
        entry.0 += 1;
        entry.1 = now;
    }

    /// Most recently used first, at most `n`.
    pub fn recent(&self, n: usize) -> Vec<String> {
        let mut rows: Vec<_> = self.entries.iter().collect();
        rows.sort_by(|a, b| b.1 .1.cmp(&a.1 .1).then(a.0.cmp(b.0)));
        rows.into_iter().take(n).map(|(id, _)| id.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIREFOX: &str = "[Desktop Entry]\nName=Firefox ESR\nName[de]=Firefox ESR (de)\nComment=Browse the World Wide Web\nExec=/usr/lib/firefox-esr/firefox-esr %u\nIcon=firefox-esr\nTerminal=false\nType=Application\nCategories=Network;WebBrowser;\nKeywords=web;internet;\n\n[Desktop Action new-window]\nName=New Window\nExec=firefox --new-window\n";

    #[test]
    fn entries_parse_with_locale_and_groups() {
        let app = parse_entry("firefox-esr", FIREFOX, "de_DE", Path::new("/x")).unwrap();
        assert_eq!(app.name, "Firefox ESR (de)");
        assert_eq!(app.exec, "/usr/lib/firefox-esr/firefox-esr %u");
        assert_eq!(app.group(), "Internet");
        assert!(app.matches("internet"));
        assert!(app.matches("FIRE"));
        assert!(!app.matches("spreadsheet"));
    }

    #[test]
    fn hidden_and_foreign_entries_are_skipped() {
        assert!(parse_entry("a", "[Desktop Entry]\nType=Application\nName=A\nExec=a\nNoDisplay=true\n", "", Path::new("/")).is_none());
        assert!(parse_entry("b", "[Desktop Entry]\nType=Link\nName=B\nURL=x\n", "", Path::new("/")).is_none());
        assert!(parse_entry("c", "[Desktop Entry]\nType=Application\nName=C\nExec=c\nOnlyShowIn=KDE;\n", "", Path::new("/")).is_none());
        assert!(parse_entry("d", "[Desktop Entry]\nType=Application\nName=D\nExec=d\nTryExec=/nonexistent/d\n", "", Path::new("/")).is_none());
    }

    #[test]
    fn exec_lines_split_and_drop_field_codes() {
        assert_eq!(exec_argv("/usr/bin/mpv --player-operation-mode=pseudo-gui -- %U"), vec!["/usr/bin/mpv", "--player-operation-mode=pseudo-gui", "--"]);
        assert_eq!(exec_argv("\"/opt/My App/run\" --name \"a b\" %f"), vec!["/opt/My App/run", "--name", "a b"]);
        assert_eq!(exec_argv("echo 100%%"), vec!["echo", "100%"]);
    }

    #[test]
    fn user_entries_shadow_system_entries() {
        let root = std::env::temp_dir().join(format!("aether-apps-test-{}", std::process::id()));
        let user = root.join("user");
        let system = root.join("system");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("x.desktop"), "[Desktop Entry]\nType=Application\nName=System X\nExec=x\n").unwrap();
        std::fs::write(user.join("x.desktop"), "[Desktop Entry]\nType=Application\nName=My X\nExec=x\n").unwrap();
        std::fs::write(system.join("y.desktop"), "[Desktop Entry]\nType=Application\nName=Y\nExec=y\n").unwrap();
        let apps = scan_dirs(&[user, system], "");
        assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), vec!["My X", "Y"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn usage_round_trips_and_orders_by_recency() {
        let mut usage = Usage::default();
        usage.record("a", 10);
        usage.record("b", 20);
        usage.record("a", 30);
        let back = Usage::parse(&usage.render());
        assert_eq!(back, usage);
        assert_eq!(back.recent(5), vec!["a", "b"]);
        assert_eq!(back.entries["a"].0, 2);
    }

    #[test]
    fn matching_folds_case_for_ascii_and_unicode() {
        let app = parse_entry(
            "x",
            "[Desktop Entry]\nType=Application\nName=Éclair Viewer\nComment=Opens FILES\nExec=x\nCategories=Utility;\nKeywords=Photos;Vidéo;\n",
            "",
            Path::new("/tmp/x.desktop"),
        )
        .expect("valid entry");
        assert!(app.matches("éCLAIR"));
        assert!(app.matches("files"));
        assert!(app.matches("VIDÉO"));
        assert!(app.matches("utility"));
        assert!(app.matches(""));
        assert!(!app.matches("nowhere"));
        assert!(contains_folded("Archive.TXT", "archive"));
        assert!(starts_with_folded("Archive.TXT", "archive"));
        assert!(!starts_with_folded("Archive.TXT", "chive"));
    }
}
