//! Aether Module Manager (lightweight directive).
//!
//! The desktop is split into a protected core and optional modules. A module is
//! a described part of this program: it has an identifier, a version, the
//! modules it needs, the permissions it uses, the folder that holds its own
//! data and a short statement of when it does work. Nothing here is invented:
//! the size of its data is read from the disk, the running state is read from
//! the window that is open, and the shared binary size is read from the file
//! that is running.
//!
//! Core modules cannot be turned off, so the desktop always starts. An optional
//! module can be turned off and on again; the module that depends on it says so
//! first, and a module whose dependency is off refuses to open.

use std::path::{Path, PathBuf};

/// One part of Aether.
#[derive(Clone, Copy, Debug)]
pub struct Module {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    /// Core modules are needed to start the desktop and cannot be turned off.
    pub core: bool,
    /// Modules this one needs.
    pub needs: &'static [&'static str],
    /// Permissions this module uses, as the action registry names them.
    pub permissions: &'static [&'static str],
    /// The window this module owns, as `WindowId::key` names it.
    pub window: Option<&'static str>,
    /// The folder under the config directory that holds this module's data.
    pub data: &'static str,
    /// One sentence about what it is.
    pub about: &'static str,
    /// One sentence about when it does work.
    pub profile: &'static str,
}

const CORE: &[Module] = &[
    Module {
        id: "core.desktop",
        name: "Desktop runtime",
        version: "0.7.0",
        core: true,
        needs: &[],
        permissions: &[],
        window: None,
        data: "desktop",
        about: "The wallpaper, the panel, the dock and the desktop menu.",
        profile: "Paints the frame that is on screen. No timer of its own.",
    },
    Module {
        id: "core.window",
        name: "Window manager",
        version: "0.7.0",
        core: true,
        needs: &[],
        permissions: &[],
        window: None,
        data: "windows",
        about: "Window frames, focus, snapping, layouts and workspaces.",
        profile: "Works only on input and on the frame it is drawing.",
    },
    Module {
        id: "core.input",
        name: "Input and focus",
        version: "0.7.0",
        core: true,
        needs: &[],
        permissions: &[],
        window: None,
        data: "input",
        about: "Keyboard shortcuts, the command palette and the focus ring.",
        profile: "Works on a key event. No polling.",
    },
    Module {
        id: "core.render",
        name: "Rendering and theme",
        version: "0.7.0",
        core: true,
        needs: &[],
        permissions: &[],
        window: None,
        data: "themes",
        about: "The theme tokens, the type scale and the paint helpers.",
        profile: "Keeps the theme it uses. No image cache of its own.",
    },
    Module {
        id: "core.hub",
        name: "Hub and module manager",
        version: "0.7.0",
        core: true,
        needs: &["core.desktop"],
        permissions: &[],
        window: Some("hub"),
        data: "hub",
        about: "The control surface, including this module list.",
        profile: "Builds its rows when the Hub is open.",
    },
    Module {
        id: "core.settings",
        name: "Settings store",
        version: "0.7.0",
        core: true,
        needs: &[],
        permissions: &[],
        window: None,
        data: "config",
        about: "Reads and writes the text files that hold the state.",
        profile: "Writes when a setting changes, not on a timer.",
    },
];

const OPTIONAL: &[Module] = &[
    Module {
        id: "app.files",
        name: "Files",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["files.read", "files.write"],
        window: Some("files"),
        data: "files",
        about: "Two panes, tabs, previews, search and real file operations.",
        profile: "Reads a folder when it is shown. Nothing runs when it is closed.",
    },
    Module {
        id: "app.terminal",
        name: "Terminal",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["process.run"],
        window: Some("terminal"),
        data: "terminal",
        about: "Tabs, a child shell per command and bounded output.",
        profile: "One child process only while a command runs.",
    },
    Module {
        id: "app.timeline",
        name: "Activity Timeline",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: Some("timeline"),
        data: "timeline",
        about: "What happened on this desk, in order.",
        profile: "Keeps the last entries it was given. No timer.",
    },
    Module {
        id: "app.monitor",
        name: "Activity Monitor",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["process.read"],
        window: Some("monitor"),
        data: "monitor",
        about: "Processes and resource use from the platform.",
        profile: "Reads the platform only while its window is open.",
    },
    Module {
        id: "app.store",
        name: "App Center",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["process.run"],
        window: Some("store"),
        data: "store",
        about: "Installs and removes packages with the platform package tool.",
        profile: "Runs a package command only when a person asks.",
    },
    Module {
        id: "app.browser",
        name: "Browser",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["network"],
        window: Some("browser"),
        data: "browser",
        about: "Pages in a window, with a history and a download list.",
        profile: "Loads a page when it is asked to.",
    },
    Module {
        id: "app.connect",
        name: "Connect",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["network"],
        window: Some("connect"),
        data: "connect",
        about: "Paired devices and nearby shares.",
        profile: "Scans only when its window is open.",
    },
    Module {
        id: "app.network",
        name: "Network",
        version: "0.7.0",
        core: false,
        needs: &["app.connect"],
        permissions: &["network"],
        window: Some("network"),
        data: "network",
        about: "Addresses, links and connection tests.",
        profile: "Reads the platform on a scan, not on a timer.",
    },
    Module {
        id: "app.display",
        name: "Display and sound",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["display.read"],
        window: Some("display"),
        data: "display",
        about: "Displays, the audio devices and the output volume.",
        profile: "Reads the display list every two seconds for its own window placement; the audio level is read on Find audio and written only by Apply.",
    },
    Module {
        id: "app.gaming",
        name: "Gaming",
        version: "0.7.0",
        core: false,
        needs: &["app.display"],
        permissions: &[],
        window: Some("gaming"),
        data: "gaming",
        about: "A game view with frame pacing settings.",
        profile: "Reads the display list only while open.",
    },
    Module {
        id: "app.hardware",
        name: "Hardware",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["system.read"],
        window: Some("hardware"),
        data: "hardware",
        about: "CPU, memory, storage and firmware from the platform.",
        profile: "Samples only while open.",
    },
    Module {
        id: "app.power",
        name: "Power",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["system.read"],
        window: Some("power"),
        data: "power",
        about: "Battery and power plans.",
        profile: "Samples only while open.",
    },
    Module {
        id: "app.recovery",
        name: "Backup and recovery",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["files.write"],
        window: Some("recovery"),
        data: "recovery",
        about: "Preference archives, restore and checksums.",
        profile: "Works only while a job runs.",
    },
    Module {
        id: "app.spaces",
        name: "Spaces",
        version: "0.7.0",
        core: false,
        needs: &["core.window"],
        permissions: &[],
        window: Some("spaces"),
        data: "spaces",
        about: "Desktops that keep their own windows.",
        profile: "Works on a switch.",
    },
    Module {
        id: "app.assistant",
        name: "Assistant",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: Some("assistant"),
        data: "assistant",
        about: "Local answers from the action registry.",
        profile: "Works only on a question. No model runs in this build.",
    },
    Module {
        id: "app.skills",
        name: "Skills",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: Some("skills"),
        data: "skills",
        about: "Declared skills that run registry actions.",
        profile: "Works only when a skill runs.",
    },
    Module {
        id: "app.organization",
        name: "Organization",
        version: "0.7.0",
        core: false,
        needs: &["app.connect"],
        permissions: &[],
        window: Some("organization"),
        data: "organization",
        about: "Teams, devices and shared desks.",
        profile: "Reads its saved file when open.",
    },
    Module {
        id: "app.builder",
        name: "Organization builder",
        version: "0.7.0",
        core: false,
        needs: &["app.organization"],
        permissions: &[],
        window: Some("builder"),
        data: "builder",
        about: "Builds an organization from steps.",
        profile: "Works only while its window is open.",
    },
    Module {
        id: "tool.theme-studio",
        name: "Theme Studio",
        version: "0.7.0",
        core: false,
        needs: &["core.render"],
        permissions: &[],
        window: None,
        data: "themes",
        about: "Recipes, accent, corners and type scale.",
        profile: "Reads its themes when the section is open.",
    },
    Module {
        id: "tool.widgets",
        name: "Widgets",
        version: "0.7.0",
        core: false,
        needs: &["core.desktop"],
        permissions: &[],
        window: None,
        data: "widgets",
        about: "Clock, calendar, notes, health, shortcuts and info on the desk.",
        profile: "Paints only the widgets that exist. None means no work.",
    },
    Module {
        id: "tool.automations",
        name: "Automations",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: None,
        data: "workflows",
        about: "Workflows that run on a trigger.",
        profile: "Runs on an event, not on a timer.",
    },
    Module {
        id: "tool.capture",
        name: "Capture studio",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["screen.capture"],
        window: None,
        data: "captures",
        about: "Screen, region and window pictures, and frame series.",
        profile: "A worker thread only while a capture runs.",
    },
    Module {
        id: "tool.extensions",
        name: "Extensions",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &["files.write"],
        window: None,
        data: "extensions",
        about: "Installed `.aether` packages and their actions.",
        profile: "Reads its folder only when you press Find extensions or call an extension action. Once per run, not on a timer.",
    },
    Module {
        id: "tool.updates",
        name: "Update center",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: None,
        data: "updates",
        about: "A signed channel, checked and installed by hand.",
        profile: "Works only when a person presses a button. No automatic check.",
    },
    Module {
        id: "tool.a11y",
        name: "Accessibility",
        version: "0.7.0",
        core: false,
        needs: &["core.render"],
        permissions: &[],
        window: None,
        data: "access",
        about: "Type scale, contrast, motion, targets and the accessibility tree.",
        profile: "Builds the tree with the frame it describes.",
    },
    Module {
        id: "tool.profiles",
        name: "Profiles",
        version: "0.7.0",
        core: false,
        needs: &["core.render"],
        permissions: &[],
        window: None,
        data: "profiles",
        about: "Saved visual profiles that apply at once.",
        profile: "Works on a switch.",
    },
    Module {
        id: "tool.focus",
        name: "Focus modes",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: None,
        data: "focus",
        about: "Profiles that quiet the desk.",
        profile: "No process of its own. Applies saved settings.",
    },
    Module {
        id: "tool.sdk",
        name: "SDK",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: None,
        data: "sdk",
        about: "The manifest format, the primitives, the docs and the check and pack tools.",
        profile: "Runs only when `--sdk` is called or the docs press is used. No state between calls.",
    },
    Module {
        id: "tool.developer-console",
        name: "Developer console",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: Some("dev"),
        data: "logs",
        about: "Log lines, the action list, the event bus and diagnostics.",
        profile: "Records only while its window is open or you pin it. Closed, it keeps nothing.",
    },
    Module {
        id: "tool.intel",
        name: "Intelligence layer",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: None,
        data: "intel",
        about: "The action registry and the event bus.",
        profile: "Gates every action call. Off, the registry is read only and no action runs. Event driven: the bus has no idle loop.",
    },
    Module {
        id: "tool.observability",
        name: "Observability",
        version: "0.7.0",
        core: false,
        needs: &[],
        permissions: &[],
        window: None,
        data: "metrics",
        about: "Uptime, frame time, command time, this process's memory and a bounded trace.",
        profile: "Measures only while it is on: one memory read a second, and a record per frame, action and event. Off, it keeps nothing.",
    },
];

/// Every module in this build, core first.
pub fn all() -> Vec<Module> {
    CORE.iter().chain(OPTIONAL.iter()).copied().collect()
}

pub fn find(id: &str) -> Option<Module> {
    all().into_iter().find(|module| module.id == id)
}

/// One row as the Hub shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub version: String,
    pub core: bool,
    pub on: bool,
    pub needs: Vec<String>,
    pub size: u64,
    pub about: String,
    pub profile: String,
}

/// The saved state of the optional modules.
#[derive(Clone, Debug, Default)]
pub struct Manager {
    /// Modules a person turned off.
    pub off: Vec<String>,
    /// The row that is selected in the Hub.
    pub selected: Option<String>,
    pub notice: Option<String>,
    pub dir: PathBuf,
}

impl Manager {
    pub fn new(dir: PathBuf) -> Self {
        Self { off: Vec::new(), selected: None, notice: None, dir }
    }

    pub fn load(path: &Path) -> Self {
        let mut manager = Self::new(path.parent().unwrap_or(Path::new(".")).to_path_buf());
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let line = line.trim();
                if let Some(id) = line.strip_prefix("off|") {
                    if find(id).is_some() {
                        manager.off.push(id.to_string());
                    }
                }
            }
        }
        manager
    }

    /// Read the saved text with its folder already known.
    pub fn parse(dir: &Path, text: &str) -> Self {
        let mut manager = Self::new(dir.to_path_buf());
        for line in text.lines() {
            let line = line.trim();
            if let Some(id) = line.strip_prefix("off|") {
                if find(id).is_some() {
                    manager.off.push(id.to_string());
                }
            }
        }
        manager
    }

    /// The module that owns a window, if one does.
    pub fn owner(window: &str) -> Option<Module> {
        all().into_iter().find(|module| module.window == Some(window))
    }

    pub fn save(&self, path: &Path) {
        let _ = std::fs::write(path, self.render());
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether modules: the ones a person turned off\n");
        for id in &self.off {
            out.push_str(&format!("off|{id}\n"));
        }
        out
    }

    /// True when the module is in this build and nobody turned it off.
    pub fn is_on(&self, id: &str) -> bool {
        find(id).is_some() && !self.off.iter().any(|off| off == id)
    }

    pub fn is_core(id: &str) -> bool {
        find(id).map(|module| module.core).unwrap_or(false)
    }

    /// Turn a module on. A missing dependency is named, not guessed.
    pub fn enable(&mut self, id: &str) -> Result<String, String> {
        let module = find(id).ok_or_else(|| format!("{id} is not a module of this build."))?;
        for need in module.needs {
            if !self.is_on(need) {
                return Err(format!("{} needs {}, which is off. Turn {} on first.", module.name, need, need));
            }
        }
        self.off.retain(|off| off != id);
        self.notice = Some(format!("{} is on.", module.name));
        Ok(format!("{} {} is on.", module.name, module.version))
    }

    /// Turn a module off. The core is protected, and a module that another
    /// enabled module needs is refused with the names of the dependants.
    pub fn disable(&mut self, id: &str) -> Result<String, String> {
        let module = find(id).ok_or_else(|| format!("{id} is not a module of this build."))?;
        if module.core {
            return Err(format!("{} is part of the core; the desktop needs it to start.", module.name));
        }
        let dependants: Vec<&str> = all()
            .iter()
            .filter(|other| other.needs.contains(&id) && self.is_on(other.id))
            .map(|other| other.name)
            .collect();
        if !dependants.is_empty() {
            return Err(format!(
                "{} is needed by {}. Turn {} off first.",
                module.name,
                dependants.join(", "),
                if dependants.len() == 1 { "it" } else { "them" }
            ));
        }
        if !self.off.iter().any(|off| off == id) {
            self.off.push(id.to_string());
        }
        self.notice = Some(format!("{} is off.", module.name));
        Ok(format!("{} is off. Its files stay; its data is kept.", module.name))
    }

    /// The rows for the Hub, with the real size of each data folder.
    pub fn rows(&self, config: &Path) -> Vec<Row> {
        all()
            .into_iter()
            .map(|module| Row {
                id: module.id.to_string(),
                name: module.name.to_string(),
                version: module.version.to_string(),
                core: module.core,
                on: self.is_on(module.id),
                needs: module.needs.iter().map(|need| need.to_string()).collect(),
                size: if module.data == "config" { 0 } else { dir_bytes(&config.join(module.data)) },
                about: module.about.to_string(),
                profile: module.profile.to_string(),
            })
            .collect()
    }

    /// A one-line summary for the Hub and the tests.
    pub fn summary(&self) -> String {
        let on = all().iter().filter(|module| self.is_on(module.id)).count();
        let total = all().len();
        format!("{on} of {total} modules on, {} turned off", self.off.len())
    }
}

/// The size of the file that is running. Modules share it in this build.
pub fn binary_bytes() -> u64 {
    std::env::current_exe()
        .ok()
        .and_then(|path| std::fs::metadata(path).ok())
        .map(|meta| meta.len())
        .unwrap_or(0)
}

/// Real bytes of a folder, three levels deep, symlinks skipped.
pub fn dir_bytes(dir: &Path) -> u64 {
    fn walk(dir: &Path, depth: u8) -> u64 {
        if depth == 0 {
            return 0;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return 0;
        };
        let mut total = 0;
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                total += walk(&entry.path(), depth - 1);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
        total
    }
    walk(dir, 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_needs_resolve() {
        let modules = all();
        for (index, module) in modules.iter().enumerate() {
            assert!(modules.iter().skip(index + 1).all(|other| other.id != module.id), "{} twice", module.id);
            for need in module.needs {
                assert!(find(need).is_some(), "{} needs missing {need}", module.id);
            }
        }
        assert!(modules.iter().any(|module| module.core));
        assert!(modules.iter().any(|module| !module.core));
    }

    #[test]
    fn the_core_cannot_be_turned_off() {
        let mut manager = Manager::new(std::env::temp_dir());
        assert!(manager.disable("core.desktop").unwrap_err().contains("part of the core"));
        assert!(manager.is_on("core.desktop"));
    }

    #[test]
    fn a_needed_module_is_refused_with_the_dependants_named() {
        let mut manager = Manager::new(std::env::temp_dir());
        let why = manager.disable("app.connect").unwrap_err();
        assert!(why.contains("Network") && why.contains("Organization"), "{why}");
        // With both dependants off, the dependency can go.
        manager.disable("app.builder").unwrap();
        manager.disable("app.organization").unwrap();
        manager.disable("app.network").unwrap();
        manager.disable("app.connect").unwrap();
        assert!(!manager.is_on("app.connect"));
    }

    #[test]
    fn a_missing_dependency_stops_the_enable() {
        let mut manager = Manager::new(std::env::temp_dir());
        manager.disable("app.builder").unwrap();
        manager.disable("app.organization").unwrap();
        manager.disable("app.network").unwrap();
        manager.disable("app.connect").unwrap();
        let why = manager.enable("app.network").unwrap_err();
        assert!(why.contains("app.connect"), "{why}");
        manager.enable("app.connect").unwrap();
        manager.enable("app.network").unwrap();
        assert!(manager.is_on("app.network"));
    }

    #[test]
    fn the_off_list_round_trips_and_unknown_ids_are_dropped() {
        let mut manager = Manager::new(std::env::temp_dir());
        manager.disable("app.browser").unwrap();
        let text = format!("{}off|not.a.module\n", manager.render());
        let dir = std::env::temp_dir().join(format!("aether-modules-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("modules.txt");
        std::fs::write(&path, text).unwrap();
        let back = Manager::load(&path);
        assert!(!back.is_on("app.browser"));
        assert!(back.is_on("app.files"));
        assert_eq!(back.off.len(), 1, "{:?}", back.off);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_size_is_real() {
        let dir = std::env::temp_dir().join(format!("aether-modules-size-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a")).unwrap();
        std::fs::write(dir.join("a").join("one.txt"), b"12345").unwrap();
        std::fs::write(dir.join("two.txt"), b"123").unwrap();
        assert_eq!(dir_bytes(&dir), 8);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
