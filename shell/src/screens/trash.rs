//! The Trash window: what is really in the trash folder, with Restore, Delete
//! forever and Empty.
//!
//! Restore puts an item back where it came from and never overwrites. The two
//! permanent actions are not done here: they raise a confirmation dialog and
//! only the confirmed command deletes anything.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::trash::{Entry, Trash};
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::path::Path;
use std::time::{Duration, Instant};

const ROW_H: f32 = 60.0;
const REFRESH: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct TrashView {
    pub items: Vec<Entry>,
    pub selected: Option<String>,
    pub notice: Option<String>,
    pub scanned: Option<Instant>,
    pub scroll: f32,
}

impl TrashView {
    pub fn refresh(&mut self, root: &Path) {
        self.items = Trash::new(root.to_path_buf()).list();
        if let Some(name) = &self.selected {
            if !self.items.iter().any(|entry| &entry.name == name) {
                self.selected = None;
            }
        }
        self.scanned = Some(Instant::now());
    }
}

fn size_text(entry: &Entry) -> String {
    if entry.is_dir {
        "Folder".to_string()
    } else {
        crate::connect::format_bytes(entry.size)
    }
}

pub fn draw(view: &mut TrashView, root: &Path, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let ctx = ui.ctx().clone();
    if view.scanned.map_or(true, |at| at.elapsed() > REFRESH) {
        view.refresh(root);
    }
    ctx.request_repaint_after(REFRESH);
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let area = body.shrink2(Vec2::new(24.0, 22.0));
    if area.width() < 260.0 || area.height() < 160.0 {
        return;
    }

    painter.text(Pos2::new(area.left(), area.top()), Align2::LEFT_TOP, "Trash", ty.semibold(ty.heading), theme.colors.text_primary());
    let count = view.items.len();
    painter.text(
        Pos2::new(area.left(), area.top() + ty.heading + 6.0),
        Align2::LEFT_TOP,
        if count == 0 { "Empty".to_string() } else { format!("{count} item{}", if count == 1 { "" } else { "s" }) },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Actions, right-aligned. Restore and Delete forever need a selected item.
    let has_selection = view.selected.is_some();
    let mut right = area.right();
    let mut action = None;
    for (label, key, enabled) in [("Empty trash", 2, count > 0), ("Delete forever", 1, has_selection), ("Restore", 0, has_selection)] {
        let w = if key == 1 { 124.0 } else { 104.0 };
        let rect = Rect::from_min_size(Pos2::new(right - w, area.top()), Vec2::new(w, 34.0));
        right = rect.left() - 10.0;
        if !enabled {
            let radius = theme.radii().component("control");
            painter.rect_stroke(rect, radius, Stroke::new(1.0, theme.colors.border_subtle()));
            painter.text(rect.center(), Align2::CENTER_CENTER, label, ty.medium(ty.caption), theme.colors.text_disabled());
            continue;
        }
        let kind = if key == 0 { ButtonKind::Primary } else { ButtonKind::Secondary };
        let response = widgets::button_in(ui, theme, ty, focus, rect, label, kind);
        if widgets::activated(&ctx, &response, focus.ring == Some(rect)) {
            action = Some(key);
        }
    }

    let list_top = area.top() + 56.0;
    let note_h = 26.0;
    let list = Rect::from_min_max(Pos2::new(area.left(), list_top), Pos2::new(area.right(), area.bottom() - note_h));
    painter.rect_filled(list, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(list, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));

    if view.items.is_empty() {
        painter.text(list.center() - Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, "The trash is empty", ty.medium(ty.body), theme.colors.text_secondary());
        painter.text(list.center() + Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, "Files you delete in Files wait here until you remove them for good.", ty.regular(ty.caption), theme.colors.text_tertiary());
    } else {
        let visible = ((list.height() - 8.0) / ROW_H).floor().max(1.0) as usize;
        let max_scroll = view.items.len().saturating_sub(visible) as f32;
        if ui.rect_contains_pointer(list) {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            view.scroll = (view.scroll - wheel / ROW_H).clamp(0.0, max_scroll);
        }
        view.scroll = view.scroll.clamp(0.0, max_scroll);
        let first = view.scroll.floor() as usize;
        let items = view.items.clone();
        for (slot, entry) in items.iter().skip(first).take(visible).enumerate() {
            let row = Rect::from_min_size(Pos2::new(list.left() + 4.0, list.top() + 4.0 + slot as f32 * ROW_H), Vec2::new(list.width() - 8.0, ROW_H - 4.0));
            let response = ui.interact(row, egui::Id::new(("trash-row", entry.name.as_str())), Sense::click());
            let focused = focus.register(response.id, row);
            let selected = view.selected.as_deref() == Some(entry.name.as_str());
            if selected {
                painter.rect_filled(row, theme.radii().component("control"), theme.colors.selection());
            } else if response.hovered() {
                painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
            }
            widgets::icon(&painter, Rect::from_center_size(Pos2::new(row.left() + 22.0, row.center().y), Vec2::splat(18.0)), if entry.is_dir { widgets::Icon::Folder } else { widgets::Icon::Doc }, theme.colors.text_secondary());
            let from = entry.original.parent().map(|p| p.display().to_string()).unwrap_or_default();
            let right_col = 150.0_f32.min(row.width() * 0.3);
            painter.text(Pos2::new(row.left() + 46.0, row.top() + 10.0), Align2::LEFT_TOP, entry.display_name(), ty.medium(ty.body), theme.colors.text_primary());
            let clipped = painter.with_clip_rect(Rect::from_min_max(Pos2::new(row.left() + 46.0, row.top()), Pos2::new(row.right() - right_col - 12.0, row.bottom())));
            clipped.text(Pos2::new(row.left() + 46.0, row.bottom() - 9.0), Align2::LEFT_BOTTOM, format!("from {from}"), ty.regular(ty.caption), theme.colors.text_tertiary());
            painter.text(Pos2::new(row.right() - 12.0, row.top() + 10.0), Align2::RIGHT_TOP, size_text(entry), ty.regular(ty.caption), theme.colors.text_secondary());
            painter.text(Pos2::new(row.right() - 12.0, row.bottom() - 9.0), Align2::RIGHT_BOTTOM, entry.deleted.replace('T', "  "), ty.regular(ty.caption), theme.colors.text_tertiary());
            if focused {
                widgets::focus_ring(&painter, theme, row);
            }
            if widgets::activated(&ctx, &response, focused) {
                view.selected = Some(entry.name.clone());
            }
        }
    }

    match action {
        Some(0) => {
            if let Some(name) = view.selected.clone() {
                let bin = Trash::new(root.to_path_buf());
                view.notice = Some(match bin.restore(&name) {
                    Ok(path) => format!("Restored to {}", path.display()),
                    Err(why) => why,
                });
                view.refresh(root);
            }
        }
        Some(1) => {
            if let Some(name) = view.selected.clone() {
                cmds.push(Cmd::TrashForever(name));
            }
        }
        Some(2) => cmds.push(Cmd::TrashEmpty),
        _ => {}
    }

    if let Some(text) = &view.notice {
        let clipped = painter.with_clip_rect(Rect::from_min_max(Pos2::new(area.left(), list.bottom()), Pos2::new(area.right(), body.bottom())));
        clipped.text(Pos2::new(area.left(), list.bottom() + 6.0), Align2::LEFT_TOP, text, ty.regular(ty.caption), theme.colors.text_secondary());
    }
}
