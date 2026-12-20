//! Aether Recovery Center.
//!
//! One window for the whole protection story: system snapshots, independent
//! encrypted backups, updates with a recovery point, and the recovery
//! environment. Every value comes from the engine in `recovery.rs`; nothing on
//! this screen is a mock. When a foundation does not support an operation the
//! screen says so instead of pretending.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::recovery::{format_bytes, Frequency, JobStatus, Recovery, Section, TargetKind};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(
    recovery: &mut Recovery,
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

    let sidebar_w = 204.0;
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
        "Aether Recovery",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 48.0),
        Align2::LEFT_TOP,
        recovery.host.label(),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let active = recovery.section;
    let mut y = sidebar.top() + 84.0;
    painter.text(
        Pos2::new(sidebar.left() + 18.0, y),
        Align2::LEFT_TOP,
        "PROTECTION",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 22.0;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 32.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("recovery-nav", index)), Sense::click());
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
        let badge = match section {
            Section::Snapshots => recovery.snapshots.len(),
            Section::Backups => recovery.targets.len(),
            Section::Updates => recovery.updates.len(),
            _ => 0,
        };
        if badge > 0 {
            let fill = if *section == Section::Updates { theme.colors.accent() } else { theme.colors.surface(2) };
            let text = if *section == Section::Updates { theme.colors.on_accent() } else { theme.colors.text_secondary() };
            let chip = Rect::from_min_size(Pos2::new(row.right() - 32.0, row.center().y - 8.0), Vec2::new(24.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), fill);
            painter.text(chip.center(), Align2::CENTER_CENTER, badge.to_string(), ty.regular(ty.caption), text);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            recovery.section = *section;
            recovery.notice = None;
        }
    }

    // Storage and the one warning that must never be buried.
    let foot = Rect::from_min_size(
        Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 108.0),
        Vec2::new(sidebar_w - 24.0, 96.0),
    );
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(1));
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 14.0),
        Align2::LEFT_TOP,
        "Storage",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    let (free_line, total_line) = if recovery.storage.measured {
        (format!("{} free", format_bytes(recovery.storage.free)), format!("of {} on this disk", format_bytes(recovery.storage.total)))
    } else {
        ("Storage not measured".to_string(), "Snapshots share this disk".to_string())
    };
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 30.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &free_line, ty.regular(ty.meta), foot.width() - 24.0),
        ty.regular(ty.meta),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 45.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &total_line, ty.regular(ty.caption), foot.width() - 24.0),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 62.0),
        Align2::LEFT_TOP,
        "Snapshots share this disk.",
        ty.regular(ty.caption),
        theme.colors.warning(),
    );
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 78.0),
        Align2::LEFT_TOP,
        "Keep a backup on another drive too.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 16.0));
    let mut top = content.top();
    let heading = painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    // The introduction starts under the heading at any text size.
    top = (top + 30.0).max(heading.bottom() + 4.0);
    let intro = match active {
        Section::Overview => "What protects this system right now, and what still needs your attention.",
        Section::Snapshots => "Fast local undo for a bad update. A snapshot is not a backup.",
        Section::Backups => "An independent, encrypted copy of your files on another drive.",
        Section::Updates => "See what changes before it is installed. Nothing restarts on its own.",
        Section::Recovery => "Tools for a system that will not start, and the limits of automatic repair.",
    };
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, intro, ty.regular(ty.body), theme.colors.text_secondary());
    top += 28.0;

    // Job banner.
    if recovery.job.is_some() {
        let banner = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 46.0));
        painter.rect_filled(banner, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(banner, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let job = recovery.job.as_ref().unwrap();
        let (title, color) = match &job.status {
            JobStatus::Running => (format!("{} · {} · {:.0}%", job.name, job.phase, job.progress * 100.0), theme.colors.text_primary()),
            JobStatus::Done => (format!("{} · finished", job.name), theme.colors.success()),
            JobStatus::Failed(error) => (format!("{} · failed: {error}", job.name), theme.colors.danger()),
            JobStatus::Cancelled => (format!("{} · cancelled", job.name), theme.colors.warning()),
        };
        painter.text(Pos2::new(banner.left() + 14.0, banner.top() + 9.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &title, ty.regular(ty.meta), banner.width() - (if job.status == JobStatus::Running { 190.0 } else { 40.0 })), ty.regular(ty.meta), color);
        let bar = Rect::from_min_size(Pos2::new(banner.left() + 14.0, banner.bottom() - 15.0), Vec2::new(banner.width() - (if job.status == JobStatus::Running { 190.0 } else { 28.0 }), 5.0));
        painter.rect_filled(bar, theme.radii().xs, theme.colors.surface(3));
        painter.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * job.progress.clamp(0.0, 1.0), bar.height())), theme.radii().xs, if job.status == JobStatus::Failed(String::new()) { theme.colors.danger() } else { theme.colors.accent() });
        if job.status == JobStatus::Running {
            let cancel = Rect::from_center_size(Pos2::new(banner.right() - 54.0, banner.center().y), Vec2::new(84.0, 28.0));
            if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Secondary) {
                cmds.push(Cmd::RecoveryCancel);
            }
        }
        top = banner.bottom() + 14.0;
    }

    if let Some(notice) = &recovery.notice {
        let notice_rect = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 26.0));
        painter.text(
            Pos2::new(notice_rect.left(), notice_rect.top()),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, notice, ty.regular(ty.meta), notice_rect.width()),
            ty.regular(ty.meta),
            theme.colors.warning(),
        );
        top += 30.0;
    }

    match active {
        Section::Overview => overview(recovery, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Snapshots => snapshots(recovery, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Backups => backups(recovery, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Updates => updates(recovery, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Recovery => recovery_tools(recovery, theme, ty, ui, &painter, content, top, focus, cmds),
    }

    let _ = &mut recovery.draft_path;
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

fn overview(
    recovery: &mut Recovery,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let gap = 12.0;
    let card_w = (content.width() - gap * 2.0) / 3.0;
    let stats = [
        (
            "System snapshots".to_string(),
            recovery.snapshots.len().to_string(),
            if recovery.host.can_create() { "Automatic before updates".to_string() } else { recovery.host.detail().to_string() },
            theme.colors.text_primary(),
        ),
        (
            "Personal backups".to_string(),
            recovery.targets.first().and_then(|t| t.last_backup.clone()).unwrap_or_else(|| "Never".to_string()),
            if recovery.targets.is_empty() { "No independent copy yet".to_string() } else { format!("{} location{}", recovery.targets.len(), if recovery.targets.len() == 1 { "" } else { "s" }) },
            if recovery.targets.is_empty() { theme.colors.warning() } else { theme.colors.success() },
        ),
        (
            "Waiting updates".to_string(),
            recovery.updates.len().to_string(),
            if recovery.updates.is_empty() { "Everything is up to date".to_string() } else { "A recovery point comes first".to_string() },
            if recovery.updates.is_empty() { theme.colors.text_primary() } else { theme.colors.accent() },
        ),
    ];
    for (index, (label, value, note, color)) in stats.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(content.left() + index as f32 * (card_w + gap), top), Vec2::new(card_w, 92.0));
        card(painter, theme, rect);
        painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 14.0), Align2::LEFT_TOP, label, ty.regular(ty.caption), theme.colors.text_tertiary());
        painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 34.0), Align2::LEFT_TOP, widgets::ellipsis(painter, value, ty.semibold(theme.typ().heading), rect.width() - 28.0), ty.semibold(theme.typ().heading), *color);
        painter.text(Pos2::new(rect.left() + 14.0, rect.bottom() - 26.0), Align2::LEFT_TOP, widgets::ellipsis(painter, note, ty.regular(ty.caption), rect.width() - 28.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    let mut y = top + 108.0;
    let half = (content.width() - gap) / 2.0;
    for (index, (title, body, tone)) in [
        (
            "What a snapshot does",
            "Snapshots let you undo a bad update in minutes. They live on the same disk and share its space.",
            theme.colors.accent(),
        ),
        (
            "What a backup does",
            "A backup is a separate encrypted copy on another drive. It is what survives a disk failure or a lost laptop.",
            theme.colors.success(),
        ),
    ]
    .iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(Pos2::new(content.left() + index as f32 * (half + gap), y), Vec2::new(half, 92.0));
        card(painter, theme, rect);
        painter.circle_filled(Pos2::new(rect.left() + 18.0, rect.top() + 20.0), 3.5, *tone);
        painter.text(Pos2::new(rect.left() + 30.0, rect.top() + 12.0), Align2::LEFT_TOP, *title, ty.medium(ty.body), theme.colors.text_primary());
        for (line_index, line) in widgets::wrap_lines(painter, body, ty.regular(ty.meta), rect.width() - 28.0).into_iter().take(3).enumerate() {
            painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 38.0 + line_index as f32 * 18.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
        }
    }
    y += 108.0;

    let (headline, body) = recovery.advice();
    let ai = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 104.0));
    card(painter, theme, ai);
    painter.text(Pos2::new(ai.left() + 14.0, ai.top() + 12.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
    painter.text(Pos2::new(ai.left() + 84.0, ai.top() + 12.0), Align2::LEFT_TOP, &headline, ty.medium(ty.body), theme.colors.text_primary());
    for (line_index, line) in widgets::wrap_lines(painter, &body, ty.regular(ty.meta), ai.width() - 40.0).into_iter().take(2).enumerate() {
        painter.text(Pos2::new(ai.left() + 14.0, ai.top() + 38.0 + line_index as f32 * 18.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
    }
    painter.text(Pos2::new(ai.left() + 14.0, ai.bottom() - 22.0), Align2::LEFT_TOP, "Aether explains and recommends. It never restores, deletes or reformats anything without your confirmation.", ty.regular(ty.caption), theme.colors.text_tertiary());
    y += 118.0;

    painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "Recent activity", ty.medium(ty.meta), theme.colors.text_tertiary());
    y += 20.0;
    if recovery.history.is_empty() {
        painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "No recovery activity in this session yet.", ty.regular(ty.body), theme.colors.text_secondary());
    }
    for item in recovery.history.iter().take(4) {
        if y > content.bottom() - 20.0 {
            break;
        }
        let dot = if item.ok { theme.colors.success() } else { theme.colors.danger() };
        painter.circle_filled(Pos2::new(content.left() + 4.0, y + 9.0), 2.0, dot);
        painter.text(Pos2::new(content.left() + 16.0, y), Align2::LEFT_TOP, format!("{} · {}", item.action, item.detail), ty.regular(ty.meta), theme.colors.text_secondary());
        painter.text(Pos2::new(content.right(), y), Align2::RIGHT_TOP, &item.at, ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 24.0;
    }
    let _ = (ui, focus, cmds);
}

fn snapshots(
    recovery: &mut Recovery,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let mut y = top;
    let warn = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 40.0));
    painter.rect_filled(warn, theme.radii().component("control"), theme.colors.warning().gamma_multiply(0.12));
    painter.text(Pos2::new(warn.left() + 12.0, warn.center().y), Align2::LEFT_CENTER, "A snapshot lives on this disk. If the disk fails, it is lost with it.", ty.regular(ty.meta), theme.colors.warning());
    y += 54.0;

    let create = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(168.0, 32.0));
    let can = recovery.available_snapshot_create();
    if small_button(ui, theme, ty, focus, create, if can { "Create recovery point" } else { "Snapshots unavailable" }, if can { ButtonKind::Primary } else { ButtonKind::Secondary }) && can {
        cmds.push(Cmd::RecoverySnapshotCreate);
    }
    painter.text(
        Pos2::new(create.right() + 14.0, create.center().y),
        Align2::LEFT_CENTER,
        recovery.host_note.clone(),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 48.0;

    // Retention.
    let retention = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 44.0));
    card(painter, theme, retention);
    painter.text(Pos2::new(retention.left() + 14.0, retention.center().y), Align2::LEFT_CENTER, format!("Keep the newest {} automatic points", recovery.schedule.keep), ty.regular(ty.meta), theme.colors.text_secondary());
    let candidates = recovery.retention_candidates().len();
    painter.text(Pos2::new(retention.right() - 250.0, retention.center().y), Align2::RIGHT_CENTER, format!("{candidates} older point{}", if candidates == 1 { "" } else { "s" }), ty.regular(ty.caption), theme.colors.text_tertiary());
    let apply = Rect::from_min_size(Pos2::new(retention.right() - 140.0, retention.center().y - 14.0), Vec2::new(128.0, 28.0));
    if small_button(ui, theme, ty, focus, apply, "Apply retention", ButtonKind::Secondary) {
        cmds.push(Cmd::RecoveryRetention);
    }
    y += 60.0;

    if recovery.snapshots.is_empty() {
        let empty = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 120.0));
        card(painter, theme, empty);
        painter.text(Pos2::new(empty.center().x, empty.top() + 34.0), Align2::CENTER_CENTER, "No recovery points yet", ty.medium(ty.body), theme.colors.text_primary());
        let reason = if recovery.host.can_create() { "Create one before your next change or update." } else { recovery.host.detail() };
        painter.text(Pos2::new(empty.center().x, empty.top() + 60.0), Align2::CENTER_CENTER, widgets::ellipsis(painter, reason, ty.regular(ty.meta), empty.width() - 40.0), ty.regular(ty.meta), theme.colors.text_secondary());
        return;
    }

    painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "RECOVERY POINTS", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 22.0;
    let row_h = 58.0;
    for item in recovery.snapshots.clone() {
        if y + row_h > content.bottom() {
            break;
        }
        let row = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), row_h - 6.0));
        card(painter, theme, row);
        painter.text(Pos2::new(row.left() + 14.0, row.top() + 12.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &item.label, ty.medium(ty.meta), row.width() - 420.0), ty.medium(ty.meta), theme.colors.text_primary());
        painter.text(Pos2::new(row.left() + 14.0, row.top() + 32.0), Align2::LEFT_TOP, format!("{} · {}", item.kind_label(), if item.created.is_empty() { "time not reported".to_string() } else { item.created.clone() }), ty.regular(ty.caption), theme.colors.text_tertiary());
        // Clear of both the title column and the two buttons on the right.
        let mut bx = row.right() - 400.0;
        if item.automatic {
            bx = pill(painter, theme, ty, Pos2::new(bx, row.center().y), "pre-update", theme.colors.accent_muted(), theme.colors.accent()) + 6.0;
        }
        if item.boot_entry {
            pill(painter, theme, ty, Pos2::new(bx, row.center().y), "boot menu", theme.colors.surface(2), theme.colors.text_secondary());
        }
        let restore = Rect::from_min_size(Pos2::new(row.right() - 176.0, row.center().y - 14.0), Vec2::new(78.0, 28.0));
        let delete = Rect::from_min_size(Pos2::new(row.right() - 90.0, row.center().y - 14.0), Vec2::new(76.0, 28.0));
        let restorable = recovery.host.can_restore();
        if small_button(ui, theme, ty, focus, restore, "Restore", ButtonKind::Secondary) && restorable {
            cmds.push(Cmd::RecoverySnapshotRestore(item.id.clone()));
        }
        if small_button(ui, theme, ty, focus, delete, "Delete", ButtonKind::Ghost) {
            cmds.push(Cmd::RecoverySnapshotDelete(item.id.clone()));
        }
        y += row_h;
    }
    painter.text(
        Pos2::new(content.left(), content.bottom() - 16.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(painter, recovery.host.detail(), ty.regular(ty.caption), content.width()),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

fn backups(
    recovery: &mut Recovery,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let mut y = top;
    if recovery.targets.is_empty() {
        let empty = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 92.0));
        card(painter, theme, empty);
        painter.text(Pos2::new(empty.left() + 14.0, empty.top() + 16.0), Align2::LEFT_TOP, "No backup location yet", ty.medium(ty.body), theme.colors.text_primary());
        painter.text(Pos2::new(empty.left() + 14.0, empty.top() + 42.0), Align2::LEFT_TOP, "Connect an external drive or choose a folder on a second disk. A backup on this disk would not survive its failure.", ty.regular(ty.meta), theme.colors.text_secondary());
        y += 106.0;
    }

    for target in recovery.targets.clone() {
        if y + 96.0 > content.bottom() {
            break;
        }
        let row = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 92.0));
        card(painter, theme, row);
        let dot = if target.mounted { theme.colors.success() } else { theme.colors.warning() };
        painter.circle_filled(Pos2::new(row.left() + 16.0, row.top() + 18.0), 3.0, dot);
        painter.text(Pos2::new(row.left() + 28.0, row.top() + 10.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &target.label, ty.medium(ty.body), row.width() - 280.0), ty.medium(ty.body), theme.colors.text_primary());
        if let Some(verified) = &target.verified {
            painter.text(Pos2::new(row.right() - 14.0, row.top() + 12.0), Align2::RIGHT_TOP, format!("Verified {verified}"), ty.regular(ty.caption), theme.colors.success());
        }
        painter.text(
            Pos2::new(row.left() + 16.0, row.top() + 36.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(painter, &target.path.display().to_string(), ty.regular(ty.caption), row.width() - 300.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let summary = if target.mounted {
            format!("{} free · {} · encrypted", format_bytes(target.free), target.status())
        } else {
            "Not connected".to_string()
        };
        painter.text(Pos2::new(row.right() - 14.0, row.top() + 36.0), Align2::RIGHT_TOP, summary, ty.regular(ty.caption), if target.mounted { theme.colors.text_secondary() } else { theme.colors.warning() });
        let backup = Rect::from_min_size(Pos2::new(row.left() + 14.0, row.bottom() - 38.0), Vec2::new(96.0, 28.0));
        let verify = Rect::from_min_size(Pos2::new(backup.right() + 8.0, backup.top()), Vec2::new(84.0, 28.0));
        let restore = Rect::from_min_size(Pos2::new(verify.right() + 8.0, backup.top()), Vec2::new(108.0, 28.0));
        let prepare = Rect::from_min_size(Pos2::new(restore.right() + 8.0, backup.top()), Vec2::new(104.0, 28.0));
        if small_button(ui, theme, ty, focus, backup, "Back up now", ButtonKind::Primary) && target.mounted {
            cmds.push(Cmd::RecoveryBackup(target.id.clone()));
        }
        if small_button(ui, theme, ty, focus, verify, "Verify", ButtonKind::Secondary) && target.mounted {
            cmds.push(Cmd::RecoveryVerify(target.id.clone()));
        }
        if small_button(ui, theme, ty, focus, restore, "Restore files", ButtonKind::Secondary) && target.mounted {
            cmds.push(Cmd::RecoveryRestoreFiles(target.id.clone()));
        }
        if small_button(ui, theme, ty, focus, prepare, "Prepare", ButtonKind::Ghost) && target.mounted {
            cmds.push(Cmd::RecoveryPrepare(target.id.clone()));
        }
        y += 102.0;
    }

    // Add a location.
    let add = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 78.0));
    card(painter, theme, add);
    painter.text(Pos2::new(add.left() + 14.0, add.top() + 10.0), Align2::LEFT_TOP, "Add a backup location", ty.medium(ty.meta), theme.colors.text_primary());
    let field = Rect::from_min_size(Pos2::new(add.left() + 14.0, add.top() + 34.0), Vec2::new(add.width() - 320.0, 30.0));
    painter.rect_filled(field, theme.radii().component("input"), theme.colors.surface(2));
    painter.rect_stroke(field, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_strong()));
    let edit_rect = Rect::from_min_max(Pos2::new(field.left() + 10.0, field.top() + 5.0), Pos2::new(field.right() - 8.0, field.bottom() - 4.0));
    ui.put(
        edit_rect,
        egui::TextEdit::singleline(&mut recovery.draft_path)
            .hint_text("Full path to a mounted drive or folder")
            .font(ty.regular(ty.meta))
            .frame(false)
            .desired_width(edit_rect.width()),
    );
    let kind = Rect::from_min_size(Pos2::new(field.right() + 8.0, field.top()), Vec2::new(140.0, 30.0));
    if small_button(ui, theme, ty, focus, kind, recovery.draft_kind.label(), ButtonKind::Secondary) {
        recovery.cycle_target_kind();
    }
    let add_button = Rect::from_min_size(Pos2::new(add.right() - 110.0, field.top()), Vec2::new(96.0, 30.0));
    if small_button(ui, theme, ty, focus, add_button, "Add", ButtonKind::Primary) {
        cmds.push(Cmd::RecoveryTargetAdd);
    }
    y += 92.0;

    // Selection honesty.
    let selection_h = 32.0 + recovery.selection.include.len() as f32 * 24.0 + 12.0;
    let sel = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), selection_h.min(168.0)));
    card(painter, theme, sel);
    painter.text(Pos2::new(sel.left() + 14.0, sel.top() + 10.0), Align2::LEFT_TOP, "What is backed up", ty.medium(ty.meta), theme.colors.text_primary());
    painter.text(Pos2::new(sel.right() - 14.0, sel.top() + 10.0), Align2::RIGHT_TOP, "Documents, Pictures and Desktop are on by default", ty.regular(ty.caption), theme.colors.text_tertiary());
    let mut ry = sel.top() + 32.0;
    for (index, folder) in recovery.selection.include.clone().iter().enumerate() {
        if ry + 22.0 > sel.bottom() - 6.0 {
            break;
        }
        let label_rect = Rect::from_min_size(Pos2::new(sel.left() + 14.0, ry), Vec2::new(sel.width() / 2.0 - 32.0, 22.0));
        painter.text(Pos2::new(label_rect.left(), label_rect.center().y), Align2::LEFT_CENTER, folder.label, ty.regular(ty.meta), if folder.enabled { theme.colors.text_primary() } else { theme.colors.text_tertiary() });
        let switch_rect = Rect::from_min_size(Pos2::new(label_rect.right() - 40.0, ry + 1.0), Vec2::new(36.0, 20.0));
        let response = widgets::put(ui, switch_rect, |ui| widgets::switch(ui, theme, focus, folder.enabled, &format!("recovery-folder-{index}")));
        if widgets::activated(ui.ctx(), &response, focus.ring == Some(switch_rect)) {
            recovery.selection.set_enabled(folder.label, !folder.enabled);
        }
        ry += 24.0;
    }
    let mid = sel.left() + sel.width() / 2.0;
    painter.line_segment(
        [Pos2::new(mid + 4.0, sel.top() + 30.0), Pos2::new(mid + 4.0, sel.bottom() - 12.0)],
        Stroke::new(1.0, theme.colors.border_subtle()),
    );
    painter.text(
        Pos2::new(mid + 16.0, sel.top() + 32.0),
        Align2::LEFT_TOP,
        "Skipped, with the reason shown:",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    for (index, exclude) in recovery.selection.excludes.iter().enumerate() {
        painter.text(
            Pos2::new(sel.left() + sel.width() / 2.0 + 12.0, sel.top() + 50.0 + index as f32 * 18.0),
            Align2::LEFT_TOP,
            format!("{} · {}", exclude.pattern, exclude.why),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
    }
    y += sel.height() + 12.0;

    // Schedule and key: two columns that never cross the divider.
    let bottom = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 96.0));
    if bottom.bottom() <= content.bottom() {
        card(painter, theme, bottom);
        painter.text(Pos2::new(bottom.left() + 14.0, bottom.top() + 10.0), Align2::LEFT_TOP, "Schedule", ty.medium(ty.meta), theme.colors.text_primary());
        painter.text(
            Pos2::new(bottom.left() + 14.0, bottom.top() + 31.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(painter, &recovery.schedule.describe(), ty.regular(ty.meta), bottom.width() * 0.50 - 28.0),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let cycle = Rect::from_min_size(Pos2::new(bottom.left() + 14.0, bottom.top() + 56.0), Vec2::new(110.0, 26.0));
        if small_button(ui, theme, ty, focus, cycle, "Change", ButtonKind::Secondary) {
            recovery.schedule.frequency = recovery.schedule.frequency.next();
        }
        let keep_fewer = Rect::from_min_size(Pos2::new(cycle.right() + 10.0, cycle.top()), Vec2::new(64.0, 26.0));
        let keep_more = Rect::from_min_size(Pos2::new(keep_fewer.right() + 6.0, cycle.top()), Vec2::new(64.0, 26.0));
        if small_button(ui, theme, ty, focus, keep_fewer, "Fewer", ButtonKind::Secondary) {
            recovery.schedule.keep = recovery.schedule.keep.saturating_sub(1).max(1);
        }
        if small_button(ui, theme, ty, focus, keep_more, "More", ButtonKind::Secondary) {
            recovery.schedule.keep = (recovery.schedule.keep + 1).min(60);
        }
        painter.text(Pos2::new(keep_more.right() + 10.0, cycle.center().y), Align2::LEFT_CENTER, format!("{} copies kept", recovery.schedule.keep), ty.regular(ty.caption), theme.colors.text_tertiary());

        let key_x = bottom.left() + bottom.width() * 0.56;
        painter.line_segment(
            [Pos2::new(key_x - 16.0, bottom.top() + 12.0), Pos2::new(key_x - 16.0, bottom.bottom() - 12.0)],
            Stroke::new(1.0, theme.colors.border_subtle()),
        );
        let key_dot = if recovery.key_present { theme.colors.success() } else { theme.colors.warning() };
        painter.circle_filled(Pos2::new(key_x, bottom.top() + 20.0), 3.0, key_dot);
        painter.text(Pos2::new(key_x + 12.0, bottom.top() + 12.0), Align2::LEFT_TOP, if recovery.key_present { "Backup key available" } else { "Backup key not found" }, ty.regular(ty.caption), theme.colors.text_secondary());
        painter.text(Pos2::new(key_x + 12.0, bottom.top() + 34.0), Align2::LEFT_TOP, "Key file: AETHER_BACKUP_KEY_FILE", ty.regular(ty.caption), theme.colors.text_tertiary());
        painter.text(Pos2::new(key_x + 12.0, bottom.top() + 52.0), Align2::LEFT_TOP, "Never read or logged by Aether.", ty.regular(ty.caption), theme.colors.text_tertiary());
        if !recovery.key_present {
            painter.text(Pos2::new(key_x + 12.0, bottom.top() + 70.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &recovery.key_note, ty.regular(ty.caption), bottom.right() - key_x - 26.0), ty.regular(ty.caption), theme.colors.warning());
        }
    }
    let _ = Frequency::Off;
}

fn updates(
    recovery: &mut Recovery,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let mut y = top;
    let check = Rect::from_min_size(Pos2::new(content.right() - 120.0, y), Vec2::new(108.0, 28.0));
    if small_button(ui, theme, ty, focus, check, "Check again", ButtonKind::Secondary) {
        cmds.push(Cmd::RecoveryRefresh);
    }

    if recovery.updates.is_empty() {
        let empty = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 84.0));
        card(painter, theme, empty);
        painter.text(Pos2::new(empty.left() + 14.0, empty.top() + 16.0), Align2::LEFT_TOP, "No updates are waiting", ty.medium(ty.body), theme.colors.text_primary());
        painter.text(Pos2::new(empty.left() + 14.0, empty.top() + 40.0), Align2::LEFT_TOP, format!("{} · {}", recovery.updater.label(), recovery.updater_note), ty.regular(ty.meta), theme.colors.text_secondary());
        y += 98.0;
    } else {
        let count = recovery.updates.len();
        let all = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(150.0, 30.0));
        if small_button(ui, theme, ty, focus, all, &format!("Install all {count}"), ButtonKind::Primary) {
            cmds.push(Cmd::RecoveryUpdateAll);
        }
        painter.text(
            Pos2::new(all.right() + 12.0, all.center().y),
            Align2::LEFT_CENTER,
            if recovery.host.can_create() {
                "A recovery point is created before installing."
            } else {
                "No snapshot support: this update cannot be rolled back automatically."
            },
            ty.regular(ty.caption),
            if recovery.host.can_create() { theme.colors.text_tertiary() } else { theme.colors.warning() },
        );
        y += 44.0;
        for update in recovery.updates.clone() {
            if y + 56.0 > content.bottom() {
                break;
            }
            let row = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 50.0));
            let selected = recovery.selected_update.as_deref() == Some(update.id.as_str());
            card(painter, theme, row);
            if selected {
                painter.rect_stroke(row, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent()));
            }
            painter.text(Pos2::new(row.left() + 12.0, row.top() + 8.0), Align2::LEFT_TOP, &update.name, ty.medium(ty.meta), theme.colors.text_primary());
            painter.text(Pos2::new(row.left() + 12.0, row.top() + 28.0), Align2::LEFT_TOP, format!("{} → {}", if update.from.is_empty() { "installed" } else { &update.from }, update.to), ty.regular(ty.caption), theme.colors.text_secondary());
            painter.text(Pos2::new(row.left() + 220.0, row.top() + 28.0), Align2::LEFT_TOP, &update.origin, ty.regular(ty.caption), theme.colors.text_tertiary());
            if update.needs_restart {
                pill(painter, theme, ty, Pos2::new(row.left() + 360.0, row.center().y), "needs restart", theme.colors.warning().gamma_multiply(0.16), theme.colors.warning());
            }
            let install = Rect::from_min_size(Pos2::new(row.right() - 100.0, row.center().y - 14.0), Vec2::new(88.0, 28.0));
            if small_button(ui, theme, ty, focus, install, "Install", ButtonKind::Secondary) {
                cmds.push(Cmd::RecoveryUpdate(update.id.clone()));
            }
            let hit = ui.interact(row, egui::Id::new(("recovery-update", &update.id)), Sense::click());
            if hit.clicked() && !install.contains(hit.interact_pointer_pos().unwrap_or(Pos2::ZERO)) {
                recovery.selected_update = if selected { None } else { Some(update.id.clone()) };
            }
            y += 56.0;
        }
    }

    // Release notes for the selected update.
    if let Some(selected) = recovery.selected_update.clone() {
        if let Some(update) = recovery.updates.iter().find(|u| u.id == selected) {
            let panel = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 100.0));
            card(painter, theme, panel);
            painter.text(Pos2::new(panel.left() + 14.0, panel.top() + 10.0), Align2::LEFT_TOP, format!("Release notes · {}", update.name), ty.medium(ty.meta), theme.colors.text_primary());
            for (index, line) in widgets::wrap_lines(painter, &update.notes, ty.regular(ty.meta), panel.width() - 28.0).into_iter().take(3).enumerate() {
                painter.text(Pos2::new(panel.left() + 14.0, panel.top() + 32.0 + index as f32 * 18.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
            }
            painter.text(Pos2::new(panel.left() + 14.0, panel.bottom() - 20.0), Align2::LEFT_TOP, format!("Integrity: {}", if update.needs_restart { "signed base image, verified by rpm-ostree" } else { "signed repository, verified by the package manager" }), ty.regular(ty.caption), theme.colors.text_tertiary());
            y += 112.0;
        }
    }

    if let Some(error) = &recovery.last_update_failed {
        let failed = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 66.0));
        painter.rect_filled(failed, theme.radii().component("card"), theme.colors.danger().gamma_multiply(0.10));
        painter.text(Pos2::new(failed.left() + 14.0, failed.top() + 10.0), Align2::LEFT_TOP, "The last update did not finish", ty.medium(ty.meta), theme.colors.danger());
        painter.text(Pos2::new(failed.left() + 14.0, failed.top() + 32.0), Align2::LEFT_TOP, widgets::ellipsis(painter, error, ty.regular(ty.caption), failed.width() - 180.0), ty.regular(ty.caption), theme.colors.text_secondary());
        y += 78.0;
    }

    if recovery.can_rollback() {
        let rollback = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(190.0, 30.0));
        if small_button(ui, theme, ty, focus, rollback, "Roll back the last change", ButtonKind::Secondary) {
            cmds.push(Cmd::RecoveryRollback);
        }
        painter.text(Pos2::new(rollback.right() + 12.0, rollback.center().y), Align2::LEFT_CENTER, "Uses the recovery point from before the update. A restart finishes it.", ty.regular(ty.caption), theme.colors.text_tertiary());
    }
}

fn recovery_tools(
    recovery: &mut Recovery,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let mut y = top;
    let env = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 116.0));
    card(painter, theme, env);
    let dot = if recovery.recovery_entry { theme.colors.success() } else { theme.colors.warning() };
    painter.circle_filled(Pos2::new(env.left() + 16.0, env.top() + 18.0), 3.0, dot);
    painter.text(Pos2::new(env.left() + 28.0, env.top() + 10.0), Align2::LEFT_TOP, "Recovery environment", ty.medium(ty.body), theme.colors.text_primary());
    let env_note = if recovery.recovery_entry {
        "An independent Aether recovery entry is installed. It can inspect the disk and restore a snapshot without this desktop running."
    } else if recovery.rescue_tool {
        "AetherOS Rescue is installed on this image. Choose AetherOS Rescue in the boot menu, or run sudo aether-rescue from a console."
    } else {
        "No recovery entry was found. Boot the AetherOS image and choose AetherOS Rescue from the boot menu, or run sudo aether-rescue from a console."
    };
    for (index, line) in widgets::wrap_lines(painter, env_note, ty.regular(ty.meta), env.width() - 28.0).into_iter().take(2).enumerate() {
        painter.text(Pos2::new(env.left() + 14.0, env.top() + 36.0 + index as f32 * 17.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
    }
    let enter = Rect::from_min_size(Pos2::new(env.left() + 14.0, env.bottom() - 36.0), Vec2::new(200.0, 28.0));
    if small_button(ui, theme, ty, focus, enter, "Restart into recovery", ButtonKind::Secondary) {
        cmds.push(Cmd::RecoveryEnterEnvironment);
    }
    painter.text(Pos2::new(enter.right() + 12.0, enter.center().y), Align2::LEFT_CENTER, "You confirm before the machine restarts.", ty.regular(ty.caption), theme.colors.text_tertiary());
    y += 130.0;

    let diag = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 104.0));
    card(painter, theme, diag);
    painter.text(Pos2::new(diag.left() + 14.0, diag.top() + 10.0), Align2::LEFT_TOP, "Diagnose this system", ty.medium(ty.meta), theme.colors.text_primary());
    let check = Rect::from_min_size(Pos2::new(diag.left() + 14.0, diag.top() + 34.0), Vec2::new(176.0, 28.0));
    if small_button(ui, theme, ty, focus, check, "Check filesystem", ButtonKind::Secondary) {
        cmds.push(Cmd::RecoveryCheckFilesystem);
    }
    let boot = Rect::from_min_size(Pos2::new(check.right() + 8.0, diag.top() + 34.0), Vec2::new(190.0, 28.0));
    if small_button(ui, theme, ty, focus, boot, "Rebuild boot entries", ButtonKind::Secondary) {
        cmds.push(Cmd::RecoveryRebuildBootloader);
    }
    let log = Rect::from_min_size(Pos2::new(boot.right() + 8.0, diag.top() + 34.0), Vec2::new(140.0, 28.0));
    if small_button(ui, theme, ty, focus, log, "View logs", ButtonKind::Ghost) {
        cmds.push(Cmd::RecoveryLoadLog);
    }
    painter.text(
        Pos2::new(diag.left() + 14.0, diag.top() + 78.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(painter, "The check is read-only. Repair happens in the recovery environment, after you confirm.", ty.regular(ty.caption), diag.width() - 28.0),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 118.0;

    if !recovery.log_lines.is_empty() {
        let logs = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 110.0));
        card(painter, theme, logs);
        painter.text(Pos2::new(logs.left() + 14.0, logs.top() + 8.0), Align2::LEFT_TOP, "Recovery log", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in recovery.log_lines.iter().rev().take(5).enumerate() {
            painter.text(Pos2::new(logs.left() + 14.0, logs.top() + 28.0 + index as f32 * 15.0), Align2::LEFT_TOP, widgets::ellipsis(painter, line, ty.regular(ty.caption), logs.width() - 28.0), ty.regular(ty.caption), theme.colors.text_secondary());
        }
        y += 122.0;
    }

    painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "If the system will not start", ty.medium(ty.meta), theme.colors.text_primary());
    y += 22.0;
    for (step, text) in [
        ("1", "Restart and pick an older entry in the boot menu, if one is listed."),
        ("2", "If the boot menu is missing, start the AetherOS image and choose AetherOS Rescue, or run sudo aether-rescue from a console."),
        ("3", "Restore a snapshot from before the change, then rebuild the boot entries."),
        ("4", "Your personal files come from the backup, not from a snapshot on the failed disk."),
    ] {
        if y > content.bottom() - 24.0 {
            break;
        }
        painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, step, ty.medium(ty.caption), theme.colors.accent());
        painter.text(Pos2::new(content.left() + 18.0, y), Align2::LEFT_TOP, text, ty.regular(ty.meta), theme.colors.text_secondary());
        y += 22.0;
    }
    y += 6.0;
    painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "What this build cannot do", ty.medium(ty.meta), theme.colors.text_primary());
    y += 20.0;
    for text in [
        "Repair a physically failing disk, or recover files that were never backed up.",
        "Guarantee an automatic repair: a damaged filesystem may need manual decisions.",
        "Decrypt a backup without its key. There is no recovery backdoor.",
    ] {
        if y > content.bottom() - 18.0 {
            break;
        }
        painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, format!("· {text}"), ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 18.0;
    }
}

// ---------------------------------------------------------------------------
// Small drawing helpers
// ---------------------------------------------------------------------------

fn card(painter: &egui::Painter, theme: &Theme, rect: Rect) {
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
}

fn pill(painter: &egui::Painter, theme: &Theme, ty: &Type, center: Pos2, text: &str, fill: eframe::egui::Color32, color: eframe::egui::Color32) -> f32 {
    let width = painter.layout_no_wrap(text.to_string(), ty.regular(ty.caption), color).size().x + 14.0;
    let rect = Rect::from_center_size(center, Vec2::new(width, 18.0));
    painter.rect_filled(rect, theme.radii().component("switch"), fill);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, ty.regular(ty.caption), color);
    rect.right()
}

fn small_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, kind: ButtonKind) -> bool {
    let response = widgets::put(ui, rect, |ui| widgets::button(ui, theme, ty, focus, label, kind));
    let focused = focus.ring == Some(response.rect);
    widgets::activated(ui.ctx(), &response, focused)
}
