//! Desktop widget painting: the reference right rail with the clock, calendar
//! and system monitor cards.
//!
//! Widgets draw from live data the shell owns: the clock from the local time,
//! the calendar from the month grid, the system widget from the latest health
//! sample and its history, shortcuts from library favourites. In arrange mode
//! a widget can be selected, moved by dragging and removed with its corner
//! button. Outside arrange mode, clicking the clock or calendar opens the
//! calendar panel and clicking the monitor opens System Monitor.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::app::Cmd;
use crate::fonts::Type;
use crate::library::Library;
use crate::screens::monitor::MonitorState;
use crate::tokens::Theme;
use crate::widgets_system::{WidgetKind, Widgets, GRID_COLS, GRID_ROWS};

/// A filled sparkline: a translucent trapezoid under each segment plus a crisp
/// polyline. Built from a few dozen filled quads, so there is no texture and
/// no per-frame blur.
fn sparkline(painter: &egui::Painter, rect: Rect, values: &[f32], color: Color32) {
    if rect.width() < 12.0 || rect.height() < 6.0 {
        return;
    }
    let recent: Vec<f32> = values.iter().rev().take(24).copied().rev().collect();
    if recent.len() < 2 {
        painter.line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.2, color.gamma_multiply(0.55)));
        return;
    }
    let mut lo = recent.iter().cloned().fold(f32::INFINITY, f32::min);
    let mut hi = recent.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    if (hi - lo).abs() < 0.5 {
        hi += 1.0;
        lo -= 1.0;
    }
    let pad = (hi - lo) * 0.12;
    lo = (lo - pad).max(0.0);
    hi = (hi + pad).max(lo + 1.0);
    let step = rect.width() / (recent.len() - 1) as f32;
    let points: Vec<Pos2> = recent
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let t = ((value - lo) / (hi - lo)).clamp(0.0, 1.0);
            Pos2::new(rect.left() + i as f32 * step, rect.bottom() - t * rect.height())
        })
        .collect();
    let fill = color.gamma_multiply(0.16);
    for pair in points.windows(2) {
        let quad = vec![
            pair[0],
            pair[1],
            Pos2::new(pair[1].x, rect.bottom()),
            Pos2::new(pair[0].x, rect.bottom()),
        ];
        painter.add(egui::Shape::convex_polygon(quad, fill, Stroke::NONE));
    }
    let tip = points.last().copied();
    painter.add(egui::Shape::line(points, Stroke::new(1.5, color)));
    // Small bright head on the latest sample.
    if let Some(tip) = tip {
        painter.circle_filled(tip, 1.8, color);
    }
}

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
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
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
    let radius = (theme.radii().component("widget") + 8.0).min(20.0);
    let light = theme.mode.key() == "light";
    let glass = glass_opts.context(theme, materials, 1.0);
    let widget_style = glass.style("glass-regular");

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
        // Frosted card: shared glass material and a two-layer shadow. A soft
        // violet glow warms the bottom-right corner like the reference.
        crate::materials::shadow(&painter, rect, radius, light);
        crate::materials::paint(&painter, rect, radius, &widget_style);
        if matches!(widget.kind, WidgetKind::Clock) {
            // Three faint nested discs make a soft corner glow without a hard edge.
            let glow_center = Pos2::new(rect.right() - 46.0, rect.bottom() - 34.0);
            for (radius, alpha) in [(48.0, 0.030), (36.0, 0.040), (24.0, 0.050)] {
                painter.circle_filled(glow_center, radius, theme.colors.accent().gamma_multiply(if light { alpha * 0.5 } else { alpha }));
            }
        }
        let border = if (selected && widgets.editing) || (calendar_open && matches!(widget.kind, WidgetKind::Clock | WidgetKind::Calendar)) {
            theme.colors.accent().gamma_multiply(0.85)
        } else if resp.hovered() && !widgets.editing {
            theme.colors.border_strong().gamma_multiply(0.65)
        } else {
            theme.colors.border_subtle().gamma_multiply(0.8)
        };
        painter.rect_stroke(rect, radius, Stroke::new(if selected && widgets.editing { 1.5 } else { 1.0 }, border));
        let narrow = rect.width() < 210.0;
        let pad = if narrow { 10.0 } else { 16.0 };
        let mut y = rect.top() + pad;
        match widget.kind {
            WidgetKind::Clock => {
                // Big time and the full reference date line.
                let big = ty.semibold((rect.height() * 0.36).clamp(30.0, 46.0));
                let time = painter.text(Pos2::new(rect.left() + pad, rect.top() + pad - 4.0), Align2::LEFT_TOP, now.format("%H:%M").to_string(), big, theme.colors.text_primary());
                let date_y = (time.bottom() + 4.0).min(rect.bottom() - pad - ty.body);
                painter.text(
                    Pos2::new(rect.left() + pad, date_y),
                    Align2::LEFT_TOP,
                    now.format("%a, %-d %B").to_string(),
                    ty.regular(ty.body),
                    theme.colors.text_secondary(),
                );
            }
            WidgetKind::Calendar => {
                use chrono::Datelike;
                let today = now.day();
                let title = now.format("%B %Y").to_string();
                // On narrow cards the header, chevrons and week rows all step
                // down one size so nothing collides at 1024 px wide.
                let title_font = if narrow { ty.medium(ty.meta) } else { ty.medium(ty.body) };
                painter.text(Pos2::new(rect.left() + pad, rect.top() + pad - 2.0), Align2::LEFT_TOP, title, title_font, theme.colors.text_primary());
                // Chevrons are part of the calendar card; a click anywhere on
                // the card opens the full Calendar window.
                let chev_right = Pos2::new(rect.right() - pad - if narrow { 4.0 } else { 6.0 }, rect.top() + pad + if narrow { 7.0 } else { 10.0 });
                let chev_left = Pos2::new(chev_right.x - if narrow { 18.0 } else { 24.0 }, chev_right.y);
                let chev_size = if narrow { 11.0 } else { 13.0 };
                crate::widgets::icon(&painter, Rect::from_center_size(chev_right, Vec2::splat(chev_size)), crate::widgets::Icon::Chevron, theme.colors.text_tertiary());
                crate::widgets::icon(&painter, Rect::from_center_size(chev_left, Vec2::splat(chev_size)), crate::widgets::Icon::ChevronLeft, theme.colors.text_tertiary());
                let header_y = rect.top() + pad + if narrow { 20.0 } else { 26.0 };
                let cell = (rect.width() - pad * 2.0) / 7.0;
                let first = now.date_naive().with_day(1).unwrap_or(now.date_naive());
                let offset = first.weekday().num_days_from_monday() as usize;
                let next = if first.month() == 12 { chrono::NaiveDate::from_ymd_opt(first.year() + 1, 1, 1) } else { chrono::NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1) };
                let days = next.map(|n| (n - first).num_days() as u32).unwrap_or(30);
                let rows = ((offset as u32 + days + 6) / 7) as f32;
                let start = header_y + if narrow { 15.0 } else { 20.0 };
                let row_h = ((rect.bottom() - pad - start) / rows).clamp(12.0, 24.0);
                let week_font = ty.regular(if narrow { 10.0 } else { ty.caption });
                let day_font = ty.regular(if narrow { 11.0 } else { ty.meta });
                for (i, name) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
                    painter.text(Pos2::new(rect.left() + pad + (i as f32 + 0.5) * cell, header_y), Align2::CENTER_TOP, *name, week_font.clone(), theme.colors.text_tertiary());
                }
                for day in 1..=days {
                    let slot = offset + day as usize - 1;
                    let center = Pos2::new(rect.left() + pad + ((slot % 7) as f32 + 0.5) * cell, start + (slot / 7) as f32 * row_h + row_h / 2.0);
                    if day == today {
                        painter.circle_filled(center, (row_h / 2.0).min(cell / 2.0) - 2.0, theme.colors.accent());
                    }
                    let color = if day == today { theme.colors.on_accent() } else { theme.colors.text_secondary() };
                    painter.text(center, Align2::CENTER_CENTER, day.to_string(), day_font.clone(), color);
                }
            }
            WidgetKind::Notes => {
                painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, "Note", ty.medium(ty.caption), theme.colors.text_tertiary());
                y += 20.0;
                let text = widget.config.get("text").cloned().unwrap_or_else(|| "Open the Hub to keep a note here.".into());
                for line in text.lines().take(3) {
                    painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, crate::widgets::ellipsis(&painter, line, ty.regular(ty.caption), rect.width() - pad * 2.0), ty.regular(ty.caption), theme.colors.text_secondary());
                    y += 18.0;
                }
            }
            WidgetKind::Monitor => {
                // Header with a small violet chip in a circle and "System
                // Monitor", then CPU, RAM and Disk rows with sparklines.
                let chip_center = Pos2::new(rect.left() + pad + 10.0, y + 10.0);
                painter.circle_filled(chip_center, 11.0, theme.colors.accent().gamma_multiply(0.22));
                crate::widgets::icon(&painter, Rect::from_center_size(chip_center, Vec2::splat(14.0)), crate::widgets::Icon::Chip, theme.colors.accent());
                painter.text(Pos2::new(chip_center.x + 18.0, chip_center.y), Align2::LEFT_CENTER, "System Monitor", ty.medium(ty.meta), theme.colors.text_primary());
                y += 32.0;
                let mem = monitor.mem_used as f32 / monitor.mem_total.max(1) as f32;
                let disk = monitor.disk_used as f32 / monitor.disk_total.max(1) as f32;
                let rows: [(&str, f32, Vec<f32>, Color32); 3] = [
                    ("CPU", monitor.cpu, monitor.history.iter().copied().collect(), theme.colors.accent()),
                    ("RAM", mem * 100.0, monitor.mem_history.iter().copied().collect(), theme.colors.info()),
                    ("Disk", disk * 100.0, monitor.disk_history.iter().copied().collect(), theme.colors.success()),
                ];
                let row_h = ((rect.bottom() - pad - y) / 3.0).clamp(20.0, 34.0);
                let label_w = 34.0;
                let value_w = 38.0;
                for (label, value, history, color) in rows {
                    let cy = y + row_h / 2.0;
                    painter.text(Pos2::new(rect.left() + pad, cy), Align2::LEFT_CENTER, label, ty.regular(ty.caption), theme.colors.text_secondary());
                    painter.text(Pos2::new(rect.right() - pad, cy), Align2::RIGHT_CENTER, format!("{value:.0}%"), ty.medium(ty.caption), theme.colors.text_primary());
                    let graph = Rect::from_min_max(
                        Pos2::new(rect.left() + pad + label_w, cy - (row_h * 0.30).min(9.0)),
                        Pos2::new(rect.right() - pad - value_w, cy + (row_h * 0.30).min(9.0)),
                    );
                    sparkline(&painter, graph, &history, color);
                    y += row_h;
                }
            }
            WidgetKind::Shortcuts => {
                let favorites: Vec<(String, String)> = library.favorites().iter().take(4).map(|app| (app.id.clone(), app.name.clone())).collect();
                let mut x = rect.left() + pad;
                for (id, name) in favorites {
                    let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(rect.width() / 2.2 - 8.0, 26.0));
                    painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(3).gamma_multiply(0.72));
                    painter.rect_stroke(chip, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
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
                painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, format!("Desktop {}", workspace + 1), ty.medium(ty.meta), theme.colors.text_primary());
                painter.text(Pos2::new(rect.left() + pad, y + 20.0), Align2::LEFT_TOP, crate::widgets::ellipsis(&painter, theme_name, ty.regular(ty.caption), rect.width() - pad * 2.0), ty.regular(ty.caption), theme.colors.text_tertiary());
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
