//! Control Center: the quick set of switches that change the running shell now.

use crate::app::{Cmd, WindowId};
use crate::fonts::Type;
use crate::screens::settings::{segmented, slider};
use crate::tokens::{Mode, Theme};
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[allow(clippy::too_many_arguments)]
pub fn draw(
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    screen: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    mode: Mode,
    reduced: bool,
    night: bool,
    network_up: bool,
    network_name: &str,
    tokens_path: &str,
    pixels_per_point: f32,
    text_scale: f32,
    glass_mode: crate::materials::GlassMode,
    reduce_transparency: bool,
    high_contrast: bool,
    display_audio: &mut crate::display_audio::DisplayAudio,
    materials: &crate::materials::Materials, glass_opts: crate::materials::GlassOptions,
    integration: &crate::integration::Integration) {
    // Only what a person reaches for several times a day. Appearance, motion,
    // transparency and contrast live in Settings.
    let _ = (mode, reduced, tokens_path, text_scale, glass_mode, reduce_transparency, high_contrast, pixels_per_point);
    let painter = ui.painter().clone();
    let width = 360.0_f32.min(screen.width() - 32.0);
    let top = screen.top() + crate::redesign::PANEL_HEIGHT + 8.0;
    let height = 528.0_f32.min((screen.bottom() - top - 16.0).max(240.0));
    let rect = Rect::from_min_size(
        Pos2::new(screen.right() - width - 16.0, top),
        Vec2::new(width, height),
    );
    let glass = glass_opts.context(theme, materials, 1.0);
    let radius = theme.radii().component("card");
    crate::materials::shadow(&painter, rect, radius, theme.mode == Mode::Light);
    crate::materials::panel(&painter, &glass, rect, radius, "glass-thick", false);

    let left = rect.left() + 20.0;
    let right = rect.right() - 20.0;
    painter.text(Pos2::new(left, rect.top() + 36.0), Align2::LEFT_BOTTOM, "Control Center", ty.semibold(ty.window_title), theme.colors.text_primary());

    let mut y = rect.top() + 56.0;
    let button_w = 70.0;

    // Network.
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Wi-Fi and network", ty.medium(ty.body), theme.colors.text_primary());
    let status = if network_up {
        if network_name.is_empty() { "Connected".to_string() } else { format!("Connected to {network_name}") }
    } else {
        "Not connected".to_string()
    };
    painter.circle_filled(Pos2::new(left + 4.0, y + 34.0), 3.5, if network_up { theme.colors.success() } else { theme.colors.text_disabled() });
    painter.text(
        Pos2::new(left + 16.0, y + 26.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &status, ty.regular(ty.caption), right - left - button_w - 24.0),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    let open = Rect::from_min_size(Pos2::new(right - button_w, y - 2.0), Vec2::new(button_w, 30.0));
    let response = widgets::button_in(ui, theme, ty, focus, open, "Open", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(open)) {
        cmds.push(Cmd::Open(WindowId::Network));
    }
    y += 54.0;
    divider(&painter, theme, left, right, y);
    y += 14.0;

    // Bluetooth.
    let bluetooth = integration.available(crate::integration::Tool::Bluetoothctl);
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Bluetooth", ty.medium(ty.body), theme.colors.text_primary());
    painter.text(
        Pos2::new(left, y + 26.0),
        Align2::LEFT_TOP,
        if bluetooth { "Pair and manage devices in Settings" } else { "No Bluetooth adapter found" },
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    if bluetooth {
        let open = Rect::from_min_size(Pos2::new(right - button_w, y - 2.0), Vec2::new(button_w, 30.0));
        let response = widgets::button_in(ui, theme, ty, focus, open, "Open", widgets::ButtonKind::Secondary);
        if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(open)) {
            cmds.push(Cmd::Open(WindowId::Hardware));
        }
    }
    y += 54.0;
    divider(&painter, theme, left, right, y);
    y += 14.0;

    // Volume and output.
    let released = ui.input(|input| input.pointer.any_released());
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Volume", ty.medium(ty.body), theme.colors.text_primary());
    painter.text(Pos2::new(right, y), Align2::RIGHT_TOP, display_audio.volume_label(), ty.regular(ty.caption), theme.colors.text_secondary());
    if let Some(sink) = display_audio.default_sink().cloned() {
        let track = Rect::from_min_size(Pos2::new(left, y + 30.0), Vec2::new(right - left, 4.0));
        if let Some(value) = slider(ui, theme, focus, "cc-audio-volume", track, sink.volume as f32 / 100.0) {
            display_audio.preview_volume((value * 100.0).round() as u8);
            if released {
                display_audio.commit_volume();
            }
        }
        let label = sink.label();
        let output = Rect::from_min_size(Pos2::new(left, y + 44.0), Vec2::new(right - left, 30.0));
        let response = widgets::button_in(ui, theme, ty, focus, output, &format!("Output: {}", widgets::ellipsis(&painter, &label, ty.regular(ty.caption), right - left - 80.0)), widgets::ButtonKind::Secondary);
        if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(output)) {
            display_audio.next_sink();
        }
    } else {
        painter.text(Pos2::new(left, y + 28.0), Align2::LEFT_TOP, "No sound output found", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    y += 90.0;
    divider(&painter, theme, left, right, y);
    y += 14.0;

    // Brightness.
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Brightness", ty.medium(ty.body), theme.colors.text_primary());
    if display_audio.support.brightness {
        painter.text(Pos2::new(right, y), Align2::RIGHT_TOP, display_audio.brightness_label(), ty.regular(ty.caption), theme.colors.text_secondary());
        let track = Rect::from_min_size(Pos2::new(left, y + 30.0), Vec2::new(right - left, 4.0));
        if let Some(value) = slider(ui, theme, focus, "cc-brightness", track, display_audio.brightness.unwrap_or(50) as f32 / 100.0) {
            display_audio.preview_brightness((value * 100.0).round() as u8);
            if released {
                display_audio.commit_brightness();
            }
        }
    } else {
        painter.text(Pos2::new(left, y + 26.0), Align2::LEFT_TOP, "This screen's brightness can't be changed from here", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    y += 56.0;
    divider(&painter, theme, left, right, y);
    y += 14.0;

    // Night light.
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Night light", ty.medium(ty.body), theme.colors.text_primary());
    let switch_rect = Rect::from_min_size(Pos2::new(right - 36.0, y - 2.0), Vec2::new(36.0, 20.0));
    let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, night, "cc-night"));
    if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(switch_rect)) {
        cmds.push(Cmd::ToggleNightLight);
    }
    painter.text(Pos2::new(left, y + 24.0), Align2::LEFT_TOP, "Warmer colours for the evening", ty.regular(ty.caption), theme.colors.text_tertiary());

    // Shortcuts.
    let half = (right - left - 8.0) / 2.0;
    let by = rect.bottom() - 20.0 - 34.0;
    let all = Rect::from_min_size(Pos2::new(left, by), Vec2::new(half, 34.0));
    let response = widgets::button_in(ui, theme, ty, focus, all, "All settings", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(all)) {
        cmds.push(Cmd::Open(WindowId::Settings));
    }
    let session = Rect::from_min_size(Pos2::new(all.right() + 8.0, by), Vec2::new(half, 34.0));
    let response = widgets::button_in(ui, theme, ty, focus, session, "Power", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(session)) {
        cmds.push(Cmd::QuitDialog);
    }
}

fn divider(painter: &egui::Painter, theme: &Theme, left: f32, right: f32, y: f32) {
    painter.line_segment([Pos2::new(left, y), Pos2::new(right, y)], Stroke::new(1.0, theme.colors.border_subtle()));
}
