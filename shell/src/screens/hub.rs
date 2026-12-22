//! Aether Hub (missions 35–56 surfaces).
//!
//! One window, ten sections, every control wired to a real engine or a
//! registered action. The Hub draws in Aether's own language: a quiet rail, one
//! accent, hairline borders and IBM Plex, no dashboards or copied layouts.

use eframe::egui::{self, Align2, Pos2, Rect, Sense, Ui, Vec2};

use crate::app::{Cmd, ShellCore};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus};


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Home,
    Files,
    Clipboard,
    Apps,
    Focus,
    Automate,
    System,
    Look,
    Access,
    Studio,
    Modules,
    Developer,
}

impl Section {
    pub const ALL: [Section; 12] = [
        Section::Home,
        Section::Files,
        Section::Clipboard,
        Section::Apps,
        Section::Focus,
        Section::Automate,
        Section::System,
        Section::Look,
        Section::Access,
        Section::Studio,
        Section::Modules,
        Section::Developer,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Section::Home => "Home",
            Section::Files => "Files",
            Section::Clipboard => "Clipboard",
            Section::Apps => "Apps",
            Section::Focus => "Focus",
            Section::Automate => "Automate",
            Section::System => "System",
            Section::Look => "Look",
            Section::Access => "Access",
            Section::Studio => "Studio",
            Section::Modules => "Modules",
            Section::Developer => "Developer",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Section::Home => "What is on, what changed, what needs you.",
            Section::Files => "Tabs, two panes, previews and real file operations.",
            Section::Clipboard => "Recent copies, pins and privacy.",
            Section::Apps => "Every application this machine offers.",
            Section::Focus => "Profiles that change the whole desk at once.",
            Section::Automate => "Workflows that run registered actions.",
            Section::System => "Health, displays and sound from the platform.",
            Section::Look => "Themes, widgets and visual profiles.",
            Section::Access => "Type, contrast, motion and permissions.",
            Section::Studio => "Captures, backups and updates.",
            Section::Modules => "Turn features on and off. The core stays on.",
            Section::Developer => "Actions, events, extensions and the SDK.",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HubState {
    pub section: Section,
    pub query: String,
    pub new_name: String,
    pub accent: String,
    pub region_note: String,
    pub picked_workflow: u64,
    pub picked_shot: u64,
    pub file_query: String,
    pub folder_name: String,
    pub rename_to: String,
    pub rename_target: Option<std::path::PathBuf>,
    pub found: Vec<(String, String)>,
    pub collection_name: String,
    pub collection_pick: u64,
    pub drag_from: Option<std::path::PathBuf>,
    pub drag_target: Option<std::path::PathBuf>,
    pub menu_path: Option<std::path::PathBuf>,
    pub menu_at: Option<Pos2>,
}

impl Default for HubState {
    fn default() -> Self {
        Self {
            section: Section::Home,
            query: String::new(),
            new_name: String::new(),
            accent: crate::branding::HUB_DEFAULT_ACCENT.into(),
            region_note: "400×300 from the top-left corner".into(),
            picked_workflow: 0,
            picked_shot: 0,
            file_query: String::new(),
            folder_name: String::new(),
            rename_to: String::new(),
            rename_target: None,
            found: Vec::new(),
            collection_name: String::new(),
            collection_pick: 0,
            drag_from: None,
            drag_target: None,
            menu_path: None,
            menu_at: None,
        }
    }
}

struct Ui2<'a> {
    ui: &'a mut Ui,
    painter: egui::Painter,
    theme: Theme,
    ty: Type,
    focus: &'a mut Focus,
    /// Accessibility setting: grow hit areas without moving the paint.
    targets: bool,
}

impl<'a> Ui2<'a> {
    fn button(&mut self, rect: Rect, id: &str, label: &str, accent: bool, enabled: bool) -> bool {
        let hit = if self.targets { rect.expand(3.0) } else { rect };
        let resp = self.ui.interact(hit, egui::Id::new(("hub", id)), Sense::click());
        let focused = self.focus.register(resp.id, rect);
        let states = crate::a11y_tree::States { disabled: !enabled, selected: accent, ..Default::default() };
        self.focus.describe(&resp, rect, crate::a11y_tree::Role::Button, label, None, None, states);
        let hot = (resp.hovered() || focused) && enabled;
        if hot {
            self.painter.rect_filled(rect, self.theme.radii().component("control"), self.theme.colors.surface(3));
        } else if accent {
            self.painter.rect_filled(rect, self.theme.radii().component("control"), self.theme.colors.accent_muted());
        }
        let color = if !enabled {
            self.theme.colors.text_disabled()
        } else if accent {
            self.theme.colors.accent()
        } else {
            self.theme.colors.text_secondary()
        };
        self.painter.text(rect.center(), Align2::CENTER_CENTER, label, self.ty.regular(self.ty.caption), color);
        enabled && widgets::activated(self.ui.ctx(), &resp, focused)
    }

    fn chip(&mut self, rect: Rect, id: &str, label: &str, selected: bool) -> bool {
        let hit = if self.targets { rect.expand(3.0) } else { rect };
        let resp = self.ui.interact(hit, egui::Id::new(("hub", id)), Sense::click());
        let states = crate::a11y_tree::States { checked: selected, selected, ..Default::default() };
        self.focus.describe(&resp, rect, crate::a11y_tree::Role::Toggle, label, None, None, states);
        let focused = self.focus.register(resp.id, rect);
        if selected || resp.hovered() || focused {
            self.painter.rect_filled(rect, self.theme.radii().component("control"), if selected { self.theme.colors.accent_muted() } else { self.theme.colors.surface(2) });
        }
        self.painter.text(rect.center(), Align2::CENTER_CENTER, label, self.ty.regular(self.ty.caption), if selected { self.theme.colors.accent() } else { self.theme.colors.text_secondary() });
        widgets::activated(self.ui.ctx(), &resp, focused)
    }

    fn text(&mut self, pos: Pos2, text: &str, size: f32, strong: bool) {
        let font = if strong { self.ty.medium(size) } else { self.ty.regular(size) };
        let color = if strong { self.theme.colors.text_primary() } else { self.theme.colors.text_secondary() };
        self.painter.text(pos, Align2::LEFT_TOP, text, font, color);
    }

    fn faint(&mut self, pos: Pos2, text: &str) {
        self.painter.text(pos, Align2::LEFT_TOP, text, self.ty.regular(self.ty.caption), self.theme.colors.text_tertiary());
    }

    fn field(&mut self, rect: Rect, id: &str, hint: &str, value: &mut String) {
        self.painter.rect_filled(rect, self.theme.radii().component("control"), self.theme.colors.surface(0));
        self.painter.rect_stroke(rect, self.theme.radii().component("control"), egui::Stroke::new(1.0, self.theme.colors.border_subtle()));
        let inner = rect.shrink2(Vec2::new(8.0, 4.0));
        widgets::put(self.ui, inner, |ui| {
            ui.add(egui::TextEdit::singleline(value).id(egui::Id::new(id)).frame(false).hint_text(hint).desired_width(inner.width()));
        });
    }
}

/// Draw the whole window content. Returns true when a preference changed and the
/// caller should write the engine files.
pub fn draw(core: &mut ShellCore, ui: &mut Ui, body: Rect, cmds: &mut Vec<Cmd>) -> bool {
    let theme = core.theme.clone();
    let painter = ui.painter().clone();
    let mut hub = std::mem::take(&mut core.hub);
    let sdk_path = core.config_path("sdk.md");
    let report_path = core.config_path("developer-report.md");
    let repo_path = core.config_path("repository.conf");
    let targets = core.a11y.settings.larger_targets;
    // The same report the demo prints; read before the UI borrows `focus`.
    let obs_on = core.modules.is_on("tool.observability");
    let obs_lines = core.observability_lines();
    let obs_summary = match core.obs.report().p95 {
        Some(p95) if obs_on => format!("p95 {} · {} frame(s)", crate::observability::micros_text(p95), core.obs.frames_len()),
        _ if obs_on => "No frame measured yet".into(),
        _ => "Off".into(),
    };
    let mut want_always_focus = core.focus.always_visible;
    let mut u = Ui2 { ui, painter, theme: theme.clone(), ty: Type::new(&theme.doc.typ), focus: &mut core.focus, targets };
    let mut changed = false;
    let mut note = String::new();

    let rail = Rect::from_min_size(body.min, Vec2::new(186.0, body.height()));
    crate::materials::glass_tokens(&u.painter, &u.theme, rail, 0.0, "glass-clear", true);
    u.painter.text(Pos2::new(rail.left() + 18.0, rail.top() + 22.0), Align2::LEFT_TOP, "Aether Hub", u.ty.semibold(u.ty.heading * 0.78), theme.colors.text_primary());
    let mut y = rail.top() + 56.0;
    for section in Section::ALL {
        let row = Rect::from_min_size(Pos2::new(rail.left() + 10.0, y), Vec2::new(rail.width() - 20.0, 32.0));
        if u.chip(row, section.label(), section.label(), hub.section == section) {
            hub.section = section;
            hub.query.clear();
        }
        y += 34.0;
    }
    u.painter.text(Pos2::new(rail.left() + 18.0, rail.bottom() - 26.0), Align2::LEFT_TOP, core.privacy.status(&core.intel), u.ty.regular(u.ty.meta), theme.colors.text_tertiary());
    let _ = core.privacy.status(&core.intel);

    let area = Rect::from_min_max(Pos2::new(rail.right() + 24.0, body.top() + 20.0), Pos2::new(body.right() - 24.0, body.bottom() - 16.0));
    let panel_rect = Rect::from_min_max(Pos2::new(rail.right() + 12.0, body.top() + 12.0), Pos2::new(body.right() - 12.0, body.bottom() - 12.0));
    if panel_rect.width() > 80.0 && panel_rect.height() > 60.0 {
        crate::materials::glass_tokens(&u.painter, &u.theme, panel_rect, u.theme.radii().component("card"), "glass-regular", false);
    }
    u.painter.text(area.left_top(), Align2::LEFT_TOP, hub.section.label(), u.ty.semibold(u.ty.heading * 0.9), theme.colors.text_primary());
    u.painter.text(Pos2::new(area.left(), area.top() + 32.0), Align2::LEFT_TOP, hub.section.detail(), u.ty.regular(u.ty.caption), theme.colors.text_tertiary());
    let top = area.top() + 58.0;
    let mut cy = top;

    match hub.section {
        Section::Home => {
            let rows: [(String, String); 5] = [
                ("Focus".into(), core.focus_profiles.active().map(|profile| profile.name.clone()).unwrap_or_else(|| "No profile".into())),
                ("Extensions".into(), core.extensions.status()),
                ("Health".into(), core.health.status()),
                ("Actions".into(), if core.modules.is_on("tool.intel") { format!("{} registered · {} calls", core.intel.actions().len(), core.intel.calls()) } else { "Layer off".into() }),
                ("Observability".into(), obs_summary.clone()),
            ];
            for (label, value) in rows {
                u.text(Pos2::new(area.left(), cy), &label, u.ty.body, true);
                u.faint(Pos2::new(area.left() + 120.0, cy + 1.0), &value);
                cy += 30.0;
            }
            cy += 8.0;
            let buttons = [("Files", "open-files"), ("Store", "open-store"), ("Terminal", "open-terminal"), ("Developer", "sec-dev")];
            let mut x = area.left();
            for (label, id) in buttons {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(104.0, 30.0));
                if u.button(rect, id, label, id == "sec-dev", true) {
                    match id {
                        "open-files" => cmds.push(Cmd::Open(crate::app::WindowId::Files)),
                        "open-store" => cmds.push(Cmd::Open(crate::app::WindowId::Store)),
                        "open-terminal" => cmds.push(Cmd::Open(crate::app::WindowId::Terminal)),
                        _ => hub.section = Section::Developer,
                    }
                    changed = true;
                }
                x += 112.0;
            }
            cy += 46.0;
            u.text(Pos2::new(area.left(), cy), "Quick actions", u.ty.body, true);
            cy += 24.0;
            let quick: Vec<(String, String)> = if core.modules.is_on("tool.intel") {
                core.intel.actions().iter().filter(|spec| spec.args.is_empty()).take(6).map(|spec| (spec.id.clone(), spec.label.clone())).collect()
            } else {
                u.faint(Pos2::new(area.left(), cy + 2.0), "The intelligence layer is off; actions are refused.");
                Vec::new()
            };
            let mut x = area.left();
            for (id, label) in quick {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(150.0, 28.0));
                if u.button(rect, &id, &label, false, true) {
                    cmds.push(Cmd::IntelExec(id, Vec::new()));
                }
                x += 158.0;
                if x + 150.0 > area.right() {
                    x = area.left();
                    cy += 34.0;
                }
            }
            // Uptime, frame time, memory, commands and the newest trace, from
            // the one report the demo also prints.
            cy += 44.0;
            for line in obs_lines.iter().take(4) {
                if cy + 14.0 > area.bottom() {
                    break;
                }
                u.faint(Pos2::new(area.left(), cy), line);
                cy += 19.0;
            }
        }
        Section::Files => {
            // Tabs.
            let tabs: Vec<(usize, String)> = core.files2.tabs.iter().enumerate().map(|(index, tab)| (index, tab.path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| tab.path.display().to_string()))).collect();
            let mut x = area.left();
            for (index, name) in &tabs {
                let active = core.files2.active == *index;
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(128.0, 26.0));
                if u.button(rect, &format!("ftab{index}"), &name, active, true) {
                    core.files2.active = *index;
                    changed = true;
                }
                if tabs.len() > 1 {
                    let close = Rect::from_min_size(Pos2::new(rect.right() - 22.0, rect.top() + 4.0), Vec2::splat(18.0));
                    if u.button(close, &format!("ftabx{index}"), "×", false, true) {
                        core.files2.close_tab(*index);
                        changed = true;
                    }
                }
                x += 134.0;
            }
            let new_tab = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(92.0, 26.0));
            if u.button(new_tab, "ftab-new", "New tab", false, true) {
                core.files2.open_tab(core.files2.tab().path.clone());
                changed = true;
            }
            cy += 38.0;

            // Breadcrumbs.
            let crumbs = core.files2.breadcrumb();
            let mut x = area.left();
            for (index, (label, path)) in crumbs.iter().enumerate() {
                let width = (label.chars().count() as f32 * 7.0 + 18.0).clamp(44.0, 150.0);
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(width, 24.0));
                if u.button(rect, &format!("crumb{index}"), label, false, true) {
                    if let Err(why) = core.files2.navigate(path.clone()) {
                        hub.region_note = why;
                    }
                    changed = true;
                }
                x += width + 4.0;
            }
            cy += 34.0;

            // Operation bar.
            let mut x = area.left();
            let ops = [("Back", "f-back"), ("Up", "f-up"), ("Forward", "f-fwd"), (if core.files2.dual { "One pane" } else { "Two panes" }, "f-dual"), (if core.files2.tab().show_hidden { "Hide dotfiles" } else { "Show dotfiles" }, "f-hidden"), ("Sort", "f-sort"), ("Undo", "f-undo"), ("Redo", "f-redo"), ("Delete", "f-del")];
            for (label, id) in ops {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(104.0, 26.0));
                if u.button(rect, id, label, id == "f-del", true) {
                    match id {
                        "f-back" => { core.files2.back(); }
                        "f-up" => { core.files2.up(); }
                        "f-fwd" => { core.files2.forward(); }
                        "f-dual" => { let path = core.files2.tab().path.clone(); core.files2.toggle_dual(Some(path)); }
                        "f-hidden" => { core.files2.tab_mut().show_hidden = !core.files2.tab().show_hidden; }
                        "f-sort" => { core.files2.set_sort(crate::fileops::SortKey::Name); }
                        "f-undo" => { hub.region_note = core.files2.undo().unwrap_or_else(|| "Nothing to undo.".into()); }
                        "f-redo" => { hub.region_note = core.files2.redo().unwrap_or_else(|| "Nothing to redo.".into()); }
                        _ => {
                            match core.files2.delete_selected() {
                                Ok(count) => hub.region_note = format!("{count} item(s) moved to the Aether trash."),
                                Err(why) => hub.region_note = why,
                            }
                        }
                    }
                    changed = true;
                }
                x += 110.0;
            }
            cy += 34.0;

            // Filter, new folder, rename and copy/move between panes.
            let filter = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(200.0, 26.0));
            u.field(filter, "f-filter", "Filter this folder", &mut core.files2.tab_mut().filter);
            let folder_field = Rect::from_min_size(Pos2::new(filter.right() + 8.0, cy), Vec2::new(160.0, 26.0));
            u.field(folder_field, "f-newfolder", "New folder name", &mut hub.folder_name);
            let make = Rect::from_min_size(Pos2::new(folder_field.right() + 8.0, cy), Vec2::new(72.0, 26.0));
            if u.button(make, "f-mkdir", "Create", false, true) {
                match core.files2.create_folder(&hub.folder_name.clone()) {
                    Ok(_) => { hub.folder_name.clear(); hub.region_note = "Folder created.".into(); }
                    Err(why) => hub.region_note = why,
                }
                changed = true;
            }
            let rename_field = Rect::from_min_size(Pos2::new(make.right() + 12.0, cy), Vec2::new(150.0, 26.0));
            u.field(rename_field, "f-rename", "New name", &mut hub.rename_to);
            let do_rename = Rect::from_min_size(Pos2::new(rename_field.right() + 8.0, cy), Vec2::new(76.0, 26.0));
            if u.button(do_rename, "f-rename-ok", "Rename", false, hub.rename_target.is_some()) {
                if let Some(path) = hub.rename_target.clone() {
                    match core.files2.rename(&path, &hub.rename_to.clone()) {
                        Ok(_) => { hub.rename_to.clear(); hub.rename_target = None; hub.region_note = "Renamed.".into(); }
                        Err(why) => hub.region_note = why,
                    }
                }
                changed = true;
            }
            cy += 36.0;

            // Deep search and cross-pane operations.
            let search_field = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(240.0, 26.0));
            u.field(search_field, "f-search", "Search here and below", &mut hub.file_query);
            let go = Rect::from_min_size(Pos2::new(search_field.right() + 8.0, cy), Vec2::new(76.0, 26.0));
            if u.button(go, "f-search-go", "Search", false, true) {
                let hits = core.files2.search(&hub.file_query.clone(), 40);
                hub.found = hits.into_iter().map(|entry| (entry.path.display().to_string(), if entry.dir { format!("{}/", entry.name) } else { entry.name })).collect();
                hub.region_note = format!("{} match(es).", hub.found.len());
            }
            let all = Rect::from_min_size(Pos2::new(go.right() + 12.0, cy), Vec2::new(90.0, 26.0));
            if u.button(all, "f-select-all", "Select all", false, true) {
                let count = core.files2.select_all();
                hub.region_note = format!("{count} selected.");
                changed = true;
            }
            let copy = Rect::from_min_size(Pos2::new(all.right() + 8.0, cy), Vec2::new(150.0, 26.0));
            if u.button(copy, "f-copy-pane", "Copy to other pane", false, core.files2.dual) {
                match core.files2.second.as_ref().map(|pane| pane.path.clone()) {
                    Some(dest) => match core.files2.copy_selected(&dest) {
                        Ok(count) => hub.region_note = format!("{count} copied."),
                        Err(why) => hub.region_note = why,
                    },
                    None => hub.region_note = "Turn on two panes first.".into(),
                }
                changed = true;
            }
            let mv = Rect::from_min_size(Pos2::new(copy.right() + 8.0, cy), Vec2::new(150.0, 26.0));
            if u.button(mv, "f-move-pane", "Move to other pane", false, core.files2.dual) {
                match core.files2.second.as_ref().map(|pane| pane.path.clone()) {
                    Some(dest) => match core.files2.move_selected(&dest) {
                        Ok(count) => hub.region_note = format!("{count} moved."),
                        Err(why) => hub.region_note = why,
                    },
                    None => hub.region_note = "Turn on two panes first.".into(),
                }
                changed = true;
            }
            cy += 34.0;
            if !hub.found.is_empty() {
                let mut x = area.left();
                let results = hub.found.clone();
                for (index, (path, name)) in results.iter().take(6).enumerate() {
                    let chip = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(180.0, 24.0));
                    if u.chip(chip, &format!("fhit{index}"), name, false) {
                        let target = std::path::PathBuf::from(path);
                        if target.is_dir() {
                            if let Err(why) = core.files2.navigate(target) {
                                hub.region_note = why;
                            }
                        } else {
                            core.files2.select_only(&target);
                            hub.rename_target = Some(target.clone());
                            hub.rename_to = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        }
                        changed = true;
                    }
                    x += 188.0;
                    if x + 180.0 > area.right() {
                        x = area.left();
                        cy += 30.0;
                    }
                }
                cy += 34.0;
            } else {
                cy += 2.0;
            }

            // Listing and preview.
            let list_area = Rect::from_min_max(Pos2::new(area.left(), cy), Pos2::new(area.left() + (area.width() - 300.0).max(240.0), area.bottom() - 8.0));
            let preview_area = Rect::from_min_max(Pos2::new(list_area.right() + 16.0, cy), Pos2::new(area.right(), area.bottom() - 8.0));
            u.painter.rect_filled(list_area, theme.radii().component("card"), theme.colors.surface(1));
            u.painter.rect_filled(preview_area, theme.radii().component("card"), theme.colors.surface(1));
            let rows = core.files2.list();
            let selection: Vec<std::path::PathBuf> = core.files2.tab().selection.iter().cloned().collect();
            let mut selected_single: Option<std::path::PathBuf> = None;
            let mut y = list_area.top() + 8.0;
            let mut new_folder: Option<std::path::PathBuf> = None;
            if hub.drag_from.is_some() {
                hub.drag_target = None;
            }
            let pointer = u.ui.ctx().pointer_hover_pos();
            for (index, entry) in rows.iter().enumerate() {
                if y + 22.0 > list_area.bottom() {
                    break;
                }
                let row = Rect::from_min_size(Pos2::new(list_area.left() + 4.0, y), Vec2::new(list_area.width() - 8.0, 22.0));
                let chosen = selection.contains(&entry.path);
                if chosen {
                    u.painter.rect_filled(row, 4.0, theme.colors.surface(2));
                }
                let hit = u.ui.interact(row, egui::Id::new(("frow", index, &entry.name)), egui::Sense::click_and_drag());
                if hit.drag_started() {
                    core.files2.select_only(&entry.path);
                    hub.drag_from = Some(entry.path.clone());
                    changed = true;
                }
                if hub.drag_from.is_some() && entry.dir && pointer.map(|pos| row.contains(pos)).unwrap_or(false) {
                    hub.drag_target = Some(entry.path.clone());
                }
                if hit.clicked() {
                    core.files2.select_only(&entry.path);
                    hub.rename_target = Some(entry.path.clone());
                    hub.rename_to = entry.name.clone();
                    hub.menu_path = None;
                    hub.menu_at = None;
                    if entry.dir {
                        new_folder = Some(entry.path.clone());
                    }
                    changed = true;
                }
                if hit.secondary_clicked() {
                    if !selection.contains(&entry.path) {
                        core.files2.select_only(&entry.path);
                    }
                    hub.menu_path = Some(entry.path.clone());
                    hub.menu_at = hit.interact_pointer_pos();
                    changed = true;
                }
                let color = if entry.dir { theme.colors.accent() } else { theme.colors.text_secondary() };
                let label = if entry.dir { format!("{}/", entry.name) } else { entry.name.clone() };
                u.painter.text(Pos2::new(row.left() + 8.0, row.top() + 4.0), Align2::LEFT_TOP, crate::widgets::ellipsis(&u.painter, &label, u.ty.regular(u.ty.caption), row.width() - 180.0), u.ty.regular(u.ty.caption), color);
                u.painter.text(Pos2::new(row.right() - 150.0, row.top() + 4.0), Align2::LEFT_TOP, entry.kind_label(), u.ty.regular(u.ty.meta), theme.colors.text_tertiary());
                u.painter.text(Pos2::new(row.right() - 12.0, row.top() + 4.0), Align2::RIGHT_TOP, crate::fileops::size_label(entry.size), u.ty.regular(u.ty.meta), theme.colors.text_tertiary());
                if chosen && selected_single.is_none() {
                    selected_single = Some(entry.path.clone());
                }
                y += 24.0;
                if entry.hidden {
                    u.painter.text(Pos2::new(row.left() + 2.0, row.top() + 4.0), Align2::LEFT_TOP, "·", u.ty.regular(u.ty.meta), theme.colors.text_tertiary());
                }
            }
            if rows.is_empty() {
                u.faint(Pos2::new(list_area.left() + 12.0, list_area.top() + 12.0), if core.files2.tab().path.exists() { "This folder is empty." } else { "This folder is no longer there." });
            }
            if let Some(path) = new_folder {
                let _ = core.files2.navigate(path);
            }
            // Drag a selection onto a folder to move it. A chip follows the
            // pointer so the drag has a visible cause, not a silent action.
            if let Some(from) = hub.drag_from.clone() {
                let name = from.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| from.display().to_string());
                if let Some(pos) = pointer {
                    let target = hub.drag_target.as_ref().and_then(|path| path.file_name().map(|name| name.to_string_lossy().to_string()));
                    let label = match &target {
                        Some(folder) => format!("{name} → {folder}"),
                        None => name.clone(),
                    };
                    let chip = Rect::from_min_size(Pos2::new(pos.x + 14.0, pos.y + 10.0), Vec2::new(210.0, 24.0));
                    u.painter.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(3));
                    u.painter.rect_stroke(chip, theme.radii().component("control"), egui::Stroke::new(1.0, if target.is_some() { theme.colors.accent() } else { theme.colors.border_subtle() }));
                    u.painter.text(Pos2::new(chip.left() + 8.0, chip.center().y), Align2::LEFT_CENTER, crate::widgets::ellipsis(&u.painter, &label, u.ty.regular(u.ty.meta), chip.width() - 16.0), u.ty.regular(u.ty.meta), theme.colors.text_secondary());
                }
                if u.ui.input(|input| input.pointer.any_released()) {
                    if let Some(target) = hub.drag_target.clone() {
                        match core.files2.move_selected(&target) {
                            Ok(count) => note = format!("{count} item(s) moved."),
                            Err(why) => note = why,
                        }
                    }
                    hub.drag_from = None;
                    hub.drag_target = None;
                    changed = true;
                }
            }
            // Right-click menu for the listing.
            if let (Some(path), Some(at)) = (hub.menu_path.clone(), hub.menu_at) {
                let width = 190.0;
                let entries: [(&str, &str); 5] = [("Open", "menu-open"), ("Rename", "menu-rename"), ("Copy to other pane", "menu-copy"), ("Move to other pane", "menu-move"), ("Delete", "menu-delete")];
                let height = 12.0 + entries.len() as f32 * 26.0;
                let left = at.x.min(area.right() - width - 8.0).max(area.left());
                let top = at.y.min(area.bottom() - height - 8.0).max(area.top());
                let menu = Rect::from_min_size(Pos2::new(left, top), Vec2::new(width, height));
                u.painter.rect_filled(menu, theme.radii().component("card"), theme.colors.surface(3));
                u.painter.rect_stroke(menu, theme.radii().component("card"), egui::Stroke::new(1.0, theme.colors.border_subtle()));
                let mut my = menu.top() + 6.0;
                for (label, id) in entries {
                    let item = Rect::from_min_size(Pos2::new(menu.left() + 6.0, my), Vec2::new(width - 12.0, 24.0));
                    if u.button(item, id, label, false, id != "menu-move" || core.files2.dual) {
                        if !selection.contains(&path) {
                            core.files2.select_only(&path);
                        }
                        match id {
                            "menu-open" => {
                                if path.is_dir() {
                                    if let Err(why) = core.files2.navigate(path.clone()) {
                                        note = why;
                                    }
                                }
                            }
                            "menu-rename" => {
                                hub.rename_target = Some(path.clone());
                                hub.rename_to = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
                            }
                            "menu-copy" => match core.files2.second.as_ref().map(|pane| pane.path.clone()) {
                                Some(dest) => match core.files2.copy_selected(&dest) {
                                    Ok(count) => note = format!("{count} copied."),
                                    Err(why) => note = why,
                                },
                                None => note = "Turn on two panes first.".into(),
                            },
                            "menu-move" => match core.files2.second.as_ref().map(|pane| pane.path.clone()) {
                                Some(dest) => match core.files2.move_selected(&dest) {
                                    Ok(count) => note = format!("{count} moved."),
                                    Err(why) => note = why,
                                },
                                None => note = "Turn on two panes first.".into(),
                            },
                            _ => match core.files2.delete_selected() {
                                Ok(count) => note = format!("{count} item(s) moved to the Aether trash."),
                                Err(why) => note = why,
                            },
                        }
                        hub.menu_path = None;
                        hub.menu_at = None;
                        changed = true;
                        break;
                    }
                    my += 26.0;
                }
                if hub.menu_path.is_some() && u.ui.input(|input| input.pointer.primary_clicked()) && pointer.map(|pos| !menu.contains(pos)).unwrap_or(true) {
                    hub.menu_path = None;
                    hub.menu_at = None;
                }
            }
            // Preview of the first selected file, read with a small cap.
            let preview_title = selected_single.as_ref().and_then(|path| path.file_name().map(|name| name.to_string_lossy().to_string())).unwrap_or_else(|| "Preview".into());
            u.painter.text(Pos2::new(preview_area.left() + 12.0, preview_area.top() + 10.0), Align2::LEFT_TOP, &preview_title, u.ty.regular(u.ty.caption), theme.colors.text_primary());
            if let Some(path) = &selected_single {
                if path.is_dir() {
                    u.faint(Pos2::new(preview_area.left() + 12.0, preview_area.top() + 34.0), "Folder. Open it with a click.");
                } else {
                    use std::io::Read;
                    let mut text = String::new();
                    if let Ok(mut file) = std::fs::File::open(path) {
                        let mut buffer = [0u8; 1200];
                        if let Ok(read) = file.read(&mut buffer) {
                            text = String::from_utf8_lossy(&buffer[..read]).to_string();
                        }
                    }
                    if text.contains('\u{0}') {
                        u.faint(Pos2::new(preview_area.left() + 12.0, preview_area.top() + 34.0), "Binary file. No text preview.");
                    } else {
                        let mut py = preview_area.top() + 34.0;
                        for line in text.lines().take((preview_area.height() / 16.0) as usize) {
                            u.painter.text(Pos2::new(preview_area.left() + 12.0, py), Align2::LEFT_TOP, crate::widgets::ellipsis(&u.painter, line, u.ty.regular(u.ty.meta), preview_area.width() - 24.0), u.ty.regular(u.ty.meta), theme.colors.text_secondary());
                            py += 16.0;
                        }
                        if text.is_empty() {
                            u.faint(Pos2::new(preview_area.left() + 12.0, preview_area.top() + 34.0), "Empty file.");
                        }
                    }
                }
            } else {
                u.faint(Pos2::new(preview_area.left() + 12.0, preview_area.top() + 34.0), "Select a file to preview it.");
            }
            if let Some(notice) = core.files2.notice.clone() {
                u.faint(Pos2::new(area.left(), area.bottom() - 4.0), &notice);
            }
            cy = area.bottom();
        }
        Section::Clipboard => {
            let field = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(300.0, 28.0));
            u.field(field, "hub-clip-query", "Search copies", &mut core.clipboard.query);
            let sync = Rect::from_min_size(Pos2::new(field.right() + 8.0, cy), Vec2::new(92.0, 28.0));
            if u.button(sync, "clip-sync", "Read now", false, true) {
                core.clipboard.sync();
                changed = true;
            }
            let clear = Rect::from_min_size(Pos2::new(sync.right() + 8.0, cy), Vec2::new(96.0, 28.0));
            if u.button(clear, "clip-clear", "Clear", false, true) {
                core.clipboard.clear();
                changed = true;
            }
            cy += 40.0;
            let entries: Vec<(u64, String, String, bool)> = core.clipboard.filtered().iter().take(9).map(|entry| (entry.id, entry.preview(64), entry.kind.label().to_string(), entry.pinned)).collect();
            if entries.is_empty() {
                u.faint(Pos2::new(area.left(), cy), "Nothing kept yet. Copy text, then press Read now.");
            }
            for (id, preview, kind, pinned) in entries {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 30.0));
                u.painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
                u.painter.text(Pos2::new(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&u.painter, &preview, u.ty.regular(u.ty.caption), row.width() - 190.0), u.ty.regular(u.ty.caption), theme.colors.text_primary());
                u.faint(Pos2::new(row.right() - 150.0, row.center().y - 7.0), &kind);
                let pin = Rect::from_center_size(Pos2::new(row.right() - 74.0, row.center().y), Vec2::new(44.0, 22.0));
                if u.button(pin, &format!("pin-{id}"), if pinned { "Pinned" } else { "Pin" }, pinned, true) {
                    core.clipboard.toggle_pin(id);
                    changed = true;
                }
                let copy = Rect::from_center_size(Pos2::new(row.right() - 22.0, row.center().y), Vec2::new(32.0, 22.0));
                if u.button(copy, &format!("copy-{id}"), "Copy", false, true) {
                    if let Some(entry) = core.clipboard.entries().iter().find(|entry| entry.id == id) {
                        cmds.push(Cmd::ClipboardCopyText(entry.text.clone()));
                    }
                }
                cy += 34.0;
            }
        }
        Section::Apps => {
            let field = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(280.0, 28.0));
            u.field(field, "hub-app-query", "Search applications", &mut core.library.query);
            let discover = Rect::from_min_size(Pos2::new(field.right() + 8.0, cy), Vec2::new(110.0, 28.0));
            if u.button(discover, "lib-discover", "Find installed", false, true) {
                let (found, errors) = crate::library::discover(&crate::library::default_roots());
                let mut added = 0;
                for entry in found {
                    if core.library.add_external(entry) {
                        added += 1;
                    }
                }
                note = if errors.is_empty() { format!("{added} launcher(s) added.") } else { format!("{added} added; {} folder(s) unreadable.", errors.len()) };
                changed = true;
            }
            cy += 36.0;
            // Categories, recents and collections.
            let mut x = area.left();
            let mut categories = vec![("All".to_string(), None)];
            for category in core.library.categories().into_iter().take(5) {
                categories.push((category.clone(), Some(category)));
            }
            for (label, value) in categories {
                let active = core.library.category == value;
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(96.0, 24.0));
                if u.chip(rect, &format!("cat-{label}"), &label, active) {
                    core.library.category = value;
                    changed = true;
                }
                x += 102.0;
                if x + 96.0 > area.right() {
                    x = area.left();
                    cy += 30.0;
                }
            }
            cy += 32.0;
            let recents: Vec<String> = core.library.recents().iter().take(4).map(|(app, _)| app.name.clone()).collect();
            let recent_line = if recents.is_empty() { "No recent applications yet.".to_string() } else { format!("Recent: {}", recents.join(", ")) };
            u.faint(Pos2::new(area.left(), cy), &recent_line);
            cy += 26.0;
            let collections: Vec<(u64, String, usize)> = core.library.collections().iter().map(|collection| (collection.id, collection.name.clone(), collection.members.len())).collect();
            let mut x = area.left();
            for (id, name, members) in &collections {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(140.0, 24.0));
                if u.chip(rect, &format!("coll-{id}"), &format!("{name} · {members}"), hub.collection_pick == *id) {
                    hub.collection_pick = if hub.collection_pick == *id { 0 } else { *id };
                }
                x += 146.0;
                if x + 140.0 > area.right() {
                    x = area.left();
                    cy += 30.0;
                }
            }
            let field = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(160.0, 24.0));
            u.field(field, "coll-name", "New collection", &mut hub.collection_name);
            let make = Rect::from_min_size(Pos2::new(field.right() + 6.0, cy), Vec2::new(62.0, 24.0));
            if u.button(make, "coll-make", "Create", false, !hub.collection_name.trim().is_empty()) {
                match core.library.create_collection(&hub.collection_name.clone()) {
                    Ok(id) => {
                        hub.collection_pick = id;
                        hub.collection_name.clear();
                    }
                    Err(why) => note = why,
                }
                changed = true;
            }
            if hub.collection_pick != 0 {
                let add = Rect::from_min_size(Pos2::new(make.right() + 6.0, cy), Vec2::new(96.0, 24.0));
                if u.button(add, "coll-add", "Add selected", false, core.library.selected().is_some()) {
                    if let Some(app) = core.library.selected() {
                        let id = app.id.clone();
                        core.library.add_to_collection(hub.collection_pick, &id);
                        changed = true;
                    }
                }
                let drop = Rect::from_min_size(Pos2::new(add.right() + 6.0, cy), Vec2::new(84.0, 24.0));
                if u.button(drop, "coll-drop", "Remove", false, true) {
                    core.library.remove_collection(hub.collection_pick);
                    hub.collection_pick = 0;
                    changed = true;
                }
            }
            cy += 34.0;
            let apps: Vec<(String, String, String, bool)> = core.library.filtered().iter().take(10).map(|app| (app.id.clone(), app.name.clone(), app.category.clone(), core.library.is_favorite(&app.id))).collect();
            if apps.is_empty() {
                u.faint(Pos2::new(area.left(), cy), "No application matches that word.");
            }
            for (id, name, category, favorite) in apps {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 30.0));
                u.painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
                let title_hit = u.ui.interact(Rect::from_min_size(row.left_top(), Vec2::new(row.width() - 230.0, row.height())), egui::Id::new(("hub-app-row", &id)), egui::Sense::click());
                if title_hit.clicked() {
                    while core.library.selected().map(|app| app.id.as_str()) != Some(id.as_str()) {
                        core.library.move_cursor(1);
                        if core.library.cursor > core.library.filtered().len() {
                            break;
                        }
                    }
                }
                u.painter.text(Pos2::new(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, &name, u.ty.regular(u.ty.caption), theme.colors.text_primary());
                u.faint(Pos2::new(row.right() - 202.0, row.center().y - 7.0), &category);
                let star = Rect::from_center_size(Pos2::new(row.right() - 110.0, row.center().y), Vec2::new(54.0, 22.0));
                if u.button(star, &format!("fav-{id}"), if favorite { "Pinned" } else { "Pin" }, favorite, true) {
                    core.library.toggle_favorite(&id);
                    changed = true;
                }
                let open = Rect::from_center_size(Pos2::new(row.right() - 40.0, row.center().y), Vec2::new(62.0, 22.0));
                if u.button(open, &format!("open-{id}"), "Open", true, true) {
                    cmds.push(Cmd::LibraryLaunch(id));
                }
                cy += 34.0;
            }
            u.faint(Pos2::new(area.left(), cy + 4.0), &note);
        }
        Section::Focus => {
            u.text(Pos2::new(area.left(), cy), "Profiles", u.ty.body, true);
            cy += 24.0;
            let profiles: Vec<(String, String, String)> = core.focus_profiles.profiles().iter().map(|profile| (profile.id.clone(), profile.name.clone(), format!("{} · {}", profile.notifications.label(), profile.detail))).collect();
            for (id, name, detail) in profiles {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 34.0));
                u.painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
                u.painter.text(Pos2::new(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, &name, u.ty.regular(u.ty.caption), theme.colors.text_primary());
                u.painter.text(Pos2::new(row.left() + 130.0, row.center().y), Align2::LEFT_CENTER, &detail, u.ty.regular(u.ty.meta), theme.colors.text_tertiary());
                let activate = Rect::from_center_size(Pos2::new(row.right() - 46.0, row.center().y), Vec2::new(76.0, 24.0));
                let active = core.focus_profiles.active_id() == Some(id.as_str());
                if u.button(activate, &format!("focus-{id}"), if active { "Active" } else { "Start" }, active, true) {
                    cmds.push(Cmd::IntelExec("focus.activate".into(), vec![("profile".into(), id.clone())]));
                }
                cy += 38.0;
            }
            let off = Rect::from_min_size(Pos2::new(area.left(), cy + 4.0), Vec2::new(150.0, 26.0));
            if u.button(off, "focus-off", "Leave focus mode", false, core.focus_profiles.active_id().is_some()) {
                cmds.push(Cmd::IntelExec("focus.off".into(), Vec::new()));
            }
            cy += 40.0;
            let schedule = core.focus_profiles.schedule().clone();
            let sched = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(170.0, 26.0));
            if u.button(sched, "focus-schedule", if schedule.enabled { "Schedule: on" } else { "Schedule: off" }, schedule.enabled, true) {
                cmds.push(Cmd::FocusSchedule(!schedule.enabled));
            }
            u.faint(Pos2::new(sched.right() + 10.0, cy + 7.0), &format!("{} to {} · {} · off by default, one local user timer", schedule.start, schedule.end, schedule.profile));
            cy += 36.0;
            u.text(Pos2::new(area.left(), cy), "Rules", u.ty.body, true);
            cy += 22.0;
            if core.focus_profiles.rules().is_empty() {
                u.faint(Pos2::new(area.left(), cy), "No automatic rules. Rules follow a real app or desktop change.");
            }
            let rules: Vec<(u64, String, bool)> = core.focus_profiles.rules().iter().map(|rule| (rule.id, format!("{} → {}", rule.trigger.text(), rule.profile), rule.enabled)).collect();
            for (id, label, enabled) in rules {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 28.0));
                u.painter.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, &label, u.ty.regular(u.ty.caption), theme.colors.text_secondary());
                let toggle = Rect::from_center_size(Pos2::new(row.right() - 90.0, row.center().y), Vec2::new(56.0, 22.0));
                if u.button(toggle, &format!("rule-{id}"), if enabled { "On" } else { "Off" }, enabled, true) {
                    core.focus_profiles.toggle_rule(id);
                    changed = true;
                }
                let remove = Rect::from_center_size(Pos2::new(row.right() - 28.0, row.center().y), Vec2::new(48.0, 22.0));
                if u.button(remove, &format!("rule-x-{id}"), "Remove", false, true) {
                    core.focus_profiles.remove_rule(id);
                    changed = true;
                }
                cy += 32.0;
            }
            let add = Rect::from_min_size(Pos2::new(area.left(), cy + 2.0), Vec2::new(200.0, 26.0));
            if u.button(add, "rule-add", "Rule: on session start", false, true) {
                let target = core.focus_profiles.active_id().unwrap_or("personal").to_string();
                match core.focus_profiles.add_rule(crate::focus::Trigger::Startup, &target) {
                    Ok(_) => changed = true,
                    Err(why) => note = why,
                }
            }
        }
        Section::Automate => {
            let field = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(220.0, 28.0));
            u.field(field, "hub-wf-name", "New workflow name", &mut hub.new_name);
            let create = Rect::from_min_size(Pos2::new(field.right() + 8.0, cy), Vec2::new(96.0, 28.0));
            if u.button(create, "wf-create", "Create", false, true) {
                let name = hub.new_name.clone();
                match core.automations.create(&name) {
                    Ok(id) => {
                        hub.picked_workflow = id;
                        hub.new_name.clear();
                        changed = true;
                    }
                    Err(why) => note = why,
                }
            }
            let examples = Rect::from_min_size(Pos2::new(create.right() + 8.0, cy), Vec2::new(150.0, 28.0));
            if u.button(examples, "wf-examples", "Add examples", false, true) {
                let extra = crate::automations::Automations::with_examples();
                for workflow in extra.workflows() {
                    if let Ok(id) = core.automations.create(&workflow.name) {
                        if let Some(slot) = core.automations.workflow_mut(id) {
                            *slot = crate::automations::Workflow { id, ..workflow.clone() };
                        }
                    }
                }
                changed = true;
            }
            cy += 38.0;
            let workflows: Vec<(u64, String, bool, usize)> = core.automations.workflows().iter().map(|workflow| (workflow.id, format!("{} · {}", workflow.name, workflow.trigger.describe()), workflow.enabled, workflow.steps.len())).collect();
            if workflows.is_empty() {
                u.faint(Pos2::new(area.left(), cy), "No workflows yet. Name one above.");
            }
            for (id, label, enabled, steps) in workflows {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 30.0));
                if hub.picked_workflow == id {
                    u.painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
                }
                u.painter.text(Pos2::new(row.left() + 6.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&u.painter, &label, u.ty.regular(u.ty.caption), row.width() - 260.0), u.ty.regular(u.ty.caption), theme.colors.text_primary());
                u.faint(Pos2::new(row.right() - 244.0, row.center().y - 7.0), &format!("{steps} steps"));
                let toggle = Rect::from_center_size(Pos2::new(row.right() - 176.0, row.center().y), Vec2::new(48.0, 22.0));
                if u.button(toggle, &format!("wf-on-{id}"), if enabled { "On" } else { "Off" }, enabled, true) {
                    core.automations.toggle(id);
                    changed = true;
                }
                let run = Rect::from_center_size(Pos2::new(row.right() - 118.0, row.center().y), Vec2::new(52.0, 22.0));
                if u.button(run, &format!("wf-run-{id}"), "Run", false, enabled) {
                    cmds.push(Cmd::AutomationRun(id));
                }
                let pick = Rect::from_center_size(Pos2::new(row.right() - 56.0, row.center().y), Vec2::new(76.0, 22.0));
                if u.button(pick, &format!("wf-pick-{id}"), "Details", false, true) {
                    hub.picked_workflow = id;
                }
                cy += 34.0;
            }
            cy += 4.0;
            if hub.picked_workflow != 0 {
                if let Some(workflow) = core.automations.workflow(hub.picked_workflow).cloned() {
                    u.text(Pos2::new(area.left(), cy), &format!("Steps of {}", workflow.name), u.ty.body, true);
                    cy += 22.0;
                    for (index, step) in workflow.steps.iter().enumerate() {
                        let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 26.0));
                        u.faint(Pos2::new(row.left() + 4.0, row.center().y - 7.0), &format!("{}. {}", index + 1, step.describe()));
                        let remove = Rect::from_center_size(Pos2::new(row.right() - 34.0, row.center().y), Vec2::new(60.0, 20.0));
                        if u.button(remove, &format!("step-x-{index}"), "Remove", false, true) {
                            core.automations.remove_step(hub.picked_workflow, index);
                            changed = true;
                        }
                        cy += 28.0;
                    }
                    let add = Rect::from_min_size(Pos2::new(area.left(), cy + 2.0), Vec2::new(150.0, 26.0));
                    if u.button(add, "step-add", "Add notify step", false, true) {
                        if let Ok(index) = core.automations.add_step(hub.picked_workflow, "notify") {
                            core.automations.set_step_arg(hub.picked_workflow, index, "title", "Aether automation");
                            core.automations.set_step_arg(hub.picked_workflow, index, "body", "A workflow ran.");
                            changed = true;
                        }
                    }
                    cy += 34.0;
                }
            }
            if let Some(report) = core.automations.last() {
                u.faint(Pos2::new(area.left(), cy), &format!("Last run: {}", report.summary()));
            } else {
                u.faint(Pos2::new(area.left(), cy), "No workflow has run in this session.");
            }
        }
        Section::System => {
            core.health.set_active(true);
            core.health.refresh(false);
            let verdict = core.health.verdict();
            u.text(Pos2::new(area.left(), cy), verdict.0, u.ty.body, true);
            cy += 22.0;
            u.faint(Pos2::new(area.left(), cy), &core.health.status());
            cy += 24.0;
            let refresh = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(96.0, 26.0));
            if u.button(refresh, "health-refresh", "Refresh", false, true) {
                core.health.refresh(true);
            }
            cy += 34.0;
            for alert in core.health.alerts().iter().take(3) {
                u.faint(Pos2::new(area.left(), cy), &format!("• {}", alert.text));
                cy += 18.0;
            }
            if let Some(sample) = core.health.latest() {
                for process in sample.processes.iter().take(3) {
                    u.faint(Pos2::new(area.left(), cy), &format!("{} · {} · pid {}", process.name, crate::health::human_size(process.memory), process.pid));
                    cy += 18.0;
                }
                if let Some((one, five, fifteen)) = sample.load {
                    u.faint(Pos2::new(area.left(), cy), &format!("Load {one:.2} · {five:.2} · {fifteen:.2}"));
                    cy += 18.0;
                }
                for gpu in sample.gpus.iter().take(2) {
                    u.faint(Pos2::new(area.left(), cy), &format!("GPU {} · driver {}", gpu.card, gpu.driver));
                    cy += 18.0;
                }
                for temp in sample.temperatures.iter().take(3) {
                    u.faint(Pos2::new(area.left(), cy), &format!("{} · {:.0} C", temp.label, temp.celsius));
                    cy += 18.0;
                }
                if let Some(battery) = &sample.battery {
                    u.faint(Pos2::new(area.left(), cy), &format!("{} · {:.0}% · {}", battery.name, battery.percent, battery.status));
                    cy += 18.0;
                }
                if let Some(total) = sample.boot.as_ref().and_then(|boot| boot.total_ms) {
                    u.faint(Pos2::new(area.left(), cy), &format!("Boot {:.1} s", total as f32 / 1000.0));
                    cy += 18.0;
                }
                for unit in sample.failed_units.iter().take(3) {
                    u.faint(Pos2::new(area.left(), cy), &format!("Failed unit: {unit}"));
                    cy += 18.0;
                }
                for error in sample.recent_errors.iter().take(2) {
                    let clipped = widgets::ellipsis(&u.painter, error, u.ty.regular(u.ty.caption), area.width() - 20.0);
                    u.faint(Pos2::new(area.left(), cy), &format!("Error: {clipped}"));
                    cy += 18.0;
                }
                for disk in sample.smart.iter().take(2) {
                    let verdict = match disk.passed {
                        Some(true) => "PASSED",
                        Some(false) => "FAILED",
                        None => "unknown",
                    };
                    u.faint(Pos2::new(area.left(), cy), &format!("SMART {} · {}", disk.device, verdict));
                    cy += 18.0;
                }
                for net in sample.network.iter().take(2) {
                    u.faint(Pos2::new(area.left(), cy), &format!("Network {} · {}", net.name, net.state));
                    cy += 18.0;
                }
            }
            cy += 8.0;
            let scan = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(110.0, 26.0));
            if u.button(scan, "disp-scan", "Find displays", false, true) {
                core.displays.scan();
            }
            let save = Rect::from_min_size(Pos2::new(scan.right() + 8.0, cy), Vec2::new(140.0, 26.0));
            if u.button(save, "disp-save", "Save arrangement", false, true) {
                let _ = core.displays.save_profile("This desk");
            }
            cy += 30.0;
            if core.displays.items().is_empty() {
                u.faint(Pos2::new(area.left(), cy), "No display scan yet.");
                cy += 18.0;
            }
            let home = core.displays.home_display().map(|display| display.id.clone());
            let rows: Vec<(String, String, bool)> = core
                .displays
                .items()
                .iter()
                .take(3)
                .map(|display| (display.id.clone(), display.label(), Some(&display.id) == home.as_ref()))
                .collect();
            for (id, label, is_home) in rows {
                u.faint(Pos2::new(area.left(), cy), &label);
                let chip = Rect::from_min_size(Pos2::new(area.right() - 118.0, cy - 3.0), Vec2::new(112.0, 22.0));
                let picked = u.chip(chip, &format!("disp-move-{id}"), if is_home { "Aether is here" } else { "Move here" }, is_home);
                if picked && !is_home {
                    cmds.push(Cmd::DisplaysMoveTo(id));
                }
                cy += 22.0;
            }
            if let Some(note) = core.displays.notice.clone() {
                u.faint(Pos2::new(area.left(), cy), &note);
                cy += 18.0;
            }
            u.faint(Pos2::new(area.left(), cy), "Aether checks the display list every 2 s.");
            cy += 18.0;
            cy += 6.0;
            let audio_scan = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(110.0, 26.0));
            if u.button(audio_scan, "audio-scan", "Find audio", false, true) {
                core.audio.scan();
            }
            let mute = Rect::from_min_size(Pos2::new(audio_scan.right() + 8.0, cy), Vec2::new(76.0, 26.0));
            if u.button(mute, "audio-mute", if core.audio.muted { "Unmute" } else { "Mute" }, core.audio.muted, true) {
                core.audio.toggle_mute();
                core.volume = if core.audio.muted { 0.0 } else { core.audio.master };
                changed = true;
            }
            let quieter = Rect::from_min_size(Pos2::new(mute.right() + 8.0, cy), Vec2::new(30.0, 26.0));
            if u.button(quieter, "audio-down", "−", false, true) {
                core.audio.nudge(-0.05);
                changed = true;
            }
            let louder = Rect::from_min_size(Pos2::new(quieter.right() + 4.0, cy), Vec2::new(30.0, 26.0));
            if u.button(louder, "audio-up", "+", false, true) {
                core.audio.nudge(0.05);
                changed = true;
            }
            // The one press that writes to the system, so a slider drag never
            // calls the endpoint on every frame.
            let apply = Rect::from_min_size(Pos2::new(louder.right() + 8.0, cy), Vec2::new(140.0, 26.0));
            if u.button(apply, "audio-apply", "Apply to system", false, core.modules.is_on("app.display")) {
                match core.audio.apply() {
                    Ok(system) => note = format!("System output is {}%{}", (system.level * 100.0).round() as u32, if system.muted { ", muted" } else { "" }),
                    Err(why) => note = why,
                }
                core.volume = if core.audio.muted { 0.0 } else { core.audio.master };
                changed = true;
            }
            cy += 30.0;
            u.faint(Pos2::new(area.left(), cy), &core.audio.status());
        }
        Section::Look => {
            u.text(Pos2::new(area.left(), cy), "Theme recipes", u.ty.body, true);
            cy += 24.0;
            let recipes: Vec<(String, String, bool)> = core.theme_studio.recipes().iter().map(|recipe| (recipe.id.clone(), recipe.name.clone(), core.theme_studio.active().id == recipe.id)).collect();
            let mut x = area.left();
            for (id, name, active) in recipes {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(128.0, 28.0));
                if u.chip(rect, &format!("theme-{id}"), &name, active) {
                    if core.theme_studio.activate(&id).is_ok() {
                        let applied = core.theme_studio.apply(&mut core.theme);
                        core.text_scale = applied.text_scale;
                        core.reduced_motion = !applied.motion || core.reduced_motion;
                        if let Some(wallpaper) = crate::prefs::Wallpaper::parse(&applied.wallpaper) {
                            cmds.push(Cmd::SetWallpaper(wallpaper));
                        }
                        changed = true;
                    }
                }
                x += 134.0;
                if x + 128.0 > area.right() {
                    x = area.left();
                    cy += 34.0;
                }
            }
            cy += 40.0;
            u.text(Pos2::new(area.left(), cy), "Accent", u.ty.body, true);
            cy += 22.0;
            let accents = crate::branding::HUB_ACCENTS;
            let mut x = area.left();
            for accent in accents {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(54.0, 24.0));
                if u.chip(rect, &format!("accent-{accent}"), accent, core.theme_studio.active().accent == accent) {
                    if core.theme_studio.set_accent(accent).is_ok() {
                        core.theme_studio.apply(&mut core.theme);
                    }
                    changed = true;
                }
                x += 60.0;
            }
            cy += 34.0;
            let scale = core.theme_studio.active().text_scale;
            u.faint(Pos2::new(area.left(), cy), &format!("Type {:.0}% · corners {:.1}×", scale * 100.0, core.theme_studio.active().radius_scale));
            let minus = Rect::from_min_size(Pos2::new(area.left() + 190.0, cy - 3.0), Vec2::new(28.0, 22.0));
            if u.button(minus, "type-minus", "−", false, true) {
                core.theme_studio.set_text_scale(scale - 0.05);
                core.theme_studio.apply(&mut core.theme);
                changed = true;
            }
            let plus = Rect::from_min_size(Pos2::new(minus.right() + 4.0, cy - 3.0), Vec2::new(28.0, 22.0));
            if u.button(plus, "type-plus", "+", false, true) {
                core.theme_studio.set_text_scale(scale + 0.05);
                core.theme_studio.apply(&mut core.theme);
                changed = true;
            }
            cy += 34.0;
            u.text(Pos2::new(area.left(), cy), "Widgets", u.ty.body, true);
            cy += 22.0;
            let mut x = area.left();
            for kind in crate::widgets_system::WidgetKind::ALL {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(104.0, 26.0));
                if u.button(rect, &format!("wd-{}", kind.key()), &format!("+ {}", kind.label()), false, core.widgets.len() < 12) {
                    core.widgets.add(kind);
                    changed = true;
                }
                x += 110.0;
                if x + 104.0 > area.right() {
                    x = area.left();
                    cy += 32.0;
                }
            }
            cy += 38.0;
            let selected = core.widgets.selected;
            u.faint(Pos2::new(area.left(), cy), &format!("{} widget(s) · {} editing", core.widgets.len(), if core.widgets.editing { "on" } else { "off" }));
            let edit = Rect::from_min_size(Pos2::new(area.left() + 260.0, cy - 4.0), Vec2::new(90.0, 24.0));
            if u.button(edit, "wd-edit", if core.widgets.editing { "Done" } else { "Arrange" }, core.widgets.editing, true) {
                core.widgets.editing = !core.widgets.editing;
            }
            if let Some(id) = selected {
                let left = Rect::from_min_size(Pos2::new(area.left() + 358.0, cy - 4.0), Vec2::new(28.0, 24.0));
                if u.button(left, "wd-left", "←", false, true) {
                    core.widgets.move_by(id, -1, 0);
                    changed = true;
                }
                let right = Rect::from_min_size(Pos2::new(left.right() + 4.0, cy - 4.0), Vec2::new(28.0, 24.0));
                if u.button(right, "wd-right", "→", false, true) {
                    core.widgets.move_by(id, 1, 0);
                    changed = true;
                }
                let grow = Rect::from_min_size(Pos2::new(right.right() + 4.0, cy - 4.0), Vec2::new(62.0, 24.0));
                if u.button(grow, "wd-grow", "Bigger", false, true) {
                    core.widgets.resize_by(id, 1, 1);
                    changed = true;
                }
                let remove = Rect::from_min_size(Pos2::new(grow.right() + 4.0, cy - 4.0), Vec2::new(62.0, 24.0));
                if u.button(remove, "wd-remove", "Remove", false, true) {
                    core.widgets.remove(id);
                    changed = true;
                }
            }
            cy += 36.0;
            u.text(Pos2::new(area.left(), cy), "Visual profiles", u.ty.body, true);
            cy += 22.0;
            let profiles: Vec<(String, String, bool)> = core.profiles.profiles().iter().map(|profile| (profile.id.clone(), profile.name.clone(), core.profiles.active_id() == profile.id)).collect();
            let mut x = area.left();
            for (id, name, active) in profiles {
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(110.0, 26.0));
                if u.chip(rect, &format!("profile-{id}"), &name, active) {
                    if let Ok(effects) = core.profiles.activate(&id) {
                        cmds.push(Cmd::ApplyProfile(effects));
                    }
                    changed = true;
                }
                x += 116.0;
                if x + 110.0 > area.right() {
                    x = area.left();
                    cy += 32.0;
                }
            }
            cy += 34.0;
            u.text(Pos2::new(area.left(), cy), "Dock", u.ty.body, true);
            cy += 22.0;
            let auto = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(140.0, 26.0));
            if u.button(auto, "dock-auto", if core.dock_autohide { "Auto-hide on" } else { "Auto-hide off" }, core.dock_autohide, true) {
                core.dock_autohide = !core.dock_autohide;
                changed = true;
            }
            u.faint(Pos2::new(auto.right() + 12.0, cy + 5.0), &format!("Pinned: {}", core.dock_pinned.iter().map(|id| id.app_name()).collect::<Vec<_>>().join(", ")));
            cy += 34.0;
            let mut x = area.left();
            for id in crate::app::WindowId::all() {
                if id == crate::app::WindowId::FilesTab {
                    continue;
                }
                let pinned = core.dock_pinned.contains(&id);
                let rect = Rect::from_min_size(Pos2::new(x, cy), Vec2::new(96.0, 24.0));
                if u.chip(rect, &format!("pin-{}", id.key()), id.app_name(), pinned) {
                    if pinned {
                        core.dock_pinned.retain(|entry| *entry != id);
                    } else {
                        if core.dock_pinned.len() >= 7 {
                            core.dock_pinned.remove(0);
                        }
                        core.dock_pinned.push(id);
                    }
                    changed = true;
                }
                x += 102.0;
                if x + 96.0 > area.right() {
                    x = area.left();
                    cy += 30.0;
                }
            }
            cy += 34.0;
            u.faint(Pos2::new(area.left(), cy), crate::profiles::Profiles::isolation_note());
        }
        Section::Access => {
            u.text(Pos2::new(area.left(), cy), "Accessibility", u.ty.body, true);
            cy += 22.0;
            let rows: Vec<(String, String, bool)> = core.a11y.rows();
            for (label, value, on) in rows {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 26.0));
                u.painter.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, &label, u.ty.regular(u.ty.caption), theme.colors.text_secondary());
                let toggle = Rect::from_center_size(Pos2::new(row.right() - 160.0, row.center().y), Vec2::new(120.0, 22.0));
                if u.button(toggle, &format!("a11y-{label}"), &value, on, true) {
                    let key = match label.as_str() {
                        "High contrast" => "contrast",
                        "Reduced motion" => "motion",
                        "Always show focus" => "focus",
                        "Larger targets" => "targets",
                        "Underline focus" => "underline",
                        "Announce changes" => "announce",
                        _ => "",
                    };
                    if key.is_empty() {
                        core.a11y.settings.cycle_scale(true);
                        core.text_scale = core.a11y.settings.text_scale;
                    } else {
                        core.a11y.toggle(key);
                    }
                    core.high_contrast = core.a11y.settings.high_contrast;
                    core.reduced_motion = core.a11y.settings.reduced_motion;
                    want_always_focus = core.a11y.settings.always_show_focus;
                    if core.a11y.settings.announce_changes {
                        cmds.push(Cmd::IntelExec("notify".into(), vec![("title".into(), "Accessibility changed".into()), ("body".into(), format!("{label}: {value}"))]));
                    }
                    changed = true;
                }
                cy += 30.0;
            }
            cy += 8.0;
            u.text(Pos2::new(area.left(), cy), "Permissions", u.ty.body, true);
            cy += 22.0;
            let rows: Vec<(String, bool, bool, String)> = core.privacy.rows(&core.intel).iter().map(|row| (row.permission.label().to_string(), row.granted, row.awaiting, format!("{} action(s) · {}", row.actions, row.state()))).collect();
            for (label, granted, _awaiting, detail) in rows {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 24.0));
                u.painter.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, &label, u.ty.regular(u.ty.caption), theme.colors.text_primary());
                u.faint(Pos2::new(row.left() + 190.0, row.center().y - 7.0), &detail);
                let toggle = Rect::from_center_size(Pos2::new(row.right() - 46.0, row.center().y), Vec2::new(82.0, 20.0));
                if u.button(toggle, &format!("perm-{label}"), if granted { "Allowed" } else { "Blocked" }, granted, true) {
                    if let Some(permission) = crate::intel::Permission::ALL.into_iter().find(|permission| permission.label() == label) {
                        core.privacy.set_permission(&mut core.intel, permission, !granted);
                    }
                    changed = true;
                }
                cy += 27.0;
            }
            cy += 6.0;
            for warning in core.privacy.warnings(&core.intel).iter().take(2) {
                u.faint(Pos2::new(area.left(), cy), &format!("• {warning}"));
                cy += 17.0;
            }
        }
        Section::Studio => {
            let screen = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(140.0, 28.0));
            if u.button(screen, "cap-screen", "Capture screen", false, true) {
                match core.capture.capture_screen() {
                    Ok(shot) => hub.picked_shot = shot.id,
                    Err(why) => note = why,
                }
                changed = true;
            }
            let region = Rect::from_min_size(Pos2::new(screen.right() + 8.0, cy), Vec2::new(140.0, 28.0));
            if u.button(region, "cap-region", "Capture region", false, true) {
                match core.capture.capture_region(80, 80, 400, 300) {
                    Ok(shot) => hub.picked_shot = shot.id,
                    Err(why) => note = why,
                }
                changed = true;
            }
            let record = Rect::from_min_size(Pos2::new(region.right() + 8.0, cy), Vec2::new(120.0, 28.0));
            let recording = core.capture.recording.is_some();
            if u.button(record, "cap-record", if recording { "Stop frames" } else { "Start frames" }, recording, true) {
                if recording {
                    core.capture.stop_recording();
                } else {
                    core.capture.start_recording();
                }
                changed = true;
            }
            cy += 34.0;
            u.faint(Pos2::new(area.left(), cy), &core.capture.status());
            if !note.is_empty() {
                u.faint(Pos2::new(area.left(), cy + 16.0), &note);
            }
            cy += 40.0;
            // One real window at a time, so the studio never photographs the
            // whole desktop when a person asked for one app.
            let find = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(120.0, 26.0));
            if u.button(find, "cap-windows", "Find windows", false, true) {
                let count = core.capture.refresh_windows();
                note = if count == 0 { "No window list is available here.".into() } else { format!("{count} window(s) found.") };
                changed = true;
            }
            cy += 32.0;
            let windows: Vec<(isize, String)> = core.capture.windows.iter().take(4).map(|window| (window.handle, window.title.clone())).collect();
            for (handle, title) in windows {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 26.0));
                u.painter.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&u.painter, &title, u.ty.regular(u.ty.caption), row.width() - 150.0), u.ty.regular(u.ty.caption), theme.colors.text_secondary());
                let take = Rect::from_center_size(Pos2::new(row.right() - 44.0, row.center().y), Vec2::new(72.0, 22.0));
                if u.button(take, &format!("cap-win-{handle}"), "Capture", false, true) {
                    match core.capture.capture_window(handle, &title) {
                        Ok(shot) => hub.picked_shot = shot.id,
                        Err(why) => note = why,
                    }
                    changed = true;
                }
                cy += 26.0;
            }
            cy += 8.0;
            u.text(Pos2::new(area.left(), cy), "Captures", u.ty.body, true);
            cy += 22.0;
            let shots: Vec<(u64, String, String)> = core.capture.shots().iter().take(4).map(|shot| (shot.id, shot.kind.label().to_string(), format!("{} · {}×{}", crate::health::human_size(shot.bytes), shot.width, shot.height))).collect();
            if shots.is_empty() {
                u.faint(Pos2::new(area.left(), cy), "No captures yet.");
            }
            for (id, kind, detail) in shots {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 26.0));
                u.faint(Pos2::new(row.left(), row.center().y - 7.0), &format!("{kind} · {detail}"));
                let del = Rect::from_center_size(Pos2::new(row.right() - 40.0, row.center().y), Vec2::new(64.0, 20.0));
                if u.button(del, &format!("shot-x-{id}"), "Delete", false, true) {
                    core.capture.delete(id);
                    changed = true;
                }
                cy += 28.0;
            }
            cy += 8.0;
            let check = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(120.0, 26.0));
            if u.button(check, "upd-check", "Check updates", false, true) {
                let check = core.updates.check();
                note = check.status;
                changed = true;
            }
            let recovery = Rect::from_min_size(Pos2::new(check.right() + 8.0, cy), Vec2::new(140.0, 26.0));
            if u.button(recovery, "open-recovery", "Backup & restore", false, true) {
                cmds.push(Cmd::Open(crate::app::WindowId::Recovery));
            }
            cy += 32.0;
            u.faint(Pos2::new(area.left(), cy), &core.updates.status());
            cy += 22.0;
            // The signed channel: trust the key once, then fetch, stage, apply.
            let trust = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(140.0, 26.0));
            if u.button(trust, "upd-trust", "Trust channel key", false, core.updates.source.exists()) {
                cmds.push(Cmd::UpdatesTrust);
            }
            let fetch = Rect::from_min_size(Pos2::new(trust.right() + 8.0, cy), Vec2::new(88.0, 26.0));
            if u.button(fetch, "upd-fetch", "Fetch", false, core.updates.trusted.is_some()) {
                cmds.push(Cmd::UpdatesFetch);
            }
            cy += 32.0;
            let install = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(120.0, 26.0));
            if u.button(install, "upd-install", "Install", false, core.updates.trusted.is_some()) {
                cmds.push(Cmd::UpdatesInstall);
            }
            let apply = Rect::from_min_size(Pos2::new(install.right() + 8.0, cy), Vec2::new(88.0, 26.0));
            if u.button(apply, "upd-apply", "Apply", false, core.updates.pending().is_some()) {
                cmds.push(Cmd::UpdatesApply(None));
            }
            cy += 30.0;
            if let Some(pending) = core.updates.pending() {
                u.faint(Pos2::new(area.left(), cy), &format!("{} is ready to install.", pending.version));
                cy += 18.0;
            }
            if let Some(version) = core.updates.applied.clone() {
                u.faint(Pos2::new(area.left(), cy), &format!("{version} was put in place. The old file is kept as .old."));
                cy += 18.0;
            }
            u.faint(Pos2::new(area.left(), cy), "Verify and stage first; Apply replaces the file and keeps the old one.");
        }
        Section::Modules => {
            let rows = core.modules.rows(&core.config_dir);
            let binary = crate::health::human_size(crate::modules::binary_bytes());
            u.faint(
                Pos2::new(area.left(), cy),
                &format!("{} · the code is one shared binary of {binary}; optional modules add no separate file in this build.", core.modules.summary()),
            );
            let top = cy + 20.0;
            let per = (rows.len() + 1) / 2;
            let column = (area.width() - 24.0) / 2.0;
            for (index, row) in rows.iter().enumerate() {
                let x = area.left() + (index / per) as f32 * (column + 24.0);
                let y = top + (index % per) as f32 * 26.0;
                let name = Rect::from_min_size(Pos2::new(x, y), Vec2::new(column - 62.0, 24.0));
                let picked = core.modules.selected.as_deref() == Some(row.id.as_str());
                if u.chip(name, &format!("mod-sel-{}", row.id), &row.name, picked) {
                    core.modules.selected = Some(row.id.clone());
                }
                let toggle = Rect::from_min_size(Pos2::new(x + column - 56.0, y), Vec2::new(52.0, 22.0));
                let label = if row.core { "Core" } else if row.on { "On" } else { "Off" };
                if u.button(toggle, &format!("mod-{}", row.id), label, row.on && !row.core, true) {
                    let result = if row.on { core.modules.disable(&row.id) } else { core.modules.enable(&row.id) };
                    match result {
                        Ok(text) => {
                            note = text;
                            if row.on {
                                if let Some(window) = crate::modules::find(&row.id).and_then(|module| module.window).and_then(crate::app::WindowId::from_key) {
                                    cmds.push(Cmd::Close(window));
                                }
                            } else if row.id == "app.browser" {
                                // Turning the module on reads its session at
                                // that moment, not on the next window frame.
                                core.browser.ensure_state();
                            }
                        }
                        Err(why) => note = why,
                    }
                    changed = true;
                }
            }
            let selected = core.modules.selected.clone().and_then(|id| crate::modules::find(&id));
            let bottom = area.bottom() - 86.0;
            if let Some(module) = selected {
                u.text(Pos2::new(area.left(), bottom), &format!("{} {}", module.name, module.version), u.ty.body, true);
                u.faint(Pos2::new(area.left(), bottom + 18.0), module.about);
                u.faint(
                    Pos2::new(area.left(), bottom + 34.0),
                    &format!(
                        "{} · needs {} · permissions {} · data {}",
                        if core.modules.is_on(module.id) { "on" } else { "off" },
                        if module.needs.is_empty() { "nothing".to_string() } else { module.needs.join(", ") },
                        if module.permissions.is_empty() { "none".to_string() } else { module.permissions.join(", ") },
                        crate::health::human_size(crate::modules::dir_bytes(&core.config_dir.join(module.data)))
                    ),
                );
                u.faint(Pos2::new(area.left(), bottom + 50.0), module.profile);
            } else {
                u.faint(Pos2::new(area.left(), bottom), "Pick a module to see its size, needs and permissions.");
            }
        }
        Section::Developer => {
            // The extension folder is read only when a person asks for it.
            let ext_on = core.modules.is_on("tool.extensions");
            let discover = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(120.0, 26.0));
            if u.button(discover, "ext-discover", "Find extensions", false, ext_on) {
                match core.extensions.ensure(ext_on) {
                    Ok(count) => note = format!("{count} extension(s) found."),
                    Err(why) => note = why,
                }
                changed = true;
            }
            let example = Rect::from_min_size(Pos2::new(discover.right() + 8.0, cy), Vec2::new(150.0, 26.0));
            if u.button(example, "ext-example", "Install example", false, ext_on) {
                let manifest = crate::extensions::Extensions::example();
                match core.extensions.install(manifest) {
                    Ok(()) => note = "Example installed. Press Start to allow it.".into(),
                    Err(why) => note = why,
                }
                changed = true;
            }
            if !ext_on {
                note = "The Extensions module is off. Turn it on in Modules.".into();
            }
            let docs = Rect::from_min_size(Pos2::new(example.right() + 8.0, cy), Vec2::new(150.0, 26.0));
            // The SDK is a module: with it off, the docs press is refused.
            let sdk_on = core.modules.is_on("tool.sdk");
            if u.button(docs, "sdk-docs", "Write SDK docs", false, sdk_on) {
                let text = crate::sdk::documentation(&core.intel);
                let path = sdk_path.clone();
                let ok = std::fs::write(&path, text).is_ok();
                note = if ok { format!("Written to {}", path.display()) } else { "Could not write the SDK docs.".into() };
            }
            if !sdk_on {
                note = "The SDK module is off. Turn it on in Modules to write the docs.".into();
            }
            cy += 32.0;
            // The developer log records only while its window is open, or while
            // a person pins it. A closed console holds nothing.
            let pin = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(190.0, 26.0));
            if u.button(pin, "dev-pin", if core.console_pin { "Recording while closed" } else { "Keep console recording" }, core.console_pin, ext_on) {
                core.console_pin = !core.console_pin;
                changed = true;
            }
            u.faint(
                Pos2::new(area.left() + 200.0, cy + 7.0),
                &format!(
                    "{} · {} byte(s) held · recording {}",
                    core.console.status(),
                    core.console.bytes(),
                    if core.console.capturing() { "on" } else { "off" }
                ),
            );
            cy += 32.0;
            // A remote repository is trusted only through a verified signature
            // over the exact index, then a digest check on each package.
            u.text(Pos2::new(area.left(), cy), "Repository", u.ty.body, true);
            cy += 22.0;
            let url_field = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(300.0, 26.0));
            u.field(url_field, "extrepo-url", "https://host/path", &mut core.extrepo.url);
            let key_field = Rect::from_min_size(Pos2::new(url_field.right() + 8.0, cy), Vec2::new(300.0, 26.0));
            u.field(key_field, "extrepo-key", "Signature key (hex, 64 characters)", &mut core.extrepo.key);
            let fetch = Rect::from_min_size(Pos2::new(key_field.right() + 8.0, cy), Vec2::new(110.0, 26.0));
            if u.button(fetch, "extrepo-fetch", "Fetch index", false, true) {
                match core.extrepo.fetch() {
                    Ok(count) => note = format!("{count} extension(s) verified."),
                    Err(why) => note = why,
                }
                core.extrepo.save(&repo_path);
                changed = true;
            }
            cy += 32.0;
            u.faint(Pos2::new(area.left(), cy), &core.extrepo.status());
            cy += 22.0;
            let remote: Vec<(String, String)> = core
                .extrepo
                .index
                .as_ref()
                .map(|index| index.entries.iter().map(|entry| (entry.id.clone(), entry.label())).collect())
                .unwrap_or_default();
            for (id, label) in remote {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 26.0));
                u.painter.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&u.painter, &label, u.ty.regular(u.ty.caption), row.width() - 140.0), u.ty.regular(u.ty.caption), theme.colors.text_secondary());
                let install = Rect::from_center_size(Pos2::new(row.right() - 50.0, row.center().y), Vec2::new(80.0, 22.0));
                if u.button(install, &format!("extrepo-get-{id}"), "Install", false, true) {
                    match core.extrepo.install(&id, &mut core.extensions) {
                        Ok(message) => note = message,
                        Err(why) => note = why,
                    }
                    changed = true;
                }
                cy += 26.0;
            }
            cy += 8.0;
            let extensions: Vec<(String, String, bool, Vec<String>)> = core
                .extensions
                .items()
                .iter()
                .map(|ext| (ext.manifest.id.clone(), format!("{} {} · {}", ext.manifest.name, ext.manifest.version, ext.pending().join(", ")), ext.enabled, ext.action_ids()))
                .collect();
            if extensions.is_empty() {
                let line = if !ext_on {
                    "The Extensions module is off, so nothing was read."
                } else if !core.extensions.is_loaded() {
                    "Not read yet. Press Find extensions to read the folder once."
                } else {
                    "No extensions found. Install the example to see the flow."
                };
                u.faint(Pos2::new(area.left(), cy), line);
            }
            for (id, label, enabled, _) in extensions {
                let row = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(area.width(), 28.0));
                u.painter.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&u.painter, &label, u.ty.regular(u.ty.caption), row.width() - 240.0), u.ty.regular(u.ty.caption), theme.colors.text_secondary());
                let toggle = Rect::from_center_size(Pos2::new(row.right() - 120.0, row.center().y), Vec2::new(70.0, 22.0));
                if u.button(toggle, &format!("ext-on-{id}"), if enabled { "Stop" } else { "Start" }, enabled, true) {
                    if enabled {
                        core.extensions.disable(&id, &mut core.intel);
                    } else {
                        if let Some(ext) = core.extensions.get(&id) {
                            let pending: Vec<crate::intel::Permission> = ext.grants.awaiting();
                            for permission in pending {
                                core.extensions.grant(&id, permission, true);
                            }
                        }
                        if let Err(why) = core.extensions.enable(&id, &mut core.intel) {
                            note = why;
                        }
                    }
                    changed = true;
                }
                let remove = Rect::from_center_size(Pos2::new(row.right() - 44.0, row.center().y), Vec2::new(64.0, 22.0));
                if u.button(remove, &format!("ext-x-{id}"), "Remove", false, true) {
                    core.extensions.remove(&id, &mut core.intel);
                    changed = true;
                }
                cy += 32.0;
            }
            cy += 6.0;
            let field = Rect::from_min_size(Pos2::new(area.left(), cy), Vec2::new(280.0, 26.0));
            u.field(field, "hub-log-query", "Filter the log", &mut core.console.query);
            let clear = Rect::from_min_size(Pos2::new(field.right() + 8.0, cy), Vec2::new(78.0, 26.0));
            if u.button(clear, "log-clear", "Clear", false, true) {
                core.console.clear();
            }
            let export = Rect::from_min_size(Pos2::new(clear.right() + 8.0, cy), Vec2::new(130.0, 26.0));
            if u.button(export, "log-export", "Export report", false, true) {
                let path = report_path.clone();
                let ok = std::fs::write(&path, core.console.export(&core.intel)).is_ok();
                note = if ok { format!("Report at {}", path.display().to_string()) } else { "Could not write the report.".into() };
            }
            cy += 34.0;
            u.faint(Pos2::new(area.left(), cy), &core.console.status());
            cy += 20.0;
            let lines: Vec<String> = core.console.filtered().iter().take(8).map(|line| line.text()).collect();
            for line in lines {
                u.painter.text(Pos2::new(area.left(), cy), Align2::LEFT_TOP, widgets::ellipsis(&u.painter, &line, u.ty.mono(u.ty.meta), area.width()), u.ty.mono(u.ty.meta), theme.colors.text_tertiary());
                cy += 17.0;
            }
        }
    }

    hub.region_note = note;
    core.focus.always_visible = want_always_focus;
    core.hub = hub;
    changed
}
