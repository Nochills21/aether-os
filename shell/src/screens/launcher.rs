//! Application launcher: every installed application, Aether's own apps and
//! the Settings pages, with search, recent apps, groups and full keyboard
//! use (arrows move, Enter opens, Escape closes).

use std::collections::HashMap;

use crate::app::{Cmd, WindowId};
use crate::apps::{DesktopApp, Usage};
use crate::desktop_settings::DesktopCmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};

#[derive(Default)]
pub struct LauncherState {
    pub query: String,
    pub selected: usize,
    pub request_focus: bool,
    /// Decoded application icons by `Icon=` value; `None` when there is no
    /// PNG for it.
    icons: HashMap<String, Option<egui::TextureHandle>>,
    scroll_to_selected: bool,
}

/// One thing the launcher can open.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Shell(WindowId),
    App(usize),
    Setting(usize),
}

/// Aether's own applications, in the order the launcher shows them.
pub const SHELL_APPS: [WindowId; 21] = [
    WindowId::Browser,
    WindowId::Files,
    WindowId::Settings,
    WindowId::Terminal,
    WindowId::Store,
    WindowId::Monitor,
    WindowId::Network,
    WindowId::DisplayAudio,
    WindowId::Power,
    WindowId::Hardware,
    WindowId::Recovery,
    WindowId::Assistant,
    WindowId::Weather,
    WindowId::Tasky,
    WindowId::Calendar,
    WindowId::Connect,
    WindowId::Spaces,
    WindowId::Timeline,
    WindowId::Gaming,
    WindowId::Dev,
    WindowId::Trash,
];

pub fn shell_icon(id: WindowId) -> Icon {
    match id {
        WindowId::Files | WindowId::FilesTab => Icon::Files,
        WindowId::Monitor => Icon::Monitor,
        WindowId::Settings => Icon::Settings,
        WindowId::Assistant | WindowId::Skills => Icon::Aether,
        WindowId::Store => Icon::Store,
        WindowId::Recovery => Icon::Shield,
        WindowId::Hardware | WindowId::Builder => Icon::Chip,
        WindowId::Power => Icon::Bolt,
        WindowId::Connect | WindowId::Network | WindowId::Organization => Icon::Network,
        WindowId::DisplayAudio => Icon::Volume,
        WindowId::Dev | WindowId::Terminal => Icon::Code,
        WindowId::Gaming => Icon::Gamepad,
        WindowId::Browser => Icon::Globe,
        WindowId::Hub | WindowId::Spaces => Icon::Grid,
        WindowId::Timeline => Icon::Refresh,
        WindowId::Weather => Icon::Sun,
        WindowId::Trash => Icon::Trash,
        WindowId::Tasky => Icon::Tasks,
        WindowId::Calendar => Icon::Calendar,
    }
}

/// The usage key for an entry, shared by the recent list and the counts.
pub fn usage_key(entry: &Entry, apps: &[DesktopApp]) -> Option<String> {
    match entry {
        Entry::Shell(id) => Some(format!("aether:{}", id.key())),
        Entry::App(i) => apps.get(*i).map(|a| a.id.clone()),
        Entry::Setting(_) => None,
    }
}

impl LauncherState {
    pub fn focus_search(&mut self) {
        self.request_focus = true;
    }

    /// Entries in the order they are drawn: search results when there is a
    /// query, otherwise recent apps, Aether's apps and every group.
    pub fn sections(&self, apps: &[DesktopApp], usage: &Usage) -> Vec<(String, Vec<Entry>)> {
        let needle = self.query.trim().to_lowercase();
        if !needle.is_empty() {
            let mut hits: Vec<(u32, Entry)> = Vec::new();
            for id in SHELL_APPS {
                let name = id.app_name();
                if crate::apps::contains_folded(name, &needle) {
                    hits.push((if crate::apps::starts_with_folded(name, &needle) { 0 } else { 1 }, Entry::Shell(id)));
                }
            }
            for (i, app) in apps.iter().enumerate() {
                if app.matches_lower(&needle) {
                    hits.push((if crate::apps::starts_with_folded(&app.name, &needle) { 0 } else { 2 }, Entry::App(i)));
                }
            }
            hits.sort_by_key(|(rank, _)| *rank);
            let mut sections = vec![("Applications".to_string(), hits.into_iter().map(|(_, e)| e).collect::<Vec<_>>())];
            let settings: Vec<Entry> = crate::screens::settings::SECTIONS
                .iter()
                .enumerate()
                .filter(|(i, (label, _))| crate::apps::contains_folded(label, &needle) || crate::screens::settings::index_matches(*i, &needle))
                .map(|(i, _)| Entry::Setting(i))
                .collect();
            if !settings.is_empty() {
                sections.push(("Settings".to_string(), settings));
            }
            sections.retain(|(_, e)| !e.is_empty());
            return sections;
        }
        let mut sections = Vec::new();
        let recent: Vec<Entry> = usage
            .recent(6)
            .into_iter()
            .filter_map(|key| {
                if let Some(shell) = key.strip_prefix("aether:") {
                    SHELL_APPS.iter().find(|id| id.key() == shell).map(|id| Entry::Shell(*id))
                } else {
                    apps.iter().position(|a| a.id == key).map(Entry::App)
                }
            })
            .collect();
        if !recent.is_empty() {
            sections.push(("Recent".to_string(), recent));
        }
        sections.push(("AetherOS".to_string(), SHELL_APPS.iter().map(|id| Entry::Shell(*id)).collect()));
        for group in crate::apps::GROUPS {
            let mut members: Vec<usize> = (0..apps.len()).filter(|i| apps[*i].group() == group).collect();
            members.sort_by_cached_key(|i| apps[*i].name.to_lowercase());
            if !members.is_empty() {
                sections.push((group.to_string(), members.into_iter().map(Entry::App).collect()));
            }
        }
        sections
    }

    fn icon(&mut self, ctx: &egui::Context, name: &str, budget: &mut u32) -> Option<egui::TextureId> {
        if let Some(found) = self.icons.get(name) {
            return found.as_ref().map(|t| t.id());
        }
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        let texture = crate::apps::icon_file(name).and_then(|path| crate::desktop_settings::load_picture(&path).ok()).map(|image| ctx.load_texture(format!("app-icon-{name}"), image, egui::TextureOptions::LINEAR));
        let id = texture.as_ref().map(|t| t.id());
        self.icons.insert(name.to_string(), texture);
        id
    }
}

fn activate(entry: &Entry, apps: &[DesktopApp], cmds: &mut Vec<Cmd>) {
    match entry {
        Entry::Shell(id) => cmds.push(Cmd::Desktop(DesktopCmd::OpenShellApp(*id))),
        Entry::App(i) => {
            if let Some(app) = apps.get(*i) {
                cmds.push(Cmd::Desktop(DesktopCmd::LaunchApp(app.id.clone())));
            }
        }
        Entry::Setting(i) => {
            cmds.push(Cmd::Desktop(DesktopCmd::OpenShellApp(WindowId::Settings)));
            cmds.push(Cmd::SettingsSection(*i));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    state: &mut LauncherState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    screen: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
    apps: &[DesktopApp],
    usage: &Usage,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(screen, 0.0, theme.colors.surface(0).gamma_multiply(0.72));

    let width = 880.0_f32.min(screen.width() - 48.0);
    let top = screen.top() + (screen.height() * 0.08).clamp(40.0, 96.0);
    let rect = Rect::from_min_max(Pos2::new(screen.center().x - width / 2.0, top), Pos2::new(screen.center().x + width / 2.0, screen.bottom() - (screen.height() * 0.1).clamp(72.0, 120.0)));
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, rect, theme.radii().component("window"), "glass-thick", false);

    // Search field.
    let field = Rect::from_min_size(Pos2::new(rect.left() + 20.0, rect.top() + 20.0), Vec2::new(rect.width() - 40.0, 44.0));
    painter.rect_filled(field, theme.radii().component("input"), theme.colors.surface(1));
    painter.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_strong()));
    widgets::icon(&painter, Rect::from_center_size(Pos2::new(field.left() + 20.0, field.center().y), Vec2::splat(16.0)), Icon::Search, theme.colors.text_tertiary());
    let text_rect = Rect::from_min_max(Pos2::new(field.left() + 40.0, field.top() + 8.0), Pos2::new(field.right() - 60.0, field.bottom() - 8.0));
    let before = state.query.clone();
    let response = ui.put(
        text_rect,
        egui::TextEdit::singleline(&mut state.query)
            .hint_text("Search applications and settings")
            .font(ty.regular(ty.body * 1.1))
            .frame(false)
            .desired_width(text_rect.width()),
    );
    if state.query != before {
        state.selected = 0;
        state.scroll_to_selected = true;
    }
    if state.request_focus {
        response.request_focus();
        state.request_focus = false;
    }
    painter.text(Pos2::new(field.right() - 14.0, field.center().y), Align2::RIGHT_CENTER, "Esc", ty.regular(ty.caption), theme.colors.text_tertiary());

    let sections = state.sections(apps, usage);
    let flat: Vec<&Entry> = sections.iter().flat_map(|(_, e)| e.iter()).collect();
    let tile = Vec2::new(120.0, 104.0);
    let list = Rect::from_min_max(Pos2::new(rect.left() + 12.0, field.bottom() + 12.0), Pos2::new(rect.right() - 12.0, rect.bottom() - 40.0));
    let cols = (((list.width() - 16.0) / tile.x).floor() as usize).max(1);

    // Keyboard: arrows move through the grid, Enter opens.
    let (left, right, up, down, enter) = ui.ctx().input(|i| {
        (
            i.key_pressed(egui::Key::ArrowLeft),
            i.key_pressed(egui::Key::ArrowRight),
            i.key_pressed(egui::Key::ArrowUp),
            i.key_pressed(egui::Key::ArrowDown),
            i.key_pressed(egui::Key::Enter),
        )
    });
    let typing = response.has_focus() && !state.query.is_empty();
    if !flat.is_empty() {
        let last = flat.len() - 1;
        if right && !typing {
            state.selected = (state.selected + 1).min(last);
            state.scroll_to_selected = true;
        }
        if left && !typing {
            state.selected = state.selected.saturating_sub(1);
            state.scroll_to_selected = true;
        }
        if down {
            state.selected = (state.selected + cols).min(last);
            state.scroll_to_selected = true;
        }
        if up {
            state.selected = state.selected.saturating_sub(cols);
            state.scroll_to_selected = true;
        }
        state.selected = state.selected.min(last);
        if enter {
            if let Some(entry) = flat.get(state.selected) {
                activate(entry, apps, cmds);
            }
        }
    }

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    child.set_clip_rect(list);
    let mut budget = 6u32;
    let ctx = ui.ctx().clone();
    egui::ScrollArea::vertical().id_salt("launcher-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        if flat.is_empty() {
            ui.add_space(48.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(format!("Nothing matches \"{}\"", state.query.trim())).font(ty.medium(ty.body)).color(theme.colors.text_secondary()));
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Install more applications from the Store.").font(ty.regular(ty.meta)).color(theme.colors.text_tertiary()));
            });
            return;
        }
        let mut flat_index = 0usize;
        for (title, entries) in &sections {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(title).font(ty.medium(ty.meta)).color(theme.colors.text_tertiary()));
            ui.add_space(4.0);
            let rows = entries.len().div_ceil(cols);
            let (block, _) = ui.allocate_exact_size(Vec2::new(cols as f32 * tile.x, rows as f32 * tile.y), Sense::hover());
            for (n, entry) in entries.iter().enumerate() {
                let cell = Rect::from_min_size(Pos2::new(block.left() + (n % cols) as f32 * tile.x, block.top() + (n / cols) as f32 * tile.y), tile).shrink(4.0);
                let index = flat_index + n;
                let hit = ui.interact(cell, egui::Id::new(("launcher-tile", title.as_str(), n)), Sense::click());
                let focused = focus.register(hit.id, cell);
                let selected = state.selected == index;
                let painter = ui.painter();
                if selected {
                    painter.rect_filled(cell, theme.radii().component("control"), theme.colors.surface(3));
                    painter.rect_stroke(cell, theme.radii().component("control"), Stroke::new(1.0, theme.colors.accent()));
                    if state.scroll_to_selected {
                        ui.scroll_to_rect(cell, None);
                        state.scroll_to_selected = false;
                    }
                } else if hit.hovered() {
                    painter.rect_filled(cell, theme.radii().component("control"), theme.colors.surface(2));
                }
                if focused {
                    widgets::focus_ring(painter, theme, cell);
                }
                let icon_rect = Rect::from_center_size(Pos2::new(cell.center().x, cell.top() + 32.0), Vec2::splat(44.0));
                let (name, tip) = match entry {
                    Entry::Shell(id) => {
                        // The same coloured tile as the dock and the desktop
                        // shortcuts, so one app has one face everywhere.
                        widgets::app_tile(painter, theme, icon_rect, shell_icon(*id), id.key(), theme.radii().component("card"), 24.0);
                        (id.app_name().to_string(), id.app_name().to_string())
                    }
                    Entry::Setting(i) => {
                        let (label, icon) = crate::screens::settings::SECTIONS[*i];
                        painter.rect_filled(icon_rect, 12.0, theme.colors.surface(3));
                        widgets::icon(painter, icon_rect.shrink(11.0), icon, theme.colors.text_secondary());
                        (label.to_string(), format!("Settings: {label}"))
                    }
                    Entry::App(i) => {
                        let app = &apps[*i];
                        match state.icon(&ctx, &app.icon, &mut budget) {
                            Some(texture) => {
                                ui.painter().image(texture, icon_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                            }
                            None => {
                                let painter = ui.painter();
                                painter.rect_filled(icon_rect, 12.0, theme.colors.surface(3));
                                let letter = app.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                                painter.text(icon_rect.center(), Align2::CENTER_CENTER, letter, ty.semibold(20.0), theme.colors.text_primary());
                            }
                        }
                        (app.name.clone(), if app.comment.is_empty() { app.name.clone() } else { format!("{}: {}", app.name, app.comment) })
                    }
                };
                let font = ty.regular(ty.meta);
                let label = widgets::ellipsis(ui.painter(), &name, font.clone(), cell.width() - 10.0);
                ui.painter().text(Pos2::new(cell.center().x, icon_rect.bottom() + 10.0), Align2::CENTER_TOP, label, font, theme.colors.text_primary());
                let hit = hit.on_hover_text(tip);
                if hit.hovered() && hit.ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
                    state.selected = index;
                }
                if widgets::activated(ui.ctx(), &hit, focused) {
                    state.selected = index;
                    activate(entry, apps, cmds);
                }
            }
            flat_index += entries.len();
        }
    });
    if budget == 0 {
        ui.ctx().request_repaint();
    }

    let footer_y = rect.bottom() - 22.0;
    painter.line_segment([Pos2::new(rect.left() + 20.0, rect.bottom() - 40.0), Pos2::new(rect.right() - 20.0, rect.bottom() - 40.0)], Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(Pos2::new(rect.left() + 20.0, footer_y), Align2::LEFT_CENTER, format!("{} applications", apps.len() + SHELL_APPS.len()), ty.regular(ty.caption), theme.colors.text_tertiary());
    painter.text(Pos2::new(rect.right() - 20.0, footer_y), Align2::RIGHT_CENTER, "Arrows to move · Enter to open · Esc to close", ty.regular(ty.caption), theme.colors.text_tertiary());

    // A click outside the panel closes the launcher.
    let outside = ui.interact(screen, egui::Id::new("launcher-outside"), Sense::click());
    if outside.clicked() {
        if let Some(pos) = outside.interact_pointer_pos() {
            if !rect.contains(pos) {
                cmds.push(Cmd::OpenLauncher(false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, categories: &[&str]) -> DesktopApp {
        DesktopApp {
            id: id.into(),
            name: name.into(),
            comment: String::new(),
            exec: id.into(),
            icon: String::new(),
            categories: categories.iter().map(|c| c.to_string()).collect(),
            keywords: Vec::new(),
            terminal: false,
            path: Default::default(),
        }
    }

    #[test]
    fn empty_query_lists_recent_then_aether_then_groups() {
        let apps = vec![app("firefox-esr", "Firefox ESR", &["Network", "WebBrowser"]), app("mousepad", "Mousepad", &["Utility", "TextEditor"])];
        let mut usage = Usage::default();
        usage.record("mousepad", 10);
        usage.record("aether:settings", 20);
        let state = LauncherState::default();
        let sections = state.sections(&apps, &usage);
        assert_eq!(sections[0].0, "Recent");
        assert_eq!(sections[0].1, vec![Entry::Shell(WindowId::Settings), Entry::App(1)]);
        assert_eq!(sections[1].0, "AetherOS");
        assert!(sections.iter().any(|(t, e)| t == "Internet" && e == &vec![Entry::App(0)]));
        assert!(sections.iter().any(|(t, e)| t == "Office" && e == &vec![Entry::App(1)]));
    }

    #[test]
    fn search_ranks_prefix_matches_first_and_finds_settings() {
        let apps = vec![app("org.gnome.Calculator", "Calculator", &["Utility"]), app("fileroller", "Archive Manager", &["Utility"])];
        let mut state = LauncherState::default();
        state.query = "files".into();
        let sections = state.sections(&apps, &Usage::default());
        assert_eq!(sections[0].1[0], Entry::Shell(WindowId::Files));
        state.query = "mouse".into();
        let sections = state.sections(&apps, &Usage::default());
        assert!(sections.iter().any(|(t, e)| t == "Settings" && e.contains(&Entry::Setting(3))));
    }

    #[test]
    fn query_folding_and_group_order_are_case_insensitive() {
        let apps = vec![
            app("zeta", "zeta tool", &["Utility"]),
            app("alpha", "Alpha Tool", &["Utility"]),
            app("beta", "Beta Tool", &["Utility"]),
        ];
        let state = LauncherState::default();
        let sections = state.sections(&apps, &Usage::default());
        let utility = sections.iter().find(|(t, _)| t == "System").expect("system group");
        assert_eq!(utility.1, vec![Entry::App(1), Entry::App(2), Entry::App(0)]);
        let mut search = LauncherState::default();
        search.query = "ALPHA".into();
        let found = search.sections(&apps, &Usage::default());
        assert_eq!(found[0].1, vec![Entry::App(1)]);
    }
}
