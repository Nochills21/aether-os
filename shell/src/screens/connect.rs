//! Aether Connect: paired devices, pairing codes, capabilities, transfers.
//!
//! The dashboard reads the engine in `connect.rs`. A device is never shown as
//! trusted without pairing, a restricted iOS capability is shown as restricted,
//! and a digest is only called verified when the receiver reported one.

use crate::app::Cmd;
use crate::connect::{Capability, Connect, Device, Integrity, LinkState, Section, TransferState};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(
    connect: &mut Connect,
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
        "Aether Connect",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 48.0),
        Align2::LEFT_TOP,
        if connect.service { "local link · encrypted" } else { "service not installed" },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let active = connect.section;
    let mut y = sidebar.top() + 84.0;
    painter.text(
        Pos2::new(sidebar.left() + 18.0, y),
        Align2::LEFT_TOP,
        "CONNECT",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 22.0;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 32.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("connect-nav", index)), Sense::click());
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
            Section::Devices => (connect.devices.len().to_string(), theme.colors.text_secondary()),
            Section::Transfers => (connect.active_transfers().to_string(), theme.colors.text_secondary()),
            Section::Security => (connect.paired().to_string(), theme.colors.text_secondary()),
            Section::Overview => (String::new(), theme.colors.text_secondary()),
        };
        if !badge.is_empty() {
            let chip = Rect::from_min_size(Pos2::new(row.right() - 34.0, row.center().y - 8.0), Vec2::new(26.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
            painter.text(chip.center(), Align2::CENTER_CENTER, badge, ty.regular(ty.caption), tone);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            connect.section = *section;
            connect.notice = None;
        }
    }

    let foot = Rect::from_min_size(
        Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 118.0),
        Vec2::new(sidebar_w - 24.0, 106.0),
    );
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(1));
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 12.0),
        Align2::LEFT_TOP,
        "Transport",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(foot.left() + 12.0, foot.top() + 28.0),
        Align2::LEFT_TOP,
        "Noise IK · per-device keys",
        ty.regular(ty.meta),
        theme.colors.text_primary(),
    );
    for (index, line) in ["Local link only.", "Pairing asks first.", "No credentials sync."].iter().enumerate() {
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
    let refresh = Rect::from_min_size(Pos2::new(content.right() - 96.0, top - 2.0), Vec2::new(96.0, 28.0));
    if small_button(ui, theme, ty, focus, refresh, "Scan again", ButtonKind::Secondary) {
        cmds.push(Cmd::ConnectRefresh);
    }
    top += 30.0;
    let intro = match active {
        Section::Overview => "Who is connected, what they may do, and what is moving right now.",
        Section::Devices => "Nearby and paired devices. Pairing needs the same code on both screens.",
        Section::Transfers => "Files leaving or arriving, the digest behind them, and pause, resume or cancel.",
        Section::Security => "Every capability separately, the keys behind them, and how access ends.",
    };
    painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, intro, ty.regular(ty.body), theme.colors.text_secondary());
    top += 28.0;

    if let Some(pairing) = connect.pairing.clone() {
        let banner = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 46.0));
        painter.rect_filled(banner, theme.radii().component("card"), theme.colors.accent().gamma_multiply(0.14));
        painter.rect_stroke(banner, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent().gamma_multiply(0.5)));
        painter.text(
            Pos2::new(banner.left() + 14.0, banner.center().y),
            Align2::LEFT_CENTER,
            format!("Pairing {} · code {}", pairing.device_name, pairing.code),
            ty.medium(ty.meta),
            theme.colors.text_primary(),
        );
        let open = Rect::from_min_size(Pos2::new(banner.right() - 96.0, banner.center().y - 12.0), Vec2::new(84.0, 24.0));
        if small_button(ui, theme, ty, focus, open, "Open Devices", ButtonKind::Ghost) {
            connect.section = Section::Devices;
        }
        top = banner.bottom() + 12.0;
    }

    if let Some(notice) = &connect.notice {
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
        Section::Overview => overview(connect, theme, ty, ui, &painter, content, top, focus, cmds),
        Section::Devices => devices(connect, theme, ty, ui, content, top, focus, cmds),
        Section::Transfers => transfers(connect, theme, ty, ui, content, top, focus, cmds),
        Section::Security => security(connect, theme, ty, ui, content, top, focus, cmds),
    }
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(
    connect: &mut Connect,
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
    let total = if connect.plan.is_some() { 900.0 } else { 640.0 };
    scrolled(ui, body, total, "connect-overview", |ui, origin, area| {
        let p = ui.painter().clone();
        let gap = 10.0;
        let card_w = (area.width() - gap * 3.0) / 4.0;
        let stats = [
            ("Paired", connect.paired().to_string(), "mutually authenticated".into(), theme.colors.text_primary()),
            ("Connected", connect.connected().to_string(), "on this network".into(), theme.colors.success()),
            ("Active transfers", connect.active_transfers().to_string(), format!("{} verified", connect.verified()), theme.colors.text_primary()),
            ("Nearby", connect.devices.iter().filter(|device| device.state == LinkState::Available).count().to_string(), "waiting to pair".into(), theme.colors.text_primary()),
        ];
        let mut y = origin.y;
        for (index, (label, value, note, color)) in stats.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (card_w + gap), y), Vec2::new(card_w, 80.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 11.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 28.0), Align2::LEFT_TOP, value, ty.semibold(theme.typ().heading), *color);
            p.text(
                Pos2::new(rect.left() + 12.0, rect.bottom() - 22.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, note, ty.regular(ty.caption), rect.width() - 24.0),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        y += 92.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "CONNECTED DEVICES", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        let paired: Vec<Device> = connect.devices.iter().filter(|device| device.is_paired()).cloned().collect();
        if paired.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 52.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.center().y), Align2::LEFT_CENTER, "No device is paired yet. Pair one from Devices or a QR code.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 62.0;
        } else {
            for device in paired.iter().take(3) {
                device_row(&p, theme, ty, area, y, device);
                y += 64.0;
            }
        }

        if connect.plan.is_none() {
        let (headline, body_text) = advice(connect);
        let ai = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 96.0));
        card(&p, theme, ai);
        p.text(Pos2::new(ai.left() + 14.0, ai.top() + 10.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(ai.left() + 84.0, ai.top() + 10.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &headline, ty.medium(ty.meta), ai.width() - 110.0), ty.medium(ty.meta), theme.colors.text_primary());
        for (index, line) in widgets::wrap_lines(&p, &body_text, ty.regular(ty.caption), ai.width() - 30.0).into_iter().take(2).enumerate() {
            p.text(Pos2::new(ai.left() + 14.0, ai.top() + 30.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        let field = Rect::from_min_size(Pos2::new(ai.left() + 14.0, ai.bottom() - 30.0), Vec2::new(ai.width() - 140.0, 22.0));
        p.rect_filled(field, theme.radii().component("control"), theme.colors.surface(2));
        p.rect_stroke(field, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
        let text_rect = field.shrink2(Vec2::new(7.0, 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
        let edit = child.add(
            egui::TextEdit::singleline(&mut connect.ask)
                .hint_text("Send the review to my phone")
                .font(ty.regular(ty.caption))
                .frame(false)
                .desired_width(text_rect.width())
                .margin(Vec2::new(0.0, 2.0)),
        );
        if edit.has_focus() {
            widgets::focus_ring(&p, theme, field);
        }
        let plan = Rect::from_min_size(Pos2::new(ai.right() - 112.0, ai.bottom() - 30.0), Vec2::new(98.0, 22.0));
        if small_button(ui, theme, ty, focus, plan, "Plan it", ButtonKind::Secondary) {
            cmds.push(Cmd::ConnectPlan(connect.ask.clone()));
        }
        y = ai.bottom() + 14.0;
        }

        if let Some(plan) = connect.plan.clone() {
            let height = 58.0 + plan.files.len().max(1) as f32 * 18.0 + 30.0;
            let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), height));
            card(&p, theme, rect);
            p.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent().gamma_multiply(0.5)));
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, "PROPOSED TRANSFER", ty.medium(ty.caption), theme.colors.accent());
            p.text(Pos2::new(rect.left() + 14.0, rect.top() + 28.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &format!("To {}", plan.device_name), ty.medium(ty.body), rect.width() - 30.0), ty.medium(ty.body), theme.colors.text_primary());
            let mut file_y = rect.top() + 46.0;
            if plan.files.is_empty() {
                p.text(Pos2::new(rect.left() + 14.0, file_y), Align2::LEFT_TOP, "No matching file in the outbox.", ty.regular(ty.caption), theme.colors.text_tertiary());
            } else {
                for file in plan.files.iter().take(3) {
                    let name = file.rsplit('/').next().unwrap_or(file);
                    p.text(Pos2::new(rect.left() + 14.0, file_y), Align2::LEFT_TOP, widgets::ellipsis(&p, name, ty.regular(ty.caption), rect.width() - 120.0), ty.regular(ty.caption), theme.colors.text_primary());
                    file_y += 20.0;
                }
            }
            if plan.sensitive {
                p.text(Pos2::new(rect.right() - 14.0, rect.top() + 10.0), Align2::RIGHT_TOP, "sensitive file", ty.regular(ty.caption), theme.colors.warning());
            }
            let approve = Rect::from_min_size(Pos2::new(rect.right() - 196.0, rect.bottom() - 30.0), Vec2::new(100.0, 24.0));
            if small_button(ui, theme, ty, focus, approve, "Approve…", ButtonKind::Primary) {
                cmds.push(Cmd::ConnectPlanRun);
            }
            let dismiss = Rect::from_min_size(Pos2::new(rect.right() - 88.0, rect.bottom() - 30.0), Vec2::new(76.0, 24.0));
            if small_button(ui, theme, ty, focus, dismiss, "Dismiss", ButtonKind::Ghost) {
                cmds.push(Cmd::ConnectPlanDismiss);
            }
        }
    });
}

fn advice(connect: &Connect) -> (String, String) {
    if !connect.loaded {
        return ("Reading nearby devices".into(), "Aether is asking the local service which devices are on this network. Nothing is connected by looking.".into());
    }
    if !connect.service {
        return (
            "Aether Connect is not installed".into(),
            "The local connect service is missing. Discovery and transfers stay off rather than pretending to work.".into(),
        );
    }
    if let Some(hint) = connect.hints.first() {
        return (hint.title.clone(), hint.body.clone());
    }
    (
        "Every paired device is reachable".into(),
        "Files are checked with a digest at the receiver. Clipboard and messages never carry passwords or keys.".into(),
    )
}

fn device_row(painter: &egui::Painter, theme: &Theme, ty: &Type, area: Rect, y: f32, device: &Device) {
    let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 56.0));
    card(painter, theme, rect);
    painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 8.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &device.name, ty.medium(ty.meta), rect.width() - 260.0), ty.medium(ty.meta), theme.colors.text_primary());
    let meta = format!("{} · {} · {}", device.kind.label(), device.os.label(), device.transport_labels());
    painter.text(Pos2::new(rect.left() + 12.0, rect.top() + 26.0), Align2::LEFT_TOP, widgets::ellipsis(painter, &meta, ty.regular(ty.caption), rect.width() - 260.0), ty.regular(ty.caption), theme.colors.text_secondary());
    painter.text(
        Pos2::new(rect.left() + 12.0, rect.top() + 42.0),
        Align2::LEFT_TOP,
        format!("{} · {} · {} capabilities", device.state.label(), device.quality_label(), device.enabled_caps()),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    if let Some(battery) = device.battery {
        painter.text(Pos2::new(rect.right() - 14.0, rect.top() + 10.0), Align2::RIGHT_TOP, format!("{battery}%"), ty.mono(ty.caption), theme.colors.text_secondary());
    }
    painter.text(
        Pos2::new(rect.right() - 14.0, rect.bottom() - 10.0),
        Align2::RIGHT_BOTTOM,
        if device.is_connected() { "connected" } else { "paired" },
        ty.regular(ty.caption),
        if device.is_connected() { theme.colors.success() } else { theme.colors.text_tertiary() },
    );
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

fn devices(connect: &mut Connect, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 640.0, "connect-devices", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;

        if let Some(pairing) = connect.pairing.clone() {
            let pair = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 132.0));
            card(&p, theme, pair);
            p.rect_stroke(pair, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent().gamma_multiply(0.6)));
            p.text(Pos2::new(pair.left() + 14.0, pair.top() + 10.0), Align2::LEFT_TOP, "PAIRING", ty.medium(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(pair.left() + 14.0, pair.top() + 28.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &pairing.device_name, ty.medium(ty.body), pair.width() - 200.0), ty.medium(ty.body), theme.colors.text_primary());
            p.text(Pos2::new(pair.left() + 14.0, pair.top() + 50.0), Align2::LEFT_TOP, "The same code must appear on the other device.", ty.regular(ty.caption), theme.colors.text_secondary());
            p.text(Pos2::new(pair.left() + 14.0, pair.top() + 74.0), Align2::LEFT_TOP, &pairing.code, ty.semibold(theme.typ().display), theme.colors.accent());
            p.text(Pos2::new(pair.left() + 140.0, pair.top() + 84.0), Align2::LEFT_TOP, if pairing.attempts > 0 { format!("{} wrong attempt(s)", pairing.attempts) } else { "waiting for your confirmation".into() }, ty.regular(ty.caption), if pairing.attempts > 0 { theme.colors.warning() } else { theme.colors.text_tertiary() });
            let field = Rect::from_min_size(Pos2::new(pair.right() - 300.0, pair.top() + 30.0), Vec2::new(120.0, 26.0));
            p.rect_filled(field, theme.radii().component("control"), theme.colors.surface(2));
            p.rect_stroke(field, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
            let text_rect = field.shrink2(Vec2::new(8.0, 3.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
            let edit = child.add(
                egui::TextEdit::singleline(&mut connect.code_input)
                    .hint_text("code from device")
                    .font(ty.regular(ty.meta))
                    .frame(false)
                    .desired_width(text_rect.width())
                    .margin(Vec2::new(0.0, 3.0)),
            );
            if edit.has_focus() {
                widgets::focus_ring(&p, theme, field);
            }
            let confirm = Rect::from_min_size(Pos2::new(pair.right() - 168.0, pair.top() + 30.0), Vec2::new(72.0, 26.0));
            if small_button(ui, theme, ty, focus, confirm, "Confirm", ButtonKind::Primary) {
                cmds.push(Cmd::ConnectConfirmPair(connect.code_input.clone()));
            }
            let cancel = Rect::from_min_size(Pos2::new(pair.right() - 168.0, pair.top() + 64.0), Vec2::new(72.0, 24.0));
            if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Ghost) {
                cmds.push(Cmd::ConnectCancelPair);
            }
            y += 144.0;
        }

        for device in connect.devices.clone() {
            let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 7.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &device.name, ty.medium(ty.meta), rect.width() - 330.0), ty.medium(ty.meta), theme.colors.text_primary());
            p.text(
                Pos2::new(rect.left() + 12.0, rect.top() + 24.0),
                Align2::LEFT_TOP,
                format!("{} · {} · {}", device.kind.label(), device.os.label(), device.address),
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            p.text(
                Pos2::new(rect.left() + 12.0, rect.top() + 40.0),
                Align2::LEFT_TOP,
                format!("{} · {} · {} · {}", device.state.label(), device.quality_label(), device.transport_labels(), device.fingerprint),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            let mut x = rect.right() - 12.0;
            if device.is_paired() {
                let revoke = Rect::from_min_size(Pos2::new(x - 76.0, rect.center().y - 12.0), Vec2::new(76.0, 24.0));
                if small_button(ui, theme, ty, focus, revoke, "Revoke", ButtonKind::Ghost) {
                    cmds.push(Cmd::ConnectRevoke(device.id.clone()));
                }
                x -= 84.0;
                let toggle = if device.is_connected() { "Disconnect" } else { "Connect" };
                let button = Rect::from_min_size(Pos2::new(x - 96.0, rect.center().y - 12.0), Vec2::new(96.0, 24.0));
                if small_button(ui, theme, ty, focus, button, toggle, ButtonKind::Secondary) {
                    cmds.push(Cmd::ConnectToggle(device.id.clone()));
                }
            } else if device.state == LinkState::Available {
                let pair = Rect::from_min_size(Pos2::new(x - 76.0, rect.center().y - 12.0), Vec2::new(76.0, 24.0));
                if small_button(ui, theme, ty, focus, pair, "Pair", ButtonKind::Primary) {
                    cmds.push(Cmd::ConnectBeginPair(device.id.clone()));
                }
            }
            y += 70.0;
        }

        let qr = Rect::from_min_size(Pos2::new(area.left(), y + 6.0), Vec2::new(area.width(), 74.0));
        card(&p, theme, qr);
        p.text(Pos2::new(qr.left() + 14.0, qr.top() + 10.0), Align2::LEFT_TOP, "PAIR WITH A QR CODE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(qr.left() + 14.0, qr.top() + 28.0), Align2::LEFT_TOP, "Paste the code shown by the other device. Only a local address is accepted.", ty.regular(ty.caption), theme.colors.text_secondary());
        let field = Rect::from_min_size(Pos2::new(qr.left() + 14.0, qr.top() + 44.0), Vec2::new(qr.width() - 132.0, 22.0));
        p.rect_filled(field, theme.radii().component("control"), theme.colors.surface(2));
        let text_rect = field.shrink2(Vec2::new(7.0, 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
        let edit = child.add(
            egui::TextEdit::singleline(&mut connect.qr)
                .hint_text("aether://pair?id=…&addr=192.168.1.40&key=…")
                .font(ty.regular(ty.caption))
                .frame(false)
                .desired_width(text_rect.width())
                .margin(Vec2::new(0.0, 2.0)),
        );
        if edit.has_focus() {
            widgets::focus_ring(&p, theme, field);
        }
        let scan = Rect::from_min_size(Pos2::new(qr.right() - 104.0, qr.top() + 44.0), Vec2::new(90.0, 22.0));
        if small_button(ui, theme, ty, focus, scan, "Pair code", ButtonKind::Secondary) {
            cmds.push(Cmd::ConnectQr(connect.qr.clone()));
        }
    });
}

// ---------------------------------------------------------------------------
// Transfers
// ---------------------------------------------------------------------------

fn transfers(connect: &mut Connect, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 700.0, "connect-transfers", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;

        let target = connect
            .devices
            .iter()
            .find(|device| device.is_connected() && device.cap_enabled(Capability::Files))
            .cloned();
        let outbox = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 88.0));
        card(&p, theme, outbox);
        p.text(Pos2::new(outbox.left() + 14.0, outbox.top() + 10.0), Align2::LEFT_TOP, "SEND FROM THE OUTBOX", ty.medium(ty.caption), theme.colors.text_tertiary());
        match &target {
            Some(device) => {
                p.text(
                    Pos2::new(outbox.left() + 14.0, outbox.top() + 28.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(&p, &format!("To {} · every file is checked with a digest at the receiver", device.name), ty.regular(ty.caption), outbox.width() - 30.0),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                if connect.outbox.is_empty() {
                    p.text(Pos2::new(outbox.left() + 14.0, outbox.top() + 54.0), Align2::LEFT_TOP, "The outbox is empty.", ty.regular(ty.caption), theme.colors.text_tertiary());
                } else {
                    let chip_w = (outbox.width() - 28.0) / 3.0;
                    for (index, path) in connect.outbox.iter().take(3).enumerate() {
                        let name = path.rsplit('/').next().unwrap_or(path).to_string();
                        let chip = Rect::from_min_size(Pos2::new(outbox.left() + 14.0 + index as f32 * chip_w, outbox.top() + 50.0), Vec2::new(chip_w - 8.0, 26.0));
                        p.rect_filled(chip, theme.radii().component("control"), theme.colors.surface(2));
                        p.text(chip.center(), Align2::CENTER_CENTER, widgets::ellipsis(&p, &name, ty.regular(ty.caption), chip.width() - 14.0), ty.regular(ty.caption), theme.colors.text_primary());
                        let response = ui.interact(chip, egui::Id::new(("connect-send", index)), Sense::click());
                        let focused = focus.register(response.id, chip);
                        if focused {
                            widgets::focus_ring(&p, theme, chip);
                        }
                        if widgets::activated(ui.ctx(), &response, focused) {
                            cmds.push(Cmd::ConnectSend(device.id.clone(), path.clone()));
                        }
                    }
                }
            }
            None => {
                p.text(Pos2::new(outbox.left() + 14.0, outbox.top() + 34.0), Align2::LEFT_TOP, "Connect a paired device with file transfer enabled to send something.", ty.regular(ty.meta), theme.colors.text_secondary());
            }
        }
        y += 100.0;

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "TRANSFER ACTIVITY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(area.right(), y), Align2::RIGHT_TOP, format!("{} verified", connect.verified()), ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 20.0;

        if connect.transfers.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 52.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.center().y), Align2::LEFT_CENTER, "Nothing has moved yet.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 62.0;
        } else {
            for transfer in connect.transfers.clone().iter().rev() {
                let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 72.0));
                card(&p, theme, rect);
                p.text(Pos2::new(rect.left() + 12.0, rect.top() + 7.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &transfer.name, ty.medium(ty.meta), rect.width() - 320.0), ty.medium(ty.meta), theme.colors.text_primary());
                p.text(
                    Pos2::new(rect.left() + 12.0, rect.top() + 24.0),
                    Align2::LEFT_TOP,
                    format!("{} · {} · {}", transfer.direction.label(), transfer.device_name, transfer.size_label()),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                let bar = Rect::from_min_size(Pos2::new(rect.left() + 12.0, rect.top() + 44.0), Vec2::new(rect.width() - 320.0, 4.0));
                p.rect_filled(bar, theme.radii().xs, theme.colors.surface(3));
                p.rect_filled(
                    Rect::from_min_size(bar.min, Vec2::new(bar.width() * transfer.percent(), bar.height())),
                    theme.radii().xs,
                    match transfer.state {
                        TransferState::Failed(_) | TransferState::Cancelled => theme.colors.warning(),
                        _ => theme.colors.accent(),
                    },
                );
                let status = match &transfer.state {
                    TransferState::Failed(error) => format!("failed: {error}"),
                    other => other.label().to_string(),
                };
                let tone = match (&transfer.state, transfer.integrity) {
                    (TransferState::Done, Integrity::Verified) => theme.colors.success(),
                    (TransferState::Done, _) => theme.colors.warning(),
                    (TransferState::Failed(_), _) => theme.colors.danger(),
                    _ => theme.colors.text_secondary(),
                };
                p.text(Pos2::new(rect.left() + 12.0, rect.top() + 54.0), Align2::LEFT_TOP, format!("{status} · {}", transfer.integrity.label()), ty.regular(ty.caption), tone);
                if !transfer.note.is_empty() {
                    p.text(Pos2::new(rect.left() + 200.0, rect.top() + 54.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &transfer.note, ty.regular(ty.caption), rect.width() - 520.0), ty.regular(ty.caption), theme.colors.text_tertiary());
                }
                let mut x = rect.right() - 12.0;
                let cancel = Rect::from_min_size(Pos2::new(x - 62.0, rect.center().y - 12.0), Vec2::new(62.0, 24.0));
                if !transfer.state.finished() && small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Ghost) {
                    cmds.push(Cmd::ConnectCancelTransfer(transfer.id));
                }
                x -= 70.0;
                if transfer.state == TransferState::Running {
                    let pause = Rect::from_min_size(Pos2::new(x - 62.0, rect.center().y - 12.0), Vec2::new(62.0, 24.0));
                    if small_button(ui, theme, ty, focus, pause, "Pause", ButtonKind::Secondary) {
                        cmds.push(Cmd::ConnectPause(transfer.id));
                    }
                } else if transfer.resumable() {
                    let resume = Rect::from_min_size(Pos2::new(x - 66.0, rect.center().y - 12.0), Vec2::new(66.0, 24.0));
                    if small_button(ui, theme, ty, focus, resume, "Resume", ButtonKind::Secondary) {
                        cmds.push(Cmd::ConnectResume(transfer.id));
                    }
                }
                y += 80.0;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// Security
// ---------------------------------------------------------------------------

fn security(connect: &mut Connect, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, top: f32, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let body = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    scrolled(ui, body, 760.0, "connect-security", |ui, origin, area| {
        let p = ui.painter().clone();
        let mut y = origin.y;

        let card_rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 106.0));
        card(&p, theme, card_rect);
        p.text(Pos2::new(card_rect.left() + 14.0, card_rect.top() + 10.0), Align2::LEFT_TOP, "HOW THIS CONNECTION IS PROTECTED", ty.medium(ty.caption), theme.colors.text_tertiary());
        let lines = [
            "Every session runs over Noise IK with a per-device key; pairing compares a short code on both screens.",
            "Discovery is limited to this local link; advertisements from public addresses are dropped and counted.",
            "Passwords, cookies and private keys are never a capability. Clipboard and message sync drop credential-like text.",
            "Any paired device can be revoked here, which removes its key and every capability at once.",
        ];
        for (index, line) in lines.iter().enumerate() {
            let dot = Pos2::new(card_rect.left() + 16.0, card_rect.top() + 34.0 + index as f32 * 17.0);
            p.circle_filled(dot, 2.5, theme.colors.success());
            p.text(Pos2::new(dot.x + 10.0, dot.y - 6.0), Align2::LEFT_TOP, widgets::ellipsis(&p, line, ty.regular(ty.caption), card_rect.width() - 40.0), ty.regular(ty.caption), theme.colors.text_secondary());
        }
        y += 118.0;

        if connect.rejections > 0 {
            let off = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 46.0));
            card(&p, theme, off);
            p.circle_filled(Pos2::new(off.left() + 16.0, off.center().y), 3.5, theme.colors.warning());
            p.text(Pos2::new(off.left() + 30.0, off.top() + 9.0), Align2::LEFT_TOP, "Off-link advertisements were ignored", ty.medium(ty.meta), theme.colors.text_primary());
            p.text(Pos2::new(off.left() + 30.0, off.top() + 27.0), Align2::LEFT_TOP, format!("{} dropped. Discovery never leaves this network.", connect.rejections), ty.regular(ty.caption), theme.colors.text_secondary());
            y += 58.0;
        }

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "CAPABILITIES BY DEVICE", ty.medium(ty.caption), theme.colors.text_tertiary());
        y += 20.0;
        for device in connect.devices.clone().iter().filter(|device| device.is_paired()) {
            let header = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 26.0));
            p.text(Pos2::new(header.left(), header.center().y), Align2::LEFT_CENTER, widgets::ellipsis(&p, &format!("{} · {}", device.name, device.os.label()), ty.medium(ty.meta), header.width() - 150.0), ty.medium(ty.meta), theme.colors.text_primary());
            let revoke = Rect::from_min_size(Pos2::new(header.right() - 76.0, header.center().y - 11.0), Vec2::new(76.0, 22.0));
            if small_button(ui, theme, ty, focus, revoke, "Revoke", ButtonKind::Ghost) {
                cmds.push(Cmd::ConnectRevoke(device.id.clone()));
            }
            y += 26.0;
            let mut x = area.left();
            let col_w = area.width() / 4.0;
            for (index, capability) in Capability::ALL.iter().enumerate() {
                if index % 4 == 0 && index > 0 {
                    y += 34.0;
                    x = area.left();
                }
                let chip = Rect::from_min_size(Pos2::new(x, y), Vec2::new(col_w - 8.0, 28.0));
                let cap = device.cap(*capability);
                let available = cap.is_some_and(|cap| cap.available);
                let enabled = cap.is_some_and(|cap| cap.enabled);
                let fill = if !available {
                    theme.colors.surface(1)
                } else if enabled {
                    theme.colors.accent().gamma_multiply(0.18)
                } else {
                    theme.colors.surface(2)
                };
                p.rect_filled(chip, theme.radii().component("control"), fill);
                p.text(
                    Pos2::new(chip.left() + 8.0, chip.center().y),
                    Align2::LEFT_CENTER,
                    widgets::ellipsis(&p, capability.label(), ty.regular(ty.caption), chip.width() - 50.0),
                    ty.regular(ty.caption),
                    if !available { theme.colors.text_disabled() } else { theme.colors.text_primary() },
                );
                let state = if !available { "restricted" } else if enabled { "on" } else { "off" };
                p.text(Pos2::new(chip.right() - 8.0, chip.center().y), Align2::RIGHT_CENTER, state, ty.regular(ty.caption), theme.colors.text_tertiary());
                let response = ui.interact(chip, egui::Id::new(("connect-cap", device.id.clone(), index)), Sense::click());
                let focused = focus.register(response.id, chip);
                if focused {
                    widgets::focus_ring(&p, theme, chip);
                }
                if widgets::activated(ui.ctx(), &response, focused) && available {
                    cmds.push(Cmd::ConnectCapability(device.id.clone(), *capability, !enabled));
                }
                x += col_w;
            }
            if let Some(hint) = device.caps.iter().find(|cap| !cap.available && !cap.note.is_empty()) {
                y += 36.0;
                p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, widgets::ellipsis(&p, &hint.note, ty.regular(ty.caption), area.width() - 10.0), ty.regular(ty.caption), theme.colors.text_tertiary());
            }
            y += 46.0;
        }

        let (headline, body_text) = advice(connect);
        let note = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 66.0));
        card(&p, theme, note);
        p.text(Pos2::new(note.left() + 14.0, note.top() + 10.0), Align2::LEFT_TOP, "AETHER", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(Pos2::new(note.left() + 74.0, note.top() + 10.0), Align2::LEFT_TOP, widgets::ellipsis(&p, &headline, ty.medium(ty.meta), note.width() - 92.0), ty.medium(ty.meta), theme.colors.text_primary());
        for (index, line) in widgets::wrap_lines(&p, &body_text, ty.regular(ty.caption), note.width() - 28.0).into_iter().take(2).enumerate() {
            p.text(Pos2::new(note.left() + 14.0, note.top() + 30.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
    });
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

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

fn small_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, kind: ButtonKind) -> bool {
    let response = widgets::put(ui, rect, |ui| widgets::button(ui, theme, ty, focus, label, kind));
    let focused = focus.ring == Some(response.rect);
    widgets::activated(ui.ctx(), &response, focused)
}
