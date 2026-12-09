//! Activity timeline surface: what the desktop did, when, with search, filters
//! and the privacy switches that stop or erase the record.

use crate::activity::{Kind, Timeline};
use crate::app::Cmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Debug, Default)]
pub struct TimelineView {
    pub query: String,
    pub filter: Option<Kind>,
    pub focus_requested: bool,
}

pub fn draw(timeline: &mut Timeline, view: &mut TimelineView, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, theme.radii().component("card"), theme.colors.surface(0));
    let left = body.left() + 20.0;
    let right = body.right() - 20.0;
    let now = chrono::Local::now().timestamp();

    painter.text(Pos2::new(left, body.top() + 26.0), Align2::LEFT_BOTTOM, "Activity", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(
        Pos2::new(left, body.top() + 46.0),
        Align2::LEFT_TOP,
        if timeline.recording { "New activity is recorded on this device only." } else { "Recording is paused. Existing history is kept." },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Recording switch.
    let label = if timeline.recording { "Recording on" } else { "Recording paused" };
    let toggle = Rect::from_min_size(Pos2::new(right - 132.0, body.top() + 18.0), Vec2::new(132.0, 28.0));
    let tresp = ui.interact(toggle, egui::Id::new("timeline-recording"), Sense::click());
    let tfocused = focus.register(tresp.id, toggle);
    if tresp.hovered() || tfocused {
        painter.rect_filled(toggle, theme.radii().component("control"), theme.colors.surface(3));
    }
    painter.rect_stroke(toggle, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(toggle.center(), Align2::CENTER_CENTER, label, ty.regular(ty.caption), if timeline.recording { theme.colors.text_primary() } else { theme.colors.warning() });
    if widgets::activated(ui.ctx(), &tresp, tfocused) {
        cmds.push(Cmd::TimelineRecord(!timeline.recording));
    }

    let clear = Rect::from_min_size(Pos2::new(right - 268.0, body.top() + 18.0), Vec2::new(128.0, 28.0));
    let cresp = ui.interact(clear, egui::Id::new("timeline-clear"), Sense::click());
    let cfocused = focus.register(cresp.id, clear);
    if cresp.hovered() || cfocused {
        painter.rect_filled(clear, theme.radii().component("control"), theme.colors.surface(3));
    }
    painter.text(clear.center(), Align2::CENTER_CENTER, "Clear history", ty.regular(ty.caption), theme.colors.text_secondary());
    if widgets::activated(ui.ctx(), &cresp, cfocused) && !timeline.events.is_empty() {
        cmds.push(Cmd::TimelineClear);
    }

    // Search field.
    let search = Rect::from_min_size(Pos2::new(left, body.top() + 68.0), Vec2::new((right - left).min(420.0), 32.0));
    painter.rect_filled(search, theme.radii().component("control"), theme.colors.surface(1));
    painter.rect_stroke(search, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
    widgets::icon(&painter, Rect::from_center_size(Pos2::new(search.left() + 16.0, search.center().y), Vec2::splat(12.0)), widgets::Icon::Search, theme.colors.text_tertiary());
    let field = Rect::from_min_max(Pos2::new(search.left() + 30.0, search.top() + 4.0), Pos2::new(search.right() - 8.0, search.bottom() - 4.0));
    let search_id = egui::Id::new("timeline-search");
    if view.focus_requested {
        view.focus_requested = false;
        ui.memory_mut(|memory| memory.request_focus(search_id));
    }
    widgets::put(ui, field, |ui| {
        ui.add(egui::TextEdit::singleline(&mut view.query).id(search_id).frame(false).hint_text("Search activity").desired_width(field.width()));
    });

    // Kind filters.
    let mut fx = search.right() + 12.0;
    let chips: Vec<(Option<Kind>, &str)> = std::iter::once((None, "All")).chain(Kind::ALL.into_iter().map(|kind| (Some(kind), kind.label()))).collect();
    for (kind, label) in chips {
        let width = 34.0 + label.chars().count() as f32 * 7.0;
        if fx + width > right {
            break;
        }
        let rect = Rect::from_min_size(Pos2::new(fx, search.top()), Vec2::new(width, 32.0));
        let selected = view.filter == kind;
        let resp = ui.interact(rect, egui::Id::new(("timeline-filter", label)), Sense::click());
        if selected {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.accent_muted());
        } else if resp.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        painter.text(rect.center(), Align2::CENTER_CENTER, label, ty.regular(ty.caption), if selected { theme.colors.accent() } else { theme.colors.text_secondary() });
        if resp.clicked() {
            view.filter = kind;
        }
        fx += width + 6.0;
    }

    // Rows.
    let list = Rect::from_min_max(Pos2::new(left, search.bottom() + 12.0), Pos2::new(right, body.bottom() - 12.0));
    painter.with_clip_rect(list);
    let matches: Vec<(crate::activity::Event, bool)> = timeline
        .search(&view.query)
        .into_iter()
        .filter(|event| view.filter.is_none_or(|kind| event.kind == kind))
        .map(|event| (event.clone(), timeline.recent(event.kind, 12).iter().any(|recent| recent.id == event.id && recent.at == event.at)))
        .collect();
    if matches.is_empty() {
        let note = if timeline.events.is_empty() { "No activity yet. Open an app, a file or a workspace and it appears here." } else { "Nothing matches that search." };
        painter.text(Pos2::new(list.left(), list.top() + 16.0), Align2::LEFT_TOP, note, ty.regular(ty.body), theme.colors.text_tertiary());
        return;
    }
    let row_h = 44.0;
    let capacity = (list.height() / row_h).floor().max(1.0) as usize;
    let clipped = painter.with_clip_rect(list);
    for (index, (event, _)) in matches.iter().take(capacity).enumerate() {
        let row = Rect::from_min_size(Pos2::new(list.left(), list.top() + index as f32 * row_h), Vec2::new(list.width(), row_h - 4.0));
        let resp = ui.interact(row, egui::Id::new(("timeline-row", index)), Sense::click());
        if resp.hovered() {
            clipped.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        let chip = Rect::from_min_size(Pos2::new(row.left() + 8.0, row.top() + 10.0), Vec2::new(92.0, 20.0));
        clipped.rect_filled(chip, 4.0, theme.colors.surface(2));
        clipped.text(chip.center(), Align2::CENTER_CENTER, event.kind.label(), ty.regular(ty.caption), theme.colors.text_secondary());
        clipped.text(Pos2::new(row.left() + 112.0, row.top() + 8.0), Align2::LEFT_TOP, widgets::ellipsis(&clipped, &event.label, ty.regular(ty.body), row.width() - 260.0), ty.regular(ty.body), theme.colors.text_primary());
        clipped.text(Pos2::new(row.left() + 112.0, row.bottom() - 8.0), Align2::LEFT_BOTTOM, widgets::ellipsis(&clipped, &event.id, ty.regular(ty.caption), row.width() - 260.0), ty.regular(ty.caption), theme.colors.text_tertiary());
        clipped.text(Pos2::new(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, event.age(now), ty.regular(ty.caption), theme.colors.text_tertiary());
        if resp.clicked() {
            cmds.push(Cmd::TimelineOpen(event.id.clone()));
        }
    }
    let shown = capacity.min(matches.len());
    if matches.len() > shown {
        painter.text(Pos2::new(right, body.bottom() - 12.0), Align2::RIGHT_BOTTOM, format!("{} earlier entries", matches.len() - shown), ty.regular(ty.caption), theme.colors.text_tertiary());
    }
}
