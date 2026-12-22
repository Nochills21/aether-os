//! Keyboard shortcut settings surface: one category at a time, the current
//! chord per action, capture for a new chord and a reset for any row.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::shortcuts::{Category, Shortcuts};
use crate::tokens::Theme;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Debug)]
pub struct ShortcutView {
    pub category: Category,
    /// Action that waits for the next chord.
    pub capturing: Option<&'static str>,
    pub message: Option<String>,
}

impl Default for ShortcutView {
    fn default() -> Self {
        Self { category: Category::Desktop, capturing: None, message: None }
    }
}

pub fn draw(shortcuts: &mut Shortcuts, view: &mut ShortcutView, theme: &Theme, ty: &Type, ui: &mut Ui, screen: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let painter = ui.painter().clone();
    let width = 560.0_f32.min(screen.width() - 40.0);
    let height = 560.0_f32.min(screen.height() - 80.0);
    let rect = Rect::from_center_size(screen.center(), Vec2::new(width, height));
    crate::materials::shadow(&painter, rect, theme.radii().component("card"), theme.mode == crate::tokens::Mode::Light);
    crate::materials::glass_tokens(&painter, theme, rect, theme.radii().component("card"), "glass-thick", false);
    // A click away from the panel closes it and cancels a capture.
    let outside = ui.interact(screen, egui::Id::new("shortcuts-scrim"), Sense::click());
    if outside.clicked() && !rect.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or(Pos2::ZERO)) {
        view.capturing = None;
        cmds.push(Cmd::ShortcutsOpen(false));
        return;
    }

    let left = rect.left() + 20.0;
    let right = rect.right() - 20.0;
    painter.text(Pos2::new(left, rect.top() + 24.0), Align2::LEFT_BOTTOM, "Keyboard shortcuts", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(right, rect.top() + 24.0), Align2::RIGHT_BOTTOM, format!("{} changed", shortcuts.changed()), ty.regular(ty.caption), theme.colors.text_tertiary());
    let close = Rect::from_center_size(Pos2::new(right - 4.0, rect.top() + 44.0), Vec2::splat(18.0));
    let cresp = ui.interact(close, egui::Id::new("shortcuts-close"), Sense::click());
    if cresp.hovered() {
        painter.rect_filled(close, 4.0, theme.colors.surface(3));
    }
    widgets::icon(&painter, Rect::from_center_size(close.center(), Vec2::splat(10.0)), widgets::Icon::Close, theme.colors.text_secondary());
    if cresp.clicked() {
        view.capturing = None;
        cmds.push(Cmd::ShortcutsOpen(false));
    }

    // Categories as a single row of chips.
    let mut cx = left;
    for category in Category::ALL {
        let label = category.label();
        let chip = Rect::from_min_size(Pos2::new(cx, rect.top() + 44.0), Vec2::new(32.0 + label.chars().count() as f32 * 7.0, 26.0));
        let selected = view.category == category;
        let resp = ui.interact(chip, egui::Id::new(("shortcut-cat", label)), Sense::click());
        if selected {
            painter.rect_filled(chip, theme.radii().component("control"), theme.colors.accent_muted());
        } else if resp.hovered() {
            painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
        }
        painter.text(chip.center(), Align2::CENTER_CENTER, label, ty.regular(ty.caption), if selected { theme.colors.accent() } else { theme.colors.text_secondary() });
        if resp.clicked() {
            view.category = category;
            view.capturing = None;
        }
        cx += chip.width() + 6.0;
    }

    // Rows for the chosen category.
    let rows = shortcuts.in_category(view.category);
    let mut y = rect.top() + 88.0;
    for binding in rows {
        let row = Rect::from_min_size(Pos2::new(left, y), Vec2::new(right - left, 40.0));
        painter.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, binding.label, ty.regular(ty.body), theme.colors.text_primary());
        if !binding.scope.label().eq("Desktop") {
            painter.text(Pos2::new(row.left() + 4.0, row.bottom() - 6.0), Align2::LEFT_BOTTOM, binding.scope.label(), ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        let capturing = view.capturing == Some(binding.action);
        let chord_text = if capturing { "Press a chord…".to_string() } else { binding.chord.clone() };
        let chip_width = 40.0 + chord_text.chars().count() as f32 * 7.0;
        let chord = Rect::from_min_size(Pos2::new(row.right() - chip_width - 76.0, row.top() + 8.0), Vec2::new(chip_width, 24.0));
        let resp = ui.interact(chord, egui::Id::new(("shortcut-chord", binding.action)), Sense::click());
        let focused = focus.register(resp.id, chord);
        painter.rect_filled(chord, theme.radii().component("control"), if capturing { theme.colors.accent_muted() } else { theme.colors.surface(2) });
        if resp.hovered() || focused {
            painter.rect_stroke(chord, theme.radii().component("control"), Stroke::new(1.0, theme.colors.accent()));
        }
        painter.text(chord.center(), Align2::CENTER_CENTER, &chord_text, ty.mono(ty.caption), if capturing { theme.colors.accent() } else if binding.is_default() { theme.colors.text_secondary() } else { theme.colors.text_primary() });
        if resp.clicked() {
            view.capturing = if capturing { None } else { Some(binding.action) };
            view.message = None;
            let _ = cmds;
        }
        let reset = Rect::from_min_size(Pos2::new(row.right() - 68.0, row.top() + 8.0), Vec2::new(64.0, 24.0));
        let rresp = ui.interact(reset, egui::Id::new(("shortcut-reset", binding.action)), Sense::click());
        if !binding.is_default() {
            if rresp.hovered() {
                painter.rect_filled(reset, theme.radii().component("control"), theme.colors.surface(3));
            }
            painter.text(reset.center(), Align2::CENTER_CENTER, "Reset", ty.regular(ty.caption), theme.colors.text_secondary());
            if rresp.clicked() {
                cmds.push(Cmd::ShortcutReset(binding.action.to_string()));
                view.message = Some(format!("{} is back to {}.", binding.label, binding.default));
            }
        } else {
            painter.text(reset.center(), Align2::CENTER_CENTER, "Default", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 44.0;
    }

    // Footer.
    painter.line_segment([Pos2::new(left, rect.bottom() - 54.0), Pos2::new(right, rect.bottom() - 54.0)], Stroke::new(1.0, theme.colors.border_subtle()));
    if let Some(message) = &view.message {
        painter.text(Pos2::new(left, rect.bottom() - 30.0), Align2::LEFT_CENTER, widgets::ellipsis(&painter, message, ty.regular(ty.caption), right - left - 130.0), ty.regular(ty.caption), theme.colors.text_secondary());
    } else if view.capturing.is_some() {
        painter.text(Pos2::new(left, rect.bottom() - 30.0), Align2::LEFT_CENTER, "Press Escape to cancel.", ty.regular(ty.caption), theme.colors.text_tertiary());
    } else if let Some(notice) = &shortcuts.notice {
        painter.text(Pos2::new(left, rect.bottom() - 30.0), Align2::LEFT_CENTER, widgets::ellipsis(&painter, notice, ty.regular(ty.caption), right - left - 130.0), ty.regular(ty.caption), theme.colors.warning());
    } else {
        painter.text(Pos2::new(left, rect.bottom() - 30.0), Align2::LEFT_CENTER, "Click a chord to change it. Desktop chords work everywhere; app chords need that app focused.", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    let reset_all = Rect::from_min_size(Pos2::new(right - 104.0, rect.bottom() - 42.0), Vec2::new(104.0, 24.0));
    let aresp = ui.interact(reset_all, egui::Id::new("shortcut-reset-all"), Sense::click());
    if aresp.hovered() {
        painter.rect_filled(reset_all, theme.radii().component("control"), theme.colors.surface(3));
    }
    painter.text(reset_all.center(), Align2::CENTER_CENTER, "Reset all", ty.regular(ty.caption), theme.colors.text_secondary());
    if aresp.clicked() {
        view.capturing = None;
        cmds.push(Cmd::ShortcutResetAll);
    }
}
