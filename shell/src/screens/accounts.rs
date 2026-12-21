//! Accounts drawn: the sign-in screen and the user menu.
//!
//! The sign-in screen proves a stored local password; the user menu shows the
//! avatar, changes it, changes the password and edits the preferences that
//! belong to the signed-in person. Both use the Aether Violet tokens only:
//! no colour, size or radius is written here.

use crate::accounts::{Account, Accounts, AVATAR_TILES};
use crate::app::Cmd;
use crate::auth::Attempts;
use crate::fonts::Type;
use crate::tokens::{Mode, Theme};
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::time::Instant;

/// The theme token behind one avatar tile.
pub fn avatar_color(theme: &Theme, tile: u8) -> Color32 {
    const KEYS: [&str; AVATAR_TILES] = ["app-violet", "app-blue", "app-teal", "app-amber", "app-rose", "app-green"];
    theme.colors.get(KEYS[(tile as usize) % AVATAR_TILES])
}

/// A round avatar: the account's tile colour, its glyph, and a ring when it is
/// the person in use.
pub fn draw_avatar(painter: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, account: Option<&Account>, ring: bool) {
    let tile = account.map(|account| account.avatar).unwrap_or(0);
    let glyph = account.map(|account| account.glyph_or_letter()).unwrap_or_else(|| "+".into());
    let fill = if account.is_some() { avatar_color(theme, tile) } else { theme.colors.surface(3) };
    let radius = rect.width() * 0.5;
    painter.circle_filled(rect.center(), radius, fill);
    if account.is_none() {
        painter.circle_stroke(rect.center(), radius - 1.0, Stroke::new(1.5, theme.colors.border_strong()));
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        ty.semibold((rect.width() * 0.42).max(ty.caption)),
        if account.is_some() { crate::tokens::on_color(fill) } else { theme.colors.text_secondary() },
    );
    if ring {
        painter.circle_stroke(rect.center(), radius + 3.0, Stroke::new(2.0, theme.colors.focus_ring()));
    }
}

/// The avatar button in the top bar. Returns true when it was activated.
pub fn avatar_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, account: Option<&Account>, open: bool) -> bool {
    let painter = ui.painter().clone();
    let response = ui.interact(rect, egui::Id::new("panel-account"), Sense::click());
    let focused = focus.register(response.id, rect);
    if response.hovered() || open {
        painter.rect_filled(rect.expand(2.0), theme.radii().component("control"), theme.colors.surface(3));
    }
    draw_avatar(&painter, theme, ty, Rect::from_center_size(rect.center(), Vec2::splat(20.0)), account, false);
    if focused {
        widgets::focus_ring(&painter, theme, rect);
    }
    widgets::activated(ui.ctx(), &response, focused)
}

// ---------------------------------------------------------------------------
// Sign-in and account creation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct SignInState {
    pub open: bool,
    /// The create-account form is open instead of the password prompt.
    pub create: bool,
    pub selected: Option<String>,
    pub password: String,
    pub name: String,
    pub confirm: String,
    pub avatar: u8,
    pub error: Option<String>,
    pub focus: bool,
    pub attempts: Attempts,
}

impl SignInState {
    /// Open the sign-in screen, choosing `id` or the manager's active person.
    pub fn show(&mut self, accounts: &Accounts, id: Option<String>) {
        self.open = true;
        self.create = false;
        self.password.clear();
        self.error = None;
        self.focus = true;
        self.selected = id.or_else(|| accounts.active.clone()).or_else(|| accounts.accounts.first().map(|a| a.id.clone()));
    }

    pub fn create_mode(&mut self) {
        self.open = true;
        self.create = true;
        self.error = None;
        self.focus = true;
        self.password.clear();
        self.confirm.clear();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.create = false;
        self.password.clear();
        self.confirm.clear();
        self.name.clear();
        self.error = None;
    }
}

fn field(ui: &mut Ui, theme: &Theme, ty: &Type, rect: Rect, id: &str, value: &mut String, hint: &str, secret: bool) -> egui::Response {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, theme.radii().component("input"), theme.colors.surface(2));
    painter.rect_stroke(rect, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
    let edit = ui.put(
        rect.shrink2(Vec2::new(12.0, 7.0)),
        egui::TextEdit::singleline(value)
            .id(egui::Id::new(id))
            .frame(false)
            .password(secret)
            .hint_text(egui::RichText::new(hint).color(theme.colors.text_disabled()))
            .font(ty.regular(ty.body))
            .desired_width(rect.width() - 24.0)
            .text_color(theme.colors.text_primary()),
    );
    if edit.has_focus() {
        painter.rect_stroke(rect, theme.radii().component("input"), Stroke::new(1.5, theme.colors.focus_ring()));
    }
    edit
}

/// The whole-window sign-in surface.
#[allow(clippy::too_many_arguments)]
pub fn draw_signin(state: &mut SignInState, accounts: &mut Accounts, theme: &Theme, ty: &Type, ui: &mut Ui, screen: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, theme.colors.surface(0));
    // A soft violet glow, the same one the greeter and boot menu use.
    painter.circle_filled(Pos2::new(screen.center().x, screen.top() - screen.height() * 0.15), screen.width() * 0.55, theme.colors.accent().gamma_multiply(0.07));
    let backdrop = ui.interact(screen, egui::Id::new("accounts-backdrop"), Sense::click());
    let _ = backdrop;

    let card_w = 440.0_f32.min(screen.width() - 32.0);
    let card_h = if state.create { 430.0_f32 } else { 360.0_f32 };
    let card_h = card_h.min(screen.height() - 32.0);
    let card = Rect::from_center_size(screen.center(), Vec2::new(card_w, card_h));
    painter.rect_filled(card.translate(Vec2::new(0.0, 4.0)), theme.radii().component("window"), Color32::from_black_alpha(70));
    painter.rect_filled(card, theme.radii().component("window"), theme.colors.surface(1));
    painter.rect_stroke(card, theme.radii().component("window"), Stroke::new(1.0, theme.colors.border_subtle()));

    let left = card.left() + 28.0;
    let right = card.right() - 28.0;
    let width = right - left;
    painter.text(Pos2::new(left, card.top() + 22.0), Align2::LEFT_TOP, "AetherOS", ty.semibold(ty.heading), theme.colors.text_primary());

    if state.create {
        draw_create(state, accounts, theme, ty, ui, card, &painter, focus, cmds);
        return;
    }

    painter.text(
        Pos2::new(left, card.top() + 52.0),
        Align2::LEFT_TOP,
        if accounts.accounts.is_empty() { "No account on this computer yet." } else { "Choose your account" },
        ty.regular(ty.meta),
        theme.colors.text_secondary(),
    );

    // One tile per account. A row of up to four, then a second row.
    let mut y = card.top() + 78.0;
    let tiles = accounts.accounts.len().max(1);
    let per_row = 4usize;
    for row in 0..tiles.div_ceil(per_row) {
        let in_row = (tiles - row * per_row).min(per_row);
        let gap = 12.0;
        let cell = ((width - gap * (per_row as f32 - 1.0)) / per_row as f32).min(96.0);
        let total = in_row as f32 * cell + gap * (in_row as f32 - 1.0);
        let mut x = card.center().x - total * 0.5;
        for column in 0..in_row {
            let index = row * per_row + column;
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(cell, 84.0));
            x += cell + gap;
            if let Some(account) = accounts.accounts.get(index).cloned() {
                let chosen = state.selected.as_deref() == Some(account.id.as_str());
                let response = ui.interact(rect, egui::Id::new(("signin-account", index)), Sense::click());
                let focused = focus.register(response.id, rect);
                if response.hovered() || chosen {
                    painter.rect_filled(rect.shrink2(Vec2::new(2.0, 0.0)), theme.radii().component("card"), theme.colors.surface(2));
                }
                if focused {
                    widgets::focus_ring(&painter, theme, rect);
                }
                draw_avatar(&painter, theme, ty, Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 32.0), Vec2::splat(46.0)), Some(&account), chosen);
                painter.text(
                    Pos2::new(rect.center().x, rect.top() + 64.0),
                    Align2::CENTER_CENTER,
                    widgets::ellipsis(&painter, &account.name, ty.medium(ty.caption), rect.width() - 6.0),
                    ty.medium(ty.caption),
                    if chosen { theme.colors.text_primary() } else { theme.colors.text_secondary() },
                );
                if widgets::activated(ui.ctx(), &response, focused) {
                    if state.selected.as_deref() == Some(account.id.as_str()) {
                        cmds.push(Cmd::AccountSignIn);
                    } else {
                        state.selected = Some(account.id.clone());
                        state.password.clear();
                        state.error = None;
                        state.focus = true;
                    }
                }
            } else {
                // The "new account" tile.
                let response = ui.interact(rect, egui::Id::new("signin-new-account"), Sense::click());
                let focused = focus.register(response.id, rect);
                if response.hovered() {
                    painter.rect_filled(rect.shrink2(Vec2::new(2.0, 0.0)), theme.radii().component("card"), theme.colors.surface(2));
                }
                if focused {
                    widgets::focus_ring(&painter, theme, rect);
                }
                draw_avatar(&painter, theme, ty, Rect::from_center_size(Pos2::new(rect.center().x, rect.top() + 32.0), Vec2::splat(46.0)), None, false);
                painter.text(Pos2::new(rect.center().x, rect.top() + 64.0), Align2::CENTER_CENTER, "Add a person", ty.medium(ty.caption), theme.colors.text_tertiary());
                if widgets::activated(ui.ctx(), &response, focused) {
                    state.create_mode();
                }
            }
        }
        y += 92.0;
    }

    let prompt = state
        .selected
        .as_deref()
        .and_then(|id| accounts.find(id))
        .map(|account| {
            if account.has_password() {
                format!("Password for {}", account.name)
            } else {
                format!("{} has no password yet", account.name)
            }
        })
        .unwrap_or_else(|| "Password".into());
    painter.text(Pos2::new(left, y + 2.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &prompt, ty.regular(ty.meta), width), ty.regular(ty.meta), theme.colors.text_secondary());
    let no_password = state.selected.as_deref().and_then(|id| accounts.find(id)).map(|account| !account.has_password()).unwrap_or(false);

    let field_rect = Rect::from_min_size(Pos2::new(left, y + 22.0), Vec2::new(width, 40.0));
    if no_password {
        painter.text(
            Pos2::new(left, field_rect.center().y),
            Align2::LEFT_CENTER,
            "Unlock without a password. Add one from the user menu.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    } else {
        let edit = field(ui, theme, ty, field_rect, "signin-password", &mut state.password, "Password", true);
        if state.focus {
            edit.request_focus();
            state.focus = false;
        }
        if edit.changed() {
            state.error = None;
        }
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if enter {
            cmds.push(Cmd::AccountSignIn);
        }
    }

    if let Some(seconds) = state.attempts.remaining(Instant::now()) {
        painter.text(Pos2::new(left, field_rect.bottom() + 6.0), Align2::LEFT_TOP, format!("Too many attempts. Try again in {seconds} s."), ty.regular(ty.caption), theme.colors.danger());
    } else if let Some(error) = &state.error {
        painter.text(Pos2::new(left, field_rect.bottom() + 6.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, error, ty.regular(ty.caption), width), ty.regular(ty.caption), theme.colors.danger());
    }

    let sign = Rect::from_min_size(Pos2::new(left, card.bottom() - 28.0 - 40.0), Vec2::new(width, 40.0));
    let label = if no_password { "Unlock" } else { "Sign in" };
    let response = widgets::button_in(ui, theme, ty, focus, sign, label, widgets::ButtonKind::Primary);
    if widgets::activated(ui.ctx(), &response, focus.ring == Some(sign)) {
        if no_password {
            if let Some(id) = state.selected.clone() {
                match accounts.unlock_without_password(&id) {
                    Ok(()) => {
                        state.error = None;
                        state.close();
                        cmds.push(Cmd::AccountSignedIn);
                    }
                    Err(error) => state.error = Some(error),
                }
            }
        } else {
            cmds.push(Cmd::AccountSignIn);
        }
    }
    let add = Rect::from_min_size(Pos2::new(right - 132.0, card.top() + 18.0), Vec2::new(132.0, 26.0));
    let add_resp = widgets::button_in(ui, theme, ty, focus, add, "New account", widgets::ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &add_resp, focus.ring == Some(add)) {
        state.create_mode();
    }
    let footer = if accounts.accounts.is_empty() {
        "Local accounts only. Nothing is sent anywhere.".to_string()
    } else {
        accounts.summary()
    };
    painter.text(
        Pos2::new(card.center().x, card.bottom() - 10.0),
        Align2::CENTER_BOTTOM,
        widgets::ellipsis(&painter, &footer, ty.regular(ty.caption), card.width() - 24.0),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    ui.ctx().request_repaint_after(std::time::Duration::from_secs(20));
}

fn draw_create(state: &mut SignInState, accounts: &mut Accounts, theme: &Theme, ty: &Type, ui: &mut Ui, card: Rect, painter: &egui::Painter, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let left = card.left() + 28.0;
    let right = card.right() - 28.0;
    let width = right - left;
    let now = chrono::Local::now();
    painter.text(
        Pos2::new(right, card.top() + 26.0),
        Align2::RIGHT_TOP,
        now.format("%a %-d %b  %H:%M").to_string(),
        ty.regular(ty.meta),
        theme.colors.text_tertiary(),
    );
    painter.text(Pos2::new(left, card.top() + 52.0), Align2::LEFT_TOP, "Create a local account", ty.regular(ty.meta), theme.colors.text_secondary());

    painter.text(Pos2::new(left, card.top() + 78.0), Align2::LEFT_TOP, "Name", ty.medium(ty.caption), theme.colors.text_tertiary());
    let name_rect = Rect::from_min_size(Pos2::new(left, card.top() + 96.0), Vec2::new(width, 36.0));
    let name = field(ui, theme, ty, name_rect, "create-name", &mut state.name, "e.g. Ada", false);
    if state.focus {
        name.request_focus();
        state.focus = false;
    }

    // Six avatar tiles. The chosen one is ringed.
    let mut x = left;
    for tile in 0..AVATAR_TILES as u8 {
        let rect = Rect::from_min_size(Pos2::new(x, card.top() + 146.0), Vec2::splat(34.0));
        x += 42.0;
        let response = ui.interact(rect, egui::Id::new(("create-avatar", tile)), Sense::click());
        let focused = focus.register(response.id, rect);
        let chosen = state.avatar == tile;
        let preview = crate::accounts::avatar_preview(&state.name, tile);
        draw_avatar(painter, theme, ty, rect, Some(&preview), chosen || focused);
        if widgets::activated(ui.ctx(), &response, focused) {
            state.avatar = tile;
        }
    }

    painter.text(Pos2::new(left, card.top() + 190.0), Align2::LEFT_TOP, "Password", ty.medium(ty.caption), theme.colors.text_tertiary());
    let pass_rect = Rect::from_min_size(Pos2::new(left, card.top() + 208.0), Vec2::new(width, 36.0));
    let pass = field(ui, theme, ty, pass_rect, "create-password", &mut state.password, "At least 8 characters", true);
    if pass.changed() {
        state.error = None;
    }
    painter.text(Pos2::new(left, card.top() + 250.0), Align2::LEFT_TOP, "Repeat the password", ty.medium(ty.caption), theme.colors.text_tertiary());
    let confirm_rect = Rect::from_min_size(Pos2::new(left, card.top() + 268.0), Vec2::new(width, 36.0));
    let confirm = field(ui, theme, ty, confirm_rect, "create-confirm", &mut state.confirm, "Repeat the password", true);
    if confirm.changed() {
        state.error = None;
    }
    if let Some(error) = &state.error {
        painter.text(Pos2::new(left, card.top() + 312.0), Align2::LEFT_TOP, widgets::ellipsis(painter, error, ty.regular(ty.caption), width), ty.regular(ty.caption), theme.colors.danger());
    }
    painter.text(
        Pos2::new(left, card.top() + 330.0),
        Align2::LEFT_TOP,
        "The password stays on this machine. It is stored as a salted digest, never as text.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let back = Rect::from_min_size(Pos2::new(left, card.bottom() - 28.0 - 38.0), Vec2::new(96.0, 38.0));
    let back_resp = widgets::button_in(ui, theme, ty, focus, back, "Back", widgets::ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &back_resp, focus.ring == Some(back)) {
        state.create = false;
        state.error = None;
    }
    let create = Rect::from_min_size(Pos2::new(right - 170.0, back.top()), Vec2::new(170.0, 38.0));
    let create_resp = widgets::button_in(ui, theme, ty, focus, create, "Create account", widgets::ButtonKind::Primary);
    if widgets::activated(ui.ctx(), &create_resp, focus.ring == Some(create)) {
        cmds.push(Cmd::AccountCreate);
    }
}

// ---------------------------------------------------------------------------
// User menu
// ---------------------------------------------------------------------------

fn segmented(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, labels: &[&str], selected: usize, id: &str) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(1));
    let segment = rect.width() / labels.len().max(1) as f32;
    let mut chosen = None;
    for (index, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(Pos2::new(rect.left() + index as f32 * segment, rect.top()), Vec2::new(segment, rect.height()));
        let response = ui.interact(cell, egui::Id::new((id, index)), Sense::click());
        let focused = focus.register(response.id, cell);
        if index == selected {
            painter.rect_filled(cell.shrink(2.0), theme.radii().component("control"), theme.colors.surface(4));
        }
        painter.text(
            cell.center(),
            Align2::CENTER_CENTER,
            *label,
            ty.medium(ty.meta),
            if index == selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        if focused {
            widgets::focus_ring(&painter, theme, cell);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            chosen = Some(index);
        }
    }
    chosen
}

#[derive(Clone, Debug, Default)]
pub struct PasswordForm {
    pub current: String,
    pub new: String,
    pub confirm: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UserMenuState {
    pub open: bool,
    /// An inline password form is open below the menu entries.
    pub change: Option<PasswordForm>,
    pub error: Option<String>,
}

impl UserMenuState {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.change = None;
            self.error = None;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.change = None;
        self.error = None;
    }
}

fn menu_row(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, detail: Option<&str>, id: &str) -> bool {
    let painter = ui.painter().clone();
    let response = ui.interact(rect, egui::Id::new(id), Sense::click());
    let focused = focus.register(response.id, rect);
    if response.hovered() {
        painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(3));
    }
    if focused {
        widgets::focus_ring(&painter, theme, rect);
    }
    match detail {
        Some(detail) => {
            painter.text(Pos2::new(rect.left() + 10.0, rect.center().y - 7.0), Align2::LEFT_CENTER, label, ty.regular(ty.meta), theme.colors.text_primary());
            painter.text(
                Pos2::new(rect.left() + 10.0, rect.center().y + 8.0),
                Align2::LEFT_CENTER,
                widgets::ellipsis(&painter, detail, ty.regular(ty.caption), rect.width() - 20.0),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        None => {
            painter.text(Pos2::new(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, label, ty.regular(ty.meta), theme.colors.text_primary());
        }
    }
    widgets::activated(ui.ctx(), &response, focused)
}

/// The user menu, anchored under the avatar. `mode` is the appearance in use.
#[allow(clippy::too_many_arguments)]
pub fn draw_user_menu(state: &mut UserMenuState, accounts: &mut Accounts, theme: &Theme, ty: &Type, ui: &mut Ui, screen: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>, mode: Mode) {
    let painter = ui.painter().clone();
    let Some(account) = accounts.current().cloned() else {
        state.close();
        return;
    };
    let width = 296.0_f32.min(screen.width() - 24.0);
    // Tall enough for every row, including the sign-out button and an error.
    let height = if state.change.is_some() { 462.0 } else { 348.0 } + if state.error.is_some() { 16.0 } else { 0.0 };
    let anchor = Rect::from_center_size(Pos2::new(screen.right() - 74.0, theme.doc.spacing.unit * 0.0 + 8.0), Vec2::splat(0.0));
    let x = (anchor.center().x - width).clamp(12.0, screen.right() - width - 12.0);
    let y = 44.0_f32.min(screen.bottom() - height - 12.0).max(8.0);
    let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, height));
    painter.rect_filled(rect.translate(Vec2::new(0.0, 4.0)), theme.radii().component("menu"), Color32::from_black_alpha(80));
    painter.rect_filled(rect, theme.radii().component("menu"), theme.colors.surface(2));
    painter.rect_stroke(rect, theme.radii().component("menu"), Stroke::new(1.0, theme.colors.border_strong()));

    let left = rect.left() + 12.0;
    let right = rect.right() - 12.0;
    let width_in = right - left;
    draw_avatar(&painter, theme, ty, Rect::from_min_size(Pos2::new(left, rect.top() + 14.0), Vec2::splat(44.0)), Some(&account), false);
    painter.text(Pos2::new(left + 56.0, rect.top() + 18.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &account.name, ty.semibold(ty.body), width_in - 56.0), ty.semibold(ty.body), theme.colors.text_primary());
    painter.text(Pos2::new(left + 56.0, rect.top() + 38.0), Align2::LEFT_TOP, "Local account", ty.regular(ty.caption), theme.colors.text_tertiary());
    let mut y = rect.top() + 68.0;

    if account.has_password() {
        painter.text(Pos2::new(left + 56.0, rect.top() + 50.0), Align2::LEFT_TOP, "", ty.regular(ty.caption), theme.colors.text_tertiary());
    } else {
        painter.text(Pos2::new(left + 56.0, rect.top() + 52.0), Align2::LEFT_TOP, "No password yet", ty.regular(ty.caption), theme.colors.warning());
        y += 10.0;
    }

    painter.line_segment([Pos2::new(left, y - 6.0), Pos2::new(right, y - 6.0)], Stroke::new(1.0, theme.colors.border_subtle()));

    // Appearance belongs to this person.
    painter.text(Pos2::new(left, y + 2.0), Align2::LEFT_TOP, "THIS ACCOUNT'S APPEARANCE", ty.medium(ty.caption), theme.colors.text_tertiary());
    let seg = Rect::from_min_size(Pos2::new(left, y + 20.0), Vec2::new(width_in, 30.0));
    let labels = ["Dark", "Light"];
    let selected = if mode == Mode::Dark { 0 } else { 1 };
    if let Some(pick) = segmented(ui, theme, ty, focus, seg, &labels, selected, "user-menu-mode") {
        cmds.push(Cmd::AccountPref("theme".into(), if pick == 0 { "dark".into() } else { "light".into() }));
    }
    y += 58.0;

    if state.change.is_some() {
        draw_password_form(state, account.clone(), theme, ty, ui, &painter, left, right, y, focus, cmds);
        y += 236.0;
    } else {
        for (index, (label, detail, key)) in [
            ("Change avatar", "Cycle the tile colour", "avatar"),
            ("Change password", "Needs the current password", "password"),
            ("New account", "Another local person", "new"),
        ]
        .iter()
        .enumerate()
        {
            let row = Rect::from_min_size(Pos2::new(left, y + index as f32 * 40.0), Vec2::new(width_in, 38.0));
            if menu_row(ui, theme, ty, focus, row, label, Some(detail), &format!("account-menu-{key}")) {
                match *key {
                    "avatar" => cmds.push(Cmd::AccountAvatar),
                    "password" => {
                        state.change = Some(PasswordForm::default());
                        cmds.push(Cmd::AccountPasswordChange);
                    }
                    _ => {
                        state.close();
                        cmds.push(Cmd::AccountNew);
                    }
                }
            }
        }
        y += 124.0;
    }

    painter.line_segment([Pos2::new(left, y + 2.0), Pos2::new(right, y + 2.0)], Stroke::new(1.0, theme.colors.border_subtle()));
    let lock = Rect::from_min_size(Pos2::new(left, y + 12.0), Vec2::new(width_in, 34.0));
    let lock_resp = widgets::button_in(ui, theme, ty, focus, lock, "Lock the screen", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &lock_resp, focus.ring == Some(lock)) {
        state.close();
        cmds.push(Cmd::LockScreen);
    }
    let out = Rect::from_min_size(Pos2::new(left, y + 52.0), Vec2::new(width_in, 34.0));
    let out_resp = widgets::button_in(ui, theme, ty, focus, out, "Sign out / switch account", widgets::ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &out_resp, focus.ring == Some(out)) {
        state.close();
        cmds.push(Cmd::AccountSignOut);
    }
    if let Some(error) = &state.error {
        painter.text(Pos2::new(left, rect.bottom() - 6.0), Align2::LEFT_BOTTOM, widgets::ellipsis(&painter, error, ty.regular(ty.caption), width_in), ty.regular(ty.caption), theme.colors.danger());
    }

    // A click anywhere else closes the menu.
    let outside = ui.interact(screen, egui::Id::new("account-menu-outside"), Sense::click());
    if outside.clicked() {
        let at = outside.interact_pointer_pos().unwrap_or(Pos2::ZERO);
        if !rect.contains(at) {
            state.close();
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.close();
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_password_form(state: &mut UserMenuState, account: Account, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, left: f32, right: f32, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let Some(form) = state.change.as_mut() else { return };
    let width = right - left;
    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, format!("Change password for {}", account.name), ty.medium(ty.meta), theme.colors.text_secondary());
    let current = Rect::from_min_size(Pos2::new(left, top + 22.0), Vec2::new(width, 34.0));
    let new = Rect::from_min_size(Pos2::new(left, top + 62.0), Vec2::new(width, 34.0));
    let confirm = Rect::from_min_size(Pos2::new(left, top + 102.0), Vec2::new(width, 34.0));
    let a = field(ui, theme, ty, current, "menu-current-password", &mut form.current, "Current password", true);
    let b = field(ui, theme, ty, new, "menu-new-password", &mut form.new, "New password", true);
    let c = field(ui, theme, ty, confirm, "menu-confirm-password", &mut form.confirm, "Repeat the new password", true);
    if a.changed() || b.changed() || c.changed() {
        form.error = None;
    }
    let mut error = form.error.clone();
    if let Some(message) = &error {
        painter.text(Pos2::new(left, top + 140.0), Align2::LEFT_TOP, widgets::ellipsis(painter, message, ty.regular(ty.caption), width), ty.regular(ty.caption), theme.colors.danger());
    } else {
        painter.text(Pos2::new(left, top + 140.0), Align2::LEFT_TOP, widgets::ellipsis(painter, "At least 8 characters. The current password is checked first.", ty.regular(ty.caption), width), ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    let save = Rect::from_min_size(Pos2::new(left, top + 164.0), Vec2::new(width, 34.0));
    let save_resp = widgets::button_in(ui, theme, ty, focus, save, "Save new password", widgets::ButtonKind::Primary);
    if widgets::activated(ui.ctx(), &save_resp, focus.ring == Some(save)) {
        cmds.push(Cmd::AccountPasswordChange);
    }
    let cancel = Rect::from_min_size(Pos2::new(left, top + 202.0), Vec2::new(96.0, 26.0));
    let cancel_resp = widgets::button_in(ui, theme, ty, focus, cancel, "Cancel", widgets::ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &cancel_resp, focus.ring == Some(cancel)) {
        state.change = None;
        error = None;
    }
    if let Some(form) = state.change.as_mut() {
        form.error = error;
    }
}
