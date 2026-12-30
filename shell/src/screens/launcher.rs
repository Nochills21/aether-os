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
    /// Sidebar category: 0 is All Apps, then the six reference groups and System.
    pub category: usize,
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
    widgets::app_icon(id.key(), Icon::Window)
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
const CATEGORIES: [(&str, Icon); 8] = [
    ("All Apps", Icon::Grid),
    ("Internet", Icon::Network),
    ("Productivity", Icon::Doc),
    ("Media", Icon::Music),
    ("Graphics", Icon::Image),
    ("Games", Icon::Gamepad),
    ("Utilities", Icon::ControlCenter),
    ("System", Icon::Settings),
];

fn group_entries(index: usize, apps: &[DesktopApp]) -> Vec<Entry> {
    let matching = |name: &str| -> Vec<Entry> {
        let mut members: Vec<usize> = (0..apps.len()).filter(|i| apps[*i].group() == name).collect();
        members.sort_by_cached_key(|i| apps[*i].name.to_lowercase());
        members.into_iter().map(Entry::App).collect()
    };
    let shells = |ids: &[WindowId]| -> Vec<Entry> { ids.iter().copied().map(Entry::Shell).collect() };
    match index {
        0 => {
            let mut out = shells(&SHELL_APPS);
            let mut members: Vec<usize> = (0..apps.len()).collect();
            members.sort_by_cached_key(|i| (apps[*i].group(), apps[*i].name.to_lowercase()));
            out.extend(members.into_iter().map(Entry::App));
            out
        }
        1 => {
            let mut out = shells(&[WindowId::Browser, WindowId::Connect, WindowId::Network]);
            out.extend(matching("Internet"));
            out
        }
        2 => {
            let mut out = shells(&[WindowId::Tasky, WindowId::Calendar, WindowId::Weather]);
            out.extend(matching("Office"));
            out
        }
        3 => {
            let mut out = shells(&[WindowId::Weather, WindowId::Gaming]);
            out.extend(matching("Media"));
            out
        }
        4 => {
            let mut out = shells(&[WindowId::Spaces]);
            out.extend(matching("Graphics"));
            out
        }
        5 => {
            let mut out = shells(&[WindowId::Gaming]);
            let mut members: Vec<usize> = (0..apps.len())
                .filter(|i| apps[*i].categories.iter().any(|c| c == "Game"))
                .collect();
            members.sort_by_cached_key(|i| apps[*i].name.to_lowercase());
            out.extend(members.into_iter().map(Entry::App));
            out
        }
        6 => {
            let mut out = shells(&[WindowId::Files, WindowId::Trash, WindowId::Tasky]);
            out.extend(matching("Other"));
            out
        }
        7 => {
            let mut out = shells(&[
                WindowId::Settings,
                WindowId::Monitor,
                WindowId::DisplayAudio,
                WindowId::Power,
                WindowId::Hardware,
                WindowId::Recovery,
                WindowId::Dev,
                WindowId::Terminal,
                WindowId::Store,
                WindowId::Assistant,
                WindowId::Timeline,
            ]);
            out.extend(matching("System"));
            out.extend(matching("Development"));
            out
        }
        _ => Vec::new(),
    }
}

/// Concise launcher labels so every tile keeps its full name on one line.
fn short_name(id: WindowId) -> &'static str {
    match id {
        WindowId::Browser => "Browser",
        WindowId::Terminal => "Terminal",
        WindowId::Store => "Store",
        WindowId::Monitor => "Monitor",
        WindowId::DisplayAudio => "Displays",
        WindowId::Hardware => "Hardware",
        WindowId::Recovery => "Recovery",
        WindowId::Assistant => "Aether AI",
        WindowId::Timeline => "Activity",
        WindowId::Dev => "Aether Dev",
        WindowId::Network => "Network",
        WindowId::Power => "Power",
        WindowId::Connect => "Connect",
        WindowId::Spaces => "Spaces",
        other => other.app_name(),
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
    // Scrim dims the desktop so the frosted panel reads as one focused layer.
    painter.rect_filled(screen, 0.0, theme.colors.surface(0).gamma_multiply(0.62));

    // Reference proportions: about 580 x 470, sitting lower-left to centre.
    let width = 580.0_f32.min(screen.width() - 48.0);
    let height = 470.0_f32.min(screen.height() - crate::redesign::PANEL_HEIGHT - 56.0);
    let left = screen.left() + (screen.width() * 0.10).clamp(24.0, 176.0);
    let x = left.min(screen.right() - width - 24.0).max(screen.left() + 24.0);
    // Clear the floating dock below the panel with a small gap.
    let bottom_margin = 88.0_f32.max(screen.height() * 0.04);
    let top = (screen.bottom() - height - bottom_margin).max(screen.top() + crate::redesign::PANEL_HEIGHT + 16.0);
    let rect = Rect::from_min_size(Pos2::new(x, top), Vec2::new(width, height));
    let glass = glass_opts.context(theme, materials, 1.0);
    let panel_radius = (theme.radii().component("window") + 10.0).min(22.0);
    crate::materials::shadow(&painter, rect, panel_radius, theme.mode == crate::tokens::Mode::Light);
    crate::materials::panel(&painter, &glass, rect, panel_radius, "glass-thick", false);

    // Register the outside-click target before any panel control: controls
    // registered later sit on top and receive their own clicks, and only a
    // click beyond the panel closes the launcher.
    let outside = ui.interact(screen, egui::Id::new("launcher-outside"), Sense::click());
    if outside.clicked() {
        if let Some(pos) = outside.interact_pointer_pos() {
            if !rect.contains(pos) {
                cmds.push(Cmd::OpenLauncher(false));
            }
        }
    }

    // Search row with magnifier, placeholder and key chip.
    let pad = 18.0;
    let field = Rect::from_min_size(Pos2::new(rect.left() + pad, rect.top() + pad), Vec2::new(rect.width() - pad * 2.0, 44.0));
    let input_radius = theme.radii().component("card");
    painter.rect_filled(field, input_radius, theme.colors.surface(1).gamma_multiply(0.62));
    painter.rect_stroke(field, input_radius, Stroke::new(1.0, theme.colors.border_subtle().gamma_multiply(0.9)));
    widgets::icon(&painter, Rect::from_center_size(Pos2::new(field.left() + 21.0, field.center().y), Vec2::splat(17.0)), Icon::Search, theme.colors.text_tertiary());
    let text_rect = Rect::from_min_max(Pos2::new(field.left() + 43.0, field.top() + 9.0), Pos2::new(field.right() - 72.0, field.bottom() - 9.0));
    let before = state.query.clone();
    let response = ui.put(
        text_rect,
        egui::TextEdit::singleline(&mut state.query)
            .hint_text("Search applications...")
            .font(ty.regular(ty.body))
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
    if response.has_focus() {
        painter.rect_stroke(field, input_radius, Stroke::new(1.4, theme.colors.accent().gamma_multiply(0.85)));
    }
    let keycap = Rect::from_min_size(Pos2::new(field.right() - 58.0, field.center().y - 12.0), Vec2::new(44.0, 24.0));
    painter.rect_filled(keycap, theme.radii().component("input"), theme.colors.surface(3).gamma_multiply(0.62));
    painter.rect_stroke(keycap, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
    painter.text(keycap.center(), Align2::CENTER_CENTER, "Ctrl K", ty.regular(ty.caption), theme.colors.text_tertiary());

    // Body: sidebar on the left, four-column icon grid on the right.
    let body = Rect::from_min_max(Pos2::new(rect.left() + pad, field.bottom() + 14.0), Pos2::new(rect.right() - pad, rect.bottom() - pad));
    let sidebar_w = 140.0_f32.min((body.width() * 0.30).max(112.0));
    let sidebar = Rect::from_min_max(body.min, Pos2::new(body.left() + sidebar_w, body.bottom()));
    let grid_rect = Rect::from_min_max(Pos2::new(sidebar.right() + 14.0, body.top()), body.max);
    painter.line_segment(
        [Pos2::new(sidebar.right() + 5.0, body.top() + 4.0), Pos2::new(sidebar.right() + 5.0, body.bottom() - 4.0)],
        Stroke::new(1.0, theme.colors.border_subtle().gamma_multiply(0.75)),
    );

    let searching = !state.query.trim().is_empty();
    let mut sidebar_choice: Option<usize> = None;
    for (index, (label, icon)) in CATEGORIES.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left(), sidebar.top() + index as f32 * 33.0), Vec2::new(sidebar.width() - 6.0, 30.0));
        let resp = ui.interact(row, egui::Id::new(("launcher-cat", index)), Sense::click());
        let focused = focus.register(resp.id, row);
        let selected = state.category == index && !searching;
        let pill_radius = row.height() * 0.5;
        if selected {
            painter.rect_filled(row, pill_radius, theme.colors.accent().gamma_multiply(0.22));
            painter.rect_stroke(row, pill_radius, Stroke::new(1.0, theme.colors.accent().gamma_multiply(0.35)));
        } else if resp.hovered() {
            painter.rect_filled(row, pill_radius, theme.colors.surface(3).gamma_multiply(0.50));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        let ink = if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() };
        widgets::icon(&painter, Rect::from_center_size(Pos2::new(row.left() + 17.0, row.center().y), Vec2::splat(16.0)), *icon, if selected { theme.colors.accent() } else { ink });
        painter.text(Pos2::new(row.left() + 35.0, row.center().y), Align2::LEFT_CENTER, *label, if selected { ty.medium(ty.meta) } else { ty.regular(ty.meta) }, ink);
        if widgets::activated(ui.ctx(), &resp, focused) {
            sidebar_choice = Some(index);
        }
    }
    if let Some(choice) = sidebar_choice {
        state.category = choice;
        state.selected = 0;
        state.scroll_to_selected = true;
        if searching {
            state.query.clear();
        }
        state.request_focus = false;
    }
    // Power sits at the bottom of the sidebar, separated by a small gap.
    let power = Rect::from_min_size(Pos2::new(sidebar.left(), sidebar.bottom() - 30.0), Vec2::new(sidebar.width() - 6.0, 30.0));
    painter.line_segment(
        [Pos2::new(sidebar.left() + 8.0, power.top() - 8.0), Pos2::new(sidebar.right() - 10.0, power.top() - 8.0)],
        Stroke::new(1.0, theme.colors.border_subtle().gamma_multiply(0.7)),
    );
    let presp = ui.interact(power, egui::Id::new("launcher-power"), Sense::click());
    let pfocused = focus.register(presp.id, power);
    if presp.hovered() {
        painter.rect_filled(power, power.height() * 0.5, theme.colors.surface(3).gamma_multiply(0.50));
    }
    if pfocused {
        widgets::focus_ring(&painter, theme, power);
    }
    widgets::icon(&painter, Rect::from_center_size(Pos2::new(power.left() + 17.0, power.center().y), Vec2::splat(16.0)), Icon::Bolt, if presp.hovered() { theme.colors.text_primary() } else { theme.colors.text_secondary() });
    painter.text(Pos2::new(power.left() + 35.0, power.center().y), Align2::LEFT_CENTER, "Power", ty.regular(ty.meta), if presp.hovered() { theme.colors.text_primary() } else { theme.colors.text_secondary() });
    if widgets::activated(ui.ctx(), &presp, pfocused) {
        cmds.push(Cmd::QuitDialog);
    }

    let sections = state.sections(apps, usage);
    let flat: Vec<Entry> = if searching {
        sections.iter().flat_map(|(_, entries)| entries.iter().cloned()).collect()
    } else {
        group_entries(state.category, apps)
    };
    // Three clean rows fill the grid height: 4 x 3 icons are fully visible and
    // the rest scroll into view without a clipped fourth row.
    let cols = 4usize;
    let tile = Vec2::new((grid_rect.width() / cols as f32).max(82.0), (grid_rect.height() / 3.0).clamp(96.0, 124.0));
    let list = grid_rect;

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
    let section_key = if searching { format!("search-{}", state.query.trim().to_lowercase()) } else { CATEGORIES[state.category].0.to_string() };
    egui::ScrollArea::vertical().id_salt("launcher-scroll").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded).show(&mut child, |ui| {
        if flat.is_empty() {
            ui.add_space(56.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(format!("Nothing matches \"{}\"", state.query.trim())).font(ty.medium(ty.body)).color(theme.colors.text_secondary()));
                ui.add_space(6.0);
                ui.label(egui::RichText::new("Try a shorter word, or pick another category.").font(ty.regular(ty.meta)).color(theme.colors.text_tertiary()));
            });
            return;
        }
        let rows = flat.len().div_ceil(cols);
        let (block, _) = ui.allocate_exact_size(Vec2::new(cols as f32 * tile.x, rows as f32 * tile.y), Sense::hover());
        for (index, entry) in flat.iter().enumerate() {
            let cell = Rect::from_min_size(
                Pos2::new(block.left() + (index % cols) as f32 * tile.x, block.top() + (index / cols) as f32 * tile.y),
                tile,
            )
            .shrink(3.0);
            let hit = ui.interact(cell, egui::Id::new(("launcher-tile", section_key.as_str(), index)), Sense::click());
            let focused = focus.register(hit.id, cell);
            let selected = state.selected == index;
            let painter = ui.painter();
            let card_radius = theme.radii().component("card");
            if selected {
                painter.rect_filled(cell, card_radius, theme.colors.surface(3).gamma_multiply(0.72));
                painter.rect_stroke(cell, card_radius, Stroke::new(1.2, theme.colors.accent().gamma_multiply(0.85)));
                if state.scroll_to_selected {
                    ui.scroll_to_rect(cell, None);
                    state.scroll_to_selected = false;
                }
            } else if hit.hovered() {
                painter.rect_filled(cell, card_radius, theme.colors.surface(2).gamma_multiply(0.55));
            }
            if focused {
                widgets::focus_ring(painter, theme, cell);
            }
            let icon_rect = Rect::from_center_size(Pos2::new(cell.center().x, cell.top() + cell.height() * 0.37), Vec2::splat(52.0));
            let (name, tip) = match entry {
                Entry::Shell(id) => {
                    // One jewel tile family everywhere: dock, launcher, title bar.
                    widgets::app_tile(painter, theme, icon_rect, shell_icon(*id), id.key(), card_radius, 27.0);
                    (short_name(*id).to_string(), id.app_name().to_string())
                }
                Entry::Setting(i) => {
                    let (label, icon) = crate::screens::settings::SECTIONS[*i];
                    widgets::app_tile(painter, theme, icon_rect, icon, "settings", card_radius, 25.0);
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
                            painter.rect_filled(icon_rect, icon_rect.width() * 0.30, theme.colors.surface(3).gamma_multiply(0.72));
                            painter.rect_stroke(icon_rect, icon_rect.width() * 0.30, Stroke::new(1.0, theme.colors.border_subtle()));
                            let letter = app.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
                            painter.text(icon_rect.center(), Align2::CENTER_CENTER, letter, ty.semibold(20.0), theme.colors.text_primary());
                        }
                    }
                    (app.name.clone(), if app.comment.is_empty() { app.name.clone() } else { format!("{}: {}", app.name, app.comment) })
                }
            };
            let font = ty.regular(ty.meta);
            let label = widgets::ellipsis(ui.painter(), &name, font.clone(), cell.width() - 8.0);
            ui.painter().text(Pos2::new(cell.center().x, icon_rect.bottom() + 9.0), Align2::CENTER_TOP, label, font, theme.colors.text_primary());
            let hit = hit.on_hover_text(tip);
            if hit.hovered() && hit.ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
                state.selected = index;
            }
            if widgets::activated(ui.ctx(), &hit, focused) {
                state.selected = index;
                activate(entry, apps, cmds);
            }
        }
    });
    if budget == 0 {
        ui.ctx().request_repaint();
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
    fn unfinished_internal_tools_are_not_exposed_in_launcher_categories() {
        let hidden = [
            WindowId::Organization,
            WindowId::Builder,
            WindowId::Skills,
            WindowId::Hub,
        ];
        for category in 0..CATEGORIES.len() {
            let entries = group_entries(category, &[]);
            for id in hidden {
                assert!(
                    !entries.contains(&Entry::Shell(id)),
                    "{:?} must not appear in launcher category {}",
                    id,
                    CATEGORIES[category].0
                );
            }
        }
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
