//! Application launcher: one search field, real filtering and real keyboard
//! navigation over the applications this build actually ships.

use crate::app::{Cmd, WindowId};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub struct LauncherState {
    pub query: String,
    pub selected: usize,
    pub request_focus: bool,
}

impl Default for LauncherState {
    fn default() -> Self {
        Self { query: String::new(), selected: 0, request_focus: false }
    }
}

impl LauncherState {
    pub fn apps() -> [WindowId; 20] {
        [WindowId::Files, WindowId::FilesTab, WindowId::Monitor, WindowId::Settings, WindowId::Assistant, WindowId::Store, WindowId::Recovery, WindowId::Hardware, WindowId::Power, WindowId::Connect, WindowId::Network, WindowId::DisplayAudio, WindowId::Dev, WindowId::Gaming, WindowId::Browser, WindowId::Spaces, WindowId::Organization, WindowId::Builder, WindowId::Terminal, WindowId::Timeline]
    }

    pub fn filtered(&self) -> Vec<WindowId> {
        let needle = self.query.trim().to_lowercase();
        Self::apps()
            .into_iter()
            .filter(|app| needle.is_empty() || app.app_name().to_lowercase().contains(&needle))
            .collect()
    }

    pub fn focus_search(&mut self) {
        self.request_focus = true;
    }
}

pub fn draw(
    state: &mut LauncherState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    screen: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    materials: &crate::materials::Materials, glass_opts: crate::materials::GlassOptions) {
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, theme.colors.surface(0).gamma_multiply(0.72));

    let width = 640.0_f32.min(screen.width() - 64.0);
    let results = state.filtered();
    let row_h = 44.0;
    let height = 96.0 + row_h * results.len().max(1) as f32 + 52.0;
    let rect = Rect::from_min_size(
        Pos2::new(screen.center().x - width / 2.0, screen.top() + 96.0),
        Vec2::new(width, height.min(screen.height() - 160.0)),
    );
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, rect, theme.radii().component("window"), "glass-thick", false);

    painter.text(Pos2::new(rect.left() + 20.0, rect.top() + 26.0), Align2::LEFT_BOTTOM, "Applications", ty.medium(ty.caption), theme.colors.text_tertiary());
    let field = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.top() + 36.0), Vec2::new(rect.width() - 32.0, 40.0));
    painter.rect_filled(field, theme.radii().component("input"), theme.colors.surface(1));
    painter.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_strong()));
    widgets::icon(&painter, Rect::from_center_size(Pos2::new(field.left() + 18.0, field.center().y), Vec2::splat(14.0)), Icon::Search, theme.colors.text_tertiary());
    let text_rect = Rect::from_min_max(Pos2::new(field.left() + 34.0, field.top() + 8.0), Pos2::new(field.right() - 70.0, field.bottom() - 8.0));
    let response = ui.put(
        text_rect,
        egui::TextEdit::singleline(&mut state.query)
            .hint_text("Search apps and settings")
            .font(ty.regular(ty.body))
            .frame(false)
            .desired_width(text_rect.width()),
    );
    if state.request_focus {
        response.request_focus();
        state.request_focus = false;
    }
    if response.has_focus() {
        widgets::focus_ring(&painter, theme, field);
    }
    painter.text(Pos2::new(field.right() - 12.0, field.center().y), Align2::RIGHT_CENTER, "Esc", ty.regular(ty.caption), theme.colors.text_tertiary());

    if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowDown)) {
        state.selected = (state.selected + 1).min(results.len().saturating_sub(1));
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowUp)) {
        state.selected = state.selected.saturating_sub(1);
    }

    let list_top = field.bottom() + 12.0;
    if results.is_empty() {
        painter.text(Pos2::new(rect.center().x, list_top + 40.0), Align2::CENTER_CENTER, format!("Nothing matches \"{}\"", state.query.trim()), ty.medium(ty.body), theme.colors.text_secondary());
        painter.text(Pos2::new(rect.center().x, list_top + 64.0), Align2::CENTER_CENTER, "Try Files, Monitor, Hardware or Aether", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    for (index, app) in results.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(rect.left() + 12.0, list_top + index as f32 * row_h), Vec2::new(rect.width() - 24.0, row_h - 4.0));
        let hit = ui.interact(row, egui::Id::new(("launcher-row", index)), Sense::click());
        let focused = focus.register(hit.id, row);
        let selected = state.selected == index;
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
        } else if hit.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        let glyph = match app {
            WindowId::Files => Icon::Files,
            WindowId::FilesTab => Icon::Files,
            WindowId::Monitor => Icon::Monitor,
            WindowId::Settings => Icon::Settings,
            WindowId::Assistant => Icon::Aether,
            WindowId::Store => Icon::Store,
            WindowId::Recovery => Icon::Shield,
            WindowId::Hardware => Icon::Chip,
            WindowId::Power => Icon::Bolt,
            WindowId::Connect => Icon::Network,
            WindowId::Network => Icon::Network,
            WindowId::DisplayAudio => Icon::Monitor,
            WindowId::Dev => Icon::Code,
            WindowId::Gaming => Icon::Gamepad,
            WindowId::Browser => Icon::Window,
            WindowId::Hub => Icon::Grid,
            WindowId::Spaces => Icon::Grid,
            WindowId::Skills => Icon::Aether,
            WindowId::Organization => Icon::Network,
            WindowId::Builder => Icon::Chip,
            WindowId::Terminal => Icon::Code,
            WindowId::Timeline => Icon::Refresh,
        };
        widgets::icon(&painter, Rect::from_center_size(Pos2::new(row.left() + 24.0, row.center().y), Vec2::splat(18.0)), glyph, theme.colors.text_secondary());
        painter.text(Pos2::new(row.left() + 46.0, row.center().y), Align2::LEFT_CENTER, app.app_name(), ty.medium(ty.body), theme.colors.text_primary());
        painter.text(Pos2::new(row.right() - 12.0, row.center().y), Align2::RIGHT_CENTER, if selected { "Enter to open" } else { "" }, ty.regular(ty.caption), theme.colors.text_tertiary());
        if hit.clicked() {
            state.selected = index;
        }
        if widgets::activated(ui.ctx(), &hit, focused) {
            state.selected = index;
            cmds.push(Cmd::LauncherLaunch(index));
        }
    }

    let footer = Rect::from_min_size(Pos2::new(rect.left() + 20.0, rect.bottom() - 36.0), Vec2::new(rect.width() - 40.0, 20.0));
    painter.line_segment([Pos2::new(footer.left(), footer.top()), Pos2::new(footer.right(), footer.top())], Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(Pos2::new(footer.left(), footer.center().y + 4.0), Align2::LEFT_CENTER, format!("{} apps in this build", LauncherState::apps().len()), ty.regular(ty.caption), theme.colors.text_tertiary());
    painter.text(Pos2::new(footer.right(), footer.center().y + 4.0), Align2::RIGHT_CENTER, "Up and down to move - Enter to open", ty.regular(ty.caption), theme.colors.text_tertiary());

    // Click outside closes the launcher.
    let outside = ui.interact(screen, egui::Id::new("launcher-outside"), Sense::click());
    if outside.clicked() {
        if let Some(pos) = outside.interact_pointer_pos() {
            if !rect.contains(pos) {
                cmds.push(Cmd::OpenLauncher(false));
            }
        }
    }
}
