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
    let painter = ui.painter().clone();
    let width = 372.0_f32.min(screen.width() - 32.0);
    let height = (screen.height() - 64.0).clamp(620.0, 780.0);
    let rect = Rect::from_min_size(
        Pos2::new(screen.right() - width - 16.0, screen.top() + 52.0),
        Vec2::new(width, height),
    );
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, rect, theme.radii().component("card"), "glass-thick", false);

    let left = rect.left() + 20.0;
    let right = rect.right() - 20.0;
    painter.text(Pos2::new(left, rect.top() + 30.0), Align2::LEFT_BOTTOM, "Control Center", ty.semibold(ty.window_title), theme.colors.text_primary());
    painter.text(Pos2::new(right, rect.top() + 30.0), Align2::RIGHT_BOTTOM, format!("{:.0}%", pixels_per_point * 100.0), ty.regular(ty.caption), theme.colors.text_tertiary());

    let mut y = rect.top() + 48.0;
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Appearance", ty.regular(ty.caption), theme.colors.text_tertiary());
    let options = ["Light", "Dark"];
    let selected = if mode == Mode::Dark { 1 } else { 0 };
    if let Some(choice) = segmented(
        ui,
        theme,
        ty,
        focus,
        cmds,
        Rect::from_min_size(Pos2::new(left, y + 24.0), Vec2::new(right - left, 34.0)),
        &options.to_vec(),
        selected,
    ) {
        cmds.push(Cmd::SetMode(if choice == 1 { Mode::Dark } else { Mode::Light }));
    }
    y += 58.0;
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Applies to every open window, no restart", ty.regular(ty.caption), theme.colors.text_tertiary());
    y += 30.0;
    divider(&painter, theme, left, right, y);
    y += 16.0;

    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Night light", ty.medium(ty.body), theme.colors.text_primary());
    let switch_rect = Rect::from_min_size(Pos2::new(right - 36.0, y - 4.0), Vec2::new(36.0, 20.0));
    let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, night, "cc-night"));
    if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(switch_rect)) {
        cmds.push(Cmd::ToggleNightLight);
    }
    painter.text(Pos2::new(left, y + 24.0), Align2::LEFT_TOP, "Warm tint over every surface", ty.regular(ty.caption), theme.colors.text_tertiary());
    y += 54.0;

    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Reduce motion", ty.medium(ty.body), theme.colors.text_primary());
    let switch_rect = Rect::from_min_size(Pos2::new(right - 36.0, y - 4.0), Vec2::new(36.0, 20.0));
    let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, reduced, "cc-motion"));
    if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(switch_rect)) {
        cmds.push(Cmd::ToggleMotion);
    }
    painter.text(Pos2::new(left, y + 24.0), Align2::LEFT_TOP, if reduced { "Instant, opacity only" } else { "140 ms, opacity only" }, ty.regular(ty.caption), theme.colors.text_tertiary());
    y += 50.0;

    divider(&painter, theme, left, right, y);
    y += 14.0;
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Aether Flow", ty.medium(ty.body), theme.colors.text_primary());
    let recommended = crate::materials::host_recommendation();
    let mode_label = crate::materials::GlassMode::ALL
        .iter()
        .position(|m| *m == glass_mode)
        .unwrap_or(1);
    if let Some(choice) = segmented(
        ui,
        theme,
        ty,
        focus,
        cmds,
        Rect::from_min_size(Pos2::new(left, y + 22.0), Vec2::new(right - left, 30.0)),
        &["Full", "Balanced", "Light", "Instant"],
        mode_label,
    ) {
        if let Some(m) = crate::materials::GlassMode::ALL.get(choice) {
            cmds.push(Cmd::SetGlassMode(*m));
        }
    }
    painter.text(
        Pos2::new(left, y + 58.0),
        Align2::LEFT_TOP,
        if glass_mode == recommended {
            glass_mode.label().to_string()
        } else {
            format!("{} · recommended {}", glass_mode.label(), recommended.label())
        },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let effect = if crate::materials::compositor_blur() {
        format!("Clipped backdrop blur {} px", materials.profile(glass_mode).blur_px as i32)
    } else {
        "No compositor blur here; precomposed fallback".to_string()
    };
    painter.text(Pos2::new(left, y + 74.0), Align2::LEFT_TOP, effect, ty.regular(ty.caption), theme.colors.text_tertiary());
    y += 100.0;

    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Reduce transparency", ty.medium(ty.body), theme.colors.text_primary());
    let switch_rect = Rect::from_min_size(Pos2::new(right - 36.0, y - 4.0), Vec2::new(36.0, 20.0));
    let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, reduce_transparency, "cc-transparency"));
    if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(switch_rect)) {
        cmds.push(Cmd::ToggleTransparency);
    }
    y += 40.0;

    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Higher contrast", ty.medium(ty.body), theme.colors.text_primary());
    let switch_rect = Rect::from_min_size(Pos2::new(right - 36.0, y - 4.0), Vec2::new(36.0, 20.0));
    let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, high_contrast, "cc-contrast"));
    if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(switch_rect)) {
        cmds.push(Cmd::ToggleContrast);
    }
    y += 44.0;

    divider(&painter, theme, left, right, y);
    y += 14.0;
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "System services", ty.medium(ty.body), theme.colors.text_primary());
    painter.circle_filled(Pos2::new(right - 8.0, y + 8.0), 3.5, if network_up { theme.colors.success() } else { theme.colors.text_disabled() });
    let open_system = Rect::from_min_size(Pos2::new(right - 58.0, y - 6.0), Vec2::new(46.0, 22.0));
    let response = widgets::button_in(ui, theme, ty, focus, open_system, "Open", widgets::ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(open_system)) {
        cmds.push(Cmd::SettingsSection(5));
        cmds.push(Cmd::Open(WindowId::Settings));
    }
    let wifi = integration.available(crate::integration::Tool::Nmcli);
    let bluetooth = integration.available(crate::integration::Tool::Bluetoothctl);
    let power = integration.available(crate::integration::Tool::PowerProfilesCtl);
    let label = if network_name.is_empty() { "No interface".to_string() } else { network_name.to_string() };
    painter.text(
        Pos2::new(left, y + 22.0),
        Align2::LEFT_TOP,
        format!("Wi-Fi {} · Bluetooth {} · Power {}", if wifi { "on" } else { "off" }, if bluetooth { "on" } else { "off" }, if power { "on" } else { "off" }),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    let reason = if wifi && bluetooth && power {
        format!("Network: {label}")
    } else {
        let missing = [
            (!wifi, "nmcli"),
            (!bluetooth, "bluetoothctl"),
            (!power, "powerprofilesctl"),
        ]
        .iter()
        .filter(|(off, _)| *off)
        .map(|(_, name)| *name)
        .collect::<Vec<_>>()
        .join(", ");
        format!("Not available here: {missing}")
    };
    painter.text(
        Pos2::new(left, y + 38.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &reason, ty.regular(ty.caption), right - left),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 60.0;

    // Display and audio quick controls: the same engine the window uses.
    divider(&painter, theme, left, right, y);
    y += 12.0;
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Display & audio", ty.medium(ty.body), theme.colors.text_primary());
    let open = Rect::from_min_size(Pos2::new(right - 58.0, y - 6.0), Vec2::new(58.0, 22.0));
    let response = widgets::button_in(ui, theme, ty, focus, open, "Open", widgets::ButtonKind::Ghost);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(open)) {
        cmds.push(Cmd::Open(WindowId::DisplayAudio));
    }
    let released = ui.input(|input| input.pointer.any_released());
    let half = (right - left - 18.0) / 2.0;
    let sink = display_audio.default_sink().cloned();
    painter.text(Pos2::new(left, y + 22.0), Align2::LEFT_TOP, "Output level", ty.regular(ty.caption), theme.colors.text_tertiary());
    painter.text(Pos2::new(left + half, y + 22.0), Align2::RIGHT_TOP, display_audio.volume_label(), ty.regular(ty.caption), theme.colors.text_secondary());
    if let Some(sink) = sink {
        let track = Rect::from_min_size(Pos2::new(left, y + 38.0), Vec2::new(half, 4.0));
        if let Some(value) = slider(ui, theme, focus, "cc-audio-volume", track, sink.volume as f32 / 100.0) {
            display_audio.preview_volume((value * 100.0).round() as u8);
            if released {
                display_audio.commit_volume();
            }
        }
    } else {
        painter.text(Pos2::new(left, y + 34.0), Align2::LEFT_TOP, "No audio service", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    let bright_x = left + half + 18.0;
    painter.text(Pos2::new(bright_x, y + 22.0), Align2::LEFT_TOP, "Brightness", ty.regular(ty.caption), theme.colors.text_tertiary());
    painter.text(Pos2::new(right, y + 22.0), Align2::RIGHT_TOP, display_audio.brightness_label(), ty.regular(ty.caption), theme.colors.text_secondary());
    if display_audio.support.brightness {
        let track = Rect::from_min_size(Pos2::new(bright_x, y + 38.0), Vec2::new(half, 4.0));
        if let Some(value) = slider(ui, theme, focus, "cc-brightness", track, display_audio.brightness.unwrap_or(50) as f32 / 100.0) {
            display_audio.preview_brightness((value * 100.0).round() as u8);
            if released {
                display_audio.commit_brightness();
            }
        }
    } else {
        painter.text(Pos2::new(bright_x, y + 34.0), Align2::LEFT_TOP, "No backlight exposed", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    let output = Rect::from_min_size(Pos2::new(left, y + 48.0), Vec2::new(190.0, 22.0));
    let label = display_audio.default_sink().map(|sink| sink.label()).unwrap_or_else(|| "No output".into());
    let response = widgets::button_in(ui, theme, ty, focus, output, &format!("Output · {}", widgets::ellipsis(&painter, &label, ty.regular(ty.caption), 150.0)), widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(output)) {
        display_audio.next_sink();
    }
    y += 78.0;

    divider(&painter, theme, left, right, y);
    y += 14.0;
    painter.text(Pos2::new(left, y), Align2::LEFT_TOP, "Theme file", ty.medium(ty.body), theme.colors.text_primary());
    painter.text(
        Pos2::new(left, y + 24.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, tokens_path, ty.mono(ty.caption), right - left - 96.0),
        ty.mono(ty.caption),
        theme.colors.text_tertiary(),
    );
    let reload = Rect::from_min_size(Pos2::new(right - 82.0, y - 6.0), Vec2::new(82.0, 30.0));
    let response = widgets::button_in(ui, theme, ty, focus, reload, "Reload", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(reload)) {
        cmds.push(Cmd::ReloadTokens);
    }
    response.on_hover_text_at_pointer("Re-read design/theme.toml");
    y += 56.0;

    let half = (right - left - 8.0) / 2.0;
    let all = Rect::from_min_size(Pos2::new(left, y), Vec2::new(half, 34.0));
    let response = widgets::button_in(ui, theme, ty, focus, all, "All settings", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(all)) {
        cmds.push(Cmd::Open(WindowId::Settings));
    }
    let session = Rect::from_min_size(Pos2::new(all.right() + 8.0, y), Vec2::new(half, 34.0));
    let response = widgets::button_in(ui, theme, ty, focus, session, "Session", widgets::ButtonKind::Secondary);
    if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(session)) {
        cmds.push(Cmd::QuitDialog);
    }

    painter.text(
        Pos2::new(left, rect.bottom() - 14.0),
        Align2::LEFT_BOTTOM,
        format!("Text {}% - type and radii from the tokens", (text_scale * 100.0).round()),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

fn divider(painter: &egui::Painter, theme: &Theme, left: f32, right: f32, y: f32) {
    painter.line_segment([Pos2::new(left, y), Pos2::new(right, y)], Stroke::new(1.0, theme.colors.border_subtle()));
}
