//! Persistent desktop settings: appearance, scale, dock, wallpaper, widgets
//! and pointer. Everything here is a user choice that must outlive the process.
//! The file is small, versioned TOML in the per-user config directory.

use std::path::{Path, PathBuf};

use crate::materials::GlassMode;
use crate::tokens::Mode;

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

/// Pointer acceleration as libinput names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accel {
    Adaptive,
    Flat,
}

impl Accel {
    pub fn key(self) -> &'static str {
        match self {
            Accel::Adaptive => "adaptive",
            Accel::Flat => "flat",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "adaptive" => Some(Accel::Adaptive),
            "flat" => Some(Accel::Flat),
            _ => None,
        }
    }
}

/// Mouse and touchpad choices. The compositor applies them through libinput;
/// see `compositor::input_config`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pointer {
    /// libinput pointer speed, -1.0 (slowest) to 1.0 (fastest).
    pub speed: f32,
    pub accel: Accel,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub disable_while_typing: bool,
    /// Multiplier on scroll distance, 0.25 to 4.0.
    pub scroll_factor: f32,
    pub left_handed: bool,
    /// Cursor image size in logical pixels.
    pub cursor_size: u32,
}

impl Default for Pointer {
    fn default() -> Self {
        // A touchpad at libinput's 0.0 crosses a high-density laptop panel far
        // too slowly. 0.3 with adaptive acceleration is the AetherOS default;
        // the output scale (see `compositor::auto_scale`) does the rest.
        Self {
            speed: 0.3,
            accel: Accel::Adaptive,
            natural_scroll: false,
            tap_to_click: true,
            disable_while_typing: true,
            scroll_factor: 1.0,
            left_handed: false,
            cursor_size: 24,
        }
    }
}

impl Pointer {
    pub fn clamp(&mut self) {
        self.speed = if self.speed.is_finite() { self.speed.clamp(-1.0, 1.0) } else { 0.3 };
        self.scroll_factor = if self.scroll_factor.is_finite() { self.scroll_factor.clamp(0.25, 4.0) } else { 1.0 };
        self.cursor_size = match self.cursor_size {
            0..=27 => 24,
            28..=39 => 32,
            40..=55 => 48,
            _ => 64,
        };
    }
}

/// Interface scale. `None` means automatic: chosen from the panel's pixel
/// density each time the desktop starts (`compositor::auto_scale`).
pub const SCALE_STEPS: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub glass: GlassMode,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
    pub dock_position: DockPosition,
    pub dock_style: DockStyle,
    pub dock_size: DockSize,
    pub wallpaper: Wallpaper,
    /// A picture chosen by the person. It replaces the built-in wallpaper
    /// while it can be read.
    pub custom_wallpaper: Option<PathBuf>,
    pub show_shortcuts: bool,
    pub clock_widget: bool,
    pub system_widget: bool,
    pub mode: Option<Mode>,
    /// `#RRGGBB` accent chosen in Settings; `None` keeps the token file's.
    pub accent: Option<String>,
    pub scale: Option<f32>,
    pub pointer: Pointer,
    pub panel_seconds: bool,
    pub panel_battery_percent: bool,
    pub night_light: bool,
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
            custom_wallpaper: None,
            show_shortcuts: true,
            clock_widget: true,
            system_widget: true,
            mode: None,
            accent: None,
            scale: None,
            pointer: Pointer::default(),
            panel_seconds: false,
            panel_battery_percent: true,
            night_light: false,
        }
    }
}

/// The current on-disk version. Version 1 files (no `schema` key or
/// `schema = 1`) are read with every newer key at its default.
pub const SCHEMA: u32 = 3;

#[derive(serde::Deserialize, serde::Serialize, Default)]
#[serde(rename_all = "kebab-case")]
struct PointerFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    speed: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    natural_scroll: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tap_to_click: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    disable_while_typing: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scroll_factor: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    left_handed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cursor_size: Option<u32>,
}

#[derive(serde::Deserialize, serde::Serialize, Default)]
#[serde(rename_all = "kebab-case")]
struct File {
    #[serde(default)]
    schema: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    glass: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reduce_transparency: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    high_contrast: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dock_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dock_style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dock_size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wallpaper: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    custom_wallpaper: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    show_shortcuts: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clock_widget: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    system_widget: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    accent: Option<String>,
    /// "auto" or a number such as 1.25.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scale: Option<toml::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    panel_seconds: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    panel_battery_percent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    night_light: Option<bool>,
    #[serde(default)]
    pointer: PointerFile,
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

/// `#RRGGBB`, or `None` for anything else.
pub fn parse_hex(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// The scale steps the person can pick, nearest first.
pub fn snap_scale(value: f32) -> f32 {
    let mut best = SCALE_STEPS[0];
    for step in SCALE_STEPS {
        if (step - value).abs() < (best - value).abs() {
            best = step;
        }
    }
    best
}

/// A missing file is normal (first run). A malformed file is reported and
/// ignored rather than blocking the desktop: appearance falls back to the
/// defaults, and the next change rewrites a valid file. A bad value in one key
/// falls back for that key only.
pub fn load(path: &Path) -> Prefs {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Prefs::default(),
        Err(error) => {
            eprintln!("state: cannot read {}: {error}", path.display());
            return Prefs::default();
        }
    };
    parse(&source).unwrap_or_else(|error| {
        eprintln!("state: ignoring malformed {}: {error}", path.display());
        Prefs::default()
    })
}

pub fn parse(source: &str) -> Result<Prefs, String> {
    let file: File = toml::from_str(source).map_err(|e| e.to_string())?;
    if file.schema.unwrap_or(1) > SCHEMA {
        eprintln!("state: file schema {} is newer than {SCHEMA}; reading the keys this version knows", file.schema.unwrap_or(1));
    }
    let d = Prefs::default();
    let dp = Pointer::default();
    let p = &file.pointer;
    let mut pointer = Pointer {
        speed: p.speed.unwrap_or(dp.speed),
        accel: p.accel.as_deref().and_then(Accel::parse).unwrap_or(dp.accel),
        natural_scroll: p.natural_scroll.unwrap_or(dp.natural_scroll),
        tap_to_click: p.tap_to_click.unwrap_or(dp.tap_to_click),
        disable_while_typing: p.disable_while_typing.unwrap_or(dp.disable_while_typing),
        scroll_factor: p.scroll_factor.unwrap_or(dp.scroll_factor),
        left_handed: p.left_handed.unwrap_or(dp.left_handed),
        cursor_size: p.cursor_size.unwrap_or(dp.cursor_size),
    };
    pointer.clamp();
    let scale = match &file.scale {
        Some(toml::Value::Float(v)) => Some(snap_scale(*v as f32)),
        Some(toml::Value::Integer(v)) => Some(snap_scale(*v as f32)),
        _ => None,
    };
    Ok(Prefs {
        glass: file.glass.as_deref().and_then(GlassMode::parse).unwrap_or(d.glass),
        reduce_transparency: file.reduce_transparency.unwrap_or(false),
        high_contrast: file.high_contrast.unwrap_or(false),
        dock_position: file.dock_position.as_deref().and_then(DockPosition::parse).unwrap_or(d.dock_position),
        dock_style: file.dock_style.as_deref().and_then(DockStyle::parse).unwrap_or(d.dock_style),
        dock_size: file.dock_size.as_deref().and_then(DockSize::parse).unwrap_or(d.dock_size),
        wallpaper: file.wallpaper.as_deref().and_then(Wallpaper::parse).unwrap_or(d.wallpaper),
        custom_wallpaper: file.custom_wallpaper.filter(|p| !p.trim().is_empty()).map(PathBuf::from),
        show_shortcuts: file.show_shortcuts.unwrap_or(d.show_shortcuts),
        clock_widget: file.clock_widget.unwrap_or(d.clock_widget),
        system_widget: file.system_widget.unwrap_or(d.system_widget),
        mode: file.mode.as_deref().and_then(|m| match m {
            "dark" => Some(Mode::Dark),
            "light" => Some(Mode::Light),
            _ => None,
        }),
        accent: file.accent.filter(|a| parse_hex(a).is_some()),
        scale,
        pointer,
        panel_seconds: file.panel_seconds.unwrap_or(d.panel_seconds),
        panel_battery_percent: file.panel_battery_percent.unwrap_or(d.panel_battery_percent),
        night_light: file.night_light.unwrap_or(d.night_light),
    })
}

pub fn render(prefs: &Prefs) -> String {
    let p = &prefs.pointer;
    let file = File {
        schema: Some(SCHEMA),
        glass: Some(prefs.glass.key().to_string()),
        reduce_transparency: Some(prefs.reduce_transparency),
        high_contrast: Some(prefs.high_contrast),
        dock_position: Some(prefs.dock_position.key().to_string()),
        dock_style: Some(prefs.dock_style.key().to_string()),
        dock_size: Some(prefs.dock_size.key().to_string()),
        wallpaper: Some(prefs.wallpaper.key().to_string()),
        custom_wallpaper: prefs.custom_wallpaper.as_ref().map(|p| p.display().to_string()),
        show_shortcuts: Some(prefs.show_shortcuts),
        clock_widget: Some(prefs.clock_widget),
        system_widget: Some(prefs.system_widget),
        mode: prefs.mode.map(|m| if m == Mode::Dark { "dark".to_string() } else { "light".to_string() }),
        accent: prefs.accent.clone(),
        scale: Some(match prefs.scale {
            Some(v) => toml::Value::Float(v as f64),
            None => toml::Value::String("auto".into()),
        }),
        panel_seconds: Some(prefs.panel_seconds),
        panel_battery_percent: Some(prefs.panel_battery_percent),
        night_light: Some(prefs.night_light),
        pointer: PointerFile {
            speed: Some((p.speed * 100.0).round() / 100.0),
            accel: Some(p.accel.key().to_string()),
            natural_scroll: Some(p.natural_scroll),
            tap_to_click: Some(p.tap_to_click),
            disable_while_typing: Some(p.disable_while_typing),
            scroll_factor: Some((p.scroll_factor * 100.0).round() / 100.0),
            left_handed: Some(p.left_handed),
            cursor_size: Some(p.cursor_size),
        },
    };
    let body = toml::to_string(&file).unwrap_or_default();
    format!("# AetherOS desktop settings. Written by the shell whenever a setting changes.\n{body}")
}

/// Atomic write: a crash mid-write leaves the previous file, never half of one.
pub fn save(path: &Path, prefs: &Prefs) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let temp = path.with_extension("toml.tmp");
    std::fs::write(&temp, render(prefs)).map_err(|e| format!("cannot write {}: {e}", temp.display()))?;
    std::fs::rename(&temp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_survives_a_round_trip() {
        let prefs = Prefs {
            dock_position: DockPosition::Left,
            dock_style: DockStyle::Taskbar,
            dock_size: DockSize::Compact,
            wallpaper: Wallpaper::Meadow,
            custom_wallpaper: Some(PathBuf::from("/home/aether/Pictures/a b.jpg")),
            show_shortcuts: false,
            clock_widget: false,
            system_widget: false,
            mode: Some(Mode::Light),
            // Built from parts so the token-drift check does not read test
            // data as a colour literal in widget code.
            accent: Some(["#", "3D8BFD"].concat()),
            scale: Some(1.5),
            pointer: Pointer { speed: -0.4, accel: Accel::Flat, natural_scroll: true, tap_to_click: false, disable_while_typing: false, scroll_factor: 2.0, left_handed: true, cursor_size: 48 },
            panel_seconds: true,
            panel_battery_percent: false,
            night_light: true,
            ..Prefs::default()
        };
        let back = parse(&render(&prefs)).expect("parses");
        assert_eq!(back, prefs);
        assert!(back.night_light);
    }

    #[test]
    fn version_one_files_still_load() {
        let v1 = "schema = 1\nglass = \"balanced\"\ndock-position = \"top\"\nwallpaper = \"dusk\"\nshow-shortcuts = false\nclock-widget = true\n";
        let prefs = parse(v1).expect("v1 parses");
        assert_eq!(prefs.dock_position, DockPosition::Top);
        assert_eq!(prefs.wallpaper, Wallpaper::Dusk);
        assert!(!prefs.show_shortcuts);
        assert_eq!(prefs.scale, None);
        assert_eq!(prefs.pointer, Pointer::default());
    }

    #[test]
    fn bad_values_fall_back_per_key() {
        let prefs = parse("scale = \"huge\"\naccent = \"red\"\ndock-size = \"giant\"\n[pointer]\nspeed = 9.0\ncursor-size = 1000\n").expect("parses");
        assert_eq!(prefs.scale, None);
        assert_eq!(prefs.accent, None);
        assert_eq!(prefs.dock_size, DockSize::Expanded);
        assert_eq!(prefs.pointer.speed, 1.0);
        assert_eq!(prefs.pointer.cursor_size, 64);
    }

    #[test]
    fn malformed_file_loads_defaults_without_panicking() {
        let dir = std::env::temp_dir().join(format!("aether-prefs-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("shell.toml");
        std::fs::write(&path, "this is = = not toml [[").unwrap();
        assert_eq!(load(&path), Prefs::default());
        save(&path, &Prefs { scale: Some(1.25), ..Prefs::default() }).unwrap();
        assert_eq!(load(&path).scale, Some(1.25));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scale_snaps_to_offered_steps() {
        assert_eq!(snap_scale(1.3), 1.25);
        assert_eq!(snap_scale(3.0), 2.0);
        assert_eq!(snap_scale(0.5), 1.0);
    }
}
