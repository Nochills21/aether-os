//! Aether Dev: the optional development window.
//!
//! Everything is read from [`crate::dev::Dev`]. Installation, builds, tests and
//! services go through an approval card; project configuration is written under
//! the user's config directory, never into the project. The terminal is a
//! native GPU-rendered command surface with tabs and a split, not a PTY.

use crate::dev::{
    Activity, ActivityStatus, CheckStatus, Dev, FontSize, Isolation, JobKind, LineKind, Profile,
    ProjectKind, Section, Tool, MAX_LINES,
};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

const IMAGES: [&str; 6] = ["rust:1", "node:22", "python:3.12", "golang:1", "debian:stable", "ubuntu:24.04"];

pub fn draw(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));

    let sidebar = Rect::from_min_size(body.min, Vec2::new(196.0, body.height()));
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
        "Dev",
        ty.semibold(theme.typ().heading),
        theme.colors.text_secondary(),
    );
    let status = if !state.loaded {
        "reading this machine".to_string()
    } else if state.projects.is_empty() {
        "optional · no projects".to_string()
    } else {
        format!(
            "{} project{} · {} tool{}",
            state.projects.len(),
            if state.projects.len() == 1 { "" } else { "s" },
            state.tools.iter().filter(|tool| tool.installed).count(),
            if state.tools.iter().filter(|tool| tool.installed).count() == 1 { "" } else { "s" }
        )
    };
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 68.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &status, ty.regular(ty.caption), sidebar.width() - 30.0),
        ty.regular(ty.caption),
        theme.colors.success(),
    );

    painter.text(Pos2::new(sidebar.left() + 18.0, sidebar.top() + 100.0), Align2::LEFT_TOP, "WORKSPACE", ty.medium(ty.caption), theme.colors.text_tertiary());
    let active = state.section;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, sidebar.top() + 122.0 + index as f32 * 32.0), Vec2::new(sidebar.width() - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("dev-nav", index)), Sense::click());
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
        let badge = match section {
            Section::Projects if !state.projects.is_empty() => state.projects.len().to_string(),
            Section::Toolchains if !state.tools.is_empty() => state.tools.iter().filter(|tool| !tool.installed).count().to_string(),
            _ => String::new(),
        };
        if !badge.is_empty() && badge != "0" {
            let chip = Rect::from_min_size(Pos2::new(row.right() - 38.0, row.center().y - 8.0), Vec2::new(30.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
            painter.text(chip.center(), Align2::CENTER_CENTER, badge, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            state.section = *section;
        }
    }

    let foot = Rect::from_min_size(Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 116.0), Vec2::new(sidebar.width() - 24.0, 104.0));
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(2));
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 10.0), Align2::LEFT_TOP, "OPTIONAL BY DESIGN", ty.medium(ty.caption), theme.colors.text_tertiary());
    for (index, line) in [
        "Nothing loads at login.",
        "Builds and installs ask first.",
        "Git is read, never pushed.",
        "Containers mount one folder.",
        "AI never edits or runs.",
    ]
    .iter()
    .enumerate()
    {
        painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 30.0 + index as f32 * 14.0), Align2::LEFT_TOP, *line, ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 14.0));
    let mut top = content.top();
    let heading = painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    // The introduction starts under the heading at any text size.
    top = (top + 26.0).max(heading.bottom() + 4.0);
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, widgets::ellipsis(&painter, active.intro(), ty.regular(ty.body), content.width() - 120.0), ty.regular(ty.body), theme.colors.text_secondary());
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
        if click(ui, theme, focus, close, "dev-notice") {
            state.notice = None;
        }
        top += 36.0;
    }

    if state.pending.is_some() {
        top = approval_card(state, theme, ty, ui, &painter, content, top, focus) + 10.0;
    }

    let area = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    match active {
        Section::Overview => overview(state, theme, ty, ui, area, focus),
        Section::Projects => projects(state, theme, ty, ui, area, focus),
        Section::Toolchains => toolchains(state, theme, ty, ui, area, focus),
        Section::Environments => environments(state, theme, ty, ui, area, focus),
        Section::Terminal => terminal(state, theme, ty, ui, area, focus),
        Section::Assistant => assistant(state, theme, ty, ui, area, focus),
    }
}

fn approval_card(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, content: Rect, top: f32, focus: &mut Focus) -> f32 {
    let Some(pending) = state.pending.clone() else { return top };
    let rect = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 126.0));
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
    painter.rect_filled(Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 78.0), Vec2::new(rect.width() - 200.0, 22.0)), theme.radii().component("control"), theme.colors.surface(1));
    painter.text(
        Pos2::new(rect.left() + 22.0, rect.top() + 89.0),
        Align2::LEFT_CENTER,
        widgets::ellipsis(painter, &pending.detail, ty.mono(ty.caption), rect.width() - 216.0),
        ty.mono(ty.caption),
        theme.colors.text_secondary(),
    );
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

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 720.0, "dev-overview", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let hero = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 104.0));
        card(&p, theme, hero);
        p.text(Pos2::new(hero.left() + 16.0, hero.top() + 14.0), Align2::LEFT_TOP, "A development machine, only when you need one", ty.medium(theme.typ().body), theme.colors.text_primary());
        for (index, line) in [
            "No compiler, container or indexer starts with the desktop. Opening this window reads tools and repositories; opening it is the opt-in.",
            "Builds, tests, services and installs wait for approval. Git is read-only, and Aether AI never edits source or pushes.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(hero.left() + 16.0, hero.top() + 40.0 + index as f32 * 17.0), Align2::LEFT_TOP, widgets::ellipsis(&p, line, ty.regular(ty.caption), hero.width() - 32.0), ty.regular(ty.caption), theme.colors.text_secondary());
        }
        let projects_button = Rect::from_min_size(Pos2::new(hero.left() + 16.0, hero.bottom() - 28.0), Vec2::new(112.0, 22.0));
        if small_button(ui, theme, ty, focus, projects_button, "Open projects", ButtonKind::Primary) {
            state.section = Section::Projects;
        }
        let terminal_button = Rect::from_min_size(Pos2::new(hero.left() + 136.0, hero.bottom() - 28.0), Vec2::new(104.0, 22.0));
        if small_button(ui, theme, ty, focus, terminal_button, "Terminal", ButtonKind::Secondary) {
            state.section = Section::Terminal;
        }
        y += 116.0;

        let gap = 10.0;
        let stat_w = (area.width() - gap * 2.0) / 3.0;
        let stats = [
            ("PROJECTS", format!("{}", state.projects.len()), if state.projects.is_empty() { "none found".into() } else { format!("{} Git work trees", state.projects.len()) }),
            ("TOOLCHAINS", format!("{}/{}", state.tools.iter().filter(|tool| tool.installed).count(), state.tools.len().max(Tool::ALL.len())), "optional groups".into()),
            ("ISOLATION", state.support.container_runtime().unwrap_or("host only").to_string(), state.support.container_label().into()),
        ];
        for (index, (label, value, note)) in stats.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (stat_w + gap), y), Vec2::new(stat_w, 64.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 9.0), Align2::LEFT_TOP, *label, ty.medium(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 26.0), Align2::LEFT_TOP, widgets::ellipsis(&p, value, ty.semibold(theme.typ().body), rect.width() - 24.0), ty.semibold(theme.typ().body), theme.colors.text_primary());
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 46.0), Align2::LEFT_TOP, widgets::ellipsis(&p, note, ty.regular(ty.caption), rect.width() - 24.0), ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 76.0;

        let tools = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 112.0));
        card(&p, theme, tools);
        p.text(Pos2::new(tools.left() + 14.0, tools.top() + 9.0), Align2::LEFT_TOP, "READY TOOLCHAINS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(tools.right() - 14.0, tools.top() + 9.0), Align2::RIGHT_TOP, state.manager.label(), ty.regular(ty.caption), theme.colors.text_tertiary());
        let installed: Vec<_> = state.tools.iter().filter(|tool| tool.installed).collect();
        if installed.is_empty() {
            p.text(Pos2::new(tools.left() + 14.0, tools.top() + 34.0), Align2::LEFT_TOP, "No development toolchain is installed. Open Toolchains to choose what to add.", ty.regular(ty.meta), theme.colors.text_secondary());
        } else {
            let mut x = tools.left() + 14.0;
            let mut row = tools.top() + 30.0;
            for tool in installed.iter().take(8) {
                let label = format!("{} · {}", tool.tool.label(), if tool.version.is_empty() { "installed" } else { &tool.version });
                let width = (label.chars().count() as f32 * 6.2 + 20.0).min(230.0);
                if x + width > tools.right() - 14.0 {
                    x = tools.left() + 14.0;
                    row += 26.0;
                }
                chip(&p, theme, ty, Rect::from_min_size(Pos2::new(x, row), Vec2::new(width, 20.0)), &widgets::ellipsis(&p, &label, ty.regular(ty.caption), width - 12.0), true);
                x += width + 6.0;
            }
        }
        y += 124.0;

        let recent_h = 46.0 + state.projects.len().min(3) as f32 * 34.0;
        let recent = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), recent_h.max(70.0)));
        card(&p, theme, recent);
        p.text(Pos2::new(recent.left() + 14.0, recent.top() + 9.0), Align2::LEFT_TOP, "RECENT PROJECTS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(recent.right() - 14.0, recent.top() + 9.0), Align2::RIGHT_TOP, "click to select", ty.regular(ty.caption), theme.colors.text_tertiary());
        let projects = state.projects.clone();
        for (index, project) in projects.iter().take(3).enumerate() {
            let row = Rect::from_min_size(Pos2::new(recent.left() + 8.0, recent.top() + 28.0 + index as f32 * 34.0), Vec2::new(recent.width() - 16.0, 30.0));
            if click(ui, theme, focus, row, &format!("dev-overview-project-{index}")) {
                state.select(index);
                state.section = Section::Projects;
            }
            p.text(Pos2::new(row.left() + 8.0, row.top() + 4.0), Align2::LEFT_TOP, &project.name, ty.medium(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 8.0, row.top() + 18.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &project.path.display().to_string(), ty.regular(ty.caption), row.width() - 240.0), ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(row.right() - 8.0, row.center().y), Align2::RIGHT_CENTER, format!("{} · {}", project.kind.label(), project.branch_label()), ty.regular(ty.caption), theme.colors.text_secondary());
        }
        if projects.is_empty() {
            p.text(Pos2::new(recent.left() + 14.0, recent.top() + 34.0), Align2::LEFT_TOP, "No Git work tree found under ~/Projects, ~/Code, ~/src, ~/dev or ~/Developer.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        y += recent.height() + 12.0;

        let activity_h = 42.0 + state.activity.len().min(3) as f32 * 32.0;
        let activity = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), activity_h.max(64.0)));
        card(&p, theme, activity);
        p.text(Pos2::new(activity.left() + 14.0, activity.top() + 9.0), Align2::LEFT_TOP, "BUILD ACTIVITY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(activity.right() - 14.0, activity.top() + 9.0), Align2::RIGHT_TOP, format!("{} running service{}", state.running_services().len(), if state.running_services().len() == 1 { "" } else { "s" }), ty.regular(ty.caption), theme.colors.text_tertiary());
        if state.activity.is_empty() {
            p.text(Pos2::new(activity.left() + 14.0, activity.top() + 34.0), Align2::LEFT_TOP, "No build or test has run in this window yet.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        for (index, entry) in state.activity.iter().take(3).enumerate() {
            let row = Rect::from_min_size(Pos2::new(activity.left() + 8.0, activity.top() + 28.0 + index as f32 * 32.0), Vec2::new(activity.width() - 16.0, 28.0));
            p.circle_filled(Pos2::new(row.left() + 10.0, row.center().y), 3.5, activity_color(theme, entry.status));
            p.text(Pos2::new(row.left() + 22.0, row.center().y), Align2::LEFT_CENTER, format!("{} · {}", entry.project, entry.kind.label()), ty.regular(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(row.right() - 8.0, row.center().y), Align2::RIGHT_CENTER, entry.status_label(), ty.regular(ty.caption), activity_color(theme, entry.status));
        }
        y += activity.height() + 12.0;

        let ai = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 68.0));
        card(&p, theme, ai);
        p.text(Pos2::new(ai.left() + 14.0, ai.top() + 10.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(ai.left() + 14.0, ai.top() + 28.0), Align2::LEFT_TOP, "Explain code, read a failed build, or suggest a fix — for a project you have authorized.", ty.regular(ty.meta), theme.colors.text_secondary());
        let open = Rect::from_min_size(Pos2::new(ai.right() - 132.0, ai.center().y - 12.0), Vec2::new(120.0, 24.0));
        if small_button(ui, theme, ty, focus, open, "Ask Aether", ButtonKind::Primary) {
            state.section = Section::Assistant;
        }
    });
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

fn projects(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    if state.projects.is_empty() {
        scrolled(ui, area, 240.0, "dev-projects-empty", |ui, area| {
            let p = ui.painter().clone();
            let rect = Rect::from_min_size(area.min, Vec2::new(area.width(), 190.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 16.0, rect.top() + 14.0), Align2::LEFT_TOP, "No Git work tree found", ty.medium(theme.typ().body), theme.colors.text_primary());
            for (index, line) in [
                "Aether looks in ~/Projects, ~/Code, ~/src, ~/dev and ~/Developer, three levels deep.",
                "A folder is a project when it contains .git. Nothing outside those roots is scanned.",
                "Clone a repository there, then Rescan. Aether never creates or modifies a project for you.",
            ]
            .iter()
            .enumerate()
            {
                p.text(Pos2::new(rect.left() + 16.0, rect.top() + 44.0 + index as f32 * 22.0), Align2::LEFT_TOP, *line, ty.regular(ty.meta), theme.colors.text_secondary());
            }
            if state.support.git {
                p.text(Pos2::new(rect.left() + 16.0, rect.top() + 116.0), Align2::LEFT_TOP, "git is available, so branch and status will appear once a project exists.", ty.regular(ty.caption), theme.colors.success());
            } else {
                p.text(Pos2::new(rect.left() + 16.0, rect.top() + 116.0), Align2::LEFT_TOP, "git is not installed; install it from Toolchains to read repository state.", ty.regular(ty.caption), theme.colors.warning());
            }
            let scan = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.bottom() - 38.0), Vec2::new(100.0, 26.0));
            if small_button(ui, theme, ty, focus, scan, "Rescan", ButtonKind::Primary) {
                state.refresh();
            }
        });
        return;
    }

    let names: Vec<(usize, String, ProjectKind)> = state.projects.iter().enumerate().map(|(index, project)| (index, project.name.clone(), project.kind)).collect();
    let mut height = 56.0;
    if let Some(project) = state.selected_project() {
        height += 112.0 + 176.0 + 104.0 + 88.0 + project.build.len().max(project.test.len()) as f32 * 0.1;
    }
    if state.selected_project().is_some_and(|project| project.isolation == Isolation::Container) {
        height += 88.0;
    }
    scrolled(ui, area, height.max(620.0), "dev-projects", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let picker = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 44.0));
        p.text(Pos2::new(picker.left(), picker.top() + 2.0), Align2::LEFT_TOP, "PROJECTS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let mut x = picker.left();
        for (index, name, kind) in names.iter().take(4) {
            let label = format!("{name} · {}", kind.label());
            let width = (label.chars().count() as f32 * 6.2 + 22.0).min(190.0);
            let rect = Rect::from_min_size(Pos2::new(x, picker.top() + 18.0), Vec2::new(width, 24.0));
            if chip_button(ui, theme, ty, focus, rect, &format!("dev-pick-{index}"), &widgets::ellipsis(&p, &label, ty.regular(ty.caption), width - 10.0), state.selected == Some(*index)) {
                state.select(*index);
            }
            x += width + 6.0;
        }
        y += 56.0;

        let Some(index) = state.selected else { return };
        let Some(project) = state.projects.get(index).cloned() else { return };

        let head = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 118.0));
        card(&p, theme, head);
        p.text(Pos2::new(head.left() + 14.0, head.top() + 11.0), Align2::LEFT_TOP, &project.name, ty.semibold(theme.typ().body), theme.colors.text_primary());
        p.text(Pos2::new(head.left() + 14.0, head.top() + 30.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &project.path.display().to_string(), ty.regular(ty.caption), head.width() - 28.0), ty.regular(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(head.left() + 14.0, head.top() + 48.0), Align2::LEFT_TOP, format!("{} · {}", project.kind.label(), project.branch_label()), ty.regular(ty.meta), theme.colors.text_secondary());
        if !project.last_commit.is_empty() {
            p.text(Pos2::new(head.left() + 14.0, head.top() + 66.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &project.last_commit, ty.regular(ty.caption), head.width() - 28.0), ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        let open = Rect::from_min_size(Pos2::new(head.left() + 14.0, head.bottom() - 32.0), Vec2::new(86.0, 24.0));
        if small_button(ui, theme, ty, focus, open, "Open folder", ButtonKind::Secondary) {
            state.open_project(index);
        }
        let build = Rect::from_min_size(Pos2::new(head.left() + 108.0, head.bottom() - 32.0), Vec2::new(76.0, 24.0));
        if small_button(ui, theme, ty, focus, build, "Build", ButtonKind::Primary) {
            state.request_job(JobKind::Build);
        }
        let test = Rect::from_min_size(Pos2::new(head.left() + 192.0, head.bottom() - 32.0), Vec2::new(72.0, 24.0));
        if small_button(ui, theme, ty, focus, test, "Test", ButtonKind::Secondary) {
            state.request_job(JobKind::Test);
        }
        let service_running = state.activity.iter().any(|activity| activity.kind == JobKind::Service && activity.status == ActivityStatus::Running && activity.project == project.name);
        if project.service.is_empty() && !service_running {
            p.text(Pos2::new(head.left() + 272.0, head.bottom() - 26.0), Align2::LEFT_TOP, "No service command", ty.regular(ty.caption), theme.colors.text_tertiary());
        } else {
            let service = Rect::from_min_size(Pos2::new(head.left() + 272.0, head.bottom() - 32.0), Vec2::new(108.0, 24.0));
            if small_button(ui, theme, ty, focus, service, if service_running { "Stop service" } else { "Start service" }, ButtonKind::Ghost) {
                if service_running {
                    if let Some(activity) = state.activity.iter().find(|activity| activity.kind == JobKind::Service && activity.status == ActivityStatus::Running && activity.project == project.name) {
                        state.stop_service(activity.id);
                    }
                } else {
                    state.request_job(JobKind::Service);
                }
            }
        }
        y += 130.0;

        // Commands.
        let commands = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 168.0));
        card(&p, theme, commands);
        p.text(Pos2::new(commands.left() + 14.0, commands.top() + 9.0), Align2::LEFT_TOP, "PROJECT COMMANDS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(commands.right() - 14.0, commands.top() + 9.0), Align2::RIGHT_TOP, "stored under your config, not in the repository", ty.regular(ty.caption), theme.colors.text_tertiary());
        let mut build_value = project.build.clone();
        let mut test_value = project.test.clone();
        let mut run_value = project.run.clone();
        let mut service_value = project.service.clone();
        let mut edited = false;
        for (row, (label, value)) in [
            ("Build", &mut build_value),
            ("Test", &mut test_value),
            ("Run", &mut run_value),
            ("Service", &mut service_value),
        ]
        .into_iter()
        .enumerate()
        {
            let y = commands.top() + 28.0 + row as f32 * 30.0;
            p.text(Pos2::new(commands.left() + 14.0, y + 7.0), Align2::LEFT_TOP, label, ty.regular(ty.caption), theme.colors.text_tertiary());
            let field = Rect::from_min_size(Pos2::new(commands.left() + 88.0, y), Vec2::new(commands.width() - 102.0, 26.0));
            p.rect_filled(field, theme.radii().component("input"), theme.colors.surface(2));
            p.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
            let response = ui.put(
                Rect::from_min_max(Pos2::new(field.left() + 8.0, field.top() + 4.0), Pos2::new(field.right() - 8.0, field.bottom() - 4.0)),
                egui::TextEdit::singleline(value)
                    .id(egui::Id::new(("dev-command", row)))
                    .hint_text("not configured")
                    .font(ty.mono(ty.caption))
                    .frame(false)
                    .desired_width(field.width() - 16.0),
            );
            if response.changed() {
                edited = true;
            }
        }
        if edited {
            state.set_project_command("build", build_value);
            state.set_project_command("test", test_value);
            state.set_project_command("run", run_value);
            state.set_project_command("service", service_value);
        }
        let save = Rect::from_min_size(Pos2::new(commands.right() - 110.0, commands.bottom() - 30.0), Vec2::new(96.0, 24.0));
        if small_button(ui, theme, ty, focus, save, "Save config", ButtonKind::Secondary) {
            state.save_config();
        }
        y += 180.0;

        // Isolation & AI permission.
        let isolation = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 104.0));
        card(&p, theme, isolation);
        p.text(Pos2::new(isolation.left() + 14.0, isolation.top() + 10.0), Align2::LEFT_TOP, "THIS PROJECT RUNS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let host = Rect::from_min_size(Pos2::new(isolation.left() + 14.0, isolation.top() + 30.0), Vec2::new(72.0, 24.0));
        if chip_button(ui, theme, ty, focus, host, "dev-host", "Host", project.isolation == Isolation::Host) {
            state.set_isolation(Isolation::Host);
        }
        let container = Rect::from_min_size(Pos2::new(isolation.left() + 92.0, isolation.top() + 30.0), Vec2::new(96.0, 24.0));
        if chip_button(ui, theme, ty, focus, container, "dev-container", "Container", project.isolation == Isolation::Container) {
            state.set_isolation(Isolation::Container);
        }
        p.text(
            Pos2::new(isolation.left() + 14.0, isolation.top() + 62.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &if project.isolation == Isolation::Container { format!("{} · only this project is mounted, capabilities dropped", project.image) } else { "Runs with your user account on the host; switch to Container for isolation.".into() }, ty.regular(ty.caption), isolation.width() - 230.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        p.text(Pos2::new(isolation.left() + 14.0, isolation.top() + 80.0), Align2::LEFT_TOP, "Aether AI may read this project", ty.regular(ty.meta), theme.colors.text_secondary());
        let sw_rect = Rect::from_min_size(Pos2::new(isolation.right() - 50.0, isolation.top() + 78.0), Vec2::new(36.0, 20.0));
        let sw = widgets::put(ui, sw_rect, |ui| widgets::switch(ui, theme, focus, project.ai_access, "dev-ai-access"));
        if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(sw_rect)) {
            state.toggle_ai_access();
        }
        y += 116.0;

        // Latest activity output.
        let latest = state.activity.iter().find(|activity| activity.project == project.name).cloned();
        let output = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 150.0));
        card(&p, theme, output);
        p.text(Pos2::new(output.left() + 14.0, output.top() + 9.0), Align2::LEFT_TOP, "LATEST BUILD OUTPUT", ty.medium(ty.caption), theme.colors.text_tertiary());
        match latest {
            Some(activity) => {
                p.text(Pos2::new(output.right() - 14.0, output.top() + 9.0), Align2::RIGHT_TOP, format!("{} · {} · {} s", activity.kind.label(), activity.status_label(), activity.seconds), ty.regular(ty.caption), activity_color(theme, activity.status));
                for (row, line) in activity.tail.iter().rev().take(6).rev().enumerate() {
                    p.text(Pos2::new(output.left() + 14.0, output.top() + 30.0 + row as f32 * 17.0), Align2::LEFT_TOP, widgets::ellipsis(&p, line, ty.mono(ty.caption), output.width() - 28.0), ty.mono(ty.caption), theme.colors.text_secondary());
                }
                if activity.status == ActivityStatus::Running {
                    let stop = Rect::from_min_size(Pos2::new(output.right() - 92.0, output.bottom() - 30.0), Vec2::new(78.0, 24.0));
                    if small_button(ui, theme, ty, focus, stop, "Stop", ButtonKind::Ghost) {
                        state.stop_job();
                    }
                }
            }
            None => {
                p.text(Pos2::new(output.left() + 14.0, output.top() + 32.0), Align2::LEFT_TOP, "No build has run for this project in this window.", ty.regular(ty.meta), theme.colors.text_secondary());
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Toolchains
// ---------------------------------------------------------------------------

fn toolchains(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 690.0, "dev-toolchains", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let manager = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 70.0));
        card(&p, theme, manager);
        p.text(Pos2::new(manager.left() + 14.0, manager.top() + 10.0), Align2::LEFT_TOP, "PACKAGE SOURCE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(manager.left() + 14.0, manager.top() + 28.0), Align2::LEFT_TOP, state.manager.label(), ty.medium(ty.body), theme.colors.text_primary());
        let source = if state.manager == crate::dev::PackageManager::Unknown {
            "No supported package manager was found. Toolchains cannot be installed from here.".to_string()
        } else if state.support.pkexec {
            "Installs use the signed distribution repositories through pkexec, which asks the desktop to authenticate. There is no curl | sh.".into()
        } else {
            "Installs use the distribution repositories, but no pkexec helper was found; the command may be refused without administrator authentication.".to_string()
        };
        p.text(Pos2::new(manager.left() + 120.0, manager.top() + 28.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &source, ty.regular(ty.caption), manager.width() - 136.0), ty.regular(ty.caption), theme.colors.text_secondary());
        p.text(Pos2::new(manager.left() + 14.0, manager.top() + 50.0), Align2::LEFT_TOP, format!("Version managers: rustup {} · fnm {}", if state.support.rustup { "found" } else { "not found" }, if state.support.fnm { "found" } else { "not found" }), ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 82.0;

        let tools = state.tools.clone();
        for (index, chain) in tools.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(area.left(), y + index as f32 * 56.0), Vec2::new(area.width(), 50.0));
            card(&p, theme, row);
            p.text(Pos2::new(row.left() + 14.0, row.top() + 8.0), Align2::LEFT_TOP, chain.tool.label(), ty.medium(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 14.0, row.top() + 25.0), Align2::LEFT_TOP, widgets::ellipsis(&p, chain.tool.summary(), ty.regular(ty.caption), row.width() - 260.0), ty.regular(ty.caption), theme.colors.text_tertiary());
            if chain.installed {
                p.text(Pos2::new(row.right() - 108.0, row.center().y), Align2::RIGHT_CENTER, widgets::ellipsis(&p, if chain.version.is_empty() { "installed" } else { &chain.version }, ty.regular(ty.caption), 190.0), ty.regular(ty.caption), theme.colors.success());
            } else {
                p.text(Pos2::new(row.right() - 108.0, row.center().y), Align2::RIGHT_CENTER, "not installed", ty.regular(ty.caption), theme.colors.text_tertiary());
                let install = Rect::from_min_size(Pos2::new(row.right() - 96.0, row.center().y - 12.0), Vec2::new(84.0, 24.0));
                if small_button(ui, theme, ty, focus, install, "Install", ButtonKind::Secondary) {
                    state.request_install(chain.tool);
                }
            }
        }
        y += tools.len().max(Tool::ALL.len()) as f32 * 56.0 + 10.0;
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "Nothing is installed until you approve the exact command. Toolchains stay optional; the desktop does not preload them.", ty.regular(ty.caption), theme.colors.text_tertiary());
    });
}

// ---------------------------------------------------------------------------
// Environments
// ---------------------------------------------------------------------------

fn environments(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 640.0, "dev-environments", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let runtime = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 96.0));
        card(&p, theme, runtime);
        p.text(Pos2::new(runtime.left() + 14.0, runtime.top() + 10.0), Align2::LEFT_TOP, "CONTAINER RUNTIME", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(runtime.left() + 14.0, runtime.top() + 30.0), Align2::LEFT_TOP, state.support.container_label(), ty.medium(ty.body), if state.support.container_runtime().is_some() { theme.colors.text_primary() } else { theme.colors.warning() });
        for (index, line) in [
            "Only the project directory is mounted, at /workspace.",
            "All capabilities are dropped, no-new-privileges is set, and the user namespace is kept.",
            "Never privileged, never host network or PID, never the Docker socket.",
        ]
        .iter()
        .enumerate()
        {
            p.text(Pos2::new(runtime.left() + 14.0, runtime.top() + 48.0 + index as f32 * 15.0), Align2::LEFT_TOP, *line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        y += 108.0;

        let projects = state.projects.clone();
        if projects.is_empty() {
            p.text(Pos2::new(area.left(), y + 10.0), Align2::LEFT_TOP, "No project to isolate yet. Add one under Projects.", ty.regular(ty.meta), theme.colors.text_secondary());
            return;
        }
        for (index, project) in projects.iter().take(4).enumerate() {
            let row = Rect::from_min_size(Pos2::new(area.left(), y + index as f32 * 92.0), Vec2::new(area.width(), 84.0));
            card(&p, theme, row);
            p.text(Pos2::new(row.left() + 14.0, row.top() + 9.0), Align2::LEFT_TOP, &project.name, ty.medium(ty.body), theme.colors.text_primary());
            p.text(Pos2::new(row.left() + 14.0, row.top() + 28.0), Align2::LEFT_TOP, format!("{} · {}", project.kind.label(), project.branch_label()), ty.regular(ty.caption), theme.colors.text_tertiary());
            let host = Rect::from_min_size(Pos2::new(row.left() + 14.0, row.top() + 48.0), Vec2::new(64.0, 22.0));
            if chip_button(ui, theme, ty, focus, host, &format!("env-host-{index}"), "Host", project.isolation == Isolation::Host) {
                state.select(index);
                state.set_isolation(Isolation::Host);
            }
            let container = Rect::from_min_size(Pos2::new(row.left() + 84.0, row.top() + 48.0), Vec2::new(88.0, 22.0));
            if chip_button(ui, theme, ty, focus, container, &format!("env-container-{index}"), "Container", project.isolation == Isolation::Container) {
                state.select(index);
                state.set_isolation(Isolation::Container);
            }
            if project.isolation == Isolation::Container {
                p.text(Pos2::new(row.left() + 182.0, row.top() + 52.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("image · {}", project.image), ty.regular(ty.caption), 170.0), ty.regular(ty.caption), theme.colors.text_secondary());
            }
            p.text(Pos2::new(row.right() - 14.0, row.top() + 52.0), Align2::RIGHT_TOP, if project.ai_access { "AI may read" } else { "AI has no access" }, ty.regular(ty.caption), theme.colors.text_tertiary());
            if state.selected == Some(index) && project.isolation == Isolation::Container {
                let mut x = row.left() + 360.0;
                for image in IMAGES.iter().take(3) {
                    if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, row.top() + 48.0), Vec2::new(86.0, 22.0)), &format!("env-image-{index}-{image}"), image, project.image == *image) {
                        state.set_image(image);
                    }
                    x += 90.0;
                }
            }
        }
        y += projects.len().min(4) as f32 * 92.0 + 12.0;
        let note = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 84.0));
        card(&p, theme, note);
        p.text(Pos2::new(note.left() + 14.0, note.top() + 10.0), Align2::LEFT_TOP, "INDEPENDENT DEPENDENCIES", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in widgets::wrap_lines(&p, "Each project chooses Host or Container and, in a container, its own image. That keeps toolchain versions and dependencies per project.", ty.regular(ty.meta), note.width() - 28.0).into_iter().take(2).enumerate() {
            p.text(Pos2::new(note.left() + 14.0, note.top() + 30.0 + index as f32 * 16.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
        }
        p.text(Pos2::new(note.left() + 14.0, note.top() + 64.0), Align2::LEFT_TOP, "Container runs refuse when no runtime exists; Aether never silently falls back to the host.", ty.regular(ty.caption), theme.colors.text_tertiary());
    });
}

// ---------------------------------------------------------------------------
// Terminal
// ---------------------------------------------------------------------------

fn terminal(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    if ui.ctx().input(|input| input.modifiers.command) {
        let shift = ui.ctx().input(|input| input.modifiers.shift);
        if ui.ctx().input(|input| input.key_pressed(egui::Key::T)) {
            state.new_terminal_tab();
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::W)) {
            let active = state.terminal.active;
            state.terminal.close(active);
        }
        if shift && ui.ctx().input(|input| input.key_pressed(egui::Key::D)) {
            state.terminal.toggle_split();
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::F)) {
            ui.ctx().memory_mut(|memory| memory.request_focus(egui::Id::new("dev-search")));
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::L)) {
            if let Some(tab) = state.terminal.tab_mut(state.terminal.active) {
                tab.lines.clear();
            }
        }
        if ui.ctx().input(|input| input.key_pressed(egui::Key::Tab)) {
            state.terminal.next();
        }
    }

    let p = ui.painter().clone();
    let mut y = area.top();

    let tabs = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 30.0));
    let mut x = tabs.left();
    let ids: Vec<(u64, String, bool)> = state.terminal.tabs.iter().map(|tab| (tab.id, tab.title.clone(), tab.running)).collect();
    for (id, title, running) in ids.iter().take(6) {
        let width = 132.0;
        let rect = Rect::from_min_size(Pos2::new(x, tabs.top()), Vec2::new(width, 26.0));
        let selected = state.terminal.active == *id;
        p.rect_filled(rect, theme.radii().component("control"), if selected { theme.colors.surface(3) } else { theme.colors.surface(1) });
        if selected {
            p.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), rect.bottom() - 2.0), Vec2::new(rect.width(), 2.0)), 1.0, theme.colors.accent());
        }
        p.circle_filled(Pos2::new(rect.left() + 12.0, rect.center().y), 3.0, if *running { theme.colors.success() } else { theme.colors.text_tertiary() });
        p.text(Pos2::new(rect.left() + 22.0, rect.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&p, title, ty.regular(ty.caption), 88.0), ty.regular(ty.caption), if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() });
        if click(ui, theme, focus, rect, &format!("dev-tab-{id}")) {
            state.terminal.active = *id;
        }
        x += width + 4.0;
    }
    let add = Rect::from_min_size(Pos2::new(x, tabs.top() + 1.0), Vec2::new(26.0, 24.0));
    if small_button(ui, theme, ty, focus, add, "+", ButtonKind::Ghost) {
        state.new_terminal_tab();
    }
    let split = Rect::from_min_size(Pos2::new(add.right() + 6.0, tabs.top() + 1.0), Vec2::new(76.0, 24.0));
    if small_button(ui, theme, ty, focus, split, if state.terminal.split.is_some() { "Unsplit" } else { "Split" }, ButtonKind::Secondary) {
        state.terminal.toggle_split();
    }
    y += 36.0;

    let controls = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 28.0));
    let mut x = controls.left();
    for profile in Profile::ALL {
        let rect = Rect::from_min_size(Pos2::new(x, controls.top()), Vec2::new(if profile == Profile::Shell { 88.0 } else { 58.0 }, 22.0));
        if chip_button(ui, theme, ty, focus, rect, &format!("dev-profile-{}", profile.label()), profile.label(), state.terminal.profile == profile) {
            state.terminal.profile = profile;
        }
        x += rect.width() + 4.0;
    }
    x += 8.0;
    for size in FontSize::ALL {
        let rect = Rect::from_min_size(Pos2::new(x, controls.top()), Vec2::new(58.0, 22.0));
        if chip_button(ui, theme, ty, focus, rect, &format!("dev-font-{}", size.label()), size.label(), state.terminal.font == size) {
            state.terminal.font = size;
        }
        x += 62.0;
    }
    let search = Rect::from_min_size(Pos2::new(controls.right() - 190.0, controls.top()), Vec2::new(190.0, 24.0));
    p.rect_filled(search, theme.radii().component("input"), theme.colors.surface(2));
    let response = ui.put(
        Rect::from_min_max(Pos2::new(search.left() + 8.0, search.top() + 4.0), Pos2::new(search.right() - 8.0, search.bottom() - 4.0)),
        egui::TextEdit::singleline(&mut state.terminal.search)
            .id(egui::Id::new("dev-search"))
            .hint_text("Search output (Ctrl+F)")
            .font(ty.regular(ty.caption))
            .frame(false)
            .desired_width(search.width() - 16.0),
    );
    if response.has_focus() {
        widgets::focus_ring(&p, theme, search);
    }
    y += 34.0;

    p.text(Pos2::new(area.left(), y + 6.0), Align2::LEFT_TOP, "Ctrl+T tab · Ctrl+W close · Ctrl+Shift+D split · Ctrl+F search", ty.regular(ty.caption), theme.colors.text_tertiary());
    p.text(Pos2::new(area.right(), y + 6.0), Align2::RIGHT_TOP, "full-screen apps use the system terminal", ty.regular(ty.caption), theme.colors.text_tertiary());
    y += 24.0;

    let panes = if let Some(split) = state.terminal.split {
        vec![state.terminal.active, split]
    } else {
        vec![state.terminal.active]
    };
    let gap = 8.0;
    let pane_w = if panes.len() == 2 { (area.width() - gap) / 2.0 } else { area.width() };
    let pane_h = area.bottom() - y - 36.0;
    for (index, id) in panes.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (pane_w + gap), y), Vec2::new(pane_w, pane_h));
        terminal_pane(state, theme, ty, ui, rect, *id, focus, index);
    }
    let _ = MAX_LINES;
}

fn terminal_pane(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, rect: Rect, id: u64, focus: &mut Focus, index: usize) {
    let p = ui.painter().clone();
    p.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    p.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, if state.terminal.active == id { theme.colors.border_strong() } else { theme.colors.border_subtle() }));

    let Some(tab) = state.terminal.tab(id).cloned() else { return };
    if click(ui, theme, focus, Rect::from_min_size(rect.min, Vec2::new(rect.width(), 26.0)), &format!("dev-pane-{id}")) {
        state.terminal.active = id;
    }
    p.text(Pos2::new(rect.left() + 10.0, rect.top() + 8.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("{} · {}", tab.title, tab.cwd.display()), ty.regular(ty.caption), rect.width() - 20.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    p.circle_filled(Pos2::new(rect.right() - 12.0, rect.top() + 13.0), 3.0, if tab.running { theme.colors.success() } else { theme.colors.text_tertiary() });

    let output = Rect::from_min_max(Pos2::new(rect.left() + 8.0, rect.top() + 26.0), Pos2::new(rect.right() - 8.0, rect.bottom() - 40.0));
    p.rect_filled(output, theme.radii().component("control"), theme.colors.surface(0));
    let font = egui::FontId::monospace(state.terminal.font.points());
    let line_h = state.terminal.font.points() + 4.0;
    let limit = ((output.height() - 12.0) / line_h).max(2.0) as usize;
    let visible: Vec<_> = state.terminal.visible(id).into_iter().rev().take(limit).rev().cloned().collect();
    for (row, line) in visible.iter().enumerate() {
        let y = output.top() + 6.0 + row as f32 * line_h;
        let color = match line.kind {
            LineKind::Command => theme.colors.accent(),
            LineKind::Error => theme.colors.danger(),
            LineKind::Notice => theme.colors.success(),
            LineKind::Output => theme.colors.text_secondary(),
        };
        if !state.terminal.search.trim().is_empty() && line.text.to_lowercase().contains(&state.terminal.search.to_lowercase()) {
            p.rect_filled(Rect::from_min_size(Pos2::new(output.left() + 4.0, y - 1.0), Vec2::new(output.width() - 8.0, line_h)), 2.0, theme.colors.accent().gamma_multiply(0.12));
        }
        p.text(Pos2::new(output.left() + 6.0, y), Align2::LEFT_TOP, widgets::ellipsis(&p, &line.text, font.clone(), output.width() - 16.0), font.clone(), color);
    }
    if visible.is_empty() {
        p.text(Pos2::new(output.left() + 8.0, output.top() + 8.0), Align2::LEFT_TOP, if state.terminal.search.trim().is_empty() { "No output yet." } else { "No line matches the search." }, ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    let mut input = tab.input.clone();
    let field = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.bottom() - 34.0), Vec2::new(rect.width() - 92.0, 26.0));
    p.rect_filled(field, theme.radii().component("input"), theme.colors.surface(2));
    let response = ui.put(
        Rect::from_min_max(Pos2::new(field.left() + 8.0, field.top() + 4.0), Pos2::new(field.right() - 8.0, field.bottom() - 4.0)),
        egui::TextEdit::singleline(&mut input)
            .id(egui::Id::new(("dev-term-input", id, index)))
            .hint_text(if tab.running { "running…" } else { "command" })
            .font(ty.mono(ty.caption))
            .frame(false)
            .desired_width(field.width() - 16.0),
    );
    if response.changed() {
        if let Some(tab) = state.terminal.tab_mut(id) {
            tab.input = input.clone();
        }
    }
    if response.has_focus() {
        widgets::focus_ring(&p, theme, field);
        if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowUp) && !i.modifiers.shift) {
            state.terminal.active = id;
            state.terminal_history(true);
        }
        if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowDown) && !i.modifiers.shift) {
            state.terminal.active = id;
            state.terminal_history(false);
        }
    }
    let enter = response.has_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter));
    let run = Rect::from_min_size(Pos2::new(rect.right() - 78.0, rect.bottom() - 34.0), Vec2::new(70.0, 26.0));
    let clicked = small_button(ui, theme, ty, focus, run, if tab.running { "Stop" } else { "Run" }, if tab.running { ButtonKind::Ghost } else { ButtonKind::Primary });
    if tab.running {
        if clicked {
            state.stop_terminal();
        }
    } else if clicked || enter {
        state.run_terminal(id);
        ui.ctx().memory_mut(|memory| memory.request_focus(egui::Id::new(("dev-term-input", id, index))));
    }
}

// ---------------------------------------------------------------------------
// Assistant
// ---------------------------------------------------------------------------

fn assistant(state: &mut Dev, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 700.0, "dev-assistant", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let access = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 78.0));
        card(&p, theme, access);
        p.text(Pos2::new(access.left() + 14.0, access.top() + 10.0), Align2::LEFT_TOP, "PROJECT READ ACCESS", ty.medium(ty.caption), theme.colors.text_tertiary());
        if let Some(project) = state.selected_project() {
            p.text(Pos2::new(access.left() + 14.0, access.top() + 28.0), Align2::LEFT_TOP, format!("{} · {}", project.name, if project.ai_access { "Aether may read manifests, file names and build output" } else { "Aether has no access" }), ty.regular(ty.meta), theme.colors.text_secondary());
            let sw_rect = Rect::from_min_size(Pos2::new(access.right() - 50.0, access.top() + 12.0), Vec2::new(36.0, 20.0));
            let sw = widgets::put(ui, sw_rect, |ui| widgets::switch(ui, theme, focus, project.ai_access, "dev-ai-assistant"));
            if widgets::activated(ui.ctx(), &sw, focus.visible && focus.ring == Some(sw_rect)) {
                state.toggle_ai_access();
            }
        } else {
            p.text(Pos2::new(access.left() + 14.0, access.top() + 32.0), Align2::LEFT_TOP, "Select a project first.", ty.regular(ty.meta), theme.colors.text_secondary());
        }
        p.text(Pos2::new(access.left() + 14.0, access.top() + 52.0), Align2::LEFT_TOP, "No file is written, no command runs and no Git change is made from this section.", ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 90.0;

        let prompts = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 58.0));
        card(&p, theme, prompts);
        p.text(Pos2::new(prompts.left() + 14.0, prompts.top() + 9.0), Align2::LEFT_TOP, "ASK ABOUT THE SELECTED PROJECT", ty.medium(ty.caption), theme.colors.text_tertiary());
        let presets = ["Explain this project", "Why did the build fail?", "Suggest a fix", "What is running?"];
        let mut x = prompts.left() + 14.0;
        for (index, preset) in presets.iter().enumerate() {
            let width = (preset.chars().count() as f32 * 6.4 + 20.0).min(180.0);
            if chip_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(x, prompts.top() + 28.0), Vec2::new(width, 22.0)), &format!("dev-preset-{index}"), preset, false) {
                state.ask_preset(preset);
            }
            x += width + 6.0;
        }
        y += 70.0;

        let field = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 34.0));
        p.rect_filled(field, theme.radii().component("input"), theme.colors.surface(2));
        p.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
        let response = ui.put(
            Rect::from_min_max(Pos2::new(field.left() + 10.0, field.top() + 7.0), Pos2::new(field.right() - 120.0, field.bottom() - 7.0)),
            egui::TextEdit::singleline(&mut state.ai_prompt)
                .id(egui::Id::new("dev-ai-prompt"))
                .hint_text("Ask about code, a build error or an environment")
                .font(ty.regular(ty.meta))
                .frame(false)
                .desired_width(field.width() - 130.0),
        );
        if response.has_focus() {
            widgets::focus_ring(&p, theme, field);
        }
        let ask = Rect::from_min_size(Pos2::new(field.right() - 106.0, field.top() + 4.0), Vec2::new(96.0, 26.0));
        if small_button(ui, theme, ty, focus, ask, "Ask Aether", ButtonKind::Primary) {
            state.ask();
        }
        y += 46.0;

        if let Some(answer) = state.ai_answer.clone() {
            let lines = widgets::wrap_lines(&p, &answer, ty.regular(ty.meta), area.width() - 30.0);
            let height = 44.0 + lines.len() as f32 * 17.0;
            let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), height));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, "AETHER", ty.medium(ty.caption), theme.colors.accent());
            p.text(Pos2::new(rect.right() - 14.0, rect.top() + 10.0), Align2::RIGHT_TOP, "read-only", ty.regular(ty.caption), theme.colors.text_tertiary());
            for (index, line) in lines.iter().enumerate() {
                p.text(Pos2::new(rect.left() + 14.0, rect.top() + 30.0 + index as f32 * 17.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
            }
            y += height + 12.0;
        }

        if let Some(diagnosis) = state.diagnosis.clone() {
            let mut height = 44.0;
            height += diagnosis.evidence.len() as f32 * 16.0;
            height += diagnosis.fix.len() as f32 * 16.0 + 22.0;
            let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), height));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, "BUILD DIAGNOSIS", ty.medium(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 28.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &diagnosis.headline, ty.medium(ty.meta), rect.width() - 28.0), ty.medium(ty.meta), theme.colors.text_primary());
            let mut row = rect.top() + 48.0;
            for line in diagnosis.evidence.iter().take(4) {
                p.text(Pos2::new(rect.left() + 14.0, row), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("· {line}"), ty.mono(ty.caption), rect.width() - 28.0), ty.mono(ty.caption), theme.colors.danger());
                row += 16.0;
            }
            row += 4.0;
            for line in diagnosis.fix.iter().take(3) {
                p.text(Pos2::new(rect.left() + 14.0, row), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("→ {line}"), ty.regular(ty.caption), rect.width() - 28.0), ty.regular(ty.caption), theme.colors.text_secondary());
                row += 16.0;
            }
            y += height + 12.0;
        }

        let checks = state.checks.clone();
        let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 36.0 + checks.len() as f32 * 28.0));
        card(&p, theme, rect);
        p.text(Pos2::new(rect.left() + 14.0, rect.top() + 9.0), Align2::LEFT_TOP, "READINESS", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, check) in checks.iter().enumerate() {
            let row = rect.top() + 32.0 + index as f32 * 28.0;
            p.circle_filled(Pos2::new(rect.left() + 16.0, row + 6.0), 3.0, if check.status == CheckStatus::Pass { theme.colors.success() } else { theme.colors.warning() });
            p.text(Pos2::new(rect.left() + 28.0, row), Align2::LEFT_TOP, check.label.clone(), ty.regular(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(rect.left() + 176.0, row), Align2::LEFT_TOP, widgets::ellipsis(&p, &check.detail, ty.regular(ty.caption), rect.width() - 192.0), ty.regular(ty.caption), theme.colors.text_tertiary());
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

fn activity_color(theme: &Theme, status: ActivityStatus) -> egui::Color32 {
    match status {
        ActivityStatus::Running => theme.colors.accent(),
        ActivityStatus::Passed => theme.colors.success(),
        ActivityStatus::Failed => theme.colors.danger(),
        ActivityStatus::Stopped => theme.colors.text_tertiary(),
    }
}

#[allow(dead_code)]
fn _activity(_: &Activity) {}
