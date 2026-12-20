//! Aether Network Center: links, Wi-Fi, VPN, DNS and proxy, and the tests a
//! person actually starts.
//!
//! The window reads [`crate::network::Network`]. Every control either reports
//! state or asks the engine for a [`crate::network::Pending`] change, which is
//! shown as an approval card before any command runs. Wi-Fi passwords are typed
//! into a masked field and never rendered again.

use crate::fonts::Type;
use crate::network::{
    format_rate, Change, DiagStatus, LinkState, Medium, Network, ProxyMode, Security, Section,
};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

pub fn draw(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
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
        "Aether Network",
        ty.semibold(theme.typ().heading),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(sidebar.left() + 18.0, sidebar.top() + 46.0),
        Align2::LEFT_TOP,
        if network.loaded { network.link.label() } else { "reading this machine" },
        ty.regular(ty.caption),
        if network.link == LinkState::Connected { theme.colors.success() } else { theme.colors.text_tertiary() },
    );

    let active = network.section;
    let mut y = sidebar.top() + 82.0;
    painter.text(
        Pos2::new(sidebar.left() + 18.0, y),
        Align2::LEFT_TOP,
        "NETWORK",
        ty.medium(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 22.0;
    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, y + index as f32 * 32.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(row, egui::Id::new(("network-nav", index)), Sense::click());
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
            Section::Wifi => {
                let count = network.wifi.len();
                if count > 0 { count.to_string() } else { String::new() }
            }
            Section::Vpn => {
                let count = network.vpns.iter().filter(|vpn| vpn.active).count();
                if count > 0 { count.to_string() } else { String::new() }
            }
            Section::Diagnostics => {
                let failed = network.diagnostics.iter().filter(|check| check.status == DiagStatus::Fail).count();
                if failed > 0 { failed.to_string() } else { String::new() }
            }
            _ => String::new(),
        };
        if !badge.is_empty() {
            let chip = Rect::from_min_size(Pos2::new(row.right() - 38.0, row.center().y - 8.0), Vec2::new(30.0, 16.0));
            painter.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(2));
            let color = if *section == Section::Diagnostics { theme.colors.warning() } else { theme.colors.text_secondary() };
            painter.text(chip.center(), Align2::CENTER_CENTER, badge, ty.regular(ty.caption), color);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            network.section = *section;
            network.notice = None;
            network.answer = None;
            network.auth_ssid = None;
            network.auth_error = None;
        }
    }

    // Honesty footer: which service is behind the controls.
    let foot = Rect::from_min_size(Pos2::new(sidebar.left() + 12.0, sidebar.bottom() - 128.0), Vec2::new(sidebar_w - 24.0, 116.0));
    painter.rect_filled(foot, theme.radii().component("card"), theme.colors.surface(2));
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 10.0), Align2::LEFT_TOP, "Backed by", ty.medium(ty.caption), theme.colors.text_tertiary());
    let service = if network.support.nmcli { "NetworkManager" } else { "no networking service" };
    painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 28.0), Align2::LEFT_TOP, service, ty.regular(ty.meta), theme.colors.text_primary());
    for (index, line) in ["Secrets stay local.", "Changes ask first.", "A VPN is not anonymity."].iter().enumerate() {
        painter.text(
            Pos2::new(foot.left() + 12.0, foot.top() + 50.0 + index as f32 * 17.0),
            Align2::LEFT_TOP,
            *line,
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }

    let content = Rect::from_min_max(Pos2::new(sidebar.right() + 24.0, body.top() + 18.0), Pos2::new(body.right() - 24.0, body.bottom() - 14.0));
    let mut top = content.top();
    let heading = painter.text(Pos2::new(content.left(), top), Align2::LEFT_TOP, active.label(), ty.semibold(theme.typ().section), theme.colors.text_primary());
    top = heading.bottom() + 6.0;
    // The intro wraps under the heading instead of running into the buttons.
    let intro = painter.layout(active.intro().to_string(), ty.regular(ty.body), theme.colors.text_secondary(), (content.width() - 220.0).max(240.0));
    let intro_h = intro.size().y;
    painter.galley(Pos2::new(content.left(), top), intro, theme.colors.text_secondary());
    top += intro_h + 10.0;

    // Header actions, per section.
    let mut refresh = Rect::from_min_size(Pos2::new(content.right() - 96.0, content.top() - 4.0), Vec2::new(96.0, 28.0));
    match active {
        Section::Diagnostics => {
            let tests = Rect::from_min_size(Pos2::new(content.right() - 206.0, content.top() - 4.0), Vec2::new(98.0, 28.0));
            if small_button(ui, theme, ty, focus, tests, if network.diagnosing { "Testing…" } else { "Run tests" }, ButtonKind::Primary) && !network.diagnosing {
                network.run_diagnostics();
            }
            let measure = Rect::from_min_size(Pos2::new(content.right() - 100.0, content.top() - 4.0), Vec2::new(100.0, 28.0));
            if small_button(ui, theme, ty, focus, measure, if network.measuring { "Measuring…" } else { "Measure speed" }, ButtonKind::Secondary) && !network.measuring {
                network.measure_internet();
            }
            refresh = Rect::from_min_size(Pos2::new(content.right() - 100.0, content.top() - 4.0), Vec2::new(100.0, 28.0));
            let _ = refresh;
        }
        _ => {
            if small_button(ui, theme, ty, focus, refresh, if network.loading { "Reading…" } else { "Rescan" }, ButtonKind::Secondary) {
                network.refresh();
            }
        }
    }

    if let Some(notice) = network.notice.clone() {
        let banner = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 28.0));
        painter.rect_filled(banner, theme.radii().component("control"), theme.colors.surface(2));
        painter.text(
            Pos2::new(banner.left() + 10.0, banner.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &notice, ty.regular(ty.meta), banner.width() - 30.0),
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let close = Rect::from_min_size(Pos2::new(banner.right() - 26.0, banner.center().y - 9.0), Vec2::new(20.0, 18.0));
        painter.text(close.center(), Align2::CENTER_CENTER, "×", ty.regular(ty.meta), theme.colors.text_tertiary());
        if click(ui, theme, focus, close, "network-notice-close") {
            network.notice = None;
        }
        top += 36.0;
    }

    // Approval: nothing changes without this card and its Apply press.
    if network.pending.is_some() {
        top = approval_card(network, theme, ty, ui, &painter, content, top, focus) + 12.0;
    }

    // Masked Wi-Fi key entry, only while joining the chosen network.
    if network.auth_ssid.is_some() {
        top = auth_card(network, theme, ty, ui, &painter, content, top, focus) + 12.0;
    }

    let area = Rect::from_min_max(Pos2::new(content.left(), top), content.max);
    match active {
        Section::Overview => overview(network, theme, ty, ui, area, focus),
        Section::Wifi => wifi(network, theme, ty, ui, area, focus),
        Section::Ethernet => ethernet(network, theme, ty, ui, area, focus),
        Section::Vpn => vpn(network, theme, ty, ui, area, focus),
        Section::Settings => settings(network, theme, ty, ui, area, focus),
        Section::Diagnostics => diagnostics(network, theme, ty, ui, area, focus),
    }
}

// ---------------------------------------------------------------------------
// Approval and key entry
// ---------------------------------------------------------------------------

fn approval_card(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, content: Rect, top: f32, focus: &mut Focus) -> f32 {
    let Some(pending) = network.pending.clone() else { return top };
    let rect = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 104.0));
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
    let apply = Rect::from_min_size(Pos2::new(rect.right() - 178.0, rect.bottom() - 32.0), Vec2::new(82.0, 24.0));
    if small_button(ui, theme, ty, focus, apply, "Apply", ButtonKind::Primary) {
        network.approve();
    }
    let cancel = Rect::from_min_size(Pos2::new(rect.right() - 88.0, rect.bottom() - 32.0), Vec2::new(76.0, 24.0));
    if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Ghost) {
        network.cancel_pending();
    }
    rect.bottom()
}

fn auth_card(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, painter: &egui::Painter, content: Rect, top: f32, focus: &mut Focus) -> f32 {
    let Some(ssid) = network.auth_ssid.clone() else { return top };
    let security = network.wifi.iter().find(|network| network.ssid == ssid).map(|network| network.security).unwrap_or(Security::Wpa2);
    let rect = Rect::from_min_size(Pos2::new(content.left(), top), Vec2::new(content.width(), 92.0));
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(2));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
    painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 10.0), Align2::LEFT_TOP, "SECURE KEY", ty.medium(ty.caption), theme.colors.text_tertiary());
    painter.text(
        Pos2::new(rect.left() + 14.0, rect.top() + 28.0),
        Align2::LEFT_TOP,
        format!("Join “{ssid}” · {}", security.label()),
        ty.medium(ty.body),
        theme.colors.text_primary(),
    );
    let field_rect = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 50.0), Vec2::new(rect.width() - 250.0, 26.0));
    painter.rect_filled(field_rect, theme.radii().component("control"), theme.colors.surface(1));
    painter.rect_stroke(field_rect, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
    let text_rect = field_rect.shrink2(Vec2::new(8.0, 3.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let edit = child.add(
        egui::TextEdit::singleline(&mut network.auth_password)
            .password(true)
            .hint_text("network key")
            .font(ty.regular(ty.meta))
            .frame(false)
            .desired_width(text_rect.width())
            .margin(Vec2::new(0.0, 2.0)),
    );
    if edit.has_focus() {
        widgets::focus_ring(painter, theme, field_rect);
    }
    let join = Rect::from_min_size(Pos2::new(rect.right() - 220.0, rect.top() + 50.0), Vec2::new(84.0, 26.0));
    if small_button(ui, theme, ty, focus, join, "Join", ButtonKind::Primary) {
        let password = network.auth_password.clone();
        network.request_wifi(&ssid, security, password);
    }
    let cancel = Rect::from_min_size(Pos2::new(rect.right() - 126.0, rect.top() + 50.0), Vec2::new(80.0, 26.0));
    if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Ghost) {
        network.auth_ssid = None;
        network.auth_password.clear();
        network.auth_error = None;
    }
    if let Some(error) = &network.auth_error {
        painter.text(
            Pos2::new(rect.left() + 14.0, rect.bottom() - 16.0),
            Align2::LEFT_TOP,
            error,
            ty.regular(ty.caption),
            theme.colors.warning(),
        );
    }
    rect.bottom()
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 720.0, "network-overview", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        // Hero: what this machine is on.
        let hero = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 96.0));
        card(&p, theme, hero);
        p.circle_filled(Pos2::new(hero.left() + 22.0, hero.top() + 26.0), 5.0, link_color(theme, network.link));
        p.text(
            Pos2::new(hero.left() + 38.0, hero.top() + 14.0),
            Align2::LEFT_TOP,
            network.link.label(),
            ty.semibold(theme.typ().heading),
            theme.colors.text_primary(),
        );
        p.text(
            Pos2::new(hero.left() + 38.0, hero.top() + 44.0),
            Align2::LEFT_TOP,
            if let Some(interface) = network.active_interface() {
                format!(
                    "{} · {} · {}",
                    if interface.connection.is_empty() {
                        network.ssid.clone().unwrap_or_else(|| "connected".into())
                    } else {
                        interface.connection.clone()
                    },
                    interface.medium.label(),
                    interface.name
                )
            } else {
                "No interface has an address".into()
            },
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        p.text(
            Pos2::new(hero.left() + 38.0, hero.top() + 66.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &network.subnet_label(), ty.regular(ty.caption), hero.width() - 300.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if network.ssid.is_some() {
            signal_bars(&p, theme, Rect::from_min_size(Pos2::new(hero.right() - 214.0, hero.top() + 22.0), Vec2::new(38.0, 24.0)), network.signal.unwrap_or(0));
            p.text(
                Pos2::new(hero.right() - 16.0, hero.top() + 20.0),
                Align2::RIGHT_TOP,
                network.signal_label(),
                ty.medium(ty.meta),
                theme.colors.text_primary(),
            );
            p.text(
                Pos2::new(hero.right() - 16.0, hero.top() + 40.0),
                Align2::RIGHT_TOP,
                "Wi-Fi signal",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        let disconnect = Rect::from_min_size(Pos2::new(hero.right() - 118.0, hero.bottom() - 32.0), Vec2::new(102.0, 24.0));
        if network.link.is_up() && small_button(ui, theme, ty, focus, disconnect, "Disconnect", ButtonKind::Ghost) {
            network.disconnect();
        }
        y += 108.0;

        // Live counters. Internet latency is only claimed when measured.
        let gap = 10.0;
        let card_w = (area.width() - gap * 3.0) / 4.0;
        let down = network.down_rate().map(format_rate).unwrap_or_else(|| "—".into());
        let up = network.up_rate().map(format_rate).unwrap_or_else(|| "—".into());
        let stats = [
            ("Internet latency", match &network.measurement {
                Some(measure) => measure.ping_ms.map(|ms| format!("{ms:.0} ms")).unwrap_or_else(|| "no timing".into()),
                None => "not measured".to_string(),
            }, if network.measurement.is_some() { "internet probe" } else { "measure to know" }),
            ("Download now", down, "interface counters"),
            ("Upload now", up, "interface counters"),
            ("This session", network.session_total(), "from the counters"),
        ];
        for (index, (label, value, note)) in stats.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (card_w + gap), y), Vec2::new(card_w, 76.0));
            card(&p, theme, rect);
            p.text(Pos2::new(rect.left() + 12.0, rect.top() + 9.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(
                Pos2::new(rect.left() + 12.0, rect.top() + 27.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, value, ty.semibold(theme.typ().heading), rect.width() - 22.0),
                ty.semibold(theme.typ().heading),
                theme.colors.text_primary(),
            );
            p.text(Pos2::new(rect.left() + 12.0, rect.bottom() - 20.0), Align2::LEFT_TOP, *note, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 88.0;

        // IP configuration and DNS.
        let config = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 112.0));
        card(&p, theme, config);
        p.text(Pos2::new(config.left() + 14.0, config.top() + 9.0), Align2::LEFT_TOP, "IP CONFIGURATION", ty.medium(ty.caption), theme.colors.text_tertiary());
        let interface = network.active_interface().cloned();
        let cells = [
            ("Address", interface.as_ref().map(|interface| interface.ipv4.clone()).filter(|value| !value.is_empty()).unwrap_or_else(|| "no address".into())),
            ("Gateway", interface.as_ref().map(|interface| interface.gateway.clone()).filter(|value| !value.is_empty()).unwrap_or_else(|| "not reported".into())),
            ("DNS", if network.dns.servers.is_empty() { "automatic".into() } else { network.dns.servers.join(", ") }),
            ("IPv6", interface.as_ref().map(|interface| interface.ipv6.clone()).filter(|value| !value.is_empty()).unwrap_or_else(|| "none".into())),
        ];
        let cell_w = (config.width() - 28.0) / 4.0;
        for (index, (label, value)) in cells.iter().enumerate() {
            let x = config.left() + 14.0 + index as f32 * cell_w;
            p.text(Pos2::new(x, config.top() + 30.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(
                Pos2::new(x, config.top() + 48.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(&p, value, ty.mono(ty.meta), cell_w - 10.0),
                ty.mono(ty.meta),
                theme.colors.text_primary(),
            );
        }
        p.text(
            Pos2::new(config.left() + 14.0, config.bottom() - 26.0),
            Align2::LEFT_TOP,
            format!(
                "{} · {} · Aether shows the link's negotiated rate separately from any internet measurement.",
                network.link_speed_label(),
                interface
                    .as_ref()
                    .map(|interface| if interface.mtu.is_some() { format!("MTU {}", interface.mtu.unwrap()) } else { "MTU not reported".into() })
                    .unwrap_or_else(|| "no interface".into())
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 124.0;

        // Activity graph from the counters this session has seen.
        let graph = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 104.0));
        card(&p, theme, graph);
        p.text(Pos2::new(graph.left() + 14.0, graph.top() + 9.0), Align2::LEFT_TOP, "ACTIVITY THIS SESSION", ty.medium(ty.caption), theme.colors.text_tertiary());
        let peak = network
            .history
            .iter()
            .map(|sample| sample.down_kbps.max(sample.up_kbps))
            .fold(0.0_f64, f64::max);
        p.text(
            Pos2::new(graph.right() - 14.0, graph.top() + 9.0),
            Align2::RIGHT_TOP,
            format!("{} samples · peak {} · 20 s cadence", network.history.len(), format_rate(peak)),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let plot = Rect::from_min_max(Pos2::new(graph.left() + 14.0, graph.top() + 30.0), Pos2::new(graph.right() - 14.0, graph.bottom() - 24.0));
        sparkline(&p, theme, ty, plot, &network.history);
        if let (Some(first), Some(last)) = (network.history.first(), network.history.last()) {
            p.text(Pos2::new(plot.left(), plot.bottom() + 4.0), Align2::LEFT_TOP, &first.at, ty.regular(ty.caption), theme.colors.text_tertiary());
            p.text(Pos2::new(plot.right(), plot.bottom() + 4.0), Align2::RIGHT_TOP, &last.at, ty.regular(ty.caption), theme.colors.text_tertiary());
        }
        y += 116.0;

        // VPN status.
        let vpn_card = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 74.0));
        card(&p, theme, vpn_card);
        p.text(Pos2::new(vpn_card.left() + 14.0, vpn_card.top() + 9.0), Align2::LEFT_TOP, "VPN", ty.medium(ty.caption), theme.colors.text_tertiary());
        match network.active_vpn() {
            Some(vpn) => {
                p.text(
                    Pos2::new(vpn_card.left() + 14.0, vpn_card.top() + 28.0),
                    Align2::LEFT_TOP,
                    format!("{} · {} · {}", vpn.name, vpn.kind.label(), vpn.endpoint),
                    ty.medium(ty.meta),
                    theme.colors.text_primary(),
                );
                p.text(
                    Pos2::new(vpn_card.left() + 14.0, vpn_card.top() + 48.0),
                    Align2::LEFT_TOP,
                    if vpn.healthy() {
                        format!("Handshake {}. Traffic leaves through the tunnel; local peers can still reach this machine.", vpn.handshake.clone().unwrap_or_default())
                    } else {
                        "The interface is up without a handshake, so traffic may not be tunnelled.".into()
                    },
                    ty.regular(ty.caption),
                    if vpn.healthy() { theme.colors.text_secondary() } else { theme.colors.warning() },
                );
                let manage = Rect::from_min_size(Pos2::new(vpn_card.right() - 112.0, vpn_card.center().y - 12.0), Vec2::new(96.0, 24.0));
                if small_button(ui, theme, ty, focus, manage, "Manage VPN", ButtonKind::Ghost) {
                    network.section = Section::Vpn;
                }
            }
            None => {
                p.text(
                    Pos2::new(vpn_card.left() + 14.0, vpn_card.top() + 30.0),
                    Align2::LEFT_TOP,
                    "No tunnel is active. Existing saved tunnels are in VPN.",
                    ty.regular(ty.meta),
                    theme.colors.text_secondary(),
                );
                let open = Rect::from_min_size(Pos2::new(vpn_card.right() - 112.0, vpn_card.center().y - 12.0), Vec2::new(96.0, 24.0));
                if small_button(ui, theme, ty, focus, open, "Open VPN", ButtonKind::Ghost) {
                    network.section = Section::Vpn;
                }
            }
        }
        y += 86.0;

        let _ = ask_card(network, theme, ty, ui, area, y, focus);
    });
}

fn ask_card(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, y: f32, focus: &mut Focus) -> f32 {
    let p = ui.painter().clone();
    let mut top = y;
    let ask = Rect::from_min_size(Pos2::new(area.left(), top), Vec2::new(area.width(), 86.0));
    card(&p, theme, ask);
    p.text(Pos2::new(ask.left() + 14.0, ask.top() + 9.0), Align2::LEFT_TOP, "AETHER AI", ty.medium(ty.caption), theme.colors.text_tertiary());
    p.text(
        Pos2::new(ask.left() + 82.0, ask.top() + 9.0),
        Align2::LEFT_TOP,
        "Ask about this connection, or ask for a test. Nothing is changed without approval.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let field_rect = Rect::from_min_size(Pos2::new(ask.left() + 14.0, ask.top() + 30.0), Vec2::new(ask.width() - 130.0, 26.0));
    p.rect_filled(field_rect, theme.radii().component("control"), theme.colors.surface(2));
    p.rect_stroke(field_rect, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
    let text_rect = field_rect.shrink2(Vec2::new(8.0, 3.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
    let edit = child.add(
        egui::TextEdit::singleline(&mut network.ask)
            .hint_text("Why is my connection slow?")
            .font(ty.regular(ty.meta))
            .frame(false)
            .desired_width(text_rect.width())
            .margin(Vec2::new(0.0, 2.0)),
    );
    if edit.has_focus() {
        widgets::focus_ring(&p, theme, field_rect);
    }
    let send = Rect::from_min_size(Pos2::new(ask.right() - 106.0, ask.top() + 30.0), Vec2::new(92.0, 26.0));
    if small_button(ui, theme, ty, focus, send, "Ask Aether", ButtonKind::Secondary) {
        network.ask();
    }
    p.text(
        Pos2::new(ask.left() + 14.0, ask.bottom() - 18.0),
        Align2::LEFT_TOP,
        "It quotes the probe output it has and names the measurement it does not.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    top += 94.0;

    if let Some(answer) = network.answer.clone() {
        let height = if answer.change.is_some() { 126.0 } else { 104.0 };
        let card_rect = Rect::from_min_size(Pos2::new(area.left(), top), Vec2::new(area.width(), height));
        card(&p, theme, card_rect);
        p.rect_stroke(card_rect, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.accent().gamma_multiply(0.4)));
        p.text(Pos2::new(card_rect.left() + 14.0, card_rect.top() + 10.0), Align2::LEFT_TOP, "AETHER", ty.medium(ty.caption), theme.colors.accent());
        p.text(
            Pos2::new(card_rect.left() + 70.0, card_rect.top() + 10.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &answer.headline, ty.medium(ty.meta), card_rect.width() - 90.0),
            ty.medium(ty.meta),
            theme.colors.text_primary(),
        );
        for (index, line) in widgets::wrap_lines(&p, &answer.body, ty.regular(ty.caption), card_rect.width() - 30.0).into_iter().take(2).enumerate() {
            p.text(Pos2::new(card_rect.left() + 14.0, card_rect.top() + 30.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
        p.text(
            Pos2::new(card_rect.left() + 14.0, card_rect.top() + 62.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&p, &format!("Evidence: {}", answer.evidence.join(" · ")), ty.regular(ty.caption), card_rect.width() - 30.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if answer.change.is_some() {
            let review = Rect::from_min_size(Pos2::new(card_rect.right() - 116.0, card_rect.bottom() - 28.0), Vec2::new(102.0, 22.0));
            if small_button(ui, theme, ty, focus, review, "Review change", ButtonKind::Secondary) {
                network.accept_answer_change();
            }
        }
        top += height + 10.0;
    }
    top
}

// ---------------------------------------------------------------------------
// Wi-Fi
// ---------------------------------------------------------------------------

fn wifi(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 860.0, "network-wifi", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "NEARBY NETWORKS", ty.medium(ty.caption), theme.colors.text_tertiary());
        let mac = Rect::from_min_size(Pos2::new(area.right() - 196.0, y - 6.0), Vec2::new(196.0, 24.0));
        let label = if network.mac_randomization { "Random MAC: on" } else { "Random MAC: off" };
        if small_button(ui, theme, ty, focus, mac, label, ButtonKind::Ghost) {
            network.set_mac_randomization(!network.mac_randomization);
        }
        y += 22.0;

        if network.wifi.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 56.0));
            card(&p, theme, empty);
            p.text(
                Pos2::new(empty.left() + 14.0, empty.top() + 10.0),
                Align2::LEFT_TOP,
                if network.support.nmcli { "No network is in range. Scan again from the top of the window." } else { "NetworkManager is not available, so scanning is not possible." },
                ty.regular(ty.meta),
                theme.colors.text_secondary(),
            );
            y += 68.0;
        } else {
            for network_entry in network.wifi.iter().take(6).cloned().collect::<Vec<_>>() {
                let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 56.0));
                card(&p, theme, row);
                if network_entry.active {
                    p.rect_stroke(row, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.accent().gamma_multiply(0.6)));
                }
                signal_bars(&p, theme, Rect::from_min_size(Pos2::new(row.left() + 12.0, row.center().y - 10.0), Vec2::new(30.0, 20.0)), network_entry.signal);
                p.text(
                    Pos2::new(row.left() + 52.0, row.top() + 8.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(&p, &network_entry.ssid, ty.medium(ty.body), row.width() - 360.0),
                    ty.medium(ty.body),
                    theme.colors.text_primary(),
                );
                p.text(
                    Pos2::new(row.left() + 52.0, row.top() + 30.0),
                    Align2::LEFT_TOP,
                    format!(
                        "{} · {} · ch {} · {}% {} · {}{}",
                        network_entry.security.label(),
                        network_entry.band(),
                        network_entry.channel,
                        network_entry.signal,
                        network_entry.quality(),
                        network_entry.bssid,
                        if network_entry.saved { " · saved" } else { "" }
                    ),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                let action = Rect::from_min_size(Pos2::new(row.right() - 102.0, row.center().y - 13.0), Vec2::new(90.0, 26.0));
                let (label, kind) = if network_entry.active {
                    ("Disconnect", ButtonKind::Ghost)
                } else if network_entry.security.secure() && !network_entry.saved {
                    ("Connect", ButtonKind::Primary)
                } else if network_entry.saved {
                    ("Connect", ButtonKind::Secondary)
                } else {
                    ("Join", ButtonKind::Secondary)
                };
                if small_button(ui, theme, ty, focus, action, label, kind) {
                    if network_entry.active {
                        network.disconnect();
                    } else if network_entry.saved {
                        network.request(Change::ConnectSaved(network_entry.ssid.clone()));
                    } else if network_entry.security.secure() {
                        network.auth_ssid = Some(network_entry.ssid.clone());
                        network.auth_password.clear();
                        network.auth_error = None;
                    } else {
                        network.request_wifi(&network_entry.ssid, network_entry.security, String::new());
                    }
                }
                y += 62.0;
            }
        }

        y += 8.0;
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "SAVED NETWORKS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(area.right(), y),
            Align2::RIGHT_TOP,
            "Keys live in NetworkManager's own store, never in Aether's files.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 20.0;
        let saved: Vec<_> = network.saved.iter().filter(|saved| saved.medium != Medium::Vpn).take(6).cloned().collect();
        if saved.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 48.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.center().y), Align2::LEFT_CENTER, "No saved network yet.", ty.regular(ty.meta), theme.colors.text_secondary());
            y += 58.0;
        } else {
            for saved in saved {
                let row = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 44.0));
                card(&p, theme, row);
                p.text(
                    Pos2::new(row.left() + 12.0, row.top() + 5.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(&p, &saved.name, ty.medium(ty.meta), row.width() - 330.0),
                    ty.medium(ty.meta),
                    theme.colors.text_primary(),
                );
                p.text(
                    Pos2::new(row.left() + 12.0, row.top() + 23.0),
                    Align2::LEFT_TOP,
                    format!("{} · {}{}", saved.medium.label(), saved.last_used, if saved.active { " · connected" } else { "" }),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                let auto = Rect::from_min_size(Pos2::new(row.right() - 300.0, row.center().y - 12.0), Vec2::new(118.0, 24.0));
                if small_button(ui, theme, ty, focus, auto, if saved.autoconnect { "Auto: on" } else { "Auto: off" }, ButtonKind::Ghost) {
                    network.toggle_autoconnect(&saved.name, !saved.autoconnect);
                }
                let forget = Rect::from_min_size(Pos2::new(row.right() - 90.0, row.center().y - 12.0), Vec2::new(78.0, 24.0));
                if small_button(ui, theme, ty, focus, forget, "Forget", ButtonKind::Ghost) {
                    network.forget(&saved.name);
                }
                y += 50.0;
            }
        }

        y += 6.0;
        let note = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 64.0));
        card(&p, theme, note);
        p.text(Pos2::new(note.left() + 14.0, note.top() + 9.0), Align2::LEFT_TOP, "ABOUT RANDOM MAC", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in widgets::wrap_lines(
            &p,
            "A random MAC address makes passive tracking across visits harder. Networks that pin a device to its hardware address, and some captive portals, may refuse it. Aether applies it through NetworkManager and never changes it behind your back.",
            ty.regular(ty.caption),
            note.width() - 30.0,
        )
        .into_iter()
        .take(2)
        .enumerate()
        {
            p.text(Pos2::new(note.left() + 14.0, note.top() + 28.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
    });
}

// ---------------------------------------------------------------------------
// Ethernet
// ---------------------------------------------------------------------------

fn ethernet(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, _focus: &mut Focus) {
    scrolled(ui, area, 560.0, "network-ethernet", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();
        let wired: Vec<_> = network.interfaces.iter().filter(|interface| interface.medium == Medium::Ethernet).cloned().collect();
        if wired.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 62.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 10.0), Align2::LEFT_TOP, "This machine reports no Ethernet adapter", ty.medium(ty.body), theme.colors.text_primary());
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 34.0), Align2::LEFT_TOP, "A USB adapter that appears later is listed here after a rescan.", ty.regular(ty.caption), theme.colors.text_secondary());
            y += 74.0;
        } else {
            for interface in &wired {
                let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 118.0));
                card(&p, theme, rect);
                p.circle_filled(Pos2::new(rect.left() + 18.0, rect.top() + 22.0), 4.0, link_color(theme, interface.state));
                p.text(
                    Pos2::new(rect.left() + 32.0, rect.top() + 10.0),
                    Align2::LEFT_TOP,
                    format!("{} · {}", interface.name, interface.state.label()),
                    ty.medium(ty.body),
                    theme.colors.text_primary(),
                );
                p.text(
                    Pos2::new(rect.right() - 14.0, rect.top() + 12.0),
                    Align2::RIGHT_TOP,
                    if !interface.has_address() {
                        "link down · no rate negotiated".to_string()
                    } else {
                        interface.link_speed_mbps.map(|speed| format!("{speed} Mbit/s link")).unwrap_or_else(|| "link speed not reported".into())
                    },
                    ty.medium(ty.meta),
                    theme.colors.text_secondary(),
                );
                let cells = [
                    ("Address", if interface.ipv4.is_empty() { "no address".to_string() } else { interface.ipv4.clone() }),
                    ("Gateway", if interface.gateway.is_empty() { "not reported".to_string() } else { interface.gateway.clone() }),
                    ("MAC", if interface.mac.is_empty() { "not reported".to_string() } else { interface.mac.clone() }),
                    ("Driver", if interface.driver.is_empty() { "not reported".to_string() } else { interface.driver.clone() }),
                ];
                let cell_w = (rect.width() - 28.0) / 4.0;
                for (index, (label, value)) in cells.iter().enumerate() {
                    let x = rect.left() + 14.0 + index as f32 * cell_w;
                    p.text(Pos2::new(x, rect.top() + 40.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
                    p.text(Pos2::new(x, rect.top() + 58.0), Align2::LEFT_TOP, widgets::ellipsis(&p, value, ty.mono(ty.meta), cell_w - 10.0), ty.mono(ty.meta), theme.colors.text_primary());
                }
                p.text(
                    Pos2::new(rect.left() + 14.0, rect.bottom() - 30.0),
                    Align2::LEFT_TOP,
                    format!(
                        "{} · MTU {} · DNS {} · received {} · sent {}",
                        if interface.has_address() { "Configured by DHCP or a static profile" } else { "No configuration on this link" },
                        interface.mtu.map(|mtu| mtu.to_string()).unwrap_or_else(|| "not reported".into()),
                        if interface.dns.is_empty() { "automatic".to_string() } else { interface.dns.join(", ") },
                        crate::network::format_bytes(interface.rx_bytes),
                        crate::network::format_bytes(interface.tx_bytes)
                    ),
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
                y += 130.0;
            }
        }

        let note = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 70.0));
        card(&p, theme, note);
        p.text(Pos2::new(note.left() + 14.0, note.top() + 9.0), Align2::LEFT_TOP, "LINK SPEED IS NOT INTERNET SPEED", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in widgets::wrap_lines(
            &p,
            "The rate shown here is what the adapter and cable negotiated. It says nothing about what the network beyond the router can deliver; only a measurement does, and Aether never runs one without a press.",
            ty.regular(ty.caption),
            note.width() - 30.0,
        )
        .into_iter()
        .take(2)
        .enumerate()
        {
            p.text(Pos2::new(note.left() + 14.0, note.top() + 28.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
    });
}

// ---------------------------------------------------------------------------
// VPN
// ---------------------------------------------------------------------------

fn vpn(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 620.0, "network-vpn", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();
        p.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "TUNNELS ON THIS MACHINE", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(area.right(), y),
            Align2::RIGHT_TOP,
            format!(
                "{} · {}",
                if network.support.wireguard { "WireGuard available" } else { "WireGuard not installed" },
                if network.support.openvpn { "OpenVPN available" } else { "OpenVPN not installed" }
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 22.0;
        if network.vpns.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 66.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 10.0), Align2::LEFT_TOP, "No VPN profile is configured", ty.medium(ty.body), theme.colors.text_primary());
            p.text(
                Pos2::new(empty.left() + 14.0, empty.top() + 34.0),
                Align2::LEFT_TOP,
                if network.support.any_vpn() { "Profiles created with nmcli or the desktop's VPN settings appear here." } else { "Neither WireGuard nor OpenVPN is installed, so Aether will not offer to start one." },
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            y += 78.0;
        } else {
            for tunnel in network.vpns.iter().take(5).cloned().collect::<Vec<_>>() {
                let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 96.0));
                card(&p, theme, rect);
                if tunnel.active {
                    p.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0_f32, theme.colors.accent().gamma_multiply(0.55)));
                }
                p.text(
                    Pos2::new(rect.left() + 14.0, rect.top() + 9.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(&p, &tunnel.name, ty.medium(ty.body), rect.width() - 260.0),
                    ty.medium(ty.body),
                    theme.colors.text_primary(),
                );
                let chip = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 32.0), Vec2::new(tunnel.kind.label().len() as f32 * 7.0 + 16.0, 18.0));
                p.rect_filled(chip, theme.radii().component("switch"), theme.colors.surface(3));
                p.text(chip.center(), Align2::CENTER_CENTER, tunnel.kind.label(), ty.regular(ty.caption), theme.colors.text_secondary());
                p.text(
                    Pos2::new(chip.right() + 10.0, rect.top() + 32.0),
                    Align2::LEFT_TOP,
                    if tunnel.endpoint.is_empty() { "endpoint not reported" } else { &tunnel.endpoint },
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                let status = if tunnel.active {
                    if tunnel.healthy() { format!("up · handshake {}", tunnel.handshake.clone().unwrap_or_default()) } else { "up without a handshake".to_string() }
                } else {
                    "down".to_string()
                };
                p.text(
                    Pos2::new(rect.left() + 14.0, rect.top() + 55.0),
                    Align2::LEFT_TOP,
                    status,
                    ty.regular(ty.caption),
                    if tunnel.healthy() { theme.colors.success() } else if tunnel.active { theme.colors.warning() } else { theme.colors.text_tertiary() },
                );
                p.text(
                    Pos2::new(rect.left() + 14.0, rect.top() + 73.0),
                    Align2::LEFT_TOP,
                    format!(
                        "DNS {} · received {} · sent {} · {}",
                        if tunnel.dns.is_empty() { "from the profile".to_string() } else { tunnel.dns.join(", ") },
                        crate::network::format_bytes(tunnel.rx),
                        crate::network::format_bytes(tunnel.tx),
                        if tunnel.autoconnect { "auto-connect on" } else { "connects by hand" }
                    ),
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
                let toggle = Rect::from_min_size(Pos2::new(rect.right() - 106.0, rect.center().y - 13.0), Vec2::new(94.0, 26.0));
                if small_button(ui, theme, ty, focus, toggle, if tunnel.active { "Disconnect" } else { "Connect" }, if tunnel.active { ButtonKind::Secondary } else { ButtonKind::Primary }) {
                    network.toggle_vpn(&tunnel.name);
                }
                y += 108.0;
            }
        }

        let note = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 92.0));
        card(&p, theme, note);
        p.text(Pos2::new(note.left() + 14.0, note.top() + 9.0), Align2::LEFT_TOP, "WHAT A VPN DOES AND DOES NOT DO", ty.medium(ty.caption), theme.colors.text_tertiary());
        for (index, line) in widgets::wrap_lines(
            &p,
            "A tunnel keeps your traffic off the local network and hides your address from the far side of the tunnel. It does not make you anonymous: the VPN provider, the accounts you sign in to and the size and timing of your traffic still identify you. Aether never claims otherwise.",
            ty.regular(ty.caption),
            note.width() - 30.0,
        )
        .into_iter()
        .take(3)
        .enumerate()
        {
            p.text(Pos2::new(note.left() + 14.0, note.top() + 28.0 + index as f32 * 14.0), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        }
    });
}

// ---------------------------------------------------------------------------
// DNS & proxy
// ---------------------------------------------------------------------------

fn settings(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 620.0, "network-settings", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        // DNS.
        let dns = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 138.0));
        card(&p, theme, dns);
        p.text(Pos2::new(dns.left() + 14.0, dns.top() + 9.0), Align2::LEFT_TOP, "DNS", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(dns.right() - 14.0, dns.top() + 9.0),
            Align2::RIGHT_TOP,
            format!(
                "{} · {}{}",
                network.dns.resolver,
                if network.dns.mode == crate::network::DnsMode::Automatic { "automatic" } else { "custom" },
                if network.dns.encrypted { " · encrypted" } else { "" }
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        p.text(
            Pos2::new(dns.left() + 14.0, dns.top() + 30.0),
            Align2::LEFT_TOP,
            if network.dns.servers.is_empty() { "Automatic: servers come from DHCP".to_string() } else { format!("Using {}", network.dns.servers.join(", ")) },
            ty.medium(ty.body),
            theme.colors.text_primary(),
        );
        p.text(
            Pos2::new(dns.left() + 14.0, dns.top() + 54.0),
            Align2::LEFT_TOP,
            if network.dns.search.is_empty() { "Search domain: none".to_string() } else { format!("Search domain: {}", network.dns.search.join(", ")) },
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let dns_field = Rect::from_min_size(Pos2::new(dns.left() + 14.0, dns.top() + 78.0), Vec2::new(dns.width() - 272.0, 28.0));
        p.rect_filled(dns_field, theme.radii().component("control"), theme.colors.surface(2));
        p.rect_stroke(dns_field, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(dns_field.shrink2(Vec2::new(8.0, 3.0))));
        child.add(
            egui::TextEdit::singleline(&mut network.dns_input)
                .hint_text("9.9.9.9, 149.112.112.112")
                .font(ty.mono(ty.meta))
                .frame(false)
                .desired_width(dns_field.width())
                .margin(Vec2::new(0.0, 3.0)),
        );
        let apply = Rect::from_min_size(Pos2::new(dns.right() - 246.0, dns.top() + 78.0), Vec2::new(112.0, 28.0));
        if small_button(ui, theme, ty, focus, apply, "Use these", ButtonKind::Primary) {
            let servers: Vec<String> = network
                .dns_input
                .split(|character| character == ',' || character == ' ')
                .map(|server| server.trim().to_string())
                .filter(|server| !server.is_empty())
                .collect();
            if servers.is_empty() {
                network.notice = Some("Enter at least one DNS address.".into());
            } else {
                network.set_dns(servers);
            }
        }
        let auto = Rect::from_min_size(Pos2::new(dns.right() - 124.0, dns.top() + 78.0), Vec2::new(110.0, 28.0));
        if small_button(ui, theme, ty, focus, auto, "Automatic", ButtonKind::Secondary) {
            network.set_dns(Vec::new());
        }
        p.text(
            Pos2::new(dns.left() + 14.0, dns.bottom() - 20.0),
            Align2::LEFT_TOP,
            "A wrong resolver breaks every name on this machine, so it asks before applying.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 150.0;

        // Proxy.
        let proxy = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 120.0));
        card(&p, theme, proxy);
        p.text(Pos2::new(proxy.left() + 14.0, proxy.top() + 9.0), Align2::LEFT_TOP, "PROXY", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(proxy.right() - 14.0, proxy.top() + 9.0),
            Align2::RIGHT_TOP,
            if network.proxy.pac_url.is_empty() {
                format!("Current: {}", network.proxy.mode().label())
            } else {
                format!("Current: {} · {}", network.proxy.mode().label(), network.proxy.pac_url)
            },
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        for (index, mode) in [ProxyMode::Off, ProxyMode::Auto].iter().enumerate() {
            let chip = Rect::from_min_size(Pos2::new(proxy.left() + 14.0 + index as f32 * 116.0, proxy.top() + 32.0), Vec2::new(108.0, 26.0));
            let selected = network.proxy.mode() == *mode;
            p.rect_filled(chip, theme.radii().component("control"), if selected { theme.colors.accent().gamma_multiply(0.2) } else { theme.colors.surface(2) });
            if selected {
                p.rect_stroke(chip, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.accent().gamma_multiply(0.6)));
            }
            p.text(chip.center(), Align2::CENTER_CENTER, mode.label(), ty.regular(ty.caption), if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() });
            if click(ui, theme, focus, chip, &format!("network-proxy-{}", index)) {
                network.set_proxy(*mode, if *mode == ProxyMode::Auto { network.proxy_input.clone() } else { String::new() });
            }
        }
        let proxy_field = Rect::from_min_size(Pos2::new(proxy.left() + 14.0, proxy.top() + 68.0), Vec2::new(proxy.width() - 272.0, 28.0));
        p.rect_filled(proxy_field, theme.radii().component("control"), theme.colors.surface(2));
        p.rect_stroke(proxy_field, theme.radii().component("control"), Stroke::new(1.0_f32, theme.colors.border_subtle()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(proxy_field.shrink2(Vec2::new(8.0, 3.0))));
        child.add(
            egui::TextEdit::singleline(&mut network.proxy_input)
                .hint_text("PAC URL")
                .font(ty.mono(ty.meta))
                .frame(false)
                .desired_width(proxy_field.width())
                .margin(Vec2::new(0.0, 3.0)),
        );
        let manual = Rect::from_min_size(Pos2::new(proxy.right() - 246.0, proxy.top() + 68.0), Vec2::new(112.0, 28.0));
        if small_button(ui, theme, ty, focus, manual, "Use PAC", ButtonKind::Secondary) {
            let pac = network.proxy_input.clone();
            if pac.trim().is_empty() {
                network.notice = Some("Enter a PAC URL first.".into());
            } else {
                network.set_proxy(ProxyMode::Auto, pac);
            }
        }
        p.text(
            Pos2::new(proxy.right() - 14.0, proxy.top() + 36.0),
            Align2::RIGHT_TOP,
            "Only apps that honour the system proxy are affected.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 132.0;

        // Bluetooth networking and the MAC preference live here too.
        let bt = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 68.0));
        card(&p, theme, bt);
        p.text(Pos2::new(bt.left() + 14.0, bt.top() + 9.0), Align2::LEFT_TOP, "BLUETOOTH NETWORKING", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(bt.left() + 14.0, bt.top() + 30.0),
            Align2::LEFT_TOP,
            if !network.support.bluetooth {
                "No Bluetooth stack is exposed on this machine.".to_string()
            } else if network.bluetooth_networking {
                "Allowed: a paired device may share its connection. Slower than Wi-Fi and metered.".to_string()
            } else {
                "Off: Bluetooth does not carry network traffic.".to_string()
            },
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let bt_toggle = Rect::from_min_size(Pos2::new(bt.right() - 116.0, bt.center().y - 13.0), Vec2::new(102.0, 26.0));
        if small_button(
            ui,
            theme,
            ty,
            focus,
            bt_toggle,
            if network.bluetooth_networking { "Turn off" } else { "Allow" },
            ButtonKind::Ghost,
        ) && network.support.bluetooth
        {
            network.set_bluetooth_networking(!network.bluetooth_networking);
        }
        y += 80.0;

        let mac = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 64.0));
        card(&p, theme, mac);
        p.text(Pos2::new(mac.left() + 14.0, mac.top() + 9.0), Align2::LEFT_TOP, "WI-FI MAC", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(mac.left() + 14.0, mac.top() + 28.0),
            Align2::LEFT_TOP,
            if network.mac_randomization { "A random address is used for new joins." } else { "The hardware address is used." },
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        let mac_toggle = Rect::from_min_size(Pos2::new(mac.right() - 130.0, mac.center().y - 13.0), Vec2::new(116.0, 26.0));
        if small_button(ui, theme, ty, focus, mac_toggle, if network.mac_randomization { "Random: on" } else { "Random: off" }, ButtonKind::Ghost) {
            network.set_mac_randomization(!network.mac_randomization);
        }
    });
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

fn diagnostics(network: &mut Network, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    scrolled(ui, area, 780.0, "network-diagnostics", |ui, area| {
        let p = ui.painter().clone();
        let mut y = area.top();

        let summary = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 52.0));
        card(&p, theme, summary);
        p.text(Pos2::new(summary.left() + 14.0, summary.top() + 9.0), Align2::LEFT_TOP, "RESULT", ty.medium(ty.caption), theme.colors.text_tertiary());
        p.text(
            Pos2::new(summary.left() + 14.0, summary.top() + 27.0),
            Align2::LEFT_TOP,
            network.diagnostic_summary(),
            ty.medium(ty.body),
            if network.diagnostics.iter().any(|check| check.status == DiagStatus::Fail) { theme.colors.danger() } else { theme.colors.text_primary() },
        );
        p.text(
            Pos2::new(summary.right() - 14.0, summary.center().y),
            Align2::RIGHT_CENTER,
            if network.last_scan.is_empty() {
                "never run".to_string()
            } else {
                format!("last run {}", network.last_scan)
            },
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 64.0;

        if network.diagnostics.is_empty() {
            let empty = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 88.0));
            card(&p, theme, empty);
            p.text(Pos2::new(empty.left() + 14.0, empty.top() + 12.0), Align2::LEFT_TOP, "No test has been run in this session", ty.medium(ty.body), theme.colors.text_primary());
            p.text(
                Pos2::new(empty.left() + 14.0, empty.top() + 38.0),
                Align2::LEFT_TOP,
                "“Run tests” probes the gateway, DNS and a public address. Nothing is measured in the background.",
                ty.regular(ty.caption),
                theme.colors.text_secondary(),
            );
            p.text(
                Pos2::new(empty.left() + 14.0, empty.top() + 58.0),
                Align2::LEFT_TOP,
                "DNS and the internet are tested separately, so a failure names the layer that failed.",
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
            y += 100.0;
        } else {
            for check in &network.diagnostics {
                let rect = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 60.0));
                card(&p, theme, rect);
                p.circle_filled(Pos2::new(rect.left() + 16.0, rect.top() + 18.0), 3.5, status_color(theme, check.status));
                p.text(
                    Pos2::new(rect.left() + 30.0, rect.top() + 8.0),
                    Align2::LEFT_TOP,
                    check.label,
                    ty.medium(ty.meta),
                    theme.colors.text_primary(),
                );
                p.text(
                    Pos2::new(rect.right() - 12.0, rect.top() + 8.0),
                    Align2::RIGHT_TOP,
                    check.status.label(),
                    ty.regular(ty.caption),
                    status_color(theme, check.status),
                );
                p.text(
                    Pos2::new(rect.left() + 30.0, rect.top() + 25.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(&p, &check.measured, ty.regular(ty.caption), rect.width() - 230.0),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                let advice = if check.status == DiagStatus::Pass { Some(check.detail.as_str()) } else { check.fix.as_deref().or(Some(check.detail.as_str())) };
                p.text(
                    Pos2::new(rect.left() + 30.0, rect.top() + 41.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(&p, advice.unwrap_or(&check.detail), ty.regular(ty.caption), rect.width() - 44.0),
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
                y += 66.0;
            }
        }

        // What the internet measurement is and is not.
        let measure = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new(area.width(), 100.0));
        card(&p, theme, measure);
        p.text(Pos2::new(measure.left() + 14.0, measure.top() + 9.0), Align2::LEFT_TOP, "INTERNET MEASUREMENT", ty.medium(ty.caption), theme.colors.text_tertiary());
        match &network.measurement {
            Some(result) => {
                p.text(
                    Pos2::new(measure.left() + 14.0, measure.top() + 28.0),
                    Align2::LEFT_TOP,
                    format!(
                        "{} down · ping {} · loss {}",
                        result.down_mbps.map(|mbps| format!("{mbps:.1} Mbit/s")).unwrap_or_else(|| "not measured".into()),
                        result.ping_ms.map(|ms| format!("{ms:.0} ms")).unwrap_or_else(|| "no timing".into()),
                        result.loss_percent.map(|loss| format!("{loss:.0}%")).unwrap_or_else(|| "—".into())
                    ),
                    ty.medium(ty.body),
                    theme.colors.text_primary(),
                );
                p.text(
                    Pos2::new(measure.left() + 14.0, measure.top() + 52.0),
                    Align2::LEFT_TOP,
                    format!(
                        "Measured at {} · jitter {}. This is the internet path, not the {} the link negotiated.",
                        result.at,
                        result.jitter_ms.map(|jitter| format!("{jitter:.0} ms")).unwrap_or_else(|| "not reported".into()),
                        network.link_speed_label()
                    ),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
                p.text(
                    Pos2::new(measure.left() + 14.0, measure.top() + 72.0),
                    Align2::LEFT_TOP,
                    "A single download sample can be limited by the far side or by other traffic on this network.",
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
            None => {
                p.text(
                    Pos2::new(measure.left() + 14.0, measure.top() + 30.0),
                    Align2::LEFT_TOP,
                    "No internet speed has been measured.",
                    ty.medium(ty.body),
                    theme.colors.text_primary(),
                );
                p.text(
                    Pos2::new(measure.left() + 14.0, measure.top() + 54.0),
                    Align2::LEFT_TOP,
                    format!("The link reports {}; that is a negotiated rate, not what the internet delivers.", network.link_speed_label()),
                    ty.regular(ty.caption),
                    theme.colors.text_secondary(),
                );
            }
        }
        let speed = Rect::from_min_size(Pos2::new(measure.right() - 132.0, measure.bottom() - 32.0), Vec2::new(120.0, 24.0));
        if small_button(ui, theme, ty, focus, speed, if network.measuring { "Measuring…" } else { "Measure speed" }, ButtonKind::Secondary) && !network.measuring {
            network.measure_internet();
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

fn link_color(theme: &Theme, link: LinkState) -> egui::Color32 {
    match link {
        LinkState::Connected => theme.colors.success(),
        LinkState::Limited => theme.colors.warning(),
        LinkState::Connecting => theme.colors.accent(),
        _ => theme.colors.danger(),
    }
}

fn status_color(theme: &Theme, status: DiagStatus) -> egui::Color32 {
    match status {
        DiagStatus::Pass => theme.colors.success(),
        DiagStatus::Warn => theme.colors.warning(),
        DiagStatus::Fail => theme.colors.danger(),
        DiagStatus::Skip => theme.colors.text_tertiary(),
    }
}

fn signal_bars(painter: &egui::Painter, theme: &Theme, rect: Rect, signal: u8) {
    let bars = 4;
    let width = rect.width() / (bars as f32 + 0.6);
    let active = ((signal as f32 / 100.0) * bars as f32).ceil() as u32;
    for index in 0..bars {
        let height = rect.height() * (0.28 + index as f32 * 0.24);
        let bar = Rect::from_min_size(
            Pos2::new(rect.left() + index as f32 * (width + 2.0), rect.bottom() - height),
            Vec2::new(width, height),
        );
        painter.rect_filled(
            bar,
            theme.radii().xs,
            if index < active.max(1) as usize { theme.colors.text_primary() } else { theme.colors.surface(3) },
        );
    }
}

fn sparkline(painter: &egui::Painter, theme: &Theme, ty: &Type, plot: Rect, samples: &[crate::network::Sample]) {
    if samples.len() < 2 {
        painter.text(
            Pos2::new(plot.left(), plot.center().y),
            Align2::LEFT_CENTER,
            "The graph fills in as the counters are read.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        return;
    }
    for fraction in [0.0, 0.5, 1.0] {
        let y = plot.top() + plot.height() * fraction;
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0_f32, theme.colors.border_subtle().gamma_multiply(0.5)));
    }
    let max = samples
        .iter()
        .map(|sample| sample.down_kbps.max(sample.up_kbps))
        .fold(1.0_f64, f64::max);
    let step = plot.width() / (samples.len() - 1) as f32;
    for (series, color) in [(true, theme.colors.accent()), (false, theme.colors.text_tertiary())] {
        let points: Vec<Pos2> = samples
            .iter()
            .enumerate()
            .map(|(index, sample)| {
                let value = if series { sample.down_kbps } else { sample.up_kbps };
                Pos2::new(
                    plot.left() + index as f32 * step,
                    plot.bottom() - (value / max).clamp(0.0, 1.0) as f32 * plot.height(),
                )
            })
            .collect();
        for pair in points.windows(2) {
            painter.line_segment([pair[0], pair[1]], Stroke::new(1.5_f32, color));
        }
    }
}
