//! Aether Display & Audio: displays, colour and power, PipeWire audio, mixing,
//! and the checks that explain what the hardware reported.
//!
//! The window reads [`crate::display_audio::DisplayAudio`]. Configuration
//! changes become an approval card before any command runs; volume, mute,
//! output selection and brightness run directly because they are reversible.
//! A new display layout shows a countdown card so an unreadable mode can be
//! undone without a monitor.

use crate::app::Cmd;
use crate::display_audio::{format_scale, Check, DiagStatus, DisplayAudio, LidAction, Placement, Section};
use crate::fonts::Type;
use crate::screens::settings::slider;
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::time::Instant;

const SCALE_PRESETS: [f64; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
const TIMEOUTS: [(u32, &str); 5] = [(60, "1 min"), (300, "5 min"), (600, "10 min"), (1800, "30 min"), (0, "Never")];
const RATES: [u32; 5] = [44_100, 48_000, 88_200, 96_000, 192_000];

pub fn draw(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));

    let sidebar_w = 196.0;
    let sidebar = Rect::from_min_size(body.min, Vec2::new(sidebar_w, body.height()));
    crate::materials::glass_tokens(&painter, theme, sidebar, 0.0, "glass-clear", true);
    painter.line_segment(
        [Pos2::new(sidebar.right(), sidebar.top()), Pos2::new(sidebar.right(), sidebar.bottom())],
        Stroke::new(1.0_f32, theme.colors.border_subtle()),
    );

    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 24.0),
        Align2::LEFT_TOP,
        "Aether Display",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 44.0),
        Align2::LEFT_TOP,
        "& Audio",
        ty.semibold(theme.typ().heading),
        theme.colors.text_secondary(),
    );
    let status = if !state.loaded {
        "reading this machine".to_string()
    } else if state.monitors.is_empty() {
        state.backend.label().to_string()
    } else {
        format!(
            "{} display{} · {}",
            state.monitors.len(),
            if state.monitors.len() == 1 { "" } else { "s" },
            state.volume_label()
        )
    };
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 68.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &status, ty.regular(ty.caption), sidebar_w - 30.0),
        ty.regular(ty.caption),
        theme.colors.success(),
    );

    let active = state.section;
    let mut y = sidebar.top() + 100.0;
    painter.text(Pos2::new(sidebar.left() + 18.0, y), Align2::LEFT_TOP, "HARDWARE", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 22.0;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 32.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("display-audio-nav", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let selected = *section == active;
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        if selected {
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(row.left() + 2.0, row.top() + 5.0), Vec2::new(2.5, 20.0)),
                theme.radii().xs,
                theme.colors.accent(),
            );
        }
        painter.text(
            Pos2::new(row.left() + 16.0, row.center().y),
            Align2::LEFT_CENTER,
            section.label(),
            ty.regular(ty.body),
            if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        let badge = match section {
            Section::Displays => {
                let count = state.monitors.iter().filter(|monitor| monitor.enabled).count();
                if count > 0 { count.to_string() } else { String::new() }
            }
            Section::Audio => {
                let count = state.sinks.len();
                if count > 0 { count.to_string() } else { String::new() }
            }
            Section::Diagnostics => {
                let failed = state.checks.iter().filter(|check| check.status == DiagStatus::Fail).count();
                if failed > 0 { failed.to_string() } else { String::new() }
            }
            _ => String::new(),
        };
        if !badge.is_empty() {
            let chip = Rect::from_min_size(Pos2::new(row.right() - 38.0, row.center().y - 8.0), Vec2::new(30.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
            painter.text(
                chip.center(),
                Align2::CENTER_CENTER,
                badge,
                ty.regular(ty.caption),
                if *section == Section::Diagnostics { theme.colors.warning() } else { theme.colors.text_secondary() },
            );
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            state.section = *section;
            state.notice = None;
            state.answer = None;
        }
    }

    let foot = Rect::from_min_size(Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 132.0), Vec2::new(sidebar_w - 24.0, 120.0));
    crate::materials::glass_tokens(&painter, theme, foot, theme.radii().component("card"), "glass-regular", false);
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 10.0), Align2::LEFT_TOP, "Backed by", ty.medium(ty.caption), theme.colors.text_tertiary());
    let display_line = if state.support.displays() { state.backend.label() } else { "no display service" };
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 28.0), Align2::LEFT_TOP, display_line, ty.regular(ty.meta), theme.colors.text_primary());
    let audio_line = if state.support.pactl { "PipeWire · pactl" } else { "no audio service" };
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 46.0), Align2::LEFT_TOP, audio_line, ty.regular(ty.meta), theme.colors.text_primary());
    for (index, line) in ["Changes ask first.", "Layouts revert unless kept.", "No hidden processing."].iter().enumerate() {
        painter.text(
            Pos2::new(foot.left() + 12.0, foot.top() + 68.0 + index as f32 * 16.0),
            Align2::LEFT_TOP,
            *line,
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 14.0));
    let mut top = content.top();
    let heading = painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    // The introduction starts under the heading at any text size.
    top = (top + 26.0).max(heading.bottom() + 4.0);
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.intro(), ty.regular(ty.body), theme.colors.text_secondary());
    top += 28.0;

    let refresh = Rect::from_min_size(Pos2::new(content.right() - 96.0, content.top() - 4.0), Vec2::new(96.0, 28.0));
    if small_button(ui, theme, ty, focus, refresh, if state.loading { "Reading…" } else { "Rescan" }, ButtonKind::Secondary) && !state.loading {
        state.refresh();
    }

    if let Some(notice) = state.notice.clone() {
        let banner = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 28.0));
        painter.rect_filled(banner, theme.radii().component("control"), theme.colors.surface(2));
        painter.text(
            Pos2::new(banner.left() + 10.0, banner.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &notice, ty.regular(ty.meta), banner.width() - 40.0),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let close = Rect::from_min_size(Pos2::new(banner.right() - 26.0, banner.center().y - 9.0), Vec2::new(20.0, 18.0));
        painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
        if click(ui, theme, focus, close, "display-audio-notice") {
            state.notice = None;
        }
        top += 36.0;
    }

    if state.pending.is_some() {
        top = approval_card(state, theme, ty, ui, &painter, content, top, focus) + 10.0;
    }
    if state.confirm.is_some() {
        top = confirm_card(state, theme, ty, ui, &painter, content, top, focus) + 10.0;
    }

    let area = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    match active {
        Section::Overview => overview(state, theme, ty, ui, area, focus, cmds),
        Section::Displays => displays(state, theme, ty, ui, area, focus),
        Section::Color => color(state, theme, ty, ui, area, focus, cmds),
        Section::Audio => audio(state, theme, ty, ui, area, focus),
        Section::Mixing => mixing(state, theme, ty, ui, area, focus),
        Section::Diagnostics => diagnostics(state, theme, ty, ui, area, focus),
    }
}

// ---------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------

fn approval_card(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, content: Rect, top: f32, focus: &mut Focus) -> f32 {
    let Some(pending) = state.pending.clone() else { return top };
    let rect = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 112.0));
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(2));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.accent().gamma_multiply(0.55)));
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, "APPROVAL NEEDED", ty.medium(ty.caption), theme.colors.accent());
    painter.text(
        Pos2::new(rect.left() + 14.0, rect.top() + 28.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(painter, &pending.title, ty.medium(ty.body), rect.width() - 30.0),
        ty.medium(ty.body),
        theme.colors.text_primary(),
    );
    for (index, line) in widgets::wrap_lines(painter, &pending.body, ty.regular(ty.caption), rect.width() - 30.0).into_iter().take(2).enumerate() {
        painter.text(
            Pos2::new(rect.left() + 14.0, rect.top() + 50.0 + index as f32 * 14.0),
            Align2::LEFT_TOP,
            line,
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
    }
    let apply = Rect::from_min_size(Pos2::new(rect.right() - 178.0, rect.bottom() - 30.0), Vec2::new(82.0, 24.0));
    if small_button(ui, theme, ty, focus, apply, "Apply", ButtonKind::Primary) {
        state.approve();
    }
    let cancel = Rect::from_min_size(Pos2::new(rect.right() - 88.0, rect.bottom() - 30.0), Vec2::new(76.0, 24.0));
    if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Ghost) {
        state.cancel_pending();
    }
    rect.bottom()
}

fn confirm_card(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, content: Rect, top: f32, focus: &mut Focus) -> f32 {
    let remaining = state.confirm_remaining(Instant::now());
    let rect = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 72.0));
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.warning().gamma_multiply(0.10));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.warning().gamma_multiply(0.55)));
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, "KEEP THIS DISPLAY LAYOUT?", ty.medium(ty.caption), theme.colors.warning());
    painter.text(
        Pos2::new(rect.left() + 14.0, rect.top() + 30.0),
        Align2::LEFT_TOP,
        format!("The previous layout returns in {remaining} s unless you keep this one."),
        ty.regular(ty.meta),
        theme.colors.text_primary(),
    );
    let keep = Rect::from_min_size(Pos2::new(rect.right() - 186.0, rect.bottom() - 30.0), Vec2::new(86.0, 24.0));
    if small_button(ui, theme, ty, focus, keep, "Keep", ButtonKind::Primary) {
        state.keep_settings();
    }
    let revert = Rect::from_min_size(Pos2::new(rect.right() - 92.0, rect.bottom() - 30.0), Vec2::new(82.0, 24.0));
    if small_button(ui, theme, ty, focus, revert, "Revert now", ButtonKind::Ghost) {
        state.revert_now();
    }
    rect.bottom()
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    scrolled(ui, area, 700.0, "display-audio-overview", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let hero = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 104.0));
        card(&p, theme, hero);
        p.text(
            Pos2::new(hero.left() + 16.0, hero.top() + 12.0),
            Align2::LEFT_TOP,
            if state.monitors.is_empty() { "No display reported" } else { "Displays and audio" },
            ty.semibold(theme.typ().heading),
            theme.colors.text_primary(),
        );
        let display_text = if state.monitors.is_empty() {
            "No display service answered.".to_string()
        } else {
            state
                .monitors
                .iter()
                .map(|monitor| format!("{} {} @ {:.0} Hz · {}", monitor.connector, monitor.resolution(), monitor.refresh(), format_scale(monitor.scale)))
                .collect::<Vec<_>>()
                .join("  ·  ")
        };
        p.text(
            Pos2::new(hero.left() + 16.0, hero.top() + 38.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &display_text, ty.regular(ty.meta), hero.width() - 340.0),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let output = state.default_sink().map(|sink| format!("{} · {}%{}", sink.label(), sink.volume, if sink.muted { " muted" } else { "" }));
        p.text(
            Pos2::new(hero.right() - 16.0, hero.top() + 16.0),
            Align2::RIGHT_TOP,
            output.clone().unwrap_or_else(|| "No audio output".into()),
            ty.medium(ty.meta),
            if output.is_some() { theme.colors.text_primary() } else { theme.colors.text_tertiary() },
        );
        if !state.last_verified.is_empty() {
            p.text(
                Pos2::new(hero.right() - 16.0, hero.top() + 64.0),
                Align2::RIGHT_TOP,
                widgets::ellipsis(&p, &format!("Verified: {}", state.last_verified), ty.regular(ty.caption), hero.width() * 0.55),
                ty.regular(ty.caption),
                theme.colors.success(),
            );
        }
        let open = Rect::from_min_size(Pos2::new(hero.left() + 16.0, hero.bottom() - 26.0), Vec2::new(112.0, 22.0));
        if small_button(ui, theme, ty, focus, open, "Open layout", ButtonKind::Ghost) {
            state.section = Section::Displays;
        }
        let mix = Rect::from_min_size(Pos2::new(hero.left() + 134.0, hero.bottom() - 26.0), Vec2::new(104.0, 22.0));
        if small_button(ui, theme, ty, focus, mix, "Open mixing", ButtonKind::Ghost) {
            state.section = Section::Mixing;
        }
        y += 116.0;

        // Quick controls.
        let quick = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 196.0));
        card(&p, theme, quick);
        p.text(Pos2::new(quick.left() + 14.0, quick.top() + 9.0), Align2::LEFT_TOP, "QUICK CONTROLS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(quick.right() - 14.0, quick.top() + 9.0),
            Align2::RIGHT_TOP,
            "Reversible changes apply immediately",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let mut line = quick.top() + 36.0;
        let half = (quick.width() - 42.0) / 2.0;
        // Brightness.
        p.text(Pos2::new(quick.left() + 14.0, line), Align2::LEFT_TOP, "Brightness", ty.medium(ty.meta), theme.colors.text_primary());
        p.text(
            Pos2::new(quick.left() + 14.0 + half, line),
            Align2::RIGHT_TOP,
            state.brightness_label(),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        if state.support.brightness {
            let track = Rect::from_min_size(Pos2::new(quick.left() + 14.0, line + 24.0), Vec2::new(half, 4.0));
            if let Some(value) = slider(ui, theme, focus, "brightness", track, state.brightness.unwrap_or(50) as f32 / 100.0) {
                state.preview_brightness((value * 100.0).round() as u8);
                if ui.input(|input| input.pointer.any_released()) {
                    state.commit_brightness();
                }
            }
        } else {
            p.text(Pos2::new(quick.left() + 14.0, line + 18.0), Align2::LEFT_TOP, "Brightness can't be changed here", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        // Volume.
        p.text(Pos2::new(quick.left() + 28.0 + half, line), Align2::LEFT_TOP, "Output volume", ty.medium(ty.meta), theme.colors.text_primary());
        p.text(
            Pos2::new(quick.right() - 14.0, line),
            Align2::RIGHT_TOP,
            state.volume_label(),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        if state.support.pactl {
            let track = Rect::from_min_size(Pos2::new(quick.left() + 28.0 + half, line + 24.0), Vec2::new(half, 4.0));
            if let Some(value) = slider(ui, theme, focus, "volume", track, state.default_sink().map(|sink| sink.volume as f32 / 100.0).unwrap_or(0.5)) {
                state.preview_volume((value * 100.0).round() as u8);
                if ui.input(|input| input.pointer.any_released()) {
                    state.commit_volume();
                }
            }
        } else {
            p.text(Pos2::new(quick.left() + 28.0 + half, line + 18.0), Align2::LEFT_TOP, "No audio service", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        line += 54.0;
        divider(&p, theme, quick.left() + 14.0, quick.right() - 14.0, line);
        line += 12.0;
        // Output selection and night light.
        p.text(Pos2::new(quick.left() + 14.0, line + 5.0), Align2::LEFT_TOP, "Output", ty.medium(ty.meta), theme.colors.text_primary());
        let output_name = state.default_sink().map(|sink| sink.label()).unwrap_or_else(|| "none".into());
        let cycle = Rect::from_min_size(Pos2::new(quick.left() + 70.0, line), Vec2::new(half - 56.0, 24.0));
        if small_button(ui, theme, ty, focus, cycle, &widgets::ellipsis(&p, &output_name, ty.regular(ty.meta), cycle.width() - 16.0), ButtonKind::Secondary) {
            state.next_sink();
        }
        if state.sinks.iter().any(|sink| sink.bluetooth && sink.default) {
            p.text(Pos2::new(quick.left() + 14.0, line + 28.0), Align2::LEFT_TOP, "Bluetooth audio", ty.regular(ty.caption), theme.colors.success());
        }
        let night = Rect::from_min_size(Pos2::new(quick.right() - 50.0, line - 2.0), Vec2::new(36.0, 20.0));
        let sw = widgets::put(ui, night, |ui| widgets::switch(ui, theme, focus, state.night_light, "da-night"));
        if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(night)) {
            cmds.push(Cmd::ToggleNightLight);
        }
        p.text(Pos2::new(quick.right() - 58.0, line + 3.0), Align2::RIGHT_TOP, "Night light", ty.medium(ty.meta), theme.colors.text_primary());
        p.text(Pos2::new(quick.right() - 14.0, line + 28.0), Align2::RIGHT_TOP, "Display-wide colour temperature", ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 208.0;

        // Audio devices at a glance.
        let list = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 104.0));
        card(&p, theme, list);
        p.text(Pos2::new(list.left() + 14.0, list.top() + 9.0), Align2::LEFT_TOP, "OUTPUTS", ty.medium(ty.caption), theme.colors.text_tertiary());
        if state.sinks.is_empty() {
            p.text(Pos2::new(list.left() + 14.0, list.top() + 32.0), Align2::LEFT_TOP, "PipeWire reports no output.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        for (index, sink) in state.sinks.iter().take(2).enumerate() {
            let row = list.top() + 28.0 + index as f32 * 32.0;
            p.circle_filled(Pos2::new(list.left() + 18.0, row + 7.0), 3.5, if sink.default { theme.colors.accent() } else { theme.colors.surface(3) });
            p.text(Pos2::new(list.left() + 28.0, row), Align2::LEFT_TOP, widgets::ellipsis(&p, &sink.label(), ty.regular(ty.meta), list.width() - 200.0), ty.regular(ty.meta), theme.colors.text_primary());
            p.text(
                Pos2::new(list.right() - 14.0, row),
                Align2::RIGHT_TOP,
                format!("{}% · {} ch · {} Hz", sink.volume, sink.channels, sink.rate),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += 116.0;

        let _ = ask_card(state, theme, ty, ui, area, y, focus);
    });
}

fn ask_card(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, y: f32, focus: &mut Focus) -> f32 {
    let p = ui.painter().clone();
    let mut height = 92.0;
    if state.answer.is_some() {
        height += 74.0;
    }
    let ask = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), height));
    card(&p, theme, ask);
    p.text(Pos2::new(ask.left() + 14.0, ask.top() + 9.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
    p.text(
        Pos2::new(ask.left() + 82.0, ask.top() + 9.0),
        Align2::LEFT_TOP,
        "Ask for a display or audio change. Nothing is changed without approval.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let field = Rect::from_min_size(Pos2::new(ask.left() + 14.0, ask.top() + 30.0), Vec2::new(ask.width() - 136.0, 26.0));
    p.rect_filled(field, theme.radii().component("control"), theme.colors.surface(2));
    p.rect_stroke(field, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
    let text_rect = field.shrink2(Vec2::new(8.0, 3.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let edit = child.add(
        egui::TextEdit::singleline(&mut state.ask)
            .hint_text("Switch to my external monitor, or use my headphones")
            .font(ty.regular(ty.meta))
            .frame(false)
            .desired_width(text_rect.width())
            .margin(Vec2::new(0.0, 2.0)),
    );
    if edit.has_focus() {
        widgets::focus_ring(&p, theme, field);
    }
    if edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        state.ask();
    }
    let go = Rect::from_min_size(Pos2::new(ask.right() - 112.0, ask.top() + 30.0), Vec2::new(98.0, 26.0));
    if small_button(ui, theme, ty, focus, go, "Ask Aether", ButtonKind::Primary) {
        state.ask();
    }
    if let Some(answer) = state.answer.clone() {
        p.text(
            Pos2::new(ask.left() + 14.0, ask.top() + 66.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &answer.headline, ty.medium(ty.meta), ask.width() - 150.0),
            ty.medium(ty.meta),
            theme.colors.text_primary(),
        );
        let body = widgets::wrap_lines(&p, &answer.body, ty.regular(ty.caption), ask.width() - 170.0);
        if let Some(line) = body.first() {
            p.text(Pos2::new(ask.left() + 14.0, ask.top() + 84.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        if answer.change.is_some() {
            let review = Rect::from_min_size(Pos2::new(ask.right() - 116.0, ask.bottom() - 32.0), Vec2::new(102.0, 24.0));
            if small_button(ui, theme, ty, focus, review, "Review change", ButtonKind::Secondary) {
                state.accept_answer_change();
            }
        }
    }
    ask.bottom()
}

// ---------------------------------------------------------------------------
// Displays
// ---------------------------------------------------------------------------

fn displays(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    if !state.support.displays() {
        scrolled(ui, area, 220.0, "display-no-service", |ui, area| {
            let p = ui.painter().clone();
            let rect = Rect::from_min_size(Pos2::new(area.left(), area.top()), Vec2::new(area.width(), 150.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 16.0, rect.top() + 14.0), Align2::LEFT_TOP, "No display service answered", ty.medium(ty.body), theme.colors.text_primary());
            for (index, line) in [
                "Aether reads wlr-randr on wlroots Wayland and xrandr on X11.",
                "Neither command answered, so no monitor is listed and every layout change is refused.",
                "Install the compositor's display tool and rescan; nothing is guessed meanwhile.",
            ]
            .iter()
            .enumerate()
            {
                p.text(Pos2::new(rect.left() + 16.0, rect.top() + 44.0 + index as f32 * 22.0), Align2::LEFT_TOP, *line, ty.regular(ty.meta), theme.colors.text_secondary());
            }
        });
        return;
    }
    scrolled(ui, area, 760.0, "display-layout", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        if !state.saved.is_empty() {
            let saved = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0));
            card(&p, theme, saved);
            p.text(Pos2::new(saved.left() + 14.0, saved.top() + 9.0), Align2::LEFT_TOP, "SAVED LAYOUT", ty.medium(ty.caption), theme.colors.text_tertiary());
            let text = state
                .saved
                .iter()
                .map(|config| config.summary())
                .collect::<Vec<_>>()
                .join("  ·  ");
            p.text(
                Pos2::new(saved.left() + 14.0, saved.top() + 28.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, &text, ty.regular(ty.caption), saved.width() - 220.0),
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            let apply = Rect::from_min_size(Pos2::new(saved.right() - 116.0, saved.center().y - 12.0), Vec2::new(102.0, 24.0));
            if small_button(ui, theme, ty, focus, apply, "Apply saved", ButtonKind::Secondary) {
                state.apply_saved();
            }
            y += 74.0;
        }

        let connectors: Vec<String> = state.monitors.iter().map(|monitor| monitor.connector.clone()).collect();
        for connector in connectors {
            let Some(monitor) = state.monitor(&connector).cloned() else { continue };
            let Some(config) = state.draft_for(&connector).cloned() else { continue };
            let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 178.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, monitor.connector.clone(), ty.semibold(ty.body), theme.colors.text_primary());
            p.text(
                Pos2::new(rect.left() + 14.0 + p.layout_no_wrap(monitor.connector.clone(), ty.semibold(ty.body), egui::Color32::WHITE).size().x + 10.0, rect.top() + 13.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, &format!("{} {}", monitor.make, monitor.model), ty.regular(ty.caption), rect.width() * 0.4),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            if monitor.primary {
                chip(&p, theme, ty, Rect::from_min_size(Pos2::new(rect.right() - 190.0, rect.top() + 10.0), Vec2::new(58.0, 18.0)), "Primary", true);
            }
            if !monitor.enabled || !config.enabled {
                chip(&p, theme, ty, Rect::from_min_size(Pos2::new(rect.right() - 124.0, rect.top() + 10.0), Vec2::new(46.0, 18.0)), "Off", false);
            }
            let switch_rect = Rect::from_min_size(Pos2::new(rect.right() - 48.0, rect.top() + 8.0), Vec2::new(36.0, 20.0));
            let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, config.enabled, &format!("enable-{connector}")));
            if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(switch_rect)) {
                state.set_enabled(&connector, !config.enabled);
            }

            let mut row = rect.top() + 40.0;
            p.text(Pos2::new(rect.left() + 14.0, row), Align2::LEFT_TOP, "Resolution", ty.regular(ty.caption), theme.colors.text_tertiary());
            let resolutions = monitor.resolutions();
            let mut x = rect.left() + 78.0;
            for resolution in resolutions.iter().take(4) {
                let label = resolution.replace('x', "×");
                let w = 78.0;
                if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, row - 5.0), Vec2::new(w, 24.0)), &format!("res-{connector}-{resolution}"), &label, *resolution == config.mode) {
                    let refresh = monitor.refreshes(resolution).first().copied().unwrap_or(config.refresh);
                    state.set_mode(&connector, resolution, refresh);
                }
                x += w + 6.0;
            }
            if resolutions.len() > 4 {
                p.text(Pos2::new(x, row), Align2::LEFT_TOP, format!("+{}", resolutions.len() - 4), ty.regular(ty.caption), theme.colors.text_tertiary());
            }
            row += 28.0;
            p.text(Pos2::new(rect.left() + 14.0, row), Align2::LEFT_TOP, "Refresh", ty.regular(ty.caption), theme.colors.text_tertiary());
            let rates = monitor.refreshes(&config.mode);
            let mut x = rect.left() + 78.0;
            for rate in rates.iter().take(4) {
                let label = format!("{rate:.0} Hz");
                if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, row - 5.0), Vec2::new(72.0, 24.0)), &format!("rate-{connector}-{rate}"), &label, (rate - config.refresh).abs() < 0.05) {
                    state.set_mode(&connector, &config.mode, *rate);
                }
                x += 78.0;
            }
            row += 28.0;
            p.text(Pos2::new(rect.left() + 14.0, row), Align2::LEFT_TOP, "Scale", ty.regular(ty.caption), theme.colors.text_tertiary());
            if state.support.fractional_scale() {
                let mut x = rect.left() + 78.0;
                for scale in SCALE_PRESETS {
                    if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, row - 5.0), Vec2::new(52.0, 24.0)), &format!("scale-{connector}-{scale}"), &format_scale(scale), (scale - config.scale).abs() < 0.001) {
                        state.set_scale(&connector, scale);
                    }
                    x += 58.0;
                }
            } else {
                p.text(
                    Pos2::new(rect.left() + 78.0, row - 2.0),
                    Align2::LEFT_TOP,
                    format!("{} · this interface reports no per-output scale", format_scale(config.scale)),
                    ty.regular(ty.meta),
                    theme.colors.text_secondary(),
                );
            }
            let orientation = Rect::from_min_size(Pos2::new(rect.right() - 116.0, row - 5.0), Vec2::new(102.0, 24.0));
            if small_button(ui, theme, ty, focus, orientation, &format!("Turn · {}", config.transform.label()), ButtonKind::Secondary) {
                state.set_transform(&connector, config.transform.next());
            }
            row += 26.0;
            p.text(Pos2::new(rect.left() + 14.0, row), Align2::LEFT_TOP, "Place", ty.regular(ty.caption), theme.colors.text_tertiary());
            let mut x = rect.left() + 78.0;
            for placement in Placement::ALL {
                if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, row - 5.0), Vec2::new(54.0, 24.0)), &format!("place-{connector}-{}", placement.label()), placement.label(), false) {
                    state.place(&connector, placement);
                }
                x += 56.0;
            }
            p.text(
                Pos2::new(rect.right() - 14.0, row - 2.0),
                Align2::RIGHT_TOP,
                format!("x {} · y {}", config.x, config.y),
                ty.mono(ty.caption),
                theme.colors.text_tertiary(),
            );
            let vrr = Rect::from_min_size(Pos2::new(rect.right() - 48.0, rect.top() + 144.0), Vec2::new(36.0, 20.0));
            if let Some(on) = config.vrr {
                let sw = widgets::put(ui, vrr, |ui| widgets::switch(ui, theme, focus, on, &format!("vrr-{connector}")));
                if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(vrr)) {
                    state.set_vrr(&connector, !on);
                }
                p.text(Pos2::new(rect.right() - 58.0, rect.top() + 147.0), Align2::RIGHT_TOP, "Variable refresh", ty.regular(ty.caption), theme.colors.text_secondary());
            } else {
                p.text(Pos2::new(rect.right() - 14.0, rect.top() + 147.0), Align2::RIGHT_TOP, "VRR not reported", ty.regular(ty.caption), theme.colors.text_tertiary());
            }
            let hdr = match monitor.hdr {
                Some(true) => "HDR reported on",
                Some(false) => "HDR reported off",
                None => "HDR not reported",
            };
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 147.0), Align2::LEFT_TOP, hdr, ty.regular(ty.caption), theme.colors.text_tertiary());
            if monitor.hdr.is_none() {
                p.text(
                    Pos2::new(rect.left() + 128.0, rect.top() + 147.0),
                    Align2::LEFT_TOP,
                    "· no portable switch here, so none is shown",
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
            y += 188.0;
        }

        // Apply bar.
        let bar = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 58.0));
        card(&p, theme, bar);
        let changed = state.layout_changed();
        p.text(
            Pos2::new(bar.left() + 14.0, bar.top() + 8.0),
            Align2::LEFT_TOP,
            if changed { "Unsaved layout changes" } else { "This matches the layout the compositor reports." },
            ty.medium(ty.meta),
            if changed { theme.colors.warning() } else { theme.colors.text_secondary() },
        );
        p.text(
            Pos2::new(bar.left() + 14.0, bar.top() + 27.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &state.layout_summary(), ty.regular(ty.caption), bar.width() - 380.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let apply = Rect::from_min_size(Pos2::new(bar.right() - 194.0, bar.center().y - 13.0), Vec2::new(96.0, 26.0));
        if small_button(ui, theme, ty, focus, apply, "Apply layout", ButtonKind::Primary) && changed {
            state.request(crate::display_audio::Change::Display(state.draft.clone()));
        }
        let reset = Rect::from_min_size(Pos2::new(bar.right() - 92.0, bar.center().y - 13.0), Vec2::new(82.0, 26.0));
        if small_button(ui, theme, ty, focus, reset, "Reset", ButtonKind::Ghost) {
            state.reset_layout();
        }
        let save = Rect::from_min_size(Pos2::new(bar.right() - 330.0, bar.center().y - 12.0), Vec2::new(128.0, 24.0));
        if small_button(ui, theme, ty, focus, save, "Save current", ButtonKind::Ghost) {
            state.save_current_layout();
        }
    });
    let _ = focus;
}

// ---------------------------------------------------------------------------
// Color & power
// ---------------------------------------------------------------------------

fn color(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    scrolled(ui, area, 720.0, "display-color", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let bright = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 82.0));
        card(&p, theme, bright);
        p.text(Pos2::new(bright.left() + 14.0, bright.top() + 10.0), Align2::LEFT_TOP, "Brightness", ty.medium(ty.body), theme.colors.text_primary());
        p.text(Pos2::new(bright.right() - 14.0, bright.top() + 10.0), Align2::RIGHT_TOP, state.brightness_label(), ty.medium(ty.body), theme.colors.text_secondary());
        if state.support.brightness {
            let track = Rect::from_min_size(Pos2::new(bright.left() + 14.0, bright.top() + 48.0), Vec2::new(bright.width() - 28.0, 4.0));
            if let Some(value) = slider(ui, theme, focus, "color-brightness", track, state.brightness.unwrap_or(50) as f32 / 100.0) {
                state.preview_brightness((value * 100.0).round() as u8);
                if ui.input(|input| input.pointer.any_released()) {
                    state.commit_brightness();
                }
            }
            p.text(Pos2::new(bright.left() + 14.0, bright.top() + 58.0), Align2::LEFT_TOP, "Screen brightness. Night light is separate.", ty.regular(ty.caption), theme.colors.text_tertiary());
        } else {
            p.text(Pos2::new(bright.left() + 14.0, bright.top() + 40.0), Align2::LEFT_TOP, "This screen's brightness can't be changed from AetherOS.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        y += 94.0;

        let night = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 66.0));
        card(&p, theme, night);
        p.text(Pos2::new(night.left() + 14.0, night.top() + 10.0), Align2::LEFT_TOP, "Night light", ty.medium(ty.body), theme.colors.text_primary());
        p.text(
            Pos2::new(night.left() + 14.0, night.top() + 32.0),
            Align2::LEFT_TOP,
            "Changes colour temperature across the whole display, including other application windows.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let sw_rect = Rect::from_min_size(Pos2::new(night.right() - 50.0, night.top() + 10.0), Vec2::new(36.0, 20.0));
        let sw = widgets::put(ui, sw_rect, |ui| widgets::switch(ui, theme, focus, state.night_light, "color-night"));
        if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(sw_rect)) {
            cmds.push(Cmd::ToggleNightLight);
        }
        y += 78.0;

        let ambient = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 66.0));
        card(&p, theme, ambient);
        p.text(Pos2::new(ambient.left() + 14.0, ambient.top() + 10.0), Align2::LEFT_TOP, "Adaptive brightness", ty.medium(ty.body), theme.colors.text_primary());
        if state.support.ambient_sensor && state.support.gsettings {
            p.text(Pos2::new(ambient.left() + 14.0, ambient.top() + 32.0), Align2::LEFT_TOP, "Uses the desktop's power schema and the ambient light sensor it already reads.", ty.regular(ty.caption), theme.colors.text_tertiary());
            let sw_rect = Rect::from_min_size(Pos2::new(ambient.right() - 50.0, ambient.top() + 10.0), Vec2::new(36.0, 20.0));
            let sw = widgets::put(ui, sw_rect, |ui| widgets::switch(ui, theme, focus, state.ambient, "color-ambient"));
            if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(sw_rect)) {
                state.set_adaptive_brightness(!state.ambient);
            }
        } else {
            p.text(
                Pos2::new(ambient.left() + 14.0, ambient.top() + 32.0),
                Align2::LEFT_TOP,
                "No ambient light sensor and power schema are both available, so the control is not shown.",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += 78.0;

        let icc = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 132.0));
        card(&p, theme, icc);
        p.text(Pos2::new(icc.left() + 14.0, icc.top() + 9.0), Align2::LEFT_TOP, "COLOUR PROFILES · ICC", ty.medium(ty.caption), theme.colors.text_tertiary());
        if !state.support.colord {
            p.text(Pos2::new(icc.left() + 14.0, icc.top() + 34.0), Align2::LEFT_TOP, "colord is not available, so no ICC profile can be read or assigned.", ty.regular(ty.meta), theme.colors.text_secondary());
        } else if state.color_devices.is_empty() {
            p.text(Pos2::new(icc.left() + 14.0, icc.top() + 34.0), Align2::LEFT_TOP, "colord reports no display device.", ty.regular(ty.meta), theme.colors.text_secondary());
        } else {
            let devices = state.color_devices.clone();
            let profiles = state.icc_profiles.clone();
            for (index, device) in devices.iter().take(2).enumerate() {
                let row = icc.top() + 30.0 + index as f32 * 46.0;
                let current = profiles.iter().find(|profile| profile.id == device.profile_id).map(|profile| profile.title.clone()).unwrap_or_else(|| "no profile".into());
                p.text(Pos2::new(icc.left() + 14.0, row), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("{} · {}", device.model, current), ty.regular(ty.meta), 280.0), ty.regular(ty.meta), theme.colors.text_primary());
                let mut x = icc.left() + 310.0;
                for profile in profiles.iter().take(3) {
                    let active = profile.id == device.profile_id;
                    if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, row - 5.0), Vec2::new(94.0, 24.0)), &format!("icc-{}-{}", device.id, profile.id), &profile.title, active) && !active {
                        state.apply_icc(&device.id, &profile.id, &profile.title);
                    }
                    x += 100.0;
                }
            }
        }
        y += 144.0;

        let timeout = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0));
        card(&p, theme, timeout);
        p.text(Pos2::new(timeout.left() + 14.0, timeout.top() + 10.0), Align2::LEFT_TOP, "Screen timeout", ty.medium(ty.body), theme.colors.text_primary());
        if state.support.gsettings {
            let mut x = timeout.left() + 152.0;
            for (seconds, label) in TIMEOUTS {
                if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, timeout.top() + 8.0), Vec2::new(64.0, 24.0)), &format!("timeout-{seconds}"), label, state.screen_timeout == Some(seconds)) {
                    state.set_screen_timeout(seconds);
                }
                x += 68.0;
            }
            p.text(Pos2::new(timeout.left() + 14.0, timeout.top() + 38.0), Align2::LEFT_TOP, "Written to the desktop's idle-delay key.", ty.regular(ty.caption), theme.colors.text_tertiary());
        } else {
            p.text(Pos2::new(timeout.left() + 14.0, timeout.top() + 34.0), Align2::LEFT_TOP, "This desktop does not expose its idle setting through GSettings.", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 74.0;

        let lid = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0));
        card(&p, theme, lid);
        p.text(Pos2::new(lid.left() + 14.0, lid.top() + 10.0), Align2::LEFT_TOP, "Laptop lid", ty.medium(ty.body), theme.colors.text_primary());
        if state.support.gsettings {
            let mut x = lid.left() + 152.0;
            for action in LidAction::ALL {
                if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, lid.top() + 8.0), Vec2::new(88.0, 24.0)), &format!("lid-{}", action.key()), action.label(), state.lid == Some(action)) {
                    state.set_lid(action);
                }
                x += 92.0;
            }
            p.text(Pos2::new(lid.left() + 14.0, lid.top() + 38.0), Align2::LEFT_TOP, "Both AC and battery actions are written; firmware policy can override them.", ty.regular(ty.caption), theme.colors.text_tertiary());
        } else {
            p.text(Pos2::new(lid.left() + 14.0, lid.top() + 34.0), Align2::LEFT_TOP, "No session power schema is available on this desktop.", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
    });
}

// ---------------------------------------------------------------------------
// Audio
// ---------------------------------------------------------------------------

fn audio(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    if !state.support.pactl {
        scrolled(ui, area, 200.0, "audio-no-service", |ui, area| {
            let p = ui.painter().clone();
            let rect = Rect::from_min_size(Pos2::new(area.left(), area.top()), Vec2::new(area.width(), 146.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 16.0, rect.top() + 14.0), Align2::LEFT_TOP, "PipeWire did not answer", ty.medium(ty.body), theme.colors.text_primary());
            for (index, line) in [
                "Aether reads PipeWire through its PulseAudio-compatible interface: pactl.",
                "No sink, source or card is listed, because none was reported.",
                "Install pipewire-pulse (usually part of PipeWire) and rescan; nothing is guessed.",
            ]
            .iter()
            .enumerate()
            {
                p.text(Pos2::new(rect.left() + 16.0, rect.top() + 44.0 + index as f32 * 22.0), Align2::LEFT_TOP, *line, ty.regular(ty.meta), theme.colors.text_secondary());
            }
        });
        return;
    }
    scrolled(ui, area, 760.0, "display-audio-outputs", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let outs = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0 + state.sinks.len().min(4) as f32 * 40.0));
        card(&p, theme, outs);
        p.text(Pos2::new(outs.left() + 14.0, outs.top() + 9.0), Align2::LEFT_TOP, "OUTPUTS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(outs.right() - 14.0, outs.top() + 9.0), Align2::RIGHT_TOP, "Click a device to use it for new audio", ty.regular(ty.caption), theme.colors.text_tertiary());
        if state.sinks.is_empty() {
            p.text(Pos2::new(outs.left() + 14.0, outs.top() + 34.0), Align2::LEFT_TOP, "No output is reported.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        let sinks = state.sinks.clone();
        for (index, sink) in sinks.iter().take(4).enumerate() {
            let row = Rect::from_min_size(Pos2::new(outs.left() + 8.0, outs.top() + 28.0 + index as f32 * 40.0), Vec2::new(outs.width() - 16.0, 36.0));
            if click(ui, theme, focus, row, &format!("sink-{}", sink.id)) && !sink.default {
                state.set_default_sink(sink.id);
            }
            p.circle_filled(Pos2::new(row.left() + 12.0, row.center().y), 4.0, if sink.default { theme.colors.accent() } else { theme.colors.surface(3) });
            p.text(Pos2::new(row.left() + 26.0, row.top() + 7.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &sink.label(), ty.regular(ty.meta), row.width() - 300.0), ty.regular(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 26.0, row.top() + 22.0), Align2::LEFT_TOP, if sink.bluetooth { "Bluetooth" } else if sink.default { "Default output" } else { "Available" }, ty.regular(ty.caption), if sink.bluetooth { theme.colors.success() } else { theme.colors.text_tertiary() });
            p.text(Pos2::new(row.right() - 132.0, row.top() + 8.0), Align2::RIGHT_TOP, format!("{}%", sink.volume), ty.medium(ty.meta), theme.colors.text_secondary());
            let mute = Rect::from_min_size(Pos2::new(row.right() - 112.0, row.top() + 7.0), Vec2::new(46.0, 22.0));
            if small_button(ui, theme, ty, focus, mute, if sink.muted { "Muted" } else { "Mute" }, ButtonKind::Ghost) && sink.default {
                state.toggle_mute();
            }
        }
        y += outs.height() + 12.0;

        let ins = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0 + state.sources.len().min(3) as f32 * 40.0));
        card(&p, theme, ins);
        p.text(Pos2::new(ins.left() + 14.0, ins.top() + 9.0), Align2::LEFT_TOP, "INPUTS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(ins.right() - 14.0, ins.top() + 9.0), Align2::RIGHT_TOP, "New recordings use the dot", ty.regular(ty.caption), theme.colors.text_tertiary());
        if state.sources.is_empty() {
            p.text(Pos2::new(ins.left() + 14.0, ins.top() + 34.0), Align2::LEFT_TOP, "No input is reported.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        let sources = state.sources.clone();
        for (index, source) in sources.iter().take(3).enumerate() {
            let row = Rect::from_min_size(Pos2::new(ins.left() + 8.0, ins.top() + 28.0 + index as f32 * 40.0), Vec2::new(ins.width() - 16.0, 36.0));
            if click(ui, theme, focus, row, &format!("source-{}", source.id)) && !source.default {
                state.set_default_source(source.id);
            }
            p.circle_filled(Pos2::new(row.left() + 12.0, row.center().y), 4.0, if source.default { theme.colors.accent() } else { theme.colors.surface(3) });
            p.text(Pos2::new(row.left() + 26.0, row.top() + 7.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &source.label(), ty.regular(ty.meta), row.width() - 290.0), ty.regular(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 26.0, row.top() + 22.0), Align2::LEFT_TOP, if source.noise_suppressed { "Noise-suppressed source" } else if source.default { "Default input" } else { "Available" }, ty.regular(ty.caption), if source.noise_suppressed { theme.colors.accent() } else { theme.colors.text_tertiary() });
            p.text(Pos2::new(row.right() - 14.0, row.top() + 8.0), Align2::RIGHT_TOP, format!("{}%", source.volume), ty.medium(ty.meta), theme.colors.text_secondary());
        }
        y += ins.height() + 12.0;

        let vol = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 108.0));
        card(&p, theme, vol);
        p.text(Pos2::new(vol.left() + 14.0, vol.top() + 9.0), Align2::LEFT_TOP, "OUTPUT LEVEL", ty.medium(ty.caption), theme.colors.text_tertiary());
        if let Some(sink) = state.default_sink().cloned() {
            p.text(Pos2::new(vol.left() + 14.0, vol.top() + 30.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &sink.label(), ty.medium(ty.body), vol.width() - 120.0), ty.medium(ty.body), theme.colors.text_primary());
            p.text(Pos2::new(vol.right() - 14.0, vol.top() + 30.0), Align2::RIGHT_TOP, format!("{}%", sink.volume), ty.medium(ty.body), theme.colors.text_secondary());
            let track = Rect::from_min_size(Pos2::new(vol.left() + 14.0, vol.top() + 62.0), Vec2::new(vol.width() - 150.0, 4.0));
            if let Some(value) = slider(ui, theme, focus, "audio-level", track, sink.volume as f32 / 100.0) {
                state.preview_volume((value * 100.0).round() as u8);
                if ui.input(|input| input.pointer.any_released()) {
                    state.commit_volume();
                }
            }
            let mute = Rect::from_min_size(Pos2::new(vol.right() - 124.0, vol.top() + 52.0), Vec2::new(52.0, 24.0));
            if small_button(ui, theme, ty, focus, mute, if sink.muted { "Unmute" } else { "Mute" }, ButtonKind::Secondary) {
                state.toggle_mute();
            }
            let tone = Rect::from_min_size(Pos2::new(vol.right() - 66.0, vol.top() + 52.0), Vec2::new(52.0, 24.0));
            if small_button(ui, theme, ty, focus, tone, if state.testing_speaker { "…" } else { "Test" }, ButtonKind::Ghost) {
                state.test_speaker();
            }
            p.text(Pos2::new(vol.left() + 14.0, vol.top() + 84.0), Align2::LEFT_TOP, "Device level; per-application levels stay separate.", ty.regular(ty.caption), theme.colors.text_tertiary());
        } else {
            p.text(Pos2::new(vol.left() + 14.0, vol.top() + 38.0), Align2::LEFT_TOP, "No default output is reported.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        y += 120.0;

        let profiles = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 86.0 + state.cards.iter().take(2).count() as f32 * 46.0));
        card(&p, theme, profiles);
        p.text(Pos2::new(profiles.left() + 14.0, profiles.top() + 9.0), Align2::LEFT_TOP, "DEVICE PROFILES", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(profiles.right() - 14.0, profiles.top() + 9.0), Align2::RIGHT_TOP, "Profiles change connector layout, channels and rates", ty.regular(ty.caption), theme.colors.text_tertiary());
        if state.cards.is_empty() {
            p.text(Pos2::new(profiles.left() + 14.0, profiles.top() + 34.0), Align2::LEFT_TOP, "No card is reported.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        let card_list = state.cards.clone();
        for (index, card) in card_list.iter().take(2).enumerate() {
            let row = profiles.top() + 32.0 + index as f32 * 46.0;
            let active = card.current().map(|profile| profile.description.clone()).unwrap_or_else(|| card.active_profile.clone());
            p.text(Pos2::new(profiles.left() + 14.0, row), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("{} · {}", card.description, active), ty.regular(ty.meta), 280.0), ty.regular(ty.meta), theme.colors.text_primary());
            let mut x = profiles.left() + 310.0;
            for profile in card.profiles.iter().filter(|profile| profile.available).take(2) {
                let selected = profile.active;
                if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, row - 5.0), Vec2::new(170.0, 24.0)), &format!("profile-{}-{}", card.name, profile.name), &widgets::ellipsis(&p, &profile.description, ty.regular(ty.caption), 162.0), selected) && !selected {
                    state.set_card_profile(&card.name, &profile.name);
                }
                x += 176.0;
            }
        }
        y += profiles.height() + 12.0;

        if !state.paired.is_empty() {
            let bt = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 54.0 + state.paired.len().min(3) as f32 * 30.0));
            card(&p, theme, bt);
            p.text(Pos2::new(bt.left() + 14.0, bt.top() + 9.0), Align2::LEFT_TOP, "BLUETOOTH AUDIO", ty.medium(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(bt.right() - 14.0, bt.top() + 9.0), Align2::RIGHT_TOP, "Audio devices appear as outputs above", ty.regular(ty.caption), theme.colors.text_tertiary());
            let paired = state.paired.clone();
            for (index, device) in paired.iter().take(3).enumerate() {
                let row = bt.top() + 30.0 + index as f32 * 30.0;
                p.text(Pos2::new(bt.left() + 14.0, row), Align2::LEFT_TOP, format!("{} · {}", device.name, device.mac), ty.regular(ty.meta), theme.colors.text_primary());
                let connect = Rect::from_min_size(Pos2::new(bt.right() - 96.0, row - 5.0), Vec2::new(82.0, 24.0));
                if small_button(ui, theme, ty, focus, connect, "Reconnect", ButtonKind::Ghost) {
                    state.connect_bluetooth(&device.mac);
                }
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Mixing
// ---------------------------------------------------------------------------

fn mixing(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 620.0, "display-audio-mixing", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let apps = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0 + state.apps.len().max(1).min(6) as f32 * 52.0));
        card(&p, theme, apps);
        p.text(Pos2::new(apps.left() + 14.0, apps.top() + 9.0), Align2::LEFT_TOP, "APPLICATION STREAMS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(apps.right() - 14.0, apps.top() + 9.0), Align2::RIGHT_TOP, "Each stream has its own level and route", ty.regular(ty.caption), theme.colors.text_tertiary());
        if !state.support.pactl {
            p.text(Pos2::new(apps.left() + 14.0, apps.top() + 34.0), Align2::LEFT_TOP, "Audio is not available.", ty.regular(ty.meta), theme.colors.text_secondary());
        } else if state.apps.is_empty() {
            p.text(Pos2::new(apps.left() + 14.0, apps.top() + 34.0), Align2::LEFT_TOP, "No application is playing audio right now.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        let apps_list = state.apps.clone();
        for (index, app) in apps_list.iter().take(6).enumerate() {
            let row = Rect::from_min_size(Pos2::new(apps.left() + 8.0, apps.top() + 28.0 + index as f32 * 52.0), Vec2::new(apps.width() - 16.0, 48.0));
            p.text(Pos2::new(row.left() + 8.0, row.top() + 4.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &app.name, ty.medium(ty.meta), 150.0), ty.medium(ty.meta), theme.colors.text_primary());
            let sink = state.sinks.iter().find(|sink| sink.id == app.sink).map(|sink| sink.label()).unwrap_or_else(|| "output".into());
            p.text(Pos2::new(row.left() + 8.0, row.top() + 23.0), Align2::LEFT_TOP, format!("{} · stream {}", sink, app.id), ty.regular(ty.caption), theme.colors.text_tertiary());
            let track = Rect::from_min_size(Pos2::new(row.left() + 170.0, row.center().y - 2.0), Vec2::new(row.width() - 470.0, 4.0));
            if let Some(value) = slider(ui, theme, focus, &format!("app-{}", app.id), track, app.volume as f32 / 100.0) {
                state.preview_app_volume(app.id, (value * 100.0).round() as u8);
                if ui.input(|input| input.pointer.any_released()) {
                    state.commit_app_volume(app.id);
                }
            }
            p.text(Pos2::new(row.right() - 236.0, row.top() + 6.0), Align2::RIGHT_TOP, format!("{}%", app.volume), ty.regular(ty.meta), theme.colors.text_secondary());
            let mute = Rect::from_min_size(Pos2::new(row.right() - 190.0, row.center().y - 11.0), Vec2::new(46.0, 22.0));
            if small_button(ui, theme, ty, focus, mute, if app.muted { "Muted" } else { "Mute" }, ButtonKind::Ghost) {
                state.toggle_app_mute(app.id);
            }
            let route = Rect::from_min_size(Pos2::new(row.right() - 138.0, row.center().y - 11.0), Vec2::new(130.0, 22.0));
            if small_button(ui, theme, ty, focus, route, "Move to next output", ButtonKind::Ghost) && state.sinks.len() > 1 {
                state.next_app_sink(app.id);
            }
        }
        y += apps.height() + 12.0;

        let noise = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 78.0));
        card(&p, theme, noise);
        p.text(Pos2::new(noise.left() + 14.0, noise.top() + 10.0), Align2::LEFT_TOP, "Noise suppression", ty.medium(ty.body), theme.colors.text_primary());
        let suppressed = state.default_source().is_some_and(|source| source.noise_suppressed);
        if let Some(source) = state.noise_source().cloned() {
            p.text(
                Pos2::new(noise.left() + 14.0, noise.top() + 34.0),
                Align2::LEFT_TOP,
                format!("PipeWire provides {} · Aether only chooses the default input, it adds no filter of its own.", source.label()),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            p.text(Pos2::new(noise.right() - 58.0, noise.top() + 12.0), Align2::RIGHT_TOP, if suppressed { "On" } else { "Off" }, ty.regular(ty.caption), theme.colors.text_secondary());
            let sw_rect = Rect::from_min_size(Pos2::new(noise.right() - 50.0, noise.top() + 10.0), Vec2::new(36.0, 20.0));
            let sw = widgets::put(ui, sw_rect, |ui| widgets::switch(ui, theme, focus, suppressed, "noise-switch"));
            if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(sw_rect)) {
                state.set_noise_suppression(!suppressed);
            }
        } else {
            p.text(
                Pos2::new(noise.left() + 14.0, noise.top() + 36.0),
                Align2::LEFT_TOP,
                "No filtered source is installed. Aether does not load its own DSP, so the control is not shown.",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += 90.0;

        let note = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 86.0));
        card(&p, theme, note);
        p.text(Pos2::new(note.left() + 14.0, note.top() + 10.0), Align2::LEFT_TOP, "ROUTING", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in [
            "New streams follow the default output. Existing streams keep their device until moved here.",
            "Moving a stream does not restart it; PipeWire reconnects it to the chosen sink.",
            "Aether never inserts a resampler, limiter or spatial filter of its own.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(note.left() + 14.0, note.top() + 28.0 + index as f32 * 18.0), Align2::LEFT_TOP, *line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
    });
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

fn diagnostics(state: &mut DisplayAudio, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 700.0, "display-audio-diagnostics", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let head = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 54.0));
        card(&p, theme, head);
        p.text(Pos2::new(head.left() + 14.0, head.top() + 10.0), Align2::LEFT_TOP, "CHECKS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(head.left() + 14.0, head.top() + 28.0),
            Align2::LEFT_TOP,
            if state.checks.is_empty() { "No checks have run.".to_string() } else { state.diagnostic_summary() },
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let run = Rect::from_min_size(Pos2::new(head.right() - 108.0, head.center().y - 13.0), Vec2::new(94.0, 26.0));
        if small_button(ui, theme, ty, focus, run, "Run checks", ButtonKind::Primary) {
            state.run_checks();
        }
        y += 66.0;

        let list_height = 52.0 + state.checks.len() as f32 * 36.0;
        let list = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), list_height.min(430.0)));
        card(&p, theme, list);
        if state.checks.is_empty() {
            p.text(Pos2::new(list.left() + 14.0, list.top() + 30.0), Align2::LEFT_TOP, "Run the checks to read display, audio and profile state.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        for (index, check) in state.checks.iter().take(11).enumerate() {
            let row = list.top() + 28.0 + index as f32 * 36.0;
            p.circle_filled(Pos2::new(list.left() + 20.0, row + 7.0), 3.5, status_color(theme, check.status));
            p.text(Pos2::new(list.left() + 34.0, row), Align2::LEFT_TOP, check.label.clone(), ty.regular(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(list.left() + 166.0, row), Align2::LEFT_TOP, check.status.label(), ty.regular(ty.caption), status_color(theme, check.status));
            p.text(
                Pos2::new(list.left() + 234.0, row),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, &check.detail, ty.regular(ty.caption), list.width() - 248.0),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += list.height() + 12.0;

        let tests = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 104.0));
        card(&p, theme, tests);
        p.text(Pos2::new(tests.left() + 14.0, tests.top() + 9.0), Align2::LEFT_TOP, "SPEAKER AND MICROPHONE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(tests.left() + 14.0, tests.top() + 30.0), Align2::LEFT_TOP, "A test tone and a two-second recording, both started by you.", ty.regular(ty.caption), theme.colors.text_tertiary());
        let tone = Rect::from_min_size(Pos2::new(tests.left() + 14.0, tests.top() + 56.0), Vec2::new(108.0, 26.0));
        if small_button(ui, theme, ty, focus, tone, if state.testing_speaker { "Playing…" } else { "Play test tone" }, ButtonKind::Secondary) {
            state.test_speaker();
        }
        let mic = Rect::from_min_size(Pos2::new(tests.left() + 130.0, tests.top() + 56.0), Vec2::new(120.0, 26.0));
        if small_button(ui, theme, ty, focus, mic, if state.testing_mic { "Recording…" } else { "Record 2 seconds" }, ButtonKind::Secondary) {
            state.test_microphone();
        }
        let result = if let Some(mic) = &state.mic {
            format!("{} · peak {:.1} dBFS · RMS {:.1} dBFS · {} s · {}", mic.signal(), mic.peak_dbfs, mic.rms_dbfs, mic.seconds, mic.tool)
        } else if let Some(error) = &state.mic_error {
            error.clone()
        } else {
            "No microphone test has run.".to_string()
        };
        p.text(
            Pos2::new(tests.left() + 264.0, tests.top() + 62.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &result, ty.regular(ty.caption), tests.width() - 280.0),
            ty.regular(ty.caption),
            if state.mic.is_some() { theme.colors.text_secondary() } else { theme.colors.text_tertiary() },
        );
        y += 116.0;

        let log = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 78.0 + state.log.len().min(5) as f32 * 18.0));
        card(&p, theme, log);
        p.text(Pos2::new(log.left() + 14.0, log.top() + 9.0), Align2::LEFT_TOP, "VERIFICATION LOG", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(log.right() - 14.0, log.top() + 9.0),
            Align2::RIGHT_TOP,
            format!("last scan {}", if state.last_scan.is_empty() { "not run" } else { &state.last_scan }),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if state.log.is_empty() {
            p.text(Pos2::new(log.left() + 14.0, log.top() + 32.0), Align2::LEFT_TOP, "No change has been applied in this session.", ty.regular(ty.caption), theme.colors.text_secondary());
        }
        for (index, line) in state.log.iter().rev().take(5).enumerate() {
            p.text(
                Pos2::new(log.left() + 14.0, log.top() + 30.0 + index as f32 * 18.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, line, ty.regular(ty.caption), log.width() - 28.0),
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
        }
        y += log.height() + 12.0;

        let limits = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 92.0));
        card(&p, theme, limits);
        p.text(Pos2::new(limits.left() + 14.0, limits.top() + 9.0), Align2::LEFT_TOP, "WHAT IS NOT CLAIMED", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in [
            "HDR and variable refresh are shown only when the compositor reports them; wlr-randr has no portable HDR switch.",
            "A display layout that is not confirmed within 20 seconds is reverted, even if the screen is unreadable.",
            "Noise suppression is the distribution's PipeWire filter, not an Aether DSP stage; no extra latency is added by Aether.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(limits.left() + 14.0, limits.top() + 28.0 + index as f32 * 18.0), Align2::LEFT_TOP, *line, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
    });
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn scrolled(ui: &mut Ui, rect: Rect, height: f32, id: &str, add: impl FnOnce(&mut Ui, Rect)) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(id));
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(&mut child, |ui| {
        let width = ui.available_width().max(240.0);
        let area = Rect::from_min_size(ui.cursor().min, Vec2::new(width, height));
        add(ui, area);
        ui.allocate_space(Vec2::new(width, height));
    });
}

fn small_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, kind: ButtonKind) -> bool {
    let response = widgets::button_in(ui, theme, ty, focus, rect, label, kind);
    widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(rect))
}

fn click(ui: &mut Ui, theme: &Theme, focus: &mut Focus, rect: Rect, id: &str) -> bool {
    let response = ui.interact(rect, egui::Id::new(id), Sense::click());
    let focused = focus.register(response.id, rect);
    if focused {
        widgets::focus_ring(ui.painter(), theme, rect);
    }
    widgets::activated(ui.ctx(), &response, focused)
}

fn card(painter: &egui::Painter, theme: &Theme, rect: Rect) {
    crate::materials::glass_tokens(painter, theme, rect, theme.radii().component("card"), "glass-regular", false);
}

fn chip(painter: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, text: &str, active: bool) {
    painter.rect_filled(
        rect,
        theme.radii().component("switch"),
        if active { theme.colors.accent().gamma_multiply(0.20) } else { theme.colors.surface(2) },
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        ty.regular(ty.caption),
        if active { theme.colors.accent() } else { theme.colors.text_secondary() },
    );
}

fn chip_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, id: &str, text: &str, active: bool) -> bool {
    let response = ui.interact(rect, egui::Id::new(id), Sense::click());
    let focused = focus.register(response.id, rect);
    let painter = ui.painter().clone();
    let hovered = response.hovered();
    painter.rect_filled(
        rect,
        theme.radii().component("switch"),
        if active {
            theme.colors.accent().gamma_multiply(0.22)
        } else if hovered {
            theme.colors.surface(3)
        } else {
            theme.colors.surface(2)
        },
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        ty.regular(ty.caption),
        if active { theme.colors.accent() } else { theme.colors.text_secondary() },
    );
    if focused {
        widgets::focus_ring(&painter, theme, rect);
    }
    widgets::activated(ui.ctx(), &response, focused)
}

fn divider(painter: &egui::Painter, theme: &Theme, left: f32, right: f32, y: f32) {
    painter.line_segment([Pos2::new(left, y), Pos2::new(right, y)], Stroke::new(1.0, theme.colors.border_subtle()));
}

fn status_color(theme: &Theme, status: DiagStatus) -> egui::Color32 {
    match status {
        DiagStatus::Pass => theme.colors.success(),
        DiagStatus::Warn => theme.colors.warning(),
        DiagStatus::Fail => theme.colors.danger(),
        DiagStatus::Skip => theme.colors.text_tertiary(),
    }
}

// Silence an unused warning for the check type in builds that only navigate the
// window, while keeping the exported type visible to callers.
#[allow(dead_code)]
fn _check_type(_: &Check) {}
