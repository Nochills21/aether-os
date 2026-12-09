//! Accessibility settings (mission 47).
//!
//! The settings are read by components across the shell: text scale changes the
//! type, high contrast changes the token choice, reduced motion removes
//! transitions and the larger-target flag grows hit areas. Keyboard focus is
//! already owned by the shell's `Focus` model; this module says how it should
//! look and behave.
//!
//! An accessibility tree for screen readers is not implemented in this build.
//! Components draw with egui and expose real labels to the developer tools, but
//! they do not yet publish a platform accessibility tree. That limitation is
//! stated in the hub instead of claimed as support.

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub text_scale: f32,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    /// Always draw the focus ring, not only after keyboard use.
    pub always_show_focus: bool,
    /// Grow controls and rows for easier pointing.
    pub larger_targets: bool,
    /// Underline the focused control in addition to the ring.
    pub underline_focus: bool,
    /// Announce important changes as desktop notifications.
    pub announce_changes: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            text_scale: 1.0,
            high_contrast: false,
            reduced_motion: false,
            always_show_focus: false,
            larger_targets: false,
            underline_focus: false,
            announce_changes: false,
        }
    }
}

impl Settings {
    pub fn clamp_scale(value: f32) -> f32 {
        value.clamp(0.85, 1.6)
    }

    pub fn summary(&self) -> String {
        let mut parts = vec![format!("type {:.0}%", self.text_scale * 100.0)];
        if self.high_contrast {
            parts.push("high contrast".into());
        }
        if self.reduced_motion {
            parts.push("reduced motion".into());
        }
        if self.larger_targets {
            parts.push("larger targets".into());
        }
        if parts.is_empty() {
            "Default".into()
        } else {
            parts.join(", ")
        }
    }

    /// Minimum pointer target, in points.
    pub fn min_target(&self) -> f32 {
        if self.larger_targets { 44.0 } else { 32.0 }
    }

    /// Focus ring width.
    pub fn focus_width(&self) -> f32 {
        if self.high_contrast { 3.0 } else { 2.0 }
    }

    pub fn cycle_scale(&mut self, up: bool) {
        let step = 0.05;
        let next = if up { self.text_scale + step } else { self.text_scale - step };
        self.text_scale = Self::clamp_scale((next * 100.0).round() / 100.0);
    }
}

#[derive(Clone, Debug)]
pub struct Accessibility {
    pub settings: Settings,
    pub notice: Option<String>,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self::new()
    }
}

impl Accessibility {
    pub fn new() -> Self {
        Self { settings: Settings::default(), notice: None }
    }

    pub fn set_text_scale(&mut self, value: f32) {
        self.settings.text_scale = Settings::clamp_scale(value);
    }

    pub fn toggle(&mut self, field: &str) -> bool {
        match field {
            "contrast" => {
                self.settings.high_contrast = !self.settings.high_contrast;
                true
            }
            "motion" => {
                self.settings.reduced_motion = !self.settings.reduced_motion;
                true
            }
            "focus" => {
                self.settings.always_show_focus = !self.settings.always_show_focus;
                true
            }
            "targets" => {
                self.settings.larger_targets = !self.settings.larger_targets;
                true
            }
            "underline" => {
                self.settings.underline_focus = !self.settings.underline_focus;
                true
            }
            "announce" => {
                self.settings.announce_changes = !self.settings.announce_changes;
                true
            }
            _ => false,
        }
    }

    pub fn reset(&mut self) {
        self.settings = Settings::default();
        self.notice = Some("Accessibility settings are back to their defaults.".into());
    }

    pub fn rows(&self) -> Vec<(String, String, bool)> {
        vec![
            ("Type scale".into(), format!("{:.0}%", self.settings.text_scale * 100.0), true),
            ("High contrast".into(), if self.settings.high_contrast { "On".into() } else { "Off".into() }, self.settings.high_contrast),
            ("Reduced motion".into(), if self.settings.reduced_motion { "On".into() } else { "Off".into() }, self.settings.reduced_motion),
            ("Always show focus".into(), if self.settings.always_show_focus { "On".into() } else { "Off".into() }, self.settings.always_show_focus),
            ("Larger targets".into(), if self.settings.larger_targets { "On".into() } else { "Off".into() }, self.settings.larger_targets),
            ("Underline focus".into(), if self.settings.underline_focus { "On".into() } else { "Off".into() }, self.settings.underline_focus),
            ("Announce changes".into(), if self.settings.announce_changes { "On".into() } else { "Off".into() }, self.settings.announce_changes),
        ]
    }

    pub fn render(&self) -> String {
        let settings = &self.settings;
        format!(
            "# Aether accessibility\ntext_scale|{:.2}\nhigh_contrast|{}\nreduced_motion|{}\nalways_show_focus|{}\nlarger_targets|{}\nunderline_focus|{}\nannounce_changes|{}\n",
            settings.text_scale, settings.high_contrast, settings.reduced_motion, settings.always_show_focus, settings.larger_targets, settings.underline_focus, settings.announce_changes
        )
    }

    pub fn parse(text: &str) -> Self {
        let mut accessibility = Accessibility::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('|') else { continue };
            let truth = value == "true";
            match key {
                "text_scale" => accessibility.settings.text_scale = Settings::clamp_scale(value.parse().unwrap_or(1.0)),
                "high_contrast" => accessibility.settings.high_contrast = truth,
                "reduced_motion" => accessibility.settings.reduced_motion = truth,
                "always_show_focus" => accessibility.settings.always_show_focus = truth,
                "larger_targets" => accessibility.settings.larger_targets = truth,
                "underline_focus" => accessibility.settings.underline_focus = truth,
                "announce_changes" => accessibility.settings.announce_changes = truth,
                _ => {}
            }
        }
        accessibility
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_is_clamped_and_stepped() {
        let mut accessibility = Accessibility::new();
        accessibility.set_text_scale(5.0);
        assert_eq!(accessibility.settings.text_scale, 1.6);
        accessibility.set_text_scale(0.1);
        assert_eq!(accessibility.settings.text_scale, 0.85);
        accessibility.settings.text_scale = 1.0;
        accessibility.settings.cycle_scale(true);
        assert!((accessibility.settings.text_scale - 1.05).abs() < 0.001);
        accessibility.settings.cycle_scale(false);
        assert!((accessibility.settings.text_scale - 1.0).abs() < 0.001);
    }

    #[test]
    fn toggles_change_the_values_components_read() {
        let mut accessibility = Accessibility::new();
        assert_eq!(accessibility.settings.min_target(), 32.0);
        assert!(accessibility.toggle("targets"));
        assert_eq!(accessibility.settings.min_target(), 44.0);
        assert!(accessibility.toggle("contrast"));
        assert_eq!(accessibility.settings.focus_width(), 3.0);
        assert!(accessibility.toggle("motion"));
        assert!(accessibility.settings.reduced_motion);
        assert!(!accessibility.toggle("nope"));
        assert!(accessibility.settings.summary().contains("high contrast"));
    }

    #[test]
    fn reset_and_round_trip() {
        let mut accessibility = Accessibility::new();
        accessibility.toggle("motion");
        accessibility.set_text_scale(1.3);
        let text = accessibility.render();
        let back = Accessibility::parse(&text);
        assert!(back.settings.reduced_motion);
        assert!((back.settings.text_scale - 1.3).abs() < 0.001);
        accessibility.reset();
        assert!(!accessibility.settings.reduced_motion);
        assert_eq!(accessibility.rows().len(), 7);
    }
}
