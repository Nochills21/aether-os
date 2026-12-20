//! Organization branding colours: validation and the preset accents the
//! console offers. Branding is data an administrator chooses at runtime, not a
//! design token, so this is the one place besides `tokens.rs` and
//! `materials.rs` where a colour string or a constructed colour is expected.
//! `tests/test_shell_tokens.py` allows this module for that reason; widget code
//! still has to take every design colour from `design/theme.toml`.

use eframe::egui::Color32;

use crate::organization::Branding;

pub const DEFAULT_ACCENT: &str = "#c98a5a";
pub const COOL_ACCENT: &str = "#5a9ac9";
/// A deliberate low-contrast value used to prove branding validation refuses it.
pub const LOW_CONTRAST_ACCENT: &str = "#1b1d22";
pub const PRESETS: [&str; 5] = ["#c98a5a", "#5a9ac9", "#6fbf8f", "#b47ad1", "#c95a6e"];

// Preset accents offered by the Theme Studio and the Aether Hub. These are
// authoring data (a person picks one), not design tokens, so they live here
// with the branding presets rather than in widget code.
pub const STUDIO_EMBER: &str = "#d98b5f";
pub const STUDIO_STUDY: &str = "#8a5a2b";
pub const STUDIO_MINT: &str = "#6fae9a";
pub const STUDIO_VIOLET: &str = "#9b8ad9";
pub const HUB_DEFAULT_ACCENT: &str = "#b87333";
pub const HUB_ACCENTS: [&str; 5] = ["#b87333", "#6fae9a", "#9b8ad9", "#c96b6b", "#5f8fd6"];
/// Accent presets a person picks in Settings and the first-run wizard. The
/// first is the token file's own accent; picking it clears the override.
pub const DESKTOP_ACCENTS: [(&str, &str); 8] = [
    ("Violet", "#7C5CE8"),
    ("Copper", "#D18F5F"),
    ("Amber", "#E0A33A"),
    ("Moss", "#7FA65A"),
    ("Teal", "#3FA69B"),
    ("Sky", "#4C9BE8"),
    ("Rose", "#D9668C"),
    ("Graphite", "#9AA0A6"),
];

fn hex_color(value: &str) -> Option<Color32> {
    let hex = value.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

fn relative_luminance(color: Color32) -> f32 {
    fn channel(value: u8) -> f32 {
        let value = value as f32 / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    channel(color.r()) * 0.2126 + channel(color.g()) * 0.7152 + channel(color.b()) * 0.0722
}

fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let (first, second) = (relative_luminance(a), relative_luminance(b));
    let (high, low) = if first > second { (first, second) } else { (second, first) };
    (high + 0.05) / (low + 0.05)
}

/// Branding may change the accent, wallpaper and logo, but it must not make
/// Aether Flow unreadable. The accent is checked for a valid hex value and for
/// enough separation from the Aether Flow surface colour to stay visible.
pub fn branding_issues(branding: &Branding) -> Vec<String> {
    let mut issues = Vec::new();
    if branding.org_name.trim().is_empty() {
        issues.push("Organization name is empty; the personal Aether name is kept.".into());
    }
    match hex_color(&branding.accent) {
        Some(accent) => {
            let surface = Color32::from_rgb(20, 22, 26);
            if contrast_ratio(accent, surface) < 1.5 {
                issues.push("Accent is too close to the Aether Flow surface to be visible.".into());
            }
            let white = contrast_ratio(accent, Color32::from_rgb(255, 255, 255));
            let near_black = contrast_ratio(accent, surface);
            if white.max(near_black) < 3.0 {
                issues.push("No label colour reads clearly on this accent.".into());
            }
        }
        None => issues.push("Accent is not a six-digit hex colour; the Aether accent is kept.".into()),
    }
    if !branding.wallpaper.is_empty() && !branding.wallpaper.starts_with('/') {
        issues.push("Wallpaper must be an absolute path the image loader can read.".into());
    }
    issues
}
