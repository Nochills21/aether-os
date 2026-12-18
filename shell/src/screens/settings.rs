//! Settings: every control on this screen changes the running shell. Nothing is
//! a decorative mock. Categories are searchable, and Appearance carries a live
//! preview drawn from the tokens currently in force.

use crate::app::{Cmd, WindowId};
use crate::fonts::Type;
use crate::tokens::{Mode, Theme};
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Default)]
pub struct SettingsState {
    pub section: usize,
    pub ai_read_allowed: bool,
    pub search: String,
    /// Animated y of the accent rail beside the active category.
    pub bar_y: f32,
    pub bar_init: bool,
}

const SECTIONS: [&str; 7] = ["Appearance", "Motion", "Display", "Aether AI", "Apps", "System", "About"];

/// Searchable rows: (label, section index).
const SETTING_INDEX: [(&str, usize); 25] = [
    ("Theme, light or dark", 0),
    ("Accent colour", 0),
    ("Text size", 0),
    ("Transparency", 0),
    ("Reload tokens", 0),
    ("Reset appearance", 0),
    ("Reduce motion", 1),
    ("Motion timing", 1),
    ("Display scale", 2),
    ("Night light", 2),
    ("Aether AI model status", 3),
    ("Allow reading Documents", 3),
    ("Open Aether Store", 4),
    ("Open Aether Recovery", 4),
    ("Open Aether Hardware", 4),
    ("Open Aether Power", 4),
    ("Open Aether Connect", 4),
    ("Open Aether Spaces", 4),
    ("System services and tools", 5),
    ("Wi-Fi and Bluetooth switches", 5),
    ("Power profile switches", 5),
    ("Version", 6),
    ("Design language", 6),
    ("Toolkit", 6),
    ("License", 6),
];

pub fn draw(
    state: &mut SettingsState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    mode: Mode,
    text_scale: f32,
    reduced: bool,
    pixels_per_point: f32,
    tokens_path: &str,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
    integration: &crate::integration::Integration,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let sidebar_w = 208.0;
    let sidebar = Rect::from_min_size(body.min, Vec2::new(sidebar_w, body.height()));
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, sidebar, 0.0, "glass-clear", true);
    painter.line_segment(
        [Pos2::new(sidebar.right(), sidebar.top()), Pos2::new(sidebar.right(), sidebar.bottom())],
        Stroke::new(1.0, theme.colors.border_subtle()),
    );
    painter.text(
        Pos2::new(sidebar.left() + 16.0, sidebar.top() + 26.0),
        Align2::LEFT_BOTTOM,
        "Preferences",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.line_segment(
        [Pos2::new(sidebar.left() + 16.0, sidebar.top() + 34.0), Pos2::new(sidebar.left() + 80.0, sidebar.top() + 34.0)],
        Stroke::new(1.0, theme.colors.accent()),
    );

    // Search: filters the visible categories and lists matching rows.
    let search_rect = Rect::from_min_size(Pos2::new(sidebar.left() + 12.0, sidebar.top() + 46.0), Vec2::new(sidebar_w - 24.0, 28.0));
    painter.rect_filled(search_rect, theme.radii().component("input"), theme.colors.surface(1));
    painter.rect_stroke(search_rect, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
    widgets::icon(
        &painter,
        Rect::from_center_size(Pos2::new(search_rect.left() + 14.0, search_rect.center().y), Vec2::splat(12.0)),
        Icon::Search,
        theme.colors.text_tertiary(),
    );
    let text_rect = Rect::from_min_max(Pos2::new(search_rect.left() + 24.0, search_rect.top() + 4.0), Pos2::new(search_rect.right() - 6.0, search_rect.bottom() - 4.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let search = child.add(
        egui::TextEdit::singleline(&mut state.search)
            .hint_text("Search settings")
            .font(ty.regular(ty.caption))
            .frame(false)
            .desired_width(text_rect.width())
            .margin(Vec2::new(0.0, 4.0)),
    );
    if search.has_focus() {
        widgets::focus_ring(&painter, theme, search_rect);
    }

    let needle = state.search.trim().to_lowercase();
    let section_matches: Vec<usize> = (0..SECTIONS.len())
        .filter(|index| {
            needle.is_empty()
                || SECTIONS[*index].to_lowercase().contains(&needle)
                || SETTING_INDEX.iter().any(|(label, sec)| *sec == *index && label.to_lowercase().contains(&needle))
        })
        .collect();

    // Animated accent rail: it slides to the active category.
    let target_y = 94.0 + state.section.min(SECTIONS.len() - 1) as f32 * 34.0 + 4.0;
    if !state.bar_init {
        state.bar_y = target_y;
        state.bar_init = true;
    }
    if reduced {
        state.bar_y = target_y;
    } else {
        state.bar_y += (target_y - state.bar_y) * 0.35;
        if (target_y - state.bar_y).abs() > 0.3 {
            ui.ctx().request_repaint();
        }
    }

    let mut row = 0usize;
    for index in &section_matches {
        let rect = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, sidebar.top() + 94.0 + row as f32 * 34.0), Vec2::new(sidebar_w - 16.0, 30.0));
        row += 1;
        let response = ui.interact(rect, egui::Id::new(("settings-section", index)), Sense::click());
        let focused = focus.register(response.id, rect);
        let active = state.section == *index;
        if active {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(3));
        } else if response.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, rect);
        }
        let color = if active { theme.colors.text_primary() } else { theme.colors.text_secondary() };
        painter.text(Pos2::new(rect.left() + 30.0, rect.center().y), Align2::LEFT_CENTER, SECTIONS[*index], ty.regular(ty.body), color);
                    let glyph = match *index {
            0 => Icon::Sun,
            1 => Icon::Window,
            2 => Icon::Monitor,
            3 => Icon::Aether,
            5 => Icon::ControlCenter,
            _ => Icon::Doc,
        };
        widgets::icon(
            &painter,
            Rect::from_center_size(Pos2::new(rect.left() + 15.0, rect.center().y), Vec2::splat(13.0)),
            glyph,
            if active { theme.colors.accent() } else { theme.colors.text_tertiary() },
        );
        if widgets::activated(ui.ctx(), &response, focused) {
            cmds.push(Cmd::SettingsSection(*index));
            state.search.clear();
        }
    }
    let bar = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, sidebar.top() + state.bar_y), Vec2::new(2.5, 22.0));
    painter.rect_filled(bar, theme.radii().xs, theme.colors.accent());

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 28.0, body.top() + 28.0), Pos2::new(body.right() - 28.0, body.bottom() - 20.0));
    let width = content.width().min(620.0);

    if !needle.is_empty() {
        let matches: Vec<(&str, usize)> = SETTING_INDEX
            .iter()
            .filter(|(label, sec)| label.to_lowercase().contains(&needle) || SECTIONS[*sec].to_lowercase().contains(&needle))
            .copied()
            .collect();
        painter.text(Pos2::new(content.left(), content.top()), Align2::LEFT_TOP, "Search", ty.semibold(theme.typ().heading), theme.colors.text_primary());
        painter.text(
            Pos2::new(content.left(), content.top() + 30.0),
            Align2::LEFT_TOP,
            format!("\"{}\" - {} matching settings", state.search.trim(), matches.len()),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let mut y = content.top() + 62.0;
        for (label, sec) in &matches {
            let row_rect = Rect::from_min_size(Pos2::new(content.left(), y - 14.0), Vec2::new(width, 34.0));
            let response = ui.interact(row_rect, egui::Id::new(("settings-result", label)), Sense::click());
            let focused = focus.register(response.id, row_rect);
            if response.hovered() {
                painter.rect_filled(row_rect, theme.radii().component("control"), theme.colors.surface(1));
            }
            if focused {
                widgets::focus_ring(&painter, theme, row_rect);
            }
            painter.text(Pos2::new(row_rect.left() + 10.0, row_rect.center().y), Align2::LEFT_CENTER, *label, ty.regular(ty.body), theme.colors.text_primary());
            painter.text(Pos2::new(row_rect.right() - 10.0, row_rect.center().y), Align2::RIGHT_CENTER, SECTIONS[*sec], ty.regular(ty.caption), theme.colors.text_tertiary());
            if widgets::activated(ui.ctx(), &response, focused) {
                state.section = *sec;
                state.search.clear();
            }
            y += 36.0;
        }
        return;
    }

    let title = SECTIONS[state.section.min(SECTIONS.len() - 1)];
    painter.text(Pos2::new(content.left(), content.top()), Align2::LEFT_TOP, title, ty.semibold(theme.typ().heading), theme.colors.text_primary());
    let mut y = content.top() + 52.0;

    match state.section {
        0 => {
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Changes apply to open windows immediately.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 46.0;
            row_label(&painter, theme, ty, content.left(), y, "Theme");
            let options = [("Light", Mode::Light), ("Dark", Mode::Dark)];
            let selected = if mode == Mode::Dark { 1 } else { 0 };
            if let Some(choice) = segmented(ui, theme, ty, focus, cmds, Rect::from_min_size(Pos2::new(content.left() + 160.0, y - 16.0), Vec2::new(228.0, 32.0)), &options.iter().map(|o| o.0).collect::<Vec<_>>(), selected) {
                cmds.push(Cmd::SetMode(options[choice].1));
            }
            y += 58.0;
            divider(&painter, theme, content.left(), y, width);
            y += 22.0;
            row_label(&painter, theme, ty, content.left(), y, "Accent");
            painter.text(
                Pos2::new(content.left() + 160.0, y + 10.0),
                Align2::LEFT_CENTER,
                format!("{}  (from the token file)", hex(theme.colors.accent())),
                ty.mono(ty.caption),
                theme.colors.text_secondary(),
            );
            let swatch = Rect::from_center_size(Pos2::new(content.left() + 470.0, y + 10.0), Vec2::splat(16.0));
            painter.rect_filled(swatch, theme.radii().xs, theme.colors.accent());
            y += 46.0;
            divider(&painter, theme, content.left(), y, width);
            y += 22.0;
            row_label(&painter, theme, ty, content.left(), y, "Text size");
            let track = Rect::from_min_size(Pos2::new(content.left() + 160.0, y + 8.0), Vec2::new(228.0, 4.0));
            let fraction = (text_scale - 0.9) / 0.4;
            if let Some(fraction) = slider(ui, theme, focus, "text-size", track, fraction) {
                let value = 0.9 + fraction * 0.4;
                cmds.push(Cmd::TextScale((value * 20.0).round() / 20.0));
            }
            painter.text(Pos2::new(content.left() + 404.0, y + 10.0), Align2::LEFT_CENTER, format!("{:.0}%", text_scale * 100.0), ty.mono(ty.meta), theme.colors.text_secondary());
            y += 52.0;
            divider(&painter, theme, content.left(), y, width);
            y += 22.0;
            let buttons = [("Reload tokens", Cmd::AskReload, false), ("Reset appearance", Cmd::AskReset, true)];
            for (index, (label, cmd, secondary)) in buttons.into_iter().enumerate() {
                let kind = if secondary { widgets::ButtonKind::Secondary } else { widgets::ButtonKind::Primary };
                let anchor = Rect::from_min_size(Pos2::new(content.left() + index as f32 * 172.0, y), Vec2::new(164.0, 32.0));
                let response = widgets::button_in(ui, theme, ty, focus, anchor, label, kind);
                if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(anchor)) {
                    cmds.push(cmd);
                }
            }
            y += 46.0;
            row_label(&painter, theme, ty, content.left(), y, "Transparency");
            let switch_rect = Rect::from_min_size(Pos2::new(content.left() + width - 36.0, y - 16.0), Vec2::new(36.0, 20.0));
            let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, !reduced, "settings-transparency"));
            if widgets::activated(ui.ctx(), &sw, focus.ring == Some(switch_rect)) {
                cmds.push(Cmd::ToggleTransparency);
            }
            painter.text(
                Pos2::new(content.left() + 160.0, y + 10.0),
                Align2::LEFT_CENTER,
                if !reduced { "Enabled" } else { "Disabled" },
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 40.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "The shell reads design/theme.toml at startup and whenever you reload. No restart.", ty.regular(ty.caption), theme.colors.text_tertiary());

            // Live appearance preview, drawn from the tokens in force right now.
            if content.width() >= 600.0 {
                let card = Rect::from_min_size(Pos2::new(content.left() + 404.0, content.top() + 46.0), Vec2::new(196.0, 186.0));
                painter.rect_filled(card, theme.radii().component("card"), theme.colors.surface(1));
                painter.rect_stroke(card, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
                painter.text(Pos2::new(card.left() + 12.0, card.top() + 18.0), Align2::LEFT_BOTTOM, "Live preview", ty.medium(ty.caption), theme.colors.text_tertiary());
                let mini = Rect::from_min_size(Pos2::new(card.left() + 12.0, card.top() + 28.0), Vec2::new(card.width() - 24.0, 92.0));
                painter.rect_filled(mini, theme.radii().component("window"), theme.colors.surface(0));
                painter.rect_stroke(mini, theme.radii().component("window"), Stroke::new(1.0, theme.colors.border_strong()));
                let bar = Rect::from_min_size(mini.min, Vec2::new(mini.width(), 20.0));
                painter.rect_filled(bar, theme.radii().component("window"), theme.colors.surface(2));
                painter.circle_filled(Pos2::new(bar.left() + 12.0, bar.center().y), 3.0, theme.colors.danger());
                painter.circle_filled(Pos2::new(bar.left() + 22.0, bar.center().y), 3.0, theme.colors.warning());
                painter.circle_filled(Pos2::new(bar.left() + 32.0, bar.center().y), 3.0, theme.colors.success());
                painter.text(Pos2::new(mini.left() + 12.0, mini.top() + 56.0), Align2::LEFT_CENTER, "Aa", ty.semibold(theme.typ().heading * text_scale), theme.colors.text_primary());
                painter.text(Pos2::new(mini.left() + 46.0, mini.top() + 56.0), Align2::LEFT_CENTER, "Body text", ty.regular(theme.typ().body * text_scale), theme.colors.text_secondary());
                painter.rect_filled(Rect::from_min_size(Pos2::new(mini.left() + 12.0, mini.bottom() - 22.0), Vec2::new(64.0, 14.0)), theme.radii().xs, theme.colors.accent());
                painter.text(Pos2::new(mini.left() + 82.0, mini.bottom() - 15.0), Align2::LEFT_CENTER, "Accent chip", ty.regular(ty.caption), theme.colors.text_tertiary());
                let mut sx = card.left() + 12.0;
                for level in 0..4 {
                    painter.rect_filled(Rect::from_min_size(Pos2::new(sx, card.top() + 130.0), Vec2::new(26.0, 18.0)), theme.radii().xs, theme.colors.surface(level));
                    painter.rect_stroke(Rect::from_min_size(Pos2::new(sx, card.top() + 130.0), Vec2::new(26.0, 18.0)), theme.radii().xs, Stroke::new(1.0, theme.colors.border_subtle()));
                    sx += 30.0;
                }
                painter.text(
                    Pos2::new(card.left() + 12.0, card.top() + 164.0),
                    Align2::LEFT_CENTER,
                    format!("{} - {:.0}% - {} px", if mode == Mode::Dark { "Dark" } else { "Light" }, text_scale * 100.0, pixels_per_point),
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
        }
        1 => {
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Motion explains a state change and then stops.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            row_label(&painter, theme, ty, content.left(), y, "Reduce motion");
            let switch_rect = Rect::from_min_size(Pos2::new(content.left() + width - 36.0, y - 16.0), Vec2::new(36.0, 20.0));
            let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, reduced, "settings-motion"));
            if widgets::activated(ui.ctx(), &sw, focus.ring == Some(switch_rect)) {
                cmds.push(Cmd::ToggleMotion);
            }
            y += 26.0;
            painter.text(
                Pos2::new(content.left(), y),
                Align2::LEFT_TOP,
                if reduced {
                    "On: transitions are instant, opacity changes only. The Windows animation setting is honoured at launch."
                } else {
                    "Off: 140 ms transitions on panel, dialog and night light opacity."
                },
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 52.0;
            divider(&painter, theme, content.left(), y - 16.0, width);
            row_label(&painter, theme, ty, content.left(), y, "Token timing");
            painter.text(
                Pos2::new(content.left() + 160.0, y - 6.0),
                Align2::LEFT_BOTTOM,
                format!("{:.0} ms base, {:.0} ms slow", theme.motion().base_ms, theme.motion().slow_ms),
                ty.mono(ty.caption),
                theme.colors.text_secondary(),
            );
            painter.text(
                Pos2::new(content.left() + 160.0, y + 14.0),
                Align2::LEFT_BOTTOM,
                "reduced path: opacity only",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        2 => {
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Scale changes the shell's own paint density, live.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            row_label(&painter, theme, ty, content.left(), y, "Scale factor");
            let options = ["1x", "1.5x", "2x"];
            let selected = if (pixels_per_point - 2.0).abs() < 0.1 { 2 } else if (pixels_per_point - 1.5).abs() < 0.1 { 1 } else { 0 };
            if let Some(choice) = segmented(ui, theme, ty, focus, cmds, Rect::from_min_size(Pos2::new(content.left() + 160.0, y - 16.0), Vec2::new(228.0, 32.0)), &options.to_vec(), selected) {
                cmds.push(Cmd::PixelsPerPoint([1.0, 1.5, 2.0][choice]));
            }
            y += 52.0;
            painter.text(
                Pos2::new(content.left() + 160.0, y - 18.0),
                Align2::LEFT_BOTTOM,
                format!("window: {:.0} x {:.0} points", ui.ctx().screen_rect().width(), ui.ctx().screen_rect().height()),
                ty.mono(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 24.0;
            divider(&painter, theme, content.left(), y - 16.0, width);
            row_label(&painter, theme, ty, content.left(), y, "Night light");
            painter.text(Pos2::new(content.left() + 160.0, y - 6.0), Align2::LEFT_BOTTOM, "Set it in Control Center; the tint is a real overlay", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        3 => {
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Aether is a local capability, not a chat site.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            row_label(&painter, theme, ty, content.left(), y, "Model status");
            let dot = Rect::from_center_size(Pos2::new(content.left() + 166.0, y - 6.0), Vec2::splat(8.0));
            painter.circle_filled(dot.center(), 3.5, theme.colors.warning());
            painter.text(Pos2::new(content.left() + 180.0, y - 6.0), Align2::LEFT_BOTTOM, "Not loaded on this host", ty.regular(ty.meta), theme.colors.text_primary());
            y += 26.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Start the local runtime with `aether-ai serve` to answer questions. The panel explains the error until then.", ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 44.0;
            divider(&painter, theme, content.left(), y - 16.0, width);
            row_label(&painter, theme, ty, content.left(), y, "Allow reading Documents");
            let switch_rect = Rect::from_min_size(Pos2::new(content.left() + width - 36.0, y - 16.0), Vec2::new(36.0, 20.0));
            let sw = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, state.ai_read_allowed, "settings-ai-read"));
            if widgets::activated(ui.ctx(), &sw, focus.ring == Some(switch_rect)) {
                state.ai_read_allowed = !state.ai_read_allowed;
            }
            y += 24.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Off by default. Each folder stays read-only until you allow it.", ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 44.0;
            let anchor = Rect::from_min_size(Pos2::new(content.left(), y - 32.0), Vec2::new(148.0, 32.0));
            let response = widgets::put(ui, anchor, |ui| widgets::button(ui, theme, ty, focus, "Open Aether", widgets::ButtonKind::Secondary));
            if widgets::activated(ui.ctx(), &response, focus.ring == Some(response.rect)) {
                cmds.push(Cmd::Open(WindowId::Assistant));
            }
        }
        4 => {
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Aether Store: package catalog, install, update and remove.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            let anchor = Rect::from_min_size(Pos2::new(content.left(), y - 32.0), Vec2::new(148.0, 32.0));
            let response = widgets::put(ui, anchor, |ui| widgets::button(ui, theme, ty, focus, "Open Aether Store", widgets::ButtonKind::Primary));
            if widgets::activated(ui.ctx(), &response, focus.ring == Some(response.rect)) {
                cmds.push(Cmd::Open(WindowId::Store));
            }
            y += 44.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Aether Recovery: snapshots, encrypted backups and updates with a way back.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            let anchor = Rect::from_min_size(Pos2::new(content.left(), y - 32.0), Vec2::new(180.0, 32.0));
            let response = widgets::put(ui, anchor, |ui| widgets::button(ui, theme, ty, focus, "Open Aether Recovery", widgets::ButtonKind::Secondary));
            if widgets::activated(ui.ctx(), &response, focus.ring == Some(response.rect)) {
                cmds.push(Cmd::Open(WindowId::Recovery));
            }
            y += 44.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Aether Hardware: what is installed, which driver runs it, and what a check measured.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            let anchor = Rect::from_min_size(Pos2::new(content.left(), y - 32.0), Vec2::new(176.0, 32.0));
            let response = widgets::put(ui, anchor, |ui| widgets::button(ui, theme, ty, focus, "Open Aether Hardware", widgets::ButtonKind::Secondary));
            if widgets::activated(ui.ctx(), &response, focus.ring == Some(response.rect)) {
                cmds.push(Cmd::Open(WindowId::Hardware));
            }
            y += 44.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Aether Power: profiles, battery health, dimming and background limits with an approval step.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            let anchor = Rect::from_min_size(Pos2::new(content.left(), y - 32.0), Vec2::new(160.0, 32.0));
            let response = widgets::put(ui, anchor, |ui| widgets::button(ui, theme, ty, focus, "Open Aether Power", widgets::ButtonKind::Secondary));
            if widgets::activated(ui.ctx(), &response, focus.ring == Some(response.rect)) {
                cmds.push(Cmd::Open(WindowId::Power));
            }
            y += 44.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Aether Connect: paired phones, tablets and computers, with every capability switched separately.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            let anchor = Rect::from_min_size(Pos2::new(content.left(), y - 32.0), Vec2::new(170.0, 32.0));
            let response = widgets::put(ui, anchor, |ui| widgets::button(ui, theme, ty, focus, "Open Aether Connect", widgets::ButtonKind::Secondary));
            if widgets::activated(ui.ctx(), &response, focus.ring == Some(response.rect)) {
                cmds.push(Cmd::Open(WindowId::Connect));
            }
            y += 44.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Aether Spaces: activity profiles with their own desktops, pinned apps, wallpaper, notifications and power.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 40.0;
            let anchor = Rect::from_min_size(Pos2::new(content.left(), y - 32.0), Vec2::new(170.0, 32.0));
            let response = widgets::put(ui, anchor, |ui| widgets::button(ui, theme, ty, focus, "Open Aether Spaces", widgets::ButtonKind::Secondary));
            if widgets::activated(ui.ctx(), &response, focus.ring == Some(response.rect)) {
                cmds.push(Cmd::Open(WindowId::Spaces));
            }
        }
        5 => {
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Read from the services on this machine. A control whose tool is missing is off and says why.", ty.regular(ty.meta), theme.colors.text_secondary());
            let refresh = Rect::from_min_size(Pos2::new(content.right() - 104.0, content.top() - 4.0), Vec2::new(104.0, 28.0));
            let response = widgets::button_in(ui, theme, ty, focus, refresh, "Refresh", widgets::ButtonKind::Secondary);
            if widgets::activated(ui.ctx(), &response, focus.visible && focus.ring == Some(refresh)) {
                cmds.push(Cmd::RefreshIntegration);
            }
            y += 30.0;
            for area in crate::integration::Area::ALL {
                let available = integration.area_available(area);
                let reason = integration.area_reason(area);
                painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, area.label(), ty.medium(ty.caption), theme.colors.text_primary());
                let clipped = widgets::ellipsis(&painter, &reason, ty.regular(ty.caption), width - 190.0);
                painter.text(
                    Pos2::new(content.left() + 170.0, y),
                    Align2::LEFT_TOP,
                    clipped,
                    ty.regular(ty.caption),
                    if available { theme.colors.text_secondary() } else { theme.colors.text_tertiary() },
                );
                painter.circle_filled(
                    Pos2::new(content.right() - 6.0, y + 7.0),
                    3.0,
                    if available { theme.colors.success() } else { theme.colors.text_disabled() },
                );
                y += 22.0;
            }
            y += 6.0;
            divider(&painter, theme, content.left(), y, width);
            y += 14.0;
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Quick actions", ty.medium(ty.body), theme.colors.text_primary());
            y += 24.0;
            let actions = [
                (crate::integration::Action::WifiOn, "Wi-Fi on"),
                (crate::integration::Action::WifiOff, "Wi-Fi off"),
                (crate::integration::Action::BluetoothOn, "Bluetooth on"),
                (crate::integration::Action::BluetoothOff, "Bluetooth off"),
                (crate::integration::Action::PowerSaver, "Power saver"),
                (crate::integration::Action::PowerBalanced, "Balanced"),
                (crate::integration::Action::PowerPerformance, "Performance"),
            ];
            let mut x = content.left();
            for (action, label) in actions {
                let enabled = integration.available(action.tool());
                let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(112.0, 28.0));
                let response = ui.interact(rect, egui::Id::new(("integration-action", label)), Sense::click());
                let focused = focus.register(response.id, rect);
                painter.rect_filled(rect, theme.radii().component("control"), if enabled { theme.colors.surface(2) } else { theme.colors.surface(1) });
                painter.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    ty.medium(ty.meta),
                    if enabled { theme.colors.text_primary() } else { theme.colors.text_disabled() },
                );
                if focused {
                    widgets::focus_ring(&painter, theme, rect);
                }
                if enabled && widgets::activated(ui.ctx(), &response, focused) {
                    cmds.push(Cmd::IntegrationAction(action));
                }
                x += 118.0;
                if x + 112.0 > content.right() {
                    x = content.left();
                    y += 34.0;
                }
            }
            y += 38.0;
            painter.text(
                Pos2::new(content.left(), y),
                Align2::LEFT_TOP,
                "A disabled action has no tool on this machine and never pretends to act. Changes use fixed arguments and polkit when available.",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        _ => {
            painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "AetherOS", ty.semibold(theme.typ().section), theme.colors.text_primary());
            y += 34.0;
            for (key, value) in [
                ("Version", format!("{} {}", theme.doc.name, theme.doc.version)),
                ("Design language", "Quiet Precision".to_string()),
                ("Theme file", tokens_path.to_string()),
                ("Radii", format!("window {} / card {} / control {}", theme.radii().component("window"), theme.radii().component("card"), theme.radii().component("control"))),
                ("Type", format!("body {} / heading {} / display {}", theme.typ().body, theme.typ().heading, theme.typ().display)),
                ("Toolkit", "Rust, egui 0.29, OpenGL".to_string()),
                ("License", "GPL-3.0-or-later".to_string()),
            ] {
                painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, key, ty.regular(ty.meta), theme.colors.text_tertiary());
                painter.text(Pos2::new(content.left() + 160.0, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, &value, ty.regular(ty.meta), width - 170.0), ty.regular(ty.meta), theme.colors.text_primary());
                y += 26.0;
            }
        }
    }
    let _ = Icon::Sun;
}

fn row_label(painter: &egui::Painter, theme: &Theme, ty: &Type, x: f32, y: f32, text: &str) {
    painter.text(Pos2::new(x, y + 10.0), Align2::LEFT_CENTER, text, ty.medium(ty.body), theme.colors.text_primary());
}

fn divider(painter: &egui::Painter, theme: &Theme, x: f32, y: f32, width: f32) {
    painter.line_segment([Pos2::new(x, y), Pos2::new(x + width, y)], Stroke::new(1.0, theme.colors.border_subtle()));
}

fn hex(color: egui::Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

pub fn segmented(
    ui: &mut Ui,
    theme: &Theme,
    ty: &Type,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    rect: Rect,
    options: &[&str],
    selected: usize,
) -> Option<usize> {
    let _ = cmds;
    let painter = ui.painter().clone();
    painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
    let piece = rect.width() / options.len() as f32;
    let mut chosen = None;
    for (index, label) in options.iter().enumerate() {
        let piece_rect = Rect::from_min_size(Pos2::new(rect.left() + index as f32 * piece, rect.top()), Vec2::new(piece, rect.height()));
        let response = ui.interact(piece_rect, egui::Id::new(("segment", label, index)), Sense::click());
        let focused = focus.register(response.id, piece_rect);
        if index == selected {
            painter.rect_filled(piece_rect.shrink(3.0), theme.radii().component("control"), theme.colors.surface(3));
            painter.rect_stroke(piece_rect.shrink(3.0), theme.radii().component("control"), Stroke::new(1.0, theme.colors.accent()));
        }
        painter.text(
            piece_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            ty.medium(ty.meta),
            if index == selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        if focused {
            widgets::focus_ring(&painter, theme, piece_rect);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            chosen = Some(index);
        }
    }
    chosen
}

/// Track + knob slider. Returns the new fraction while the thumb is dragged.
pub fn slider(ui: &mut Ui, theme: &Theme, focus: &mut Focus, id: &str, track: Rect, fraction: f32) -> Option<f32> {
    let hit = Rect::from_min_max(Pos2::new(track.left() - 8.0, track.top() - 12.0), Pos2::new(track.right() + 8.0, track.bottom() + 12.0));
    let response = ui.interact(hit, egui::Id::new(("slider", id)), Sense::click_and_drag());
    let focused = focus.register(response.id, hit);
    let painter = ui.painter();
    painter.rect_filled(track, theme.radii().xs, theme.colors.surface(3));
    let filled = Rect::from_min_size(track.min, Vec2::new(track.width() * fraction.clamp(0.0, 1.0), track.height()));
    painter.rect_filled(filled, theme.radii().xs, theme.colors.accent());
    painter.circle_filled(
        Pos2::new(track.left() + track.width() * fraction.clamp(0.0, 1.0), track.center().y),
        6.0,
        theme.colors.accent(),
    );
    painter.circle_stroke(
        Pos2::new(track.left() + track.width() * fraction.clamp(0.0, 1.0), track.center().y),
        6.0,
        Stroke::new(1.0, theme.colors.on_accent()),
    );
    if focused {
        widgets::focus_ring(painter, theme, hit);
    }
    if response.dragged() || response.clicked() {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            if pos.x >= track.left() - 12.0 && pos.x <= track.right() + 12.0 {
                return Some(((pos.x - track.left()) / track.width()).clamp(0.0, 1.0));
            }
        }
    }
    None
}

/// A shared helper for the other screens: a settings-style section header.
pub fn section(painter: &egui::Painter, theme: &Theme, ty: &Type, x: f32, y: f32, text: &str) {
    painter.text(Pos2::new(x, y), Align2::LEFT_BOTTOM, text, ty.medium(ty.caption), theme.colors.text_tertiary());
}
