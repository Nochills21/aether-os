//! The runtime theme. `design/theme.toml` is the only place a colour, a size, a
//! radius or a duration is allowed to be written down; this module parses it and
//! hands the shell typed values. Widget code never hardcodes presentation values.

use eframe::egui::Color32;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct Fonts {
    pub ui: String,
    #[serde(rename = "ui-fallback")]
    pub ui_fallback: String,
    pub mono: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TypeScale {
    pub scale: Vec<f32>,
    pub body: f32,
    #[serde(rename = "body-line")]
    pub body_line: f32,
    pub caption: f32,
    pub meta: f32,
    #[serde(rename = "window-title")]
    pub window_title: f32,
    pub heading: f32,
    pub section: f32,
    pub display: f32,
    pub weights: Vec<u16>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Spacing {
    pub unit: f32,
    pub scale: Vec<f32>,
    pub gutter: f32,
    #[serde(rename = "window-padding")]
    pub window_padding: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Radii {
    pub none: f32,
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub full: f32,
    pub component: HashMap<String, f32>,
}

impl Radii {
    /// Component radii come from the token map, never from a literal at a call site.
    pub fn component(&self, class: &str) -> f32 {
        *self
            .component
            .get(class)
            .unwrap_or_else(|| panic!("theme.toml has no radii.component.{class}"))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Motion {
    #[serde(rename = "instant-ms")]
    pub instant_ms: f32,
    #[serde(rename = "fast-ms")]
    pub fast_ms: f32,
    #[serde(rename = "base-ms")]
    pub base_ms: f32,
    #[serde(rename = "slow-ms")]
    pub slow_ms: f32,
    pub easing: String,
    #[serde(rename = "reduced-motion")]
    pub reduced_motion: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Effects {
    #[serde(rename = "max-blur-px")]
    pub max_blur_px: f32,
    pub translucency: String,
    #[serde(rename = "shadow-max-px")]
    pub shadow_max_px: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Interaction {
    #[serde(rename = "focus-ring-width")]
    pub focus_ring_width: f32,
    #[serde(rename = "focus-ring-offset")]
    pub focus_ring_offset: f32,
    #[serde(rename = "tooltip-delay-ms")]
    pub tooltip_delay_ms: f32,
    #[serde(rename = "tooltip-hide-ms")]
    pub tooltip_hide_ms: f32,
    #[serde(rename = "hover-delay-ms")]
    pub hover_delay_ms: f32,
    #[serde(rename = "scrollbar-width")]
    pub scrollbar_width: f32,
    #[serde(rename = "scrollbar-min-thumb")]
    pub scrollbar_min_thumb: f32,
    #[serde(rename = "double-click-ms")]
    pub double_click_ms: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Palette {
    #[serde(flatten)]
    pub colors: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Document {
    pub schema: u32,
    pub name: String,
    pub version: String,
    pub fonts: Fonts,
    #[serde(rename = "type")]
    pub typ: TypeScale,
    pub spacing: Spacing,
    pub radii: Radii,
    pub motion: Motion,
    pub effects: Effects,
    pub interaction: Interaction,
    pub palette: HashMap<String, Palette>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

impl Mode {
    pub fn other(self) -> Self {
        match self {
            Mode::Dark => Mode::Light,
            Mode::Light => Mode::Dark,
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Mode::Dark => "dark",
            Mode::Light => "light",
        }
    }
}

/// Resolved colours for one mode. Missing keys are a hard error at load time, so
/// a renamed token cannot silently fall back to a default grey.
#[derive(Debug, Clone)]
pub struct Colors {
    map: HashMap<String, Color32>,
}

impl Colors {
    pub fn get(&self, key: &str) -> Color32 {
        *self
            .map
            .get(key)
            .unwrap_or_else(|| panic!("theme.toml palette is missing '{key}'"))
    }
    /// Every resolved colour, sorted by token name. Used by `--dump-theme` so a
    /// test can prove the running theme still matches the file.
    pub fn named(&self) -> Vec<(String, Color32)> {
        let mut pairs: Vec<(String, Color32)> = self.map.iter().map(|(k, v)| (k.clone(), *v)).collect();
        pairs.sort_by(|a, b| a.0.cmp(&b.0));
        pairs
    }

    /// Replace one resolved token. The Theme Studio uses this so an accent
    /// reaches every surface at once instead of each screen keeping a copy.
    pub fn set(&mut self, key: &str, value: Color32) {
        self.map.insert(key.to_string(), value);
    }

    pub fn surface(&self, level: u8) -> Color32 {
        self.get(&format!("surface-{level}"))
    }
    pub fn text_primary(&self) -> Color32 {
        self.get("text-primary")
    }
    pub fn text_secondary(&self) -> Color32 {
        self.get("text-secondary")
    }
    pub fn text_tertiary(&self) -> Color32 {
        self.get("text-tertiary")
    }
    pub fn text_disabled(&self) -> Color32 {
        self.get("text-disabled")
    }
    pub fn accent(&self) -> Color32 {
        self.get("accent")
    }
    pub fn accent_hover(&self) -> Color32 {
        self.get("accent-hover")
    }
    pub fn accent_muted(&self) -> Color32 {
        self.get("accent-muted")
    }
    pub fn on_accent(&self) -> Color32 {
        self.get("on-accent")
    }
    pub fn selection(&self) -> Color32 {
        self.get("selection")
    }
    pub fn border_subtle(&self) -> Color32 {
        self.get("border-subtle")
    }
    pub fn border_strong(&self) -> Color32 {
        self.get("border-strong")
    }
    pub fn focus_ring(&self) -> Color32 {
        self.get("focus-ring")
    }
    pub fn danger(&self) -> Color32 {
        self.get("danger")
    }
    pub fn success(&self) -> Color32 {
        self.get("success")
    }
    pub fn warning(&self) -> Color32 {
        self.get("warning")
    }
    pub fn info(&self) -> Color32 {
        self.get("info")
    }
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub doc: Document,
    pub mode: Mode,
    pub colors: Colors,
    pub path: PathBuf,
    pub source: String,
    /// An accent the person chose in Settings. It replaces the token file's
    /// accent family in both appearances; `None` keeps the tokens.
    pub accent: Option<[u8; 3]>,
}

impl Theme {
    pub fn load(path: &Path) -> Result<Self, String> {
        let source = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let doc: Document = toml::from_str(&source)
            .map_err(|e| format!("cannot parse {}: {e}", path.display()))?;
        Self::from_document(doc, source, path.to_path_buf(), Mode::Dark)
    }

    pub fn from_document(doc: Document, source: String, path: PathBuf, mode: Mode) -> Result<Self, String> {
        let colors = Self::resolve(&doc, mode)?;
        Ok(Self { doc, mode, colors, path, source, accent: None })
    }

    fn resolve(doc: &Document, mode: Mode) -> Result<Colors, String> {
        let palette = doc
            .palette
            .get(mode.key())
            .ok_or_else(|| format!("theme.toml has no [palette.{}]", mode.key()))?;
        let mut map = HashMap::new();
        for (name, value) in &palette.colors {
            let color = parse_hex(value)
                .ok_or_else(|| format!("palette.{}: '{name}' is not #RRGGBB ({value})", mode.key()))?;
            map.insert(name.clone(), color);
        }
        let colors = Colors { map };
        // Touch the tokens the shell relies on so a rename fails at load, not at paint.
        for key in [
            "surface-0", "surface-1", "surface-2", "surface-3", "surface-4",
            "text-primary", "text-secondary", "text-tertiary", "text-disabled",
            "accent", "accent-hover", "accent-muted", "on-accent", "selection",
            "border-subtle", "border-strong", "focus-ring",
            "danger", "success", "warning", "info",
        ] {
            colors.get(key);
        }
        Ok(colors)
    }

    pub fn with_mode(&self, mode: Mode) -> Self {
        let mut colors = Self::resolve(&self.doc, mode).expect("palette resolves");
        if let Some(rgb) = self.accent {
            Self::apply_accent(&mut colors, mode, rgb);
        }
        Self { mode, colors, ..self.clone() }
    }

    /// The same theme with another accent (or the token accent for `None`).
    pub fn with_accent(&self, accent: Option<[u8; 3]>) -> Self {
        Self { accent, ..self.clone() }.with_mode(self.mode)
    }

    /// Derive the accent family from one colour: hover is a step lighter in
    /// dark mode and darker in light mode, muted is a low-alpha tint over the
    /// ground, and text on the accent is black or white, whichever reads.
    fn apply_accent(colors: &mut Colors, mode: Mode, [r, g, b]: [u8; 3]) {
        let mix = |c: u8, toward: u8, t: f32| (c as f32 + (toward as f32 - c as f32) * t).round() as u8;
        let base = Color32::from_rgb(r, g, b);
        let (hover, muted) = match mode {
            Mode::Dark => (
                Color32::from_rgb(mix(r, 255, 0.18), mix(g, 255, 0.18), mix(b, 255, 0.18)),
                Color32::from_rgb(mix(r, 20, 0.78), mix(g, 20, 0.78), mix(b, 20, 0.78)),
            ),
            Mode::Light => (
                Color32::from_rgb(mix(r, 0, 0.18), mix(g, 0, 0.18), mix(b, 0, 0.18)),
                Color32::from_rgb(mix(r, 250, 0.80), mix(g, 250, 0.80), mix(b, 250, 0.80)),
            ),
        };
        let luminance = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
        let on = if luminance > 140.0 { Color32::from_rgb(20, 16, 12) } else { Color32::WHITE };
        colors.map.insert("accent".into(), base);
        colors.map.insert("accent-hover".into(), hover);
        colors.map.insert("accent-muted".into(), muted);
        colors.map.insert("on-accent".into(), on);
        colors.map.insert("focus-ring".into(), base);
        colors.map.insert("selection".into(), Color32::from_rgba_unmultiplied(r, g, b, 90));
    }

    pub fn reload(&self) -> Result<Self, String> {
        let fresh = Theme::load(&self.path)?;
        Ok(Theme { accent: self.accent, ..fresh }.with_mode(self.mode))
    }

    pub fn typ(&self) -> &TypeScale {
        &self.doc.typ
    }
    pub fn space(&self) -> &Spacing {
        &self.doc.spacing
    }
    pub fn radii(&self) -> &Radii {
        &self.doc.radii
    }
    pub fn motion(&self) -> &Motion {
        &self.doc.motion
    }
    pub fn interaction(&self) -> &Interaction {
        &self.doc.interaction
    }

    /// A duration in seconds, zero when reduced motion is on. Every transition in
    /// the shell asks this, so the setting cannot be half-applied.
    pub fn duration(&self, ms: f32, reduced: bool) -> f32 {
        if reduced {
            0.0
        } else {
            ms / 1000.0
        }
    }
}

pub fn parse_hex(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

/// Where the shell looks for its tokens. An explicit flag wins; otherwise the
/// working directory, then the two parents of the executable (a `target/release`
/// build sits two levels inside the source tree).
pub fn locate_tokens(explicit: Option<&str>) -> Result<PathBuf, String> {
    if let Some(path) = explicit {
        let p = PathBuf::from(path);
        return p
            .canonicalize()
            .map_err(|e| format!("--tokens {path}: {e}"));
    }
    if let Ok(path) = std::env::var("AETHER_THEME") {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Ok(p);
        }
    }
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("design/theme.toml"));
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent().map(Path::to_path_buf);
        for _ in 0..4 {
            if let Some(d) = dir {
                candidates.push(d.join("design/theme.toml"));
                dir = d.parent().map(Path::to_path_buf);
            }
        }
    }
    for candidate in candidates {
        if candidate.is_file() {
            return candidate.canonicalize().map_err(|e| e.to_string());
        }
    }
    Err("design/theme.toml not found; pass --tokens <path>".into())
}

/// Parse a `#rrggbb` colour. The one parser shared by the token file, the
/// theme editor and branding validation.
pub fn parse_hex_color(text: &str) -> Option<Color32> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 {
        return None;
    }
    let value = u32::from_str_radix(text, 16).ok()?;
    Some(Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

pub fn format_hex_color(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

pub fn mix_color(a: Color32, b: Color32, amount: f32) -> Color32 {
    let mix = |x: u8, y: u8| {
        (x as f32 * (1.0 - amount) + y as f32 * amount).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

pub fn color_luminance(color: Color32) -> f32 {
    (0.2126 * color.r() as f32 + 0.7152 * color.g() as f32 + 0.0722 * color.b() as f32) / 255.0
}

/// A readable foreground for text drawn on `background`.
pub fn on_color(background: Color32) -> Color32 {
    if color_luminance(background) > 0.55 {
        Color32::from_rgb(18, 18, 20)
    } else {
        Color32::WHITE
    }
}

/// Contrast ratio for the running palette, used by `--audit` and the tests.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    let la = 0.2126 * channel(a.r()) + 0.7152 * channel(a.g()) + 0.0722 * channel(a.b());
    let lb = 0.2126 * channel(b.r()) + 0.7152 * channel(b.g()) + 0.0722 * channel(b.b());
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Theme {
        let source = include_str!("../../design/theme.toml").to_string();
        let doc: Document = toml::from_str(&source).expect("theme.toml parses");
        Theme::from_document(doc, source, PathBuf::from("design/theme.toml"), Mode::Dark).unwrap()
    }

    #[test]
    fn both_palettes_define_the_same_tokens() {
        let theme = doc();
        let dark = &theme.doc.palette["dark"].colors;
        let light = &theme.doc.palette["light"].colors;
        assert_eq!(dark.len(), light.len(), "palette key sets differ");
        for key in dark.keys() {
            assert!(light.contains_key(key), "light palette is missing {key}");
        }
    }

    #[test]
    fn component_radii_come_from_the_scale() {
        let theme = doc();
        let scale = [
            theme.radii().none,
            theme.radii().xs,
            theme.radii().sm,
            theme.radii().md,
            theme.radii().lg,
            theme.radii().full,
        ];
        for (name, value) in &theme.radii().component {
            assert!(
                scale.contains(value),
                "radii.component.{name} = {value} is not on the closed scale"
            );
        }
    }

    #[test]
    fn type_ramp_is_ascending_and_above_the_floor() {
        let theme = doc();
        let mut previous = 0.0;
        for size in &theme.typ().scale {
            assert!(*size >= 12.0, "type.scale contains {size} below the 12 px floor");
            assert!(*size > previous, "type.scale is not strictly ascending");
            previous = *size;
        }
        assert!(theme.typ().body >= 12.0);
        assert!(theme.typ().body_line > theme.typ().body);
    }

    #[test]
    fn body_text_meets_aa_in_both_modes() {
        let theme = doc();
        let dark = theme.colors.clone();
        let light = theme.with_mode(Mode::Light).colors;
        for colors in [dark, light] {
            for level in 0..=4u8 {
                let ratio = contrast(colors.text_primary(), colors.surface(level));
                assert!(ratio >= 4.5, "text-primary on surface-{level} is {ratio:.2}:1");
            }
            let ratio = contrast(colors.text_secondary(), colors.surface(0));
            assert!(ratio >= 4.5, "text-secondary on surface-0 is {ratio:.2}:1");
        }
    }

    #[test]
    fn focus_ring_meets_non_text_contrast() {
        let theme = doc();
        for mode in [Mode::Dark, Mode::Light] {
            let colors = theme.with_mode(mode).colors;
            for level in 0..=4u8 {
                let ratio = contrast(colors.focus_ring(), colors.surface(level));
                assert!(
                    ratio >= 3.0,
                    "focus ring on surface-{level} in {} is {ratio:.2}:1",
                    mode.key()
                );
            }
        }
    }
}
