//! The shell's typography. IBM Plex Sans ships in three weights plus Plex Mono.
//! egui has one face per family, so each weight is registered as its own family
//! and picked by role. Text never asks for "bold"; it asks for a family.

use eframe::egui;

pub fn install(ctx: &egui::Context, fonts: &crate::tokens::Fonts) {
    let mut defs = egui::FontDefinitions::default();
    defs.font_data.insert(
        "plex-regular".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf")),
    );
    defs.font_data.insert(
        "plex-medium".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf")),
    );
    defs.font_data.insert(
        "plex-semibold".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf")),
    );
    defs.font_data.insert(
        "plex-mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf")),
    );

    let mut proportional = vec!["plex-regular".to_owned()];
    if let Some(fallback) = defs.families.get(&egui::FontFamily::Proportional) {
        proportional.extend(fallback.iter().cloned());
    }
    defs.families.insert(egui::FontFamily::Proportional, proportional);
    defs.families.insert(
        egui::FontFamily::Name("medium".into()),
        vec!["plex-medium".to_owned(), "plex-regular".to_owned()],
    );
    defs.families.insert(
        egui::FontFamily::Name("semibold".into()),
        vec!["plex-semibold".to_owned(), "plex-regular".to_owned()],
    );
    let mut mono = vec!["plex-mono".to_owned()];
    if let Some(fallback) = defs.families.get(&egui::FontFamily::Monospace) {
        mono.extend(fallback.iter().cloned());
    }
    defs.families.insert(egui::FontFamily::Monospace, mono);
    ctx.set_fonts(defs);

    // The token file names the families; a mismatch is a startup error elsewhere.
    debug_assert_eq!(fonts.ui, "IBM Plex Sans");
    debug_assert_eq!(fonts.mono, "IBM Plex Mono");
}

/// Role -> FontId. Sizes come from `[type]`, never from a number in widget code.
pub struct Type {
    pub body: f32,
    pub body_line: f32,
    pub caption: f32,
    pub meta: f32,
    pub window_title: f32,
    pub heading: f32,
    pub section: f32,
    pub display: f32,
}

impl Type {
    pub fn new(scale: &crate::tokens::TypeScale) -> Self {
        Self {
            body: scale.body,
            body_line: scale.body_line,
            caption: scale.caption,
            meta: scale.meta,
            window_title: scale.window_title,
            heading: scale.heading,
            section: scale.section,
            display: scale.display,
        }
    }

    pub fn regular(&self, size: f32) -> egui::FontId {
        egui::FontId::new(size, egui::FontFamily::Proportional)
    }

    pub fn heading(&self) -> f32 {
        self.heading
    }
    pub fn medium(&self, size: f32) -> egui::FontId {
        egui::FontId::new(size, egui::FontFamily::Name("medium".into()))
    }
    pub fn semibold(&self, size: f32) -> egui::FontId {
        egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
    }
    pub fn mono(&self, size: f32) -> egui::FontId {
        egui::FontId::new(size, egui::FontFamily::Monospace)
    }
}
