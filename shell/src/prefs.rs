//! Persistent shell appearance and desktop state. Everything here is a user
//! choice that must outlive the process: glass mode, accessibility toggles,
//! dock placement and size, wallpaper and the optional clock widget. The file
//! is small, plain TOML in the per-user config directory and holds no secrets.

use std::path::{Path, PathBuf};

use crate::materials::GlassMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockPosition {
    Bottom,
    Top,
    Left,
    Right,
}

impl DockPosition {
    pub const ALL: [DockPosition; 4] = [DockPosition::Bottom, DockPosition::Top, DockPosition::Left, DockPosition::Right];
    pub fn key(self) -> &'static str {
        match self {
            DockPosition::Bottom => "bottom",
            DockPosition::Top => "top",
            DockPosition::Left => "left",
            DockPosition::Right => "right",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DockPosition::Bottom => "Bottom",
            DockPosition::Top => "Top",
            DockPosition::Left => "Left",
            DockPosition::Right => "Right",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == value.to_ascii_lowercase())
    }
    pub fn next(self) -> Self {
        match self {
            DockPosition::Bottom => DockPosition::Left,
            DockPosition::Left => DockPosition::Top,
            DockPosition::Top => DockPosition::Right,
            DockPosition::Right => DockPosition::Bottom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockStyle {
    Floating,
    Taskbar,
}

impl DockStyle {
    pub fn key(self) -> &'static str {
        match self {
            DockStyle::Floating => "floating",
            DockStyle::Taskbar => "taskbar",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DockStyle::Floating => "Floating",
            DockStyle::Taskbar => "Taskbar",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "floating" | "dock" => Some(DockStyle::Floating),
            "taskbar" | "full" => Some(DockStyle::Taskbar),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSize {
    Compact,
    Expanded,
}

impl DockSize {
    pub fn key(self) -> &'static str {
        match self {
            DockSize::Compact => "compact",
            DockSize::Expanded => "expanded",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DockSize::Compact => "Compact",
            DockSize::Expanded => "Expanded",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "compact" | "small" => Some(DockSize::Compact),
            "expanded" | "large" => Some(DockSize::Expanded),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wallpaper {
    Flow,
    Dusk,
    Meadow,
}

impl Wallpaper {
    pub const ALL: [Wallpaper; 3] = [Wallpaper::Flow, Wallpaper::Dusk, Wallpaper::Meadow];
    pub fn key(self) -> &'static str {
        match self {
            Wallpaper::Flow => "flow",
            Wallpaper::Dusk => "dusk",
            Wallpaper::Meadow => "meadow",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Wallpaper::Flow => "Aether Flow",
            Wallpaper::Dusk => "Copper Dusk",
            Wallpaper::Meadow => "Quiet Meadow",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.key() == value.to_ascii_lowercase())
    }
    pub fn next(self) -> Self {
        match self {
            Wallpaper::Flow => Wallpaper::Dusk,
            Wallpaper::Dusk => Wallpaper::Meadow,
            Wallpaper::Meadow => Wallpaper::Flow,
        }
    }
    pub fn index(self) -> usize {
        match self {
            Wallpaper::Flow => 0,
            Wallpaper::Dusk => 1,
            Wallpaper::Meadow => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub glass: GlassMode,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
    pub dock_position: DockPosition,
    pub dock_style: DockStyle,
    pub dock_size: DockSize,
    pub wallpaper: Wallpaper,
    pub show_shortcuts: bool,
    pub clock_widget: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            glass: crate::materials::host_recommendation(),
            reduce_transparency: false,
            high_contrast: false,
            dock_position: DockPosition::Bottom,
            dock_style: DockStyle::Floating,
            dock_size: DockSize::Expanded,
            wallpaper: Wallpaper::Flow,
            show_shortcuts: true,
            clock_widget: false,
        }
    }
}

#[derive(serde::Deserialize)]
struct File {
    #[serde(default)]
    glass: Option<String>,
    #[serde(rename = "reduce-transparency", default)]
    reduce_transparency: Option<bool>,
    #[serde(rename = "high-contrast", default)]
    high_contrast: Option<bool>,
    #[serde(rename = "dock-position", default)]
    dock_position: Option<String>,
    #[serde(rename = "dock-style", default)]
    dock_style: Option<String>,
    #[serde(rename = "dock-size", default)]
    dock_size: Option<String>,
    #[serde(default)]
    wallpaper: Option<String>,
    #[serde(rename = "show-shortcuts", default)]
    show_shortcuts: Option<bool>,
    #[serde(rename = "clock-widget", default)]
    clock_widget: Option<bool>,
}

/// Resolve the per-user state file. `--state` overrides it for tests and for
/// the capture/benchmark harnesses, which must not touch the real profile.
pub fn default_path() -> PathBuf {
    if let Ok(path) = std::env::var("AETHER_STATE_PATH") {
        if !path.is_empty() {
            return PathBuf::from(path);
        }
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("aether").join("shell.toml")
}

/// A missing file is normal (first run). A malformed file is reported and
/// ignored rather than blocking the desktop: appearance falls back to the
/// recommendation, and the next change rewrites a valid file.
pub fn load(path: &Path) -> Prefs {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Prefs::default(),
        Err(error) => {
            eprintln!("state: cannot read {}: {error}", path.display());
            return Prefs::default();
        }
    };
    let file: File = match toml::from_str(&source) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("state: ignoring malformed {}: {error}", path.display());
            return Prefs::default();
        }
    };
    let defaults = Prefs::default();
    Prefs {
        glass: file
            .glass
            .as_deref()
            .and_then(GlassMode::parse)
            .unwrap_or(defaults.glass),
        reduce_transparency: file.reduce_transparency.unwrap_or(false),
        high_contrast: file.high_contrast.unwrap_or(false),
        dock_position: file
            .dock_position
            .as_deref()
            .and_then(DockPosition::parse)
            .unwrap_or(defaults.dock_position),
        dock_style: file
            .dock_style
            .as_deref()
            .and_then(DockStyle::parse)
            .unwrap_or(defaults.dock_style),
        dock_size: file.dock_size.as_deref().and_then(DockSize::parse).unwrap_or(defaults.dock_size),
        wallpaper: file.wallpaper.as_deref().and_then(Wallpaper::parse).unwrap_or(defaults.wallpaper),
        show_shortcuts: file.show_shortcuts.unwrap_or(defaults.show_shortcuts),
        clock_widget: file.clock_widget.unwrap_or(defaults.clock_widget),
    }
}

pub fn save(path: &Path, prefs: &Prefs) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let body = format!(
        "# AetherOS shell state. Written by the shell when desktop settings change.\nschema = 1\nglass = \"{}\"\nreduce-transparency = {}\nhigh-contrast = {}\ndock-position = \"{}\"\ndock-style = \"{}\"\ndock-size = \"{}\"\nwallpaper = \"{}\"\nshow-shortcuts = {}\nclock-widget = {}\n",
        prefs.glass.key(),
        prefs.reduce_transparency,
        prefs.high_contrast,
        prefs.dock_position.key(),
        prefs.dock_style.key(),
        prefs.dock_size.key(),
        prefs.wallpaper.key(),
        prefs.show_shortcuts,
        prefs.clock_widget
    );
    let temp = path.with_extension("toml.tmp");
    std::fs::write(&temp, body).map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
    std::fs::rename(&temp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}
