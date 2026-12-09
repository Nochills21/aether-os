//! Theme Studio (mission 44).
//!
//! A recipe is a small set of choices — appearance, accent, corner scale, type
//! scale and motion — applied to the one shared token document. Every surface
//! reads that document, so a change here reaches the whole shell without any
//! application restyling itself.

use eframe::egui::Color32;

use crate::tokens::{Mode, Theme};

#[derive(Clone, Debug, PartialEq)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub builtin: bool,
    /// "dark" or "light".
    pub mode: String,
    /// Accent colour as `#RRGGBB`.
    pub accent: String,
    /// Multiplier for corner radii, 0.0–2.0.
    pub radius_scale: f32,
    /// Multiplier for type sizes, 0.85–1.4.
    pub text_scale: f32,
    pub motion: bool,
    /// Wallpaper key: flow, dusk or meadow.
    pub wallpaper: String,
}

impl Recipe {
    fn new(id: &str, name: &str, mode: &str, accent: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            builtin: true,
            mode: mode.into(),
            accent: accent.into(),
            radius_scale: 1.0,
            text_scale: 1.0,
            motion: true,
            wallpaper: "flow".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Studio {
    recipes: Vec<Recipe>,
    active: String,
    base: Theme,
    pub notice: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    pub recipe: String,
    pub name: String,
    pub text_scale: f32,
    pub motion: bool,
    pub wallpaper: String,
    pub changed: Vec<String>,
}

impl Studio {
    pub fn new(base: Theme) -> Self {
        let accent = format_color(base.colors.accent());
        let recipes = vec![
            Recipe::new("quiet", "Copper Quiet", "dark", &accent),
            Recipe { wallpaper: "dusk".into(), accent: "#d98b5f".into(), ..Recipe::new("ember", "Ember Night", "dark", "#d98b5f") },
            Recipe { mode: "light".into(), wallpaper: "meadow".into(), accent: "#8a5a2b".into(), ..Recipe::new("study", "Slate Study", "light", "#8a5a2b") },
            Recipe { accent: "#6fae9a".into(), radius_scale: 1.4, ..Recipe::new("mint", "Mint Workshop", "dark", "#6fae9a") },
            Recipe { accent: "#9b8ad9".into(), text_scale: 1.1, ..Recipe::new("violet", "Violet Draft", "dark", "#9b8ad9") },
        ];
        Self { active: "quiet".into(), recipes, base, notice: None }
    }

    pub fn recipes(&self) -> &[Recipe] {
        &self.recipes
    }

    pub fn active(&self) -> &Recipe {
        let id = self.active.clone();
        self.recipes.iter().find(|recipe| recipe.id == id).unwrap_or(&self.recipes[0])
    }

    pub fn base(&self) -> &Theme {
        &self.base
    }

    pub fn create(&mut self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A theme needs a name.".into());
        }
        let mut recipe = self.active().clone();
        recipe.id = crate::focus::slug(name);
        if self.recipes.iter().any(|existing| existing.id == recipe.id) {
            return Err(format!("\"{name}\" already exists."));
        }
        recipe.name = name.chars().take(32).collect();
        recipe.builtin = false;
        self.recipes.push(recipe.clone());
        self.active = recipe.id.clone();
        Ok(recipe.id)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let builtin = self.recipes.iter().find(|recipe| recipe.id == id).map(|recipe| recipe.builtin).unwrap_or(true);
        if builtin {
            return false;
        }
        let before = self.recipes.len();
        self.recipes.retain(|recipe| recipe.id != id);
        if self.active == id {
            self.active = "quiet".into();
        }
        before != self.recipes.len()
    }

    pub fn edit(&mut self, id: &str) -> Option<&mut Recipe> {
        self.recipes.iter_mut().find(|recipe| recipe.id == id)
    }

    pub fn set_accent(&mut self, value: &str) -> Result<(), String> {
        let normalized = parse_color(value).ok_or_else(|| "Use a colour like #b87333.".to_string())?;
        match self.edit(&self.active.clone()) {
            Some(recipe) => {
                recipe.accent = format_color(normalized);
                Ok(())
            }
            None => Err("That theme is gone.".into()),
        }
    }

    pub fn cycle_mode(&mut self) {
        let id = self.active.clone();
        if let Some(recipe) = self.edit(&id) {
            recipe.mode = if recipe.mode == "dark" { "light".into() } else { "dark".into() };
        }
    }

    pub fn set_text_scale(&mut self, value: f32) {
        let id = self.active.clone();
        if let Some(recipe) = self.edit(&id) {
            recipe.text_scale = value.clamp(0.85, 1.4);
        }
    }

    pub fn set_radius(&mut self, value: f32) {
        let id = self.active.clone();
        if let Some(recipe) = self.edit(&id) {
            recipe.radius_scale = value.clamp(0.0, 2.0);
        }
    }

    /// Apply the active recipe to the live theme. It always rebuilds from the
    /// tokens as loaded at start, so repeated edits never compound.
    pub fn apply(&self, theme: &mut Theme) -> Applied {
        let recipe = self.active();
        let mode = if recipe.mode == "light" { Mode::Light } else { Mode::Dark };
        *theme = self.base.with_mode(mode);
        let mut changed = vec!["appearance".to_string()];
        if let Some(accent) = parse_color(&recipe.accent) {
            theme.colors.set("accent", accent);
            theme.colors.set("accent-hover", mix(accent, Color32::WHITE, 0.18));
            theme.colors.set("accent-muted", mix(accent, theme.colors.surface(1), 0.68));
            theme.colors.set("on-accent", if luminance(accent) > 0.55 { Color32::from_rgb(18, 18, 20) } else { Color32::WHITE });
            theme.colors.set("focus-ring", accent);
            changed.push("accent".into());
        }
        if (recipe.radius_scale - 1.0).abs() > f32::EPSILON {
            let scale = recipe.radius_scale;
            let base = theme.doc.radii.clone();
            theme.doc.radii.xs = base.xs * scale;
            theme.doc.radii.sm = base.sm * scale;
            theme.doc.radii.md = base.md * scale;
            theme.doc.radii.lg = base.lg * scale;
            changed.push("corners".into());
        }
        if (recipe.text_scale - 1.0).abs() > f32::EPSILON {
            changed.push("type scale".into());
        }
        if !recipe.motion {
            changed.push("motion off".into());
        }
        Applied {
            recipe: recipe.id.clone(),
            name: recipe.name.clone(),
            text_scale: recipe.text_scale,
            motion: recipe.motion,
            wallpaper: recipe.wallpaper.clone(),
            changed,
        }
    }

    pub fn activate(&mut self, id: &str) -> Result<Recipe, String> {
        let recipe = self.recipes.iter().find(|recipe| recipe.id == id).cloned().ok_or_else(|| format!("No theme called \"{id}\"."))?;
        self.active = id.into();
        self.notice = Some(format!("{} is the active theme.", recipe.name));
        Ok(recipe)
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether theme recipes\n# id|name|mode|accent|radius|type|motion|wallpaper|active\n");
        for recipe in &self.recipes {
            out.push_str(&format!(
                "{}|{}|{}|{}|{:.2}|{:.2}|{}|{}|{}\n",
                recipe.id,
                recipe.name.replace('|', "/"),
                recipe.mode,
                recipe.accent,
                recipe.radius_scale,
                recipe.text_scale,
                if recipe.motion { "on" } else { "off" },
                recipe.wallpaper,
                if recipe.id == self.active { "yes" } else { "no" }
            ));
        }
        out
    }

    pub fn parse(base: Theme, text: &str) -> Self {
        let mut studio = Studio::new(base);
        let mut custom = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 9 {
                continue;
            }
            let mut recipe = Recipe {
                id: parts[0].into(),
                name: parts[1].into(),
                builtin: false,
                mode: if parts[2] == "light" { "light".into() } else { "dark".into() },
                accent: parts[3].into(),
                radius_scale: parts[4].parse::<f32>().unwrap_or(1.0).clamp(0.0, 2.0),
                text_scale: parts[5].parse::<f32>().unwrap_or(1.0).clamp(0.85, 1.4),
                motion: parts[6] == "on",
                wallpaper: parts[7].into(),
            };
            if studio.recipes.iter().any(|existing| existing.id == recipe.id) {
                if let Some(slot) = studio.recipes.iter_mut().find(|existing| existing.id == recipe.id) {
                    recipe.builtin = slot.builtin;
                    *slot = recipe;
                }
            } else {
                custom.push(recipe);
            }
            if parts[8] == "yes" {
                studio.active = parts[0].into();
            }
        }
        studio.recipes.extend(custom);
        if studio.recipes.iter().all(|recipe| recipe.id != studio.active) {
            studio.active = "quiet".into();
        }
        studio
    }
}

pub fn parse_color(text: &str) -> Option<Color32> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 {
        return None;
    }
    let value = u32::from_str_radix(text, 16).ok()?;
    Some(Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8))
}

pub fn format_color(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 * (1.0 - amount) + y as f32 * amount).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn luminance(color: Color32) -> f32 {
    (0.2126 * color.r() as f32 + 0.7152 * color.g() as f32 + 0.0722 * color.b() as f32) / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn base_theme() -> Theme {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(std::path::Path::new("."));
        let path = root.join("design/theme.toml");
        Theme::load(&path).expect("theme.toml next to the shell crate")
    }

    #[test]
    fn presets_exist_and_apply_their_mode() {
        let mut studio = Studio::new(base_theme());
        assert!(studio.recipes().len() >= 5);
        let mut theme = base_theme();
        studio.activate("study").unwrap();
        let applied = studio.apply(&mut theme);
        assert_eq!(theme.mode, Mode::Light);
        assert_eq!(applied.recipe, "study");
        studio.activate("quiet").unwrap();
        studio.apply(&mut theme);
        assert_eq!(theme.mode, Mode::Dark);
    }

    #[test]
    fn accent_reaches_the_shared_tokens() {
        let mut studio = Studio::new(base_theme());
        let mut theme = base_theme();
        studio.set_accent("#6fae9a").unwrap();
        let applied = studio.apply(&mut theme);
        assert!(applied.changed.contains(&"accent".to_string()));
        assert_eq!(theme.colors.accent(), Color32::from_rgb(0x6f, 0xae, 0x9a));
        assert_eq!(theme.colors.focus_ring(), Color32::from_rgb(0x6f, 0xae, 0x9a));
        assert_ne!(theme.colors.accent_hover(), theme.colors.accent());
    }

    #[test]
    fn radius_and_type_are_clamped_and_do_not_compound() {
        let studio_base = base_theme();
        let mut theme = base_theme();
        let original = theme.doc.radii.sm;
        let mut studio = Studio::new(studio_base);
        studio.set_radius(1.5);
        studio.apply(&mut theme);
        let once = theme.doc.radii.sm;
        studio.apply(&mut theme);
        assert!((theme.doc.radii.sm - once).abs() < 0.001);
        assert!(once > original);
        studio.set_radius(99.0);
        assert_eq!(studio.active().radius_scale, 2.0);
        studio.set_text_scale(0.1);
        assert_eq!(studio.active().text_scale, 0.85);
    }

    #[test]
    fn custom_themes_are_validated_and_removed() {
        let mut studio = Studio::new(base_theme());
        assert!(studio.create("").is_err());
        let id = studio.create("Ember Desk").unwrap();
        assert_eq!(studio.active().id, id);
        assert!(studio.create("Ember Desk").is_err());
        assert!(!studio.remove("quiet"));
        assert!(studio.remove(&id));
        assert_eq!(studio.active().id, "quiet");
    }

    #[test]
    fn recipes_survive_a_round_trip() {
        let mut studio = Studio::new(base_theme());
        studio.create("Mine").unwrap();
        studio.set_accent("#334455").unwrap();
        studio.set_text_scale(1.2);
        studio.cycle_mode();
        let text = studio.render();
        let back = Studio::parse(base_theme(), &text);
        assert!(back.active().id == "mine");
        assert_eq!(back.active().accent, "#334455");
        assert_eq!(back.active().mode, "light");
        assert!((back.active().text_scale - 1.2).abs() < 0.001);
        assert!(back.recipes().iter().any(|recipe| recipe.id == "quiet" && recipe.builtin));
    }

    #[test]
    fn colours_parse_and_format() {
        assert_eq!(format_color(parse_color("#B87333").unwrap()), "#b87333");
        assert!(parse_color("copper").is_none());
        assert!(parse_color("#12345").is_none());
    }
}
