//! Applying persisted desktop settings to the running system: theme and
//! accent, interface scale, displays, pointer, wallpaper picture and the
//! installed-application list. Settings sends `DesktopCmd`s here; every
//! change is saved before it is applied, and the result (or the reason it
//! could not be applied) is shown next to the control.

use std::path::PathBuf;
use std::time::Instant;

use eframe::egui;

use crate::app::ShellCore;
use crate::compositor::{self, Kind, OutputChange};
use crate::prefs::Pointer;
use crate::tokens::Mode;

#[derive(Clone, Debug, PartialEq)]
pub enum DesktopCmd {
    /// `None` is automatic.
    Scale(Option<f32>),
    Accent(Option<String>),
    Pointer(Pointer),
    TextScale(f32),
    OutputMode { output: String, width: u32, height: u32, refresh: Option<f32> },
    OutputTransform { output: String, transform: String },
    RefreshOutputs,
    CustomWallpaper(Option<PathBuf>),
    ClockWidget(bool),
    SystemWidget(bool),
    DesktopIcons(bool),
    PanelSeconds(bool),
    PanelBatteryPercent(bool),
    LaunchApp(String),
    /// Open one of Aether's own apps from the launcher and count the use.
    OpenShellApp(crate::app::WindowId),
    RescanApps,
    /// Output volume, 0..1, written to the default sink.
    Volume(f32),
    Mute(bool),
    CalendarWidget(bool),
    /// Toggle moving and removing widgets on the desktop.
    ArrangeWidgets,
    /// One of the accessibility switches: "focus", "targets", "underline".
    A11y(&'static str),
}

/// Accent colours offered in Settings and the first-run wizard.
pub use crate::branding::DESKTOP_ACCENTS as ACCENTS;

impl ShellCore {
    /// Called once at startup, after every saved file is read.
    pub fn apply_desktop_prefs(&mut self) {
        if self.args.mode.is_none() {
            if let Some(mode) = self.prefs.mode {
                self.set_mode(mode);
            }
        }
        self.apply_accent();
        if !self.args.capture.is_some() && self.args.capture_all.is_none() {
            self.app_usage = crate::apps::Usage::parse(&std::fs::read_to_string(self.config_path("app-usage.txt")).unwrap_or_default());
            // Read installed entries off the boot path; the first frame does
            // not wait for every .desktop file on the machine.
            self.start_app_scan();
            self.read_system_volume();
        }
        if self.compositor != Kind::Other {
            self.refresh_outputs();
            self.apply_scale();
            // labwc starts with the system defaults; the person's saved
            // pointer settings are written and loaded at every login.
            if self.compositor == Kind::Labwc {
                if let Err(why) = compositor::apply_input(&self.pointer_input()) {
                    eprintln!("pointer: {why}");
                }
            }
        }
    }

    pub fn apply_accent(&mut self) {
        let rgb = self.prefs.accent.as_deref().and_then(crate::prefs::parse_hex);
        if self.theme.accent != rgb {
            self.theme = self.theme.with_accent(rgb);
            // The built-in wallpapers are tinted with the accent.
            self.backdrops = [None, None, None, None, None, None];
        }
    }

    pub fn pointer_input(&self) -> compositor::Input {
        let p = &self.prefs.pointer;
        compositor::Input {
            speed: p.speed,
            flat: p.accel == crate::prefs::Accel::Flat,
            natural_scroll: p.natural_scroll,
            tap_to_click: p.tap_to_click,
            disable_while_typing: p.disable_while_typing,
            scroll_factor: p.scroll_factor,
            left_handed: p.left_handed,
            cursor_size: p.cursor_size,
            margin: self.window_margin(),
        }
    }

    /// The edges other applications' windows keep clear: the panel and the
    /// dock, in logical pixels.
    pub fn window_margin(&self) -> [u32; 4] {
        let panel = self.panel_height().round() as u32;
        let dock = (self.dock_thickness() + 18.0).round() as u32;
        match self.dock_position {
            crate::prefs::DockPosition::Bottom => [panel, 0, dock, 0],
            crate::prefs::DockPosition::Top => [panel + dock, 0, 0, 0],
            crate::prefs::DockPosition::Left => [panel, 0, 0, dock],
            crate::prefs::DockPosition::Right => [panel, dock, 0, 0],
        }
    }

    /// Rewrite the compositor's configuration (pointer, keys, margins) and
    /// ask it to reload. Only in a labwc session.
    pub fn sync_compositor(&mut self) {
        if self.compositor == Kind::Labwc {
            if let Err(why) = compositor::apply_input(&self.pointer_input()) {
                eprintln!("compositor: {why}");
            }
        }
    }

    pub fn refresh_outputs(&mut self) {
        self.outputs = compositor::outputs();
        if let Ok(list) = &self.outputs {
            self.auto_scale = list.iter().find(|o| o.enabled).map(compositor::auto_scale).unwrap_or(1.0);
        }
    }

    /// The scale in force: the person's choice, or the automatic one.
    pub fn effective_scale(&self) -> f32 {
        self.prefs.scale.unwrap_or(self.auto_scale)
    }

    /// Scale the whole output when the compositor can, so the pointer,
    /// other applications and the shell all agree. When it cannot (no
    /// output management, or a developer host), the shell zooms itself.
    pub fn apply_scale(&mut self) {
        // An explicit --scale on the command line (captures, QA) wins.
        if (self.args.pixels_per_point - 1.0).abs() > 0.01 {
            self.pixels_per_point = self.args.pixels_per_point;
            self.output_scaled = false;
            return;
        }
        let mut scaled_any = false;
        let mut error = None;
        if let Ok(list) = self.outputs.clone() {
            for output in list.iter().filter(|o| o.enabled) {
                let want = self.prefs.scale.unwrap_or_else(|| compositor::auto_scale(output));
                if (output.scale - want).abs() < 0.01 {
                    scaled_any = true;
                    continue;
                }
                match compositor::set_output(&output.name, &OutputChange::Scale(want)) {
                    Ok(()) => scaled_any = true,
                    Err(why) => error = Some(why),
                }
            }
        }
        self.output_scaled = scaled_any;
        if !scaled_any {
            self.pixels_per_point = self.effective_scale();
        }
        if let Some(why) = error {
            self.settings_note = Some((format!("The display kept its scale: {why}"), false));
        }
        self.refresh_outputs();
        self.fit_all_windows();
    }

    pub fn save_app_usage(&self) {
        if let Err(error) = std::fs::write(self.config_path("app-usage.txt"), self.app_usage.render()) {
            eprintln!("app usage: {error}");
        }
    }

    fn note(&mut self, text: impl Into<String>, ok: bool) {
        self.settings_note = Some((text.into(), ok));
    }

    pub fn desktop_cmd(&mut self, cmd: DesktopCmd) {
        match cmd {
            DesktopCmd::Scale(scale) => {
                self.prefs.scale = scale.map(crate::prefs::snap_scale);
                self.save_state();
                self.apply_scale();
                if self.settings_note.as_ref().map_or(true, |n| n.1) {
                    let s = self.effective_scale();
                    self.note(format!("Interface scale {:.0}%{}", s * 100.0, if scale.is_none() { " (automatic)" } else { "" }), true);
                }
            }
            DesktopCmd::Accent(accent) => {
                self.prefs.accent = accent.filter(|a| crate::prefs::parse_hex(a).is_some());
                self.apply_accent();
                self.save_state();
            }
            DesktopCmd::Pointer(mut pointer) => {
                pointer.clamp();
                self.prefs.pointer = pointer;
                self.save_state();
                match compositor::apply_input(&self.pointer_input()) {
                    Ok(msg) => self.note(msg, true),
                    Err(why) => self.note(why, false),
                }
            }
            DesktopCmd::TextScale(value) => {
                self.a11y.set_text_scale(value);
                self.text_scale = self.a11y.settings.text_scale;
                self.save_extras();
            }
            DesktopCmd::OutputMode { output, width, height, refresh } => {
                match compositor::set_output(&output, &OutputChange::Mode { width, height, refresh }) {
                    Ok(()) => self.note(format!("{output} now runs at {width} x {height}."), true),
                    Err(why) => self.note(format!("{output} refused {width} x {height}: {why}"), false),
                }
                self.refresh_outputs();
                self.apply_scale();
                self.fit_all_windows();
            }
            DesktopCmd::OutputTransform { output, transform } => {
                match compositor::set_output(&output, &OutputChange::Transform(transform.clone())) {
                    Ok(()) => self.note(format!("{output} rotated ({transform})."), true),
                    Err(why) => self.note(format!("{output} refused the rotation: {why}"), false),
                }
                self.refresh_outputs();
            }
            DesktopCmd::RefreshOutputs => {
                self.refresh_outputs();
                self.fit_all_windows();
                if let Err(why) = &self.outputs {
                    let why = why.clone();
                    self.note(why, false);
                }
            }
            DesktopCmd::CustomWallpaper(path) => {
                match &path {
                    Some(p) if load_picture(p).is_err() => {
                        let why = load_picture(p).err().unwrap_or_default();
                        self.note(why, false);
                        return;
                    }
                    _ => {}
                }
                self.prefs.custom_wallpaper = path;
                self.custom_backdrop = None;
                self.save_state();
            }
            DesktopCmd::ClockWidget(on) => {
                self.clock_widget = on;
                self.prefs.clock_widget = on;
                self.set_widget(crate::widgets_system::WidgetKind::Clock, on);
                self.save_state();
            }
            DesktopCmd::SystemWidget(on) => {
                self.prefs.system_widget = on;
                self.set_widget(crate::widgets_system::WidgetKind::Monitor, on);
                self.save_state();
            }
            DesktopCmd::DesktopIcons(on) => {
                self.show_shortcuts = on;
                self.save_state();
            }
            DesktopCmd::PanelSeconds(on) => {
                self.prefs.panel_seconds = on;
                self.save_state();
            }
            DesktopCmd::PanelBatteryPercent(on) => {
                self.prefs.panel_battery_percent = on;
                self.save_state();
            }
            DesktopCmd::LaunchApp(id) => {
                let Some(app) = self.apps.iter().find(|a| a.id == id).cloned() else {
                    self.toast = Some((format!("{id} is no longer installed."), Instant::now()));
                    return;
                };
                match crate::apps::launch(&app) {
                    Ok(_) => {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                        self.app_usage.record(&app.id, now);
                        self.save_app_usage();
                        self.toast = Some((format!("Opening {}...", app.name), Instant::now()));
                        self.launcher_open = false;
                    }
                    Err(why) => self.toast = Some((why, Instant::now())),
                }
            }
            DesktopCmd::OpenShellApp(id) => {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                self.app_usage.record(&format!("aether:{}", id.key()), now);
                self.save_app_usage();
                self.launcher_open = false;
                self.handle(crate::app::Cmd::Open(id));
            }
            DesktopCmd::RescanApps => self.apps = crate::apps::scan(),
            DesktopCmd::Volume(level) => self.set_desktop_volume(level, false),
            DesktopCmd::CalendarWidget(on) => self.set_widget(crate::widgets_system::WidgetKind::Calendar, on),
            DesktopCmd::ArrangeWidgets => {
                self.widgets.editing = !self.widgets.editing;
                self.widgets.selected = None;
                if !self.widgets.editing {
                    self.save_extras();
                }
            }
            DesktopCmd::A11y(field) => {
                if self.a11y.toggle(field) {
                    self.focus.always_visible = self.a11y.settings.always_show_focus;
                    self.save_extras();
                }
            }
            DesktopCmd::Mute(muted) => {
                let level = self.volume;
                self.set_desktop_volume(level, muted);
            }
        }
    }

    /// Show or hide the one widget of `kind` on the desktop.
    pub fn set_widget(&mut self, kind: crate::widgets_system::WidgetKind, on: bool) {
        let existing: Vec<u64> = self.widgets.items().iter().filter(|w| w.kind == kind).map(|w| w.id).collect();
        if on && existing.is_empty() {
            if self.widgets.add(kind).is_none() {
                self.note(format!("There is no room on the desktop for the {}. Remove a widget first.", kind.label().to_lowercase()), false);
            }
        } else if !on {
            for id in existing {
                self.widgets.remove(id);
            }
        }
        self.save_extras();
    }

    /// Read the real output level, so the panel and Settings show what the
    /// system plays at instead of a remembered number.
    pub fn read_system_volume(&mut self) {
        match crate::audio_center::read() {
            Ok(level) => {
                self.volume = level.level;
                self.audio.master = level.level;
                self.audio.muted = level.muted;
                self.audio.error = None;
            }
            Err(why) => self.audio.error = Some(why),
        }
    }

    /// Write the output level and mute state, then show what the system
    /// reports back.
    pub fn set_desktop_volume(&mut self, level: f32, muted: bool) {
        match crate::audio_center::apply(level.clamp(0.0, 1.0), muted) {
            Ok(read) => {
                self.volume = read.level;
                self.audio.master = read.level;
                self.audio.muted = read.muted;
                self.audio.error = None;
            }
            Err(why) => {
                self.audio.error = Some(why.clone());
                self.note(why, false);
            }
        }
    }

    /// The person's wallpaper picture as a texture, decoded at most once per
    /// path. `None` when there is no picture or it cannot be read.
    pub fn custom_backdrop(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        let path = self.prefs.custom_wallpaper.clone()?;
        if let Some((cached, tex)) = &self.custom_backdrop {
            if *cached == path {
                return Some(tex.clone());
            }
        }
        match load_picture(&path) {
            Ok(image) => {
                let tex = ctx.load_texture("aether-custom-wallpaper", image, egui::TextureOptions::LINEAR);
                self.custom_backdrop = Some((path, tex.clone()));
                Some(tex)
            }
            Err(why) => {
                eprintln!("wallpaper: {why}");
                self.prefs.custom_wallpaper = None;
                None
            }
        }
    }

    pub fn set_mode_saved(&mut self, mode: Mode) {
        self.set_mode(mode);
        self.prefs.mode = Some(mode);
        self.save_state();
    }
}

/// Decode a picture, scaled down to at most 3840 px wide so a camera photo
/// does not hold 100 MB of texture.
pub fn load_picture(path: &std::path::Path) -> Result<egui::ColorImage, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let image = image::load_from_memory(&bytes).map_err(|e| format!("{} is not a PNG or JPEG picture ({e})", path.display()))?;
    let image = if image.width() > 3840 { image.resize(3840, 3840 * image.height() / image.width(), image::imageops::FilterType::Triangle) } else { image };
    let rgba = image.to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

/// Pictures in the usual folders, for the wallpaper picker.
pub fn find_pictures() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
    let mut dirs = vec![home.join("Pictures"), home.join("Pictures/Wallpapers"), home.join("Downloads"), PathBuf::from("/usr/share/backgrounds"), PathBuf::from("/usr/share/wallpapers")];
    dirs.dedup();
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg")))
            .collect();
        files.sort();
        found.extend(files);
        if found.len() >= 48 {
            break;
        }
    }
    found.truncate(48);
    found
}

/// Texture coordinates that fill `rect` with a picture of `size` without
/// stretching it, cropping the overflow evenly ("cover").
pub fn cover_uv(size: [usize; 2], rect: egui::Rect) -> egui::Rect {
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let picture = w / h;
    let target = rect.width().max(1.0) / rect.height().max(1.0);
    if picture > target {
        let keep = target / picture;
        egui::Rect::from_min_max(egui::pos2((1.0 - keep) / 2.0, 0.0), egui::pos2((1.0 + keep) / 2.0, 1.0))
    } else {
        let keep = picture / target;
        egui::Rect::from_min_max(egui::pos2(0.0, (1.0 - keep) / 2.0), egui::pos2(1.0, (1.0 + keep) / 2.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_crops_the_long_side_only() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let wide = cover_uv([3200, 900], screen);
        assert!((wide.width() - 0.5).abs() < 1e-4 && (wide.height() - 1.0).abs() < 1e-4);
        assert!((wide.center().x - 0.5).abs() < 1e-4);
        let tall = cover_uv([900, 900], screen);
        assert!((tall.width() - 1.0).abs() < 1e-4 && (tall.height() - 0.5625).abs() < 1e-3);
    }
}

/// True when the system runs from the installation medium rather than a disk.
pub fn is_live_session() -> bool {
    static LIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LIVE.get_or_init(|| std::fs::read_to_string("/proc/cmdline").map(|c| c.split_whitespace().any(|w| w == "boot=live")).unwrap_or(false))
}
