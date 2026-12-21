//! Aether Web: the browser surface drawn by the shell, in Aether Violet.
//!
//! A rail of six places, optional sidebar tabs, one pill address bar and a
//! page area. The page area is honest about what it is: the chrome and session
//! Aether owns, with the Gecko engine rendering pages in its own surface. The
//! start page is drawn here; a loaded tab shows its security state, its
//! measurements and the actions Aether may take.
//!
//! Nothing in this file invents content: no fake page text, no invented frame
//! times, no download progress Aether did not see. The status strip under the
//! toolbar reports only actions this window actually took.

use crate::browser::{
    display_url, download_risk, host, security, Browser, DownloadState, Layout, LibraryTab,
    PermissionKind, Risk, Section, Security, Tab, Tracking,
};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

const RAIL: f32 = 60.0;
const TAB_PANEL: f32 = 248.0;
const TOOLBAR: f32 = 48.0;
const STATUS: f32 = 26.0;

pub fn draw(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));

    let rail_width = RAIL.min(body.width() * 0.3);
    let rail = Rect::from_min_size(body.min, Vec2::new(rail_width, body.height()));
    painter.rect_filled(rail, 0.0, theme.colors.surface(1));
    painter.line_segment(
        [Pos2::new(rail.right(), rail.top()), Pos2::new(rail.right(), rail.bottom())],
        Stroke::new(1.0, theme.colors.border_subtle()),
    );

    // The mark is Aether Flow's, not Zen's: the derived build uses its own name
    // and icons.
    let mark = Rect::from_center_size(Pos2::new(rail.center().x, rail.top() + 30.0), Vec2::splat(28.0));
    painter.rect_filled(mark, theme.radii().component("control"), theme.colors.accent());
    painter.text(mark.center(), Align2::CENTER_CENTER, "A", ty.semibold(ty.body), theme.colors.on_accent());

    for (index, section) in Section::ALL.iter().enumerate() {
        let rect = Rect::from_center_size(Pos2::new(rail.center().x, rail.top() + 80.0 + index as f32 * 44.0), Vec2::splat(38.0));
        let response = ui.interact(rect, egui::Id::new(("zl-rail", index)), Sense::click());
        let focused = focus.register(response.id, rect);
        let selected = state.section == *section;
        if selected {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.accent_muted());
            let bar = Rect::from_center_size(Pos2::new(rect.left() + 2.0, rect.center().y), Vec2::new(3.0, 18.0));
            painter.rect_filled(bar, 1.5, theme.colors.accent());
        } else if response.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, rect);
        }
        let icon = match section {
            Section::Browse => Icon::Window,
            Section::Library => Icon::Folder,
            Section::Performance => Icon::Bolt,
            Section::Privacy => Icon::Shield,
            Section::Ai => Icon::Aether,
            Section::Engine => Icon::Chip,
        };
        widgets::icon(
            &painter,
            Rect::from_center_size(rect.center(), Vec2::splat(18.0)),
            icon,
            if selected { theme.colors.accent() } else { theme.colors.text_tertiary() },
        );
        if widgets::activated(ui.ctx(), &response, focused) {
            state.section = *section;
            state.menu = None;
        }
        if response.hovered() {
            let width = painter.layout_no_wrap(section.label().into(), ty.regular(ty.meta), theme.colors.text_primary()).size().x + 20.0;
            let tip = Rect::from_min_size(Pos2::new(rect.right() + 8.0, rect.center().y - 13.0), Vec2::new(width, 26.0));
            painter.rect_filled(tip, theme.radii().component("control"), theme.colors.surface(4));
            painter.rect_stroke(tip, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
            painter.text(tip.center(), Align2::CENTER_CENTER, section.label(), ty.regular(ty.meta), theme.colors.text_primary());
        }
    }

    let private = state.active_tab().map(|tab| tab.private).unwrap_or(false);
    let foot = Rect::from_min_size(Pos2::new(rail.left() + 6.0, rail.bottom() - 56.0), Vec2::new(rail.width() - 12.0, 44.0));
    let chip = Rect::from_center_size(Pos2::new(foot.center().x, foot.center().y), Vec2::new((rail.width() - 20.0).min(52.0), 22.0));
    painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
    painter.text(
        chip.center(),
        Align2::CENTER_CENTER,
        if private { "Private" } else { "Local" },
        ty.medium(ty.caption),
        if private { theme.colors.accent() } else { theme.colors.text_tertiary() },
    );

    let main = Rect::from_min_max(Pos2::new(rail.right(), body.top()), body.max);
    if main.width() < 120.0 || main.height() < 100.0 {
        return;
    }

    match state.section {
        Section::Browse => browse(state, theme, ty, ui, main, focus),
        _ => settings(state, theme, ty, ui, main, focus),
    }
}

// ---------------------------------------------------------------------------
// Browse
// ---------------------------------------------------------------------------

fn browse(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let vertical = state.prefs.layout == Layout::Vertical && area.width() >= 660.0;
    let (tabs_panel, mut chrome) = if vertical {
        let width = TAB_PANEL.min(area.width() * 0.38);
        (Some(Rect::from_min_size(area.min, Vec2::new(width, area.height()))), Rect::from_min_max(Pos2::new(area.left() + width, area.top()), area.max))
    } else {
        (None, area)
    };

    if let Some(panel) = tabs_panel {
        painter.rect_filled(panel, 0.0, theme.colors.surface(1));
        painter.line_segment(
            [Pos2::new(panel.right(), panel.top()), Pos2::new(panel.right(), panel.bottom())],
            Stroke::new(1.0, theme.colors.border_subtle()),
        );
        let header = Rect::from_min_size(Pos2::new(panel.left() + 16.0, panel.top() + 14.0), Vec2::new(panel.width() - 32.0, 20.0));
        painter.text(header.left_center(), Align2::LEFT_CENTER, "TABS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let count = Rect::from_center_size(Pos2::new(header.right() - 9.0, header.center().y), Vec2::new(26.0, 20.0));
        painter.rect_filled(count, theme.radii().component("control"), theme.colors.surface(2));
        painter.text(count.center(), Align2::CENTER_CENTER, format!("{}", state.tabs.len()), ty.medium(ty.caption), theme.colors.text_secondary());
        tabs_list(state, theme, ty, ui, panel, focus, panel.top() + 46.0, panel.bottom() - 96.0, true);

        let new_tab = Rect::from_min_size(Pos2::new(panel.left() + 12.0, panel.bottom() - 88.0), Vec2::new(panel.width() - 24.0, 34.0));
        if small_button(ui, theme, ty, focus, new_tab, "+  New tab", ButtonKind::Primary) {
            state.open_tab("about:newtab", false, "New tab");
        }
        let reopen = Rect::from_min_size(Pos2::new(panel.left() + 12.0, panel.bottom() - 48.0), Vec2::new(panel.width() - 24.0, 30.0));
        let can_reopen = state.closed.is_some();
        if can_reopen {
            if small_button(ui, theme, ty, focus, reopen, "Reopen closed tab", ButtonKind::Ghost) {
                state.reopen_closed();
            }
        } else {
            painter.text(reopen.center(), Align2::CENTER_CENTER, "Reopen closed tab", ty.medium(ty.meta), theme.colors.text_disabled());
        }
    } else {
        let strip = Rect::from_min_size(chrome.min, Vec2::new(chrome.width(), 40.0));
        painter.rect_filled(strip, 0.0, theme.colors.surface(1));
        tabs_strip(state, theme, ty, ui, strip, focus);
        chrome = Rect::from_min_max(Pos2::new(chrome.left(), strip.bottom()), chrome.max);
        let layout_btn = Rect::from_center_size(Pos2::new(strip.right() - 24.0, strip.center().y), Vec2::splat(26.0));
        if click(ui, focus, layout_btn, "zl-layout") {
            state.prefs.layout = Layout::Vertical;
            state.save();
        }
        if ui.rect_contains_pointer(layout_btn) {
            painter.rect_filled(layout_btn, theme.radii().component("control"), theme.colors.surface(2));
        }
        widgets::icon(&painter, Rect::from_center_size(layout_btn.center(), Vec2::splat(15.0)), Icon::Grid, theme.colors.text_secondary());
        paint_new_tab_button(state, theme, ty, ui, &painter, strip, focus);
    }

    let toolbar = Rect::from_min_size(chrome.min, Vec2::new(chrome.width(), TOOLBAR));
    draw_toolbar(state, theme, ty, ui, &painter, toolbar, focus);
    let status = Rect::from_min_size(Pos2::new(chrome.left(), toolbar.bottom()), Vec2::new(chrome.width(), STATUS));
    draw_status(state, theme, ty, &painter, status);
    let page = Rect::from_min_max(Pos2::new(chrome.left(), status.bottom()), chrome.max);
    if page.height() < 60.0 {
        return;
    }
    draw_page(state, theme, ty, ui, &painter, page, focus);

    if state.pending.is_some() {
        approval(state, theme, ty, ui, &painter, page, focus);
    }
}

fn tabs_strip(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, strip: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let mut x = strip.left() + 8.0;
    let max = strip.right() - 52.0;
    for (index, tab) in state.tabs.clone().iter().enumerate() {
        let width = 176.0_f32.min(max - x - 6.0);
        if width < 60.0 {
            break;
        }
        let rect = Rect::from_min_size(Pos2::new(x, strip.top() + 6.0), Vec2::new(width, strip.height() - 12.0));
        x += width + 6.0;
        let response = ui.interact(rect, egui::Id::new(("zl-strip-tab", index)), Sense::click());
        let focused = focus.register(response.id, rect);
        let selected = state.active == Some(tab.id);
        if selected {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(3));
            painter.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.accent_muted()));
        } else if response.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, rect);
        }
        tab_dot(&painter, theme, Rect::from_center_size(Pos2::new(rect.left() + 13.0, rect.center().y), Vec2::splat(6.0)), tab);
        painter.text(
            Pos2::new(rect.left() + 24.0, rect.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &tab.title, ty.medium(ty.meta), rect.width() - 50.0),
            ty.medium(ty.meta),
            if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        let close = Rect::from_center_size(Pos2::new(rect.right() - 13.0, rect.center().y), Vec2::splat(18.0));
        painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
        if ui.interact(close, egui::Id::new(("zl-strip-close", index)), Sense::click()).clicked() {
            state.close_tab(tab.id);
            return;
        }
        if ui.interact(rect, egui::Id::new(("zl-strip-ctx", index)), Sense::click()).secondary_clicked() {
            state.menu = Some(tab.id);
            state.select_tab(tab.id);
        } else if widgets::activated(ui.ctx(), &response, focused) {
            state.select_tab(tab.id);
            state.menu = None;
        }
    }
    if x > max - 8.0 {
        painter.text(Pos2::new(strip.right() - 40.0, strip.center().y), Align2::RIGHT_CENTER, "⋯", ty.medium(ty.meta), theme.colors.text_tertiary());
    }
}

fn paint_new_tab_button(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, strip: Rect, focus: &mut Focus) {
    let plus = Rect::from_center_size(Pos2::new(strip.right() - 52.0, strip.center().y), Vec2::splat(26.0));
    if ui.rect_contains_pointer(plus) {
        painter.rect_filled(plus, theme.radii().component("control"), theme.colors.surface(2));
    }
    painter.text(plus.center(), Align2::CENTER_CENTER, "+", ty.medium(ty.heading), theme.colors.text_secondary());
    if click(ui, focus, plus, "zl-strip-new") {
        state.open_tab("about:newtab", false, "New tab");
    }
}

fn tabs_list(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, panel: Rect, focus: &mut Focus, top: f32, bottom: f32, sidebar: bool) {
    let painter = ui.painter().clone();
    let row_h = 52.0;
    let mut anchor: Option<(u64, Rect)> = None;
    let tabs = state.tabs.clone();
    for (index, tab) in tabs.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(panel.left() + 8.0, top + index as f32 * row_h), Vec2::new(panel.width() - 16.0, row_h - 4.0));
        if row.bottom() > bottom {
            break;
        }
        let response = ui.interact(row, egui::Id::new(("zl-tab", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let selected = state.active == Some(tab.id);
        if selected {
            painter.rect_filled(row, theme.radii().component("card"), theme.colors.accent_muted());
            let bar = Rect::from_center_size(Pos2::new(row.left() + 2.0, row.center().y), Vec2::new(3.0, 26.0));
            painter.rect_filled(bar, 1.5, theme.colors.accent());
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("card"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        tab_dot(&painter, theme, Rect::from_center_size(Pos2::new(row.left() + 18.0, row.center().y), Vec2::splat(7.0)), tab);
        painter.text(
            Pos2::new(row.left() + 32.0, row.center().y - 8.0),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &tab.title, ty.medium(ty.meta), row.width() - 62.0),
            ty.medium(ty.meta),
            if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        painter.text(
            Pos2::new(row.left() + 32.0, row.center().y + 9.0),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &format!("{} · {}", host(&tab.url), tab.state_label().to_lowercase()), ty.regular(ty.caption), row.width() - 62.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let close = Rect::from_center_size(Pos2::new(row.right() - 14.0, row.center().y), Vec2::splat(20.0));
        if response.hovered() || selected {
            painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
            if ui.interact(close, egui::Id::new(("zl-tab-close", index)), Sense::click()).clicked() {
                state.close_tab(tab.id);
                state.menu = None;
                return;
            }
        }
        if ui.interact(row, egui::Id::new(("zl-tab-menu", index)), Sense::click()).secondary_clicked() {
            state.menu = Some(tab.id);
            anchor = Some((tab.id, row));
            state.select_tab(tab.id);
        } else if widgets::activated(ui.ctx(), &response, focused) {
            state.select_tab(tab.id);
            state.menu = None;
        }
    }

    if let Some((id, rect)) = anchor {
        tab_menu(state, theme, ty, ui, &painter, rect, id, focus);
    } else if let Some(id) = state.menu {
        if let Some(index) = state.tabs.iter().position(|tab| tab.id == id) {
            let rect = Rect::from_min_size(Pos2::new(panel.left() + 8.0, top + index as f32 * row_h), Vec2::new(panel.width() - 16.0, row_h - 4.0));
            tab_menu(state, theme, ty, ui, &painter, rect, id, focus);
        }
    }
}

fn tab_menu(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, anchor: Rect, id: u64, focus: &mut Focus) {
    let Some(tab) = state.tabs.iter().find(|tab| tab.id == id).cloned() else {
        state.menu = None;
        return;
    };
    let items: [(&str, &str); 7] = [
        (if tab.sleeping { "Wake tab" } else { "Sleep tab" }, if tab.sleeping { "wake" } else { "sleep" }),
        (if tab.pinned { "Unpin tab" } else { "Pin tab" }, "pin"),
        ("Duplicate tab", "duplicate"),
        (if state.is_bookmarked(&tab.url) { "Remove bookmark" } else { "Bookmark" }, "bookmark"),
        ("Move left", "left"),
        ("Move right", "right"),
        ("Close tab", "close"),
    ];
    let width = 184.0;
    let height = 14.0 + items.len() as f32 * 30.0;
    let bounds = ui.clip_rect();
    let x = (anchor.right() + 8.0).min(bounds.right() - width - 8.0);
    let y = anchor.top().min(bounds.bottom() - height - 8.0).max(bounds.top() + 8.0);
    let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, height));
    painter.rect_filled(rect.translate(Vec2::new(0.0, 3.0)), theme.radii().component("menu"), egui::Color32::from_black_alpha(60));
    painter.rect_filled(rect, theme.radii().component("menu"), theme.colors.surface(4));
    painter.rect_stroke(rect, theme.radii().component("menu"), Stroke::new(1.0, theme.colors.border_strong()));
    for (index, (label, action)) in items.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(rect.left() + 4.0, rect.top() + 7.0 + index as f32 * 30.0), Vec2::new(rect.width() - 8.0, 28.0));
        let hovered = ui.rect_contains_pointer(row);
        if hovered {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
        }
        painter.text(Pos2::new(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, *label, ty.regular(ty.meta), theme.colors.text_primary());
        if click(ui, focus, row, &format!("zl-menu-{index}")) {
            match *action {
                "sleep" | "wake" => state.toggle_sleep(id),
                "pin" => state.toggle_pin(id),
                "duplicate" => {
                    state.duplicate_tab(id);
                }
                "bookmark" => {
                    state.select_tab(id);
                    state.toggle_bookmark();
                }
                "left" => {
                    state.move_tab(id, -1);
                }
                "right" => {
                    state.move_tab(id, 1);
                }
                _ => state.close_tab(id),
            }
            state.menu = None;
        }
    }
    let outside = ui.interact(bounds, egui::Id::new("zl-menu-outside"), Sense::click());
    if outside.clicked() && !rect.contains(outside.interact_pointer_pos().unwrap_or(Pos2::ZERO)) {
        state.menu = None;
    }
}

fn tab_dot(painter: &egui::Painter, theme: &Theme, rect: Rect, tab: &Tab) {
    let color = if tab.private {
        theme.colors.accent()
    } else if tab.sleeping {
        theme.colors.text_disabled()
    } else if tab.audible && !tab.muted {
        theme.colors.success()
    } else {
        theme.colors.text_tertiary()
    };
    painter.circle_filled(rect.center(), 3.0, color);
}

fn draw_toolbar(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, rect: Rect, focus: &mut Focus) {
    painter.rect_filled(rect, 0.0, theme.colors.surface(0));
    painter.line_segment([Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())], Stroke::new(1.0, theme.colors.border_subtle()));

    let mut x = rect.left() + 10.0;
    // Back and Forward act on this window's own stack; they are visibly
    // disabled when there is nowhere to go.
    let back = Rect::from_center_size(Pos2::new(x + 14.0, rect.center().y), Vec2::splat(28.0));
    x += 32.0;
    let forward = Rect::from_center_size(Pos2::new(x + 14.0, rect.center().y), Vec2::splat(28.0));
    x += 32.0;
    let can_back = state.can_go_back();
    let can_forward = state.can_go_forward();
    for (button, enabled, glyph, id) in [(back, can_back, "←", "zl-back"), (forward, can_forward, "→", "zl-forward")] {
        if enabled && ui.rect_contains_pointer(button) {
            painter.rect_filled(button, theme.radii().component("control"), theme.colors.surface(2));
        }
        painter.text(
            button.center(),
            Align2::CENTER_CENTER,
            glyph,
            ty.medium(ty.body),
            if enabled { theme.colors.text_secondary() } else { theme.colors.text_disabled() },
        );
        if enabled && click(ui, focus, button, id) {
            if id == "zl-back" {
                state.go_back();
            } else {
                state.go_forward();
            }
        }
    }
    let reload = Rect::from_center_size(Pos2::new(x + 14.0, rect.center().y), Vec2::splat(28.0));
    x += 32.0;
    if ui.rect_contains_pointer(reload) {
        painter.rect_filled(reload, theme.radii().component("control"), theme.colors.surface(2));
    }
    widgets::icon(painter, Rect::from_center_size(reload.center(), Vec2::splat(15.0)), Icon::Refresh, theme.colors.text_secondary());
    if click(ui, focus, reload, "zl-reload") {
        state.notice = Some("Reloading is owned by the Gecko surface; the tab is still here when it returns.".into());
    }

    // The address pill: lock, the field, and the security word inside it.
    let right = 108.0;
    let field = Rect::from_min_size(Pos2::new(x + 4.0, rect.top() + 8.0), Vec2::new((rect.right() - right - x - 12.0).max(80.0), rect.height() - 16.0));
    painter.rect_filled(field, theme.radii().component("input"), theme.colors.surface(2));
    painter.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));

    let active_security = state.active_tab().map(|tab| security(&tab.url)).unwrap_or(Security::Internal);
    let lock = Rect::from_center_size(Pos2::new(field.left() + 16.0, field.center().y), Vec2::splat(13.0));
    let lock_color = match active_security {
        Security::Secure => theme.colors.success(),
        Security::Insecure => theme.colors.danger(),
        _ => theme.colors.text_tertiary(),
    };
    widgets::icon(painter, lock, Icon::Lock, lock_color);
    let chip_w = painter.layout_no_wrap(active_security.label().into(), ty.medium(ty.caption), theme.colors.text_primary()).size().x + 16.0;
    let chip = Rect::from_min_size(Pos2::new(field.right() - 8.0 - chip_w, field.center().y - 9.0), Vec2::new(chip_w, 18.0));
    painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(3));
    painter.text(chip.center(), Align2::CENTER_CENTER, active_security.label(), ty.medium(ty.caption), lock_color);

    let text_rect = Rect::from_min_max(
        Pos2::new(field.left() + 32.0, field.top() + 6.0),
        Pos2::new(chip.left() - 8.0, field.bottom() - 6.0),
    );
    let response = ui.put(
        text_rect,
        egui::TextEdit::singleline(&mut state.address)
            .hint_text("Search or enter an address")
            .font(ty.regular(ty.meta))
            .frame(false)
            .desired_width(text_rect.width()),
    );
    if response.lost_focus() && ui.ctx().input(|input| input.key_pressed(egui::Key::Enter)) {
        state.submit_address();
    }
    if response.has_focus() {
        painter.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.5, theme.colors.focus_ring()));
    }

    let star = Rect::from_center_size(Pos2::new(field.right() + 20.0, field.center().y), Vec2::splat(24.0));
    let bookmarked = state.active_tab().map(|tab| state.is_bookmarked(&tab.url)).unwrap_or(false);
    if ui.rect_contains_pointer(star) {
        painter.rect_filled(star, theme.radii().component("control"), theme.colors.surface(2));
    }
    if click(ui, focus, star, "zl-star") {
        state.toggle_bookmark();
    }
    painter.text(
        star.center(),
        Align2::CENTER_CENTER,
        if bookmarked { "★" } else { "☆" },
        ty.regular(ty.body),
        if bookmarked { theme.colors.accent() } else { theme.colors.text_secondary() },
    );

    let shield = Rect::from_center_size(Pos2::new(field.right() + 48.0, field.center().y), Vec2::splat(24.0));
    if ui.rect_contains_pointer(shield) {
        painter.rect_filled(shield, theme.radii().component("control"), theme.colors.surface(2));
    }
    if click(ui, focus, shield, "zl-shield") {
        state.section = Section::Privacy;
    }
    widgets::icon(painter, Rect::from_center_size(shield.center(), Vec2::splat(15.0)), Icon::Shield, theme.colors.text_secondary());

    let more = Rect::from_center_size(Pos2::new(field.right() + 78.0, field.center().y), Vec2::splat(24.0));
    if ui.rect_contains_pointer(more) {
        painter.rect_filled(more, theme.radii().component("control"), theme.colors.surface(2));
    }
    if click(ui, focus, more, "zl-tuner") {
        state.section = Section::Library;
    }
    painter.text(more.center(), Align2::CENTER_CENTER, "···", ty.medium(ty.body), theme.colors.text_secondary());

    // Hand the current address to the engine. It is the one action here that
    // opens a real window, and it asks first.
    let open = Rect::from_min_size(Pos2::new(rect.right() - 92.0, rect.top() + 10.0), Vec2::new(80.0, rect.height() - 20.0));
    if small_button(ui, theme, ty, focus, open, "Open", ButtonKind::Secondary) {
        if let Some(tab) = state.active_tab() {
            let url = tab.url.clone();
            let private = tab.private;
            if url == "about:newtab" {
                state.notice = Some("Type an address first; the start page is not a website.".into());
            } else {
                state.request_open(&url, private);
            }
        }
    }

    if !state.support.ready() && state.loaded {
        painter.rect_filled(Rect::from_min_size(Pos2::new(field.left(), field.top() + 2.0), Vec2::splat(6.0)), 3.0, theme.colors.warning());
    }
}

/// The thin strip under the toolbar. It reports the last real action and the
/// tab counts, so navigation never feels silent.
fn draw_status(state: &mut Browser, theme: &Theme, ty: &Type, painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, theme.colors.surface(1));
    painter.line_segment([Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())], Stroke::new(1.0, theme.colors.border_subtle()));
    let message = state
        .nav_status
        .clone()
        .or_else(|| if state.last_change.is_empty() { None } else { Some(state.last_change.clone()) })
        .unwrap_or_else(|| "Ready. Tabs, bookmarks and history stay on this computer.".into());
    let right_text = format!(
        "{} tab{} · {} asleep · {}",
        state.tabs.len(),
        if state.tabs.len() == 1 { "" } else { "s" },
        state.sleeping_count(),
        if state.support.ready() { "engine ready" } else if state.loaded { "engine not installed" } else { "reading this machine" }
    );
    let right_w = painter.layout_no_wrap(right_text.clone(), ty.regular(ty.caption), theme.colors.text_tertiary()).size().x;
    painter.text(Pos2::new(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, widgets::ellipsis(painter, &message, ty.regular(ty.caption), rect.width() - right_w - 32.0), ty.regular(ty.caption), theme.colors.text_secondary());
    painter.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, right_text, ty.regular(ty.caption), theme.colors.text_tertiary());
}

fn draw_page(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, page: Rect, focus: &mut Focus) {
    painter.rect_filled(page, 0.0, theme.colors.surface(0));
    let inner = Rect::from_min_max(Pos2::new(page.left() + 24.0, page.top() + 18.0), Pos2::new(page.right() - 24.0, page.bottom() - 16.0));
    if inner.width() < 80.0 || inner.height() < 60.0 {
        return;
    }

    if let Some(restored) = state.restored {
        let banner = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 32.0));
        painter.rect_filled(banner, theme.radii().component("control"), theme.colors.accent_muted());
        painter.text(
            Pos2::new(banner.left() + 12.0, banner.center().y),
            Align2::LEFT_CENTER,
            format!("{restored} tab{} restored after an unclean shutdown.", if restored == 1 { "" } else { "s" }),
            ty.regular(ty.meta),
            theme.colors.text_primary(),
        );
        let close = Rect::from_center_size(Pos2::new(banner.right() - 16.0, banner.center().y), Vec2::splat(18.0));
        painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_secondary());
        if click(ui, focus, close, "zl-restore-close") {
            state.restored = None;
        }
    }
    let start = inner.top() + if state.restored.is_some() { 42.0 } else { 0.0 };

    if let Some(notice) = state.notice.clone() {
        let banner = Rect::from_min_size(Pos2::new(inner.left(), start), Vec2::new(inner.width(), 32.0));
        painter.rect_filled(banner, theme.radii().component("control"), theme.colors.surface(2));
        painter.rect_stroke(banner, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(
            Pos2::new(banner.left() + 12.0, banner.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsis(painter, &notice, ty.regular(ty.meta), banner.width() - 48.0),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let close = Rect::from_center_size(Pos2::new(banner.right() - 16.0, banner.center().y), Vec2::splat(18.0));
        painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
        if click(ui, focus, close, "zl-notice-close") {
            state.notice = None;
        }
    }
    let top = start + if state.notice.is_some() { 42.0 } else { 0.0 };
    let area = Rect::from_min_max(Pos2::new(inner.left(), top), inner.max);

    let Some(tab) = state.active_tab().cloned() else { return };
    if tab.url == "about:newtab" {
        start_page(state, theme, ty, ui, painter, area, focus);
    } else {
        tab_surface(state, theme, ty, ui, painter, area, &tab, focus);
    }
}

fn start_page(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, area: Rect, focus: &mut Focus) {
    let width = area.width().min(760.0);
    let left = area.left() + ((area.width() - width) / 2.0).max(0.0);

    // A soft violet band behind the title, as on the desktop.
    let hero = Rect::from_min_size(Pos2::new(left, area.top()), Vec2::new(width, 74.0));
    painter.rect_filled(hero, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(hero, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    let badge = Rect::from_center_size(Pos2::new(hero.left() + 30.0, hero.center().y), Vec2::splat(34.0));
    painter.rect_filled(badge, theme.radii().component("control"), theme.colors.accent());
    painter.text(badge.center(), Align2::CENTER_CENTER, "A", ty.semibold(ty.body), theme.colors.on_accent());
    painter.text(Pos2::new(hero.left() + 56.0, hero.top() + 16.0), Align2::LEFT_TOP, "Aether Web", ty.semibold(ty.section), theme.colors.text_primary());
    painter.text(
        Pos2::new(hero.left() + 56.0, hero.top() + 44.0),
        Align2::LEFT_TOP,
        "A quiet Gecko surface with Aether's chrome. Nothing starts at login.",
        ty.regular(ty.meta),
        theme.colors.text_secondary(),
    );

    let browser = &state.support;
    let chip = Rect::from_min_size(Pos2::new(left, hero.bottom() + 12.0), Vec2::new(width.min(420.0), 26.0));
    painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
    painter.text(
        Pos2::new(chip.left() + 12.0, chip.center().y),
        Align2::LEFT_CENTER,
        widgets::ellipsis(painter, &format!("{} · {}", if browser.ready() { "engine ready" } else if state.loaded { "engine not installed" } else { "reading this machine" }, browser.engine), ty.regular(ty.caption), chip.width() - 24.0),
        ty.regular(ty.caption),
        if browser.ready() { theme.colors.success() } else { theme.colors.warning() },
    );

    let bookmarks: Vec<_> = state.bookmarks.iter().take(6).cloned().collect();
    let top = chip.bottom() + 18.0;
    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "BOOKMARKS", ty.medium(ty.caption), theme.colors.text_tertiary());
    let columns = if width > 620.0 { 3 } else { 2 };
    let gap = 10.0;
    let tile_w = (width - gap * (columns - 1) as f32) / columns as f32;
    for (index, bookmark) in bookmarks.iter().enumerate() {
        let column = index % columns;
        let row = index / columns;
        let rect = Rect::from_min_size(Pos2::new(left + column as f32 * (tile_w + gap), top + 20.0 + row as f32 * 66.0), Vec2::new(tile_w, 58.0));
        let response = ui.interact(rect, egui::Id::new(("zl-bookmark-tile", index)), Sense::click());
        let focused = focus.register(response.id, rect);
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        if focused {
            widgets::focus_ring(painter, theme, rect);
        } else if response.hovered() {
            painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(2));
            painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_strong()));
        }
        let tile = Rect::from_center_size(Pos2::new(rect.left() + 20.0, rect.center().y), Vec2::splat(22.0));
        painter.rect_filled(tile, theme.radii().component("control"), theme.colors.accent_muted());
        painter.text(tile.center(), Align2::CENTER_CENTER, bookmark.title.chars().next().unwrap_or('·').to_uppercase().to_string(), ty.medium(ty.caption), theme.colors.accent());
        painter.text(
            Pos2::new(rect.left() + 38.0, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            widgets::ellipsis(painter, &bookmark.title, ty.medium(ty.meta), rect.width() - 50.0),
            ty.medium(ty.meta),
            theme.colors.text_primary(),
        );
        painter.text(
            Pos2::new(rect.left() + 38.0, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            widgets::ellipsis(painter, &display_url(&bookmark.url), ty.regular(ty.caption), rect.width() - 50.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if widgets::activated(ui.ctx(), &response, focused) {
            state.open_tab(&bookmark.url, false, &bookmark.title);
        }
    }
    let rows = bookmarks.len().div_ceil(columns).max(1);
    let mut top = top + 20.0 + rows as f32 * 66.0 + 6.0;

    if top + 60.0 < area.bottom() {
        painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "RECENT", ty.medium(ty.caption), theme.colors.text_tertiary());
        top += 20.0;
        let now = crate::browser::now();
        let recent: Vec<(String, String, String)> = state.history.iter().take(4).map(|entry| (entry.title.clone(), entry.url.clone(), entry.when(now))).collect();
        for (title, url, when) in recent {
            if top + 30.0 > area.bottom() {
                break;
            }
            let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, 28.0));
            let response = ui.interact(rect, egui::Id::new(("zl-recent", url.clone())), Sense::click());
            let focused = focus.register(response.id, rect);
            if response.hovered() || focused {
                painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(1));
            }
            if focused {
                widgets::focus_ring(painter, theme, rect);
            }
            painter.text(
                Pos2::new(rect.left() + 8.0, rect.center().y),
                Align2::LEFT_CENTER,
                widgets::ellipsis(painter, &title, ty.regular(ty.meta), width - 130.0),
                ty.regular(ty.meta),
                theme.colors.text_secondary(),
            );
            painter.text(Pos2::new(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, when, ty.regular(ty.caption), theme.colors.text_tertiary());
            if widgets::activated(ui.ctx(), &response, focused) {
                state.open_tab(&url, false, &title);
            }
            top += 28.0;
        }
    }
}

fn tab_surface(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, area: Rect, tab: &Tab, focus: &mut Focus) {
    let width = area.width().min(820.0);
    let security = security(&tab.url);
    let host_name = host(&tab.url);

    let hero = Rect::from_min_size(Pos2::new(area.left(), area.top()), Vec2::new(width, 78.0));
    painter.rect_filled(hero, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(hero, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    let tile = Rect::from_center_size(Pos2::new(hero.left() + 32.0, hero.center().y), Vec2::splat(38.0));
    painter.rect_filled(tile, theme.radii().component("control"), theme.colors.accent_muted());
    painter.text(tile.center(), Align2::CENTER_CENTER, host_name.chars().next().unwrap_or('·').to_uppercase().to_string(), ty.semibold(ty.body), theme.colors.accent());
    painter.text(
        Pos2::new(hero.left() + 60.0, hero.top() + 16.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(painter, &tab.title, ty.semibold(ty.heading), width - 80.0),
        ty.semibold(ty.heading),
        theme.colors.text_primary(),
    );
    painter.text(Pos2::new(hero.left() + 60.0, hero.top() + 46.0), Align2::LEFT_TOP, &host_name, ty.medium(ty.meta), theme.colors.text_secondary());
    let host_w = painter.layout_no_wrap(host_name.clone(), ty.medium(ty.meta), theme.colors.text_primary()).size().x;
    let chip_w = painter.layout_no_wrap(security.label().into(), ty.medium(ty.caption), theme.colors.text_primary()).size().x + 20.0;
    let chip = Rect::from_min_size(Pos2::new(hero.left() + 60.0 + host_w + 10.0, hero.top() + 44.0), Vec2::new(chip_w, 18.0));
    let security_color = match security {
        Security::Secure => theme.colors.success(),
        Security::Insecure => theme.colors.danger(),
        _ => theme.colors.text_tertiary(),
    };
    painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(3));
    painter.text(chip.center(), Align2::CENTER_CENTER, security.label(), ty.medium(ty.caption), security_color);

    let mut top = hero.bottom() + 12.0;
    // Facts as small cards, two columns.
    let facts = [
        ("Address", display_url(&tab.url)),
        ("State", tab.state_label().to_string()),
        ("Idle", tab.idle_label(crate::browser::now())),
        ("Memory", if tab.sleeping { "unloaded while asleep".to_string() } else if tab.memory_mb > 0.0 { format!("{:.0} MB while awake", tab.memory_mb) } else { "not reported".to_string() }),
        ("Frame evidence", match tab.worst_frame_ms {
            Some(ms) => format!("{ms:.1} ms worst frame, reported by the page"),
            None => "not measured".into(),
        }),
        ("Privacy", security.detail().to_string()),
    ];
    let columns = if width > 560.0 { 2 } else { 1 };
    let gap = 10.0;
    let cell_w = (width - gap * (columns - 1) as f32) / columns as f32;
    for (index, (label, value)) in facts.iter().enumerate() {
        let column = index % columns;
        let row = index / columns;
        let rect = Rect::from_min_size(Pos2::new(area.left() + column as f32 * (cell_w + gap), top + row as f32 * 58.0), Vec2::new(cell_w, 50.0));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 9.0), Align2::LEFT_TOP, label, ty.regular(ty.caption), theme.colors.text_tertiary());
        painter.text(
            Pos2::new(rect.left() + 12.0, rect.top() + 26.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(painter, value, ty.regular(ty.meta), rect.width() - 24.0),
            ty.regular(ty.meta),
            theme.colors.text_primary(),
        );
    }
    let rows = facts.len().div_ceil(columns);
    top += rows as f32 * 58.0 + 4.0;

    let card = Rect::from_min_size(Pos2::new(area.left(), top), Vec2::new(width, (area.bottom() - top).max(60.0)));
    if card.height() > 66.0 {
        painter.rect_filled(card, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(card, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let pad = 18.0;
        painter.text(Pos2::new(card.left() + pad, card.top() + 12.0), Align2::LEFT_TOP, "WHAT THIS TAB IS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let note = widgets::wrap_lines(painter, "The page itself is drawn by the Gecko engine; Aether draws this chrome, holds the session and the settings. Aether does not read page content, cookies, logins or form values.", ty.regular(ty.meta), card.width() - pad * 2.0);
        for (index, line) in note.iter().take(2).enumerate() {
            painter.text(Pos2::new(card.left() + pad, card.top() + 32.0 + index as f32 * 16.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
        }
        let buttons_y = card.top() + 32.0 + note.len().min(2) as f32 * 16.0 + 8.0;
        if buttons_y + 30.0 < card.bottom() {
            let open = Rect::from_min_size(Pos2::new(card.left() + pad, buttons_y), Vec2::new(148.0, 28.0));
            if small_button(ui, theme, ty, focus, open, "Open in surface", ButtonKind::Primary) {
                state.request_open(&tab.url, tab.private);
            }
            let sleep = Rect::from_min_size(Pos2::new(open.right() + 8.0, buttons_y), Vec2::new(92.0, 28.0));
            if small_button(ui, theme, ty, focus, sleep, if tab.sleeping { "Wake tab" } else { "Sleep tab" }, ButtonKind::Secondary) {
                state.toggle_sleep(tab.id);
            }
            let bookmark = Rect::from_min_size(Pos2::new(sleep.right() + 8.0, buttons_y), Vec2::new(112.0, 28.0));
            if small_button(ui, theme, ty, focus, bookmark, if state.is_bookmarked(&tab.url) { "Bookmarked" } else { "Bookmark" }, ButtonKind::Ghost) {
                state.toggle_bookmark();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Settings pages
// ---------------------------------------------------------------------------

fn settings(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let inner = Rect::from_min_max(Pos2::new(area.left() + 26.0, area.top() + 20.0), Pos2::new(area.right() - 26.0, area.bottom() - 14.0));
    let width = inner.width().min(880.0);
    let left = inner.left();

    painter.text(Pos2::new(left, inner.top()), Align2::LEFT_TOP, state.section.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    painter.text(
        Pos2::new(left, inner.top() + 30.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, state.section.intro(), ty.regular(ty.body), width),
        ty.regular(ty.body),
        theme.colors.text_secondary(),
    );
    // A 3 px violet rule under the heading, like the desktop section headers.
    painter.rect_filled(Rect::from_min_size(Pos2::new(left, inner.top() + 52.0), Vec2::new(48.0, 3.0)), 1.5, theme.colors.accent());
    let mut top = inner.top() + 70.0;

    if let Some(notice) = state.notice.clone() {
        let banner = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, 32.0));
        painter.rect_filled(banner, theme.radii().component("control"), theme.colors.surface(2));
        painter.text(
            Pos2::new(banner.left() + 12.0, banner.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &notice, ty.regular(ty.meta), banner.width() - 48.0),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let close = Rect::from_center_size(Pos2::new(banner.right() - 16.0, banner.center().y), Vec2::splat(18.0));
        painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
        if click(ui, focus, close, "zl-settings-notice") {
            state.notice = None;
        }
        top += 40.0;
    }

    if state.pending.is_some() {
        top = approval_card(state, theme, ty, ui, &painter, left, width, top, focus) + 12.0;
    }

    let bottom = inner.bottom();
    match state.section {
        Section::Library => library_page(state, theme, ty, ui, &painter, left, width, top, bottom, focus),
        Section::Performance => performance_page(state, theme, ty, ui, &painter, left, width, top, bottom, focus),
        Section::Privacy => privacy_page(state, theme, ty, ui, &painter, left, width, top, bottom, focus),
        Section::Ai => ai_page(state, theme, ty, ui, &painter, left, width, top, bottom, focus),
        Section::Engine => engine_page(state, theme, ty, ui, &painter, left, width, top, bottom, focus),
        Section::Browse => {}
    }
}

fn library_page(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, left: f32, width: f32, top: f32, bottom: f32, focus: &mut Focus) {
    // Pill tabs.
    let tabs = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width.min(392.0), 34.0));
    painter.rect_filled(tabs, theme.radii().component("control"), theme.colors.surface(1));
    let segment = tabs.width() / LibraryTab::ALL.len() as f32;
    for (index, tab) in LibraryTab::ALL.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(tabs.left() + index as f32 * segment + 2.0, tabs.top() + 2.0), Vec2::new(segment - 4.0, tabs.height() - 4.0));
        let selected = state.library_tab == *tab;
        let response = ui.interact(rect, egui::Id::new(("zl-lib-tab", index)), Sense::click());
        let focused = focus.register(response.id, rect);
        if selected {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.accent_muted());
        } else if response.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(painter, theme, rect);
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            tab.label(),
            ty.medium(ty.meta),
            if selected { theme.colors.accent() } else { theme.colors.text_secondary() },
        );
        if widgets::activated(ui.ctx(), &response, focused) {
            state.library_tab = *tab;
            state.query.clear();
        }
    }

    let search = Rect::from_min_size(Pos2::new(left, top + 44.0), Vec2::new(width.min(330.0), 34.0));
    painter.rect_filled(search, theme.radii().component("input"), theme.colors.surface(1));
    painter.rect_stroke(search, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
    widgets::icon(painter, Rect::from_center_size(Pos2::new(search.left() + 16.0, search.center().y), Vec2::splat(14.0)), Icon::Search, theme.colors.text_tertiary());
    let text_rect = Rect::from_min_max(Pos2::new(search.left() + 30.0, search.top() + 6.0), Pos2::new(search.right() - 8.0, search.bottom() - 6.0));
    let response = ui.put(
        text_rect,
        egui::TextEdit::singleline(&mut state.query)
            .hint_text(match state.library_tab {
                LibraryTab::Bookmarks => "Filter bookmarks",
                LibraryTab::History => "Filter history",
                LibraryTab::Downloads => "Filter downloads",
            })
            .font(ty.regular(ty.meta))
            .frame(false)
            .desired_width(text_rect.width()),
    );
    if response.has_focus() {
        painter.rect_stroke(search, theme.radii().component("input"), Stroke::new(1.5, theme.colors.focus_ring()));
    }

    let clear_label = match state.library_tab {
        LibraryTab::History => "Clear history",
        LibraryTab::Downloads => "Clear list",
        LibraryTab::Bookmarks => "Add current",
    };
    let action = Rect::from_min_size(Pos2::new(left + width - 118.0, top + 44.0), Vec2::new(118.0, 34.0));
    if small_button(ui, theme, ty, focus, action, clear_label, ButtonKind::Secondary) {
        match state.library_tab {
            LibraryTab::History => state.clear_history(),
            LibraryTab::Downloads => {
                state.clear_downloads();
            }
            LibraryTab::Bookmarks => state.toggle_bookmark(),
        }
    }
    if state.library_tab == LibraryTab::Downloads {
        let folder = Rect::from_min_size(Pos2::new(action.left() - 128.0, top + 44.0), Vec2::new(120.0, 34.0));
        if small_button(ui, theme, ty, focus, folder, "Open folder", ButtonKind::Ghost) {
            let path = std::env::var("HOME").map(|home| std::path::PathBuf::from(home).join("Downloads")).unwrap_or_else(|_| std::path::PathBuf::from("/tmp"));
            state.request_open_folder(path, "the downloads folder");
        }
    }

    let mut y = top + 92.0;
    match state.library_tab {
        LibraryTab::Downloads => {
            let (done, active, stopped) = state.download_counts();
            painter.text(
                Pos2::new(left, y),
                Align2::LEFT_TOP,
                format!("{done} saved · {active} running · {stopped} blocked or failed. Aether never opens a downloaded file."),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 22.0;
        }
        LibraryTab::History => {
            let total = state.history.len();
            painter.text(
                Pos2::new(left, y),
                Align2::LEFT_TOP,
                format!("{total} visit{} stored on this computer. Gecko keeps the pages themselves.", if total == 1 { "" } else { "s" }),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 22.0;
        }
        LibraryTab::Bookmarks => {
            let total = state.bookmarks.len();
            painter.text(
                Pos2::new(left, y),
                Align2::LEFT_TOP,
                format!("{total} bookmark{}. Kept in the Aether profile.", if total == 1 { "" } else { "s" }),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 22.0;
        }
    }

    let list = Rect::from_min_max(Pos2::new(left, y), Pos2::new(left + width, bottom - 12.0));
    painter.line_segment([Pos2::new(list.left(), list.top()), Pos2::new(list.right(), list.top())], Stroke::new(1.0, theme.colors.border_subtle()));

    match state.library_tab {
        LibraryTab::Bookmarks => {
            let entries: Vec<(usize, String, String, String)> = state
                .filtered_bookmarks()
                .iter()
                .map(|(index, bookmark)| (*index, bookmark.title.clone(), bookmark.url.clone(), bookmark.folder.clone()))
                .collect();
            if entries.is_empty() {
                empty_hint(theme, ty, painter, list, "No bookmarks match.");
            }
            let mut row_y = list.top();
            for (index, title, url, folder) in entries {
                let row = Rect::from_min_size(Pos2::new(list.left(), row_y), Vec2::new(list.width(), 48.0));
                if row.bottom() > list.bottom() {
                    break;
                }
                row_y += 50.0;
                let response = ui.interact(row, egui::Id::new(("zl-bm", index)), Sense::click());
                let focused = focus.register(response.id, row);
                if response.hovered() || focused {
                    painter.rect_filled(row, theme.radii().component("card"), theme.colors.surface(1));
                }
                if focused {
                    widgets::focus_ring(painter, theme, row);
                }
                let tile = Rect::from_center_size(Pos2::new(row.left() + 20.0, row.center().y), Vec2::splat(24.0));
                painter.rect_filled(tile, theme.radii().component("control"), theme.colors.accent_muted());
                painter.text(tile.center(), Align2::CENTER_CENTER, title.chars().next().unwrap_or('·').to_uppercase().to_string(), ty.medium(ty.caption), theme.colors.accent());
                painter.text(Pos2::new(row.left() + 40.0, row.center().y - 8.0), Align2::LEFT_CENTER, widgets::ellipsis(painter, &title, ty.medium(ty.meta), row.width() - 240.0), ty.medium(ty.meta), theme.colors.text_primary());
                painter.text(Pos2::new(row.left() + 40.0, row.center().y + 9.0), Align2::LEFT_CENTER, widgets::ellipsis(painter, &display_url(&url), ty.regular(ty.caption), row.width() - 240.0), ty.regular(ty.caption), theme.colors.text_tertiary());
                painter.text(Pos2::new(row.right() - 66.0, row.center().y), Align2::RIGHT_CENTER, folder, ty.regular(ty.caption), theme.colors.text_tertiary());
                let remove = Rect::from_center_size(Pos2::new(row.right() - 16.0, row.center().y), Vec2::splat(24.0));
                painter.text(remove.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
                if ui.interact(remove, egui::Id::new(("zl-bm-remove", index)), Sense::click()).clicked() {
                    state.remove_bookmark(index);
                    return;
                }
                if widgets::activated(ui.ctx(), &response, focused) {
                    let title = title.clone();
                    state.open_tab(&url, false, &title);
                }
            }
        }
        LibraryTab::History => {
            let groups: Vec<(String, Vec<(usize, String, String, String)>)> = state
                .history_groups()
                .into_iter()
                .map(|(label, entries)| (label, entries.into_iter().map(|(index, entry)| (index, entry.title.clone(), entry.url.clone(), entry.when(crate::browser::now()))).collect()))
                .collect();
            if groups.is_empty() {
                empty_hint(theme, ty, painter, list, "No visits match.");
            }
            let mut row_y = list.top();
            for (label, entries) in groups {
                if row_y + 30.0 > list.bottom() {
                    break;
                }
                painter.text(Pos2::new(list.left() + 4.0, row_y + 8.0), Align2::LEFT_TOP, label.to_uppercase(), ty.medium(ty.caption), theme.colors.text_tertiary());
                row_y += 26.0;
                for (index, title, url, when) in entries {
                    let row = Rect::from_min_size(Pos2::new(list.left(), row_y), Vec2::new(list.width(), 48.0));
                    if row.bottom() > list.bottom() {
                        break;
                    }
                    row_y += 50.0;
                    let response = ui.interact(row, egui::Id::new(("zl-hi", index)), Sense::click());
                    let focused = focus.register(response.id, row);
                    if response.hovered() || focused {
                        painter.rect_filled(row, theme.radii().component("card"), theme.colors.surface(1));
                    }
                    if focused {
                        widgets::focus_ring(painter, theme, row);
                    }
                    let tile = Rect::from_center_size(Pos2::new(row.left() + 20.0, row.center().y), Vec2::splat(24.0));
                    painter.rect_filled(tile, theme.radii().component("control"), theme.colors.surface(2));
                    widgets::icon(painter, Rect::from_center_size(tile.center(), Vec2::splat(12.0)), Icon::Globe, theme.colors.text_tertiary());
                    painter.text(Pos2::new(row.left() + 40.0, row.center().y - 8.0), Align2::LEFT_CENTER, widgets::ellipsis(painter, &title, ty.medium(ty.meta), row.width() - 210.0), ty.medium(ty.meta), theme.colors.text_primary());
                    painter.text(Pos2::new(row.left() + 40.0, row.center().y + 9.0), Align2::LEFT_CENTER, widgets::ellipsis(painter, &display_url(&url), ty.regular(ty.caption), row.width() - 210.0), ty.regular(ty.caption), theme.colors.text_tertiary());
                    painter.text(Pos2::new(row.right() - 66.0, row.center().y), Align2::RIGHT_CENTER, when, ty.regular(ty.caption), theme.colors.text_tertiary());
                    let remove = Rect::from_center_size(Pos2::new(row.right() - 16.0, row.center().y), Vec2::splat(24.0));
                    painter.text(remove.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
                    if ui.interact(remove, egui::Id::new(("zl-hi-remove", index)), Sense::click()).clicked() {
                        state.remove_history(index);
                        return;
                    }
                    if widgets::activated(ui.ctx(), &response, focused) {
                        let title = title.clone();
                        state.open_tab(&url, false, &title);
                    }
                }
            }
        }
        LibraryTab::Downloads => {
            let entries: Vec<(usize, String, String, u64, DownloadState, String)> = state
                .filtered_downloads()
                .iter()
                .map(|(index, download)| (*index, download.name.clone(), download.url.clone(), download.bytes, download.state, download.note.clone()))
                .collect();
            if entries.is_empty() {
                empty_hint(theme, ty, painter, list, "No downloads match.");
            }
            let mut row_y = list.top();
            for (index, name, url, bytes, download_state, note) in entries {
                let row = Rect::from_min_size(Pos2::new(list.left(), row_y), Vec2::new(list.width(), 64.0));
                if row.bottom() > list.bottom() {
                    break;
                }
                row_y += 70.0;
                let risk = download_risk(&name);
                let size = crate::browser::Download { bytes, ..Default::default() }.size_label();
                painter.rect_filled(row, theme.radii().component("card"), theme.colors.surface(1));
                painter.rect_stroke(row, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
                let tile = Rect::from_center_size(Pos2::new(row.left() + 22.0, row.center().y), Vec2::splat(28.0));
                painter.rect_filled(tile, theme.radii().component("control"), if download_state == DownloadState::Blocked { theme.colors.surface(3) } else { theme.colors.accent_muted() });
                widgets::icon(painter, Rect::from_center_size(tile.center(), Vec2::splat(14.0)), Icon::Download, if download_state == DownloadState::Blocked { theme.colors.danger() } else { theme.colors.accent() });
                // The right column is measured first, so a long file name or a
                // long risk word can never run into the other side of the row.
                let risk_text = risk.label();
                let risk_w = painter.layout_no_wrap(risk_text.to_string(), ty.medium(ty.caption), theme.colors.text_primary()).size().x;
                painter.text(
                    Pos2::new(row.right() - 12.0, row.top() + 12.0),
                    Align2::RIGHT_CENTER,
                    risk_text,
                    ty.medium(ty.caption),
                    if risk == Risk::None { theme.colors.text_tertiary() } else { theme.colors.warning() },
                );
                painter.text(
                    Pos2::new(row.right() - 12.0, row.top() + 28.0),
                    Align2::RIGHT_CENTER,
                    widgets::ellipsis(painter, &display_url(&url), ty.regular(ty.caption), 170.0),
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
                let name_w = (row.width() - 46.0 - risk_w - 44.0).max(120.0);
                painter.text(
                    Pos2::new(row.left() + 46.0, row.top() + 9.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(painter, &name, ty.medium(ty.meta), name_w),
                    ty.medium(ty.meta),
                    theme.colors.text_primary(),
                );
                let detail_w = (row.width() - 46.0 - 224.0).max(120.0);
                painter.text(
                    Pos2::new(row.left() + 46.0, row.top() + 27.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(painter, &format!("{} · {size} · {}", download_state.label(), if note.is_empty() { risk.note() } else { &note }), ty.regular(ty.caption), detail_w),
                    ty.regular(ty.caption),
                    if download_state == DownloadState::Blocked { theme.colors.danger() } else { theme.colors.text_tertiary() },
                );
                let show = Rect::from_min_size(Pos2::new(row.right() - 150.0, row.bottom() - 25.0), Vec2::new(88.0, 20.0));
                if small_button(ui, theme, ty, focus, show, "Show folder", ButtonKind::Ghost) {
                    let path = std::env::var("HOME").map(|home| std::path::PathBuf::from(home).join("Downloads")).unwrap_or_else(|_| std::path::PathBuf::from("/tmp"));
                    state.request_open_folder(path, "the downloads folder");
                }
                let remove = Rect::from_min_size(Pos2::new(row.right() - 56.0, row.bottom() - 25.0), Vec2::new(46.0, 20.0));
                if small_button(ui, theme, ty, focus, remove, "Remove", ButtonKind::Ghost) {
                    state.remove_download(index);
                    return;
                }
            }
        }
    }
}

fn performance_page(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, left: f32, width: f32, top: f32, bottom: f32, focus: &mut Focus) {
    let stats = [
        ("Browser memory", state.memory.browser_label(), "separate from the desktop"),
        ("Desktop", state.memory.desktop_label(), "the shell's own footprint"),
        ("Sleeping tabs", format!("{} of {}", state.sleeping_count(), state.tabs.len()), "kept, never closed"),
        ("Content processes", state.prefs.process_count.to_string(), "Gecko's process count"),
    ];
    let gap = 10.0;
    let card_w = (width - gap * 3.0) / 4.0;
    for (index, (label, value, note)) in stats.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(left + index as f32 * (card_w + gap), top), Vec2::new(card_w, 64.0));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 8.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
        painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 24.0), Align2::LEFT_TOP, widgets::ellipsis(painter, value, ty.semibold(ty.body), rect.width() - 24.0), ty.semibold(ty.body), theme.colors.text_primary());
        painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 45.0), Align2::LEFT_TOP, widgets::ellipsis(painter, note, ty.regular(ty.caption), rect.width() - 24.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    // Sizes are chosen so every card fits a 1280x800 window (the smallest
    // live capture) without a card being cut at the bottom. With the approval
    // card open, a card that would not fit is left out whole, never clipped.
    let mut y = top + 72.0;
    let mut card = |h: f32, y: &mut f32| {
        let rect = Rect::from_min_size(Pos2::new(left, *y), Vec2::new(width, h));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        *y += h + 10.0;
        rect
    };

    if y + 146.0 <= bottom - 34.0 {
        let rect = card(146.0, &mut y);
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 11.0), Align2::LEFT_TOP, "Tab sleeping", ty.medium(ty.body), theme.colors.text_primary());
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 30.0), Align2::LEFT_TOP, "Idle tabs give their memory back. Pinned, audible and active tabs are left alone.", ty.regular(ty.caption), theme.colors.text_tertiary());
        let mut row = rect.top() + 52.0;
        stepper(ui, theme, ty, focus, "Sleep after", format!("{} min", state.prefs.sleep_after_min), Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 26.0)), "zl-sleep-after", |delta| {
            let next = state.prefs.sleep_after_min as i32 + delta * 5;
            state.prefs.sleep_after_min = next.clamp(5, 240) as u32;
            state.save();
        });
        row += 28.0;
        stepper(ui, theme, ty, focus, "Memory limit", format!("{} MB", state.prefs.memory_limit_mb), Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 26.0)), "zl-pressure", |delta| {
            let next = state.prefs.memory_limit_mb as i32 + delta * 100;
            state.prefs.memory_limit_mb = next.clamp(400, 8192) as u32;
            state.save();
        });
        row += 32.0;
        let sleep_now = Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(132.0, 26.0));
        if small_button(ui, theme, ty, focus, sleep_now, "Sleep idle tabs", ButtonKind::Secondary) {
            let slept = state.sleep_idle(true);
            state.last_change = if slept == 0 { "Nothing was idle long enough.".into() } else { format!("{slept} tab{} put to sleep.", if slept == 1 { "" } else { "s" }) };
        }
        if state.pressure() {
            let relieve = Rect::from_min_size(Pos2::new(sleep_now.right() + 8.0, row), Vec2::new(120.0, 26.0));
            if small_button(ui, theme, ty, focus, relieve, "Relieve pressure", ButtonKind::Primary) {
                state.relieve_pressure();
            }
        }
    }

    if y + 196.0 <= bottom - 34.0 {
        let rect = card(196.0, &mut y);
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 11.0), Align2::LEFT_TOP, "Engine tuning", ty.medium(ty.body), theme.colors.text_primary());
        let mut row = rect.top() + 32.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 32.0)), "Background timer throttling", "Clamps hidden-tab timers to one second; visible tabs keep their real timers.", &mut state.prefs.background_throttle, "zl-throttle");
        row += 32.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 32.0)), "Hardware video decoding", "VAAPI where the driver exposes it. Software decoding stays the fallback, so video still plays.", &mut state.prefs.hardware_decode, "zl-hwdec");
        row += 32.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 32.0)), "GPU acceleration", "WebRender compositing when the GPU supports it; it is never forced beyond what Gecko can use.", &mut state.prefs.gpu_accel, "zl-gpu");
        row += 34.0;
        stepper(ui, theme, ty, focus, "Content processes", state.prefs.process_count.to_string(), Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 26.0)), "zl-procs", |delta| {
            let next = state.prefs.process_count as i32 + delta;
            state.prefs.process_count = next.clamp(1, 8) as u8;
            state.save();
        });
        row += 30.0;
        stepper(ui, theme, ty, focus, "Disk cache", format!("{} MB", state.prefs.cache_mb), Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 26.0)), "zl-cache", |delta| {
            let next = state.prefs.cache_mb as i32 + delta * 128;
            state.prefs.cache_mb = next.clamp(128, 4096) as u32;
            state.save();
        });
        let clear = Rect::from_min_size(Pos2::new(rect.right() - 118.0, rect.top() + 8.0), Vec2::new(102.0, 24.0));
        if small_button(ui, theme, ty, focus, clear, "Clear cache", ButtonKind::Ghost) {
            state.request_clear_cache();
        }
    }

    if y + 86.0 <= bottom - 34.0 {
        let rect = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 86.0));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 11.0), Align2::LEFT_TOP, "What is measured, and what is not", ty.medium(ty.meta), theme.colors.text_secondary());
        let measure = widgets::wrap_lines(painter, "Browser memory and CPU are read from Gecko's processes, apart from this shell. Frame times appear only when a page reported them. Aether runs no benchmark and makes no site incompatible to produce a number.", ty.regular(ty.caption), rect.width() - 200.0);
        for (index, line) in measure.iter().take(2).enumerate() {
            painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 32.0 + index as f32 * 15.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
    }

    // The apply button sits at the foot of the page, like the Write button on
    // Privacy, so it stays visible on every window size.
    let apply = Rect::from_min_size(Pos2::new(left + width - 158.0, bottom - 30.0), Vec2::new(158.0, 28.0));
    if small_button(ui, theme, ty, focus, apply, if state.prefs_dirty() { "Apply to profile •" } else { "Apply to profile" }, ButtonKind::Primary) {
        state.request_apply_prefs();
    }
}

fn privacy_page(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, left: f32, width: f32, top: f32, bottom: f32, focus: &mut Focus) {
    let mut y = top;
    let mut card = |h: f32, y: &mut f32| {
        let rect = Rect::from_min_size(Pos2::new(left, *y), Vec2::new(width, h));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        *y += h + 10.0;
        rect
    };

    // Every card fits above the Write button in a 1280x800 window. A card that
    // would not fit (for example while the approval card is open) is left out
    // whole, so no control is ever cut in half.
    if y + 168.0 <= bottom - 34.0 {
        let rect = card(168.0, &mut y);
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 9.0), Align2::LEFT_TOP, "Connection and tracking", ty.medium(ty.body), theme.colors.text_primary());
        let mut row = rect.top() + 34.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 30.0)), "HTTPS-only mode", "A plain HTTP page is upgraded or refused, with a per-site exception you must confirm.", &mut state.prefs.https_only, "zl-https");
        row += 30.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 30.0)), "Total cookie protection", "Each site gets its own cookie jar, so a tracker cannot follow you across sites.", &mut state.prefs.cookie_isolation, "zl-cookies");
        row += 30.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 30.0)), "Safe Browsing", "Google's list is consulted by Gecko for malware and phishing. It is a network lookup, not a local list.", &mut state.prefs.safe_browsing, "zl-safebrowsing");
        row += 26.0;
        painter.text(Pos2::new(rect.left() + 16.0, row), Align2::LEFT_TOP, "TRACKING PROTECTION", ty.medium(ty.caption), theme.colors.text_tertiary());
        let seg = Rect::from_min_size(Pos2::new(rect.left() + 16.0, row + 14.0), Vec2::new((rect.width() - 32.0).min(300.0), 26.0));
        if let Some(index) = segmented(ui, theme, ty, focus, seg, &Tracking::ALL.map(|value| value.label()), Tracking::ALL.iter().position(|value| *value == state.prefs.tracking).unwrap_or(2), "zl-tracking") {
            state.prefs.tracking = Tracking::ALL[index];
            state.save();
        }
        painter.text(Pos2::new(seg.right() + 12.0, seg.center().y), Align2::LEFT_CENTER, widgets::ellipsis(painter, state.prefs.tracking.summary(), ty.regular(ty.caption), rect.right() - seg.right() - 28.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    if y + 124.0 <= bottom - 34.0 {
        let rect = card(124.0, &mut y);
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 9.0), Align2::LEFT_TOP, "Downloads and sessions", ty.medium(ty.body), theme.colors.text_primary());
        let mut row = rect.top() + 34.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 30.0)), "Warn before handling new file types", "Executables, scripts, archives and disk images get a plain-language warning before anything runs.", &mut state.prefs.download_warnings, "zl-dlwarn");
        row += 30.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 30.0)), "Private browsing by default", "New windows start private. Aether's own session still keeps the tab list unless you close it.", &mut state.prefs.private_default, "zl-private");
        row += 30.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 30.0)), "Clear cookies and cache on exit", "Gecko clears them at shutdown; bookmarks and history stay unless you clear them yourself.", &mut state.prefs.clear_on_exit, "zl-clear-exit");
    }

    if y + 60.0 <= bottom - 34.0 {
        let rect = card(60.0, &mut y);
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 7.0), Align2::LEFT_TOP, "Sandbox and blocklists", ty.medium(ty.meta), theme.colors.text_secondary());
        let sandbox = state.support.sandbox_label();
        let ublock = match &state.support.ublock {
            Some(name) => format!("uBlock Origin is installed ({name}); Aether never disables it or its lists."),
            None => "uBlock Origin is not in this profile. Extensions install from addons.mozilla.org; Aether does not sideload them.".into(),
        };
        painter.text(
            Pos2::new(rect.left() + 16.0, rect.top() + 25.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(painter, &format!("Gecko content sandbox {sandbox}. Gecko owns it; Aether never weakens it."), ty.regular(ty.caption), rect.width() - 32.0),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 41.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &ublock, ty.regular(ty.caption), rect.width() - 32.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    if y + 86.0 <= bottom - 34.0 {
        let rect = card(86.0, &mut y);
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 8.0), Align2::LEFT_TOP, "Permissions, all sites", ty.medium(ty.meta), theme.colors.text_secondary());
        let mut x = rect.left() + 16.0;
        for kind in PermissionKind::ALL {
            let value = state.permission(kind);
            let w = 118.0;
            let chip = Rect::from_min_size(Pos2::new(x, rect.top() + 22.0), Vec2::new(w, 38.0));
            x += w + 6.0;
            painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
            painter.text(Pos2::new(chip.left() + 8.0, chip.top() + 4.0), Align2::LEFT_TOP, kind.label(), ty.regular(ty.caption), theme.colors.text_tertiary());
            painter.text(
                Pos2::new(chip.left() + 8.0, chip.top() + 19.0),
                Align2::LEFT_TOP,
                value.label(),
                ty.medium(ty.meta),
                if value == crate::browser::PermissionState::Block { theme.colors.danger() } else { theme.colors.text_primary() },
            );
            if click(ui, focus, chip, &format!("zl-perm-{}", kind.key())) {
                state.cycle_permission(kind);
            }
        }
        painter.text(Pos2::new(rect.left() + 16.0, rect.bottom() - 6.0), Align2::LEFT_BOTTOM, "Click a permission to cycle Allow, Ask, Block.", ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    let apply = Rect::from_min_size(Pos2::new(left + width - 158.0, bottom - 30.0), Vec2::new(158.0, 28.0));
    if small_button(ui, theme, ty, focus, apply, if state.prefs_dirty() { "Write to profile •" } else { "Write to profile" }, ButtonKind::Primary) {
        state.request_apply_prefs();
    }
}

fn ai_page(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, left: f32, width: f32, top: f32, bottom: f32, focus: &mut Focus) {
    let mut y = top;
    let banner = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 68.0));
    painter.rect_filled(banner, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(banner, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(Pos2::new(banner.left() + 16.0, banner.top() + 13.0), Align2::LEFT_TOP, "Local policy, no inference", ty.medium(ty.body), theme.colors.text_primary());
    let banner_text = format!(
        "{}. Browser internet access never turns on a cloud model: there is no cloud endpoint to call, no inference runs here, and private tabs are refused before a payload is built.",
        match &state.support.local_model {
            Some(model) => format!("Aether model runtime: {model}"),
            None => "No local model runtime was found, so summaries stay unavailable".into(),
        }
    );
    let lines = widgets::wrap_lines(painter, &banner_text, ty.regular(ty.caption), width - 32.0);
    for (index, line) in lines.iter().take(2).enumerate() {
        painter.text(
            Pos2::new(banner.left() + 16.0, banner.top() + 36.0 + index as f32 * 15.0),
            Align2::LEFT_TOP,
            line,
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
    }
    y += 88.0;

    if y < bottom - 100.0 {
        let rect = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 156.0));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 13.0), Align2::LEFT_TOP, "What Aether may do", ty.medium(ty.body), theme.colors.text_primary());
        let mut row = rect.top() + 40.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 34.0)), "Page summaries", "Stores the grant for Aether's local assistant. Nothing is summarised from this window; the payload preview is title and URL only.", &mut state.ai.summaries, "zl-ai-summary");
        row += 36.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 34.0)), "Local browsing assistance", "Stores the grant only. Aether's assistant is a separate surface; this window reads no page context.", &mut state.ai.page_context, "zl-ai-context");
        row += 36.0;
        toggle_row(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(rect.left() + 16.0, row), Vec2::new(rect.width() - 32.0, 34.0)), "Browser automation", "Stores the automation grant. This build performs no page action; any future action would need its own approval.", &mut state.ai.automation, "zl-ai-automation");
        y += 166.0;
    }

    if y < bottom - 120.0 {
        let rect = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 126.0));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 13.0), Align2::LEFT_TOP, "Site grants", ty.medium(ty.body), theme.colors.text_primary());
        if let Some(tab) = state.active_tab() {
            let origin = host(&tab.url);
            painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 38.0), Align2::LEFT_TOP, format!("Current site: {origin}"), ty.regular(ty.meta), theme.colors.text_tertiary());
            let grant = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.top() + 60.0), Vec2::new(150.0, 26.0));
            let granted = state.ai.site(&origin).is_some();
            if small_button(ui, theme, ty, focus, grant, if granted { "Update grant" } else { "Grant summaries" }, ButtonKind::Secondary) {
                state.grant_ai_site(&origin, true, state.ai.automation);
            }
            let full = Rect::from_min_size(Pos2::new(grant.right() + 8.0, grant.top()), Vec2::new(150.0, 26.0));
            if small_button(ui, theme, ty, focus, full, "Preview payload", ButtonKind::Primary) {
                state.summarise_active();
            }
            let revoke = Rect::from_min_size(Pos2::new(full.right() + 8.0, full.top()), Vec2::new(96.0, 26.0));
            if granted && small_button(ui, theme, ty, focus, revoke, "Revoke", ButtonKind::Ghost) {
                state.revoke_ai_site(&origin);
            }
            if let Err(reason) = state.automation_allowed() {
                painter.text(Pos2::new(rect.left() + 16.0, rect.bottom() - 12.0), Align2::LEFT_BOTTOM, format!("Automation: {reason}"), ty.regular(ty.caption), theme.colors.text_tertiary());
            } else {
                painter.text(Pos2::new(rect.left() + 16.0, rect.bottom() - 12.0), Align2::LEFT_BOTTOM, "Automation is granted and recorded. No page action is performed by this build.", ty.regular(ty.caption), theme.colors.success());
            }
        }
        y += 136.0;
    }

    if let Some(note) = state.ai_note.clone() {
        let height = (note.lines().count() as f32 * 17.0 + 34.0).min(bottom - y - 8.0);
        let rect = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, height));
        if height > 40.0 {
            painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(2));
            painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, "Local payload preview", ty.medium(ty.caption), theme.colors.text_tertiary());
            for (index, line) in note.lines().take(4).enumerate() {
                painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 28.0 + index as f32 * 16.0), Align2::LEFT_TOP, widgets::ellipsis(painter, line, ty.regular(ty.caption), rect.width() - 28.0), ty.regular(ty.caption), theme.colors.text_primary());
            }
            y += height + 8.0;
        }
    }

    if y < bottom - 34.0 {
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "GRANTED SITES", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        if state.ai.sites.is_empty() {
            painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "No site is granted; the payload builder refuses every site.", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        for site in state.ai.sites.clone().iter().take(6) {
            if y + 24.0 > bottom {
                break;
            }
            let rect = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 24.0));
            painter.text(Pos2::new(rect.left() + 4.0, rect.center().y), Align2::LEFT_CENTER, &site.origin, ty.regular(ty.meta), theme.colors.text_primary());
            let mut tags = Vec::new();
            if site.summaries {
                tags.push("summaries");
            }
            if site.automation {
                tags.push("automation");
            }
            painter.text(Pos2::new(rect.right() - 4.0, rect.center().y), Align2::RIGHT_CENTER, tags.join(" · "), ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 24.0;
        }
    }

    if y + 26.0 < bottom && !state.ai.audit.is_empty() {
        y += 8.0;
        painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "RECENT DECISIONS", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        for entry in state.ai.audit.iter().rev().take(3) {
            if y + 18.0 > bottom {
                break;
            }
            painter.text(
                Pos2::new(left + 4.0, y),
                Align2::LEFT_TOP,
                format!("{} · {} · {}", entry.origin, entry.action, if entry.allowed { "allowed" } else { "refused" }),
                ty.regular(ty.caption),
                if entry.allowed { theme.colors.text_secondary() } else { theme.colors.warning() },
            );
            y += 18.0;
        }
    }
}

fn engine_page(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, left: f32, width: f32, top: f32, bottom: f32, focus: &mut Focus) {
    let mut y = top;
    let rows = [
        ("Binary", state.support.binary_label()),
        ("Engine", state.support.engine.clone()),
        ("Profile", state.support.profile_label()),
        ("Sandbox", state.support.sandbox_label()),
        ("uBlock Origin", state.support.ublock.clone().unwrap_or_else(|| "not installed in this profile".into())),
        ("Session", if state.support.session.is_empty() || state.support.os.is_empty() { "not reported".to_string() } else { format!("{} · {}", state.support.session, state.support.os) }),
        ("GPU", state.support.gpu.clone()),
        ("VAAPI", if state.support.vaapi { "available".to_string() } else { "not reported by vainfo".into() }),
    ];
    let row_h = 22.0;
    let card_h = rows.len() as f32 * row_h + 48.0;
    let card = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, card_h.min(bottom - y - 8.0)));
    painter.rect_filled(card, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(card, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(Pos2::new(card.left() + 16.0, card.top() + 13.0), Align2::LEFT_TOP, "This machine", ty.medium(ty.body), theme.colors.text_primary());
    let mut row = card.top() + 40.0;
    for (label, value) in rows {
        if row + row_h > card.bottom() {
            break;
        }
        painter.text(Pos2::new(card.left() + 16.0, row), Align2::LEFT_TOP, label, ty.regular(ty.meta), theme.colors.text_tertiary());
        painter.text(
            Pos2::new(card.left() + 112.0, row),
            Align2::LEFT_TOP,
            widgets::ellipsis(painter, &value, ty.regular(ty.meta), card.width() - 128.0),
            ty.regular(ty.meta),
            theme.colors.text_primary(),
        );
        row += row_h;
    }
    y += card_h.min(bottom - y - 8.0) + 10.0;

    if y < bottom - 40.0 {
        let h = (bottom - y).min(188.0);
        let rect = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, h));
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 13.0), Align2::LEFT_TOP, "The upstream decision", ty.medium(ty.body), theme.colors.text_primary());
        let lines = [
            "Zen Browser is MPL-2.0 and builds from source; AetherOS derives its browser from it with its own name and icons.",
            "Zen's logo and icon set are CC BY-NC-SA, so they are not shipped; the derived build carries Aether Flow branding.",
            "A full Gecko build needs Node 21+, Python 3, Rust and about 30 GB of disk. The image builds it; this window never does.",
            "Pages, sandboxing, decoders and extensions are Gecko's. Aether owns the chrome, the profile policy and the session.",
            "Verified from source and docs. Not verified on this host: page rendering, sandboxing and decode, because no Linux Gecko build runs here.",
        ];
        let mut line_y = rect.top() + 38.0;
        for line in lines {
            if line_y + 16.0 > rect.bottom() - 36.0 {
                break;
            }
            painter.text(Pos2::new(rect.left() + 16.0, line_y), Align2::LEFT_TOP, widgets::ellipsis(painter, line, ty.regular(ty.caption), rect.width() - 32.0), ty.regular(ty.caption), theme.colors.text_secondary());
            line_y += 22.0;
        }
        let docs = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.bottom() - 32.0), Vec2::new(160.0, 24.0));
        if small_button(ui, theme, ty, focus, docs, "Upstream build docs", ButtonKind::Ghost) {
            state.request_open("https://docs.zen-browser.app/contribute/desktop/building", false);
        }
        let profile = Rect::from_min_size(Pos2::new(docs.right() + 8.0, docs.top()), Vec2::new(140.0, 24.0));
        if small_button(ui, theme, ty, focus, profile, "Open profile folder", ButtonKind::Ghost) {
            if let Some(path) = state.profile_path() {
                state.request_open_folder(path, "the Gecko profile");
            } else {
                state.notice = Some("No Gecko profile was found.".into());
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Approval
// ---------------------------------------------------------------------------

fn approval(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, page: Rect, focus: &mut Focus) {
    let Some(pending) = state.pending.clone() else { return };
    let width = (page.width() - 32.0).min(620.0);
    let height = 164.0_f32.min(page.height() - 24.0);
    let rect = Rect::from_min_size(Pos2::new(page.left() + 16.0, page.bottom() - height - 12.0), Vec2::new(width, height));
    painter.rect_filled(rect.translate(Vec2::new(0.0, 4.0)), theme.radii().component("window"), egui::Color32::from_black_alpha(70));
    painter.rect_filled(rect, theme.radii().component("window"), theme.colors.surface(3));
    painter.rect_stroke(rect, theme.radii().component("window"), Stroke::new(1.0, theme.colors.accent_muted()));
    painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 15.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &pending.title, ty.semibold(ty.body), rect.width() - 32.0), ty.semibold(ty.body), theme.colors.text_primary());
    painter.text(
        Pos2::new(rect.left() + 16.0, rect.top() + 40.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(painter, &pending.body, ty.regular(ty.meta), rect.width() - 32.0),
        ty.regular(ty.meta),
        theme.colors.text_secondary(),
    );
    let detail = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.top() + 62.0), Vec2::new(rect.width() - 32.0, 38.0));
    painter.rect_filled(detail, theme.radii().component("control"), theme.colors.surface(0));
    for (index, line) in pending.detail.lines().take(2).enumerate() {
        painter.text(
            Pos2::new(detail.left() + 8.0, detail.top() + 7.0 + index as f32 * 15.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(painter, line, ty.regular(ty.caption), detail.width() - 16.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }
    let cancel = Rect::from_min_size(Pos2::new(rect.right() - 190.0, rect.bottom() - 40.0), Vec2::new(80.0, 28.0));
    let approve = Rect::from_min_size(Pos2::new(rect.right() - 102.0, rect.bottom() - 40.0), Vec2::new(88.0, 28.0));
    if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Secondary) {
        state.cancel();
    }
    let label = match pending.action {
        crate::browser::PendingAction::ApplyPrefs => "Write",
        _ => "Allow",
    };
    if small_button(ui, theme, ty, focus, approve, label, ButtonKind::Primary) {
        state.approve();
    }
}

fn approval_card(state: &mut Browser, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, left: f32, width: f32, top: f32, focus: &mut Focus) -> f32 {
    let Some(pending) = state.pending.clone() else { return top };
    let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, 120.0));
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(3));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_strong()));
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 13.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &pending.title, ty.semibold(ty.body), rect.width() - 28.0), ty.semibold(ty.body), theme.colors.text_primary());
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 38.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &pending.body, ty.regular(ty.meta), rect.width() - 28.0), ty.regular(ty.meta), theme.colors.text_secondary());
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 58.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &pending.detail.replace('\n', " "), ty.regular(ty.caption), rect.width() - 28.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    let cancel = Rect::from_min_size(Pos2::new(rect.right() - 190.0, rect.bottom() - 40.0), Vec2::new(80.0, 28.0));
    let approve = Rect::from_min_size(Pos2::new(rect.right() - 102.0, rect.bottom() - 40.0), Vec2::new(88.0, 28.0));
    if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Secondary) {
        state.cancel();
    }
    if small_button(ui, theme, ty, focus, approve, "Write", ButtonKind::Primary) {
        state.approve();
    }
    rect.bottom()
}

// ---------------------------------------------------------------------------
// Small controls
// ---------------------------------------------------------------------------

fn click(ui: &mut Ui, focus: &mut Focus, rect: Rect, id: &str) -> bool {
    let response = ui.interact(rect, egui::Id::new(id), Sense::click());
    let focused = focus.register(response.id, rect);
    widgets::activated(ui.ctx(), &response, focused)
}

fn small_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, kind: ButtonKind) -> bool {
    widgets::button_in(ui, theme, ty, focus, rect, label, kind).clicked()
}

fn empty_hint(theme: &Theme, ty: &Type, painter: &egui::Painter, rect: Rect, text: &str) {
    painter.text(Pos2::new(rect.left() + 8.0, rect.top() + 28.0), Align2::LEFT_TOP, text, ty.regular(ty.meta), theme.colors.text_tertiary());
}

fn toggle_row(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, detail: &str, value: &mut bool, id: &str) -> bool {
    let painter = ui.painter().clone();
    let track = Rect::from_min_size(Pos2::new(rect.right() - 36.0, rect.center().y - 9.0), Vec2::new(34.0, 18.0));
    let response = ui.interact(rect, egui::Id::new(id), Sense::click());
    let focused = focus.register(response.id, rect);
    if focused {
        widgets::focus_ring(&painter, theme, rect);
    }
    let color = if *value { theme.colors.accent() } else { theme.colors.surface(4) };
    painter.rect_filled(track, 9.0, color);
    let knob_x = if *value { track.right() - 9.0 } else { track.left() + 9.0 };
    painter.circle_filled(Pos2::new(knob_x, track.center().y), 6.5, if *value { theme.colors.on_accent() } else { theme.colors.text_tertiary() });
    painter.text(Pos2::new(rect.left(), rect.center().y - 11.0), Align2::LEFT_CENTER, label, ty.regular(ty.meta), theme.colors.text_primary());
    painter.text(
        Pos2::new(rect.left(), rect.center().y + 4.0),
        Align2::LEFT_CENTER,
        widgets::ellipsis(&painter, detail, ty.regular(ty.caption), rect.width() - 48.0),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    if widgets::activated(ui.ctx(), &response, focused) {
        *value = !*value;
        return true;
    }
    false
}

fn stepper(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, label: &str, value: String, rect: Rect, id: &str, mut change: impl FnMut(i32)) {
    let painter = ui.painter().clone();
    painter.text(Pos2::new(rect.left(), rect.center().y), Align2::LEFT_CENTER, label, ty.regular(ty.meta), theme.colors.text_secondary());
    let minus = Rect::from_min_size(Pos2::new(rect.right() - 128.0, rect.center().y - 12.0), Vec2::new(24.0, 24.0));
    let value_rect = Rect::from_min_size(Pos2::new(minus.right() + 4.0, rect.center().y - 12.0), Vec2::new(56.0, 24.0));
    let plus = Rect::from_min_size(Pos2::new(value_rect.right() + 4.0, rect.center().y - 12.0), Vec2::new(24.0, 24.0));
    painter.rect_filled(minus, theme.radii().component("control"), theme.colors.surface(2));
    painter.rect_filled(plus, theme.radii().component("control"), theme.colors.surface(2));
    painter.text(minus.center(), Align2::CENTER_CENTER, "−", ty.medium(ty.meta), theme.colors.text_secondary());
    painter.text(plus.center(), Align2::CENTER_CENTER, "+", ty.medium(ty.meta), theme.colors.text_secondary());
    painter.rect_stroke(value_rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(value_rect.center(), Align2::CENTER_CENTER, widgets::ellipsis(&painter, &value, ty.medium(ty.caption), value_rect.width() - 6.0), ty.medium(ty.caption), theme.colors.text_primary());
    if click(ui, focus, minus, &format!("{id}-minus")) {
        change(-1);
    }
    if click(ui, focus, plus, &format!("{id}-plus")) {
        change(1);
    }
}

fn segmented(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, labels: &[&str], selected: usize, id: &str) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
    let segment = rect.width() / labels.len().max(1) as f32;
    let mut chosen = None;
    for (index, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(Pos2::new(rect.left() + index as f32 * segment, rect.top()), Vec2::new(segment, rect.height()));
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
        if click(ui, focus, cell, &format!("{id}-{index}")) {
            chosen = Some(index);
        }
    }
    chosen
}
