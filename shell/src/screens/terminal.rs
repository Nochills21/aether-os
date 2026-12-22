//! Aether Terminal surface: tabs, streamed output, the input line and the
//! appearance controls. Every value here comes from the running theme except
//! the terminal's own colour choice, which is a terminal setting.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::terminal::{ColorTheme, CursorStyle, Stream, Terminal};
use crate::tokens::Theme;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(terminal: &mut Terminal, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, theme.radii().component("card"), theme.colors.surface(0));
    let text = match terminal.appearance.colors {
        ColorTheme::Paper => theme.colors.surface(0),
        _ => theme.colors.text_primary(),
    };
    let dim = theme.colors.text_tertiary();
    let info = theme.colors.text_secondary();
    let accent = theme.colors.accent();
    let error = theme.colors.danger();
    let font_scale = terminal.appearance.font_size / 13.0;
    let mono = move |size: f32| ty.mono(size * font_scale);

    // ---- tab strip -------------------------------------------------------
    let strip = Rect::from_min_size(body.min, Vec2::new(body.width(), 34.0));
    crate::materials::glass_tokens(&painter, theme, strip, 0.0, "glass-clear", false);
    painter.line_segment([strip.left_bottom(), strip.right_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));
    let mut x = strip.left() + 8.0;
    let mut close_request: Option<usize> = None;
    let mut switch_to: Option<usize> = None;
    for (index, tab) in terminal.tabs.iter().enumerate() {
        let width = 156.0_f32.min((strip.width() - 60.0) / terminal.tabs.len() as f32).max(96.0);
        let rect = Rect::from_min_size(Pos2::new(x, strip.top() + 4.0), Vec2::new(width, 26.0));
        let resp = ui.interact(rect, egui::Id::new(("term-tab", tab.id)), Sense::click());
        let active = index == terminal.active;
        if active {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
            painter.line_segment([Pos2::new(rect.left() + 8.0, rect.bottom()), Pos2::new(rect.right() - 8.0, rect.bottom())], Stroke::new(2.0, accent));
        } else if resp.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2).gamma_multiply(0.6));
        }
        let title = if tab.running.is_some() { format!("{}  running", tab.title) } else { tab.title.clone() };
        painter.text(Pos2::new(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&painter, &title, ty.regular(ty.caption), rect.width() - 32.0), ty.regular(ty.caption), if active { text } else { dim });
        let close = Rect::from_center_size(Pos2::new(rect.right() - 10.0, rect.center().y), Vec2::splat(14.0));
        let cresp = ui.interact(close, egui::Id::new(("term-close", tab.id)), Sense::click());
        if cresp.hovered() {
            painter.rect_filled(close, 3.0, theme.colors.surface(3));
        }
        widgets::icon(&painter, Rect::from_center_size(close.center(), Vec2::splat(8.0)), widgets::Icon::Close, dim);
        if cresp.clicked() && terminal.tabs.len() > 1 {
            close_request = Some(index);
        } else if resp.clicked() {
            switch_to = Some(index);
        }
        x += width + 4.0;
    }
    if let Some(index) = close_request {
        cmds.push(Cmd::TerminalCloseTab(index));
    }
    if let Some(index) = switch_to {
        cmds.push(Cmd::TerminalTab(index));
    }
    let plus = Rect::from_min_size(Pos2::new(x + 2.0, strip.top() + 7.0), Vec2::new(24.0, 20.0));
    let presp = ui.interact(plus, egui::Id::new("term-new-tab"), Sense::click());
    if presp.hovered() {
        painter.rect_filled(plus, theme.radii().component("control"), theme.colors.surface(3));
    }
    painter.text(plus.center(), Align2::CENTER_CENTER, "+", ty.regular(ty.body), if presp.hovered() { text } else { dim });
    if presp.clicked() {
        cmds.push(Cmd::TerminalNewTab);
    }

    // ---- output ----------------------------------------------------------
    let footer_h = 34.0;
    let input_h = 34.0;
    let output = Rect::from_min_max(
        Pos2::new(body.left() + 12.0, strip.bottom() + 8.0),
        Pos2::new(body.right() - 12.0, body.bottom() - footer_h - input_h - 12.0),
    );
    painter.rect_filled(output, 0.0, theme.colors.surface(0));
    let line_h = (terminal.appearance.font_size + 4.0).max(16.0);
    let visible = (output.height() / line_h).floor().max(1.0) as usize;
    let tab = terminal.active();
    let total = tab.lines.len();
    let end = total.saturating_sub(tab.scroll.min(total.saturating_sub(1)));
    let start = end.saturating_sub(visible);
    let mut y = output.top();
    let clipped = painter.with_clip_rect(output);
    if total == 0 {
        clipped.text(output.left_top(), Align2::LEFT_TOP, "Ready.", mono(13.0), dim);
    }
    for line in &tab.lines[start..end] {
        let color = match line.stream {
            Stream::Out => text,
            Stream::Err => error,
            Stream::Info => info,
        };
        clipped.text(Pos2::new(output.left(), y), Align2::LEFT_TOP, &line.text, mono(13.0), color);
        y += line_h;
    }
    // Scrollbar on the right when the history is longer than the view.
    if total > visible {
        let track = Rect::from_min_size(Pos2::new(output.right() - 3.0, output.top()), Vec2::new(3.0, output.height()));
        painter.rect_filled(track, 1.5, theme.colors.surface(2));
        let ratio = (visible as f32 / total as f32).clamp(0.08, 1.0);
        let offset = ((total - end) as f32 / (total - visible).max(1) as f32) * (1.0 - ratio);
        let thumb = Rect::from_min_size(Pos2::new(track.left(), track.top() + track.height() * offset), Vec2::new(3.0, track.height() * ratio));
        painter.rect_filled(thumb, 1.5, theme.colors.border_strong());
    }
    // Wheel scroll only while the pointer is over the output.
    if ui.rect_contains_pointer(output) {
        let wheel = ui.input(|i| i.raw_scroll_delta.y);
        if wheel.abs() > 0.1 {
            terminal.active_mut().scroll_by((wheel / line_h) as i32);
        }
    }

    // ---- input line ------------------------------------------------------
    let input_rect = Rect::from_min_size(Pos2::new(body.left() + 12.0, body.bottom() - footer_h - input_h), Vec2::new(body.width() - 24.0, input_h));
    painter.rect_filled(input_rect, theme.radii().component("control"), theme.colors.surface(1));
    painter.rect_stroke(input_rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
    let prompt = terminal.active().prompt();
    let prompt_width = painter.layout_no_wrap(prompt.clone(), mono(13.0), dim).size().x;
    painter.text(Pos2::new(input_rect.left() + 10.0, input_rect.center().y), Align2::LEFT_CENTER, &prompt, mono(13.0), dim);
    let field = Rect::from_min_max(Pos2::new(input_rect.left() + prompt_width + 16.0, input_rect.top() + 4.0), Pos2::new(input_rect.right() - 10.0, input_rect.bottom() - 4.0));
    let blocked = terminal.active().running.is_some();
    let input_id = egui::Id::new("term-input");
    // The caret must still count as focused in the frame Enter arrives: a text
    // edit can surrender focus while it handles the key, and the command would
    // then be typed but never sent.
    let had_focus = ui.memory(|memory| memory.has_focus(input_id));
    if terminal.focus_requested {
        terminal.focus_requested = false;
        ui.memory_mut(|memory| memory.request_focus(input_id));
    }
    let chunk = terminal.active_mut();
    let mut response = widgets::put(ui, field, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut chunk.input)
                .id(input_id)
                .font(mono(13.0))
                .text_color(if blocked { dim } else { text })
                .frame(false)
                .margin(Vec2::new(0.0, 4.0))
                .desired_width(field.width()),
        )
    });
    if blocked {
        response = response.on_hover_text("A command is running in this tab. Press Ctrl+C to stop it, or open a new tab.");
    }
    painter.text(Pos2::new(input_rect.right() - 10.0, input_rect.center().y), Align2::RIGHT_CENTER, if blocked { "running" } else { "Enter to run" }, ty.regular(ty.caption), dim);
    let focused = response.has_focus() || had_focus;
    if focused {
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            cmds.push(Cmd::TerminalSubmit);
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
            terminal.history_up();
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
            terminal.history_down();
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
            let input = terminal.active().input.clone();
            let matches = terminal.complete(&input);
            if let Some(first) = matches.first().cloned() {
                terminal.apply_completion(&first);
            }
        }
    }

    // ---- footer ----------------------------------------------------------
    let footer = Rect::from_min_size(Pos2::new(body.left() + 8.0, body.bottom() - footer_h + 4.0), Vec2::new(body.width() - 16.0, footer_h - 6.0));
    let mut fx = footer.left() + 4.0;
    let mut button = |ui: &mut Ui, painter: &egui::Painter, rect: Rect, label: &str, enabled: bool| -> bool {
        let resp = ui.interact(rect, egui::Id::new(("term-btn", label)), Sense::click());
        let hovered = resp.hovered() && enabled;
        if hovered {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        let color = if enabled { if hovered { text } else { info } } else { dim };
        painter.text(rect.center(), Align2::CENTER_CENTER, label, ty.regular(ty.caption), color);
        resp.clicked() && enabled
    };
    for (label, command) in [
        ("A-", Cmd::TerminalFont(-1.0)),
        ("A+", Cmd::TerminalFont(1.0)),
    ] {
        let rect = Rect::from_min_size(Pos2::new(fx, footer.top()), Vec2::new(30.0, 24.0));
        if button(ui, &painter, rect, label, true) {
            cmds.push(command);
        }
        fx += 34.0;
    }
    let cursor_label = format!("Cursor: {}", terminal.appearance.cursor.label());
    let rect = Rect::from_min_size(Pos2::new(fx, footer.top()), Vec2::new(112.0, 24.0));
    if button(ui, &painter, rect, &cursor_label, true) {
        cmds.push(Cmd::TerminalCursor);
    }
    fx += 116.0;
    let colors_label = format!("Colours: {}", terminal.appearance.colors.label());
    let rect = Rect::from_min_size(Pos2::new(fx, footer.top()), Vec2::new(132.0, 24.0));
    if button(ui, &painter, rect, &colors_label, true) {
        cmds.push(Cmd::TerminalColors);
    }
    fx += 136.0;
    let opacity_label = format!("Opacity {:.0}%", terminal.appearance.opacity * 100.0);
    let rect = Rect::from_min_size(Pos2::new(fx, footer.top()), Vec2::new(104.0, 24.0));
    if button(ui, &painter, rect, &opacity_label, true) {
        cmds.push(Cmd::TerminalOpacity(if terminal.appearance.opacity > 0.8 { -0.1 } else { 0.1 }));
    }
    // Stop button on the right, only when a process is live.
    if terminal.busy() {
        let rect = Rect::from_min_size(Pos2::new(footer.right() - 84.0, footer.top()), Vec2::new(80.0, 24.0));
        let resp = ui.interact(rect, egui::Id::new("term-stop"), Sense::click());
        painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        if resp.hovered() {
            painter.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, error));
        }
        painter.text(rect.center(), Align2::CENTER_CENTER, "Stop", ty.regular(ty.caption), error);
        if resp.clicked() {
            cmds.push(Cmd::TerminalKill);
        }
        let tab = terminal.active();
        if let Some(running) = &tab.running {
            painter.text(Pos2::new(footer.right() - 92.0, footer.center().y), Align2::RIGHT_CENTER, format!("{:.0}s", running.elapsed().as_secs_f32()), ty.regular(ty.caption), dim);
        }
    } else if let Some(code) = terminal.active().last_exit {
        painter.text(Pos2::new(footer.right() - 4.0, footer.center().y), Align2::RIGHT_CENTER, format!("Last exit {code}"), ty.regular(ty.caption), if code == 0 { theme.colors.success() } else { error });
    }
    let _ = focus;
}
