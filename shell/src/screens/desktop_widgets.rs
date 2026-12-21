//! Desktop widget painting (mission 45, restyled for the Aether Violet
//! reference).
//!
//! Widgets draw from live data the shell owns: the clock from the local time,
//! the calendar from the month grid, the system widget from the latest health
//! sample, shortcuts from library favourites. In arrange mode a widget can be
//! selected, moved by dragging and removed with its corner button. Outside
//! arrange mode, clicking the clock or calendar opens the calendar panel and
//! clicking the monitor opens System Monitor.

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Ui, Vec2};

use crate::app::Cmd;
use crate::fonts::Type;
use crate::library::Library;
use crate::screens::monitor::MonitorState;
use crate::tokens::Theme;
use crate::widgets_system::{WidgetKind, Widgets, GRID_COLS, GRID_ROWS};

#[allow(clippy::too_many_arguments)]
pub fn draw(
    widgets: &mut Widgets,
    monitor: &MonitorState,
    library: &Library,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    screen: Rect,
    panel: f32,
    workspace: usize,
    theme_name: &str,
    calendar_open: bool,
    cmds: &mut Vec<Cmd>,
) {
    let area = Rect::from_min_max(Pos2::new(screen.left() + 28.0, screen.top() + panel + 24.0), Pos2::new(screen.right() - 24.0, screen.bottom() - 124.0));
    if area.width() < 120.0 || area.height() < 80.0 || widgets.items().is_empty() {
        return;
    }
    let cell_w = area.width() / GRID_COLS as f32;
    let cell_h = area.height() / GRID_ROWS as f32;
    let painter = ui.painter().clone();
    let now = chrono::Local::now();
    let radius = theme.radii().component("widget");

    let mut remove: Option<u64> = None;
    let mut open_app: Option<String> = None;
    let mut open_calendar = false;
    let mut open_monitor = false;
    let items: Vec<crate::widgets_system::Widget> = widgets.items().to_vec();
    for widget in &items {
        let rect = Rect::from_min_size(
            Pos2::new(area.left() + widget.x as f32 * cell_w, area.top() + widget.y as f32 * cell_h),
            Vec2::new(widget.w as f32 * cell_w - 10.0, widget.h as f32 * cell_h - 10.0),
        );
        if rect.width() < 40.0 || rect.height() < 30.0 {
            continue;
        }
        let sense = if widgets.editing { Sense::click_and_drag() } else { Sense::click() };
        let resp = ui.interact(rect, egui::Id::new(("desktop-widget", widget.id)), sense);
        if widgets.editing && resp.clicked() {
            widgets.selected = Some(widget.id);
        }
        if widgets.editing && resp.dragged() {
            let delta = resp.drag_delta();
            let dx = (delta.x / cell_w).round();
            let dy = (delta.y / cell_h).round();
            if dx.abs() >= 1.0 || dy.abs() >= 1.0 {
                // Move one cell per drag frame, then reset the baseline.
                let moved = widgets.move_by(widget.id, dx as i32, dy as i32);
                if moved {
                    ui.ctx().request_repaint();
                }
            }
        } else if !widgets.editing && resp.clicked() {
            match widget.kind {
                WidgetKind::Clock | WidgetKind::Calendar => open_calendar = true,
                WidgetKind::Monitor => open_monitor = true,
                _ => {}
            }
        }
        let selected = widgets.selected == Some(widget.id);
        // Frosted card: navy glass with a fine lavender rim and a top sheen.
        painter.rect_filled(rect, radius, theme.colors.surface(2).gamma_multiply(if widgets.editing { 0.92 } else { 0.80 }));
        painter.line_segment(
            [Pos2::new(rect.left() + radius, rect.top() + 1.0), Pos2::new(rect.right() - radius, rect.top() + 1.0)],
            egui::Stroke::new(1.0, theme.colors.text_primary().gamma_multiply(0.16)),
        );
        let border = if (selected && widgets.editing) || (calendar_open && matches!(widget.kind, WidgetKind::Clock | WidgetKind::Calendar)) {
            theme.colors.accent().gamma_multiply(0.80)
        } else {
            theme.colors.text_primary().gamma_multiply(0.14)
        };
        painter.rect_stroke(rect, radius, egui::Stroke::new(1.0, border));
        let pad = 14.0;
        let mut y = rect.top() + pad;
        match widget.kind {
            WidgetKind::Clock => {
                // Big time and one date line, like the reference: no caption.
                let big = ty.semibold((rect.height() * 0.42).clamp(24.0, 46.0));
                let time = painter.text(Pos2::new(rect.left() + pad, rect.top() + pad - 6.0), Align2::LEFT_TOP, now.format("%H:%M").to_string(), big, theme.colors.text_primary());
                let date_y = (time.bottom() + 0.0).min(rect.bottom() - pad - ty.body);
                painter.text(Pos2::new(rect.left() + pad, date_y), Align2::LEFT_TOP, now.format("%a, %-d %B").to_string(), ty.regular(ty.body), theme.colors.text_secondary());
            }
            WidgetKind::Calendar => {
                use chrono::Datelike;
                let today = now.day();
                painter.text(Pos2::new(rect.left() + pad, rect.top() + pad - 2.0), Align2::LEFT_TOP, now.format("%B %Y").to_string(), ty.medium(ty.body), theme.colors.text_primary());
                let header_y = rect.top() + pad + 26.0;
                let cell = (rect.width() - pad * 2.0) / 7.0;
                let first = now.date_naive().with_day(1).unwrap_or(now.date_naive());
                let offset = first.weekday().num_days_from_monday() as usize;
                let next = if first.month() == 12 { chrono::NaiveDate::from_ymd_opt(first.year() + 1, 1, 1) } else { chrono::NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1) };
                let days = next.map(|n| (n - first).num_days() as u32).unwrap_or(30);
                let rows = ((offset as u32 + days + 6) / 7) as f32;
                let row_h = ((rect.bottom() - pad - header_y - 14.0) / rows).clamp(14.0, 24.0);
                for (i, name) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
                    painter.text(Pos2::new(rect.left() + pad + (i as f32 + 0.5) * cell, header_y), Align2::CENTER_TOP, *name, ty.regular(ty.caption), theme.colors.text_tertiary());
                }
                let start = header_y + 20.0;
                for day in 1..=days {
                    let slot = offset + day as usize - 1;
                    let center = Pos2::new(rect.left() + pad + ((slot % 7) as f32 + 0.5) * cell, start + (slot / 7) as f32 * row_h + row_h / 2.0);
                    if day == today {
                        painter.circle_filled(center, (row_h / 2.0).min(cell / 2.0) - 2.0, theme.colors.accent());
                    }
                    let color = if day == today { theme.colors.on_accent() } else { theme.colors.text_secondary() };
                    painter.text(center, Align2::CENTER_CENTER, day.to_string(), ty.regular(ty.meta), color);
                }
            }
            WidgetKind::Notes => {
                let text = widget.config.get("text").cloned().unwrap_or_else(|| "Open the Hub to keep a note here.".into());
                for line in text.lines().take(3) {
                    painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, crate::widgets::ellipsis(&painter, line, ty.regular(ty.caption), rect.width() - pad * 2.0), ty.regular(ty.caption), theme.colors.text_secondary());
                    y += 18.0;
                }
            }
            WidgetKind::Monitor => {
                // "System Monitor" mark, then CPU / RAM / Disk with a coloured
                // bar between the label and the percentage.
                painter.circle_filled(Pos2::new(rect.left() + pad + 6.0, y + 8.0), 7.0, theme.colors.accent());
                crate::widgets::icon(&painter, Rect::from_center_size(Pos2::new(rect.left() + pad + 6.0, y + 8.0), Vec2::splat(9.0)), crate::widgets::Icon::Monitor, theme.colors.on_accent());
                painter.text(Pos2::new(rect.left() + pad + 18.0, y + 8.0), Align2::LEFT_CENTER, "System Monitor", ty.medium(ty.meta), theme.colors.text_primary());
                y += 26.0;
                let mem = monitor.mem_used as f32 / monitor.mem_total.max(1) as f32;
                let disk = monitor.disk_used as f32 / monitor.disk_total.max(1) as f32;
                let rows = [
                    ("CPU", monitor.cpu / 100.0, format!("{:.0}%", monitor.cpu), theme.colors.accent()),
                    ("RAM", mem, format!("{:.0}%", mem * 100.0), theme.colors.info()),
                    ("Disk", disk, format!("{:.0}%", disk * 100.0), theme.colors.success()),
                ];
                let row_h = ((rect.bottom() - 8.0 - y) / 3.0).clamp(18.0, 32.0);
                for (label, fraction, value, color) in rows {
                    let cy = y + row_h / 2.0;
                    painter.text(Pos2::new(rect.left() + pad, cy), Align2::LEFT_CENTER, label, ty.regular(ty.meta), theme.colors.text_secondary());
                    painter.text(Pos2::new(rect.right() - pad, cy), Align2::RIGHT_CENTER, value, ty.medium(ty.meta), theme.colors.text_primary());
                    let left = rect.left() + pad + 44.0;
                    let right = rect.right() - pad - 48.0;
                    if right - left > 20.0 {
                        let bar = Rect::from_min_size(Pos2::new(left, cy - 1.5), Vec2::new(right - left, 3.0));
                        painter.rect_filled(bar, 2.0, theme.colors.surface(3));
                        let fill = Rect::from_min_size(bar.min, Vec2::new(bar.width() * fraction.clamp(0.0, 1.0), bar.height()));
                        painter.rect_filled(fill, 2.0, color);
                    }
                    y += row_h;
                }
            }
            WidgetKind::Shortcuts => {
                let favorites: Vec<(String, String)> = library.favorites().iter().take(4).map(|app| (app.id.clone(), app.name.clone())).collect();
                let mut x = rect.left() + pad;
                for (id, name) in favorites {
                    let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(rect.width() / 2.2 - 8.0, 26.0));
                    painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(3));
                    painter.text(chip.center(), Align2::CENTER_CENTER, name, ty.regular(ty.meta), theme.colors.text_secondary());
                    let resp = ui.interact(chip, egui::Id::new(("widget-app", widget.id, &id)), Sense::click());
                    if resp.clicked() {
                        open_app = Some(id);
                    }
                    x += chip.width() + 8.0;
                    if x + chip.width() > rect.right() - pad {
                        x = rect.left() + pad;
                        y += 32.0;
                    }
                }
                if library.favorites().is_empty() {
                    painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, "Pin applications in the Hub.", ty.regular(ty.meta), theme.colors.text_tertiary());
                }
            }
            WidgetKind::Info => {
                let line = format!("Desktop {} · {}", workspace + 1, theme_name);
                painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, crate::widgets::ellipsis(&painter, &line, ty.regular(ty.caption), rect.width() - pad * 2.0), ty.regular(ty.caption), theme.colors.text_secondary());
            }
        }
        if widgets.editing && selected {
            let close = Rect::from_center_size(Pos2::new(rect.right() - 12.0, rect.top() + 12.0), Vec2::splat(18.0));
            painter.rect_filled(close, 4.0, theme.colors.surface(3));
            crate::widgets::icon(&painter, Rect::from_center_size(close.center(), Vec2::splat(8.0)), crate::widgets::Icon::Close, theme.colors.text_secondary());
            let resp = ui.interact(close, egui::Id::new(("widget-close", widget.id)), Sense::click());
            if resp.clicked() {
                remove = Some(widget.id);
            }
        }
    }
    if let Some(id) = remove {
        widgets.remove(id);
    }
    if open_calendar {
        cmds.push(Cmd::ToggleCalendar(true));
        cmds.push(Cmd::Open(crate::app::WindowId::Calendar));
    }
    if open_monitor {
        cmds.push(Cmd::Open(crate::app::WindowId::Monitor));
    }
    if let Some(id) = open_app {
        if let Some(window) = crate::app::WindowId::from_key(&id) {
            cmds.push(Cmd::Open(window));
        } else if let Some(app) = library.apps().iter().find(|app| app.id == id) {
            if app.external {
                let _ = crate::library::open_path(std::path::Path::new(&app.target));
            }
        }
    }
}
