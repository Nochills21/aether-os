//! The Tasky window: views and lists on the left, the tasks of the chosen view
//! in the middle, and the details of the selected task on the right (or in
//! place of the list when the window is narrow).

use crate::ai_client::{self, Job};
use crate::fonts::Type;
use crate::tasky::{self, Repeat, Tasky, Unit, View};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus, Icon};
use chrono::{Duration, Local, NaiveDate};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

const SIDEBAR_W: f32 = 196.0;
const ROW_H: f32 = 46.0;
const DETAIL_W: f32 = 330.0;

/// State of the two local-AI views. Requests run on a worker thread, so the
/// window keeps painting while the model writes, and every result here comes
/// from a real answer or a real error from the local server.
pub struct AiState {
    pub planner_job: Option<Job>,
    pub meeting_job: Option<Job>,
    pub planner_result: Option<String>,
    pub meeting_result: Option<String>,
    pub planner_error: Option<String>,
    pub meeting_error: Option<String>,
    /// Meeting notes or transcript typed or pasted by the person.
    pub meeting: String,
    /// How many action items the last click added to Tasky.
    pub added: Option<usize>,
}

impl Default for AiState {
    fn default() -> Self {
        Self {
            planner_job: None,
            meeting_job: None,
            planner_result: None,
            meeting_result: None,
            planner_error: None,
            meeting_error: None,
            meeting: String::new(),
            added: None,
        }
    }
}

pub fn draw(tasky: &mut Tasky, ai: &mut AiState, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    if body.width() < 420.0 || body.height() < 280.0 {
        return;
    }
    let today = Local::now().date_naive();
    let sidebar = Rect::from_min_max(body.min, Pos2::new(body.left() + SIDEBAR_W, body.bottom()));
    let main = Rect::from_min_max(Pos2::new(sidebar.right(), body.top()), body.max);
    crate::materials::glass_tokens(&painter, theme, sidebar, 0.0, "glass-clear", true);
    painter.line_segment([sidebar.right_top(), sidebar.right_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));
    draw_sidebar(tasky, theme, ty, ui, sidebar, focus, today);

    if matches!(tasky.view, View::AiPlanner | View::AiMeeting) {
        draw_ai(tasky, ai, theme, ty, ui, main, focus, today);
        return;
    }

    let wide = main.width() >= 700.0;
    let selected = tasky.selected.clone().filter(|id| tasky.task(id).is_some());
    match (&selected, wide) {
        (Some(id), true) => {
            let detail = Rect::from_min_max(Pos2::new(main.right() - DETAIL_W, main.top()), main.max);
            let list = Rect::from_min_max(main.min, Pos2::new(detail.left(), main.bottom()));
            painter.line_segment([detail.left_top(), detail.left_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));
            draw_list(tasky, theme, ty, ui, list, focus, today);
            draw_detail(tasky, id, theme, ty, ui, detail, focus, today, false);
        }
        (Some(id), false) => draw_detail(tasky, id, theme, ty, ui, main, focus, today, true),
        (None, _) => draw_list(tasky, theme, ty, ui, main, focus, today),
    }
}

fn text_field(ui: &mut Ui, theme: &Theme, ty: &Type, rect: Rect, id: &str, buffer: &mut String, hint: &str) -> egui::Response {
    let painter = ui.painter().clone();
    let radius = theme.radii().component("input");
    painter.rect_filled(rect, radius, theme.colors.surface(1));
    painter.rect_stroke(rect, radius, Stroke::new(1.0, theme.colors.border_strong()));
    let response = widgets::put(ui, rect.shrink2(Vec2::new(10.0, 6.0)), |ui| {
        ui.add(
            egui::TextEdit::singleline(buffer)
                .id(egui::Id::new(id))
                .frame(false)
                .hint_text(egui::RichText::new(hint).color(theme.colors.text_disabled()))
                .font(ty.regular(ty.body))
                .desired_width(rect.width() - 20.0)
                .text_color(theme.colors.text_primary()),
        )
    });
    if response.has_focus() {
        painter.rect_stroke(rect.expand(1.0), radius, Stroke::new(2.0, theme.colors.accent()));
    }
    response
}

fn draw_sidebar(tasky: &mut Tasky, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus, today: NaiveDate) {
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    let mut y = area.top() + 18.0;
    painter.text(Pos2::new(area.left() + 18.0, y), Align2::LEFT_TOP, "Tasky", ty.semibold(ty.heading), theme.colors.text_primary());
    y += ty.heading + 16.0;

    let smart: [(View, &str); 5] = [
        (View::Inbox, "Inbox"),
        (View::Today, "Today"),
        (View::Upcoming, "Upcoming"),
        (View::Starred, "Starred"),
        (View::Completed, "Completed"),
    ];
    for (view, label) in smart {
        y = sidebar_row(tasky, theme, ty, ui, &ctx, area, y, focus, today, view, label.to_string());
    }
    // Local AI views sit right under the task views so they are one click away.
    for (view, label) in [(View::AiPlanner, "AI Planner"), (View::AiMeeting, "AI Meeting")] {
        y = sidebar_row(tasky, theme, ty, ui, &ctx, area, y, focus, today, view, label.to_string());
    }
    y += 10.0;
    painter.text(Pos2::new(area.left() + 18.0, y), Align2::LEFT_TOP, "Lists", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += ty.caption + 8.0;
    let lists = tasky.data.lists.clone();
    let room = area.bottom() - 96.0;
    for list in lists {
        if y + 34.0 > room {
            break;
        }
        y = sidebar_row(tasky, theme, ty, ui, &ctx, area, y, focus, today, View::List(list.id.clone()), list.name.clone());
    }
    if tasky.data.lists.is_empty() {
        painter.text(Pos2::new(area.left() + 18.0, y), Align2::LEFT_TOP, "No lists yet", ty.regular(ty.caption), theme.colors.text_disabled());
    }

    // New list.
    let field = Rect::from_min_size(Pos2::new(area.left() + 12.0, area.bottom() - 56.0), Vec2::new(area.width() - 24.0, 36.0));
    let mut draft = std::mem::take(&mut tasky.list_draft);
    let response = text_field(ui, theme, ty, field, "tasky-new-list", &mut draft, "New list");
    let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    tasky.list_draft = draft;
    if enter {
        if let Some(id) = tasky.add_list(&tasky.list_draft.clone()) {
            tasky.view = View::List(id);
            tasky.selected = None;
            tasky.list_draft.clear();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn sidebar_row(tasky: &mut Tasky, theme: &Theme, ty: &Type, ui: &mut Ui, ctx: &egui::Context, area: Rect, y: f32, focus: &mut Focus, today: NaiveDate, view: View, label: String) -> f32 {
    let painter = ui.painter().clone();
    let row = Rect::from_min_size(Pos2::new(area.left() + 8.0, y), Vec2::new(area.width() - 16.0, 34.0));
    let key = format!("tasky-view-{label}");
    let response = ui.interact(row, egui::Id::new(&key), Sense::click());
    let focused = focus.register(response.id, row);
    let active = tasky.view == view;
    let radius = theme.radii().component("control");
    if active {
        painter.rect_filled(row, radius, theme.colors.selection());
    } else if response.hovered() {
        painter.rect_filled(row, radius, theme.colors.surface(3));
    }
    let count = if view == View::Completed { 0 } else { tasky.count(&view, today) };
    let icon = match view {
        View::Inbox => Icon::Download,
        View::Today => Icon::Sun,
        View::Upcoming => Icon::Chevron,
        View::Starred => Icon::Check,
        View::Completed => Icon::Check,
        View::List(_) => Icon::Doc,
        View::AiPlanner => Icon::Aether,
        View::AiMeeting => Icon::Doc,
    };
    widgets::icon(&painter, Rect::from_center_size(Pos2::new(row.left() + 18.0, row.center().y), Vec2::splat(15.0)), icon, if active { theme.colors.accent() } else { theme.colors.text_secondary() });
    let text_right = row.right() - if count > 0 { 40.0 } else { 10.0 };
    painter.text(
        Pos2::new(row.left() + 36.0, row.center().y),
        Align2::LEFT_CENTER,
        widgets::ellipsis(&painter, &label, ty.regular(ty.body), (text_right - row.left() - 36.0).max(30.0)),
        ty.regular(ty.body),
        if active { theme.colors.text_primary() } else { theme.colors.text_secondary() },
    );
    if count > 0 {
        painter.text(Pos2::new(row.right() - 12.0, row.center().y), Align2::RIGHT_CENTER, count.to_string(), ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    if focused {
        widgets::focus_ring(&painter, theme, row);
    }
    if widgets::activated(ctx, &response, focused) {
        tasky.view = view;
        tasky.selected = None;
        tasky.scroll = 0.0;
    }
    y + 36.0
}

fn star(painter: &egui::Painter, center: Pos2, radius: f32, filled: bool, color: Color32) {
    let mut points = Vec::new();
    for i in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
        let r = if i % 2 == 0 { radius } else { radius * 0.45 };
        points.push(Pos2::new(center.x + r * angle.cos(), center.y + r * angle.sin()));
    }
    if filled {
        // A star is not convex: fill its centre and each point separately.
        painter.add(egui::Shape::convex_polygon(points.iter().skip(1).step_by(2).copied().collect(), color, Stroke::NONE));
        for i in 0..5 {
            let tip = points[i * 2];
            let a = points[(i * 2 + 9) % 10];
            let b = points[(i * 2 + 1) % 10];
            painter.add(egui::Shape::convex_polygon(vec![a, tip, b], color, Stroke::NONE));
        }
    } else {
        painter.add(egui::Shape::closed_line(points, Stroke::new(1.4, color)));
    }
}

fn checkbox(painter: &egui::Painter, theme: &Theme, center: Pos2, done: bool) {
    let rect = Rect::from_center_size(center, Vec2::splat(20.0));
    if done {
        painter.circle_filled(center, 10.0, theme.colors.accent());
        widgets::icon(painter, Rect::from_center_size(center, Vec2::splat(12.0)), Icon::Check, theme.colors.on_accent());
    } else {
        painter.circle_stroke(center, 9.5, Stroke::new(1.6, theme.colors.border_strong()));
    }
    let _ = rect;
}

fn priority_color(theme: &Theme, priority: u8) -> Color32 {
    match priority {
        3 => theme.colors.danger(),
        2 => theme.colors.warning(),
        1 => theme.colors.success(),
        _ => theme.colors.text_disabled(),
    }
}

fn priority_name(priority: u8) -> &'static str {
    match priority {
        1 => "Low",
        2 => "Medium",
        3 => "High",
        _ => "None",
    }
}

fn draw_list(tasky: &mut Tasky, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus, today: NaiveDate) {
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    let inner = area.shrink2(Vec2::new(24.0, 22.0));
    let view = tasky.view.clone();
    painter.text(Pos2::new(inner.left(), inner.top()), Align2::LEFT_TOP, tasky.view_title(&view), ty.semibold(ty.heading), theme.colors.text_primary());
    let ids = tasky.visible(&view, today);
    painter.text(
        Pos2::new(inner.left(), inner.top() + ty.heading + 6.0),
        Align2::LEFT_TOP,
        format!("{} task{}", ids.len(), if ids.len() == 1 { "" } else { "s" }),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Header actions.
    let mut right = inner.right();
    if let View::List(id) = &view {
        let rect = Rect::from_min_size(Pos2::new(right - 110.0, inner.top()), Vec2::new(110.0, 32.0));
        right = rect.left() - 8.0;
        let response = widgets::button_in(ui, theme, ty, focus, rect, "Delete list", ButtonKind::Secondary);
        if widgets::activated(&ctx, &response, focus.ring == Some(rect)) {
            let id = id.clone();
            tasky.remove_list(&id);
            return;
        }
    }
    if view == View::Completed && !ids.is_empty() {
        let rect = Rect::from_min_size(Pos2::new(right - 130.0, inner.top()), Vec2::new(130.0, 32.0));
        let response = widgets::button_in(ui, theme, ty, focus, rect, "Clear completed", ButtonKind::Secondary);
        if widgets::activated(&ctx, &response, focus.ring == Some(rect)) {
            tasky.clear_completed();
            return;
        }
    }

    let mut top = inner.top() + ty.heading + 34.0;
    if view != View::Completed {
        let add_w = 84.0;
        let field = Rect::from_min_size(Pos2::new(inner.left(), top), Vec2::new(inner.width() - add_w - 10.0, 40.0));
        let mut draft = std::mem::take(&mut tasky.draft);
        let response = text_field(ui, theme, ty, field, "tasky-add", &mut draft, "Add a task and press Enter");
        let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        tasky.draft = draft;
        let button = Rect::from_min_size(Pos2::new(field.right() + 10.0, top), Vec2::new(add_w, 40.0));
        let resp = widgets::button_in(ui, theme, ty, focus, button, "Add", ButtonKind::Primary);
        if enter || widgets::activated(&ctx, &resp, focus.ring == Some(button)) {
            let title = tasky.draft.clone();
            if let Some(id) = tasky.add(&title, today) {
                tasky.draft.clear();
                tasky.selected = Some(id);
                response.request_focus();
            }
        }
        top += 52.0;
    }
    if let Some(notice) = tasky.notice.clone() {
        painter.text(Pos2::new(inner.left(), top), Align2::LEFT_TOP, widgets::ellipsis(&painter, &notice, ty.regular(ty.caption), inner.width()), ty.regular(ty.caption), theme.colors.warning());
        top += 22.0;
    }

    let list = Rect::from_min_max(Pos2::new(inner.left(), top), inner.max);
    if ids.is_empty() {
        let (title, hint) = match view {
            View::Completed => ("Nothing completed yet", "Finished tasks appear here."),
            View::Today => ("Nothing due today", "Add a task here and it is dated today."),
            View::Upcoming => ("Nothing coming up", "Tasks with a later date appear here."),
            View::Starred => ("No starred tasks", "Star a task to keep it close."),
            _ => ("No tasks", "Type above and press Enter to add one."),
        };
        painter.text(list.center_top() + Vec2::new(0.0, 40.0), Align2::CENTER_TOP, title, ty.medium(ty.body), theme.colors.text_secondary());
        painter.text(list.center_top() + Vec2::new(0.0, 66.0), Align2::CENTER_TOP, hint, ty.regular(ty.caption), theme.colors.text_tertiary());
        return;
    }
    let visible = ((list.height()) / ROW_H).floor().max(1.0) as usize;
    let max_scroll = ids.len().saturating_sub(visible) as f32;
    if ui.rect_contains_pointer(list) {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        tasky.scroll = (tasky.scroll - wheel / ROW_H).clamp(0.0, max_scroll);
    }
    tasky.scroll = tasky.scroll.clamp(0.0, max_scroll);
    let first = tasky.scroll.floor() as usize;
    for (slot, id) in ids.iter().skip(first).take(visible).enumerate() {
        let Some(task) = tasky.task(id).cloned() else { continue };
        let row = Rect::from_min_size(Pos2::new(list.left(), list.top() + slot as f32 * ROW_H), Vec2::new(list.width(), ROW_H - 4.0));
        let response = ui.interact(row, egui::Id::new(("tasky-row", id.as_str())), Sense::click());
        let focused = focus.register(response.id, row);
        let selected = tasky.selected.as_deref() == Some(id.as_str());
        let radius = theme.radii().component("control");
        if selected {
            painter.rect_filled(row, radius, theme.colors.selection());
        } else if response.hovered() {
            painter.rect_filled(row, radius, theme.colors.surface(2));
        }
        // Row buttons first, so a click on one does not also select the row.
        let check_c = Pos2::new(row.left() + 20.0, row.center().y);
        let check_hit = Rect::from_center_size(check_c, Vec2::splat(32.0));
        let check_resp = ui.interact(check_hit, egui::Id::new(("tasky-check", id.as_str())), Sense::click());
        let star_c = Pos2::new(row.right() - 22.0, row.center().y);
        let star_hit = Rect::from_center_size(star_c, Vec2::splat(32.0));
        let star_resp = ui.interact(star_hit, egui::Id::new(("tasky-star", id.as_str())), Sense::click());

        checkbox(&painter, theme, check_c, task.done);
        let title_color = if task.done { theme.colors.text_tertiary() } else { theme.colors.text_primary() };
        let mut right_edge = star_hit.left() - 6.0;
        if let Some(due) = &task.due {
            let label = tasky::due_label(due, today);
            let overdue = !task.done && tasky::parse_day(due).is_some_and(|d| d < today);
            let width = painter.layout_no_wrap(label.clone(), ty.regular(ty.caption), Color32::WHITE).size().x;
            painter.text(Pos2::new(right_edge, row.center().y), Align2::RIGHT_CENTER, label, ty.regular(ty.caption), if overdue { theme.colors.danger() } else { theme.colors.text_secondary() });
            right_edge -= width + 12.0;
        }
        if task.priority > 0 && !task.done {
            painter.circle_filled(Pos2::new(right_edge - 4.0, row.center().y), 4.0, priority_color(theme, task.priority));
            right_edge -= 18.0;
        }
        let text_left = row.left() + 42.0;
        let max_w = (right_edge - text_left).max(40.0);
        let title = widgets::ellipsis(&painter, &task.title, ty.regular(ty.body), max_w);
        let mut sub_note = String::new();
        if !task.subtasks.is_empty() {
            let done = task.subtasks.iter().filter(|s| s.done).count();
            sub_note = format!("{done}/{} steps", task.subtasks.len());
        }
        if let Some(rule) = task.repeat {
            if !sub_note.is_empty() {
                sub_note.push_str("  ·  ");
            }
            sub_note.push_str(&rule.label());
        }
        let title_y = if sub_note.is_empty() { row.center().y } else { row.center().y - 7.0 };
        let galley_pos = Pos2::new(text_left, title_y);
        painter.text(galley_pos, Align2::LEFT_CENTER, &title, ty.regular(ty.body), title_color);
        if task.done {
            let w = painter.layout_no_wrap(title.clone(), ty.regular(ty.body), Color32::WHITE).size().x;
            painter.line_segment([Pos2::new(text_left, title_y), Pos2::new(text_left + w, title_y)], Stroke::new(1.0, theme.colors.text_tertiary()));
        }
        if !sub_note.is_empty() {
            painter.text(Pos2::new(text_left, row.center().y + 11.0), Align2::LEFT_CENTER, widgets::ellipsis(&painter, &sub_note, ty.regular(ty.caption), max_w), ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        star(&painter, star_c, 8.0, task.starred, if task.starred { theme.colors.warning() } else { theme.colors.text_tertiary() });
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        if check_resp.clicked() {
            tasky.toggle(id, today);
        } else if star_resp.clicked() {
            tasky.toggle_star(id);
        } else if widgets::activated(&ctx, &response, focused) {
            tasky.selected = Some(id.clone());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_detail(tasky: &mut Tasky, id: &str, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus, today: NaiveDate, full: bool) {
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    let Some(task) = tasky.task(id).cloned() else { return };
    if tasky.buf_for.as_deref() != Some(id) {
        tasky.title_buf = task.title.clone();
        tasky.notes_buf = task.notes.clone();
        tasky.buf_for = Some(id.to_string());
    }
    let inner = area.shrink2(Vec2::new(20.0, 18.0));
    let mut y = inner.top();

    // Header: back/close and delete.
    let close = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(if full { 90.0 } else { 80.0 }, 30.0));
    let response = widgets::button_in(ui, theme, ty, focus, close, if full { "Back" } else { "Close" }, ButtonKind::Secondary);
    if widgets::activated(&ctx, &response, focus.ring == Some(close)) {
        tasky.selected = None;
        return;
    }
    let delete = Rect::from_min_size(Pos2::new(inner.right() - 80.0, y), Vec2::new(80.0, 30.0));
    let response = widgets::button_in(ui, theme, ty, focus, delete, "Delete", ButtonKind::Secondary);
    if widgets::activated(&ctx, &response, focus.ring == Some(delete)) {
        tasky.remove(id);
        return;
    }
    y += 44.0;

    // Title.
    let field = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), 38.0));
    let mut title = std::mem::take(&mut tasky.title_buf);
    let response = text_field(ui, theme, ty, field, "tasky-title", &mut title, "Title");
    if response.changed() {
        tasky.set_title(id, &title);
    }
    tasky.title_buf = title;
    y += 50.0;

    // Due day.
    painter.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, "Due", ty.medium(ty.caption), theme.colors.text_tertiary());
    let due_text = task.due.as_deref().map(|d| tasky::due_label(d, today)).unwrap_or_else(|| "No date".to_string());
    painter.text(Pos2::new(inner.right(), y), Align2::RIGHT_TOP, due_text, ty.regular(ty.caption), theme.colors.text_secondary());
    y += 22.0;
    let options: [(&str, Option<NaiveDate>); 4] = [("Today", Some(today)), ("Tomorrow", Some(today + Duration::days(1))), ("Next week", Some(today + Duration::days(7))), ("None", None)];
    let gap = 6.0;
    let w = (inner.width() - gap * 3.0) / 4.0;
    for (i, (label, day)) in options.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(inner.left() + i as f32 * (w + gap), y), Vec2::new(w, 30.0));
        let on = match day {
            Some(d) => task.due.as_deref() == Some(tasky::day_text(*d).as_str()),
            None => task.due.is_none(),
        };
        let response = widgets::button_in(ui, theme, ty, focus, rect, label, if on { ButtonKind::Primary } else { ButtonKind::Secondary });
        if widgets::activated(&ctx, &response, focus.ring == Some(rect)) {
            tasky.set_due(id, *day);
        }
    }
    y += 44.0;

    // Priority and repeat.
    let half = (inner.width() - gap) / 2.0;
    let prio = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(half, 32.0));
    let response = widgets::button_in(ui, theme, ty, focus, prio, &format!("Priority: {}", priority_name(task.priority)), ButtonKind::Secondary);
    painter.circle_filled(Pos2::new(prio.left() + 12.0, prio.center().y), 4.0, priority_color(theme, task.priority));
    if widgets::activated(&ctx, &response, focus.ring == Some(prio)) {
        tasky.cycle_priority(id);
    }
    let rep = Rect::from_min_size(Pos2::new(prio.right() + gap, y), Vec2::new(half, 32.0));
    let rep_label = task.repeat.map(|r| r.label()).unwrap_or_else(|| "No repeat".to_string());
    let response = widgets::button_in(ui, theme, ty, focus, rep, &widgets::ellipsis(&painter, &rep_label, ty.medium(ty.meta), half - 16.0), ButtonKind::Secondary);
    if widgets::activated(&ctx, &response, focus.ring == Some(rep)) {
        let next = match task.repeat {
            None => Some(Repeat { every: 1, unit: Unit::Day }),
            Some(Repeat { unit: Unit::Day, .. }) => Some(Repeat { every: 1, unit: Unit::Week }),
            Some(Repeat { unit: Unit::Week, .. }) => Some(Repeat { every: 1, unit: Unit::Month }),
            Some(Repeat { unit: Unit::Month, .. }) => None,
        };
        tasky.set_repeat(id, next);
    }
    y += 46.0;

    // Notes.
    painter.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, "Notes", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 22.0;
    let notes_h = 74.0;
    let notes = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), notes_h));
    let radius = theme.radii().component("input");
    painter.rect_filled(notes, radius, theme.colors.surface(1));
    painter.rect_stroke(notes, radius, Stroke::new(1.0, theme.colors.border_strong()));
    let mut buffer = std::mem::take(&mut tasky.notes_buf);
    let response = widgets::put(ui, notes.shrink2(Vec2::new(10.0, 6.0)), |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut buffer)
                .id(egui::Id::new("tasky-notes"))
                .frame(false)
                .hint_text(egui::RichText::new("Add notes").color(theme.colors.text_disabled()))
                .font(ty.regular(ty.body))
                .desired_width(notes.width() - 20.0)
                .desired_rows(3)
                .text_color(theme.colors.text_primary()),
        )
    });
    if response.changed() {
        tasky.set_notes(id, &buffer);
    }
    tasky.notes_buf = buffer;
    y += notes_h + 16.0;

    // Steps.
    painter.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, "Steps", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 22.0;
    let mut toggled = None;
    let mut removed = None;
    for sub in &task.subtasks {
        if y + 30.0 > inner.bottom() - 46.0 {
            break;
        }
        let row = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), 30.0));
        let check_c = Pos2::new(row.left() + 12.0, row.center().y);
        let hit = Rect::from_min_max(row.min, Pos2::new(row.right() - 30.0, row.bottom()));
        let response = ui.interact(hit, egui::Id::new(("tasky-sub", sub.id.as_str())), Sense::click());
        if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        checkbox(&painter, theme, check_c, sub.done);
        let color = if sub.done { theme.colors.text_tertiary() } else { theme.colors.text_primary() };
        painter.text(Pos2::new(row.left() + 30.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&painter, &sub.title, ty.regular(ty.body), row.width() - 70.0), ty.regular(ty.body), color);
        let x_rect = Rect::from_center_size(Pos2::new(row.right() - 12.0, row.center().y), Vec2::splat(24.0));
        let x_resp = ui.interact(x_rect, egui::Id::new(("tasky-sub-x", sub.id.as_str())), Sense::click());
        widgets::icon(&painter, Rect::from_center_size(x_rect.center(), Vec2::splat(11.0)), Icon::Close, if x_resp.hovered() { theme.colors.text_primary() } else { theme.colors.text_tertiary() });
        if x_resp.clicked() {
            removed = Some(sub.id.clone());
        } else if response.clicked() {
            toggled = Some(sub.id.clone());
        }
        y += 32.0;
    }
    if let Some(sub) = toggled {
        tasky.toggle_subtask(id, &sub);
    }
    if let Some(sub) = removed {
        tasky.remove_subtask(id, &sub);
    }
    let field = Rect::from_min_size(Pos2::new(inner.left(), inner.bottom() - 38.0), Vec2::new(inner.width(), 36.0));
    let mut draft = std::mem::take(&mut tasky.subtask_draft);
    let response = text_field(ui, theme, ty, field, "tasky-step", &mut draft, "Add a step and press Enter");
    let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    tasky.subtask_draft = draft;
    if enter && !tasky.subtask_draft.trim().is_empty() {
        let text = tasky.subtask_draft.clone();
        tasky.add_subtask(id, &text);
        tasky.subtask_draft.clear();
        response.request_focus();
    }
}

/// The AI Planner and AI Meeting Summary views. Both call the local model
/// through `ai_client`; the answer shown is the model's own text, and an error
/// explains how to start the server. Action items become real tasks.
#[allow(clippy::too_many_arguments)]
fn draw_ai(tasky: &mut Tasky, ai: &mut AiState, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus, today: NaiveDate) {
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    let inner = area.shrink2(Vec2::new(24.0, 22.0));
    if inner.width() < 200.0 || inner.height() < 200.0 {
        return;
    }
    // Collect finished jobs first, so the view changes state in one place.
    if let Some(job) = ai.planner_job.as_mut() {
        match job.try_take() {
            None => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            Some(Ok(text)) => {
                ai.planner_result = Some(text);
                ai.planner_error = None;
                ai.planner_job = None;
            }
            Some(Err(message)) => {
                ai.planner_error = Some(message);
                ai.planner_job = None;
            }
        }
    }
    if let Some(job) = ai.meeting_job.as_mut() {
        match job.try_take() {
            None => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
            Some(Ok(text)) => {
                ai.meeting_result = Some(text);
                ai.meeting_error = None;
                ai.meeting_job = None;
            }
            Some(Err(message)) => {
                ai.meeting_error = Some(message);
                ai.meeting_job = None;
            }
        }
    }
    let planner = tasky.view == View::AiPlanner;
    painter.text(Pos2::new(inner.left(), inner.top()), Align2::LEFT_TOP, tasky.view_title(&tasky.view), ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(inner.left(), inner.top() + 30.0), Align2::LEFT_TOP, "Runs on the local model started with `aether-ai serve`. Nothing leaves this computer.", ty.regular(ty.caption), theme.colors.text_tertiary());
    let mut y = inner.top() + 58.0;
    if planner {
        let open = tasky.data.tasks.iter().filter(|t| !t.done).count();
        painter.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, format!("{open} open task{plural} ready to plan.", plural = if open == 1 { "" } else { "s" }), ty.regular(ty.meta), theme.colors.text_secondary());
        y += 26.0;
        let running = ai.planner_job.is_some();
        let button = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(190.0, 36.0));
        let label = if running { "Planning..." } else { "Build a plan for today" };
        let resp = widgets::button_in(ui, theme, ty, focus, button, label, ButtonKind::Primary);
        if !running && open > 0 && widgets::activated(&ctx, &resp, focus.ring == Some(button)) {
            let prompt = tasky::planner_prompt(tasky, today);
            ai.planner_result = None;
            ai.planner_error = None;
            ai.planner_job = Some(Job::spawn("AI Planner", tasky::planner_system(), prompt, 420));
        }
        if !running && open == 0 {
            painter.text(Pos2::new(button.right() + 12.0, button.center().y), Align2::LEFT_CENTER, "Add a task first.", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 48.0;
        if running {
            let secs = ai.planner_job.as_ref().map(|job| job.elapsed_secs()).unwrap_or(0);
            painter.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, format!("The local model is reading your tasks... {secs}s"), ty.regular(ty.meta), theme.colors.text_secondary());
        } else if let Some(error) = &ai.planner_error {
            draw_ai_block(&painter, theme, ty, ui, Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), inner.bottom() - y)), error, true, "tasky-planner-error");
        } else if let Some(text) = &ai.planner_result {
            draw_ai_block(&painter, theme, ty, ui, Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), inner.bottom() - y)), text, false, "tasky-planner-result");
        } else {
            for (index, line) in widgets::wrap_lines(&painter, "The planner reads your open tasks, their due days and priorities, and asks the model for an ordered plan with time blocks and what to defer.", ty.regular(ty.meta), inner.width() - 20.0).into_iter().take(4).enumerate() {
                painter.text(Pos2::new(inner.left(), y + index as f32 * 20.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_tertiary());
            }
        }
    } else {
        // Notes box: paste or type a transcript, then ask for the summary.
        let field = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), 128.0));
        let input = field.shrink2(Vec2::new(10.0, 8.0));
        painter.rect_filled(field, theme.radii().component("input"), theme.colors.surface(1));
        painter.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_strong()));
        let resp = ui.put(
            input,
            egui::TextEdit::multiline(&mut ai.meeting)
                .id(egui::Id::new("tasky-ai-meeting"))
                .hint_text("Paste meeting notes or a transcript here")
                .font(ty.regular(ty.meta))
                .frame(false)
                .desired_width(input.width())
                .desired_rows(5)
                .text_color(theme.colors.text_primary()),
        );
        if resp.has_focus() {
            widgets::focus_ring(&painter, theme, field);
        }
        y = field.bottom() + 10.0;
        let running = ai.meeting_job.is_some();
        let button = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(176.0, 36.0));
        let label = if running { "Summarising..." } else { "Summarise meeting" };
        let resp = widgets::button_in(ui, theme, ty, focus, button, label, ButtonKind::Primary);
        if !running && !ai.meeting.trim().is_empty() && widgets::activated(&ctx, &resp, focus.ring == Some(button)) {
            let prompt = tasky::meeting_prompt(&ai.meeting);
            ai.meeting_result = None;
            ai.meeting_error = None;
            ai.added = None;
            ai.meeting_job = Some(Job::spawn("AI Meeting Summary", tasky::meeting_system(), prompt, 512));
        }
        y += 46.0;
        let items = ai.meeting_result.as_deref().map(tasky::parse_action_items).unwrap_or_default();
        if !items.is_empty() && !running {
            let add_button = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(240.0, 32.0));
            let label = format!("Add {} action item{} to Tasky", items.len(), if items.len() == 1 { "" } else { "s" });
            let resp = widgets::button_in(ui, theme, ty, focus, add_button, &label, ButtonKind::Secondary);
            if widgets::activated(&ctx, &resp, focus.ring == Some(add_button)) {
                let mut added = 0usize;
                for item in &items {
                    if tasky.add(item, today).is_some() {
                        added += 1;
                    }
                }
                ai.added = Some(added);
            }
            y += 40.0;
        }
        if let Some(added) = ai.added {
            painter.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, format!("Added {added} task{plural} to the Inbox. Open Inbox to see them.", plural = if added == 1 { "" } else { "s" }), ty.regular(ty.meta), theme.colors.success());
            y += 24.0;
        }
        if running {
            let secs = ai.meeting_job.as_ref().map(|job| job.elapsed_secs()).unwrap_or(0);
            painter.text(Pos2::new(inner.left(), y), Align2::LEFT_TOP, format!("The local model is reading the notes... {secs}s"), ty.regular(ty.meta), theme.colors.text_secondary());
        } else if let Some(error) = &ai.meeting_error {
            draw_ai_block(&painter, theme, ty, ui, Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), inner.bottom() - y)), error, true, "tasky-meeting-error");
        } else if let Some(text) = &ai.meeting_result {
            draw_ai_block(&painter, theme, ty, ui, Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), inner.bottom() - y)), text, false, "tasky-meeting-result");
        } else {
            let hint = format!("Paste notes above and press Summarise meeting. You get a summary, the decisions, the action items and the follow-ups. The action items can be added to Tasky in one click. Server: {}", ai_client::endpoint());
            for (index, line) in widgets::wrap_lines(&painter, &hint, ty.regular(ty.meta), inner.width() - 20.0).into_iter().take(4).enumerate() {
                painter.text(Pos2::new(inner.left(), y + index as f32 * 20.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_tertiary());
            }
        }
    }
}

/// A scrollable model answer or error card. Text wraps inside the card and the
/// card never paints outside the area the view gave it.
#[allow(clippy::too_many_arguments)]
fn draw_ai_block(painter: &egui::Painter, theme: &Theme, ty: &Type, ui: &mut Ui, rect: Rect, text: &str, is_error: bool, salt: &str) {
    if rect.height() < 44.0 || rect.width() < 80.0 {
        return;
    }
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, if is_error { theme.colors.danger() } else { theme.colors.border_subtle() }));
    let inner = rect.shrink(12.0);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    child.set_clip_rect(inner);
    egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(&mut child, |ui| {
        ui.label(egui::RichText::new(text).font(ty.regular(ty.body)).color(if is_error { theme.colors.danger() } else { theme.colors.text_primary() }));
    });
}

