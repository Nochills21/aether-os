//! The Calendar window: a month grid on the left, the chosen day and the event
//! editor on the right. Events are stored by `crate::calendar::Calendar`, the
//! same store the desktop widget and the clock panel read, so every view shows
//! the same data the moment it changes.

use crate::calendar::{self, Calendar, Event};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus, Icon};
use chrono::{Datelike, Duration, Local, NaiveDate};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

const REMINDERS: [u32; 6] = [0, 5, 15, 30, 60, 120];

fn first_of_month(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

fn shift_month(month: NaiveDate, delta: i32) -> NaiveDate {
    let total = month.year() * 12 + month.month0() as i32 + delta;
    let year = total.div_euclid(12);
    let mon = total.rem_euclid(12) as u32 + 1;
    NaiveDate::from_ymd_opt(year, mon, 1).unwrap_or(month)
}

fn reminder_label(minutes: u32) -> String {
    match minutes {
        0 => "No reminder".to_string(),
        m if m < 60 => format!("{m} min before"),
        m if m % 60 == 0 => format!("{} h before", m / 60),
        m => format!("{} h {} min before", m / 60, m % 60),
    }
}

fn date_text(day: NaiveDate) -> String {
    day.format("%Y-%m-%d").to_string()
}

fn long_date(day: NaiveDate) -> String {
    day.format("%A, %-d %B").to_string()
}

pub struct View {
    pub today: NaiveDate,
    pub selected: NaiveDate,
    pub month: NaiveDate,
    /// `Some(id)` edits that event, `Some(0)` starts a new one, `None` shows
    /// the upcoming list.
    pub editing: Option<u64>,
    pub form_title: String,
    pub form_date: String,
    pub form_time: String,
    pub form_end: String,
    pub form_location: String,
    pub form_notes: String,
    pub form_remind: u32,
    pub form_error: Option<String>,
    pub confirm_delete: Option<u64>,
    pub status: Option<String>,
}

impl Default for View {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            today,
            selected: today,
            month: first_of_month(today),
            editing: None,
            form_title: String::new(),
            form_date: String::new(),
            form_time: String::new(),
            form_end: String::new(),
            form_location: String::new(),
            form_notes: String::new(),
            form_remind: 0,
            form_error: None,
            confirm_delete: None,
            status: None,
        }
    }
}

impl View {
    fn select_day(&mut self, day: NaiveDate) {
        self.selected = day;
        self.month = first_of_month(day);
        self.editing = None;
        self.confirm_delete = None;
        self.form_error = None;
        self.status = None;
    }

    fn start_new(&mut self, day: NaiveDate) {
        self.selected = day;
        self.editing = Some(0);
        self.form_title.clear();
        self.form_date = date_text(day);
        self.form_time.clear();
        self.form_end.clear();
        self.form_location.clear();
        self.form_notes.clear();
        self.form_remind = 0;
        self.form_error = None;
        self.confirm_delete = None;
        self.status = None;
    }

    fn edit_event(&mut self, event: &Event) {
        self.editing = Some(event.id);
        self.form_title = event.title.clone();
        self.form_date = event.date.clone();
        if let Some(day) = calendar::parse_date(&event.date) {
            self.selected = day;
            self.month = first_of_month(day);
        }
        self.form_time = event.time.clone();
        self.form_end = event.end_time.clone();
        self.form_location = event.location.clone();
        self.form_notes = event.notes.clone();
        self.form_remind = event.remind_min_before;
        self.form_error = None;
        self.confirm_delete = None;
        self.status = None;
    }
}

pub fn draw(calendar: &mut Calendar, view: &mut View, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let now = Local::now().date_naive();
    if now != view.today {
        // A new day while the window is open: today's ring moves with it.
        if view.selected == view.today {
            view.selected = now;
            view.month = first_of_month(now);
        }
        view.today = now;
    }
    if body.width() < 420.0 || body.height() < 300.0 {
        painter.text(body.center(), Align2::CENTER_CENTER, "The Calendar window is too small. Make it larger.", ty.regular(ty.body), theme.colors.text_secondary());
        return;
    }
    let pad = 18.0;
    let side_w = if body.width() >= 860.0 { 360.0 } else if body.width() >= 680.0 { 310.0 } else { 0.0 };
    let grid = if side_w > 0.0 {
        Rect::from_min_max(Pos2::new(body.left() + pad, body.top() + pad), Pos2::new(body.right() - side_w - pad, body.bottom() - pad))
    } else {
        Rect::from_min_max(Pos2::new(body.left() + pad, body.top() + pad), Pos2::new(body.right() - pad, body.top() + 170.0))
    };
    let side = if side_w > 0.0 {
        let rect = Rect::from_min_max(Pos2::new(body.right() - side_w, body.top()), Pos2::new(body.right(), body.bottom()));
        painter.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));
        painter.rect_filled(rect, 0.0, theme.colors.surface(1));
        Rect::from_min_max(Pos2::new(rect.left() + 16.0, rect.top() + pad), Pos2::new(rect.right() - 16.0, rect.bottom() - pad))
    } else {
        Rect::from_min_max(Pos2::new(body.left() + pad, grid.bottom() + 12.0), Pos2::new(body.right() - pad, body.bottom() - 12.0))
    };

    month_grid(calendar, view, theme, ty, ui, focus, grid, side_w == 0.0);
    side_panel(calendar, view, theme, ty, ui, focus, side, side_w == 0.0);
}

#[allow(clippy::too_many_arguments)]
fn month_grid(calendar: &Calendar, view: &mut View, theme: &Theme, ty: &Type, ui: &mut Ui, focus: &mut Focus, area: Rect, compact: bool) {
    let painter = ui.painter().clone();
    let ctx = ui.ctx().clone();
    // Toolbar: month name, previous / today / next.
    let title = view.month.format("%B %Y").to_string();
    painter.text(Pos2::new(area.left(), area.top() + 2.0), Align2::LEFT_TOP, &title, ty.semibold(ty.heading), theme.colors.text_primary());
    let nav_y = area.top() + 2.0;
    let next_rect = Rect::from_min_size(Pos2::new(area.right() - 36.0, nav_y), Vec2::new(36.0, 30.0));
    let prev_rect = Rect::from_min_size(Pos2::new(next_rect.left() - 40.0, nav_y), Vec2::new(36.0, 30.0));
    let today_rect = Rect::from_min_size(Pos2::new(prev_rect.left() - 72.0, nav_y), Vec2::new(64.0, 30.0));
    let mut shift = 0i32;
    let prev = ui.interact(prev_rect, egui::Id::new("calendar-prev"), Sense::click());
    let next = ui.interact(next_rect, egui::Id::new("calendar-next"), Sense::click());
    let today_btn = ui.interact(today_rect, egui::Id::new("calendar-today"), Sense::click());
    let prev_f = focus.register(prev.id, prev_rect);
    let next_f = focus.register(next.id, next_rect);
    let today_f = focus.register(today_btn.id, today_rect);
    focus.describe(&prev, prev_rect, crate::a11y_tree::Role::Button, "Previous month", None, Some("calendar.prev"), Default::default());
    focus.describe(&next, next_rect, crate::a11y_tree::Role::Button, "Next month", None, Some("calendar.next"), Default::default());
    focus.describe(&today_btn, today_rect, crate::a11y_tree::Role::Button, "Go to today", None, Some("calendar.today"), Default::default());
    for (rect, hovered, focused, glyph) in [
        (prev_rect, prev.hovered(), prev_f, Icon::ChevronLeft),
        (next_rect, next.hovered(), next_f, Icon::Chevron),
    ] {
        if hovered {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(3));
        }
        if focused {
            widgets::focus_ring(&painter, theme, rect);
        }
        widgets::icon(&painter, Rect::from_center_size(rect.center(), Vec2::splat(14.0)), glyph, theme.colors.text_secondary());
    }
    if today_btn.hovered() {
        painter.rect_filled(today_rect, theme.radii().component("control"), theme.colors.surface(3));
    }
    if today_f {
        widgets::focus_ring(&painter, theme, today_rect);
    }
    painter.text(today_rect.center(), Align2::CENTER_CENTER, "Today", ty.medium(ty.meta), if view.month == first_of_month(view.today) { theme.colors.text_tertiary() } else { theme.colors.accent() });
    if widgets::activated(&ctx, &prev, prev_f) {
        shift -= 1;
    }
    if widgets::activated(&ctx, &next, next_f) {
        shift += 1;
    }
    if widgets::activated(&ctx, &today_btn, today_f) {
        view.month = first_of_month(view.today);
        view.selected = view.today;
    }
    if shift != 0 {
        view.month = shift_month(view.month, shift);
        // Keep the selection inside the month being shown.
        let day = view.selected.day().min(days_in_month(view.month));
        view.month = view.month.with_day(day).unwrap_or(view.month);
        view.selected = view.month;
    }

    // Weekday header.
    let top = area.top() + 48.0;
    let cols = 7.0;
    let cell_w = area.width() / cols;
    let head_h = 24.0;
    for (i, name) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
        painter.text(Pos2::new(area.left() + (i as f32 + 0.5) * cell_w, top), Align2::CENTER_TOP, *name, ty.medium(ty.caption), theme.colors.text_tertiary());
    }
    let rows = if compact { 3.0 } else { 6.0 };
    let grid_top = top + head_h;
    let cell_h = ((area.bottom() - grid_top) / rows).max(28.0);
    let first = view.month;
    let offset = first.weekday().num_days_from_monday() as i64;
    let days = days_in_month(first) as i64;
    let mut clicked: Option<NaiveDate> = None;
    for slot in 0..(rows as i64 * 7) {
        let day_num = slot - offset + 1;
        if day_num < 1 || day_num > days {
            continue;
        }
        let Some(day) = first.with_day(day_num as u32) else { continue };
        let col = (slot % 7) as f32;
        let row = (slot / 7) as f32;
        let cell = Rect::from_min_size(
            Pos2::new(area.left() + col * cell_w + 2.0, grid_top + row * cell_h + 2.0),
            Vec2::new(cell_w - 4.0, cell_h - 4.0),
        );
        let resp = ui.interact(cell, egui::Id::new(("calendar-cell", day_num)), Sense::click());
        let focused = focus.register(resp.id, cell);
        let date = date_text(day);
        let selected = day == view.selected;
        let is_today = day == view.today;
        if selected {
            painter.rect_filled(cell, theme.radii().component("control"), theme.colors.accent_muted());
            painter.rect_stroke(cell, theme.radii().component("control"), Stroke::new(1.0, theme.colors.accent()));
        } else if resp.hovered() {
            painter.rect_filled(cell, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, cell);
        }
        let head = Pos2::new(cell.left() + 9.0, cell.top() + 6.0);
        if is_today {
            painter.circle_filled(head + Vec2::new(9.0, 7.0), 11.0, theme.colors.accent());
            painter.text(head + Vec2::new(9.0, 7.0), Align2::CENTER_CENTER, day_num.to_string(), ty.medium(ty.meta), theme.colors.on_accent());
        } else {
            painter.text(head, Align2::LEFT_TOP, day_num.to_string(), ty.medium(ty.meta), if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() });
        }
        // Event chips: up to two titles, then a count.
        let events = calendar.for_day(&date);
        let chip_top = cell.top() + 28.0;
        let chip_h = 17.0;
        let max_chips = (((cell.bottom() - chip_top - 2.0) / (chip_h + 3.0)).floor() as usize).min(2);
        if calendar.has_events(&date) && max_chips == 0 {
            painter.circle_filled(Pos2::new(cell.right() - 10.0, cell.top() + 13.0), 3.0, theme.colors.accent());
        }
        for (n, event) in events.iter().take(max_chips).enumerate() {
            let chip = Rect::from_min_size(Pos2::new(cell.left() + 4.0, chip_top + n as f32 * (chip_h + 3.0)), Vec2::new(cell.width() - 8.0, chip_h));
            painter.rect_filled(chip, 4.0, if selected { theme.colors.surface(1) } else { theme.colors.accent_muted() });
            let label = if event.time.is_empty() { event.title.clone() } else { format!("{} {}", event.time, event.title) };
            let clipped = widgets::ellipsis(&painter, &label, ty.regular(ty.caption), chip.width() - 10.0);
            painter.text(Pos2::new(chip.left() + 5.0, chip.center().y), Align2::LEFT_CENTER, clipped, ty.regular(ty.caption), theme.colors.text_primary());
        }
        if events.len() > max_chips && max_chips > 0 {
            let more = format!("+{} more", events.len() - max_chips);
            painter.text(Pos2::new(cell.left() + 9.0, cell.bottom() - 4.0), Align2::LEFT_BOTTOM, more, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        if resp.clicked() {
            clicked = Some(day);
        }
    }
    if let Some(day) = clicked {
        view.select_day(day);
    }
}

fn days_in_month(month: NaiveDate) -> u32 {
    let next = shift_month(month, 1);
    (next - Duration::days(1)).day()
}

#[allow(clippy::too_many_arguments)]
fn side_panel(calendar: &mut Calendar, view: &mut View, theme: &Theme, ty: &Type, ui: &mut Ui, focus: &mut Focus, area: Rect, compact: bool) {
    let painter = ui.painter().clone();
    let ctx = ui.ctx().clone();
    let mut y = area.top();
    painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, long_date(view.selected), ty.semibold(ty.body), theme.colors.text_primary());
    y += 26.0;
    let new_rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(128.0, 32.0));
    let new_btn = widgets::button_in(ui, theme, ty, focus, new_rect, "+ New event", ButtonKind::Secondary);
    if widgets::activated(&ctx, &new_btn, focus.ring == Some(new_rect)) {
        view.start_new(view.selected);
    }
    y += 42.0;

    // Events on the chosen day.
    let events = calendar.for_day(&date_text(view.selected));
    if events.is_empty() {
        painter.text(Pos2::new(area.left(), y + 4.0), Align2::LEFT_TOP, "No events on this day.", ty.regular(ty.meta), theme.colors.text_tertiary());
        y += 26.0;
    } else {
        let rows = if view.editing.is_some() { 2 } else { 4 };
        for event in events.iter().take(rows) {
            let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 38.0));
            if view.editing == Some(event.id) {
                painter.rect_filled(row, theme.radii().component("control"), theme.colors.accent_muted());
            }
            let hit = ui.interact(row, egui::Id::new(("calendar-event", event.id)), Sense::click());
            let focused = focus.register(hit.id, row);
            if hit.hovered() && view.editing != Some(event.id) {
                painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
            }
            if focused {
                widgets::focus_ring(&painter, theme, row);
            }
            painter.rect_filled(Rect::from_min_size(Pos2::new(row.left() + 2.0, row.top() + 8.0), Vec2::new(3.0, 22.0)), 2.0, theme.colors.accent());
            painter.text(Pos2::new(row.left() + 12.0, row.center().y), Align2::LEFT_CENTER, event.when_label(), ty.regular(ty.caption), theme.colors.text_tertiary());
            let title = widgets::ellipsis(&painter, &event.title, ty.medium(ty.meta), row.width() - 86.0);
            painter.text(Pos2::new(row.left() + 80.0, row.center().y), Align2::LEFT_CENTER, title, ty.medium(ty.meta), theme.colors.text_primary());
            if widgets::activated(&ctx, &hit, focused) {
                view.edit_event(event);
            }
            y += 40.0;
        }
        if events.len() > rows {
            painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, format!("+{} more events this day", events.len() - rows), ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 18.0;
        }
    }
    y += 8.0;
    painter.line_segment([Pos2::new(area.left(), y), Pos2::new(area.right(), y)], Stroke::new(1.0, theme.colors.border_subtle()));
    y += 12.0;

    if view.editing.is_some() {
        y = event_form(calendar, view, theme, ty, ui, focus, Rect::from_min_max(Pos2::new(area.left(), y), area.max), compact);
    } else {
        // Upcoming events across days, soonest first.
        painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "Coming up", ty.medium(ty.meta), theme.colors.text_tertiary());
        y += 22.0;
        let upcoming = calendar.upcoming(&date_text(view.today), 5);
        if upcoming.is_empty() {
            painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "Nothing planned yet. Select a day and choose New event.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        for event in upcoming {
            if y + 22.0 > area.bottom() - 20.0 {
                break;
            }
            let date = calendar::parse_date(&event.date).map(|d| d.format("%a %-d %b").to_string()).unwrap_or_else(|| event.date.clone());
            painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, date, ty.regular(ty.caption), theme.colors.accent());
            let label = widgets::ellipsis(&painter, &event.title, ty.regular(ty.meta), area.width() - 84.0);
            painter.text(Pos2::new(area.left() + 84.0, y), Align2::LEFT_TOP, label, ty.regular(ty.meta), theme.colors.text_secondary());
            y += 22.0;
        }
    }
    if let Some(note) = &calendar.notice {
        painter.text(Pos2::new(area.left(), area.bottom() - 16.0), Align2::LEFT_BOTTOM, widgets::ellipsis(&painter, note, ty.regular(ty.caption), area.width()), ty.regular(ty.caption), theme.colors.danger());
    } else if let Some(status) = &view.status {
        painter.text(Pos2::new(area.left(), area.bottom() - 16.0), Align2::LEFT_BOTTOM, status, ty.regular(ty.caption), theme.colors.success());
    }
}

fn field(ui: &mut Ui, theme: &Theme, ty: &Type, rect: Rect, id: &str, label: &str, buffer: &mut String, hint: &str) {
    let painter = ui.painter().clone();
    painter.text(Pos2::new(rect.left(), rect.top()), Align2::LEFT_TOP, label, ty.regular(ty.caption), theme.colors.text_tertiary());
    let input = Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 16.0), Vec2::new(rect.width(), 32.0));
    let radius = theme.radii().component("input");
    painter.rect_filled(input, radius, theme.colors.surface(0));
    painter.rect_stroke(input, radius, Stroke::new(1.0, theme.colors.border_strong()));
    let inner = Rect::from_min_max(Pos2::new(input.left() + 10.0, input.top() + 6.0), Pos2::new(input.right() - 8.0, input.bottom() - 6.0));
    let response = ui.put(
        inner,
        egui::TextEdit::singleline(buffer)
            .id(egui::Id::new(("calendar-field", id)))
            .frame(false)
            .hint_text(egui::RichText::new(hint).color(theme.colors.text_tertiary()))
            .font(ty.regular(ty.meta))
            .desired_width(inner.width())
            .text_color(theme.colors.text_primary()),
    );
    if response.has_focus() {
        painter.rect_stroke(input.expand(1.0), radius, Stroke::new(2.0, theme.colors.focus_ring()));
    }
}

#[allow(clippy::too_many_arguments)]
fn event_form(calendar: &mut Calendar, view: &mut View, theme: &Theme, ty: &Type, ui: &mut Ui, focus: &mut Focus, area: Rect, compact: bool) -> f32 {
    let painter = ui.painter().clone();
    let ctx = ui.ctx().clone();
    let id = view.editing.unwrap_or(0);
    let is_new = id == 0;
    let mut y = area.top();
    let width = area.width();
    if compact {
        // One compact row per field is not enough vertical room; show the
        // title and date only and let the rest scroll in the full-size window.
        painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "Make the window wider to edit every field.", ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 18.0;
    }
    painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, if is_new { "New event" } else { "Edit event" }, ty.medium(ty.body), theme.colors.text_primary());
    y += 24.0;
    field(ui, theme, ty, Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(width, 48.0)), "title", "Title", &mut view.form_title, "What is happening?");
    y += 52.0;
    let half = (width - 10.0) / 2.0;
    field(ui, theme, ty, Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(half, 48.0)), "date", "Date", &mut view.form_date, "YYYY-MM-DD");
    field(ui, theme, ty, Rect::from_min_size(Pos2::new(area.left() + half + 10.0, y), Vec2::new(half, 48.0)), "start", "Starts", &mut view.form_time, "HH:MM");
    y += 52.0;
    field(ui, theme, ty, Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(half, 48.0)), "end", "Ends", &mut view.form_end, "HH:MM (optional)");
    field(ui, theme, ty, Rect::from_min_size(Pos2::new(area.left() + half + 10.0, y), Vec2::new(half, 48.0)), "location", "Location", &mut view.form_location, "Optional");
    y += 52.0;
    if area.bottom() - y >= 150.0 {
        field(ui, theme, ty, Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(width, 48.0)), "notes", "Notes", &mut view.form_notes, "Optional details");
        y += 52.0;
    }
    if area.bottom() - y < 86.0 {
        if let Some(error) = &view.form_error {
            painter.text(Pos2::new(area.left(), area.bottom() - 16.0), Align2::LEFT_BOTTOM, widgets::ellipsis(&painter, error, ty.regular(ty.caption), width), ty.regular(ty.caption), theme.colors.danger());
        }
        return y;
    }
    // Reminder cycle: each click moves to the next step.
    let remind_rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(width, 30.0));
    let remind = ui.interact(remind_rect, egui::Id::new("calendar-remind"), Sense::click());
    let remind_f = focus.register(remind.id, remind_rect);
    if remind.hovered() {
        painter.rect_filled(remind_rect, theme.radii().component("control"), theme.colors.surface(2));
    }
    if remind_f {
        widgets::focus_ring(&painter, theme, remind_rect);
    }
    widgets::icon(&painter, Rect::from_center_size(Pos2::new(remind_rect.left() + 12.0, remind_rect.center().y), Vec2::splat(13.0)), Icon::Bell, theme.colors.text_secondary());
    painter.text(Pos2::new(remind_rect.left() + 28.0, remind_rect.center().y), Align2::LEFT_CENTER, format!("Reminder: {}", reminder_label(view.form_remind)), ty.regular(ty.meta), theme.colors.text_primary());
    painter.text(Pos2::new(remind_rect.right() - 4.0, remind_rect.center().y), Align2::RIGHT_CENTER, "Change", ty.regular(ty.caption), theme.colors.accent());
    if widgets::activated(&ctx, &remind, remind_f) {
        let at = REMINDERS.iter().position(|m| *m == view.form_remind).unwrap_or(0);
        view.form_remind = REMINDERS[(at + 1) % REMINDERS.len()];
    }
    y += 38.0;
    // Save and Delete side by side.
    let button_w = ((width - 10.0) / 2.0).min(150.0);
    let save_rect = Rect::from_min_size(Pos2::new(area.right() - button_w, y), Vec2::new(button_w, 34.0));
    let save = widgets::button_in(ui, theme, ty, focus, save_rect, if is_new { "Add event" } else { "Save" }, ButtonKind::Primary);
    if widgets::activated(&ctx, &save, focus.ring == Some(save_rect)) {
        save_event(calendar, view, id);
    }
    if !is_new {
        let delete_rect = Rect::from_min_size(Pos2::new(save_rect.left() - button_w - 10.0, y), Vec2::new(button_w, 34.0));
        let armed = view.confirm_delete == Some(id);
        let label = if armed { "Really delete?" } else { "Delete" };
        let delete = widgets::button_in(ui, theme, ty, focus, delete_rect, label, ButtonKind::Ghost);
        if widgets::activated(&ctx, &delete, focus.ring == Some(delete_rect)) {
            if armed {
                calendar.delete(id);
                view.editing = None;
                view.confirm_delete = None;
                view.status = Some("Event deleted".into());
            } else {
                view.confirm_delete = Some(id);
            }
        }
    }
    if let Some(error) = &view.form_error {
        painter.text(Pos2::new(area.left(), y + 4.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, error, ty.regular(ty.caption), (width - button_w * 2.0 - 16.0).max(80.0)), ty.regular(ty.caption), theme.colors.danger());
    }
    y + 34.0
}

fn save_event(calendar: &mut Calendar, view: &mut View, id: u64) {
    let title = view.form_title.trim().to_string();
    if title.is_empty() {
        view.form_error = Some("Type a title for the event.".into());
        return;
    }
    let date = view.form_date.trim().to_string();
    if calendar::parse_date(&date).is_none() {
        view.form_error = Some("Use a real date as YYYY-MM-DD.".into());
        return;
    }
    let Some(start) = calendar::clean_time(&view.form_time) else {
        view.form_error = Some("Start time must be HH:MM, or empty for all day.".into());
        return;
    };
    let Some(end) = calendar::clean_time(&view.form_end) else {
        view.form_error = Some("End time must be HH:MM, or empty.".into());
        return;
    };
    if !end.is_empty() && !start.is_empty() {
        if let (Some(s), Some(e)) = (calendar::parse_time(&start), calendar::parse_time(&end)) {
            if e <= s {
                view.form_error = Some("The end time must be after the start time.".into());
                return;
            }
        }
    }
    let event = Event {
        id,
        title,
        date,
        time: start,
        end_time: end,
        location: view.form_location.trim().to_string(),
        notes: view.form_notes.trim().to_string(),
        remind_min_before: view.form_remind,
        reminder_fired: false,
    };
    let saved = if id == 0 {
        match calendar.add(&event.title, &event.date, &event.time) {
            Some(new_id) => calendar.update(new_id, event),
            None => false,
        }
    } else {
        calendar.update(id, event)
    };
    if saved {
        if let Some(day) = calendar::parse_date(view.form_date.trim()) {
            view.selected = day;
            view.month = first_of_month(day);
        }
        view.editing = None;
        view.form_error = None;
        view.confirm_delete = None;
        view.status = Some("Event saved".into());
    } else {
        view.form_error = Some("The event could not be saved.".into());
    }
}
