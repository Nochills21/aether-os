//! Aether Spaces: the activity dashboard, desktop arranger and focus editor.
//!
//! Cards show what a Space actually owns: its desktops, windows, pins,
//! wallpaper, notification rule and power profile. Switching asks the engine
//! for a `Switch`; the shell applies it to the real windows. Nothing here starts
//! an application, and nothing closes one.

use crate::app::{Cmd, WindowId};
use crate::fonts::Type;
use crate::spaces::{Section, Space, Spaces, Trigger};
use crate::tokens::{Mode, Theme};
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(
    spaces: &mut Spaces,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));

    let sidebar_w = 196.0;
    let sidebar = Rect::from_min_size(body.min, Vec2::new(sidebar_w, body.height()));
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, sidebar, 0.0, "glass-clear", true);
    painter.line_segment(
        [Pos2::new(sidebar.right(), sidebar.top()), Pos2::new(sidebar.right(), sidebar.bottom())],
        Stroke::new(1.0, theme.colors.border_subtle()),
    );

    let active = spaces.active_space().clone();
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 26.0),
        Align2::LEFT_TOP,
        "Aether Spaces",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 48.0),
        Align2::LEFT_TOP,
        format!("{} · {} desktops", active.name, active.desktops),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let section = spaces.section;
    let mut y = sidebar.top() + 84.0;
    painter.text(Pos2::new(sidebar.left() + 18.0, y), Align2::LEFT_TOP, "SPACES", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 22.0;
    for (index, item) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 32.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("spaces-nav", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let selected = *item == section;
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        if selected {
            painter.rect_filled(Rect::from_min_size(Pos2::new(row.left() + 2.0, row.top() + 5.0), Vec2::new(2.5, 20.0)), theme.radii().xs, theme.colors.accent());
        }
        painter.text(Pos2::new(row.left() + 16.0, row.center().y), Align2::LEFT_CENTER, item.label(), ty.regular(ty.body), if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() });
        let badge = match item {
            Section::Overview => spaces.spaces.len().to_string(),
            Section::Spaces => spaces.custom_count().to_string(),
            Section::Layout => active.enabled().to_string(),
            Section::Focus => active.triggers.len().to_string(),
        };
        let chip = Rect::from_min_size(Pos2::new(row.right() - 34.0, row.center().y - 8.0), Vec2::new(26.0, 16.0));
        painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
        painter.text(chip.center(), Align2::CENTER_CENTER, badge, ty.regular(ty.caption), theme.colors.text_tertiary());
        if widgets::activated(ui.ctx(), &response, focused) {
            spaces.section = *item;
            spaces.notice = None;
        }
    }

    let foot = Rect::from_min_size(Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 128.0), Vec2::new(sidebar_w - 24.0, 116.0));
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(1));
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 10.0), Align2::LEFT_TOP, "ACTIVE SPACE", ty.medium(ty.caption), theme.colors.text_tertiary());
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 28.0), Align2::LEFT_TOP, &active.name, ty.semibold(ty.meta), theme.colors.text_primary());
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 46.0),
        Align2::LEFT_TOP,
        format!("{} · {}", active.profile.label(), active.power.label()),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    for (index, line) in [
        format!("{} desktops · {} windows", active.desktops, active.enabled()),
        if spaces.silenced() { "Notifications held".into() } else { "Notifications on".into() },
        format!("{} of {} Spaces used", spaces.spaces.len(), crate::spaces::MAX_SPACES),
    ]
    .iter()
    .enumerate()
    {
        painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 66.0 + index as f32 * 15.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 16.0));
    let mut top = content.top();
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, section.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    let switch = Rect::from_min_size(Pos2::new(content.right() - 108.0, top - 2.0), Vec2::new(108.0, 28.0));
    if small_button(ui, theme, ty, focus, switch, "Next Space", ButtonKind::Secondary) {
        cmds.push(Cmd::SpacesNext);
    }
    top += 30.0;
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, section.detail(), ty.regular(ty.body), theme.colors.text_secondary());
    top += 26.0;

    if let Some((text, at)) = &spaces.flash {
        if at.elapsed().as_secs_f32() < 2.4 {
            let pill = Rect::from_min_size(Pos2::new(content.right() - 210.0, top - 2.0), Vec2::new(200.0, 24.0));
            painter.rect_filled(pill, theme.radii().component("switch"), theme.colors.accent().gamma_multiply(0.22));
            painter.text(pill.center(), Align2::CENTER_CENTER, text, ty.medium(ty.caption), theme.colors.text_primary());
        }
    }

    if let Some(notice) = &spaces.notice {
        painter.text(
            Pos2::new(content.left(), top + 2.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, notice, ty.regular(ty.caption), content.width() - 10.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        top += 22.0;
    }

    match section {
        Section::Overview => overview(spaces, theme, ty, ui, content, top, focus, cmds),
        Section::Spaces => library(spaces, theme, ty, ui, content, top, focus, cmds),
        Section::Layout => layout(spaces, theme, ty, ui, content, top, focus, cmds),
        Section::Focus => focus_section(spaces, theme, ty, ui, content, top, focus, cmds),
    }
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(spaces: &mut Spaces, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 820.0, "spaces-overview", |ui, origin, area| {
        let p = ui.painter().clone();
        let active = spaces.active_space().clone();
        let hero = Rect::from_min_size(Pos2::new(area.left(), origin.y), Vec2::new(area.width(), 120.0));
        hero_card(&p, theme, hero, &active);
        p.text(Pos2::new(hero.left() + 18.0, hero.top() + 14.0), Align2::LEFT_TOP, "YOU ARE HERE", ty.medium(ty.caption), theme.colors.accent());
        p.text(Pos2::new(hero.left() + 18.0, hero.top() + 32.0), Align2::LEFT_TOP, &active.name, ty.semibold(theme.typ().heading), theme.colors.text_primary());
        p.text(
            Pos2::new(hero.left() + 18.0, hero.top() + 64.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &format!("{} · {} · {} pinned", active.profile.label(), if active.workflow.is_empty() { active.profile.detail() } else { &active.workflow }, active.pinned.len()), ty.regular(ty.caption), hero.width() - 260.0),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let facts = [
            (format!("{}", active.desktops), "desktops"),
            (format!("{}", active.enabled()), "windows"),
            (format!("{}", active.pinned.len()), "pinned"),
            (if spaces.silenced() { "Held".into() } else { "On".into() }, "notifications"),
        ];
        for (index, (value, label)) in facts.iter().enumerate() {
            let x = hero.left() + 18.0 + index as f32 * 74.0;
            p.text(Pos2::new(x, hero.bottom() - 30.0), Align2::LEFT_TOP, value, ty.semibold(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(x, hero.bottom() - 13.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        let now = Rect::from_min_size(Pos2::new(hero.right() - 112.0, hero.bottom() - 38.0), Vec2::new(96.0, 26.0));
        if small_button(ui, theme, ty, focus, now, "Open layout", ButtonKind::Secondary) {
            spaces.section = Section::Layout;
        }
        let mut y = hero.bottom() + 18.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "SWITCH SPACE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(area.right(), y), Align2::RIGHT_TOP, "click a card · ⌘ Alt 1–5 · ⌘ Alt S", ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        let gap = 8.0;
        let card_w = (area.width() - gap * 2.0) / 3.0;
        for (index, space) in spaces.spaces.clone().iter().enumerate() {
            let column = index % 3;
            let row = index / 3;
            let rect = Rect::from_min_size(Pos2::new(area.left() + column as f32 * (card_w + gap), y + row as f32 * 68.0), Vec2::new(card_w, 62.0));
            if space_card(&p, theme, ty, rect, space, index == spaces.active) {
                cmds.push(Cmd::SpacesSwitch(space.id.clone()));
            }
            let response = ui.interact(rect, egui::Id::new(("space-card", index)), Sense::click());
            let focused = focus.register(response.id, rect);
            if focused {
                widgets::focus_ring(&p, theme, rect);
            }
            if widgets::activated(ui.ctx(), &response, focused) && index != spaces.active {
                cmds.push(Cmd::SpacesSwitch(space.id.clone()));
            }
        }
        let rows = (spaces.spaces.len() + 2) / 3;
        y += rows as f32 * 68.0 + 8.0;

        let ai = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 94.0));
        card(&p, theme, ai);
        p.text(Pos2::new(ai.left() + 14.0, ai.top() + 10.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(ai.left() + 84.0, ai.top() + 10.0), Align2::LEFT_TOP, "Prepare a Space, and Aether arranges it after you approve", ty.medium(ty.meta), theme.colors.text_primary());
        p.text(
            Pos2::new(ai.left() + 14.0, ai.top() + 30.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &advice(spaces), ty.regular(ty.caption), ai.width() - 30.0),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let field = Rect::from_min_size(Pos2::new(ai.left() + 14.0, ai.bottom() - 30.0), Vec2::new(ai.width() - 152.0, 22.0));
        p.rect_filled(field, theme.radii().component("control"), theme.colors.surface(2));
        p.rect_stroke(field, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
        let text_rect = field.shrink2(Vec2::new(7.0, 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
        let edit = child.add(
            egui::TextEdit::singleline(&mut spaces.request)
                .hint_text("Prepare my Study Space")
                .font(ty.regular(ty.caption))
                .frame(false)
                .desired_width(text_rect.width())
                .margin(Vec2::new(0.0, 2.0)),
        );
        if edit.has_focus() {
            widgets::focus_ring(&p, theme, field);
        }
        let plan = Rect::from_min_size(Pos2::new(ai.right() - 130.0, ai.bottom() - 30.0), Vec2::new(72.0, 22.0));
        if small_button(ui, theme, ty, focus, plan, "Plan", ButtonKind::Primary) {
            cmds.push(Cmd::SpacesPlan(spaces.request.clone()));
        }
        let quick = Rect::from_min_size(Pos2::new(ai.right() - 54.0, ai.bottom() - 30.0), Vec2::new(40.0, 22.0));
        if small_button(ui, theme, ty, focus, quick, "Now", ButtonKind::Ghost) {
            cmds.push(Cmd::SpacesPlan("Prepare my Study Space".into()));
        }
        y = ai.bottom() + 14.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "RECENT", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        for event in spaces.events.iter().take(4) {
            p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, &event.at, ty.mono(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(area.left() + 48.0, y), Align2::LEFT_TOP, widgets::ellipsis(&p, &event.detail, ty.regular(ty.caption), area.width() - 160.0), ty.regular(ty.caption), if event.ok { theme.colors.text_secondary() } else { theme.colors.warning() });
            p.text(Pos2::new(area.right(), y), Align2::RIGHT_TOP, &event.action, ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 17.0;
        }
        if spaces.recovered {
            p.text(Pos2::new(area.left(), y + 6.0), Align2::LEFT_TOP, "Recovered from the last session", ty.regular(ty.caption), theme.colors.success());
        }
    });
}

fn advice(spaces: &Spaces) -> String {
    if let Some((_, body)) = spaces.hint() {
        return body;
    }
    format!("{} is ready. Switching keeps every application running and restores the desktop you left.", spaces.active_space().name)
}

fn hero_card(p: &egui::Painter, theme: &Theme, rect: Rect, space: &Space) {
    card(p, theme, rect);
    p.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent().gamma_multiply(0.55)));
    wallpaper_strip(p, theme, Rect::from_min_size(Pos2::new(rect.right() - 210.0, rect.top() + 14.0), Vec2::new(192.0, 30.0)), space);
}

fn wallpaper_strip(p: &egui::Painter, theme: &Theme, rect: Rect, space: &Space) {
    let (a, b) = wallpaper_colors(theme, space);
    let left = Rect::from_min_size(rect.min, Vec2::new(rect.width() / 2.0, rect.height()));
    let right = Rect::from_min_size(Pos2::new(rect.center().x, rect.top()), Vec2::new(rect.width() / 2.0, rect.height()));
    p.rect_filled(left, theme.radii().component("control"), a);
    p.rect_filled(right, theme.radii().component("control"), b);
    p.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
}

fn wallpaper_colors(theme: &Theme, space: &Space) -> (egui::Color32, egui::Color32) {
    match space.wallpaper {
        crate::prefs::Wallpaper::Flow => (theme.colors.accent().gamma_multiply(0.55), theme.colors.surface(3)),
        crate::prefs::Wallpaper::Dusk => (theme.colors.warning().gamma_multiply(0.45), theme.colors.surface(3)),
        crate::prefs::Wallpaper::Meadow => (theme.colors.success().gamma_multiply(0.40), theme.colors.surface(3)),
    }
}

fn space_card(p: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, space: &Space, active: bool) -> bool {
    card(p, theme, rect);
    if active {
        p.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent()));
    }
    wallpaper_strip(p, theme, Rect::from_min_size(Pos2::new(rect.right() - 54.0, rect.top() + 12.0), Vec2::new(40.0, 20.0)), space);
    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 8.0), Align2::LEFT_TOP, &space.name, ty.medium(ty.meta), theme.colors.text_primary());
    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 26.0), Align2::LEFT_TOP, if space.builtin { "Built-in profile" } else { "Custom profile" }, ty.regular(ty.caption), theme.colors.text_secondary());
    p.text(
        Pos2::new(rect.left() + 12.0, rect.bottom() - 17.0),
        Align2::LEFT_TOP,
        format!("{} desktops · {} open · {} pinned", space.desktops, space.enabled(), space.pinned.len()),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    if active {
        p.text(Pos2::new(rect.right() - 8.0, rect.top() + 8.0), Align2::RIGHT_TOP, "active", ty.regular(ty.caption), theme.colors.accent());
    }
    false
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

fn library(spaces: &mut Spaces, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 780.0, "spaces-library", |ui, origin, area| {
        let p = ui.painter().clone();
        let list_w = 200.0;
        let list = Rect::from_min_size(Pos2::new(area.left(), origin.y), Vec2::new(list_w, 260.0));
        p.text(Pos2::new(list.left(), list.top()), Align2::LEFT_TOP, "PROFILES", ty.medium(ty.caption), theme.colors.text_tertiary());
        let mut ly = list.top() + 20.0;
        for (index, space) in spaces.spaces.clone().iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(list.left(), ly), Vec2::new(list_w, 36.0));
            let selected = index == spaces.selected;
            p.rect_filled(row, theme.radii().component("control"), if selected { theme.colors.surface(3) } else { theme.colors.surface(1) });
            if selected {
                p.rect_filled(Rect::from_min_size(Pos2::new(row.left() + 1.0, row.top() + 6.0), Vec2::new(2.0, 24.0)), theme.radii().xs, theme.colors.accent());
            }
            wallpaper_strip(&p, theme, Rect::from_min_size(Pos2::new(row.right() - 28.0, row.top() + 11.0), Vec2::new(18.0, 12.0)), space);
            p.text(Pos2::new(row.left() + 12.0, row.top() + 6.0), Align2::LEFT_TOP, &space.name, ty.medium(ty.caption), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 12.0, row.top() + 21.0), Align2::LEFT_TOP, if space.builtin { "Built-in profile" } else { "Custom profile" }, ty.regular(ty.caption), theme.colors.text_tertiary());
            let response = ui.interact(row, egui::Id::new(("space-row", index)), Sense::click());
            let focused = focus.register(response.id, row);
            if focused {
                widgets::focus_ring(&p, theme, row);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                spaces.selected = index;
                spaces.workflow_input = space.workflow.clone();
            }
            ly += 40.0;
        }

        let create = Rect::from_min_size(Pos2::new(list.left(), ly + 8.0), Vec2::new(list_w, 26.0));
        p.rect_filled(create, theme.radii().component("control"), theme.colors.surface(2));
        let text_rect = create.shrink2(Vec2::new(7.0, 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
        let edit = child.add(
            egui::TextEdit::singleline(&mut spaces.name_input)
                .hint_text("New Space name")
                .font(ty.regular(ty.caption))
                .frame(false)
                .desired_width(text_rect.width() - 4.0)
                .margin(Vec2::new(0.0, 2.0)),
        );
        if edit.has_focus() {
            widgets::focus_ring(&p, theme, create);
        }
        let add = Rect::from_min_size(Pos2::new(list.left(), ly + 42.0), Vec2::new(list_w, 26.0));
        if small_button(ui, theme, ty, focus, add, "Create Space", ButtonKind::Primary) {
            cmds.push(Cmd::SpacesCreate);
        }

        let editor_x = area.left() + list_w + 20.0;
        let editor_w = area.right() - editor_x;
        let selected = spaces.selected_space().clone();
        let mut ey = origin.y;
        p.text(Pos2::new(editor_x, ey), Align2::LEFT_TOP, format!("{} · {}", selected.name, if selected.builtin { "built-in profile" } else { "custom profile" }), ty.semibold(theme.typ().section), theme.colors.text_primary());
        ey += 28.0;
        let detail = selected.profile.detail();
        for line in widgets::wrap_lines(&p, detail, ty.regular(ty.caption), editor_w).into_iter().take(1) {
            p.text(Pos2::new(editor_x, ey), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        ey += 22.0;

        let settings: [(&str, &str, String); 7] = [
            ("wallpaper", "WALLPAPER", selected.wallpaper.label().into()),
            ("appearance", "APPEARANCE", if selected.mode == Mode::Light { "Light".into() } else { "Dark".into() }),
            ("desktops", "DESKTOPS", format!("{} · {}", selected.desktops, selected.desktop_name(0))),
            ("layout", "LAYOUT", if selected.tiling { "Tiled".into() } else { "Floating".into() }),
            ("notify", "NOTIFICATIONS", selected.notify.label().into()),
            ("power", "POWER", selected.power.label().into()),
            ("startup", "STARTUP", selected.startup.label().into()),
        ];
        for (key, label, value) in settings.iter() {
            let rect = Rect::from_min_size(Pos2::new(editor_x, ey), Vec2::new(editor_w, 38.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 7.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 22.0), Align2::LEFT_TOP, widgets::ellipsis(&p, value, ty.medium(ty.caption), rect.width() - 130.0), ty.medium(ty.caption), theme.colors.text_primary());
            let action = Rect::from_min_size(Pos2::new(rect.right() - 92.0, rect.top() + 7.0), Vec2::new(80.0, 24.0));
            if small_button(ui, theme, ty, focus, action, if *key == "desktops" { "Cycle" } else { "Change" }, ButtonKind::Secondary) {
                if let Some(space) = spaces.space_mut(&selected.id) {
                    match *key {
                        "wallpaper" => space.wallpaper = next_wallpaper(space.wallpaper),
                        "appearance" => space.mode = if space.mode == Mode::Light { Mode::Dark } else { Mode::Light },
                        "desktops" => {
                            space.desktops = if space.desktops >= 4 { 1 } else { space.desktops + 1 };
                            for window in space.windows.iter_mut() {
                                window.workspace = window.workspace.min(space.desktops - 1);
                            }
                            let count = space.desktops;
                            while space.desktop_names.len() < count {
                                space.desktop_names.push(format!("Desktop {}", space.desktop_names.len() + 1));
                            }
                        }
                        "layout" => space.tiling = !space.tiling,
                        "notify" => space.notify = space.notify.next(),
                        "power" => space.power = crate::power::Profile::ALL[(crate::power::Profile::ALL.iter().position(|p| *p == space.power).unwrap_or(0) + 1) % 4],
                        "startup" => space.startup = space.startup.next(),
                        _ => {}
                    }
                }
            }
            ey += 42.0;
        }

        let workflow = Rect::from_min_size(Pos2::new(editor_x, ey + 2.0), Vec2::new(editor_w, 56.0));
        card(&p, theme, workflow);
        p.text(Pos2::new(workflow.left() + 12.0, workflow.top() + 7.0), Align2::LEFT_TOP, "WORKFLOW", ty.regular(ty.caption), theme.colors.text_tertiary());
        let text_rect = Rect::from_min_size(Pos2::new(workflow.left() + 12.0, workflow.top() + 24.0), Vec2::new(workflow.width() - 100.0, 24.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
        if spaces.workflow_input.is_empty() {
            spaces.workflow_input = selected.workflow.clone();
        }
        let edit = child.add(
            egui::TextEdit::singleline(&mut spaces.workflow_input)
                .hint_text("What should Aether prepare in this Space?")
                .font(ty.regular(ty.caption))
                .frame(false)
                .desired_width(text_rect.width())
                .margin(Vec2::new(0.0, 2.0)),
        );
        if edit.has_focus() {
            widgets::focus_ring(&p, theme, workflow);
        }
        let save = Rect::from_min_size(Pos2::new(workflow.right() - 84.0, workflow.top() + 24.0), Vec2::new(72.0, 24.0));
        if small_button(ui, theme, ty, focus, save, "Save", ButtonKind::Secondary) {
            let text = spaces.workflow_input.clone();
            if let Some(space) = spaces.space_mut(&selected.id) {
                space.workflow = text;
            }
            spaces.notice = Some("Workflow saved for this Space.".into());
        }
        ey = workflow.bottom() + 12.0;

        p.text(Pos2::new(editor_x, ey), Align2::LEFT_TOP, "PINNED APPLICATIONS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let mut px = editor_x;
        for (index, id) in WindowId::all().iter().enumerate() {
            let on = selected.pinned.contains(id);
            let chip = Rect::from_min_size(Pos2::new(px, ey + 20.0), Vec2::new(100.0, 24.0));
            p.rect_filled(chip, theme.radii().component("switch"), if on { theme.colors.accent().gamma_multiply(0.22) } else { theme.colors.surface(2) });
            p.text(chip.center(), Align2::CENTER_CENTER, id.title(), ty.regular(ty.caption), if on { theme.colors.text_primary() } else { theme.colors.text_tertiary() });
            let response = ui.interact(chip, egui::Id::new(("space-pin", index)), Sense::click());
            let focused = focus.register(response.id, chip);
            if focused {
                widgets::focus_ring(&p, theme, chip);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                cmds.push(Cmd::SpacesPin(*id));
            }
            px += 106.0;
            if (index + 1) % 4 == 0 {
                px = editor_x;
            }
        }
        ey += 54.0;

        let apply = Rect::from_min_size(Pos2::new(editor_x, ey), Vec2::new(116.0, 26.0));
        if small_button(ui, theme, ty, focus, apply, "Apply now", ButtonKind::Primary) {
            cmds.push(Cmd::SpacesReapply);
        }
        if !selected.builtin {
            let remove = Rect::from_min_size(Pos2::new(editor_x + 124.0, ey), Vec2::new(100.0, 26.0));
            if small_button(ui, theme, ty, focus, remove, "Remove", ButtonKind::Ghost) {
                cmds.push(Cmd::SpacesDelete(selected.id.clone()));
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

fn layout(spaces: &mut Spaces, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 520.0, "spaces-layout", |ui, origin, area| {
        let p = ui.painter().clone();
        let active = spaces.active_space().clone();
        let mut y = origin.y;
        let bar = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 40.0));
        card(&p, theme, bar);
        p.text(Pos2::new(bar.left() + 12.0, bar.top() + 12.0), Align2::LEFT_TOP, format!("{} · {} desktops", active.name, active.desktops), ty.medium(ty.meta), theme.colors.text_primary());
        p.text(Pos2::new(bar.left() + 240.0, bar.top() + 12.0), Align2::LEFT_TOP, if active.tiling { "Tiled" } else { "Floating" }, ty.regular(ty.caption), theme.colors.text_secondary());
        let tiling = Rect::from_min_size(Pos2::new(bar.right() - 108.0, bar.top() + 8.0), Vec2::new(96.0, 24.0));
        if small_button(ui, theme, ty, focus, tiling, if active.tiling { "Float" } else { "Tile" }, ButtonKind::Secondary) {
            if let Some(space) = spaces.space_mut(&active.id) {
                space.tiling = !space.tiling;
            }
            cmds.push(Cmd::SpacesReapply);
        }
        y += 52.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "DRAG A WINDOW TO A DESKTOP", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(area.right(), y), Align2::RIGHT_TOP, "hidden windows keep running", ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        let gap = 10.0;
        let column_w = (area.width() - gap * (active.desktops.saturating_sub(1)) as f32) / active.desktops as f32;
        for desktop in 0..active.desktops {
            let column = Rect::from_min_size(Pos2::new(area.left() + desktop as f32 * (column_w + gap), y), Vec2::new(column_w, 300.0));
            card(&p, theme, column);
            p.text(Pos2::new(column.left() + 10.0, column.top() + 8.0), Align2::LEFT_TOP, active.desktop_name(desktop), ty.medium(ty.caption), theme.colors.text_primary());
            p.text(Pos2::new(column.right() - 10.0, column.top() + 8.0), Align2::RIGHT_TOP, format!("{}", active.windows.iter().filter(|window| window.open && window.workspace == desktop).count()), ty.regular(ty.caption), theme.colors.text_tertiary());
            let mut wy = column.top() + 26.0;
            for window in active.windows.iter().filter(|window| window.open && window.workspace == desktop) {
                let thumb = Rect::from_min_size(Pos2::new(column.left() + 8.0, wy), Vec2::new(column.width() - 16.0, 34.0));
                p.rect_filled(thumb, theme.radii().component("control"), theme.colors.surface(2));
                if spaces.drag == Some(window.id) {
                    p.rect_stroke(thumb, theme.radii().component("control"), Stroke::new(1.0, theme.colors.accent()));
                }
                p.text(Pos2::new(thumb.left() + 8.0, thumb.top() + 6.0), Align2::LEFT_TOP, window.id.title(), ty.medium(ty.caption), theme.colors.text_primary());
                if let Some(group) = &window.group {
                    p.text(Pos2::new(thumb.left() + 8.0, thumb.top() + 20.0), Align2::LEFT_TOP, group, ty.regular(ty.caption), theme.colors.text_tertiary());
                }
                let response = ui.interact(thumb, egui::Id::new(("space-window", window.id, desktop)), Sense::drag());
                if response.drag_started() {
                    spaces.drag_window(window.id);
                }
                if response.hovered() {
                    p.rect_stroke(thumb, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_strong()));
                }
                wy += 40.0;
            }
            let drop = ui.interact(column, egui::Id::new(("space-drop", desktop)), Sense::hover());
            if drop.hovered() {
                p.rect_stroke(column, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent().gamma_multiply(0.5)));
            }
            if ui.ctx().input(|i| i.pointer.primary_released()) && column.contains(ui.ctx().pointer_latest_pos().unwrap_or(Pos2::ZERO)) {
                if let Some(id) = spaces.drag {
                    cmds.push(Cmd::SpacesMove(id, desktop));
                }
            }
        }
        y += 312.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "APPLICATION PLACEMENT RULES", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        for window in active.windows.iter().filter(|window| window.open).take(6) {
            let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 28.0));
            p.text(Pos2::new(row.left() + 4.0, row.center().y), Align2::LEFT_CENTER, window.id.title(), ty.regular(ty.caption), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 130.0, row.center().y), Align2::LEFT_CENTER, format!("{} · {:.0}% width", active.desktop_name(window.workspace), window.frame.w * 100.0), ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(row.right() - 130.0, row.center().y), Align2::RIGHT_CENTER, "opens with the Space", ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 30.0;
        }
        y += 4.0;
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "WINDOW GROUPS", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        let mut groups: Vec<String> = active.windows.iter().filter_map(|window| window.group.clone()).collect();
        groups.dedup();
        if groups.is_empty() {
            p.text(Pos2::new(area.left() + 4.0, y), Align2::LEFT_TOP, "No groups yet. Set a group in the Space editor to keep related windows together.", ty.regular(ty.caption), theme.colors.text_tertiary());
        } else {
            let mut gx = area.left();
            for group in groups {
                let chip = Rect::from_min_size(Pos2::new(gx, y), Vec2::new(120.0, 24.0));
                p.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
                p.text(chip.center(), Align2::CENTER_CENTER, group, ty.regular(ty.caption), theme.colors.text_primary());
                gx += 128.0;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Focus
// ---------------------------------------------------------------------------

fn focus_section(spaces: &mut Spaces, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 820.0, "spaces-focus", |ui, origin, area| {
        let p = ui.painter().clone();
        let selected = spaces.selected_space().clone();
        let mut y = origin.y;

        let hero = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 90.0));
        card(&p, theme, hero);
        p.text(Pos2::new(hero.left() + 14.0, hero.top() + 10.0), Align2::LEFT_TOP, "FOCUS MODE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(hero.left() + 14.0, hero.top() + 30.0), Align2::LEFT_TOP, &selected.name, ty.semibold(theme.typ().heading), theme.colors.text_primary());
        p.text(Pos2::new(hero.left() + 14.0, hero.top() + 54.0), Align2::LEFT_TOP, selected.trigger_label(), ty.regular(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(hero.left() + 14.0, hero.top() + 70.0), Align2::LEFT_TOP, if spaces.silenced() { "Notifications held" } else { "Notifications allowed" }, ty.regular(ty.caption), theme.colors.text_tertiary());
        let now = Rect::from_min_size(Pos2::new(hero.right() - 118.0, hero.top() + 30.0), Vec2::new(104.0, 26.0));
        if small_button(ui, theme, ty, focus, now, if selected.id == spaces.active_space().id { "Reapply" } else { "Switch" }, ButtonKind::Primary) {
            if selected.id == spaces.active_space().id {
                cmds.push(Cmd::SpacesReapply);
            } else {
                cmds.push(Cmd::SpacesSwitch(selected.id.clone()));
            }
        }
        y += 102.0;

        let mut row = |label: &str, value: &str, action: &str, key: &str, y: &mut f32, ui: &mut Ui, focus: &mut Focus| {
            let rect = Rect::from_min_size(Pos2::new(area.left(), *y), Vec2::new(area.width(), 44.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 8.0), Align2::LEFT_TOP, label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 25.0), Align2::LEFT_TOP, value, ty.medium(ty.caption), theme.colors.text_primary());
            let button = Rect::from_min_size(Pos2::new(rect.right() - 92.0, rect.top() + 10.0), Vec2::new(80.0, 24.0));
            if small_button(ui, theme, ty, focus, button, action, ButtonKind::Secondary) {
                if let Some(space) = spaces.space_mut(&selected.id) {
                    match key {
                        "notify" => space.notify = space.notify.next(),
                        "dnd" => space.dnd = !space.dnd,
                        "power" => space.power = crate::power::Profile::ALL[(crate::power::Profile::ALL.iter().position(|p| *p == space.power).unwrap_or(0) + 1) % 4],
                        "startup" => space.startup = space.startup.next(),
                        "auto" => space.auto = !space.auto,
                        _ => {}
                    }
                }
            }
            *y += 48.0;
        };
        row("NOTIFICATION PREFERENCE", selected.notify.label(), "Next", "notify", &mut y, ui, focus);
        row("DO NOT DISTURB", if selected.dnd { "On" } else { "Off" }, "Toggle", "dnd", &mut y, ui, focus);
        row("POWER PROFILE", selected.power.label(), "Next", "power", &mut y, ui, focus);
        row("STARTUP BEHAVIOUR", selected.startup.label(), "Next", "startup", &mut y, ui, focus);
        row("AUTHORIZED TRIGGERS", if selected.auto { "Allowed to activate" } else { "Manual only" }, if selected.auto { "Disable" } else { "Allow" }, "auto", &mut y, ui, focus);

        p.text(Pos2::new(area.left(), y + 2.0), Align2::LEFT_TOP, "TRIGGERS", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 22.0;
        let mut ty_ = y;
        for trigger in selected.triggers.iter() {
            let rect = Rect::from_min_size(Pos2::new(area.left(), ty_), Vec2::new(area.width(), 34.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, trigger.label(), ty.regular(ty.caption), theme.colors.text_primary());
            p.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, trigger.summary(), ty.regular(ty.caption), theme.colors.text_tertiary());
            ty_ += 38.0;
        }
        let mut choices = [
            ("Add login trigger", Trigger::OnLogin),
            ("Add 09–17 window", Trigger::TimeWindow(9, 17)),
            ("Add low-battery trigger", Trigger::OnBatteryLow(20)),
        ];
        let mut cx = area.left();
        for (label, trigger) in choices.iter_mut() {
            let rect = Rect::from_min_size(Pos2::new(cx, ty_), Vec2::new(150.0, 24.0));
            if small_button(ui, theme, ty, focus, rect, label, ButtonKind::Ghost) {
                if let Some(space) = spaces.space_mut(&selected.id) {
                    if !space.triggers.contains(trigger) {
                        space.triggers.push(trigger.clone());
                    }
                    space.auto = true;
                }
                spaces.notice = Some("Trigger added and authorized. Aether asks before a scheduled switch.".into());
            }
            cx += 158.0;
        }
        y = ty_ + 36.0;

        let plan = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 74.0));
        card(&p, theme, plan);
        p.text(Pos2::new(plan.left() + 14.0, plan.top() + 10.0), Align2::LEFT_TOP, "AETHER WORKFLOW", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(plan.left() + 14.0, plan.top() + 28.0), Align2::LEFT_TOP, widgets::ellipsis(&p, if selected.workflow.is_empty() { "No workflow yet" } else { &selected.workflow }, ty.regular(ty.caption), plan.width() - 150.0), ty.regular(ty.caption), theme.colors.text_secondary());
        let prepare = Rect::from_min_size(Pos2::new(plan.right() - 118.0, plan.top() + 24.0), Vec2::new(104.0, 24.0));
        if small_button(ui, theme, ty, focus, prepare, "Prepare…", ButtonKind::Primary) {
            cmds.push(Cmd::SpacesPlan(format!("Prepare my {} Space", selected.name)));
        }
        y = plan.bottom() + 12.0;

        if let Some(report) = spaces.report.clone() {
            let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 26.0 + report.checks.len().min(8) as f32 * 16.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 8.0), Align2::LEFT_TOP, format!("VERIFIED · {}/{}", report.passed(), report.checks.len()), ty.medium(ty.caption), if report.ok() { theme.colors.success() } else { theme.colors.warning() });
            let mut cy = rect.top() + 28.0;
            for check in report.checks.iter().take(8) {
                p.circle_filled(Pos2::new(rect.left() + 18.0, cy + 4.0), 2.5, if check.ok { theme.colors.success() } else { theme.colors.warning() });
                p.text(Pos2::new(rect.left() + 28.0, cy), Align2::LEFT_TOP, widgets::ellipsis(&p, &check.label, ty.regular(ty.caption), rect.width() - 40.0), ty.regular(ty.caption), theme.colors.text_secondary());
                cy += 16.0;
            }
        }
    });
}

fn next_wallpaper(wallpaper: crate::prefs::Wallpaper) -> crate::prefs::Wallpaper {
    use crate::prefs::Wallpaper;
    match wallpaper {
        Wallpaper::Flow => Wallpaper::Dusk,
        Wallpaper::Dusk => Wallpaper::Meadow,
        Wallpaper::Meadow => Wallpaper::Flow,
    }
}

fn card(painter: &egui::Painter, theme: &Theme, rect: Rect) {
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
}

fn small_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, kind: ButtonKind) -> bool {
    let response = widgets::put(ui, rect, |ui| widgets::button(ui, theme, ty, focus, label, kind));
    let focused = focus.ring == Some(response.rect);
    widgets::activated(ui.ctx(), &response, focused)
}

fn scrolled(ui: &mut Ui, rect: Rect, total: f32, id: &str, add: impl FnOnce(&mut Ui, Pos2, Rect)) {
    let mut area_ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(&mut area_ui, |ui| {
            let (area, _) = ui.allocate_exact_size(Vec2::new(rect.width() - 12.0, total.max(rect.height())), Sense::hover());
            add(ui, area.min, area);
        });
}
