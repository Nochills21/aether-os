//! Desktop widget painting (mission 45).
//!
//! Widgets draw from live data the shell owns: the clock from the local time,
//! the system widget from the latest health sample, shortcuts from library
//! favourites. In arrange mode a widget can be selected, moved by dragging and
//! removed with its corner button.

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Ui, Vec2};

use crate::app::Cmd;
use crate::fonts::Type;
use crate::health::Health;
use crate::library::Library;
use crate::tokens::Theme;
use crate::widgets_system::{WidgetKind, Widgets, GRID_COLS, GRID_ROWS};

#[allow(clippy::too_many_arguments)]
pub fn draw(
    widgets: &mut Widgets,
    health: &Health,
    library: &Library,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    screen: Rect,
    panel: f32,
    workspace: usize,
    theme_name: &str,
    cmds: &mut Vec<Cmd>,
) {
    let area = Rect::from_min_max(Pos2::new(screen.left() + 28.0, screen.top() + panel + 28.0), Pos2::new(screen.right() - 28.0, screen.bottom() - 132.0));
    if area.width() < 120.0 || area.height() < 80.0 || widgets.items().is_empty() {
        return;
    }
    let cell_w = area.width() / GRID_COLS as f32;
    let cell_h = area.height() / GRID_ROWS as f32;
    let painter = ui.painter().clone();
    let now = chrono::Local::now();

    let mut remove: Option<u64> = None;
    let mut open_app: Option<String> = None;
    let items: Vec<crate::widgets_system::Widget> = widgets.items().to_vec();
    for widget in &items {
        let rect = Rect::from_min_size(Pos2::new(area.left() + widget.x as f32 * cell_w, area.top() + widget.y as f32 * cell_h), Vec2::new(widget.w as f32 * cell_w - 8.0, widget.h as f32 * cell_h - 8.0));
        if rect.width() < 40.0 || rect.height() < 30.0 {
            continue;
        }
        let resp = ui.interact(rect, egui::Id::new(("desktop-widget", widget.id)), if widgets.editing { Sense::click_and_drag() } else { Sense::hover() });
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
        }
        let selected = widgets.selected == Some(widget.id);
        painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1).gamma_multiply(0.92));
        painter.rect_stroke(rect, theme.radii().component("card"), egui::Stroke::new(1.0, if selected && widgets.editing { theme.colors.accent() } else { theme.colors.border_subtle() }));
        let pad = 12.0;
        let mut y = rect.top() + pad;
        let title = widget.kind.label();
        painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, title, ty.medium(ty.meta), theme.colors.text_tertiary());
        y += 18.0;
        match widget.kind {
            WidgetKind::Clock => {
                let big = ty.semibold(rect.height().min(64.0) * 0.42 + 12.0);
                painter.text(Pos2::new(rect.left() + pad, y + 4.0), Align2::LEFT_TOP, now.format("%H:%M").to_string(), big, theme.colors.text_primary());
                painter.text(Pos2::new(rect.left() + pad, rect.bottom() - 26.0), Align2::LEFT_BOTTOM, now.format("%a %d %b").to_string(), ty.regular(ty.caption), theme.colors.text_secondary());
            }
            WidgetKind::Calendar => {
                let today = chrono::Datelike::day(&now) as u32;
                painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, now.format("%B").to_string(), ty.regular(ty.caption), theme.colors.text_secondary());
                let mut col = 0;
                let mut row = 0;
                let cell = (rect.width() - pad * 2.0) / 7.0;
                let start = rect.top() + 46.0;
                for day in 1..=28u32 {
                    let name = day.to_string();
                    let x = rect.left() + pad + col as f32 * cell;
                    let yy = start + row as f32 * 18.0;
                    let color = if day == today { theme.colors.accent() } else { theme.colors.text_tertiary() };
                    painter.text(Pos2::new(x, yy), Align2::LEFT_TOP, name, ty.regular(ty.meta), color);
                    col += 1;
                    if col == 7 {
                        col = 0;
                        row += 1;
                    }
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
                let sample = health.latest();
                let cpu = sample.and_then(|sample| sample.cpu).map(|value| format!("CPU {value:.0}%")).unwrap_or_else(|| "CPU —".into());
                let memory = sample.and_then(|sample| sample.memory.as_ref()).map(|memory| format!("Memory {:.0}%", memory.percent())).unwrap_or_else(|| "Memory —".into());
                painter.text(Pos2::new(rect.left() + pad, y), Align2::LEFT_TOP, cpu, ty.regular(ty.caption), theme.colors.text_secondary());
                painter.text(Pos2::new(rect.left() + pad, y + 18.0), Align2::LEFT_TOP, memory, ty.regular(ty.caption), theme.colors.text_secondary());
                if let Some(disk) = sample.and_then(|sample| sample.disks.first()) {
                    painter.text(Pos2::new(rect.left() + pad, y + 36.0), Align2::LEFT_TOP, format!("{} {:.0}% full", disk.name, disk.used_percent()), ty.regular(ty.meta), theme.colors.text_tertiary());
                }
                if sample.is_some() && sample.and_then(|sample| sample.error.as_ref()).is_some() {
                    painter.text(Pos2::new(rect.left() + pad, y + 52.0), Align2::LEFT_TOP, "Last sample failed", ty.regular(ty.meta), theme.colors.warning());
                }
            }
            WidgetKind::Shortcuts => {
                let favorites: Vec<(String, String)> = library.favorites().iter().take(4).map(|app| (app.id.clone(), app.name.clone())).collect();
                let mut x = rect.left() + pad;
                for (id, name) in favorites {
                    let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(rect.width() / 2.2 - 8.0, 26.0));
                    painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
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
                let sample = health.latest();
                let health_text = match sample {
                    Some(sample) if sample.error.is_some() => "health unknown".to_string(),
                    Some(_) => "health sampled".to_string(),
                    None => "no sample".to_string(),
                };
                let line = format!("Desktop {} · {} · {health_text}", workspace + 1, theme_name);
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
