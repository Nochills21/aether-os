//! Aether Hardware: what this machine is, which driver runs each part, and
//! what a check actually measured.
//!
//! Every value comes from the engine in `hardware.rs`. A reading that is not
//! available says so; a single hot sensor is never turned into a verdict. Long
//! lists scroll, so no device is unreachable just because the window is short.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::hardware::{Device, DeviceClass, DiagState, DriverState, Hardware, Health, JobStatus, Section, Severity};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(
    hardware: &mut Hardware,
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
        "Aether Hardware",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 48.0),
        Align2::LEFT_TOP,
        if hardware.system.architecture.is_empty() { "reading this machine".to_string() } else { format!("{} · {}", hardware.system.distro, hardware.system.architecture) },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let active = hardware.section;
    let mut y = sidebar.top() + 84.0;
    painter.text(
        Pos2::new(sidebar.left() + 18.0, y),
        Align2::LEFT_TOP,
        "HARDWARE",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 22.0;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 32.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("hardware-nav", index)), Sense::click());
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
            Section::Devices => (hardware.devices.len(), theme.colors.text_secondary()),
            Section::Drivers => (hardware.driver_issues(), if hardware.driver_issues() > 0 { theme.colors.warning() } else { theme.colors.text_secondary() }),
            Section::Diagnostics => (hardware.diagnostics_run(), theme.colors.text_secondary()),
            Section::Overview => (0, theme.colors.text_secondary()),
        };
        if badge > 0 {
            let chip = Rect::from_min_size(Pos2::new(row.right() - 34.0, row.center().y - 8.0), Vec2::new(26.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
            painter.text(chip.center(), Align2::CENTER_CENTER, badge.to_string(), ty.regular(ty.caption), tone);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            hardware.section = *section;
            hardware.notice = None;
        }
    }

    // Honesty footer: the package source, and what the scan will not do.
    let foot = Rect::from_min_size(
        Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 104.0),
        Vec2::new(sidebar_w - 24.0, 92.0),
    );
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(1));
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 12.0),
        Align2::LEFT_TOP,
        "Package source",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 28.0),
        Align2::LEFT_TOP,
        hardware.package_manager.label(),
        ty.regular(ty.meta),
        theme.colors.text_primary(),
    );
    for (index, line) in ["Read-only scan.", "Changes ask first.", "No sensor poll per frame."].iter().enumerate() {
        painter.text(
            Pos2::new(foot.left() + 12.0, foot.top() + 48.0 + index as f32 * 14.0),
            Align2::LEFT_TOP,
            *line,
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 16.0));
    let mut top = content.top();
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    let refresh = Rect::from_min_size(Pos2::new(content.right() - 92.0, top - 2.0), Vec2::new(92.0, 28.0));
    if small_button(ui, theme, ty, focus, refresh, "Rescan", ButtonKind::Secondary) {
        cmds.push(Cmd::HardwareRefresh);
    }
    // The diagnostic collection guide's first step: one file with every reading.
    let export = Rect::from_min_size(Pos2::new(content.right() - 224.0, top - 2.0), Vec2::new(124.0, 28.0));
    if small_button(ui, theme, ty, focus, export, "Export report", ButtonKind::Secondary) {
        cmds.push(Cmd::HardwareExport);
    }
    top += 30.0;
    let intro = match active {
        Section::Overview => "What is inside this machine, and whether anything is asking for attention.",
        Section::Devices => "Every part Aether can read, with the driver bound to it right now.",
        Section::Drivers => "What is loaded, what is missing, and the tradeoffs before you change it.",
        Section::Diagnostics => "Checks that read the hardware. Results say measured, unavailable or needs attention.",
    };
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, intro, ty.regular(ty.body), theme.colors.text_secondary());
    top += 28.0;

    if hardware.job.is_some() {
        let banner = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 44.0));
        card(&painter, theme, banner);
        let job = hardware.job.as_ref().unwrap();
        let (title, color) = match &job.status {
            JobStatus::Running => (format!("{} · {:.0}%", job.name, job.progress * 100.0), theme.colors.text_primary()),
            JobStatus::Done => (format!("{} · finished", job.name), theme.colors.success()),
            JobStatus::Failed(error) => (format!("{} · failed: {error}", job.name), theme.colors.danger()),
            JobStatus::Cancelled => (format!("{} · cancelled", job.name), theme.colors.warning()),
        };
        painter.text(Pos2::new(banner.left() + 14.0, banner.top() + 8.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &title, ty.regular(ty.meta), banner.width() - 140.0), ty.regular(ty.meta), color);
        let bar = Rect::from_min_size(Pos2::new(banner.left() + 14.0, banner.bottom() - 14.0), Vec2::new(banner.width() - 140.0, 4.0));
        painter.rect_filled(bar, theme.radii().xs, theme.colors.surface(3));
        painter.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * job.progress.clamp(0.0, 1.0), bar.height())), theme.radii().xs, theme.colors.accent());
        if job.status == JobStatus::Running {
            let cancel = Rect::from_center_size(Pos2::new(banner.right() - 50.0, banner.center().y), Vec2::new(80.0, 26.0));
            if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Secondary) {
                cmds.push(Cmd::HardwareCancel);
            }
        }
        top = banner.bottom() + 12.0;
    }

    if let Some(notice) = &hardware.notice {
        painter.text(
            Pos2::new(content.left(), top),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, notice, ty.regular(ty.meta), content.width()),
            ty.regular(ty.meta),
            theme.colors.warning(),
        );
        top += 26.0;
    }

    match active {
        Section::Overview => overview(hardware, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Devices => devices(hardware, theme, ty, ui, content, top),
        Section::Drivers => drivers(hardware, theme, ty, ui, content, top, focus, cmds),
        Section::Diagnostics => diagnostics(hardware, theme, ty, ui, content, top, focus, cmds),
    }
}

// ---------------------------------------------------------------------------
// Sections
// ---------------------------------------------------------------------------

fn overview(
    hardware: &mut Hardware,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    painter: &egui::Painter,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let gap = 10.0;
    let card_w = (content.width() - gap * 3.0) / 4.0;
    let issues = hardware.driver_issues();
    let hottest = hardware.hottest().map(|t| format!("{:.0} °C max", t.celsius)).unwrap_or_else(|| "not exposed".into());
    let stats = [
        ("Devices", hardware.devices.len().to_string(), format!("{} classes", DeviceClass::ALL.iter().filter(|class| hardware.by_class(**class).len() > 0).count()), theme.colors.text_primary()),
        ("Driver issues", issues.to_string(), if issues == 0 { "every device bound".into() } else { "open Drivers".into() }, if issues == 0 { theme.colors.success() } else { theme.colors.warning() }),
        ("Sensors", hardware.measured_temperatures().to_string(), hottest, theme.colors.text_primary()),
        ("Diagnostics", format!("{}/{}", hardware.diagnostics_run(), 11), format!("{} need attention", hardware.diagnostics_attention()), theme.colors.text_primary()),
    ];
    for (index, (label, value, note, color)) in stats.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(content.left() + index as f32 * (card_w + gap), top), Vec2::new(card_w, 84.0));
        card(painter, theme, rect);
        painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 12.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
        painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 30.0), Align2::LEFT_TOP, value, ty.semibold(theme.typ().heading), *color);
        painter.text(Pos2::new(rect.left() + 12.0, rect.bottom() - 24.0), Align2::LEFT_TOP, widgets::ellipsis(painter, note, ty.regular(ty.caption), rect.width() - 24.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    let mut y = top + 96.0;
    let (headline, body) = hardware.advice();
    let ai = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 96.0));
    card(painter, theme, ai);
    painter.text(Pos2::new(ai.left() + 14.0, ai.top() + 12.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
    painter.text(Pos2::new(ai.left() + 84.0, ai.top() + 12.0), Align2::LEFT_TOP, &headline, ty.medium(ty.body), theme.colors.text_primary());
    for (index, line) in widgets::wrap_lines(painter, &body, ty.regular(ty.meta), ai.width() - 40.0).into_iter().take(2).enumerate() {
        painter.text(Pos2::new(ai.left() + 14.0, ai.top() + 36.0 + index as f32 * 17.0), Align2::LEFT_TOP, line, ty.regular(ty.meta), theme.colors.text_secondary());
    }
    painter.text(
        Pos2::new(ai.left() + 14.0, ai.bottom() - 20.0),
        Align2::LEFT_TOP,
        "Aether explains readings. It never changes a driver without your confirmation.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 108.0;

    painter.text(Pos2::new(content.left(), y), Align2::LEFT_TOP, "WHAT NEEDS ATTENTION", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 20.0;
    if hardware.problems.is_empty() {
        let empty = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 56.0));
        card(painter, theme, empty);
        painter.circle_filled(Pos2::new(empty.left() + 18.0, empty.center().y), 3.5, theme.colors.success());
        painter.text(Pos2::new(empty.left() + 32.0, empty.center().y), Align2::LEFT_CENTER, "Nothing is asking for attention right now.", ty.regular(ty.meta), theme.colors.text_primary());
        y += 68.0;
    } else {
        for problem in hardware.problems.iter().take(3).cloned() {
            if y + 66.0 > content.bottom() - 8.0 {
                break;
            }
            let rect = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 60.0));
            card(painter, theme, rect);
            let has_action = problem.package.is_some();
            let text_w = rect.width() - if has_action { 190.0 } else { 46.0 };
            painter.circle_filled(Pos2::new(rect.left() + 16.0, rect.top() + 18.0), 3.5, severity_color(theme, problem.severity));
            painter.text(Pos2::new(rect.left() + 30.0, rect.top() + 10.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &problem.title, ty.medium(ty.meta), text_w), ty.medium(ty.meta), theme.colors.text_primary());
            for (index, line) in widgets::wrap_lines(painter, &problem.body, ty.regular(ty.caption), text_w).into_iter().take(2).enumerate() {
                painter.text(Pos2::new(rect.left() + 30.0, rect.top() + 28.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
            }
            if has_action {
                let open = Rect::from_min_size(Pos2::new(rect.right() - 118.0, rect.center().y - 12.0), Vec2::new(106.0, 24.0));
                if small_button(ui, theme, ty, focus, open, "Open Drivers", ButtonKind::Ghost) {
                    hardware.section = Section::Drivers;
                }
            }
            y += 70.0;
        }
    }

    let last = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 64.0));
    if last.bottom() <= content.bottom() {
        card(painter, theme, last);
        painter.text(Pos2::new(last.left() + 14.0, last.top() + 10.0), Align2::LEFT_TOP, "Compatibility", ty.medium(ty.caption), theme.colors.text_primary());
        let compat = hardware.compat_summary();
        for (index, line) in widgets::wrap_lines(
            painter,
            &compat,
            ty.regular(ty.caption),
            last.width() - 28.0,
        )
        .into_iter()
        .take(2)
        .enumerate()
        {
            painter.text(Pos2::new(last.left() + 14.0, last.top() + 28.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
    }
    let _ = cmds;
}

fn devices(hardware: &Hardware, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32) {
    if hardware.devices.is_empty() {
        let p = ui.painter().clone();
        let empty = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 88.0));
        card(&p, theme, empty);
        p.text(Pos2::new(empty.center().x, empty.top() + 30.0), Align2::CENTER_CENTER, if hardware.loading { "Reading the device list" } else { "No device information is exposed here" }, ty.medium(ty.body), theme.colors.text_primary());
        p.text(
            Pos2::new(empty.center().x, empty.top() + 54.0),
            Align2::CENTER_CENTER,
            "lspci, lsusb, lsblk, ALSA and the power supply may not be available in a container or virtual machine.",
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        return;
    }
    let mut total = 0.0;
    for class in DeviceClass::ALL {
        let count = hardware.by_class(class).len();
        if count > 0 {
            total += 20.0 + count as f32 * 46.0 + 6.0;
        }
    }
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, total + 4.0, "hardware-devices", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;
        for class in DeviceClass::ALL {
            let list = hardware.by_class(class);
            if list.is_empty() {
                continue;
            }
            p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, format!("{}  {}", class.label().to_uppercase(), list.len()), ty.medium(ty.caption), theme.colors.text_tertiary());
            y += 20.0;
            for device in list {
                let compat = hardware.compat(device).map(|entry| entry.effective_level().tag()).unwrap_or("not in the database");
                device_row(&p, theme, ty, area, y, device, compat);
                y += 46.0;
            }
            y += 6.0;
        }
    });
}

fn device_row(painter: &egui::Painter, theme: &Theme, ty: &Type, content: Rect, y: f32, device: &Device, compat: &str) {
    let rect = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), 40.0));
    card(painter, theme, rect);
    let name_w = rect.width() - 330.0;
    painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 6.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &device.name, ty.medium(ty.meta), name_w), ty.medium(ty.meta), theme.colors.text_primary());
    let mut meta = String::new();
    if !device.vendor.is_empty() {
        meta.push_str(&device.vendor);
        meta.push_str(" · ");
    }
    meta.push_str(compat);
    meta.push_str(" · ");
    meta.push_str(&device.detail);
    painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 23.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &meta, ty.regular(ty.caption), name_w), ty.regular(ty.caption), theme.colors.text_secondary());
    let mut x = rect.left() + name_w + 16.0;
    x = pill(painter, theme, ty, Pos2::new(x + 6.0, rect.center().y), &driver_label(device), driver_fill(theme, device), driver_color(theme, device)) + 8.0;
    if let Some(temperature) = device.temperature_c {
        painter.text(Pos2::new(x, rect.center().y), Align2::LEFT_CENTER, format!("{temperature:.0} °C"), ty.mono(ty.caption), theme.colors.text_secondary());
        x += 44.0;
    }
    let health = if device.health_note.is_empty() { device.health.label().to_string() } else { device.health_note.clone() };
    painter.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, widgets::ellipsis(painter, &health, ty.regular(ty.caption), rect.right() - x - 30.0), ty.regular(ty.caption), health_color(theme, device.health));
}

fn drivers(
    hardware: &mut Hardware,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    let running = hardware.job_running();
    let summary = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 58.0));
    card(&painter, theme, summary);
    let issues = hardware.driver_issues();
    let dot = if issues == 0 { theme.colors.success() } else { theme.colors.warning() };
    painter.circle_filled(Pos2::new(summary.left() + 16.0, summary.center().y), 3.5, dot);
    painter.text(
        Pos2::new(summary.left() + 30.0, summary.top() + 10.0),
        Align2::LEFT_TOP,
        if issues == 0 { "Every device has a driver".to_string() } else { format!("{issues} device{} without a working driver", if issues == 1 { "" } else { "s" }) },
        ty.medium(ty.meta),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(summary.left() + 30.0, summary.top() + 30.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(
            &painter,
            &format!(
                "{} · packages come from the distribution's signed repositories · a working driver is never replaced",
                hardware.package_manager.label()
            ),
            ty.regular(ty.caption),
            summary.width() - 44.0,
        ),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let problem_devices: Vec<Device> = hardware.devices.iter().filter(|device| device.driver_state.is_issue()).cloned().collect();
    let in_use: Vec<Device> = hardware.devices.iter().filter(|device| !device.driver.is_empty()).cloned().collect();
    let mut total = 12.0;
    total += 74.0;
    total += if problem_devices.is_empty() { 30.0 } else { 20.0 + problem_devices.len() as f32 * 76.0 };
    total += 20.0 + in_use.len() as f32 * 28.0;

    let body = Rect::from_min_max(Pos2::new(content.left(), top + 70.0), content.max);
    scrolled(ui, body, total, "hardware-drivers", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;
        // Firmware comes from fwupd and signed LVFS offers only. The write needs
        // an explicit confirmation; the check is read-only.
        let (fw, check, write) = firmware_layout(Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0)), hardware.firmware.tool.is_some());
        card(&p, theme, fw);
        p.text(Pos2::new(fw.left() + 12.0, fw.top() + 8.0), Align2::LEFT_TOP, "FIRMWARE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(fw.left() + 88.0, fw.top() + 8.0),
            Align2::LEFT_TOP,
            match &hardware.firmware.tool {
                Some(version) => format!("fwupd {version}"),
                None => "fwupd not installed".to_string(),
            },
            ty.medium(ty.caption),
            theme.colors.text_primary(),
        );
        p.text(
            Pos2::new(fw.left() + 12.0, fw.top() + 28.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &hardware.firmware.note, ty.regular(ty.caption), fw.width() - 300.0),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        if let (Some(check), Some(write)) = (check, write) {
            if small_button(ui, theme, ty, focus, check, "Check", ButtonKind::Secondary) && !running {
                cmds.push(Cmd::HardwareFirmwareCheck);
            }
            if small_button(ui, theme, ty, focus, write, "Write…", ButtonKind::Ghost) && !running {
                cmds.push(Cmd::HardwareFirmwareUpdate);
            }
        }
        y += 74.0;
        if problem_devices.is_empty() {
            p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "No driver needs attention.", ty.regular(ty.body), theme.colors.text_secondary());
            y += 30.0;
        } else {
            p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "NEEDS A DRIVER", ty.medium(ty.caption), theme.colors.text_tertiary());
            y += 20.0;
            for device in &problem_devices {
                let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 68.0));
                card(&p, theme, rect);
                p.text(Pos2::new(rect.left() + 12.0, rect.top() + 8.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &device.name, ty.medium(ty.meta), rect.width() - 260.0), ty.medium(ty.meta), theme.colors.text_primary());
                p.text(
                    Pos2::new(rect.left() + 12.0, rect.top() + 26.0),
                    Align2::LEFT_TOP,
                    if device.class == DeviceClass::Bluetooth { "Switched off, not missing" } else { "No kernel driver is bound to this device" },
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                let note = hardware.driver_note(&device.id);
                for (index, line) in widgets::wrap_lines(&p, &note, ty.regular(ty.caption), rect.width() - 200.0).into_iter().take(1).enumerate() {
                    p.text(Pos2::new(rect.left() + 12.0, rect.top() + 44.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_tertiary());
                }
                if let Some(package) = device.package {
                    p.text(Pos2::new(rect.right() - 108.0, rect.top() + 8.0), Align2::RIGHT_TOP, package, ty.mono(ty.caption), theme.colors.text_secondary());
                    let install = Rect::from_min_size(Pos2::new(rect.right() - 108.0, rect.bottom() - 34.0), Vec2::new(96.0, 26.0));
                    if small_button(ui, theme, ty, focus, install, "Install…", ButtonKind::Secondary) {
                        cmds.push(Cmd::HardwareInstall(device.id.clone()));
                    }
                } else {
                    p.text(Pos2::new(rect.right() - 12.0, rect.top() + 8.0), Align2::RIGHT_TOP, "no verified package", ty.regular(ty.caption), theme.colors.text_tertiary());
                }
                y += 76.0;
            }
        }
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "DRIVERS IN USE", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        for device in &in_use {
            let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 26.0));
            p.text(Pos2::new(row.left() + 2.0, row.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&p, &device.name, ty.regular(ty.caption), row.width() - 300.0), ty.regular(ty.caption), theme.colors.text_primary());
            p.text(Pos2::new(row.right(), row.center().y), Align2::RIGHT_CENTER, &device.driver, ty.mono(ty.caption), theme.colors.text_secondary());
            y += 28.0;
        }
    });
}

fn diagnostics(
    hardware: &mut Hardware,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    content: Rect,
    top: f32,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
) {
    let painter = ui.painter().clone();
    let run_all = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(132.0, 30.0));
    let running = hardware.job_running();
    if small_button(ui, theme, ty, focus, run_all, "Run all checks", ButtonKind::Primary) && !running {
        cmds.push(Cmd::HardwareDiagnoseAll);
    }
    painter.text(
        Pos2::new(run_all.right() + 12.0, run_all.center().y),
        Align2::LEFT_CENTER,
        format!("{} of {} measured · {} need attention", hardware.diagnostics_run(), 11, hardware.diagnostics_attention()),
        ty.regular(ty.caption),
        if hardware.diagnostics_attention() > 0 { theme.colors.warning() } else { theme.colors.text_tertiary() },
    );

    let list = hardware.diagnostics.clone();
    let total = list.len() as f32 * 44.0 + 30.0;
    let body = Rect::from_min_max(Pos2::new(content.left(), top + 42.0), content.max);
    scrolled(ui, body, total, "hardware-diagnostics", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;
        for diag in &list {
            let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 40.0));
            card(&p, theme, row);
            let dot = match diag.state {
                DiagState::Pass => theme.colors.success(),
                DiagState::Attention | DiagState::Failed => theme.colors.warning(),
                DiagState::Running => theme.colors.accent(),
                _ => theme.colors.text_disabled(),
            };
            p.circle_filled(Pos2::new(row.left() + 14.0, row.top() + 13.0), 3.0, dot);
            p.text(Pos2::new(row.left() + 26.0, row.top() + 6.0), Align2::LEFT_TOP, diag.name, ty.medium(ty.meta), theme.colors.text_primary());
            p.text(
                Pos2::new(row.left() + 26.0, row.top() + 23.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, if diag.detail.is_empty() { &diag.summary } else { &diag.detail }, ty.regular(ty.caption), row.width() - 260.0),
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            p.text(Pos2::new(row.right() - 78.0, row.center().y), Align2::RIGHT_CENTER, diag.state.label(), ty.regular(ty.caption), diag_color(theme, diag.state));
            if diag.state != DiagState::Running {
                let run = Rect::from_min_size(Pos2::new(row.right() - 66.0, row.center().y - 13.0), Vec2::new(54.0, 26.0));
                if small_button(ui, theme, ty, focus, run, "Run", ButtonKind::Ghost) && !running {
                    cmds.push(Cmd::HardwareDiagnose(diag.id.to_string()));
                }
            }
            y += 44.0;
        }
        p.text(
            Pos2::new(area.left(), y + 6.0),
            Align2::LEFT_TOP,
            "A check reads; it does not repair. Anything that changes the system needs your confirmation.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    });
}

// ---------------------------------------------------------------------------
// Small drawing helpers
// ---------------------------------------------------------------------------

/// One scroll surface for the long lists: the content height is known before
/// painting, so the rows a person scrolls to are the rows that answer clicks.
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

fn card(painter: &egui::Painter, theme: &Theme, rect: Rect) {
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
}

fn pill(painter: &egui::Painter, theme: &Theme, ty: &Type, center: Pos2, text: &str, fill: egui::Color32, color: egui::Color32) -> f32 {
    let width = painter.layout_no_wrap(text.to_string(), ty.regular(ty.caption), color).size().x + 14.0;
    let rect = Rect::from_center_size(center, Vec2::new(width, 18.0));
    painter.rect_filled(rect, theme.radii().component("switch"), fill);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, ty.regular(ty.caption), color);
    rect.right()
}

/// The firmware card and its two buttons, from one set of numbers. The layout
/// test asserts these fit a 960x640 window, and `drivers` draws these exact
/// rects, so the test cannot pass on numbers the window does not use.
pub fn firmware_layout(area: Rect, tool_present: bool) -> (Rect, Option<Rect>, Option<Rect>) {
    let card = Rect::from_min_size(area.min, Vec2::new(area.width(), 62.0));
    let check = Rect::from_min_size(Pos2::new(card.right() - 206.0, card.center().y - 13.0), Vec2::new(92.0, 26.0));
    let write = Rect::from_min_size(Pos2::new(card.right() - 106.0, card.center().y - 13.0), Vec2::new(94.0, 26.0));
    if tool_present {
        (card, Some(check), Some(write))
    } else {
        (card, None, None)
    }
}

fn small_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, kind: ButtonKind) -> bool {
    let response = widgets::put(ui, rect, |ui| widgets::button(ui, theme, ty, focus, label, kind));
    let focused = focus.ring == Some(response.rect);
    widgets::activated(ui.ctx(), &response, focused)
}

fn driver_label(device: &Device) -> String {
    match device.driver_state {
        DriverState::Missing => "no driver".into(),
        DriverState::Failed => "driver failed".into(),
        DriverState::Unknown => {
            if device.driver.is_empty() { "driver unknown".into() } else { device.driver.clone() }
        }
        _ => {
            if device.driver.is_empty() { device.driver_state.label().into() } else { device.driver.clone() }
        }
    }
}

fn driver_fill(theme: &Theme, device: &Device) -> egui::Color32 {
    if device.driver_state.is_issue() { theme.colors.warning().gamma_multiply(0.16) } else { theme.colors.surface(2) }
}

fn driver_color(theme: &Theme, device: &Device) -> egui::Color32 {
    if device.driver_state.is_issue() { theme.colors.warning() } else { theme.colors.text_secondary() }
}

fn health_color(theme: &Theme, health: Health) -> egui::Color32 {
    match health {
        Health::Good => theme.colors.text_secondary(),
        Health::Aged | Health::Warning => theme.colors.warning(),
        Health::Failed => theme.colors.danger(),
        Health::Unknown => theme.colors.text_tertiary(),
    }
}

fn severity_color(theme: &Theme, severity: Severity) -> egui::Color32 {
    match severity {
        Severity::Urgent => theme.colors.danger(),
        Severity::Attention => theme.colors.warning(),
        Severity::Info => theme.colors.accent(),
    }
}

fn diag_color(theme: &Theme, state: DiagState) -> egui::Color32 {
    match state {
        DiagState::Pass => theme.colors.success(),
        DiagState::Attention | DiagState::Failed => theme.colors.warning(),
        DiagState::Running => theme.colors.accent(),
        DiagState::Unavailable => theme.colors.text_tertiary(),
        DiagState::Idle => theme.colors.text_tertiary(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window is 960x640 (WindowId::Hardware). These are the same margins
    /// the draw path uses: a 196 px rail, 24 px content margins, 18 px top and
    /// 16 px bottom, a 70 px header block, and a scroll area 12 px narrower
    /// than its body.
    #[test]
    fn the_firmware_card_and_its_buttons_fit_a_960x640_window() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 640.0));
        let content = Rect::from_min_max(Pos2::new(196.0 + 24.0, 18.0), Pos2::new(960.0 - 24.0, 640.0 - 16.0));
        let body = Rect::from_min_max(Pos2::new(content.left(), content.top() + 70.0), content.max);
        let area = Rect::from_min_size(body.min, Vec2::new(body.width() - 12.0, 79.0));
        let (card, check, write) = firmware_layout(area, true);
        assert!(screen.contains_rect(card), "card {card:?} outside {screen:?}");
        assert!(area.contains_rect(card), "card {card:?} outside its scroll area {area:?}");
        let check = check.expect("fwupd present must draw Check");
        let write = write.expect("fwupd present must draw Write");
        assert!(screen.contains_rect(check) && screen.contains_rect(write), "a button is outside the window");
        assert!(card.contains_rect(check) && card.contains_rect(write), "a button is outside the card");
        assert!(check.right() < write.left(), "buttons overlap: {check:?} {write:?}");
        assert!(check.width() >= 92.0 && write.width() >= 94.0);
        assert!(card.width() - 300.0 > 0.0, "the firmware note has no room: {}", card.width());
        let (_, none_check, none_write) = firmware_layout(area, false);
        assert!(none_check.is_none() && none_write.is_none(), "buttons drawn without fwupd");
    }

    #[test]
    fn the_export_and_rescan_buttons_do_not_overlap_at_960x640() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 640.0));
        let content = Rect::from_min_max(Pos2::new(220.0, 18.0), Pos2::new(936.0, 624.0));
        let rescan = Rect::from_min_size(Pos2::new(content.right() - 92.0, content.top() - 2.0), Vec2::new(92.0, 28.0));
        let export = Rect::from_min_size(Pos2::new(content.right() - 224.0, content.top() - 2.0), Vec2::new(124.0, 28.0));
        assert!(export.right() < rescan.left(), "export {export:?} overlaps rescan {rescan:?}");
        assert!(screen.contains_rect(export) && screen.contains_rect(rescan), "a header button leaves the window");
    }
}
