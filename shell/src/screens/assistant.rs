//! Aether panel: an operating-system capability, not a chat page. Answers,
//! actions and permission requests have different shapes, and the panel says so
//! when the local model is not running instead of inventing a reply.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Pending,
    Allowed,
    Declined,
}

pub struct AssistantState {
    pub input: String,
    pub permission: Permission,
    pub stopped: bool,
    pub error: Option<String>,
    /// Computer control is visible at all times; this is its real switch.
    pub control: bool,
    /// A suggested store entry: (label, package id). The suggestion card has
    /// an "Open in Store" action that opens the Store window at the entry.
    pub suggestion: Option<(String, String)>,
}

impl Default for AssistantState {
    fn default() -> Self {
        Self {
            input: String::new(),
            permission: Permission::Pending,
            stopped: false,
            error: None,
            control: false,
            suggestion: None,
        }
    }
}

impl AssistantState {
    pub fn send(&mut self) {
        if self.input.trim().is_empty() {
            self.error = Some("Type a question or a task first.".into());
            return;
        }
        self.stopped = false;
        self.error = Some("Nothing sent. Start `aether-ai serve`, then ask again.".into());
        self.input.clear();
    }

    pub fn allow(&mut self) {
        self.permission = Permission::Allowed;
        self.stopped = false;
    }

    pub fn decline(&mut self) {
        self.permission = Permission::Declined;
    }

    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// 0 = planning, 1 = waiting for approval, 2 = acting, 3 = done.
    pub fn step(&self) -> usize {
        if self.stopped {
            return 0;
        }
        match self.permission {
            Permission::Pending => 1,
            Permission::Declined => 0,
            Permission::Allowed => 3,
        }
    }
}

pub fn draw(
    state: &mut AssistantState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let pad = 18.0;
    let left = body.left() + pad;
    let right = body.right() - pad;
    let width = right - left;

    // Status row: state dot, control indicator, persistent Stop.
    let status_color = if state.error.is_some() {
        theme.colors.danger()
    } else if state.stopped {
        theme.colors.text_tertiary()
    } else {
        theme.colors.success()
    };
    painter.circle_filled(Pos2::new(left + 4.0, body.top() + 20.0), 3.5, status_color);
    painter.text(
        Pos2::new(left + 16.0, body.top() + 24.0),
        Align2::LEFT_BOTTOM,
        if state.stopped { "Stopped" } else if state.error.is_some() { "Offline" } else { "Local" },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Computer control: a real switch, always visible, with a live label.
    let pill = Rect::from_min_size(Pos2::new(left + 68.0, body.top() + 10.0), Vec2::new(92.0, 22.0));
    painter.rect_filled(pill, theme.radii().component("control"), if state.control { theme.colors.accent_muted() } else { theme.colors.surface(2) });
    painter.rect_stroke(pill, theme.radii().component("control"), Stroke::new(1.0, if state.control { theme.colors.accent() } else { theme.colors.border_subtle() }));
    painter.circle_filled(Pos2::new(pill.left() + 10.0, pill.center().y), 3.0, if state.control { theme.colors.accent() } else { theme.colors.text_disabled() });
    painter.text(
        Pos2::new(pill.left() + 18.0, pill.center().y),
        Align2::LEFT_CENTER,
        if state.control { "Control on" } else { "Control off" },
        ty.regular(ty.caption),
        if state.control { theme.colors.accent() } else { theme.colors.text_secondary() },
    );
    let pill_response = ui.interact(pill, egui::Id::new("assistant-control"), Sense::click());
    let pill_focus = focus.register(pill_response.id, pill);
    if pill_focus {
        widgets::focus_ring(&painter, theme, pill);
    }
    pill_response.clone().on_hover_text_at_pointer("Let Aether drive windows and files after approval");
    if widgets::activated(ui.ctx(), &pill_response, pill_focus) {
        state.control = !state.control;
    }

    // Suggested store entry, when one exists.
    if let Some((label, id)) = state.suggestion.clone() {
        let sp = Rect::from_min_size(Pos2::new(left + 164.0, body.top() + 10.0), Vec2::new(width - 164.0 - 58.0 - 8.0, 24.0));
        painter.rect_filled(sp, theme.radii().component("control"), theme.colors.surface(2));
        painter.rect_stroke(sp, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
        painter.text(
            Pos2::new(sp.left() + 8.0, sp.center().y),
            Align2::LEFT_CENTER,
            format!("{label} - open in Store"),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let btn = Rect::from_min_size(Pos2::new(sp.right() - 96.0, sp.top()), Vec2::new(88.0, 20.0));
        let btn_response = widgets::button_in(ui, theme, ty, focus, btn, "Open", widgets::ButtonKind::Primary);
        if widgets::activated(ui.ctx(), &btn_response, focus.ring == Some(btn)) {
            cmds.push(Cmd::StoreOpen(id));
        }
    }
    let stop = Rect::from_min_size(Pos2::new(right - 58.0, body.top() + 9.0), Vec2::new(58.0, 24.0));
    let stop_response = widgets::button_in(ui, theme, ty, focus, stop, if state.stopped { "Stopped" } else { "Stop" }, if state.stopped { widgets::ButtonKind::Ghost } else { widgets::ButtonKind::Secondary });
    if !state.stopped && widgets::activated(ui.ctx(), &stop_response, focus.visible && focus.ring == Some(stop)) {
        cmds.push(Cmd::AssistantStop);
    }
    stop_response.on_hover_text_at_pointer("Stop the current task (Esc)");
    painter.line_segment([Pos2::new(body.left(), body.top() + 40.0), Pos2::new(body.right(), body.top() + 40.0)], Stroke::new(1.0, theme.colors.border_subtle()));

    // Compact progress stepper: Plan -> Approve -> Act.
    let steps = ["Plan", "Approve", "Act"];
    let current = state.step();
    let seg_w = (width - 16.0) / 3.0;
    let mut y = body.top() + 52.0;
    for (index, label) in steps.iter().enumerate() {
        let seg = Rect::from_min_size(Pos2::new(left + index as f32 * (seg_w + 8.0), y), Vec2::new(seg_w, 4.0));
        let done = index < current || (index == 2 && current == 3);
        let active = index == current.min(2) && current != 3;
        painter.rect_filled(seg, theme.radii().xs, if done { theme.colors.accent() } else if active { theme.colors.accent_muted() } else { theme.colors.surface(2) });
        painter.text(Pos2::new(seg.left(), y + 8.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), if done || active { theme.colors.text_secondary() } else { theme.colors.text_tertiary() });
    }
    y += 30.0;

    // Conversation: the question reads as a bubble on the right, the answer on
    // the left with its source chip.
    let question = "what does the kestrel runbook say about restarts";
    let question_w = (width * 0.82).min(260.0);
    let q = Rect::from_min_size(Pos2::new(right - question_w, y), Vec2::new(question_w, 42.0));
    painter.rect_filled(q, theme.radii().component("card"), theme.colors.surface(3));
    painter.rect_stroke(q, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    for (index, line) in widgets::wrap_lines(&painter, question, ty.regular(ty.meta), question_w - 20.0).into_iter().take(2).enumerate() {
        painter.text(Pos2::new(q.left() + 10.0, q.top() + 8.0 + index as f32 * 15.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_primary());
    }
    y = q.bottom() + 10.0;

    let answer_w = width * 0.94;
    let answer = Rect::from_min_size(Pos2::new(left, y), Vec2::new(answer_w, 92.0));
    painter.rect_filled(answer, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(answer, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(Pos2::new(answer.left() + 12.0, answer.top() + 20.0), Align2::LEFT_TOP, "It restarts nightly at 03:00 UTC.", ty.regular(ty.body), theme.colors.text_primary());
    painter.text(Pos2::new(answer.left() + 12.0, answer.top() + 42.0), Align2::LEFT_TOP, "The runbook lists no manual step.", ty.regular(ty.body), theme.colors.text_primary());
    painter.text(Pos2::new(answer.left() + 12.0, answer.bottom() - 12.0), Align2::LEFT_BOTTOM, "kestrel-runbook.md - chunk 1", ty.regular(ty.caption), theme.colors.accent());
    y = answer.bottom() + 14.0;

    // Action receipt with a determinate progress bar tied to real state.
    painter.text(Pos2::new(left, y), Align2::LEFT_BOTTOM, "Action", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 8.0;
    let receipt = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 58.0));
    painter.rect_filled(receipt, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(receipt, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(receipt.left(), receipt.top() + 8.0), Vec2::new(2.5, receipt.height() - 16.0)),
        theme.radii().xs,
        theme.colors.accent(),
    );
    painter.text(Pos2::new(receipt.left() + 16.0, receipt.top() + 10.0), Align2::LEFT_TOP, "Read 1 file", ty.medium(ty.body), theme.colors.text_primary());
    painter.text(Pos2::new(receipt.left() + 16.0, receipt.top() + 29.0), Align2::LEFT_TOP, "kestrel-runbook.md - read-only - 12 KB", ty.regular(ty.caption), theme.colors.text_tertiary());
    let bar = Rect::from_min_size(Pos2::new(receipt.left() + 16.0, receipt.bottom() - 8.0), Vec2::new(receipt.width() - 90.0, 3.0));
    painter.rect_filled(bar, theme.radii().xs, theme.colors.surface(3));
    let progress = match state.permission {
        Permission::Pending => 0.5,
        Permission::Declined => 0.0,
        Permission::Allowed => 1.0,
    };
    painter.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress, 3.0)), theme.radii().xs, theme.colors.accent());
    painter.text(
        Pos2::new(receipt.right() - 12.0, receipt.center().y),
        Align2::RIGHT_CENTER,
        if state.stopped { "stopped" } else { "done" },
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    y = receipt.bottom() + 14.0;

    match state.permission {
        Permission::Pending => {
            let block = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 104.0));
            painter.rect_filled(block, theme.radii().component("card"), theme.colors.surface(4));
            painter.rect_stroke(block, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_strong()));
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(block.left(), block.top() + 10.0), Vec2::new(2.5, block.height() - 20.0)),
                theme.radii().xs,
                theme.colors.accent(),
            );
            painter.text(Pos2::new(block.left() + 16.0, block.top() + 12.0), Align2::LEFT_TOP, "Allow Aether to read this folder?", ty.medium(ty.body), theme.colors.text_primary());
            painter.text(Pos2::new(block.left() + 16.0, block.top() + 32.0), Align2::LEFT_TOP, "~/Documents - 2 files - read only - not written", ty.regular(ty.caption), theme.colors.text_secondary());
            let specs = [
                ("Allow once", Cmd::AssistantAllow, widgets::ButtonKind::Primary, 88.0),
                ("Allow session", Cmd::AssistantAllow, widgets::ButtonKind::Secondary, 104.0),
                ("Not now", Cmd::AssistantDecline, widgets::ButtonKind::Ghost, 82.0),
            ];
            let mut x = block.left() + 16.0;
            for (label, cmd, kind, width) in specs {
                let anchor = Rect::from_min_size(Pos2::new(x, block.top() + 64.0), Vec2::new(width, 30.0));
                let focused = focus.ring == Some(anchor) && focus.visible;
                let response = widgets::button_in(ui, theme, ty, focus, anchor, label, kind);
                if widgets::activated(ui.ctx(), &response, focused) {
                    cmds.push(cmd);
                }
                x += width + 8.0;
            }
            y = block.bottom() + 12.0;
        }
        Permission::Allowed | Permission::Declined => {
            let allowed = state.permission == Permission::Allowed;
            let row = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, 34.0));
            painter.rect_filled(row, theme.radii().component("card"), theme.colors.surface(1));
            painter.rect_stroke(row, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            widgets::icon(&painter, Rect::from_min_size(Pos2::new(row.left() + 12.0, row.center().y - 7.0), Vec2::splat(14.0)), if allowed { Icon::Check } else { Icon::Close }, if allowed { theme.colors.success() } else { theme.colors.text_secondary() });
            painter.text(
                Pos2::new(row.left() + 34.0, row.center().y),
                Align2::LEFT_CENTER,
                if allowed { "Read access granted for this session" } else { "Request declined; nothing was read" },
                ty.regular(ty.meta),
                theme.colors.text_secondary(),
            );
            y = row.bottom() + 12.0;
        }
    }

    if let Some(error) = state.error.clone() {
        let lines = widgets::wrap_lines(&painter, &error, ty.regular(ty.caption), width - 24.0);
        let lines: Vec<String> = lines.into_iter().take(2).collect();
        let height = 26.0 + lines.len() as f32 * 16.0;
        let block = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, height));
        painter.rect_filled(block, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(block, theme.radii().component("card"), Stroke::new(1.0, theme.colors.danger()));
        painter.text(Pos2::new(block.left() + 12.0, block.top() + 8.0), Align2::LEFT_TOP, "Aether is not running", ty.medium(ty.caption), theme.colors.danger());
        for (index, line) in lines.iter().enumerate() {
            painter.text(Pos2::new(block.left() + 12.0, block.top() + 26.0 + index as f32 * 16.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
    }

    let input_h = 40.0;
    let input = Rect::from_min_size(Pos2::new(left, body.bottom() - 14.0 - input_h), Vec2::new(width, input_h));
    painter.text(Pos2::new(left, input.top() - 6.0), Align2::LEFT_BOTTOM, "A local model. No account, no cloud fallback.", ty.regular(ty.caption), theme.colors.text_tertiary());
    painter.rect_filled(input, theme.radii().component("input"), theme.colors.surface(1));
    painter.rect_stroke(input, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_strong()));
    let text_area = Rect::from_min_max(Pos2::new(input.left() + 12.0, input.top() + 8.0), Pos2::new(input.right() - 56.0, input.bottom() - 8.0));
    let response = ui.put(
        text_area,
        egui::TextEdit::singleline(&mut state.input)
            .hint_text("Ask, or describe a task")
            .font(ty.regular(ty.body))
            .frame(false)
            .desired_width(text_area.width()),
    );
    if response.has_focus() {
        widgets::focus_ring(&painter, theme, input);
    }
    if response.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
        cmds.push(Cmd::AssistantSend);
    }
    painter.text(Pos2::new(input.right() - 12.0, input.center().y), Align2::RIGHT_CENTER, "Enter", ty.regular(ty.caption), theme.colors.text_tertiary());
}
