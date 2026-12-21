//! Welcome: the first-run wizard.
//!
//! Five short steps, each of which does something real: the look (theme,
//! accent and size apply at once), the account password (set on the live
//! account, checked through PAM on an installed one), the network (nearby
//! Wi-Fi networks, joined right here) and a last page with the keys worth knowing. Nothing here
//! collects a value it does not use.
//!
//! Layout is computed from the screen size by `card_rect`, `field_rect` and
//! the button rectangles, which the input tests use too, so a test clicks the
//! rectangle a person sees.

use crate::app::{Cmd, WindowId};
use crate::desktop_settings::{DesktopCmd, ACCENTS};
use crate::fonts::Type;
use crate::tokens::{Mode, Theme};
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub struct WelcomeState {
    pub step: usize,
    pub name: String,
    /// The avatar tile picked on the account step. The account manager stores
    /// it with the new account.
    pub avatar: u8,
    pub password: String,
    pub password_confirm: String,
    /// Shown under the fields. Set only when a validation rule fails.
    pub error: Option<String>,
    /// The field that last held the keyboard, and the step it belonged to.
    /// egui's own Tab order reaches the dialog buttons, not the next field, so
    /// the wizard moves focus itself.
    pub last_field: Option<usize>,
    pub focus_step: usize,
    /// The Wi-Fi network picked on the network step, and its password.
    pub wifi_pick: Option<String>,
    pub wifi_password: String,
    /// A join is running.
    pub joining: bool,
}

impl Default for WelcomeState {
    fn default() -> Self {
        Self {
            step: 0,
            // This session already runs as an account, so the form starts
            // with the account name that exists instead of a blank that fails.
            name: live_account(),
            avatar: 0,
            password: String::new(),
            password_confirm: String::new(),
            error: None,
            last_field: None,
            focus_step: 0,
            wifi_pick: None,
            wifi_password: String::new(),
            joining: false,
        }
    }
}

pub const STEPS: usize = 5;
const FIELD_H: f32 = 40.0;
const FIELD_PITCH: f32 = 70.0;

fn step_title(step: usize) -> &'static str {
    match step {
        0 => "Welcome to AetherOS",
        1 => "Make it yours",
        2 => "Your password",
        3 => "Get online",
        _ => "You are ready",
    }
}

fn step_description(step: usize) -> String {
    match step {
        0 if is_live_system() => "A few quick choices and the desktop is yours. This is a live session: what you set here is kept until you shut down. Install AetherOS to keep it.".into(),
        0 => "A few quick choices and the desktop is yours. Everything here can be changed later in Settings.".into(),
        1 => "Pick a theme, an accent colour and how large things should be. Changes show at once.".into(),
        2 => {
            if installed_system() {
                "Type your account password to confirm it. It unlocks the screen and approves system changes.".into()
            } else {
                format!("Choose a password for the `{}` account. It unlocks the screen and approves system changes in this session.", live_account())
            }
        }
        3 => "Connect to Wi-Fi or Ethernet to install apps and updates. You can also do this later from the network icon in the top bar.".into(),
        _ => "A few keys worth knowing:".into(),
    }
}

/// The wizard card, centred and sized to the screen. The old fixed 380 px
/// minimum height was taller than a 720p screen at 2x scale (360 logical
/// points), so the card and its buttons were cut off. It now always fits the
/// logical screen, with a 12 px margin top and bottom.
pub fn card_rect(screen: Rect) -> Rect {
    let width = (screen.width() - 32.0).clamp(300.0, 600.0);
    let height = (screen.height() - 24.0).clamp(240.0, 500.0);
    Rect::from_center_size(screen.center(), Vec2::new(width, height))
}

/// Room kept for the step title and its wrapped description. It scales with
/// the card, so a short card starts its content higher instead of pushing the
/// fields under the footer buttons.
fn content_top(screen: Rect) -> f32 {
    let card = card_rect(screen);
    card.top() + (card.height() * 0.37).clamp(124.0, 176.0)
}

/// Height of an account field and the label-to-field pitch, squeezed to fit
/// between the header and the footer on short screens.
fn field_metrics(screen: Rect) -> (f32, f32) {
    let top = content_top(screen);
    let footer = next_button_rect(screen, 2).top() - 10.0;
    let pitch = (((footer - top - 20.0) / 3.0).clamp(44.0, FIELD_PITCH)).floor();
    let height = (pitch - 20.0).clamp(26.0, FIELD_H);
    (height, pitch)
}

/// The network step: nearby Wi-Fi networks, joined in place. Picking one
/// and pressing Join is the person's approval, so the join runs at once.
#[allow(clippy::too_many_arguments)]
fn wifi_step(
    state: &mut WelcomeState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    info: &Context,
    network: &mut crate::network::Network,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
) {
    let ctx = ui.ctx().clone();
    let connected = network.wifi.iter().find(|w| w.active).map(|w| w.ssid.clone());
    let status = if let Some(ssid) = &connected {
        format!("Connected to {ssid}.")
    } else if info.online {
        "This computer is connected.".to_string()
    } else if network.loading && network.wifi.is_empty() {
        "Looking for networks…".to_string()
    } else if network.loaded && !network.support.nmcli {
        "Wi-Fi can't be set up here. You can skip this step.".to_string()
    } else {
        "Not connected yet.".to_string()
    };
    let online = info.online || connected.is_some();
    widgets::icon(painter, Rect::from_center_size(Pos2::new(left + 10.0, top + 14.0), Vec2::splat(18.0)), widgets::Icon::Wifi, if online { theme.colors.success() } else { theme.colors.text_tertiary() });
    painter.text(Pos2::new(left + 34.0, top + 14.0), Align2::LEFT_CENTER, widgets::ellipsis(painter, &status, ty.medium(ty.body), right - left - 34.0), ty.medium(ty.body), theme.colors.text_primary());
    let mut y = top + 38.0;
    // The result of a join shows under the status; other Network notices
    // belong to the Network window.
    let message = if state.wifi_pick.is_some() { network.auth_error.clone().or_else(|| network.notice.clone()) } else { network.auth_error.clone() };
    if let Some(message) = message {
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, widgets::ellipsis(painter, &message, ty.regular(ty.caption), right - left), ty.regular(ty.caption), theme.colors.text_secondary());
        y += 20.0;
    }

    if let Some(ssid) = state.wifi_pick.clone() {
        let security = network.wifi.iter().find(|w| w.ssid == ssid).map(|w| w.security).unwrap_or(crate::network::Security::Wpa2);
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, widgets::ellipsis(painter, &format!("Password for {ssid}"), ty.medium(ty.meta), right - left), ty.medium(ty.meta), theme.colors.text_secondary());
        let field = Rect::from_min_size(Pos2::new(left, y + 22.0), Vec2::new((right - left - 112.0).max(160.0), 38.0));
        painter.rect_filled(field, theme.radii().component("control"), theme.colors.surface(2));
        painter.rect_stroke(field, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
        let edit = ui.put(
            field.shrink2(Vec2::new(10.0, 6.0)),
            egui::TextEdit::singleline(&mut state.wifi_password)
                .id(egui::Id::new("welcome-wifi-password"))
                .password(true)
                .hint_text(if security.secure() { "Password" } else { "No password needed" })
                .font(ty.regular(ty.body))
                .text_color(theme.colors.text_primary())
                .frame(false),
        );
        let join = Rect::from_min_size(Pos2::new(field.right() + 12.0, field.top()), Vec2::new(100.0, 38.0));
        if !network.loading {
            state.joining = false;
        }
        let join_resp = widgets::button_in(ui, theme, ty, focus, join, if state.joining { "Joining…" } else { "Join" }, widgets::ButtonKind::Primary);
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (widgets::activated(&ctx, &join_resp, focus.ring == Some(join)) || enter) && !network.loading {
            network.request_wifi(&ssid, security, std::mem::take(&mut state.wifi_password));
            if network.pending.is_some() {
                network.approve();
                state.joining = true;
            }
        }
        let back = Rect::from_min_size(Pos2::new(left, field.bottom() + 10.0), Vec2::new(150.0, 32.0));
        let back_resp = widgets::button_in(ui, theme, ty, focus, back, "Other networks", widgets::ButtonKind::Secondary);
        if widgets::activated(&ctx, &back_resp, focus.ring == Some(back)) {
            state.wifi_pick = None;
            state.wifi_password.clear();
            network.auth_error = None;
        }
        if connected.as_deref() == Some(ssid.as_str()) {
            state.wifi_pick = None;
        }
        return;
    }

    let row_h = 34.0;
    let rows = (((bottom - y - 44.0) / row_h).floor().max(0.0) as usize).min(5);
    let mut seen: Vec<&str> = Vec::new();
    let mut shown = 0;
    let list: Vec<crate::network::WifiNetwork> = network.wifi.iter().filter(|w| !w.ssid.is_empty()).cloned().collect();
    for wifi in &list {
        if shown >= rows || seen.contains(&wifi.ssid.as_str()) {
            continue;
        }
        seen.push(&wifi.ssid);
        let row = Rect::from_min_size(Pos2::new(left, y + shown as f32 * row_h), Vec2::new(right - left, row_h - 4.0));
        let resp = ui.interact(row, egui::Id::new(("welcome-wifi", &wifi.ssid)), Sense::click());
        let focused = focus.register(resp.id, row);
        if resp.hovered() || wifi.active {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(painter, theme, row);
        }
        let mark = if wifi.active { "Connected" } else if wifi.security.secure() { "Secured" } else { "Open" };
        let mark_w = painter.layout_no_wrap(mark.to_string(), ty.regular(ty.caption), theme.colors.text_tertiary()).size().x;
        painter.text(Pos2::new(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(painter, &wifi.ssid, ty.regular(ty.body), row.width() - mark_w - 70.0), ty.regular(ty.body), theme.colors.text_primary());
        painter.text(Pos2::new(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, mark, ty.regular(ty.caption), theme.colors.text_tertiary());
        // Signal as three bars.
        for bar in 0..3u8 {
            let lit = wifi.signal > 25 + bar * 25;
            let h = 5.0 + bar as f32 * 3.0;
            let x = row.right() - 26.0 - mark_w - (2 - bar) as f32 * 5.0;
            let r = Rect::from_min_max(Pos2::new(x, row.center().y + 6.0 - h), Pos2::new(x + 3.0, row.center().y + 6.0));
            painter.rect_filled(r, 1.0, if lit { theme.colors.text_secondary() } else { theme.colors.surface(3) });
        }
        if widgets::activated(&ctx, &resp, focused) && !wifi.active {
            state.wifi_pick = Some(wifi.ssid.clone());
            state.wifi_password.clear();
            network.auth_error = None;
            network.notice = None;
        }
        shown += 1;
    }
    if shown == 0 && !network.loading && network.support.nmcli {
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "No Wi-Fi networks found.", ty.regular(ty.meta), theme.colors.text_secondary());
    }
    // Wired, hidden networks and VPNs live in the Network window.
    let more = Rect::from_min_size(Pos2::new(left, bottom - 36.0), Vec2::new(190.0, 32.0));
    let more_resp = widgets::button_in(ui, theme, ty, focus, more, "More network options", widgets::ButtonKind::Secondary);
    if widgets::activated(&ctx, &more_resp, focus.ring == Some(more)) {
        cmds.push(Cmd::Welcome);
        cmds.push(Cmd::Open(WindowId::Network));
    }
    let rescan = Rect::from_min_size(Pos2::new(more.right() + 10.0, more.top()), Vec2::new(100.0, 32.0));
    let rescan_resp = widgets::button_in(ui, theme, ty, focus, rescan, "Refresh", widgets::ButtonKind::Secondary);
    if widgets::activated(&ctx, &rescan_resp, focus.ring == Some(rescan)) {
        network.refresh();
    }
}

/// Text field `index` of the account step; its label sits just above it.
pub fn field_rect(screen: Rect, index: usize) -> Rect {
    let card = card_rect(screen);
    let (height, pitch) = field_metrics(screen);
    Rect::from_min_size(Pos2::new(card.left() + 32.0, content_top(screen) + 20.0 + index as f32 * pitch), Vec2::new(card.width() - 64.0, height))
}

pub fn next_button_rect(screen: Rect, _step: usize) -> Rect {
    let card = card_rect(screen);
    Rect::from_min_size(Pos2::new(card.right() - 32.0 - 172.0, card.bottom() - 32.0 - 40.0), Vec2::new(172.0, 40.0))
}

pub fn prev_button_rect(screen: Rect, step: usize) -> Rect {
    let next = next_button_rect(screen, step);
    Rect::from_min_size(Pos2::new(next.left() - 12.0 - 96.0, next.top()), Vec2::new(96.0, 40.0))
}

fn labels_for_step(step: usize) -> Vec<(&'static str, &'static str, bool)> {
    match step {
        2 => {
            let hint = if installed_system() { "Your account password" } else { "At least 8 characters" };
            vec![("Account name", "Account name", false), ("Password", hint, true), ("Type it again", "Repeat the password", true)]
        }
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
    if password.chars().any(|c| c.is_control()) {
        return Err("Do not use line breaks or control characters in the password.".into());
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

/// What the wizard shows about the running desktop.
pub struct Context {
    pub scale: Option<f32>,
    pub online: bool,
}

/// Create or update the local account that first-run setup configures.
///
/// The account manager owns the name, the password digest and the avatar; the
/// system password (live image or PAM) stays with `apply_account`. A second
/// run of the wizard updates the same account instead of adding another.
pub fn register_account(accounts: &mut crate::accounts::Accounts, name: &str, password: &str, avatar: u8) -> Result<(), String> {
    match accounts.find_by_name(name) {
        Some(account) => {
            let id = account.id.clone();
            if accounts.verify(&id, password).is_ok() {
                accounts.set_avatar(&id, avatar);
                Ok(())
            } else {
                // `apply_account` has already verified or set the system
                // password; keep the local profile digest in step.
                accounts.sync_verified_password(&id, password)?;
                accounts.set_avatar(&id, avatar);
                Ok(())
            }
        }
        None => {
            let account = accounts.create(name, password)?;
            accounts.set_avatar(&account.id, avatar);
            Ok(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(state: &mut WelcomeState, theme: &Theme, ty: &Type, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>, info: &Context, network: &mut crate::network::Network, accounts: &mut crate::accounts::Accounts) {
    let ctx = ui.ctx().clone();
    let screen = ctx.screen_rect();
    let card = card_rect(screen);
    let step = state.step.min(STEPS - 1);
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, theme.colors.surface(0).gamma_multiply(0.92));
    painter.rect_filled(card, theme.radii().component("window"), theme.colors.surface(1));
    painter.rect_stroke(card, theme.radii().component("window"), Stroke::new(1.0, theme.colors.border_subtle()));

    // Progress: one dot per step.
    for i in 0..STEPS {
        let center = Pos2::new(card.left() + 32.0 + i as f32 * 18.0, card.top() + 32.0);
        if i == step {
            painter.rect_filled(Rect::from_center_size(center + Vec2::new(4.0, 0.0), Vec2::new(18.0, 6.0)), 3.0, theme.colors.accent());
        } else {
            painter.circle_filled(center, 3.0, if i < step { theme.colors.accent() } else { theme.colors.border_strong() });
        }
    }
    painter.text(Pos2::new(card.right() - 32.0, card.top() + 32.0), Align2::RIGHT_CENTER, format!("Step {} of {STEPS}", step + 1), ty.regular(ty.caption), theme.colors.text_tertiary());

    // Title and description wrap inside the card, so long text cannot run
    // under a control.
    let wrap = card.width() - 64.0;
    let title = painter.layout(step_title(step).to_string(), ty.semibold(ty.heading * 1.3), theme.colors.text_primary(), wrap);
    let title_pos = Pos2::new(card.left() + 32.0, card.top() + 56.0);
    let title_h = title.size().y;
    painter.galley(title_pos, title, theme.colors.text_primary());
    let desc = painter.layout(step_description(step), ty.regular(ty.body), theme.colors.text_secondary(), wrap);
    painter.galley(Pos2::new(card.left() + 32.0, title_pos.y + title_h + 10.0), desc, theme.colors.text_secondary());

    let top = content_top(screen);
    let left = card.left() + 32.0;
    let right = card.right() - 32.0;
    let mut submit_with_enter = false;
    // Top of the footer buttons: every step fits its rows between the header
    // and this line, so a short card never runs under the buttons.
    let footer_top = next_button_rect(screen, step).top();

    match step {
        0 => {
            let lines = [
                (widgets::Icon::Sun, "Choose how it looks"),
                (widgets::Icon::Lock, "Set your password"),
                (widgets::Icon::Wifi, "Connect to a network"),
            ];
            let pitch = (((footer_top - 12.0 - top) / 3.0).clamp(30.0, 40.0)).floor();
            for (i, (icon, text)) in lines.iter().enumerate() {
                let y = top + 4.0 + i as f32 * pitch;
                widgets::icon(&painter, Rect::from_center_size(Pos2::new(left + 10.0, y + 10.0), Vec2::splat(18.0)), *icon, theme.colors.accent());
                painter.text(Pos2::new(left + 34.0, y + 10.0), Align2::LEFT_CENTER, *text, ty.regular(ty.body), theme.colors.text_primary());
            }
        }
        1 => {
            // Three rows. On a tall card each row has a label above its
            // control; on a short card (720p at 2x) label and control share
            // one line so nothing is cut off or painted over the next row.
            let avail = (footer_top - 12.0 - top).max(60.0);
            let pitch = (avail / 3.0).floor().clamp(34.0, 72.0);
            let inline = pitch < 62.0;
            let row = |i: usize| top + i as f32 * pitch;
            let control_y = |i: usize| if inline { row(i) + (pitch - 30.0) * 0.5 } else { row(i) + 22.0 };
            let control_h = if inline { 30.0 } else { 36.0 };
            let label_w = if inline { 120.0_f32.min((right - left) * 0.32) } else { 0.0 };
            let control_left = left + label_w;
            let control_w = if inline { (right - control_left).min(190.0) } else { (right - left).min(220.0) };
            painter.text(Pos2::new(left, if inline { row(0) + pitch * 0.5 } else { row(0) }), if inline { Align2::LEFT_CENTER } else { Align2::LEFT_TOP }, "Theme", ty.medium(ty.meta), theme.colors.text_secondary());
            let theme_rect = Rect::from_min_size(Pos2::new(control_left, control_y(0)), Vec2::new(control_w, control_h));
            if let Some(pick) = crate::screens::settings::segmented_with_id(ui, theme, ty, focus, theme_rect, &["Light", "Dark"], if theme.mode == Mode::Dark { 1 } else { 0 }, "welcome-theme") {
                cmds.push(Cmd::SetMode(if pick == 0 { Mode::Light } else { Mode::Dark }));
            }
            painter.text(Pos2::new(left, if inline { row(1) + pitch * 0.5 } else { row(1) }, ), if inline { Align2::LEFT_CENTER } else { Align2::LEFT_TOP }, "Accent colour", ty.medium(ty.meta), theme.colors.text_secondary());
            let current = theme.accent;
            let swatch = if inline { 26.0 } else { 32.0 };
            let step = if inline { 31.0 } else { 38.0 };
            for (i, (name, hex)) in ACCENTS.iter().enumerate() {
                let rgb = crate::prefs::parse_hex(hex).unwrap_or([0, 0, 0]);
                let fill = crate::tokens::parse_hex(hex).unwrap_or(theme.colors.border_strong());
                let top_y = if inline { row(1) + (pitch - swatch) * 0.5 } else { row(1) + 22.0 };
                let rect = Rect::from_min_size(Pos2::new(control_left + i as f32 * step, top_y), Vec2::splat(swatch));
                let resp = ui.interact(rect, egui::Id::new(("welcome-accent", i)), Sense::click());
                let focused = focus.register(resp.id, rect);
                painter.circle_filled(rect.center(), swatch * 0.375, fill);
                let chosen = current == Some(rgb) || (current.is_none() && i == 0);
                if chosen {
                    painter.circle_stroke(rect.center(), swatch * 0.47, Stroke::new(2.0, theme.colors.text_primary()));
                }
                if focused {
                    widgets::focus_ring(&painter, theme, rect);
                }
                let resp = resp.on_hover_text(*name);
                if widgets::activated(&ctx, &resp, focused) {
                    cmds.push(Cmd::Desktop(DesktopCmd::Accent(if i == 0 { None } else { Some(hex.to_string()) })));
                }
            }
            painter.text(Pos2::new(left, if inline { row(2) + pitch * 0.5 } else { row(2) }), if inline { Align2::LEFT_CENTER } else { Align2::LEFT_TOP }, "Text size", ty.medium(ty.meta), theme.colors.text_secondary());
            let labels = ["Auto", "100%", "125%", "150%", "175%", "200%"];
            let selected = match info.scale {
                None => 0,
                Some(v) => crate::prefs::SCALE_STEPS.iter().position(|x| (*x - v).abs() < 0.01).map(|i| i + 1).unwrap_or(0),
            };
            let scale_w = if inline { (right - control_left).min(240.0) } else { (right - left).min(420.0) };
            let scale_rect = Rect::from_min_size(Pos2::new(control_left, control_y(2)), Vec2::new(scale_w, control_h));
            if let Some(pick) = crate::screens::settings::segmented_with_id(ui, theme, ty, focus, scale_rect, &labels, selected, "welcome-scale") {
                cmds.push(Cmd::Desktop(DesktopCmd::Scale(if pick == 0 { None } else { Some(crate::prefs::SCALE_STEPS[pick - 1]) })));
            }
        }
        2 => submit_with_enter = account_fields(state, theme, ty, ui, focus, &painter, screen),
        3 => wifi_step(state, theme, ty, ui, &painter, focus, cmds, info, network, left, right, top, next_button_rect(screen, step).top() - 12.0),
        _ => {
            let keys = [("Super", "Open applications and search"), ("Super + L", "Lock the screen"), ("Alt + Tab", "Switch windows"), ("Super + Left / Right", "Put a window on half the screen")];
            let pitch = (((footer_top - 12.0 - top) / 4.0).clamp(28.0, 38.0)).floor();
            for (i, (key, what)) in keys.iter().enumerate() {
                let y = top + i as f32 * pitch;
                let chip_font = ty.mono(ty.meta);
                let w = painter.layout_no_wrap(key.to_string(), chip_font.clone(), Color32::WHITE).size().x + 16.0;
                let chip = Rect::from_min_size(Pos2::new(left, y), Vec2::new(w, 26.0));
                painter.rect_filled(chip, 6.0, theme.colors.surface(3));
                painter.text(chip.center(), Align2::CENTER_CENTER, *key, chip_font, theme.colors.text_primary());
                painter.text(Pos2::new(left + 200.0, chip.center().y), Align2::LEFT_CENTER, *what, ty.regular(ty.body), theme.colors.text_secondary());
            }
        }
    }

    // Footer: Back and Next on the right; Install on the left of the first
    // page of the live system.
    let next_rect = next_button_rect(screen, step);
    let prev_rect = prev_button_rect(screen, step);
    let footer_top = next_rect.top();
    let next_label = match step {
        0 => "Get started",
        2 if installed_system() => "Confirm",
        2 => "Set password",
        4 => "Start using AetherOS",
        _ => "Next",
    };
    if step > 0 {
        let prev = widgets::button_in(ui, theme, ty, focus, prev_rect, "Back", widgets::ButtonKind::Ghost);
        if widgets::activated(&ctx, &prev, focus.ring == Some(prev_rect)) {
            state.error = None;
            state.step = step - 1;
        }
    } else if is_live_system() {
        let install = Rect::from_min_size(Pos2::new(card.left() + 32.0, next_rect.top()), Vec2::new(170.0, 40.0));
        let resp = widgets::button_in(ui, theme, ty, focus, install, "Install AetherOS", widgets::ButtonKind::Ghost);
        if widgets::activated(&ctx, &resp, focus.ring == Some(install)) {
            cmds.push(Cmd::Welcome);
            cmds.push(Cmd::InstallAetherOS);
        }
    }
    let next = widgets::button_in(ui, theme, ty, focus, next_rect, next_label, widgets::ButtonKind::Primary);
    let next_clicked = widgets::activated(&ctx, &next, focus.ring == Some(next_rect)) || submit_with_enter;
    if next_clicked {
        let blocked = if step == 2 {
            let checked = validate_account(&state.name, &state.password).and_then(|()| {
                if state.password != state.password_confirm {
                    return Err("The two passwords do not match.".into());
                }
                apply_account(&state.name, &state.password)?;
                register_account(accounts, state.name.trim(), &state.password, state.avatar)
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
            if step + 1 < STEPS {
                state.step = step + 1;
            } else {
                cmds.push(Cmd::Welcome);
            }
        }
    }

    if let Some(error) = &state.error {
        let galley = painter.layout(error.clone(), ty.regular(ty.meta), theme.colors.danger(), card.width() - 64.0);
        painter.galley(Pos2::new(card.left() + 32.0, next_rect.top() - 12.0 - galley.size().y), galley, theme.colors.danger());
    }
}

/// The account step's three fields and the avatar picker. Returns true when
/// Enter asks to continue.
fn account_fields(state: &mut WelcomeState, theme: &Theme, ty: &Type, ui: &mut Ui, focus: &mut Focus, painter: &egui::Painter, screen: Rect) -> bool {
    let labels = labels_for_step(2);
    // The avatar tiles sit beside the name field, so the three fields keep
    // their rows on every card height. Six tiles in the card's own palette.
    let name_rect = field_rect(screen, 0);
    let picker_w = 190.0_f32.min(name_rect.width() * 0.42);
    let picker_left = name_rect.right() - picker_w;
    let name_width = (name_rect.width() - picker_w - 12.0).max(140.0);
    painter.text(Pos2::new(picker_left, name_rect.top() - 6.0), Align2::LEFT_BOTTOM, "Avatar", ty.medium(ty.meta), theme.colors.text_secondary());
    let gap = 6.0;
    let cell = (picker_w - gap * (crate::accounts::AVATAR_TILES as f32 - 1.0)) / crate::accounts::AVATAR_TILES as f32;
    let size = cell.min(name_rect.height()).clamp(18.0, 30.0);
    for tile in 0..crate::accounts::AVATAR_TILES as u8 {
        let rect = Rect::from_center_size(
            Pos2::new(picker_left + cell * 0.5 + tile as f32 * (cell + gap), name_rect.center().y),
            Vec2::splat(size),
        );
        let response = ui.interact(rect, egui::Id::new(("welcome-avatar", tile)), Sense::click());
        let focused = focus.register(response.id, rect);
        let chosen = state.avatar == tile;
        let preview = crate::accounts::avatar_preview(&state.name, tile);
        crate::screens::accounts::draw_avatar(painter, theme, ty, rect, Some(&preview), chosen || focused);
        if widgets::activated(ui.ctx(), &response, focused) {
            state.avatar = tile;
        }
    }
    let ids: Vec<egui::Id> = labels.iter().map(|(label, _, _)| egui::Id::new(("welcome-field", *label))).collect();
    let mut typed = false;
    let mut focused_index: Option<usize> = None;
    // Tab and Enter are read before the text widgets are added, because a
    // focused `TextEdit` consumes both events itself.
    if state.focus_step != 2 {
        state.last_field = None;
        state.focus_step = 2;
    }
    let mut submit = false;
    let shift = ui.input(|i| i.modifiers.shift);
    let tab_mod = if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
    let tab_pressed = ui.input(|i| i.key_pressed(egui::Key::Tab));
    let focused_now = ids.iter().position(|id| ui.memory(|memory| memory.has_focus(*id)));
    if let Some(index) = focused_now.or(state.last_field) {
        if tab_pressed {
            let target = if shift { (index + ids.len() - 1) % ids.len() } else { (index + 1) % ids.len() };
            ui.memory_mut(|memory| memory.request_focus(ids[target]));
            ui.input_mut(|i| {
                i.consume_key(tab_mod, egui::Key::Tab);
            });
            state.last_field = Some(target);
        } else if focused_now.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            submit = true;
        }
    }
    let mut values: Vec<&mut String> = vec![&mut state.name, &mut state.password, &mut state.password_confirm];
    for (index, ((label, hint, secret), value)) in labels.iter().zip(values.iter_mut()).enumerate() {
        let full = field_rect(screen, index);
        let rect = if index == 0 { Rect::from_min_size(full.min, Vec2::new(name_width, full.height())) } else { full };
        let radius = theme.radii().component("input");
        painter.text(Pos2::new(rect.left(), rect.top() - 6.0), Align2::LEFT_BOTTOM, *label, ty.medium(ty.meta), theme.colors.text_secondary());
        painter.rect_filled(rect, radius, theme.colors.surface(0));
        painter.rect_stroke(rect, radius, Stroke::new(1.0, theme.colors.border_strong()));
        let inner = rect.shrink2(Vec2::new(12.0, (rect.height() - ty.body * 1.25).max(2.0) * 0.5));
        let response = widgets::put(ui, inner, |ui| {
            ui.add(
                egui::TextEdit::singleline(*value)
                    .id(ids[index])
                    .frame(false)
                    .hint_text(egui::RichText::new(*hint).color(theme.colors.text_disabled()))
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
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(ids[index], egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: false, escape: false });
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
    submit
}
