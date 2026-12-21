//! Aether panel: a real window onto the local model, not a demo.
//!
//! When you send a question, the panel checks the local llama-server on
//! loopback, shows the question, and paints the model's own answer when it
//! arrives. If the server is not running, the panel says so and explains how
//! to start it; it never invents a reply.

use crate::ai_client::{self, Job};
use crate::app::Cmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Ui, Vec2};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Pending,
    Allowed,
    Declined,
}

const ASSISTANT_SYSTEM: &str = "You are Aether, the on-device assistant of AetherOS. Answer in plain text, in at most 120 words. Use only what the person tells you. If you do not know, say so.";

pub struct AssistantState {
    pub input: String,
    pub permission: Permission,
    pub stopped: bool,
    pub error: Option<String>,
    /// Kept for callers of the earlier panel; computer control is not offered
    /// until a compositor capability exists to back it.
    pub control: bool,
    pub suggestion: Option<(String, String)>,
    /// The last question actually sent and the model's answer to it.
    pub question: Option<String>,
    pub reply: Option<String>,
    job: Option<Job>,
    /// Result of the last server check: `Some(true)` answered, `Some(false)`
    /// was not running.
    pub server_up: Option<bool>,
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
            question: None,
            reply: None,
            job: None,
            server_up: None,
        }
    }
}

impl AssistantState {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Send the typed question to the local model. Nothing is stored except
    /// the last exchange, which lives only in this session.
    pub fn send(&mut self) {
        let question = self.input.trim().to_string();
        if question.is_empty() {
            self.error = Some("Type a question or a task first.".into());
            return;
        }
        if self.job.is_some() {
            self.error = Some("Aether is still answering. Press Stop first or wait for the reply.".into());
            return;
        }
        if !ai_client::reachable() {
            self.server_up = Some(false);
            self.stopped = false;
            self.error = Some("Local AI is not running. Start it in a terminal with `aether-ai serve`, then ask again. Nothing was sent anywhere else.".into());
            return;
        }
        self.server_up = Some(true);
        self.stopped = false;
        self.error = None;
        self.reply = None;
        self.question = Some(question.clone());
        self.input.clear();
        self.job = Some(Job::spawn("Answer", ASSISTANT_SYSTEM, question, 320));
    }

    pub fn allow(&mut self) {
        self.permission = Permission::Allowed;
        self.stopped = false;
    }

    pub fn decline(&mut self) {
        self.permission = Permission::Declined;
    }

    pub fn stop(&mut self) {
        if self.job.is_some() {
            self.job = None;
            self.stopped = true;
        }
    }

    /// Kept for the capture harness: 0 idle, 1 waiting for approval, 2 acting,
    /// 3 finished. The panel itself shows the real request state.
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

    fn poll(&mut self) {
        let Some(job) = self.job.as_mut() else { return };
        match job.try_take() {
            None => {}
            Some(Ok(text)) => {
                self.reply = Some(text);
                self.job = None;
            }
            Some(Err(message)) => {
                self.error = Some(message);
                self.job = None;
                self.server_up = Some(false);
            }
        }
    }
}

pub fn draw(state: &mut AssistantState, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    state.poll();
    if state.job.is_some() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
    }
    let painter = ui.painter().clone();
    let ctx = ui.ctx().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    if body.width() < 240.0 || body.height() < 200.0 {
        return;
    }
    let pad = 18.0;
    let left = body.left() + pad;
    let right = body.right() - pad;
    let width = right - left;

    // Header: state dot and label, Stop on the right.
    let busy = state.job.is_some();
    let (dot, label) = if busy {
        (theme.colors.accent(), "Thinking...")
    } else if state.stopped {
        (theme.colors.text_tertiary(), "Stopped")
    } else if state.error.is_some() {
        (theme.colors.danger(), "Offline")
    } else if state.reply.is_some() {
        (theme.colors.success(), "Local answer")
    } else {
        (theme.colors.text_tertiary(), "Local AI")
    };
    painter.circle_filled(Pos2::new(left + 4.0, body.top() + 21.0), 3.5, dot);
    painter.text(Pos2::new(left + 16.0, body.top() + 25.0), Align2::LEFT_BOTTOM, label, ty.medium(ty.meta), theme.colors.text_secondary());
    let stop = Rect::from_min_size(Pos2::new(right - 62.0, body.top() + 9.0), Vec2::new(62.0, 26.0));
    let stop_response = widgets::button_in(ui, theme, ty, focus, stop, "Stop", if busy { widgets::ButtonKind::Secondary } else { widgets::ButtonKind::Ghost });
    if busy && widgets::activated(&ctx, &stop_response, focus.ring == Some(stop)) {
        cmds.push(Cmd::AssistantStop);
    }
    painter.line_segment([Pos2::new(body.left(), body.top() + 42.0), Pos2::new(body.right(), body.top() + 42.0)], Stroke::new(1.0, theme.colors.border_subtle()));

    let input_h = 42.0;
    let input = Rect::from_min_size(Pos2::new(left, body.bottom() - 14.0 - input_h), Vec2::new(width, input_h));
    let content = Rect::from_min_max(Pos2::new(left, body.top() + 54.0), Pos2::new(right, input.top() - 24.0));
    let mut y = content.top();

    if let Some(question) = state.question.clone() {
        // The question, right-aligned in a soft bubble.
        let lines = widgets::wrap_lines(&painter, &question, ty.regular(ty.meta), width * 0.74);
        let qh = 16.0 + lines.len() as f32 * 17.0;
        let qw = width * 0.84;
        let q = Rect::from_min_size(Pos2::new(right - qw, y), Vec2::new(qw, qh));
        painter.rect_filled(q, theme.radii().component("card"), theme.colors.surface(3));
        painter.rect_stroke(q, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        for (index, line) in lines.iter().take(6).enumerate() {
            painter.text(Pos2::new(q.left() + 10.0, q.top() + 8.0 + index as f32 * 17.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_primary());
        }
        y = q.bottom() + 12.0;
    }

    if let Some(error) = state.error.clone() {
        let lines = widgets::wrap_lines(&painter, &error, ty.regular(ty.caption), width - 24.0);
        let shown: Vec<String> = lines.into_iter().take(6).collect();
        let height = 30.0 + shown.len() as f32 * 16.0;
        let block = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, height));
        painter.rect_filled(block, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(block, theme.radii().component("card"), Stroke::new(1.0, theme.colors.danger()));
        painter.text(Pos2::new(block.left() + 12.0, block.top() + 9.0), Align2::LEFT_TOP, "Aether could not answer", ty.medium(ty.caption), theme.colors.danger());
        for (index, line) in shown.iter().enumerate() {
            painter.text(Pos2::new(block.left() + 12.0, block.top() + 28.0 + index as f32 * 16.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        y = block.bottom() + 12.0;
    } else if busy {
        let elapsed = state.job.as_ref().map(|job| job.elapsed_secs()).unwrap_or(0);
        painter.text(Pos2::new(left, y + 2.0), Align2::LEFT_TOP, format!("The local model is writing an answer... {elapsed}s"), ty.regular(ty.meta), theme.colors.text_secondary());
        let bar = Rect::from_min_size(Pos2::new(left, y + 24.0), Vec2::new(width, 3.0));
        painter.rect_filled(bar, 2.0, theme.colors.surface(2));
        let progress = ((elapsed % 4) as f32 + 0.4) / 4.0;
        painter.rect_filled(Rect::from_min_size(bar.min, Vec2::new(width * progress, 3.0)), 2.0, theme.colors.accent());
        y += 38.0;
    } else if let Some(reply) = state.reply.clone() {
        let answer = Rect::from_min_size(Pos2::new(left, y), Vec2::new(width, (content.bottom() - y).max(0.0)));
        painter.rect_filled(answer, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(answer, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let inner = answer.shrink(12.0);
        if inner.height() > 20.0 {
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner);
            egui::ScrollArea::vertical().id_salt("assistant-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
                ui.label(egui::RichText::new(reply).font(ty.regular(ty.body)).color(theme.colors.text_primary()));
            });
        }
    } else {
        // Empty state: what this panel is and how to start the local model.
        let title = Rect::from_min_size(Pos2::new(left, y + 18.0), Vec2::new(width, 24.0));
        widgets::icon(&painter, Rect::from_min_size(Pos2::new(title.left(), title.top() + 3.0), Vec2::splat(18.0)), Icon::Aether, theme.colors.accent());
        painter.text(Pos2::new(title.left() + 28.0, title.top() + 11.0), Align2::LEFT_CENTER, "Ask Aether", ty.semibold(ty.heading), theme.colors.text_primary());
        let intro = "Questions about this computer or a task you are working on. The answer comes from a model on this computer; nothing is sent to a cloud service.";
        for (index, line) in widgets::wrap_lines(&painter, intro, ty.regular(ty.meta), width).into_iter().take(5).enumerate() {
            painter.text(Pos2::new(left, y + 56.0 + index as f32 * 19.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
        }
        let hint = "To start the local model: open Aether Terminal and run  aether-ai serve";
        for (index, line) in widgets::wrap_lines(&painter, hint, ty.regular(ty.caption), width).into_iter().take(3).enumerate() {
            painter.text(Pos2::new(left, y + 154.0 + index as f32 * 16.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
    }

    // Input row.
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
            .desired_width(text_area.width())
            .text_color(theme.colors.text_primary()),
    );
    if response.has_focus() {
        widgets::focus_ring(&painter, theme, input);
    }
    if response.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
        cmds.push(Cmd::AssistantSend);
    }
    painter.text(Pos2::new(input.right() - 12.0, input.center().y), Align2::RIGHT_CENTER, "Enter", ty.regular(ty.caption), theme.colors.text_tertiary());
}
