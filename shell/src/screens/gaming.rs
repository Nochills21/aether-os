//! Aether Gaming: the optional native gaming window.
//!
//! The window draws [`crate::gaming::Gaming`]. Launching, installing, changing a
//! display mode and opening an input device all pass through the approval card.
//! Settings that are reversible (overlay fields, mappings, compatibility
//! reports) are saved under the user's config directory and never in a game
//! folder. Frame graphs come from a MangoHud CSV; input latency is labelled as
//! unmeasured instead of being estimated.

use crate::fonts::Type;
use crate::gaming::{
    button_name, Compatibility, Controller, Game, Gaming, Metrics, Overlay, PackageSource, PowerProfile,
    Section, Tool, MAPPING_ROLES,
};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));

    let sidebar_w = 196.0;
    let sidebar = Rect::from_min_size(body.min, Vec2::new(sidebar_w, body.height()));
    painter.rect_filled(sidebar, 0.0, theme.colors.surface(1));
    painter.line_segment(
        [Pos2::new(sidebar.right(), sidebar.top()), Pos2::new(sidebar.right(), sidebar.bottom())],
        Stroke::new(1.0_f32, theme.colors.border_subtle()),
    );

    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 24.0),
        Align2::LEFT_TOP,
        "Aether",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 44.0),
        Align2::LEFT_TOP,
        "Gaming",
        ty.semibold(theme.typ().heading),
        theme.colors.text_secondary(),
    );
    let status = if !state.loaded {
        "reading this machine".to_string()
    } else if state.games.is_empty() {
        "optional · no games found".to_string()
    } else {
        format!(
            "{} game{} · {}",
            state.games.len(),
            if state.games.len() == 1 { "" } else { "s" },
            state.support.proton_label()
        )
    };
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 68.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &status, ty.regular(ty.caption), sidebar.width() - 30.0),
        ty.regular(ty.caption),
        if state.session_active() { theme.colors.accent() } else { theme.colors.success() },
    );

    painter.text(Pos2::new(sidebar.left() + 18.0, sidebar.top() + 100.0), Align2::LEFT_TOP, "PLAY", ty.medium(ty.caption), theme.colors.text_tertiary());
    let active = state.section;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, sidebar.top() + 122.0 + index as f32 * 32.0), Vec2::new(sidebar.width() - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("gaming-nav", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let selected = *section == active;
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
            painter.rect_filled(Rect::from_min_size(Pos2::new(row.left() + 2.0, row.top() + 5.0), Vec2::new(2.5, 20.0)), theme.radii().xs, theme.colors.accent());
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        painter.text(
            Pos2::new(row.left() + 16.0, row.center().y),
            Align2::LEFT_CENTER,
            section.label(),
            ty.regular(ty.body),
            if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        if widgets::activated(ui.ctx(), &response, focused) {
            state.section = *section;
        }
    }

    let foot = Rect::from_min_size(Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 132.0), Vec2::new(sidebar.width() - 24.0, 120.0));
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(2));
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 10.0), Align2::LEFT_TOP, "LIGHT BY DEFAULT", ty.medium(ty.caption), theme.colors.text_tertiary());
    for (index, line) in [
        "No launcher starts at login.",
        "No overclock is applied.",
        "No app is ever closed.",
        "Steam keeps its own Proton config.",
        "Security is never weakened.",
    ]
    .iter()
    .enumerate()
    {
        painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 32.0 + index as f32 * 15.0), Align2::LEFT_TOP, *line, ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 14.0));
    let mut top = content.top();
    let heading = painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    // The introduction starts under the heading at any text size.
    top = (top + 26.0).max(heading.bottom() + 4.0);
    painter.text(
        Pos2::new(content.left(), top),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, active.intro(), ty.regular(ty.body), content.width() - 110.0),
        ty.regular(ty.body),
        theme.colors.text_secondary(),
    );
    top += 28.0;

    let refresh = Rect::from_min_size(Pos2::new(content.right() - 96.0, content.top() - 4.0), Vec2::new(96.0, 28.0));
    if small_button(ui, theme, ty, focus, refresh, if state.loading { "Reading…" } else { "Rescan" }, ButtonKind::Secondary) && !state.loading {
        state.refresh();
    }

    if let Some(notice) = state.notice.clone() {
        let banner = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 30.0));
        painter.rect_filled(banner, theme.radii().component("control"), theme.colors.surface(2));
        painter.text(
            Pos2::new(banner.left() + 10.0, banner.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &notice, ty.regular(ty.meta), banner.width() - 42.0),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let close = Rect::from_min_size(Pos2::new(banner.right() - 28.0, banner.center().y - 9.0), Vec2::new(20.0, 18.0));
        painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
        if click(ui, theme, focus, close, "gaming-notice") {
            state.notice = None;
        }
        top += 38.0;
    }

    if state.pending.is_some() {
        top = approval_card(state, theme, ty, ui, &painter, content, top, focus) + 10.0;
    }

    let area = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    match active {
        Section::Overview => overview(state, theme, ty, ui, area, focus),
        Section::Library => library(state, theme, ty, ui, area, focus),
        Section::Performance => performance(state, theme, ty, ui, area, focus),
        Section::Controllers => controllers(state, theme, ty, ui, area, focus),
        Section::Runtimes => runtimes(state, theme, ty, ui, area, focus),
        Section::Compatibility => compatibility(state, theme, ty, ui, area, focus),
    }
}

fn approval_card(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, content: Rect, top: f32, focus: &mut Focus) -> f32 {
    let Some(pending) = state.pending.clone() else { return top };
    let rect = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 132.0));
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
    let command = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 80.0), Vec2::new(rect.width() - 210.0, 24.0));
    painter.rect_filled(command, theme.radii().component("control"), theme.colors.surface(1));
    painter.text(
        Pos2::new(command.left() + 8.0, command.center().y),
        Align2::LEFT_CENTER,
        widgets::ellipsis(painter, &pending.detail, ty.mono(ty.caption), command.width() - 14.0),
        ty.mono(ty.caption),
        theme.colors.text_secondary(),
    );
    let apply = Rect::from_min_size(Pos2::new(rect.right() - 188.0, rect.bottom() - 32.0), Vec2::new(90.0, 26.0));
    if small_button(ui, theme, ty, focus, apply, "Approve", ButtonKind::Primary) {
        state.approve();
    }
    let cancel = Rect::from_min_size(Pos2::new(rect.right() - 90.0, rect.bottom() - 32.0), Vec2::new(76.0, 26.0));
    if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Ghost) {
        state.cancel_pending();
    }
    rect.bottom()
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 650.0, "gaming-overview", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let hero = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 108.0));
        card(&p, theme, hero);
        p.text(Pos2::new(hero.left() + 16.0, hero.top() + 14.0), Align2::LEFT_TOP, "Play what this machine can actually run", ty.medium(theme.typ().body), theme.colors.text_primary());
        for (index, line) in [
            "Opening this window reads your installed Steam games, Proton builds and controllers. Nothing starts at login.",
            "Steam keeps Proton and prefixes; Aether shows them and offers tested launch profiles. Anti-cheat and DRM limits stay visible.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(hero.left() + 16.0, hero.top() + 40.0 + index as f32 * 17.0), Align2::LEFT_TOP, widgets::ellipsis(&p, line, ty.regular(ty.caption), hero.width() - 32.0), ty.regular(ty.caption), theme.colors.text_secondary());
        }
        let games = Rect::from_min_size(Pos2::new(hero.left() + 16.0, hero.bottom() - 30.0), Vec2::new(108.0, 24.0));
        if small_button(ui, theme, ty, focus, games, "Game library", ButtonKind::Primary) {
            state.section = Section::Library;
        }
        let performance = Rect::from_min_size(Pos2::new(hero.left() + 132.0, hero.bottom() - 30.0), Vec2::new(112.0, 24.0));
        if small_button(ui, theme, ty, focus, performance, "Performance", ButtonKind::Secondary) {
            state.section = Section::Performance;
        }
        y += 120.0;

        if let Some(session) = state.session.as_ref() {
            let active = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 66.0));
            p.rect_filled(active, theme.radii().component("card"), theme.colors.accent().gamma_multiply(0.12));
            p.rect_stroke(active, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.accent().gamma_multiply(0.45)));
            p.text(Pos2::new(active.left() + 14.0, active.top() + 11.0), Align2::LEFT_TOP, "GAMING SESSION ACTIVE", ty.medium(ty.caption), theme.colors.accent());
            p.text(Pos2::new(active.left() + 14.0, active.top() + 30.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &session.game, ty.medium(ty.meta), active.width() - 260.0), ty.medium(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(active.left() + 14.0, active.top() + 48.0), Align2::LEFT_TOP, format!("{} elapsed · power restored to {} when it ends", clock(session.started.elapsed().as_secs()), if session.previous_power.is_empty() { "the previous profile" } else { &session.previous_power }), ty.regular(ty.caption), theme.colors.text_secondary());
            let end = Rect::from_min_size(Pos2::new(active.right() - 144.0, active.center().y - 12.0), Vec2::new(130.0, 24.0));
            if small_button(ui, theme, ty, focus, end, "End session", ButtonKind::Secondary) {
                state.end_session(true);
            }
            y += 78.0;
        }

        let gap = 10.0;
        let stat_w = (area.width() - gap * 2.0) / 3.0;
        let installed_runtimes = state.tools.iter().filter(|tool| tool.installed).count();
        let stats = [
            ("INSTALLED GAMES", format!("{}", state.games.len()), if state.games.is_empty() { "none found in Steam libraries".into() } else { format!("{} GB across {} libraries", total_gb(state), state.support.libraries.len()) }),
            ("RUNTIMES", format!("{}/{}", installed_runtimes, state.tools.len()), state.support.proton_label()),
            ("GAMING MODE", if state.gaming_mode { "On".into() } else { "Off".into() }, if state.support.power_profiles { format!("power profile: {}", state.current_power_label()) } else { "power profiles not reported".into() }),
        ];
        for (index, (label, value, note)) in stats.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (stat_w + gap), y), Vec2::new(stat_w, 66.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 9.0), Align2::LEFT_TOP, *label, ty.medium(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 27.0), Align2::LEFT_TOP, widgets::ellipsis(&p, value, ty.semibold(theme.typ().body), rect.width() - 24.0), ty.semibold(theme.typ().body), theme.colors.text_primary());
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 47.0), Align2::LEFT_TOP, widgets::ellipsis(&p, note, ty.regular(ty.caption), rect.width() - 24.0), ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 78.0;

        let runtimes_rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 100.0));
        card(&p, theme, runtimes_rect);
        p.text(Pos2::new(runtimes_rect.left() + 14.0, runtimes_rect.top() + 9.0), Align2::LEFT_TOP, "PLATFORM READINESS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(runtimes_rect.right() - 14.0, runtimes_rect.top() + 9.0), Align2::RIGHT_TOP, state.support.source.label(), ty.regular(ty.caption), theme.colors.text_tertiary());
        let labels: Vec<(String, bool)> = [
            ("Steam", state.tools.iter().any(|tool| tool.tool == Tool::Steam && tool.installed)),
            ("Proton", state.tools.iter().any(|tool| tool.tool == Tool::Proton && tool.installed)),
            ("GE-Proton", state.tools.iter().any(|tool| tool.tool == Tool::GeProton && tool.installed)),
            ("GameMode", state.support.gamemode),
            ("MangoHud", state.support.mangohud),
            ("UMU", state.support.umu),
            ("Wine", state.support.wine),
        ]
        .iter()
        .map(|(name, installed)| (format!("{} · {}", name, if *installed { "ready" } else { "missing" }), *installed))
        .collect();
        let mut x = runtimes_rect.left() + 14.0;
        let mut row = runtimes_rect.top() + 32.0;
        for (label, installed) in &labels {
            let width = (label.chars().count() as f32 * 6.2 + 20.0).min(150.0);
            if x + width > runtimes_rect.right() - 14.0 {
                x = runtimes_rect.left() + 14.0;
                row += 26.0;
            }
            chip(&p, theme, ty, Rect::from_min_size(Pos2::new(x, row), Vec2::new(width, 20.0)), &widgets::ellipsis(&p, label, ty.regular(ty.caption), width - 10.0), *installed);
            x += width + 6.0;
        }
        y += 112.0;

        let recent_h = 48.0 + state.games.len().min(3) as f32 * 36.0;
        let recent = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), recent_h.max(74.0)));
        card(&p, theme, recent);
        p.text(Pos2::new(recent.left() + 14.0, recent.top() + 9.0), Align2::LEFT_TOP, "RECENT GAMES", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(recent.right() - 14.0, recent.top() + 9.0), Align2::RIGHT_TOP, "click to select", ty.regular(ty.caption), theme.colors.text_tertiary());
        let games: Vec<Game> = state.games.iter().take(3).cloned().collect();
        for (index, game) in games.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(recent.left() + 8.0, recent.top() + 30.0 + index as f32 * 36.0), Vec2::new(recent.width() - 16.0, 32.0));
            if click(ui, theme, focus, row, &format!("gaming-overview-game-{index}")) {
                state.select(index);
                state.section = Section::Library;
            }
            p.text(Pos2::new(row.left() + 8.0, row.top() + 4.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &game.name, ty.medium(ty.meta), row.width() - 250.0), ty.medium(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 8.0, row.top() + 19.0), Align2::LEFT_TOP, format!("{} · {}", game.size_label(), game.last_played_label()), ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(row.right() - 8.0, row.center().y), Align2::RIGHT_CENTER, game.compat.label(), ty.regular(ty.caption), compat_color(theme, game.compat));
        }
        if games.is_empty() {
            p.text(Pos2::new(recent.left() + 14.0, recent.top() + 36.0), Align2::LEFT_TOP, "No installed Steam game was found. Aether reads libraryfolders.vdf and appmanifest files; it does not scan your whole disk.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
    });
}

// ---------------------------------------------------------------------------
// Library
// ---------------------------------------------------------------------------

fn library(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    if state.games.is_empty() {
        scrolled(ui, area, 260.0, "gaming-library-empty", |ui, area| {
            let p = ui.painter().clone();
            let rect = Rect::from_min_size(area.min, Vec2::new(area.width(), 220.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 16.0, rect.top() + 14.0), Align2::LEFT_TOP, "No Steam library found", ty.medium(theme.typ().body), theme.colors.text_primary());
            for (index, line) in [
                "Aether reads ~/.local/share/Steam, the Flatpak Steam data directory and every library in libraryfolders.vdf.",
                "Install Steam and a game, sign in once, then Rescan. Aether does not create a fake library or download games.",
                "Games outside Steam need their own launcher; Aether currently launches installed Steam apps only.",
            ]
            .iter()
            .enumerate()
            {
                p.text(Pos2::new(rect.left() + 16.0, rect.top() + 44.0 + index as f32 * 22.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
            }
            p.text(Pos2::new(rect.left() + 16.0, rect.top() + 132.0), Align2::LEFT_TOP, "Proton is managed by Steam; Aether does not replace or repackage it.", ty.regular(ty.caption), theme.colors.text_tertiary());
            let scan = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.bottom() - 40.0), Vec2::new(100.0, 26.0));
            if small_button(ui, theme, ty, focus, scan, "Rescan", ButtonKind::Primary) {
                state.refresh();
            }
        });
        return;
    }

    let names: Vec<String> = state.games.iter().map(|game| game.name.clone()).collect();
    scrolled(ui, area, 560.0, "gaming-library", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "INSTALLED STEAM GAMES", ty.medium(ty.caption), theme.colors.text_tertiary());
        let mut x = area.left();
        for (index, name) in names.iter().take(6).enumerate() {
            let width = (name.chars().count() as f32 * 6.4 + 24.0).clamp(80.0, 190.0);
            if x + width > area.right() {
                break;
            }
            let rect = Rect::from_min_size(Pos2::new(x, y + 18.0), Vec2::new(width, 24.0));
            if chip_button(ui, theme, ty, focus, rect, &format!("gaming-pick-{index}"), &widgets::ellipsis(&p, name, ty.regular(ty.caption), width - 10.0), state.selected == Some(index)) {
                state.select(index);
            }
            x += width + 6.0;
        }
        y += 54.0;

        let Some(index) = state.selected else { return };
        let Some(game) = state.games.get(index).cloned() else { return };

        let head = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 142.0));
        card(&p, theme, head);
        p.text(Pos2::new(head.left() + 14.0, head.top() + 12.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &game.name, ty.semibold(theme.typ().body), head.width() - 170.0), ty.semibold(theme.typ().body), theme.colors.text_primary());
        chip(&p, theme, ty, Rect::from_min_size(Pos2::new(head.right() - 132.0, head.top() + 11.0), Vec2::new(118.0, 20.0)), game.compat.label(), game.compat != Compatibility::NoLaunch);
        p.text(Pos2::new(head.left() + 14.0, head.top() + 34.0), Align2::LEFT_TOP, format!("App {} · {} · {} · {}", game.appid, game.size_label(), game.last_played_label(), if game.prefix_exists { "isolated prefix present" } else { "no prefix yet" }), ty.regular(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(head.left() + 14.0, head.top() + 54.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &game.folder().display().to_string(), ty.regular(ty.caption), head.width() - 28.0), ty.regular(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(head.left() + 14.0, head.top() + 72.0), Align2::LEFT_TOP, format!("Compatibility profile: {} · {}", game.proton, game.compatibility_note()), ty.regular(ty.caption), compat_color(theme, game.compat));
        let launch = Rect::from_min_size(Pos2::new(head.left() + 14.0, head.bottom() - 34.0), Vec2::new(96.0, 26.0));
        if small_button(ui, theme, ty, focus, launch, "Launch", ButtonKind::Primary) {
            state.request_launch();
        }
        let details = Rect::from_min_size(Pos2::new(head.left() + 118.0, head.bottom() - 34.0), Vec2::new(124.0, 26.0));
        if small_button(ui, theme, ty, focus, details, "Compatibility", ButtonKind::Secondary) {
            state.section = Section::Compatibility;
        }
        y += 154.0;

        let profile = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 156.0));
        card(&p, theme, profile);
        p.text(Pos2::new(profile.left() + 14.0, profile.top() + 9.0), Align2::LEFT_TOP, "GAME PROFILE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(profile.right() - 14.0, profile.top() + 9.0), Align2::RIGHT_TOP, "saved outside the game folder", ty.regular(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(profile.left() + 14.0, profile.top() + 34.0), Align2::LEFT_TOP, "GameMode/MangoHud apply at launch. The Proton preference stays in Steam and is never rewritten.", ty.regular(ty.meta), theme.colors.text_secondary());
        let gm = Rect::from_min_size(Pos2::new(profile.left() + 14.0, profile.top() + 64.0), Vec2::new(128.0, 24.0));
        if chip_button(ui, theme, ty, focus, gm, "gaming-game-gm", if game.gamemode { "GameMode on" } else { "GameMode off" }, game.gamemode) {
            state.toggle_game_boolean("gamemode");
        }
        let overlay = Rect::from_min_size(Pos2::new(profile.left() + 150.0, profile.top() + 64.0), Vec2::new(118.0, 24.0));
        if chip_button(ui, theme, ty, focus, overlay, "gaming-game-overlay", if game.overlay { "Overlay on" } else { "Overlay off" }, game.overlay) {
            state.toggle_game_boolean("overlay");
        }
        let proton = Rect::from_min_size(Pos2::new(profile.left() + 276.0, profile.top() + 64.0), Vec2::new(146.0, 24.0));
        if chip_button(ui, theme, ty, focus, proton, "gaming-game-proton", &format!("Profile: {}", game.proton), game.proton != "Steam default") {
            state.toggle_game_boolean("proton");
        }
        p.text(Pos2::new(profile.left() + 14.0, profile.top() + 100.0), Align2::LEFT_TOP, "REPORTED COMPATIBILITY", ty.medium(ty.caption), theme.colors.text_tertiary());
        let mut x = profile.left() + 14.0;
        for compat in Compatibility::ALL {
            let width = compat.label().chars().count() as f32 * 6.3 + 20.0;
            let rect = Rect::from_min_size(Pos2::new(x, profile.top() + 118.0), Vec2::new(width, 22.0));
            if chip_button(ui, theme, ty, focus, rect, &format!("gaming-compat-{}", compat.key()), compat.label(), game.compat == compat) {
                state.set_compat(compat);
            }
            x += width + 6.0;
        }
        y += 168.0;

        let prefix = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 84.0));
        card(&p, theme, prefix);
        p.text(Pos2::new(prefix.left() + 14.0, prefix.top() + 9.0), Align2::LEFT_TOP, "PREFIX AND STORAGE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(prefix.left() + 14.0, prefix.top() + 30.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &game.prefix.display().to_string(), ty.mono(ty.caption), prefix.width() - 28.0), ty.mono(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(prefix.left() + 14.0, prefix.top() + 50.0), Align2::LEFT_TOP, "Steam isolates each app's registry and files here. It is not a sandbox: games run as your user.", ty.regular(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(prefix.left() + 14.0, prefix.top() + 66.0), Align2::LEFT_TOP, if game.prefix_exists { "Prefix present. Back it up before changing Proton versions." } else { "No prefix yet: Steam creates it on first launch." }, ty.regular(ty.caption), theme.colors.text_tertiary());
    });
}

// ---------------------------------------------------------------------------
// Performance
// ---------------------------------------------------------------------------

fn performance(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 820.0, "gaming-performance", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let session = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 118.0));
        card(&p, theme, session);
        p.text(Pos2::new(session.left() + 14.0, session.top() + 9.0), Align2::LEFT_TOP, "GAME PERFORMANCE PROFILE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(session.right() - 14.0, session.top() + 9.0), Align2::RIGHT_TOP, format!("current power: {}", state.current_power_label()), ty.regular(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(session.left() + 14.0, session.top() + 32.0), Align2::LEFT_TOP, "Applies the selected power profile, GameMode and overlay with the game; restores power afterwards. It never closes an app.", ty.regular(ty.caption), theme.colors.text_secondary());
        let mode = Rect::from_min_size(Pos2::new(session.left() + 14.0, session.top() + 58.0), Vec2::new(136.0, 24.0));
        if chip_button(ui, theme, ty, focus, mode, "gaming-mode-switch", if state.gaming_mode { "Gaming Mode on" } else { "Gaming Mode off" }, state.gaming_mode) {
            state.set_gaming_mode(!state.gaming_mode);
        }
        let mut x = session.left() + 160.0;
        for power in PowerProfile::ALL {
            let width = 78.0;
            let rect = Rect::from_min_size(Pos2::new(x, session.top() + 58.0), Vec2::new(width, 24.0));
            if chip_button(ui, theme, ty, focus, rect, &format!("gaming-power-{}", power.key()), power.label(), state.power == power) {
                state.set_power(power);
            }
            x += width + 6.0;
        }
        if !state.support.power_profiles {
            p.text(Pos2::new(session.left() + 14.0, session.top() + 92.0), Align2::LEFT_TOP, "power-profiles-daemon is not reporting a profile; Gaming Mode keeps the current one.", ty.regular(ty.caption), theme.colors.warning());
        } else if !state.support.gamemode {
            p.text(Pos2::new(session.left() + 14.0, session.top() + 92.0), Align2::LEFT_TOP, "GameMode is not installed; CPU scheduling hints are unavailable until you install it from Runtimes.", ty.regular(ty.caption), theme.colors.warning());
        } else {
            p.text(Pos2::new(session.left() + 14.0, session.top() + 92.0), Align2::LEFT_TOP, "No clock, voltage or fan limit is changed. GPU/CPU overclocking is out of scope.", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 130.0;

        let overlay = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 132.0));
        card(&p, theme, overlay);
        p.text(Pos2::new(overlay.left() + 14.0, overlay.top() + 9.0), Align2::LEFT_TOP, "OVERLAY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(overlay.right() - 14.0, overlay.top() + 9.0), Align2::RIGHT_TOP, "MangoHud · Shift_R+F12 toggles in game", ty.regular(ty.caption), theme.colors.text_tertiary());
        let enabled = Rect::from_min_size(Pos2::new(overlay.left() + 14.0, overlay.top() + 32.0), Vec2::new(112.0, 24.0));
        if chip_button(ui, theme, ty, focus, enabled, "gaming-overlay", if state.overlay.enabled { "Overlay enabled" } else { "Overlay disabled" }, state.overlay.enabled) {
            state.toggle_overlay();
        }
        let fields: [(&str, bool, &str); 5] = [
            ("fps", state.overlay.fps, "FPS"),
            ("frametime", state.overlay.frametime, "Frame time"),
            ("cpu", state.overlay.cpu, "CPU load"),
            ("gpu", state.overlay.gpu, "GPU load"),
            ("graph", state.overlay.graph, "Graph"),
        ];
        let mut x = overlay.left() + 14.0;
        for (key, enabled, label) in fields {
            let width = label.chars().count() as f32 * 6.4 + 22.0;
            let rect = Rect::from_min_size(Pos2::new(x, overlay.top() + 64.0), Vec2::new(width, 22.0));
            if chip_button(ui, theme, ty, focus, rect, &format!("gaming-overlay-{key}"), label, enabled) {
                state.toggle_overlay_field(key);
            }
            x += width + 6.0;
        }
        p.text(Pos2::new(overlay.left() + 14.0, overlay.top() + 98.0), Align2::LEFT_TOP, "FRAME LIMIT", ty.medium(ty.caption), theme.colors.text_tertiary());
        let limits: [Option<u32>; 5] = [None, Some(60), Some(90), Some(120), Some(144)];
        let mut x = overlay.left() + 92.0;
        for limit in limits {
            let label = limit.map(|value| format!("{value}")).unwrap_or_else(|| "Unlimited".into());
            let width = label.chars().count() as f32 * 6.2 + 18.0;
            let rect = Rect::from_min_size(Pos2::new(x, overlay.top() + 96.0), Vec2::new(width, 22.0));
            if chip_button(ui, theme, ty, focus, rect, &format!("gaming-limit-{label}"), &label, state.fps_limit == limit) {
                state.set_fps_limit(limit);
            }
            x += width + 6.0;
        }
        y += 144.0;

        let display = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 96.0));
        card(&p, theme, display);
        p.text(Pos2::new(display.left() + 14.0, display.top() + 9.0), Align2::LEFT_TOP, "REFRESH RATE", ty.medium(ty.caption), theme.colors.text_tertiary());
        if let Some(output) = state.outputs.first().cloned() {
            let current = output.current.as_ref().map(|mode| mode.label()).unwrap_or_else(|| "not reported".into());
            p.text(Pos2::new(display.left() + 14.0, display.top() + 30.0), Align2::LEFT_TOP, format!("{} · current {}", output.name, current), ty.regular(ty.meta), theme.colors.text_secondary());
            let mut x = display.left() + 14.0;
            for (index, mode) in output.modes.iter().enumerate().take(5) {
                let width = 132.0;
                if x + width > display.right() - 14.0 {
                    break;
                }
                let label = if mode.refresh > 0.0 { format!("{}×{} · {:.0} Hz", mode.width, mode.height, mode.refresh) } else { format!("{}×{}", mode.width, mode.height) };
                let rect = Rect::from_min_size(Pos2::new(x, display.top() + 54.0), Vec2::new(width, 24.0));
                if chip_button(ui, theme, ty, focus, rect, &format!("gaming-mode-{index}"), &label, mode.current) {
                    state.request_refresh(0, index);
                }
                x += width + 6.0;
            }
        } else {
            p.text(Pos2::new(display.left() + 14.0, display.top() + 34.0), Align2::LEFT_TOP, "The compositor did not report modes through wlr-randr. Aether will not guess a frequency or force a GPU mode.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        y += 108.0;

        metrics_card(state, theme, ty, ui, &p, Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 268.0)), focus);
    });
}

fn metrics_card(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, p: &egui::Painter, rect: Rect, _focus: &mut Focus) {
    card(p, theme, rect);
    p.text(Pos2::new(rect.left() + 14.0, rect.top() + 9.0), Align2::LEFT_TOP, "MEASURED FRAME TIMES", ty.medium(ty.caption), theme.colors.text_tertiary());
    p.text(Pos2::new(rect.right() - 14.0, rect.top() + 9.0), Align2::RIGHT_TOP, "from the latest MangoHud CSV", ty.regular(ty.caption), theme.colors.text_tertiary());
    let Some(metrics) = state.metrics.clone() else {
        p.text(Pos2::new(rect.left() + 14.0, rect.top() + 38.0), Align2::LEFT_TOP, "No frame log yet.", ty.medium(ty.meta), theme.colors.text_primary());
        for (index, line) in [
            "Launch a game with the overlay enabled; MangoHud writes a CSV under ~/.local/share/aether/gaming/logs.",
            "Then Rescan. Aether computes frame times from that file and never invents numbers for this machine.",
            "Input latency is not reported: MangoHud does not measure end-to-end latency, so the field stays 'not measured'.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 62.0 + index as f32 * 20.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        let path = state.metrics_dir().display().to_string();
        p.text(Pos2::new(rect.left() + 14.0, rect.bottom() - 28.0), Align2::LEFT_TOP, widgets::ellipsis(p, &path, ty.mono(ty.caption), rect.width() - 28.0), ty.mono(ty.caption), theme.colors.text_tertiary());
        return;
    };
    stat_row(p, theme, ty, rect, 34.0, &[
        ("AVERAGE", format!("{:.1} fps", metrics.average_fps), theme.colors.text_primary()),
        ("1% LOW", format!("{:.1} fps", metrics.one_percent_low), theme.colors.warning()),
        ("0.1% LOW", format!("{:.1} fps", metrics.point_one_percent_low), theme.colors.warning()),
        ("P99 FRAME", format!("{:.2} ms", metrics.p99_ms), theme.colors.text_secondary()),
        ("STUTTER", format!("{:.1}%", metrics.stutter_percent), theme.colors.text_secondary()),
    ]);
    let graph = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 86.0), Vec2::new(rect.width() - 28.0, 116.0));
    p.rect_filled(graph, theme.radii().component("control"), theme.colors.surface(0));
    p.rect_stroke(graph, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
    if metrics.samples.len() > 1 {
        let max = metrics.samples.iter().copied().fold(1.0_f32, f32::max).max(1.0);
        let min = metrics.samples.iter().copied().fold(max, f32::min).min(max);
        let span = (max - min).max(0.5);
        let points: Vec<Pos2> = metrics.samples.iter().enumerate().map(|(index, frame)| {
            let x = graph.left() + 6.0 + (index as f32 / (metrics.samples.len() - 1) as f32) * (graph.width() - 12.0);
            let y = graph.bottom() - 8.0 - ((*frame - min) / span) * (graph.height() - 18.0);
            Pos2::new(x, y)
        }).collect();
        p.add(egui::Shape::line(points, Stroke::new(1.5_f32, theme.colors.accent())));
        p.text(Pos2::new(graph.left() + 8.0, graph.top() + 6.0), Align2::LEFT_TOP, format!("{:.1} ms", min), ty.regular(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(graph.left() + 8.0, graph.bottom() - 18.0), Align2::RIGHT_BOTTOM, format!("{:.1} ms", max), ty.regular(ty.caption), theme.colors.text_tertiary());
    }
    let cpu = metrics.cpu_load.map(|value| format!("{value:.0}%")).unwrap_or_else(|| "not logged".into());
    let gpu = metrics.gpu_load.map(|value| format!("{value:.0}%")).unwrap_or_else(|| "not logged".into());
    p.text(Pos2::new(rect.left() + 14.0, rect.top() + 210.0), Align2::LEFT_TOP, format!("CPU {cpu} · GPU {gpu} · {:.0} s captured · latency not measured", metrics.duration_seconds), ty.regular(ty.caption), theme.colors.text_secondary());
    p.text(Pos2::new(rect.left() + 14.0, rect.top() + 228.0), Align2::LEFT_TOP, widgets::ellipsis(p, &metrics.source, ty.regular(ty.caption), rect.width() - 28.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    let _ = ui;
}

fn stat_row(p: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, top: f32, stats: &[(&str, String, egui::Color32)]) {
    let width = rect.width() / stats.len() as f32;
    for (index, (label, value, color)) in stats.iter().enumerate() {
        let x = rect.left() + index as f32 * width;
        p.text(Pos2::new(x + 14.0, rect.top() + top), Align2::LEFT_TOP, *label, ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(x + 14.0, rect.top() + top + 17.0), Align2::LEFT_TOP, value, ty.semibold(ty.body), *color);
    }
}

// ---------------------------------------------------------------------------
// Controllers
// ---------------------------------------------------------------------------

fn controllers(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 620.0, "gaming-controllers", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        if state.controllers.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 144.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 12.0), Align2::LEFT_TOP, "No controller detected", ty.medium(theme.typ().body), theme.colors.text_primary());
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 40.0), Align2::LEFT_TOP, "Aether reads /proc/bus/input/devices and lists gamepads with an evdev or joystick handler.", ty.regular(ty.meta), theme.colors.text_secondary());
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 62.0), Align2::LEFT_TOP, "Connect a controller by USB or Bluetooth, then Rescan. Steam Input remains the supported remapping layer.", ty.regular(ty.meta), theme.colors.text_secondary());
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 104.0), Align2::LEFT_TOP, if state.support.evtest { "evtest is available for button testing." } else { "evtest is not installed; button testing needs it." }, ty.regular(ty.caption), if state.support.evtest { theme.colors.success() } else { theme.colors.warning() });
            return;
        }

        let list: Vec<Controller> = state.controllers.clone();
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "DETECTED CONTROLLERS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let mut x = area.left();
        for (index, controller) in list.iter().enumerate() {
            let width = (controller.name.chars().count() as f32 * 6.2 + 28.0).clamp(120.0, 260.0);
            if x + width > area.right() {
                x = area.left();
                y += 30.0;
            }
            let rect = Rect::from_min_size(Pos2::new(x, y + 18.0), Vec2::new(width, 26.0));
            let label = format!("{} · {}", short_name(&controller.name), controller.js.as_deref().unwrap_or("evdev"));
            if chip_button(ui, theme, ty, focus, rect, &format!("gaming-controller-{index}"), &widgets::ellipsis(&p, &label, ty.regular(ty.caption), width - 10.0), state.testing == Some(index)) {
                state.request_test(index);
            }
            x += width + 6.0;
        }
        y += 58.0;

        let device = &list[state.testing.unwrap_or(0).min(list.len() - 1)];
        let test = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 118.0));
        card(&p, theme, test);
        p.text(Pos2::new(test.left() + 14.0, test.top() + 9.0), Align2::LEFT_TOP, "BUTTON TEST", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(test.left() + 14.0, test.top() + 30.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("{} · {} · vendor {} product {}", device.name, device.event, device.vendor, device.product), ty.regular(ty.caption), test.width() - 170.0), ty.regular(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(test.left() + 14.0, test.top() + 50.0), Align2::LEFT_TOP, "The test reads button events; it does not remap the device. Steam Input can provide a virtual controller when a game needs one.", ty.regular(ty.caption), theme.colors.text_secondary());
        let test_button = Rect::from_min_size(Pos2::new(test.right() - 146.0, test.top() + 26.0), Vec2::new(132.0, 26.0));
        if state.testing.is_some() {
            if small_button(ui, theme, ty, focus, test_button, "Stop test", ButtonKind::Secondary) {
                state.stop_test();
            }
        } else if small_button(ui, theme, ty, focus, test_button, "Test buttons", ButtonKind::Primary) {
            state.request_test(state.controllers.iter().position(|item| item.event == device.event).unwrap_or(0));
        }
        let events: Vec<String> = state.test_events.iter().rev().take(5).map(|event| format!("{} · {}", event.name, if event.value > 0 { "pressed" } else { "released" })).collect();
        if events.is_empty() {
            p.text(Pos2::new(test.left() + 14.0, test.top() + 74.0), Align2::LEFT_TOP, "No button events yet.", ty.regular(ty.caption), theme.colors.text_tertiary());
        } else {
            let mut x = test.left() + 14.0;
            for (index, event) in events.iter().enumerate() {
                if index > 2 {
                    break;
                }
                let width = (event.chars().count() as f32 * 6.0 + 18.0).min(210.0);
                chip(&p, theme, ty, Rect::from_min_size(Pos2::new(x, test.top() + 74.0), Vec2::new(width, 20.0)), &widgets::ellipsis(&p, event, ty.regular(ty.caption), width - 8.0), true);
                x += width + 6.0;
            }
        }
        y += 130.0;

        let mapping = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 46.0 + MAPPING_ROLES.len().div_ceil(3) as f32 * 34.0));
        card(&p, theme, mapping);
        p.text(Pos2::new(mapping.left() + 14.0, mapping.top() + 9.0), Align2::LEFT_TOP, "MAPPING PROFILE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(mapping.right() - 14.0, mapping.top() + 9.0), Align2::RIGHT_TOP, "stored for your remapper · not injected", ty.regular(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(mapping.left() + 14.0, mapping.top() + 26.0), Align2::LEFT_TOP, "Stored for Steam Input or your remapper. Aether does not inject a kernel remap.", ty.regular(ty.caption), theme.colors.text_secondary());
        let columns = 3;
        let cell_w = (mapping.width() - 28.0) / columns as f32;
        for (index, role) in MAPPING_ROLES.iter().enumerate() {
            let col = index % columns;
            let row = index / columns;
            let cell = Rect::from_min_size(Pos2::new(mapping.left() + 14.0 + col as f32 * cell_w, mapping.top() + 52.0 + row as f32 * 34.0), Vec2::new(cell_w - 8.0, 28.0));
            let code = state.mappings.get(*role).copied().unwrap_or(304);
            p.text(Pos2::new(cell.left(), cell.center().y), Align2::LEFT_CENTER, format!("{role:<8}"), ty.mono(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(cell.left() + 60.0, cell.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&p, &format!("{} ({code})", button_name(code)), ty.regular(ty.caption), cell.width() - 112.0), ty.regular(ty.caption), theme.colors.text_secondary());
            let change = Rect::from_min_size(Pos2::new(cell.right() - 52.0, cell.center().y - 10.0), Vec2::new(52.0, 20.0));
            if chip_button(ui, theme, ty, focus, change, &format!("gaming-map-{role}"), "Change", false) {
                state.cycle_mapping(role);
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Runtimes
// ---------------------------------------------------------------------------

fn runtimes(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 780.0, "gaming-runtimes", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let steam = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 92.0));
        card(&p, theme, steam);
        p.text(Pos2::new(steam.left() + 14.0, steam.top() + 9.0), Align2::LEFT_TOP, "STEAM LIBRARIES", ty.medium(ty.caption), theme.colors.text_tertiary());
        if let Some(root) = state.support.steam_root.clone() {
            p.text(Pos2::new(steam.left() + 14.0, steam.top() + 30.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &root.display().to_string(), ty.mono(ty.caption), steam.width() - 28.0), ty.mono(ty.caption), theme.colors.text_secondary());
            p.text(Pos2::new(steam.left() + 14.0, steam.top() + 50.0), Align2::LEFT_TOP, format!("{} librar{} · {} app metadata file{}", state.support.libraries.len(), if state.support.libraries.len() == 1 { "y" } else { "ies" }, state.games.len(), if state.games.len() == 1 { "" } else { "s" }), ty.regular(ty.caption), theme.colors.text_secondary());
        } else {
            p.text(Pos2::new(steam.left() + 14.0, steam.top() + 32.0), Align2::LEFT_TOP, "Steam is not installed or its data directory is missing.", ty.regular(ty.meta), theme.colors.text_secondary());
            p.text(Pos2::new(steam.left() + 14.0, steam.top() + 54.0), Align2::LEFT_TOP, "Aether shows this instead of pretending games exist. Install Steam first.", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        p.text(
            Pos2::new(steam.left() + 14.0, steam.top() + 70.0),
            Align2::LEFT_TOP,
            format!(
                "Package source: {}{}",
                state.support.source.label(),
                if state.support.pkexec { " · authentication through pkexec" } else { " · no pkexec found" }
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 104.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "COMPATIBILITY RUNTIMES", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        let tools = state.tools.clone();
        for tool in &tools {
            let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 58.0));
            card(&p, theme, row);
            p.circle_filled(Pos2::new(row.left() + 16.0, row.top() + 20.0), 4.0, if tool.installed { theme.colors.success() } else { theme.colors.warning() });
            p.text(Pos2::new(row.left() + 28.0, row.top() + 9.0), Align2::LEFT_TOP, tool.tool.label(), ty.medium(ty.meta), theme.colors.text_primary());
            let detail = if tool.version.is_empty() { tool.detail.clone() } else { format!("{} · {}", tool.version, tool.detail) };
            p.text(Pos2::new(row.left() + 28.0, row.top() + 26.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &detail, ty.regular(ty.caption), row.width() - 220.0), ty.regular(ty.caption), theme.colors.text_secondary());
            p.text(Pos2::new(row.right() - 14.0, row.center().y), Align2::RIGHT_CENTER, if tool.installed { "ready" } else if tool.tool.managed_by_steam() { "managed by Steam" } else { "not installed" }, ty.regular(ty.caption), if tool.installed { theme.colors.success() } else { theme.colors.text_tertiary() });
            if !tool.installed && !tool.tool.managed_by_steam() && state.support.source != PackageSource::Unknown {
                let install = Rect::from_min_size(Pos2::new(row.right() - 204.0, row.center().y - 12.0), Vec2::new(78.0, 24.0));
                if small_button(ui, theme, ty, focus, install, "Install", ButtonKind::Secondary) {
                    state.request_install(tool.tool);
                }
            }
            y += 66.0;
        }

        let proton = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 80.0));
        card(&p, theme, proton);
        p.text(Pos2::new(proton.left() + 14.0, proton.top() + 9.0), Align2::LEFT_TOP, "DETECTED PROTON BUILDS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let builds: Vec<String> = state.support.proton.iter().map(|tool| format!("{} ({})", tool.name, if tool.ge { "GE" } else { "Valve" })).collect();
        if builds.is_empty() {
            p.text(Pos2::new(proton.left() + 14.0, proton.top() + 34.0), Align2::LEFT_TOP, "No Proton directory found. Steam installs Valve Proton on demand; GE-Proton is a separate compatibility tool.", ty.regular(ty.caption), theme.colors.text_secondary());
        } else {
            let mut x = proton.left() + 14.0;
            for build in builds.iter().take(6) {
                let width = (build.chars().count() as f32 * 6.0 + 20.0).min(190.0);
                if x + width > proton.right() - 14.0 {
                    break;
                }
                chip(&p, theme, ty, Rect::from_min_size(Pos2::new(x, proton.top() + 32.0), Vec2::new(width, 20.0)), &widgets::ellipsis(&p, build, ty.regular(ty.caption), width - 10.0), true);
                x += width + 6.0;
            }
            p.text(Pos2::new(proton.left() + 14.0, proton.top() + 60.0), Align2::LEFT_TOP, "Aether never downloads or replaces Proton builds; install GE-Proton through Steam compatibilitytools.d or ProtonUp-Qt.", ty.regular(ty.caption), theme.colors.text_tertiary());
        }
    });
}

// ---------------------------------------------------------------------------
// Compatibility
// ---------------------------------------------------------------------------

fn compatibility(state: &mut Gaming, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 740.0, "gaming-compatibility", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let security = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 112.0));
        p.rect_filled(security, theme.radii().component("card"), theme.colors.warning().gamma_multiply(0.10));
        p.rect_stroke(security, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.warning().gamma_multiply(0.35)));
        p.text(Pos2::new(security.left() + 14.0, security.top() + 11.0), Align2::LEFT_TOP, "SECURITY IS NOT A COMPATIBILITY TOGGLE", ty.medium(ty.caption), theme.colors.warning());
        for (index, line) in [
            "Kernel-level anti-cheat and some DRM drivers do not run under Proton. Aether cannot make them work and will not pretend they do.",
            "Aether never disables Secure Boot, SELinux, AppArmor, mitigations, firewalls or kernel signing to launch a game.",
            "DRM that requires a vendor service may need Steam or another launcher; offline play is not guaranteed.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(security.left() + 14.0, security.top() + 36.0 + index as f32 * 20.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        y += 124.0;

        let prefixes = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 92.0));
        card(&p, theme, prefixes);
        p.text(Pos2::new(prefixes.left() + 14.0, prefixes.top() + 9.0), Align2::LEFT_TOP, "PREFIX ISOLATION, HONESTLY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(prefixes.left() + 14.0, prefixes.top() + 32.0), Align2::LEFT_TOP, "Steam stores each Windows game in steamapps/compatdata/<appid>. That is practical per-game isolation for registry and files.", ty.regular(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(prefixes.left() + 14.0, prefixes.top() + 52.0), Align2::LEFT_TOP, "It is not a security sandbox: games still run as your user. Aether does not merge prefixes or expose one game's WINEPREFIX to another.", ty.regular(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(prefixes.left() + 14.0, prefixes.top() + 72.0), Align2::LEFT_TOP, "Back up a prefix before switching Proton major versions; downgrades are not guaranteed to work.", ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 104.0;

        let games = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 56.0 + state.games.len().min(5) as f32 * 42.0));
        card(&p, theme, games);
        p.text(Pos2::new(games.left() + 14.0, games.top() + 9.0), Align2::LEFT_TOP, "GAME COMPATIBILITY REPORTS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(games.right() - 14.0, games.top() + 9.0), Align2::RIGHT_TOP, "your report, not a verification", ty.regular(ty.caption), theme.colors.text_tertiary());
        if state.games.is_empty() {
            p.text(Pos2::new(games.left() + 14.0, games.top() + 36.0), Align2::LEFT_TOP, "No installed game to report on yet.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        let list: Vec<Game> = state.games.iter().take(5).cloned().collect();
        for (index, game) in list.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(games.left() + 8.0, games.top() + 32.0 + index as f32 * 42.0), Vec2::new(games.width() - 16.0, 38.0));
            if click(ui, theme, focus, row, &format!("gaming-compat-row-{index}")) {
                state.select(index);
                state.section = Section::Library;
            }
            p.text(Pos2::new(row.left() + 8.0, row.top() + 4.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &game.name, ty.medium(ty.meta), row.width() - 240.0), ty.medium(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 8.0, row.top() + 21.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &game.compatibility_note(), ty.regular(ty.caption), row.width() - 240.0), ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(row.right() - 8.0, row.center().y), Align2::RIGHT_CENTER, game.compat.label(), ty.regular(ty.caption), compat_color(theme, game.compat));
        }
        y += games.height() + 12.0;

        let launch = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 96.0));
        card(&p, theme, launch);
        p.text(Pos2::new(launch.left() + 14.0, launch.top() + 9.0), Align2::LEFT_TOP, "WHAT AETHER DOES NOT WRITE", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in [
            "Steam's launch options and CompatToolMapping are left untouched. Aether passes the overlay and GameMode as environment/launch wrappers.",
            "For a per-game GameMode or MangoHud prefix inside Steam, add the displayed option in Steam Properties; Aether will not silently rewrite it.",
            "A manual executable launcher and automatic GE-Proton downloads are not implemented, so none are implied by this window.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(launch.left() + 14.0, launch.top() + 32.0 + index as f32 * 19.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
    });
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn total_gb(state: &Gaming) -> u64 {
    state.games.iter().map(|game| game.size).sum::<u64>() / 1_000_000_000
}

fn clock(seconds: u64) -> String {
    let minutes = seconds / 60;
    if minutes >= 60 {
        format!("{}h {:02}m", minutes / 60, minutes % 60)
    } else {
        format!("{}m {:02}s", minutes, seconds % 60)
    }
}

fn short_name(name: &str) -> String {
    name.replace("Sony Interactive Entertainment ", "").replace("Wireless Controller", "").trim().to_string()
}

fn compat_color(theme: &Theme, compat: Compatibility) -> egui::Color32 {
    match compat {
        Compatibility::Working => theme.colors.success(),
        Compatibility::Issues => theme.colors.warning(),
        Compatibility::NoLaunch => theme.colors.danger(),
        Compatibility::Unknown => theme.colors.text_tertiary(),
    }
}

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
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
}

fn chip(painter: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, text: &str, active: bool) {
    painter.rect_filled(rect, theme.radii().component("switch"), if active { theme.colors.accent().gamma_multiply(0.20) } else { theme.colors.surface(2) });
    painter.text(rect.center(), Align2::CENTER_CENTER, text, ty.regular(ty.caption), if active { theme.colors.accent() } else { theme.colors.text_secondary() });
}

fn chip_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, id: &str, text: &str, active: bool) -> bool {
    let response = ui.interact(rect, egui::Id::new(id), Sense::click());
    let focused = focus.register(response.id, rect);
    let painter = ui.painter().clone();
    painter.rect_filled(
        rect,
        theme.radii().component("switch"),
        if active { theme.colors.accent().gamma_multiply(0.22) } else if response.hovered() { theme.colors.surface(3) } else { theme.colors.surface(2) },
    );
    painter.text(rect.center(), Align2::CENTER_CENTER, text, ty.regular(ty.caption), if active { theme.colors.accent() } else { theme.colors.text_secondary() });
    if focused {
        widgets::focus_ring(&painter, theme, rect);
    }
    widgets::activated(ui.ctx(), &response, focused)
}

#[allow(dead_code)]
fn _metrics(_: &Metrics, _: &Overlay) {}
