//! Welcome screen: first-boot experience for AetherOS.
//! Shows on first run when no persistent state exists.
//!
//! The account step used to paint its fields as plain text, so the form could
//! never take a keystroke. Every field is now a real `TextEdit` with an id, a
//! focus ring, Tab/Shift+Tab traversal and Enter to continue. Validation runs
//! when the person presses Next or Enter, never while typing.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Ui, Vec2};

pub struct WelcomeState {
    pub step: usize,
    pub language: String,
    pub keyboard: String,
    pub name: String,
    pub password: String,
    pub password_confirm: String,
    pub wifi_ssid: String,
    pub wifi_password: String,
    pub privacy_accepted: bool,
    pub ai_enabled: bool,
    /// Shown under the fields. Set only when a validation rule fails.
    pub error: Option<String>,
    /// The field that last held the keyboard, and the step it belonged to.
    /// egui's own Tab order reaches the dialog buttons, not the next field, so
    /// the wizard moves focus itself.
    pub last_field: Option<usize>,
    pub focus_step: usize,
}

impl Default for WelcomeState {
    fn default() -> Self {
        Self {
            step: 0,
            language: "English".into(),
            keyboard: "US QWERTY".into(),
            // This session already runs as an account, so the form starts
            // with the account name that exists instead of a blank that fails.
            name: live_account(),
            password: String::new(),
            password_confirm: String::new(),
            wifi_ssid: String::new(),
            wifi_password: String::new(),
            privacy_accepted: false,
            ai_enabled: false,
            error: None,
            last_field: None,
            focus_step: 0,
        }
    }
}

const CARD_W: f32 = 500.0;
const CARD_H: f32 = 400.0;
const FIELD_H: f32 = 36.0;
const FIELD_GAP: f32 = 16.0;

fn step_title(step: usize, _theme: &Theme, _ty: &Type) -> String {
    match step {
        0 => "Welcome to AetherOS".into(),
        1 => "Language and Keyboard".into(),
        2 => if installed_system() { "Account".into() } else { "Account Creation".into() },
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
        2 => if installed_system() { "Confirm your account password to continue." } else { "Create an account to personalize your experience." },
        3 => "Connect to a Wi-Fi network to get online.",
        4 => "Review and accept our privacy terms.",
        5 => "Customize your desktop and start using AetherOS.",
        _ => "",
    }
}

/// Geometry, shared by the painter and the input tests, so a test clicks the
/// rectangle a person sees.
pub fn card_rect(screen: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(screen.left() + (screen.width() - CARD_W) / 2.0, screen.top() + 60.0),
        Vec2::new(CARD_W, CARD_H),
    )
}

fn fields_for_step(step: usize) -> usize {
    match step {
        2 => 3,
        1 | 3 => 2,
        _ => 0,
    }
}

pub fn field_rect(screen: Rect, index: usize) -> Rect {
    let card = card_rect(screen);
    let y = card.top() + 100.0 + index as f32 * (FIELD_H + FIELD_GAP);
    Rect::from_min_size(
        Pos2::new(card.left() + 124.0, y),
        Vec2::new(card.width() - 48.0 - 124.0, FIELD_H),
    )
}

fn button_center(screen: Rect, step: usize, slot: usize) -> Pos2 {
    let card = card_rect(screen);
    let y = card.top() + 100.0
        + fields_for_step(step) as f32 * (FIELD_H + FIELD_GAP)
        + 38.0;
    let buttons_x = card.left() + (card.width() - 172.0) / 2.0;
    Pos2::new(buttons_x + slot as f32 * 92.0, y)
}

pub fn prev_button_rect(screen: Rect, step: usize) -> Rect {
    Rect::from_center_size(button_center(screen, step, 0), Vec2::new(80.0, 36.0))
}

pub fn next_button_rect(screen: Rect, step: usize) -> Rect {
    Rect::from_center_size(button_center(screen, step, 1), Vec2::new(80.0, 36.0))
}

fn labels_for_step(step: usize) -> Vec<(&'static str, &'static str, bool)> {
    match step {
        1 => vec![("Language", "Language", false), ("Keyboard", "Layout", false)],
        2 => {
            let hint = if installed_system() { "Your account password" } else { "At least 8 characters" };
            vec![
                ("User name", "Account name", false),
                ("Password", hint, true),
                ("Confirm password", "Repeat the password", true),
            ]
        }
        3 => vec![("Wi-Fi Network", "Network name", false), ("Password", "Network password", true)],
        _ => Vec::new(),
    }
}

/// The account step sets the live account: the user name must be an account
/// that exists in the image, and the password is applied to it through
/// `apply_account`. The lock screen then checks that password with PAM
/// (`auth.rs`), so the same password works at the lock screen.
pub fn validate_account(name: &str, password: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Enter the account name to continue.".into());
    }
    if name.chars().count() > 32
        || !name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err("Use lower-case letters, digits, `_` or `-` in the account name.".into());
    }
    if password.chars().count() < 8 {
        return Err("Use at least 8 characters for the password.".into());
    }
    if password.chars().count() > 64 {
        return Err("Keep the password under 64 characters.".into());
    }
    Ok(())
}

/// True when this process is running from the live image.
pub fn is_live_system() -> bool {
    #[cfg(target_os = "linux")]
    {
        if std::path::Path::new("/run/live/medium").exists()
            || std::path::Path::new("/lib/live/mount/medium").exists()
            || std::env::var("AETHER_LIVE").is_ok()
        {
            return true;
        }
    }
    false
}

/// True on a system installed by the Aether installer or Calamares. The
/// installed system writes `/etc/aether/installed` as its marker.
pub fn installed_system() -> bool {
    cfg!(target_os = "linux")
        && !is_live_system()
        && std::path::Path::new("/etc/aether/installed").exists()
}

/// The account this session already runs as. The live image creates it, so the
/// form cannot rename it; it can only set its password.
pub fn live_account() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "aether".into())
}

/// Apply the account step to the system.
///
/// Live image: set the password of the live account through `chpasswd` on
/// stdin, never on a command line, so it does not appear in the process list.
/// Installed system: the installer or Calamares already created the real
/// account. The wizard must not claim to change it; it verifies the typed
/// password through PAM for the current account. A developer copy of the
/// shell returns without touching any account.
#[cfg(target_os = "linux")]
pub fn apply_account(name: &str, password: &str) -> Result<(), String> {
    let name = name.trim();
    if installed_system() {
        let current = live_account();
        if name != current {
            return Err(format!(
                "This system signs in as `{current}`. Type that account name."
            ));
        }
        return crate::auth::verify_account_password(password)
            .map_err(|_| "That password does not match this account.".to_string());
    }
    if !is_live_system() {
        return Ok(());
    }
    let current = live_account();
    if name != current {
        return Err(format!(
            "This live build signs in as `{current}`. Type that account name."
        ));
    }
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("sudo")
        .args(["-n", "chpasswd"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Could not reach the system password tool.".to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{name}:{password}");
    }
    let status = child
        .wait()
        .map_err(|_| "The password tool did not finish.".to_string())?;
    if !status.success() {
        return Err("The system did not accept the new password.".into());
    }
    Ok(())
}

/// The Windows shell has no live account to change; the form still validates
/// its input and the desktop keeps the value in its own state.
#[cfg(not(target_os = "linux"))]
pub fn apply_account(_name: &str, _password: &str) -> Result<(), String> {
    Ok(())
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
    let card = card_rect(screen);
    let step = state.step;

    // Dim background
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, theme.colors.surface(0).gamma_multiply(0.9));

    painter.rect_filled(card, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(card, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));

    painter.text(
        Pos2::new(card.left() + 24.0, card.top() + 24.0),
        Align2::LEFT_BOTTOM,
        step_title(step, theme, ty),
        ty.semibold(ty.section),
        theme.colors.text_primary(),
    );

    painter.text(
        Pos2::new(card.left() + 24.0, card.top() + 56.0),
        Align2::LEFT_BOTTOM,
        step_description(step),
        ty.regular(ty.body),
        theme.colors.text_secondary(),
    );

    // Real text fields. The label, hint and password flag come from the step;
    // the value is the same state string the rest of the wizard reads.
    let labels = labels_for_step(step);
    let ids: Vec<egui::Id> = labels.iter().map(|(label, _, _)| egui::Id::new(("welcome-field", *label))).collect();

    let mut typed = false;
    let mut focused_index: Option<usize> = None;

    // Tab and Enter are read before the text widgets are added, because a
    // focused `TextEdit` consumes both events itself. Handling them afterwards
    // left the keyboard stuck in the first field.
    if state.focus_step != step {
        state.last_field = None;
        state.focus_step = step;
    }
    let mut submit_with_enter = false;
    let shift = ui.input(|i| i.modifiers.shift);
    let tab_mod = if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
    let tab_pressed = ui.input(|i| i.key_pressed(egui::Key::Tab));
    let focused_now = ids.iter().position(|id| ui.memory(|memory| memory.has_focus(*id)));
    if let Some(index) = focused_now.or(state.last_field) {
        if ids.len() > 1 && tab_pressed {
            let target = if shift {
                (index + ids.len() - 1) % ids.len()
            } else {
                (index + 1) % ids.len()
            };
            ui.memory_mut(|memory| memory.request_focus(ids[target]));
            ui.input_mut(|i| {
                i.consume_key(tab_mod, egui::Key::Tab);
            });
            state.last_field = Some(target);
        } else if focused_now.is_some()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
        {
            submit_with_enter = true;
        }
    }

    let mut values: Vec<&mut String> = match step {
        1 => vec![&mut state.language, &mut state.keyboard],
        2 => vec![&mut state.name, &mut state.password, &mut state.password_confirm],
        3 => vec![&mut state.wifi_ssid, &mut state.wifi_password],
        _ => Vec::new(),
    };

    for (index, ((label, hint, secret), value)) in labels.iter().zip(values.iter_mut()).enumerate() {
        let rect = field_rect(screen, index);
        let radius = theme.radii().component("input");
        painter.text(
            Pos2::new(card.left() + 24.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        painter.rect_filled(rect, radius, theme.colors.surface(1));
        painter.rect_stroke(rect, radius, Stroke::new(1.0, theme.colors.border_strong()));

        let inner = rect.shrink2(Vec2::new(10.0, 6.0));
        let response = widgets::put(ui, inner, |ui| {
            ui.add(
                egui::TextEdit::singleline(*value)
                    .id(ids[index])
                    .frame(false)
                    .hint_text(*hint)
                    .font(ty.regular(ty.body))
                    .desired_width(inner.width())
                    .password(*secret)
                    .text_color(theme.colors.text_primary()),
            )
        });
        if response.changed() {
            typed = true;
        }
        if response.has_focus() {
            painter.rect_stroke(rect.expand(1.0), radius, Stroke::new(2.0, theme.colors.accent()));
            focused_index = Some(index);
            // Keep Tab for the wizard. Without this egui moves focus to the
            // dialog button before the field code can see the key.
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    ids[index],
                    egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: false, escape: false },
                );
            });
        }
    }
    drop(values);
    if let Some(index) = focused_index {
        state.last_field = Some(index);
    }
    if typed {
        state.error = None;
    }

    // Other steps keep their informational rows.
    if step == 4 {
        let privacy_rect = Rect::from_min_size(Pos2::new(card.left() + 24.0, card.top() + 100.0), Vec2::new(card.width() - 48.0, 60.0));
        painter.text(privacy_rect.left_top(), Align2::LEFT_TOP, "I accept the privacy terms and data processing", ty.regular(ty.body), theme.colors.text_primary());
    }
    if step == 5 {
        let ai_rect = Rect::from_min_size(Pos2::new(card.left() + 24.0, card.top() + 100.0), Vec2::new(card.width() - 48.0, 60.0));
        painter.text(ai_rect.left_top(), Align2::LEFT_TOP, "Enable Aether AI for everyday tasks", ty.regular(ty.body), theme.colors.text_primary());
    }

    let (prev_label, next_label) = match step {
        0 => ("", "Next"),
        1 => ("", "Next"),
        2 => ("", "Next"),
        3 => ("", "Next"),
        4 => ("", "Accept"),
        5 => ("Complete", "Close"),
        _ => ("", ""),
    };

    let prev_rect = prev_button_rect(screen, step);
    let next_rect = next_button_rect(screen, step);

    let prev_resp = widgets::button_in(ui, theme, ty, focus, prev_rect, prev_label, widgets::ButtonKind::Ghost);
    let prev_clicked = widgets::activated(ui.ctx(), &prev_resp, focus.visible && focus.ring == Some(prev_rect));
    if !prev_label.is_empty() && prev_clicked && step > 0 {
        state.error = None;
        state.step -= 1;
    }

    let next_resp = widgets::button_in(ui, theme, ty, focus, next_rect, next_label, widgets::ButtonKind::Primary);
    let next_clicked = widgets::activated(ui.ctx(), &next_resp, focus.visible && focus.ring == Some(next_rect))
        || submit_with_enter;

    if next_clicked {
        // Validate only when the person asks to continue. Typing is never
        // blocked, and the message replaces stale text on the next attempt.
        let blocked = if step == 2 {
            let checked = validate_account(&state.name, &state.password).and_then(|()| {
                if state.password != state.password_confirm {
                    return Err("The two passwords do not match.".into());
                }
                apply_account(&state.name, &state.password)
            });
            match checked {
                Ok(()) => {
                    state.error = None;
                    false
                }
                Err(message) => {
                    state.error = Some(message);
                    true
                }
            }
        } else {
            state.error = None;
            false
        };
        if !blocked {
            if step == 4 {
                // The Accept action records the privacy choice instead of
                // advancing as a decorative button.
                state.privacy_accepted = true;
            }
            if step < 5 {
                state.step += 1;
            } else {
                let path = crate::prefs::default_path();
                let prefs = crate::prefs::load(&path);
                let _ = crate::prefs::save(&path, &prefs);
                cmds.push(Cmd::Welcome);
            }
        }
    }

    // Install entry on the first step: a small corner button that opens the
    // terminal with the text installer command ready (the live user runs it
    // with sudo). It sits in the header corner so it never covers the middle
    // of the card where a person reads the welcome text.
    if step == 0 {
        let install_rect = Rect::from_min_size(
            Pos2::new(card.right() - 166.0, card.top() + 14.0),
            Vec2::new(150.0, 28.0),
        );
        let install_resp = widgets::button_in(ui, theme, ty, focus, install_rect, "Install AetherOS", widgets::ButtonKind::Ghost);
        let install_clicked = widgets::activated(ui.ctx(), &install_resp, focus.visible && focus.ring == Some(install_rect));
        if install_clicked {
            cmds.push(Cmd::Welcome);
            cmds.push(Cmd::InstallAetherOS);
        }
    }

    // The message goes below the button row: the button is painted later and
    // would cover a line placed between the fields and the buttons.
    if let Some(error) = &state.error {
        painter.text(
            Pos2::new(card.left() + 24.0, next_rect.bottom() + 14.0),
            Align2::LEFT_TOP,
            error,
            ty.regular(ty.caption),
            theme.colors.danger(),
        );
    }
}
