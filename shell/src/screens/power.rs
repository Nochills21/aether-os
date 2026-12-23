//! Aether Power: the four profiles, the battery as it actually reports itself,
//! and the hardware controls Linux already exposes.
//!
//! Readings come from the engine in `power.rs`. Watts are shown only when the
//! battery reports them; health only when design capacity exists. Profile and
//! brightness changes are one short command, while suspend, a background CPU
//! cap and Maximum Performance ask first.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::power::{AppPolicy, ChargeState, JobStatus, Power, Profile, Sample, Section, Severity, Source};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(
    power: &mut Power,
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

    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 26.0),
        Align2::LEFT_TOP,
        "Aether Power",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 48.0),
        Align2::LEFT_TOP,
        if power.loaded { power.source.label() } else { "reading this machine".into() },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let active = power.section;
    let mut y = sidebar.top() + 84.0;
    painter.text(
        Pos2::new(sidebar.left() + 18.0, y),
        Align2::LEFT_TOP,
        "POWER",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 22.0;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 32.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("power-nav", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let selected = *section == active;
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        if selected {
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(row.left() + 2.0, row.top() + 5.0), Vec2::new(2.5, 20.0)),
                theme.radii().xs,
                theme.colors.accent(),
            );
        }
        painter.text(
            Pos2::new(row.left() + 16.0, row.center().y),
            Align2::LEFT_CENTER,
            section.label(),
            ty.regular(ty.body),
            if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        let (badge, tone) = match section {
            Section::Battery => (
                power.battery.percent.map(|percent| format!("{percent:.0}")).unwrap_or_else(|| "—".into()),
                theme.colors.text_secondary(),
            ),
            Section::Optimize => (power.hints.len().to_string(), theme.colors.text_secondary()),
            Section::Performance => (String::new(), theme.colors.text_secondary()),
            Section::Overview => (String::new(), theme.colors.text_secondary()),
        };
        if !badge.is_empty() {
            let chip = Rect::from_min_size(Pos2::new(row.right() - 38.0, row.center().y - 8.0), Vec2::new(30.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
            painter.text(chip.center(), Align2::CENTER_CENTER, badge, ty.regular(ty.caption), tone);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            power.section = *section;
            power.notice = None;
        }
    }

    // Honesty footer: where the numbers come from, and what Aether will not do.
    let foot = Rect::from_min_size(
        Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 118.0),
        Vec2::new(sidebar_w - 24.0, 106.0),
    );
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(1));
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 12.0),
        Align2::LEFT_TOP,
        "Power source",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 28.0),
        Align2::LEFT_TOP,
        if power.support.power_profiles_daemon { "power-profiles-daemon" } else { "no profile service" },
        ty.regular(ty.meta),
        theme.colors.text_primary(),
    );
    for (index, line) in ["Read-only by default.", "Changes ask first.", "Firmware limits apply."].iter().enumerate() {
        painter.text(
            Pos2::new(foot.left() + 12.0, foot.top() + 50.0 + index as f32 * 16.0),
            Align2::LEFT_TOP,
            *line,
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 16.0));
    let mut top = content.top();
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    let source_chip = Rect::from_min_size(Pos2::new(content.right() - 168.0, top - 2.0), Vec2::new(72.0, 28.0));
    let source_color = match power.source {
        Source::Ac => theme.colors.success(),
        Source::Battery => theme.colors.accent(),
        Source::Unknown => theme.colors.text_tertiary(),
    };
    painter.rect_filled(source_chip, theme.radii().component("control"), theme.colors.surface(2));
    painter.text(source_chip.center(), Align2::CENTER_CENTER, power.source.short(), ty.medium(ty.caption), source_color);
    let refresh = Rect::from_min_size(Pos2::new(content.right() - 88.0, top - 2.0), Vec2::new(88.0, 28.0));
    if small_button(ui, theme, ty, focus, refresh, "Rescan", ButtonKind::Secondary) {
        cmds.push(Cmd::PowerRefresh);
    }
    top += 30.0;
    let intro = match active {
        Section::Overview => "How much charge is left, what is drawing it, and the profile in force.",
        Section::Battery => "The battery as it reports itself: charge, draw, health and history.",
        Section::Performance => "The controls the kernel exposes, and where Aether deliberately stops.",
        Section::Optimize => "What is using power in the background, and what Aether would change.",
    };
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, intro, ty.regular(ty.body), theme.colors.text_secondary());
    top += 28.0;

    if power.job.is_some() {
        let banner = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 42.0));
        card(&painter, theme, banner);
        let job = power.job.as_ref().unwrap();
        let (title, color) = match &job.status {
            JobStatus::Running => (format!("{} · working", job.name), theme.colors.text_primary()),
            JobStatus::Done => (format!("{} · done", job.name), theme.colors.success()),
            JobStatus::Failed(error) => (format!("{} · {error}", job.name), theme.colors.danger()),
            JobStatus::Cancelled => (format!("{} · cancelled", job.name), theme.colors.warning()),
        };
        painter.text(
            Pos2::new(banner.left() + 14.0, banner.top() + 7.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, &title, ty.regular(ty.meta), banner.width() - 40.0),
            ty.regular(ty.meta),
            color,
        );
        let bar = Rect::from_min_size(Pos2::new(banner.left() + 14.0, banner.bottom() - 13.0), Vec2::new(banner.width() - 150.0, 4.0));
        painter.rect_filled(bar, theme.radii().xs, theme.colors.surface(3));
        painter.rect_filled(
            Rect::from_min_size(bar.min, Vec2::new(bar.width() * job.progress.clamp(0.0, 1.0), bar.height())),
            theme.radii().xs,
            theme.colors.accent(),
        );
        top = banner.bottom() + 12.0;
    }

    if let Some(notice) = &power.notice {
        painter.text(
            Pos2::new(content.left(), top),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, notice, ty.regular(ty.meta), content.width() - 10.0),
            ty.regular(ty.meta),
            theme.colors.warning(),
        );
        top += 26.0;
    }

    match active {
        Section::Overview => overview(power, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Battery => battery(power, theme, ty, ui, content, top, focus, cmds),
        Section::Performance => performance(power, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Optimize => optimize(power, theme, ty, ui, &painter, content, top, focus, cmds),
    }
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(
    power: &mut Power,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 650.0, "power-overview", |ui, origin, area| {
        let p = ui.painter().clone();
        let gap = 10.0;
        let card_w = (area.width() - gap * 3.0) / 4.0;
        let remaining = power.battery.remaining_label();
        let stats = [
            ("Battery", power.battery.percent_label(), power.battery.state.map(|state| state.label()).unwrap_or("no battery").to_string(), theme.colors.text_primary()),
            (
                "Time left",
                if power.source == Source::Ac { "on AC".into() } else { remaining },
                power.remaining_quality().label().to_string(),
                theme.colors.text_primary(),
            ),
            (if power.battery.state == Some(ChargeState::Charging) { "Charge rate" } else { "Draw" }, power.battery.watts_label(), power.energy_quality().label().to_string(), theme.colors.text_primary()),
            ("Profile", power.profile.label().to_string(), if power.auto_switch { "auto switch on".into() } else { "set by hand".into() }, theme.colors.accent()),
        ];
        let mut y = origin.y;
        for (index, (label, value, note, color)) in stats.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (card_w + gap), y), Vec2::new(card_w, 82.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 11.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(
                Pos2::new(rect.left() + 12.0, rect.top() + 29.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, value, ty.semibold(theme.typ().heading), rect.width() - 22.0),
                ty.semibold(theme.typ().heading),
                *color,
            );
            p.text(
                Pos2::new(rect.left() + 12.0, rect.bottom() - 23.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, note, ty.regular(ty.caption), rect.width() - 24.0),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += 94.0;

        // Battery graph: charge from the samples this session collected.
        let graph_card = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 112.0));
        card(&p, theme, graph_card);
        p.text(Pos2::new(graph_card.left() + 14.0, graph_card.top() + 10.0), Align2::LEFT_TOP, "CHARGE THIS SESSION", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(graph_card.right() - 14.0, graph_card.top() + 10.0),
            Align2::RIGHT_TOP,
            format!("{} samples · {}", power.history.len(), if power.loaded { "10 s cadence" } else { "reading" }),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let plot = Rect::from_min_max(Pos2::new(graph_card.left() + 14.0, graph_card.top() + 32.0), Pos2::new(graph_card.right() - 14.0, graph_card.bottom() - 22.0));
        sparkline(&p, theme, ty, plot, &power.history);
        if let (Some(first), Some(last)) = (power.history.first(), power.history.last()) {
            p.text(Pos2::new(plot.left(), plot.bottom() + 4.0), Align2::LEFT_TOP, &first.at, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(
                Pos2::new(plot.right(), plot.bottom() + 4.0),
                Align2::RIGHT_TOP,
                format!("{} · {:.0}%", last.at, last.percent),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += 124.0;

        // Profiles.
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "POWER PROFILE", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        let profile_w = (area.width() - 24.0) / 4.0;
        for (index, profile) in Profile::ALL.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (profile_w + 8.0), y), Vec2::new(profile_w, 52.0));
            let selected = power.profile == *profile;
            p.rect_filled(rect, theme.radii().component("card"), if selected { theme.colors.accent().gamma_multiply(0.16) } else { theme.colors.surface(1) });
            p.rect_stroke(
                rect,
                theme.radii().component("card"),
                Stroke::new(1.0, if selected { theme.colors.accent().gamma_multiply(0.7) } else { theme.colors.border_subtle() }),
            );
            p.text(
                Pos2::new(rect.left() + 10.0, rect.top() + 9.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, profile.label(), ty.medium(ty.meta), rect.width() - 18.0),
                ty.medium(ty.meta),
                if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
            );
            let note = if selected { "current" } else if profile.needs_confirmation() { "asks first" } else { "switch" };
            p.text(Pos2::new(rect.left() + 10.0, rect.bottom() - 20.0), Align2::LEFT_TOP, note, ty.regular(ty.caption), theme.colors.text_tertiary());
            let response = ui.interact(rect, egui::Id::new(("power-profile", index)), Sense::click());
            let focused = focus.register(response.id, rect);
            if response.hovered() {
                p.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_strong()));
            }
            if focused {
                widgets::focus_ring(&p, theme, rect);
            }
            if widgets::activated(ui.ctx(), &response, focused) && !selected {
                cmds.push(Cmd::PowerProfile(*profile));
            }
        }
        y += 60.0;
        p.text(
            Pos2::new(area.left(), y),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, power.profile.detail(), ty.regular(ty.caption), area.width()),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        y += 20.0;

        // Automatic switching: what happens when the charger comes and goes.
        let auto = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 38.0));
        card(&p, theme, auto);
        p.text(
            Pos2::new(auto.left() + 12.0, auto.top() + 6.0),
            Align2::LEFT_TOP,
            "AUTOMATIC SWITCHING",
            ty.medium(ty.caption),
            theme.colors.text_tertiary(),
        );
        p.text(
            Pos2::new(auto.left() + 12.0, auto.top() + 21.0),
            Align2::LEFT_TOP,
            if power.auto_switch { "Follows the charger; the pair below applies on change." } else { "Off: the profile stays where you set it." },
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let toggle = Rect::from_min_size(Pos2::new(auto.right() - 326.0, auto.center().y - 13.0), Vec2::new(78.0, 26.0));
        if small_button(ui, theme, ty, focus, toggle, if power.auto_switch { "On" } else { "Off" }, ButtonKind::Ghost) {
            cmds.push(Cmd::PowerAutoSwitch(!power.auto_switch));
        }
        let ac = Rect::from_min_size(Pos2::new(auto.right() - 242.0, auto.center().y - 13.0), Vec2::new(110.0, 26.0));
        if small_button(ui, theme, ty, focus, ac, &format!("AC: {}", power.ac_profile.label()), ButtonKind::Ghost) {
            cmds.push(Cmd::PowerAcProfile);
        }
        let battery = Rect::from_min_size(Pos2::new(auto.right() - 126.0, auto.center().y - 13.0), Vec2::new(118.0, 26.0));
        if small_button(ui, theme, ty, focus, battery, &format!("Batt: {}", power.battery_profile.label()), ButtonKind::Ghost) {
            cmds.push(Cmd::PowerBatteryProfile);
        }
        y += 46.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "WHAT NEEDS ATTENTION", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        if power.hints.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 52.0));
            card(&p, theme, empty);
            p.circle_filled(Pos2::new(empty.left() + 18.0, empty.center().y), 3.5, theme.colors.success());
            p.text(Pos2::new(empty.left() + 32.0, empty.center().y), Align2::LEFT_CENTER, "Nothing is draining this machine abnormally.", ty.regular(ty.meta), theme.colors.text_primary());
            y += 62.0;
        } else {
            for hint in power.hints.iter().take(2) {
                let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 58.0));
                card(&p, theme, rect);
                p.circle_filled(Pos2::new(rect.left() + 16.0, rect.top() + 17.0), 3.5, severity_color(theme, hint.severity));
                p.text(Pos2::new(rect.left() + 30.0, rect.top() + 9.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &hint.title, ty.medium(ty.meta), rect.width() - 150.0), ty.medium(ty.meta), theme.colors.text_primary());
                for (index, line) in widgets::wrap_lines(&p, &hint.body, ty.regular(ty.caption), rect.width() - 46.0).into_iter().take(2).enumerate() {
                    p.text(Pos2::new(rect.left() + 30.0, rect.top() + 27.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
                }
                p.text(Pos2::new(rect.right() - 12.0, rect.top() + 9.0), Align2::RIGHT_TOP, hint.quality.label(), ty.regular(ty.caption), theme.colors.text_tertiary());
                y += 66.0;
            }
        }

        let (headline, body_text) = power.advice();
        let ai = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 76.0));
        card(&p, theme, ai);
        p.text(Pos2::new(ai.left() + 14.0, ai.top() + 10.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(ai.left() + 84.0, ai.top() + 10.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &headline, ty.medium(ty.meta), ai.width() - 110.0), ty.medium(ty.meta), theme.colors.text_primary());
        for (index, line) in widgets::wrap_lines(&p, &body_text, ty.regular(ty.caption), ai.width() - 30.0).into_iter().take(2).enumerate() {
            p.text(Pos2::new(ai.left() + 14.0, ai.top() + 30.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        let plan = Rect::from_min_size(Pos2::new(ai.right() - 132.0, ai.bottom() - 30.0), Vec2::new(120.0, 24.0));
        if small_button(ui, theme, ty, focus, plan, "Plan a trip…", ButtonKind::Ghost) {
            cmds.push(Cmd::PowerPlanTrip);
        }
    });
}

// ---------------------------------------------------------------------------
// Battery
// ---------------------------------------------------------------------------

fn battery(power: &mut Power, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 640.0, "power-battery", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;

        let hero = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 112.0));
        card(&p, theme, hero);
        p.text(Pos2::new(hero.left() + 16.0, hero.top() + 14.0), Align2::LEFT_TOP, power.battery.percent_label(), ty.semibold(theme.typ().display), theme.colors.text_primary());
        p.text(
            Pos2::new(hero.left() + 16.0, hero.bottom() - 22.0),
            Align2::LEFT_TOP,
            power.battery.state.map(|state| state.label()).unwrap_or("No battery is reported"),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let columns = [
            ("Time left", power.battery.remaining_label(), power.remaining_quality().label().to_string()),
            (if power.battery.state == Some(ChargeState::Charging) { "Charge rate" } else { "Draw" }, power.battery.watts_label(), power.energy_quality().label().to_string()),
            ("Voltage", power.battery.voltage.map(|volts| format!("{volts:.1} V")).unwrap_or_else(|| "not reported".into()), if power.battery.voltage.is_some() { "measured".to_string() } else { "not available".to_string() }),
            ("Cycles", power.battery.cycles.map(|cycles| cycles.to_string()).unwrap_or_else(|| "not reported".into()), if power.battery.cycles.is_some() { "measured".to_string() } else { "not available".to_string() }),
        ];
        let col_w = (hero.width() - 180.0) / 4.0;
        for (index, (label, value, note)) in columns.iter().enumerate() {
            let x = hero.left() + 180.0 + index as f32 * col_w;
            p.text(Pos2::new(x, hero.top() + 16.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(x, hero.top() + 34.0), Align2::LEFT_TOP, widgets::ellipsis(&p, value, ty.medium(ty.body), col_w - 8.0), ty.medium(ty.body), theme.colors.text_primary());
            p.text(Pos2::new(x, hero.top() + 56.0), Align2::LEFT_TOP, note.as_str(), ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 124.0;

        // Health, or a plain statement that the battery does not expose it.
        let health = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 74.0));
        card(&p, theme, health);
        p.text(Pos2::new(health.left() + 14.0, health.top() + 10.0), Align2::LEFT_TOP, "BATTERY HEALTH", ty.medium(ty.caption), theme.colors.text_tertiary());
        match power.battery.health_percent {
            Some(percent) => {
                p.text(Pos2::new(health.left() + 14.0, health.top() + 28.0), Align2::LEFT_TOP, format!("{percent:.0}%"), ty.semibold(theme.typ().heading), if percent < 70.0 { theme.colors.warning() } else { theme.colors.text_primary() });
                let bar = Rect::from_min_max(Pos2::new(health.left() + 80.0, health.top() + 36.0), Pos2::new(health.right() - 16.0, health.top() + 44.0));
                p.rect_filled(bar, theme.radii().xs, theme.colors.surface(3));
                p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * (percent / 100.0).clamp(0.0, 1.0), bar.height())), theme.radii().xs, if percent < 70.0 { theme.colors.warning() } else { theme.colors.success() });
                p.text(
                    Pos2::new(health.left() + 14.0, health.top() + 50.0),
                    Align2::LEFT_TOP,
                    "Full charge over design capacity, as the battery reports it. Ageing is normal; it is not a fault.",
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
            None => {
                p.text(
                    Pos2::new(health.left() + 14.0, health.top() + 30.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(&p, if power.battery.note.is_empty() { "This battery does not expose design capacity, so health is not reported." } else { &power.battery.note }, ty.regular(ty.meta), health.width() - 28.0),
                    ty.regular(ty.meta),
                    theme.colors.text_secondary(),
                );
                p.text(
                    Pos2::new(health.left() + 14.0, health.top() + 52.0),
                    Align2::LEFT_TOP,
                    "Aether does not invent a health number when the hardware does not provide one.",
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
        }
        y += 86.0;

        // The larger graph.
        let graph = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 118.0));
        card(&p, theme, graph);
        p.text(Pos2::new(graph.left() + 14.0, graph.top() + 10.0), Align2::LEFT_TOP, "DISCHARGE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(graph.right() - 14.0, graph.top() + 10.0),
            Align2::RIGHT_TOP,
            format!("{} samples", power.history.len()),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let plot = Rect::from_min_max(Pos2::new(graph.left() + 14.0, graph.top() + 32.0), Pos2::new(graph.right() - 14.0, graph.bottom() - 10.0));
        sparkline(&p, theme, ty, plot, &power.history);
        y += 130.0;

        // Low battery rules.
        let low = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 96.0));
        card(&p, theme, low);
        p.text(Pos2::new(low.left() + 14.0, low.top() + 10.0), Align2::LEFT_TOP, "LOW BATTERY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(low.left() + 14.0, low.top() + 28.0),
            Align2::LEFT_TOP,
            format!("Warn below {}% · critical at {}%", power.low_threshold, power.critical_threshold),
            ty.regular(ty.meta),
            theme.colors.text_primary(),
        );
        for (index, value) in [10u8, 15, 20, 25, 30, 40].iter().enumerate() {
            let chip = Rect::from_min_size(Pos2::new(low.left() + 14.0 + index as f32 * 46.0, low.top() + 52.0), Vec2::new(40.0, 24.0));
            let selected = power.low_threshold == *value;
            p.rect_filled(chip, theme.radii().component("control"), if selected { theme.colors.accent().gamma_multiply(0.22) } else { theme.colors.surface(2) });
            p.text(chip.center(), Align2::CENTER_CENTER, format!("{value}%"), ty.regular(ty.caption), if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() });
            let response = ui.interact(chip, egui::Id::new(("power-threshold", value)), Sense::click());
            let focused = focus.register(response.id, chip);
            if focused {
                widgets::focus_ring(&p, theme, chip);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                cmds.push(Cmd::PowerThreshold(*value));
            }
        }
        let dim = Rect::from_min_size(Pos2::new(low.right() - 214.0, low.top() + 50.0), Vec2::new(96.0, 26.0));
        if small_button(ui, theme, ty, focus, dim, if power.auto_dim { "Dimming on" } else { "Dimming off" }, ButtonKind::Secondary) {
            cmds.push(Cmd::PowerToggleDim(!power.auto_dim));
        }
        p.text(
            Pos2::new(low.right() - 108.0, low.center().y + 8.0),
            Align2::LEFT_CENTER,
            format!("dims to {}%", power.dim_target),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 108.0;

        // Recent samples.
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "BATTERY HISTORY", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        if power.history.is_empty() {
            p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "No reading has been taken yet.", ty.regular(ty.meta), theme.colors.text_secondary());
        } else {
            for sample in power.history.iter().rev().take(6) {
                let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 24.0));
                p.text(Pos2::new(row.left() + 2.0, row.center().y), Align2::LEFT_CENTER, &sample.at, ty.regular(ty.caption), theme.colors.text_secondary());
                p.text(Pos2::new(row.left() + 120.0, row.center().y), Align2::LEFT_CENTER, format!("{:.0}%", sample.percent), ty.mono(ty.caption), theme.colors.text_primary());
                p.text(
                    Pos2::new(row.right(), row.center().y),
                    Align2::RIGHT_CENTER,
                    sample.watts.map(|watts| format!("{watts:.1} W")).unwrap_or_else(|| "draw not reported".into()),
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
                y += 26.0;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Performance
// ---------------------------------------------------------------------------

fn performance(
    power: &mut Power,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 500.0, "power-performance", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;

        let cpu = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 94.0));
        card(&p, theme, cpu);
        p.text(Pos2::new(cpu.left() + 14.0, cpu.top() + 10.0), Align2::LEFT_TOP, "PROCESSOR", ty.medium(ty.caption), theme.colors.text_tertiary());
        let cells = [
            ("Governor", if power.cpu.governor.is_empty() { "not exposed".into() } else { power.cpu.governor.clone() }, theme.colors.text_primary()),
            ("Energy preference", power.cpu.epp.clone().unwrap_or_else(|| "not exposed".into()), theme.colors.text_primary()),
            (
                "Clock",
                match (power.cpu.cur_mhz, power.cpu.max_mhz) {
                    (Some(cur), Some(max)) => format!("{cur} / {max} MHz"),
                    _ => "not exposed".into(),
                },
                theme.colors.text_primary(),
            ),
            (
                "Package",
                power.cpu.package_c.map(|celsius| format!("{celsius:.0} °C")).unwrap_or_else(|| "no sensor".into()),
                if power.cpu.package_c.is_some_and(|c| c >= 85.0) { theme.colors.warning() } else { theme.colors.text_primary() },
            ),
        ];
        let cell_w = (cpu.width() - 28.0) / 4.0;
        for (index, (label, value, color)) in cells.iter().enumerate() {
            let x = cpu.left() + 14.0 + index as f32 * cell_w;
            p.text(Pos2::new(x, cpu.top() + 30.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(x, cpu.top() + 47.0), Align2::LEFT_TOP, widgets::ellipsis(&p, value, ty.mono(ty.meta), cell_w - 8.0), ty.mono(ty.meta), *color);
        }
        p.text(
            Pos2::new(cpu.left() + 14.0, cpu.bottom() - 22.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(
                &p,
                &format!(
                    "Governors available: {}. Profiles change this through the power service, never by writing sysfs from Aether.",
                    if power.cpu.governors.is_empty() { "none reported".to_string() } else { power.cpu.governors.join(", ") }
                ),
                ty.regular(ty.caption),
                cpu.width() - 28.0,
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 106.0;

        let display = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 92.0));
        card(&p, theme, display);
        p.text(Pos2::new(display.left() + 14.0, display.top() + 10.0), Align2::LEFT_TOP, "DISPLAY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(display.left() + 14.0, display.top() + 30.0),
            Align2::LEFT_TOP,
            power.display.brightness_percent().map(|percent| format!("{percent:.0}%")).unwrap_or_else(|| "not exposed".into()),
            ty.semibold(theme.typ().heading),
            theme.colors.text_primary(),
        );
        p.text(
            Pos2::new(display.left() + 14.0, display.top() + 60.0),
            Align2::LEFT_TOP,
            match (power.display.backlight.as_deref(), power.display.refresh_hz) {
                (Some(name), Some(hz)) => format!("{name} · {hz} Hz panel · the display service owns the mode"),
                (Some(name), None) => format!("{name} · refresh rate not reported"),
                (None, Some(hz)) => format!("{hz} Hz panel · no backlight class here"),
                (None, None) => "Brightness and refresh rate can't be read on this screen.".to_string(),
            },
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if power.support.brightnessctl || power.support.sysfs_backlight {
            for (index, step) in [20u8, 40, 60, 80, 100].iter().enumerate() {
                let chip = Rect::from_min_size(Pos2::new(display.right() - 250.0 + index as f32 * 46.0, display.top() + 26.0), Vec2::new(40.0, 24.0));
                p.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
                p.text(chip.center(), Align2::CENTER_CENTER, format!("{step}%"), ty.regular(ty.caption), theme.colors.text_secondary());
                let response = ui.interact(chip, egui::Id::new(("power-brightness", step)), Sense::click());
                let focused = focus.register(response.id, chip);
                if focused {
                    widgets::focus_ring(&p, theme, chip);
                }
                if widgets::activated(ui.ctx(), &response, focused) {
                    cmds.push(Cmd::PowerBrightness(*step));
                }
            }
        } else {
            p.text(
                Pos2::new(display.right() - 240.0, display.top() + 38.0),
                Align2::LEFT_CENTER,
                "No writable backlight device",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += 104.0;

        let gpu = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 70.0));
        card(&p, theme, gpu);
        p.text(Pos2::new(gpu.left() + 14.0, gpu.top() + 10.0), Align2::LEFT_TOP, "GRAPHICS POWER", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(gpu.left() + 14.0, gpu.top() + 30.0),
            Align2::LEFT_TOP,
            if power.gpu.driver.is_empty() { "No GPU power state is exposed".to_string() } else { format!("{} · runtime {}", power.gpu.driver, if power.gpu.runtime.is_empty() { "unknown" } else { &power.gpu.runtime }) },
            ty.regular(ty.meta),
            theme.colors.text_primary(),
        );
        p.text(
            Pos2::new(gpu.left() + 14.0, gpu.top() + 48.0),
            Align2::LEFT_TOP,
            format!(
                "{} Aether leaves GPU power to the driver: overriding it is how a machine becomes unstable.",
                power.gpu.level.as_deref().map(|level| format!("Level: {level}.")).unwrap_or_default()
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 82.0;

        let thermal = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 34.0 + power.thermals.len() as f32 * 24.0));
        card(&p, theme, thermal);
        p.text(Pos2::new(thermal.left() + 14.0, thermal.top() + 10.0), Align2::LEFT_TOP, "THERMALS", ty.medium(ty.caption), theme.colors.text_tertiary());
        if power.thermals.is_empty() {
            p.text(Pos2::new(thermal.left() + 14.0, thermal.top() + 32.0), Align2::LEFT_TOP, "No thermal sensor is exposed by this machine.", ty.regular(ty.caption), theme.colors.text_secondary());
        } else {
            for (index, sensor) in power.thermals.iter().enumerate() {
                let row = thermal.top() + 32.0 + index as f32 * 24.0;
                p.text(Pos2::new(thermal.left() + 14.0, row), Align2::LEFT_TOP, widgets::ellipsis(&p, &sensor.label, ty.regular(ty.caption), thermal.width() - 120.0), ty.regular(ty.caption), theme.colors.text_secondary());
                p.text(
                    Pos2::new(thermal.right() - 14.0, row),
                    Align2::RIGHT_TOP,
                    format!("{:.0} °C", sensor.celsius),
                    ty.mono(ty.caption),
                    if sensor.celsius >= 85.0 { theme.colors.warning() } else { theme.colors.text_primary() },
                );
            }
        }
        y += thermal.height() + 12.0;

        let suspend = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0));
        card(&p, theme, suspend);
        p.text(Pos2::new(suspend.left() + 14.0, suspend.top() + 10.0), Align2::LEFT_TOP, "SLEEP", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(suspend.left() + 14.0, suspend.top() + 30.0),
            Align2::LEFT_TOP,
            if power.support.systemd { "Suspend stops every process until you wake the machine; Aether asks first." } else { "systemd is not managing this system, so suspend is not offered." },
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let sleep = Rect::from_min_size(Pos2::new(suspend.right() - 118.0, suspend.center().y - 13.0), Vec2::new(106.0, 26.0));
        if small_button(ui, theme, ty, focus, sleep, "Suspend…", ButtonKind::Secondary) {
            cmds.push(Cmd::PowerSuspend);
        }
        let _ = painter;
    });
}

// ---------------------------------------------------------------------------
// Optimize
// ---------------------------------------------------------------------------

fn optimize(
    power: &mut Power,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 780.0, "power-optimize", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;

        // The Aether request field: a real sentence, not a preset.
        let ask = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0));
        card(&p, theme, ask);
        p.text(Pos2::new(ask.left() + 14.0, ask.top() + 9.0), Align2::LEFT_TOP, "ASK AETHER", ty.medium(ty.caption), theme.colors.text_tertiary());
        let field_rect = Rect::from_min_size(Pos2::new(ask.left() + 14.0, ask.top() + 26.0), Vec2::new(ask.width() - 128.0, 26.0));
        p.rect_filled(field_rect, theme.radii().component("control"), theme.colors.surface(2));
        p.rect_stroke(field_rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
        let text_rect = field_rect.shrink2(Vec2::new(8.0, 3.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
        let edit = child.add(
            egui::TextEdit::singleline(&mut power.request)
                .hint_text("Prepare my laptop for a long trip")
                .font(ty.regular(ty.meta))
                .frame(false)
                .desired_width(text_rect.width())
                .margin(Vec2::new(0.0, 3.0)),
        );
        if edit.has_focus() {
            widgets::focus_ring(&p, theme, field_rect);
        }
        let build = Rect::from_min_size(Pos2::new(ask.right() - 106.0, ask.top() + 26.0), Vec2::new(94.0, 26.0));
        if small_button(ui, theme, ty, focus, build, "Build plan", ButtonKind::Secondary) {
            cmds.push(Cmd::PowerPlan);
        }
        p.text(
            Pos2::new(ask.left() + 14.0, ask.bottom() - 4.0),
            Align2::LEFT_TOP,
            "Aether turns the request into steps. Nothing is applied until you approve it.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 74.0;

        if let Some(plan) = power.plan.clone() {
            let height = 86.0 + plan.steps.len() as f32 * 30.0 + 40.0;
            let card_rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), height));
            card(&p, theme, card_rect);
            p.rect_stroke(card_rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent().gamma_multiply(0.5)));
            p.text(Pos2::new(card_rect.left() + 14.0, card_rect.top() + 10.0), Align2::LEFT_TOP, "PROPOSED PLAN", ty.medium(ty.caption), theme.colors.accent());
            p.text(Pos2::new(card_rect.left() + 14.0, card_rect.top() + 28.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &plan.title, ty.medium(ty.body), card_rect.width() - 30.0), ty.medium(ty.body), theme.colors.text_primary());
            for (index, line) in widgets::wrap_lines(&p, &plan.body, ty.regular(ty.caption), card_rect.width() - 30.0).into_iter().take(2).enumerate() {
                p.text(Pos2::new(card_rect.left() + 14.0, card_rect.top() + 48.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
            }
            let mut step_y = card_rect.top() + 86.0;
            for step in &plan.steps {
                p.circle_filled(Pos2::new(card_rect.left() + 18.0, step_y + 8.0), 2.5, if step.command.is_some() { theme.colors.accent() } else { theme.colors.text_disabled() });
                p.text(Pos2::new(card_rect.left() + 30.0, step_y), Align2::LEFT_TOP, widgets::ellipsis(&p, &step.text, ty.regular(ty.caption), card_rect.width() - 44.0), ty.regular(ty.caption), theme.colors.text_secondary());
                if let Some(command) = step.command {
                    p.text(Pos2::new(card_rect.right() - 14.0, step_y), Align2::RIGHT_TOP, command, ty.mono(ty.caption), theme.colors.text_tertiary());
                }
                step_y += 30.0;
            }
            let approve = Rect::from_min_size(Pos2::new(card_rect.right() - 220.0, card_rect.bottom() - 34.0), Vec2::new(112.0, 26.0));
            if small_button(ui, theme, ty, focus, approve, "Review & apply", ButtonKind::Primary) {
                cmds.push(Cmd::PowerPlanApply);
            }
            let dismiss = Rect::from_min_size(Pos2::new(card_rect.right() - 102.0, card_rect.bottom() - 34.0), Vec2::new(88.0, 26.0));
            if small_button(ui, theme, ty, focus, dismiss, "Dismiss", ButtonKind::Ghost) {
                cmds.push(Cmd::PowerPlanDismiss);
            }
            y += height + 14.0;
        }

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "BACKGROUND ACTIVITY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(area.right(), y),
            Align2::RIGHT_TOP,
            "CPU share measured · power cost estimated",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 20.0;
        if power.apps.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 48.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.center().y), Align2::LEFT_CENTER, "Nothing is above a measurable share of the processor.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 58.0;
        } else {
            for (index, app) in power.apps.iter().take(6).enumerate() {
                let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 38.0));
                card(&p, theme, row);
                p.text(Pos2::new(row.left() + 12.0, row.top() + 5.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &app.name, ty.medium(ty.meta), row.width() - 250.0), ty.medium(ty.meta), theme.colors.text_primary());
                p.text(
                    Pos2::new(row.left() + 12.0, row.top() + 22.0),
                    Align2::LEFT_TOP,
                    format!("{:.1}% CPU · {:.1}% memory · {}", app.cpu, app.mem, app.policy.label()),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                let toggle = Rect::from_min_size(Pos2::new(row.right() - 138.0, row.center().y - 12.0), Vec2::new(126.0, 24.0));
                let label = if app.policy == AppPolicy::Allow { "Pause on battery" } else { "Run normally" };
                if small_button(ui, theme, ty, focus, toggle, label, ButtonKind::Ghost) {
                    cmds.push(Cmd::PowerAppPolicy(index));
                }
                y += 46.0;
            }
        }

        y += 6.0;
        let cap = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 88.0));
        card(&p, theme, cap);
        p.text(Pos2::new(cap.left() + 14.0, cap.top() + 10.0), Align2::LEFT_TOP, "BACKGROUND LIMIT", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(cap.left() + 14.0, cap.top() + 30.0),
            Align2::LEFT_TOP,
            match power.background_limit {
                Some(percent) => format!("Session background work is capped at {percent}% of one CPU right now."),
                None => "No cap is applied. A cap keeps indexing and updates from taking the whole machine.".into(),
            },
            ty.regular(ty.meta),
            theme.colors.text_primary(),
        );
        p.text(
            Pos2::new(cap.left() + 14.0, cap.top() + 50.0),
            Align2::LEFT_TOP,
            "This changes how every application runs, so it asks before it is applied.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        for (index, percent) in [25u8, 50, 75].iter().enumerate() {
            let chip = Rect::from_min_size(Pos2::new(cap.right() - 200.0 + index as f32 * 62.0, cap.top() + 32.0), Vec2::new(56.0, 26.0));
            p.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
            p.text(chip.center(), Align2::CENTER_CENTER, format!("{percent}%"), ty.regular(ty.caption), theme.colors.text_secondary());
            let response = ui.interact(chip, egui::Id::new(("power-cap", percent)), Sense::click());
            let focused = focus.register(response.id, chip);
            if focused {
                widgets::focus_ring(&p, theme, chip);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                cmds.push(Cmd::PowerBackground(*percent));
            }
        }

        if let Some(event) = power.events.first() {
            p.text(
                Pos2::new(area.left(), cap.bottom() + 10.0),
                Align2::LEFT_TOP,
                format!("Last change: {} · {} · {}", event.action, event.detail, event.at),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        let _ = painter;
    });
}

// ---------------------------------------------------------------------------
// Drawing helpers
// ---------------------------------------------------------------------------

/// Charge over the samples this session has seen. Bars for volume, a line for
/// the trend, and no axis Aether cannot justify.
fn sparkline(painter: &egui::Painter, theme: &Theme, ty: &Type, plot: Rect, samples: &[Sample]) {
    if samples.len() < 2 {
        painter.text(
            Pos2::new(plot.left(), plot.center().y),
            Align2::LEFT_CENTER,
            "The graph fills in as the battery is read.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        return;
    }
    for fraction in [0.0, 0.5, 1.0] {
        let y = plot.top() + plot.height() * fraction;
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0, theme.colors.border_subtle().gamma_multiply(0.5)));
    }
    let count = samples.len();
    let step = plot.width() / (count.saturating_sub(1).max(1)) as f32;
    let mut points = Vec::with_capacity(count);
    for (index, sample) in samples.iter().enumerate() {
        let x = plot.left() + index as f32 * step;
        let y = plot.bottom() - plot.height() * (sample.percent / 100.0).clamp(0.0, 1.0);
        points.push(Pos2::new(x, y));
    }
    // Bars under the line give the graph body without a fill polygon over a
    // curve that may not be convex.
    let bar_w = (step * 0.42).clamp(1.5, 8.0);
    for (index, sample) in samples.iter().enumerate() {
        let x = plot.left() + index as f32 * step;
        let y = plot.bottom() - plot.height() * (sample.percent / 100.0).clamp(0.0, 1.0);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(x - bar_w / 2.0, y), Pos2::new(x + bar_w / 2.0, plot.bottom())),
            theme.radii().xs,
            theme.colors.accent().gamma_multiply(0.18),
        );
    }
    painter.add(egui::Shape::line(points, Stroke::new(1.6, theme.colors.accent())));
    let last = samples.last().unwrap();
    let label_y = plot.bottom() - plot.height() * (last.percent / 100.0).clamp(0.0, 1.0);
    painter.circle_filled(Pos2::new(plot.right(), label_y), 3.0, theme.colors.accent());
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

fn severity_color(theme: &Theme, severity: Severity) -> egui::Color32 {
    match severity {
        Severity::Urgent => theme.colors.danger(),
        Severity::Attention => theme.colors.warning(),
        Severity::Info => theme.colors.accent(),
    }
}
