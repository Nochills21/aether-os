//! Welcome screen: first-boot experience for AetherOS.
//! Shows on first run when no persistent state exists.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub struct WelcomeState {
    pub step: usize,
    pub language: String,
    pub keyboard: String,
    pub name: String,
    pub email: String,
    pub wifi_ssid: String,
    pub wifi_password: String,
    pub privacy_accepted: bool,
    pub ai_enabled: bool,
}

impl Default for WelcomeState {
    fn default() -> Self {
        Self {
            step: 0,
            language: "English".into(),
            keyboard: "US QWERTY".into(),
            name: String::new(),
            email: String::new(),
            wifi_ssid: String::new(),
            wifi_password: String::new(),
            privacy_accepted: false,
            ai_enabled: false,
        }
    }
}

fn step_title(step: usize, theme: &Theme, ty: &Type) -> String {
    match step {
        0 => "Welcome to AetherOS".into(),
        1 => "Language and Keyboard".into(),
        2 => "Account Creation".into(),
        3 => "Wi-Fi Setup".into(),
        4 => "Privacy".into(),
        5 => "Personalization".into(),
        _ => "Complete".into(),
    }
}

fn step_description(step: usize) -> &'static str {
    match step {
        0 => "We'll guide you through setting up your new AetherOS desktop.",
        1 => "Select your preferred language and keyboard layout.",
        2 => "Create an account to personalize your experience.",
        3 => "Connect to a Wi-Fi network to get online.",
        4 => "Review and accept our privacy terms.",
        5 => "Customize your desktop and start using AetherOS.",
        _ => "",
    }
}

pub fn draw(
    state: &mut WelcomeState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let ctx = ui.ctx().clone();
    let screen = ctx.screen_rect();

    // Dim background
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, theme.colors.surface(0).gamma_multiply(0.9));

    // Welcome card
    let card_w = 500.0;
    let card_h = 400.0;
    let card = Rect::from_min_size(Pos2::new(screen.left() + (screen.width() - card_w) / 2.0, screen.top() + 60.0), Vec2::new(card_w, card_h));
    painter.rect_filled(card, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(card, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));

    // Title
    painter.text(
        Pos2::new(card.left() + 24.0, card.top() + 24.0),
        Align2::LEFT_BOTTOM,
        step_title(state.step, theme, ty),
        ty.semibold(ty.section),
        theme.colors.text_primary(),
    );

    // Description
    painter.text(
        Pos2::new(card.left() + 24.0, card.top() + 56.0),
        Align2::LEFT_BOTTOM,
        step_description(state.step),
        ty.regular(ty.body),
        theme.colors.text_secondary(),
    );

    // Form fields area
    let field_y = card.top() + 100.0;
    let field_h = 36.0;
    let field_w = card.width() - 48.0;

    // Helper lambda-like to draw a field row
    let mut y = field_y;
    let fields: Vec<(&'static str, &mut String)> = match state.step {
        0 => vec![],
        1 => vec![("Language", &mut state.language), ("Keyboard", &mut state.keyboard)],
        2 => vec![("Name", &mut state.name), ("Email", &mut state.email)],
        3 => vec![("Wi-Fi Network", &mut state.wifi_ssid), ("Password", &mut state.wifi_password)],
        4 => vec![],
        5 => vec![],
        _ => vec![],
    };

    for (label, content) in fields.iter() {
        // Label
        let label_rect = Rect::from_min_size(Pos2::new(card.left() + 24.0, y), Vec2::new(100.0, field_h));
        painter.text(label_rect.center(), Align2::CENTER_CENTER, label, ty.regular(ty.caption), theme.colors.text_secondary());

        // Input background
        let input_rect = Rect::from_min_size(Pos2::new(card.left() + 124.0, y), Vec2::new(field_w - 124.0, field_h));
        painter.rect_filled(input_rect, theme.radii().component("input"), theme.colors.surface(1));
        painter.rect_stroke(input_rect, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_strong()));

        // Simple label (text edit disabled in welcome for now)
        painter.text(input_rect.center(), Align2::CENTER_CENTER, content.as_str(), ty.regular(ty.body), theme.colors.text_primary());
        y += field_h + 16.0;
    }

    // Step 4: Privacy acceptance
    if state.step == 4 {
        let privacy_rect = Rect::from_min_size(Pos2::new(card.left() + 24.0, y), Vec2::new(card.width() - 48.0, 60.0));
        painter.text(privacy_rect.left_top(), Align2::LEFT_TOP, "I accept the privacy terms and data processing", ty.regular(ty.body), theme.colors.text_primary());
        y += 60.0;
    }

    // Step 5: Aether AI setup
    if state.step == 5 {
        let ai_rect = Rect::from_min_size(Pos2::new(card.left() + 24.0, y), Vec2::new(card.width() - 48.0, 60.0));
        painter.text(ai_rect.left_top(), Align2::LEFT_TOP, "Enable Aether AI for everyday tasks", ty.regular(ty.body), theme.colors.text_primary());
        y += 60.0;
    }

    // Buttons at the bottom
    let button_h = 36.0;
    let button_gap = 12.0;
    let start_y = y + 16.0;
    let total_buttons = if state.step < 5 { 2 } else { 1 };
    let buttons_width = total_buttons as f32 * button_h + (total_buttons - 1) as f32 * button_gap;
    let buttons_x = card.left() + (card.width() - buttons_width) / 2.0;

    // Prev/Next or Complete/Cancel
    let (prev_label, next_label, is_final) = match state.step {
        0 => ("", "Next", false),
        1 => ("", "Next", false),
        2 => ("", "Next", false),
        3 => ("", "Next", false),
        4 => ("Accept", "", false),
        5 => ("Complete", "Close", true),
        _ => ("", "", false),
    };

    let prev_rect = Rect::from_center_size(Pos2::new(buttons_x, start_y), Vec2::new(80.0, button_h));
    let next_rect = Rect::from_center_size(Pos2::new(buttons_x + 80.0 + 12.0, start_y), Vec2::new(80.0, button_h));

    // Always draw both buttons; disabled/inactive ones won't respond
    let prev_resp = widgets::button_in(ui, theme, ty, focus, prev_rect, prev_label, widgets::ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &prev_resp, focus.visible && focus.ring == Some(prev_rect)) {
        if state.step > 0 { state.step -= 1; }
    }

    let next_resp = widgets::button_in(ui, theme, ty, focus, next_rect, next_label, widgets::ButtonKind::Primary);
    if widgets::activated(ui.ctx(), &next_resp, focus.visible && focus.ring == Some(next_rect)) {
        if state.step < 5 { state.step += 1; } else {
            // Complete: save minimal prefs and close
            let _ = crate::prefs::save(&crate::prefs::default_path(), &crate::prefs::Prefs::default());
            cmds.push(Cmd::Welcome);
        }
    }
}
