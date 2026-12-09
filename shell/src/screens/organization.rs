//! Aether Organization: the administration console surface.
//!
//! Six places in one window: what the organization manages, its devices, people,
//! signed policies, applications and the audit trail. Every action that changes
//! a device or an account goes through engine authorization and then an approval
//! card; nothing is applied on a single click.
//!
//! The console never shows a live server connection, invented telemetry or a
//! successful sync. It reads local records, says when a signature was verified
//! by the management client and when it was not, and marks unknown device facts
//! as unknown.

use crate::fonts::Type;
use crate::organization::{
    branding_issues, cache_health, effective_policy, idp_issues, now, server_issues,     AppState, Compliance, Mode, OfflineDecision, Organization, PendingAction, Permission, RemoteAction,
    Section, Trust,
};
use crate::tokens::Theme;
use crate::widgets::{self, ButtonKind, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

const RAIL: f32 = 196.0;
const HEADER: f32 = 78.0;

pub fn draw(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    state.begin();

    header(state, theme, ty, ui, body, focus);

    let rail = Rect::from_min_max(Pos2::new(body.left(), body.top() + HEADER), Pos2::new(body.left() + RAIL, body.bottom()));
    painter.rect_filled(rail, 0.0, theme.colors.surface(1));
    painter.line_segment(
        [Pos2::new(rail.right(), rail.top()), Pos2::new(rail.right(), rail.bottom())],
        Stroke::new(1.0_f32, theme.colors.border_subtle()),
    );
    rail_nav(state, theme, ty, ui, rail, focus);

    let pending = state.pending.is_some();
    let notice_height = if state.notice.is_some() && !pending { 44.0 } else { 0.0 };
    let approval_height = if pending { 156.0 } else { 0.0 };
    let content = Rect::from_min_max(
        Pos2::new(rail.right() + 1.0, rail.top()),
        Pos2::new(body.right(), body.bottom() - notice_height - approval_height),
    );
    if content.width() < 200.0 || content.height() < 120.0 {
        return;
    }

    match state.section {
        Section::Overview => overview(state, theme, ty, ui, content, focus),
        Section::Devices => devices(state, theme, ty, ui, content, focus),
        Section::People => people(state, theme, ty, ui, content, focus),
        Section::Policies => policies(state, theme, ty, ui, content, focus),
        Section::Apps => apps(state, theme, ty, ui, content, focus),
        Section::Audit => audit(state, theme, ty, ui, content, focus),
    }

    if let Some(notice) = state.notice.clone() {
        let strip = Rect::from_min_size(Pos2::new(content.left() + 24.0, content.bottom() + 6.0), Vec2::new(content.width() - 48.0, 34.0));
        painter.rect_filled(strip, theme.radii().component("control"), theme.colors.surface(2));
        painter.rect_stroke(strip, theme.radii().component("control"), Stroke::new(1.0, theme.colors.warning()));
        painter.text(
            Pos2::new(strip.left() + 12.0, strip.center().y),
            Align2::LEFT_CENTER,
            widgets::ellipsis(&painter, &notice, ty.regular(ty.meta), strip.width() - 100.0),
            ty.regular(ty.meta),
            theme.colors.text_primary(),
        );
        if small_button(ui, theme, ty, focus, Rect::from_min_size(Pos2::new(strip.right() - 76.0, strip.center().y - 11.0), Vec2::new(64.0, 22.0)), "Dismiss", ButtonKind::Ghost) {
            state.notice = None;
        }
    }

    approval(state, theme, ty, ui, content, focus);
}

// ---------------------------------------------------------------------------
// Chrome
// ---------------------------------------------------------------------------

fn header(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let rect = Rect::from_min_size(body.min, Vec2::new(body.width(), HEADER));
    painter.rect_filled(rect, 0.0, theme.colors.surface(0));
    painter.line_segment(
        [Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())],
        Stroke::new(1.0, theme.colors.border_subtle()),
    );

    let mark = Rect::from_min_size(Pos2::new(body.left() + 24.0, body.top() + 20.0), Vec2::splat(30.0));
    painter.rect_filled(mark, theme.radii().component("control"), theme.colors.accent());
    widgets::icon(&painter, Rect::from_center_size(mark.center(), Vec2::splat(17.0)), Icon::Network, theme.colors.on_accent());
    painter.text(Pos2::new(body.left() + 64.0, body.top() + 15.0), Align2::LEFT_TOP, "Aether Organization", ty.semibold(ty.heading), theme.colors.text_primary());
    let subtitle = if state.mode.managed() {
        format!("{} · {} mode · administration console", state.branding.org_name, state.mode.label())
    } else {
        "Personal mode · this device is not managed".to_string()
    };
    painter.text(Pos2::new(body.left() + 64.0, body.top() + 37.0), Align2::LEFT_TOP, subtitle, ty.regular(ty.meta), theme.colors.text_secondary());

    let switcher = Rect::from_min_size(Pos2::new(body.right() - 24.0 - 300.0, body.top() + 16.0), Vec2::new(300.0, 26.0));
    let actor = state.actor().map(|principal| format!("{} · {} · actions are audited", principal.name, principal.role.label())).unwrap_or_else(|| "No administrator account".into());
    painter.text(Pos2::new(body.right() - 24.0, body.top() + 50.0), Align2::RIGHT_TOP, actor, ty.regular(ty.caption), theme.colors.text_tertiary());
    if let Some(chosen) = segmented(ui, theme, ty, focus, switcher, &["Personal", "School", "Enterprise"], Mode::ALL.iter().position(|mode| *mode == state.mode).unwrap_or(0), "org-mode") {
        if let Some(mode) = Mode::ALL.get(chosen).copied() {
            state.set_mode(mode);
        }
    }
}

fn rail_nav(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, rail: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let top = rail.top() + 18.0;
    painter.text(Pos2::new(rail.left() + 22.0, top), Align2::LEFT_TOP, "ADMINISTRATION", ty.medium(ty.caption), theme.colors.text_tertiary());

    for (index, section) in Section::ALL.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(rail.left() + 12.0, top + 24.0 + index as f32 * 44.0), Vec2::new(rail.width() - 24.0, 38.0));
        let response = ui.interact(row, egui::Id::new(("org-nav", index)), Sense::click());
        let focused = focus.register(response.id, row);
        let selected = state.section == *section;
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
            painter.rect_filled(Rect::from_min_size(Pos2::new(row.left(), row.top() + 11.0), Vec2::new(2.5, 16.0)), 1.0, theme.colors.accent());
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        let icon = match section {
            Section::Overview => Icon::Grid,
            Section::Devices => Icon::Monitor,
            Section::People => Icon::Aether,
            Section::Policies => Icon::Shield,
            Section::Apps => Icon::Store,
            Section::Audit => Icon::Doc,
        };
        widgets::icon(
            &painter,
            Rect::from_center_size(Pos2::new(row.left() + 18.0, row.center().y), Vec2::splat(15.0)),
            icon,
            if selected { theme.colors.text_primary() } else { theme.colors.text_tertiary() },
        );
        painter.text(
            Pos2::new(row.left() + 36.0, row.center().y),
            Align2::LEFT_CENTER,
            section.label(),
            if selected { ty.medium(ty.meta) } else { ty.regular(ty.meta) },
            if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        let count = match section {
            Section::Devices => Some(state.devices.len()),
            Section::People => Some(state.principals.len()),
            Section::Policies => Some(state.policies.len()),
            Section::Apps => Some(state.apps.len()),
            Section::Audit => Some(state.audit.len()),
            Section::Overview => None,
        };
        if let Some(count) = count {
            painter.text(
                Pos2::new(row.right() - 10.0, row.center().y),
                Align2::RIGHT_CENTER,
                config(&count.to_string()),
                ty.regular(ty.caption),
                theme.colors.text_tertiary(),
            );
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            state.section = *section;
        }
    }

    let foot = Rect::from_min_size(Pos2::new(rail.left() + 20.0, rail.bottom() - 62.0), Vec2::new(rail.width() - 40.0, 44.0));
    painter.text(Pos2::new(foot.left(), foot.top()), Align2::LEFT_TOP, "ENDPOINT", ty.medium(ty.caption), theme.colors.text_tertiary());
    let managed = state.mode.managed();
    painter.text(
        Pos2::new(foot.left(), foot.top() + 16.0),
        Align2::LEFT_TOP,
        if managed { "Managed by this organization" } else { "Unmanaged device" },
        ty.regular(ty.caption),
        if managed { theme.colors.success() } else { theme.colors.text_secondary() },
    );
}

// ---------------------------------------------------------------------------
// Overview
// ---------------------------------------------------------------------------

fn overview(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let left = area.left() + 24.0;
    let right = area.right() - 24.0;
    let width = right - left;
    let top = area.top() + 20.0;

    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "Overview", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(left, top + 26.0), Align2::LEFT_TOP, Section::Overview.intro(), ty.regular(ty.meta), theme.colors.text_secondary());

    let (total, compliant, attention) = state.counts();
    let stats_top = top + 54.0;
    let card_w = (width - 24.0) / 3.0;
    let stats = [
        ("Devices enrolled", config(&total.to_string()), "In this organization", theme.colors.text_primary()),
        ("Compliant", config(&compliant.to_string()), "Encryption, Secure Boot and checking in", theme.colors.success()),
        ("Needs attention", config(&attention.to_string()), "Non-compliant or unreported facts", if attention > 0 { theme.colors.warning() } else { theme.colors.text_primary() }),
    ];
    for (index, (label, value, note, color)) in stats.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(left + index as f32 * (card_w + 12.0), stats_top), Vec2::new(card_w, 88.0));
        panel(&painter, theme, rect);
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 12.0), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
        painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 30.0), Align2::LEFT_TOP, value, ty.semibold(ty.heading), *color);
        painter.text(
            Pos2::new(rect.left() + 16.0, rect.bottom() - 20.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, note, ty.regular(ty.caption), rect.width() - 32.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }

    if !state.mode.managed() {
        let notice = Rect::from_min_size(Pos2::new(left, stats_top + 100.0), Vec2::new(width, 150.0));
        panel(&painter, theme, notice);
        card_title(&painter, theme, ty, notice, "This device is not managed");
        painter.text(
            Pos2::new(notice.left() + 16.0, notice.top() + 44.0),
            Align2::LEFT_TOP,
            "Personal mode has no organization, no enrollment, no policy cache and no administrator. Nothing on this",
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        painter.text(
            Pos2::new(notice.left() + 16.0, notice.top() + 62.0),
            Align2::LEFT_TOP,
            "device is reported anywhere, and Aether AI uses its personal capability set without organizational limits.",
            ty.regular(ty.meta),
            theme.colors.text_secondary(),
        );
        let setup = Rect::from_min_size(Pos2::new(notice.left() + 16.0, notice.bottom() - 40.0), Vec2::new(180.0, 28.0));
        if small_button(ui, theme, ty, focus, setup, "Set up an organization", ButtonKind::Primary) {
            state.set_mode(Mode::School);
        }
        return;
    }

    let body_top = stats_top + 100.0;
    let column = (width - 12.0) / 2.0;
    let half = area.bottom() - 16.0 - body_top;

    // Deployment recommendation.
    let deploy = Rect::from_min_size(Pos2::new(left, body_top), Vec2::new(column, half * 0.52));
    panel(&painter, theme, deploy);
    card_title(&painter, theme, ty, deploy, "Management server");
    let facts = crate::organization::DeploymentFacts { seats: 1400, sites: 3, offline_hours: 12, requires_residency: true, has_it_staff: true };
    let (recommendation, why) = crate::organization::recommend_deployment(&facts);
    let mut y = deploy.top() + 44.0;
    painter.text(
        Pos2::new(deploy.left() + 16.0, y),
        Align2::LEFT_TOP,
        format!("Recommended: {}", recommendation.label()),
        ty.medium(ty.meta),
        theme.colors.accent(),
    );
    y += 18.0;
    painter.text(
        Pos2::new(deploy.left() + 16.0, y),
        Align2::LEFT_TOP,
        format!("1,400 seats · {} sites · {} · TLS {}", facts.sites, if facts.requires_residency { "residency required" } else { "no residency constraint" }, if state.server.tls_pinned { "pinned" } else { "unpinned" }),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    y += 16.0;
    for line in wrap(&why, 62).iter().take(2) {
        painter.text(Pos2::new(deploy.left() + 16.0, y), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        y += 15.0;
    }
    for issue in server_issues(&state.server).iter().take(2) {
        painter.text(
            Pos2::new(deploy.left() + 16.0, y),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, &format!("· {issue}"), ty.regular(ty.caption), deploy.width() - 32.0),
            ty.regular(ty.caption),
            theme.colors.warning(),
        );
        y += 15.0;
    }

    // Offline cache.
    let cache = Rect::from_min_size(Pos2::new(left, body_top + half * 0.52 + 12.0), Vec2::new(column, half * 0.48 - 12.0));
    panel(&painter, theme, cache);
    card_title(&painter, theme, ty, cache, "Offline policy cache");
    let health = cache_health(&state.offline, now());
    let decision = crate::organization::offline_decision(&state.offline, now());
    let (health_color, decision_text) = match decision {
        OfflineDecision::EnforceAll => (theme.colors.success(), "Every cached rule applies.".to_string()),
        OfflineDecision::EnforceSecurityOnly => (theme.colors.warning(), "Security rules stay enforced; changes wait for the server.".to_string()),
        OfflineDecision::Block(reason) => (theme.colors.danger(), reason),
    };
    let mut y = cache.top() + 42.0;
    painter.circle_filled(Pos2::new(cache.left() + 20.0, y + 6.0), 3.5, health_color);
    painter.text(Pos2::new(cache.left() + 30.0, y), Align2::LEFT_TOP, format!("{} · revision {}", health.label(), state.offline.applied_rev), ty.medium(ty.meta), theme.colors.text_primary());
    y += 20.0;
    for line in wrap(&decision_text, 64).iter().take(2) {
        painter.text(Pos2::new(cache.left() + 16.0, y), Align2::LEFT_TOP, line, ty.regular(ty.caption), theme.colors.text_secondary());
        y += 15.0;
    }
    painter.text(
        Pos2::new(cache.left() + 16.0, cache.bottom() - 20.0),
        Align2::LEFT_TOP,
        format!("Last sync {} · expires {}", age(state.offline.last_sync), age(state.offline.expires_at)),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Transparency: what the organization can and cannot see.
    let bounds = Rect::from_min_size(Pos2::new(left + column + 12.0, body_top), Vec2::new(column, half * 0.52));
    panel(&painter, theme, bounds);
    card_title(&painter, theme, ty, bounds, "What this organization can see");
    let mut y = bounds.top() + 42.0;
    for (line, allowed) in [
        ("Device compliance, policies and installed catalog apps", true),
        ("Security events and administrative actions", true),
        ("Personal files, passwords and private browsing", false),
        ("Personal Aether AI memory or conversations", false),
    ] {
        let color = if allowed { theme.colors.success() } else { theme.colors.danger() };
        painter.circle_filled(Pos2::new(bounds.left() + 20.0, y + 5.0), 3.0, color);
        painter.text(
            Pos2::new(bounds.left() + 30.0, y),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, line, ty.regular(ty.caption), bounds.width() - 46.0),
            ty.regular(ty.caption),
            theme.colors.text_secondary(),
        );
        y += 17.0;
    }
    painter.text(
        Pos2::new(bounds.right() - 16.0, bounds.bottom() - 20.0),
        Align2::RIGHT_TOP,
        if state.can(Permission::ManageOrganization) { "You are an owner or administrator" } else { "Restricted view" },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    // Branding, with validation that keeps Aether Flow readable.
    let brand = Rect::from_min_size(Pos2::new(left + column + 12.0, body_top + half * 0.52 + 12.0), Vec2::new(column, half * 0.48 - 12.0));
    panel(&painter, theme, brand);
    card_title(&painter, theme, ty, brand, "Organization identity");
    let swatch = Rect::from_min_size(Pos2::new(brand.left() + 16.0, brand.top() + 42.0), Vec2::new(30.0, 30.0));
    let accent = crate::tokens::parse_hex(&state.branding.accent).unwrap_or_else(|| theme.colors.accent());
    painter.rect_filled(swatch, theme.radii().xs, accent);
    painter.text(
        Pos2::new(swatch.right() + 10.0, brand.top() + 43.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &state.branding.org_name, ty.medium(ty.body), brand.width() - 90.0),
        ty.medium(ty.body),
        theme.colors.text_primary(),
    );
    painter.text(
        Pos2::new(swatch.right() + 10.0, brand.top() + 62.0),
        Align2::LEFT_TOP,
        format!("{} · wallpaper {}", state.branding.accent, if state.branding.wallpaper.is_empty() { "default" } else { "custom" }),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let issues = branding_issues(&state.branding);
    painter.text(
        Pos2::new(brand.left() + 16.0, brand.top() + 84.0),
        Align2::LEFT_TOP,
        if issues.is_empty() {
            "Validated against Aether Flow tokens; the theme itself is unchanged.".to_string()
        } else {
            issues.join(" ")
        },
        ty.regular(ty.caption),
        if issues.is_empty() { theme.colors.text_secondary() } else { theme.colors.warning() },
    );
    let cycle = Rect::from_min_size(Pos2::new(brand.left() + 16.0, brand.bottom() - 38.0), Vec2::new(150.0, 26.0));
    if small_button(ui, theme, ty, focus, cycle, "Try next accent", ButtonKind::Secondary) {
        let presets = crate::branding::PRESETS;
        let index = presets.iter().position(|preset| *preset == state.branding.accent).unwrap_or(0);
        let mut branding = state.branding.clone();
        branding.accent = presets[(index + 1) % presets.len()].into();
        state.set_branding(branding);
    }
    painter.text(
        Pos2::new(brand.right() - 16.0, brand.bottom() - 32.0),
        Align2::RIGHT_TOP,
        format!("{} mode", state.mode.label()),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

fn devices(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let left = area.left() + 24.0;
    let top = area.top() + 20.0;
    let list_width = 356.0_f32.min(area.width() * 0.36);
    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "Devices", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(left, top + 26.0), Align2::LEFT_TOP, Section::Devices.intro(), ty.regular(ty.meta), theme.colors.text_secondary());

    // Filters, chosen rather than typed.
    let filters = [("All", ""), ("7B", "Classroom 7B"), ("8A", "Classroom 8A"), ("BYOD", "BYOD")];
    let mut x = left;
    for (label, value) in filters {
        let rect = Rect::from_min_size(Pos2::new(x, top + 50.0), Vec2::new(52.0, 24.0));
        let selected = state.inventory_filter == value;
        if small_button(ui, theme, ty, focus, rect, label, if selected { ButtonKind::Primary } else { ButtonKind::Ghost }) {
            state.inventory_filter = value.to_string();
        }
        x += 58.0;
    }

    let list_top = top + 86.0;
    let list_bottom = area.bottom() - 56.0;
    let ids: Vec<u32> = state.filtered_devices().iter().map(|device| device.id).collect();
    let mut y = list_top;
    for id in &ids {
        if y + 62.0 > list_bottom {
            break;
        }
        let Some(device) = state.devices.iter().find(|device| device.id == *id).cloned() else { continue };
        let row = Rect::from_min_size(Pos2::new(left, y), Vec2::new(list_width, 56.0));
        let selected = state.selected_device == Some(device.id);
        let response = ui.interact(row, egui::Id::new(("org-device", device.id)), Sense::click());
        let focused = focus.register(response.id, row);
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
            painter.rect_filled(Rect::from_min_size(Pos2::new(row.left(), row.top() + 10.0), Vec2::new(2.5, 36.0)), 1.0, theme.colors.accent());
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        let (compliance, _) = device.compliance(now());
        painter.text(Pos2::new(row.left() + 12.0, row.top() + 10.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &device.name, ty.medium(ty.meta), row.width() - 110.0), ty.medium(ty.meta), theme.colors.text_primary());
        painter.text(
            Pos2::new(row.left() + 12.0, row.top() + 30.0),
            Align2::LEFT_TOP,
            format!("{} · {}", state.group_name(device.group), device.ownership.label()),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        status_dot(&painter, theme, Pos2::new(row.right() - 96.0, row.top() + 15.0), compliance_color(theme, compliance));
        painter.text(
            Pos2::new(row.right() - 88.0, row.top() + 10.0),
            Align2::LEFT_TOP,
            compliance.label(),
            ty.regular(ty.caption),
            compliance_color(theme, compliance),
        );
        painter.text(
            Pos2::new(row.right() - 12.0, row.top() + 30.0),
            Align2::RIGHT_TOP,
            age(device.last_seen),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        if widgets::activated(ui.ctx(), &response, focused) {
            state.selected_device = Some(device.id);
        }
        y += 62.0;
    }
    if ids.is_empty() {
        painter.text(Pos2::new(left + 4.0, list_top + 12.0), Align2::LEFT_TOP, "No device matches this filter.", ty.regular(ty.meta), theme.colors.text_tertiary());
    }

    let enroll = Rect::from_min_size(Pos2::new(left, area.bottom() - 40.0), Vec2::new(list_width, 30.0));
    if small_button(ui, theme, ty, focus, enroll, "Issue an enrollment code", ButtonKind::Secondary) {
        let group = state.selected_device().map(|device| device.group).unwrap_or(1);
        state.request_enrollment(group);
    }
    if let Some(code) = state.enrollment.iter().filter(|entry| entry.usable(now()).is_ok()).last().cloned() {
        painter.text(
            Pos2::new(left, area.bottom() - 6.0),
            Align2::LEFT_TOP,
            format!("Active code {} · {} use · expires {}", code.code, code.remaining(), age(code.expires_at)),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }

    let detail = Rect::from_min_max(Pos2::new(left + list_width + 20.0, list_top - 22.0), Pos2::new(area.right() - 24.0, area.bottom() - 4.0));
    panel(&painter, theme, detail);
    let Some(device) = state.selected_device().cloned() else {
        painter.text(Pos2::new(detail.left() + 18.0, detail.top() + 24.0), Align2::LEFT_TOP, "Select a device to see its state.", ty.regular(ty.meta), theme.colors.text_tertiary());
        return;
    };

    painter.text(Pos2::new(detail.left() + 18.0, detail.top() + 16.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &device.name, ty.semibold(ty.body), detail.width() - 160.0), ty.semibold(ty.body), theme.colors.text_primary());
    let (compliance, reasons) = device.compliance(now());
    let badge = Rect::from_min_size(Pos2::new(detail.right() - 118.0, detail.top() + 16.0), Vec2::new(100.0, 22.0));
    chip(&painter, theme, ty, badge, compliance.label(), compliance_color(theme, compliance));
    painter.text(
        Pos2::new(detail.left() + 18.0, detail.top() + 42.0),
        Align2::LEFT_TOP,
        format!("{} · {} · {} · {}", device.serial, state.group_name(device.group), device.site, device.ownership.label()),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let mut y = detail.top() + 66.0;
    painter.text(Pos2::new(detail.left() + 18.0, y), Align2::LEFT_TOP, "COMPLIANCE", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 16.0;
    if reasons.is_empty() {
        painter.text(Pos2::new(detail.left() + 18.0, y), Align2::LEFT_TOP, "Encryption, Secure Boot and check-in are all reported and current.", ty.regular(ty.caption), theme.colors.success());
        y += 16.0;
    } else {
        for reason in reasons.iter().take(3) {
            painter.text(Pos2::new(detail.left() + 18.0, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, &format!("· {reason}"), ty.regular(ty.caption), detail.width() - 36.0), ty.regular(ty.caption), theme.colors.warning());
            y += 15.0;
        }
    }

    let rules = effective_policy(&state.policies, &device, now());
    painter.text(Pos2::new(detail.left() + 18.0, y + 8.0), Align2::LEFT_TOP, "APPLIED POLICIES", ty.medium(ty.caption), theme.colors.text_tertiary());
    y += 24.0;
    if rules.applied.is_empty() {
        painter.text(Pos2::new(detail.left() + 18.0, y), Align2::LEFT_TOP, "No signed, verified, current revision targets this device.", ty.regular(ty.caption), theme.colors.warning());
        y += 16.0;
    } else {
        for id in rules.applied.iter().take(3) {
            let label = state.policies.iter().find(|policy| &policy.id == id).map(|policy| format!("{} · revision {}", policy.name, policy.revision)).unwrap_or_else(|| id.clone());
            painter.text(Pos2::new(detail.left() + 18.0, y), Align2::LEFT_TOP, format!("· {label}"), ty.regular(ty.caption), theme.colors.text_secondary());
            y += 15.0;
        }
    }
    if let Some((id, reason)) = rules.rejected.first() {
        painter.text(
            Pos2::new(detail.left() + 18.0, y),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, &format!("· {id} not applied: {reason}"), ty.regular(ty.caption), detail.width() - 36.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 16.0;
    }

    let actions_top = detail.bottom() - 120.0;
    painter.text(Pos2::new(detail.left() + 18.0, actions_top - 20.0), Align2::LEFT_TOP, "ACTIONS · APPROVAL REQUIRED", ty.medium(ty.caption), theme.colors.text_tertiary());
    let mut index = 0;
    let mut push = |ui: &mut Ui, focus: &mut Focus, state: &mut Organization, action: RemoteAction, label: &str, kind: ButtonKind| {
        let column = index % 3;
        let row = index / 3;
        let rect = Rect::from_min_size(Pos2::new(detail.left() + 18.0 + column as f32 * 132.0, actions_top + row as f32 * 34.0), Vec2::new(124.0, 28.0));
        index += 1;
        if small_button(ui, theme, ty, focus, rect, label, kind) {
            match action {
                RemoteAction::Assist => {
                    state.notice = Some("Remote assistance needs a session the person on the device accepts; no assistance transport is implemented in this build.".into());
                }
                _ => state.request_action(action, None),
            }
        }
    };
    let mut buttons = vec![(RemoteAction::Lock, "Lock", ButtonKind::Secondary), (RemoteAction::RevokeAccess, "Revoke access", ButtonKind::Secondary)];
    if device.ownership == crate::organization::Ownership::Byod {
        buttons.push((RemoteAction::RemoveOrgData, "Remove org data", ButtonKind::Secondary));
        if device.byod_workspace {
            buttons.push((RemoteAction::WipeCompanyData, "Erase workspace", ButtonKind::Secondary));
        }
    } else {
        buttons.push((RemoteAction::WipeDevice, "Erase device", ButtonKind::Secondary));
    }
    buttons.push((RemoteAction::Locate, "Locate", ButtonKind::Ghost));
    buttons.push((RemoteAction::Assist, "Assist", ButtonKind::Ghost));
    for (action, label, kind) in buttons {
        push(ui, focus, state, action, label, kind);
    }
    painter.text(
        Pos2::new(detail.left() + 18.0, detail.bottom() - 42.0),
        Align2::LEFT_TOP,
        "Location needs a recorded lawful basis; wiping a personal device is refused.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

// ---------------------------------------------------------------------------
// People
// ---------------------------------------------------------------------------

fn people(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let left = area.left() + 24.0;
    let top = area.top() + 20.0;
    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "People", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(left, top + 26.0), Align2::LEFT_TOP, Section::People.intro(), ty.regular(ty.meta), theme.colors.text_secondary());

    let list_width = 330.0_f32.min(area.width() * 0.34);
    let list_top = top + 54.0;
    let ids: Vec<u32> = state.principals.iter().map(|principal| principal.id).collect();
    let mut y = list_top;
    for id in ids {
        if y + 44.0 > area.bottom() - 12.0 {
            break;
        }
        let Some(principal) = state.principals.iter().find(|principal| principal.id == id).cloned() else { continue };
        let row = Rect::from_min_size(Pos2::new(left, y), Vec2::new(list_width, 40.0));
        let selected = state.selected_principal == Some(principal.id);
        let response = ui.interact(row, egui::Id::new(("org-person", principal.id)), Sense::click());
        let focused = focus.register(response.id, row);
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        painter.text(Pos2::new(row.left() + 10.0, row.top() + 7.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &principal.name, ty.medium(ty.meta), row.width() - 90.0), ty.medium(ty.meta), theme.colors.text_primary());
        painter.text(
            Pos2::new(row.left() + 10.0, row.top() + 23.0),
            Align2::LEFT_TOP,
            format!("{} · {}", principal.role.label(), principal.kind_label()),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let color = match principal.state {
            crate::organization::AccountState::Active => theme.colors.success(),
            crate::organization::AccountState::Suspended => theme.colors.warning(),
            crate::organization::AccountState::Revoked => theme.colors.danger(),
        };
        status_dot(&painter, theme, Pos2::new(row.right() - 74.0, row.top() + 13.0), color);
        painter.text(Pos2::new(row.right() - 66.0, row.top() + 7.0), Align2::LEFT_TOP, principal.state.label(), ty.regular(ty.caption), color);
        if widgets::activated(ui.ctx(), &response, focused) {
            state.selected_principal = Some(principal.id);
        }
        y += 44.0;
    }

    let detail = Rect::from_min_max(Pos2::new(left + list_width + 20.0, list_top - 6.0), Pos2::new(area.right() - 24.0, area.bottom() - 6.0));
    let Some(principal) = state.selected_principal().cloned() else { return };
    panel(&painter, theme, detail);
    painter.text(Pos2::new(detail.left() + 16.0, detail.top() + 14.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &principal.name, ty.semibold(ty.body), detail.width() - 140.0), ty.semibold(ty.body), theme.colors.text_primary());
    chip(&painter, theme, ty, Rect::from_min_size(Pos2::new(detail.right() - 106.0, detail.top() + 14.0), Vec2::new(90.0, 21.0)), principal.role.label(), theme.colors.accent());
    let details = format!(
        "{} · {} · groups: {}",
        principal.kind_label(),
        principal.state.label(),
        if principal.groups.is_empty() { "none".to_string() } else { principal.groups.iter().map(|group| state.group_name(*group).to_string()).collect::<Vec<_>>().join(", ") }
    );
    painter.text(Pos2::new(detail.left() + 16.0, detail.top() + 40.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &details, ty.regular(ty.caption), detail.width() - 32.0), ty.regular(ty.caption), theme.colors.text_tertiary());
    if let Some(until) = principal.temporary_until {
        painter.text(
            Pos2::new(detail.left() + 16.0, detail.top() + 56.0),
            Align2::LEFT_TOP,
            format!("Temporary access ends {}", age(until)),
            ty.regular(ty.caption),
            theme.colors.warning(),
        );
    }

    let permissions: Vec<&str> = principal.role.permissions().iter().map(|permission| permission.label()).collect();
    painter.text(Pos2::new(detail.left() + 16.0, detail.top() + 80.0), Align2::LEFT_TOP, "ROLE PERMISSIONS · LEAST PRIVILEGE", ty.medium(ty.caption), theme.colors.text_tertiary());
    let text = if permissions.is_empty() {
        "No administrative permission. This account is a subject of policy, not an operator.".to_string()
    } else {
        permissions.join(" · ")
    };
    let mut y = detail.top() + 98.0;
    for line in wrap(&text, 92).iter().take(3) {
        painter.text(Pos2::new(detail.left() + 16.0, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, line, ty.regular(ty.caption), detail.width() - 32.0), ty.regular(ty.caption), theme.colors.text_secondary());
        y += 15.0;
    }

    let revoke = Rect::from_min_size(Pos2::new(detail.left() + 16.0, y + 6.0), Vec2::new(150.0, 28.0));
    if principal.state != crate::organization::AccountState::Revoked {
        if small_button(ui, theme, ty, focus, revoke, "Revoke account", ButtonKind::Secondary) {
            state.request_revoke_account(principal.id);
        }
    }

    // Groups and identity, side by side.
    let bottom_top = detail.bottom() - 172.0;
    let half = (detail.width() - 44.0) / 2.0;
    let groups = Rect::from_min_size(Pos2::new(detail.left() + 16.0, bottom_top), Vec2::new(half, 156.0));
    let identity = Rect::from_min_size(Pos2::new(groups.right() + 12.0, bottom_top), Vec2::new(half, 156.0));
    panel(&painter, theme, groups);
    panel(&painter, theme, identity);
    card_title(&painter, theme, ty, groups, "Groups");
    let mut y = groups.top() + 42.0;
    for group in state.groups.iter().take(3) {
        painter.text(Pos2::new(groups.left() + 14.0, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, &group.name, ty.regular(ty.caption), groups.width() - 92.0), ty.regular(ty.caption), theme.colors.text_secondary());
        painter.text(Pos2::new(groups.right() - 14.0, y), Align2::RIGHT_TOP, format!("{} members", group.members.len()), ty.regular(ty.caption), theme.colors.text_tertiary());
        y += 16.0;
    }
    painter.text(
        Pos2::new(groups.left() + 14.0, groups.bottom() - 34.0),
        Align2::LEFT_TOP,
        "Classrooms and departments receive policy,",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(groups.left() + 14.0, groups.bottom() - 20.0),
        Align2::LEFT_TOP,
        "never per-person overrides.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    card_title(&painter, theme, ty, identity, "Identity provider");
    painter.text(
        Pos2::new(identity.left() + 14.0, identity.top() + 40.0),
        Align2::LEFT_TOP,
        format!("{} · {}", state.idp.kind.label(), state.idp.issuer),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    let issues = idp_issues(&state.idp);
    painter.text(
        Pos2::new(identity.left() + 14.0, identity.top() + 58.0),
        Align2::LEFT_TOP,
        if state.idp.tested_at.is_some() { "Sign-in tested and recorded." } else { "Configured, not verified: no sign-in has been tested." },
        ty.regular(ty.caption),
        if state.idp.tested_at.is_some() { theme.colors.success() } else { theme.colors.warning() },
    );
    let mut y = identity.top() + 76.0;
    for issue in issues.iter().take(2) {
        painter.text(Pos2::new(identity.left() + 14.0, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, &format!("· {issue}"), ty.regular(ty.caption), identity.width() - 28.0), ty.regular(ty.caption), theme.colors.warning());
        y += 15.0;
    }
    painter.text(
        Pos2::new(identity.left() + 14.0, identity.bottom() - 34.0),
        Align2::LEFT_TOP,
        "OIDC, SAML and LDAP/AD map groups.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(identity.left() + 14.0, identity.bottom() - 20.0),
        Align2::LEFT_TOP,
        "No credential is stored by this console.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

// ---------------------------------------------------------------------------
// Policies
// ---------------------------------------------------------------------------

fn policies(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let left = area.left() + 24.0;
    let top = area.top() + 20.0;
    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "Policies", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(left, top + 26.0), Align2::LEFT_TOP, Section::Policies.intro(), ty.regular(ty.meta), theme.colors.text_secondary());

    let list_width = 330.0_f32.min(area.width() * 0.34);
    let list_top = top + 54.0;
    let ids: Vec<String> = state.policies.iter().map(|policy| policy.id.clone()).collect();
    let mut y = list_top;
    for id in ids {
        if y + 50.0 > area.bottom() - 150.0 {
            break;
        }
        let Some(policy) = state.policies.iter().find(|policy| policy.id == id).cloned() else { continue };
        let row = Rect::from_min_size(Pos2::new(left, y), Vec2::new(list_width, 46.0));
        let selected = state.selected_policy() .map(|entry| entry.id == policy.id).unwrap_or(false);
        let response = ui.interact(row, egui::Id::new(("org-policy", &policy.id)), Sense::click());
        let focused = focus.register(response.id, row);
        if selected {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(2));
        } else if response.hovered() {
            painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
        }
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        painter.text(Pos2::new(row.left() + 10.0, row.top() + 7.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &policy.name, ty.medium(ty.meta), row.width() - 100.0), ty.medium(ty.meta), theme.colors.text_primary());
        painter.text(
            Pos2::new(row.left() + 10.0, row.top() + 25.0),
            Align2::LEFT_TOP,
            format!("revision {} · {}", policy.revision, policy.mode.label()),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        let (label, color) = if policy.revoked {
            ("Revoked", theme.colors.danger())
        } else if policy.usable(now()).is_ok() {
            ("Verified", theme.colors.success())
        } else {
            ("Refused", theme.colors.warning())
        };
        painter.text(Pos2::new(row.right() - 12.0, row.top() + 7.0), Align2::RIGHT_TOP, label, ty.regular(ty.caption), color);
        if widgets::activated(ui.ctx(), &response, focused) {
            state.selected_policy = Some(policy.id.clone());
        }
        y += 50.0;
    }

    // Cache and exam state under the list.
    let cache = Rect::from_min_size(Pos2::new(left, area.bottom() - 164.0), Vec2::new(list_width, 72.0));
    panel(&painter, theme, cache);
    card_title(&painter, theme, ty, cache, "Offline cache");
    let health = cache_health(&state.offline, now());
    painter.text(
        Pos2::new(cache.left() + 14.0, cache.top() + 38.0),
        Align2::LEFT_TOP,
        format!("{} · revision {} · expires {}", health.label(), state.offline.applied_rev, age(state.offline.expires_at)),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    painter.text(
        Pos2::new(cache.left() + 14.0, cache.top() + 54.0),
        Align2::LEFT_TOP,
        "Security rules are never dropped while offline.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    if state.mode == Mode::School {
        if let Some(exam) = state.exam.clone() {
            painter.text(
                Pos2::new(left, area.bottom() - 82.0),
                Align2::LEFT_TOP,
                widgets::ellipsis(
                    &painter,
                    &format!("Exam active · {} · authorized by {}", exam.window, state.principal_name(exam.authorized_by)),
                    ty.regular(ty.caption),
                    list_width,
                ),
                ty.regular(ty.caption),
                theme.colors.accent(),
            );
        }
        let exam = Rect::from_min_size(Pos2::new(left, area.bottom() - 52.0), Vec2::new(list_width, 34.0));
        if state.exam_active() {
            if small_button(ui, theme, ty, focus, exam, "End exam mode", ButtonKind::Secondary) {
                state.end_exam();
            }
        } else if small_button(ui, theme, ty, focus, exam, "Start a 45-minute exam", ButtonKind::Secondary) {
            let group = state.selected_device().map(|device| device.group).unwrap_or(1);
            state.request_exam(group, 45);
        }
    }

    let detail = Rect::from_min_max(Pos2::new(left + list_width + 20.0, list_top - 6.0), Pos2::new(area.right() - 24.0, area.bottom() - 6.0));
    let Some(policy) = state.selected_policy().cloned() else { return };
    panel(&painter, theme, detail);
    painter.text(Pos2::new(detail.left() + 16.0, detail.top() + 14.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &policy.name, ty.semibold(ty.body), detail.width() - 180.0), ty.semibold(ty.body), theme.colors.text_primary());
    let trust_label = if policy.revoked {
        "Revoked"
    } else if policy.trust() == Trust::Verified {
        "Signature verified"
    } else {
        "Signature unverified"
    };
    chip(
        &painter,
        theme,
        ty,
        Rect::from_min_size(Pos2::new(detail.right() - 140.0, detail.top() + 14.0), Vec2::new(124.0, 21.0)),
        trust_label,
        if policy.revoked { theme.colors.danger() } else if policy.trust() == Trust::Verified { theme.colors.success() } else { theme.colors.warning() },
    );
    painter.text(
        Pos2::new(detail.left() + 16.0, detail.top() + 40.0),
        Align2::LEFT_TOP,
        format!(
            "revision {} · key {} · expires {} · {} target group(s)",
            policy.revision,
            policy.key_id,
            if policy.expires_at == 0 { "never".to_string() } else { age(policy.expires_at) },
            policy.targets.len()
        ),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(detail.left() + 16.0, detail.top() + 56.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(
            &painter,
            if policy.signature_verified_by.is_some() {
                "Verified here with the pinned Ed25519 key; the envelope matched and was not altered."
            } else {
                "No verified signature is on file. Verify it against the pinned management key."
            },
            ty.regular(ty.caption),
            detail.width() - 190.0,
        ),
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    if !policy.revoked {
        let revoke = Rect::from_min_size(Pos2::new(detail.right() - 156.0, detail.top() + 42.0), Vec2::new(140.0, 24.0));
        if small_button(ui, theme, ty, focus, revoke, "Revoke revision", ButtonKind::Secondary) {
            state.request_revoke_policy(policy.id.clone());
        }
        let verify = Rect::from_min_size(Pos2::new(detail.right() - 156.0, detail.top() + 70.0), Vec2::new(140.0, 24.0));
        if small_button(ui, theme, ty, focus, verify, "Verify signature", ButtonKind::Secondary) {
            let path = crate::management::key_path();
            match std::fs::read_to_string(&path) {
                Ok(key) => match state.verify_policy_signature(&policy.id, &key) {
                    Ok(()) => state.notice = Some(format!("{} signature verified against the pinned key.", policy.name)),
                    Err(error) => state.notice = Some(error),
                },
                Err(_) => state.notice = Some(format!(
                    "No pinned management key at {}. Install the organization's Ed25519 public key there before verifying.",
                    path.display()
                )),
            }
        }
    }

    painter.text(Pos2::new(detail.left() + 16.0, detail.top() + 82.0), Align2::LEFT_TOP, "RULES", ty.medium(ty.caption), theme.colors.text_tertiary());
    let mut y = detail.top() + 100.0;
    let limit = ((detail.bottom() - 110.0 - y) / 16.0).max(1.0) as usize;
    for (key, value) in policy.rules.iter().take(limit.min(9)) {
        painter.text(Pos2::new(detail.left() + 16.0, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, key, ty.regular(ty.caption), detail.width() * 0.5), ty.regular(ty.caption), theme.colors.text_secondary());
        painter.text(Pos2::new(detail.left() + detail.width() * 0.52, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, value, ty.medium(ty.caption), detail.width() * 0.44), ty.medium(ty.caption), theme.colors.text_primary());
        y += 16.0;
    }

    if let Some(effective) = state.effective_for_selected() {
        painter.text(
            Pos2::new(detail.left() + 16.0, detail.bottom() - 26.0),
            Align2::LEFT_TOP,
            format!(
                "{} rule(s) applied to the selected device · {} revision(s) refused",
                effective.rules.len(),
                effective.rejected.len()
            ),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }
}

// ---------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------

fn apps(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let left = area.left() + 24.0;
    let top = area.top() + 20.0;
    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "Applications", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(left, top + 26.0), Align2::LEFT_TOP, Section::Apps.intro(), ty.regular(ty.meta), theme.colors.text_secondary());

    let list_width = 356.0_f32.min(area.width() * 0.36);
    let list_top = top + 54.0;
    let mut y = list_top;
    for app in state.apps.clone() {
        if y + 46.0 > area.bottom() - 120.0 {
            break;
        }
        let row = Rect::from_min_size(Pos2::new(left, y), Vec2::new(list_width, 42.0));
        artist_row(&painter, theme, ty, row, &app.name, &format!("{} · {} · {} MB", app.version, app.category, app.size_mb), theme.colors.text_primary());
        let color = match app.state {
            AppState::Approved => theme.colors.success(),
            AppState::PendingReview => theme.colors.warning(),
            AppState::Blocked => theme.colors.danger(),
        };
        painter.text(Pos2::new(row.right() - 12.0, row.top() + 12.0), Align2::RIGHT_TOP, app.state.label(), ty.regular(ty.caption), color);
        y += 46.0;
    }

    let deploy = Rect::from_min_size(Pos2::new(left, area.bottom() - 104.0), Vec2::new(list_width, 28.0));
    let selected = state.apps.iter().find(|app| app.state == AppState::Approved).cloned();
    if let Some(app) = selected {
        if small_button(ui, theme, ty, focus, deploy, &format!("Deploy {} to group", app.name), ButtonKind::Secondary) {
            let group = state.selected_device().map(|device| device.group).unwrap_or(1);
            state.request_deploy(app.id.clone(), group);
        }
    }
    painter.text(
        Pos2::new(left, area.bottom() - 66.0),
        Align2::LEFT_TOP,
        "Only approved, mode-appropriate catalog entries deploy. Internal builds are signed.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(left, area.bottom() - 48.0),
        Align2::LEFT_TOP,
        "School allowlists apply to students; staff sets come from their group policy.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let detail = Rect::from_min_max(Pos2::new(left + list_width + 20.0, list_top - 6.0), Pos2::new(area.right() - 24.0, area.bottom() - 6.0));
    panel(&painter, theme, detail);
    card_title(&painter, theme, ty, detail, "Update rings");
    let mut y = detail.top() + 44.0;
    for ring in state.rings.iter() {
        painter.text(Pos2::new(detail.left() + 16.0, y), Align2::LEFT_TOP, &ring.name, ty.medium(ty.meta), theme.colors.text_primary());
        painter.text(Pos2::new(detail.left() + 120.0, y), Align2::LEFT_TOP, format!("{} day delay · {} · {}", ring.delay_days, ring.channel, if ring.automatic { "automatic" } else { "approved manually" }), ty.regular(ty.caption), theme.colors.text_secondary());
        y += 26.0;
    }
    painter.text(
        Pos2::new(detail.left() + 16.0, detail.top() + 44.0 + state.rings.len() as f32 * 26.0 + 8.0),
        Align2::LEFT_TOP,
        "Updates are policy, not a console switch: a device follows the ring its group policy names.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let catalog = Rect::from_min_size(Pos2::new(detail.left() + 16.0, detail.bottom() - 150.0), Vec2::new(detail.width() - 32.0, 138.0));
    panel(&painter, theme, catalog);
    card_title(&painter, theme, ty, catalog, "Deployment");
    painter.text(
        Pos2::new(catalog.left() + 14.0, catalog.top() + 40.0),
        Align2::LEFT_TOP,
        "Catalog entries carry a version, a source and an approval state. A pending entry",
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    painter.text(
        Pos2::new(catalog.left() + 14.0, catalog.top() + 56.0),
        Align2::LEFT_TOP,
        "cannot be deployed, and a mode mismatch is refused by the engine, not hidden.",
        ty.regular(ty.caption),
        theme.colors.text_secondary(),
    );
    painter.text(
        Pos2::new(catalog.left() + 14.0, catalog.top() + 82.0),
        Align2::LEFT_TOP,
        "Install and removal run on the device through its package manager; this console",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(catalog.left() + 14.0, catalog.top() + 98.0),
        Align2::LEFT_TOP,
        "records the deployment and audits it. It does not claim the install completed.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

// ---------------------------------------------------------------------------
// Audit
// ---------------------------------------------------------------------------

fn audit(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let painter = ui.painter().clone();
    let left = area.left() + 24.0;
    let top = area.top() + 20.0;
    painter.text(Pos2::new(left, top), Align2::LEFT_TOP, "Audit & compliance", ty.semibold(ty.heading), theme.colors.text_primary());
    painter.text(Pos2::new(left, top + 26.0), Align2::LEFT_TOP, Section::Audit.intro(), ty.regular(ty.meta), theme.colors.text_secondary());

    let summary_width = 300.0_f32.min(area.width() * 0.3);
    let summary = Rect::from_min_size(Pos2::new(left, top + 54.0), Vec2::new(summary_width, area.bottom() - top - 76.0));
    panel(&painter, theme, summary);
    card_title(&painter, theme, ty, summary, "Compliance report");
    let (total, compliant, attention) = state.counts();
    let mut y = summary.top() + 44.0;
    painter.text(Pos2::new(summary.left() + 14.0, y), Align2::LEFT_TOP, format!("{compliant} of {total} devices compliant"), ty.medium(ty.body), theme.colors.text_primary());
    y += 26.0;
    for (_, name, group, state_label, reasons) in state.compliance_report().iter().take(5) {
        painter.text(Pos2::new(summary.left() + 14.0, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, name, ty.medium(ty.caption), summary.width() - 28.0), ty.medium(ty.caption), theme.colors.text_primary());
        y += 14.0;
        painter.text(
            Pos2::new(summary.left() + 14.0, y),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, &format!("{group} · {state_label} · {}", if reasons.is_empty() { "all reported facts current" } else { reasons }), ty.regular(ty.caption), summary.width() - 28.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += 20.0;
    }
    if attention > 0 {
        painter.text(
            Pos2::new(summary.left() + 14.0, y + 4.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, &format!("{attention} device(s) need action"), ty.regular(ty.caption), summary.width() - 28.0),
            ty.regular(ty.caption),
            theme.colors.warning(),
        );
    }
    painter.text(
        Pos2::new(summary.left() + 14.0, summary.bottom() - 34.0),
        Align2::LEFT_TOP,
        "Unknown facts are at risk, never compliant.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(summary.left() + 14.0, summary.bottom() - 20.0),
        Align2::LEFT_TOP,
        "The audit log holds 500 entries locally.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let table = Rect::from_min_max(Pos2::new(left + summary_width + 16.0, top + 54.0), Pos2::new(area.right() - 24.0, area.bottom() - 6.0));
    panel(&painter, theme, table);
    let columns = [("WHEN", 0.13), ("ACTOR", 0.24), ("ACTION", 0.26), ("TARGET", 0.2), ("OUTCOME", 0.17)];
    let mut x = table.left() + 14.0;
    for (label, share) in columns {
        painter.text(Pos2::new(x, table.top() + 14.0), Align2::LEFT_TOP, label, ty.medium(ty.caption), theme.colors.text_tertiary());
        x += (table.width() - 28.0) * share;
    }
    painter.line_segment(
        [Pos2::new(table.left() + 14.0, table.top() + 34.0), Pos2::new(table.right() - 14.0, table.top() + 34.0)],
        Stroke::new(1.0, theme.colors.border_subtle()),
    );
    let row_height = 42.0;
    let capacity = ((table.height() - 50.0) / row_height).max(0.0) as usize;
    let mut y = table.top() + 44.0;
    for entry in state.audit.iter().take(capacity) {
        let mut x = table.left() + 14.0;
        let widths: Vec<f32> = columns.iter().map(|(_, share)| (table.width() - 28.0) * share).collect();
        painter.text(Pos2::new(x, y), Align2::LEFT_TOP, age(entry.at), ty.regular(ty.caption), theme.colors.text_tertiary());
        x += widths[0];
        painter.text(Pos2::new(x, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, &entry.actor, ty.regular(ty.caption), widths[1] - 8.0), ty.regular(ty.caption), theme.colors.text_secondary());
        x += widths[1];
        painter.text(Pos2::new(x, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, &entry.action, ty.medium(ty.caption), widths[2] - 8.0), ty.medium(ty.caption), theme.colors.text_primary());
        x += widths[2];
        painter.text(Pos2::new(x, y), Align2::LEFT_TOP, widgets::ellipsis(&painter, &entry.target, ty.regular(ty.caption), widths[3] - 8.0), ty.regular(ty.caption), theme.colors.text_secondary());
        x += widths[3];
        let color = if entry.outcome == "succeeded" { theme.colors.success() } else { theme.colors.warning() };
        painter.text(Pos2::new(x, y), Align2::LEFT_TOP, &entry.outcome, ty.regular(ty.caption), color);
        painter.text(
            Pos2::new(table.left() + 14.0, y + 15.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, &entry.detail, ty.regular(ty.caption), table.width() - 28.0),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        y += row_height;
    }
    if state.audit.is_empty() {
        painter.text(Pos2::new(table.left() + 14.0, table.top() + 56.0), Align2::LEFT_TOP, "No administrative action has been recorded yet.", ty.regular(ty.meta), theme.colors.text_tertiary());
    }
}

// ---------------------------------------------------------------------------
// Approval
// ---------------------------------------------------------------------------

fn approval(state: &mut Organization, theme: &Theme, ty: &Type, ui: &mut Ui, content: Rect, focus: &mut Focus) {
    let Some(pending) = state.pending.clone() else { return };
    let painter = ui.painter().clone();
    let height = 144.0;
    let rect = Rect::from_min_size(Pos2::new(content.left() + 24.0, content.bottom() + 6.0), Vec2::new(content.width() - 48.0, height));
    painter.rect_filled(rect.translate(Vec2::new(0.0, 4.0)), theme.radii().component("window"), egui::Color32::from_black_alpha(70));
    painter.rect_filled(rect, theme.radii().component("window"), theme.colors.surface(2));
    painter.rect_stroke(rect, theme.radii().component("window"), Stroke::new(1.0, theme.colors.border_strong()));
    painter.text(Pos2::new(rect.left() + 18.0, rect.top() + 14.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &pending.title, ty.semibold(ty.body), rect.width() - 36.0), ty.semibold(ty.body), theme.colors.text_primary());
    painter.text(
        Pos2::new(rect.left() + 18.0, rect.top() + 38.0),
        Align2::LEFT_TOP,
        widgets::ellipsis(&painter, &pending.body, ty.regular(ty.meta), rect.width() - 36.0),
        ty.regular(ty.meta),
        theme.colors.text_secondary(),
    );
    let detail = Rect::from_min_size(Pos2::new(rect.left() + 18.0, rect.top() + 60.0), Vec2::new(rect.width() - 36.0, 24.0));
    painter.rect_filled(detail, theme.radii().component("control"), theme.colors.surface(0));
    painter.text(
        Pos2::new(detail.left() + 8.0, detail.center().y),
        Align2::LEFT_CENTER,
        widgets::ellipsis(&painter, &pending.detail.replace('\n', " "), ty.regular(ty.caption), detail.width() - 16.0),
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(rect.left() + 18.0, rect.bottom() - 40.0),
        Align2::LEFT_TOP,
        "This action is authorized by your role, requires your approval and is written to the audit log.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    let cancel = Rect::from_min_size(Pos2::new(rect.right() - 206.0, rect.bottom() - 42.0), Vec2::new(90.0, 28.0));
    let approve = Rect::from_min_size(Pos2::new(rect.right() - 106.0, rect.bottom() - 42.0), Vec2::new(96.0, 28.0));
    if small_button(ui, theme, ty, focus, cancel, "Cancel", ButtonKind::Secondary) {
        state.cancel();
    }
    let label = match pending.action {
        PendingAction::Remote { action: RemoteAction::WipeDevice, .. } => "Erase",
        PendingAction::Remote { action: RemoteAction::RemoveOrgData, .. } => "Remove",
        PendingAction::RevokeAccount { .. } => "Revoke",
        PendingAction::RevokePolicy { .. } => "Revoke",
        PendingAction::Exam { .. } => "Start",
        PendingAction::Deploy { .. } => "Deploy",
        _ => "Approve",
    };
    if small_button(ui, theme, ty, focus, approve, label, ButtonKind::Primary) {
        state.approve();
    }
}

// ---------------------------------------------------------------------------
// Small pieces
// ---------------------------------------------------------------------------

fn panel(painter: &egui::Painter, theme: &Theme, rect: Rect) {
    painter.rect_filled(rect, theme.radii().component("card"), theme.colors.surface(1));
    painter.rect_stroke(rect, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
}

fn card_title(painter: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, title: &str) {
    painter.text(Pos2::new(rect.left() + 16.0, rect.top() + 14.0), Align2::LEFT_TOP, title, ty.medium(ty.body), theme.colors.text_primary());
}

fn chip(painter: &egui::Painter, theme: &Theme, ty: &Type, rect: Rect, label: &str, color: eframe::egui::Color32) {
    painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(3));
    painter.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, color));
    painter.text(rect.center(), Align2::CENTER_CENTER, widgets::ellipsis(painter, label, ty.medium(ty.caption), rect.width() - 8.0), ty.medium(ty.caption), color);
}

fn status_dot(painter: &egui::Painter, _theme: &Theme, center: Pos2, color: eframe::egui::Color32) {
    painter.circle_filled(center, 3.5, color);
}

fn compliance_color(theme: &Theme, state: Compliance) -> eframe::egui::Color32 {
    match state {
        Compliance::Compliant => theme.colors.success(),
        Compliance::AtRisk => theme.colors.warning(),
        Compliance::Noncompliant => theme.colors.danger(),
    }
}

fn artist_row(painter: &egui::Painter, theme: &Theme, ty: &Type, row: Rect, title: &str, detail: &str, color: eframe::egui::Color32) {
    painter.rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
    painter.text(Pos2::new(row.left() + 12.0, row.top() + 8.0), Align2::LEFT_TOP, widgets::ellipsis(painter, title, ty.medium(ty.meta), row.width() - 110.0), ty.medium(ty.meta), color);
    painter.text(Pos2::new(row.left() + 12.0, row.top() + 25.0), Align2::LEFT_TOP, detail, ty.regular(ty.caption), theme.colors.text_tertiary());
}

fn small_button(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, label: &str, kind: ButtonKind) -> bool {
    widgets::button_in(ui, theme, ty, focus, rect, label, kind).clicked()
}

fn segmented(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, labels: &[&str], selected: usize, id: &str) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
    let segment = rect.width() / labels.len().max(1) as f32;
    let mut chosen = None;
    for (index, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(Pos2::new(rect.left() + index as f32 * segment, rect.top()), Vec2::new(segment, rect.height()));
        if index == selected {
            painter.rect_filled(cell.shrink(2.0), theme.radii().xs, theme.colors.surface(4));
        }
        painter.text(
            cell.center(),
            Align2::CENTER_CENTER,
            *label,
            ty.medium(ty.caption),
            if index == selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        let response = ui.interact(cell, egui::Id::new((id, index)), Sense::click());
        let focused = focus.register(response.id, cell);
        if focused {
            widgets::focus_ring(&painter, theme, cell);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            chosen = Some(index);
        }
    }
    chosen
}

fn config(value: &str) -> String {
    value.to_string()
}

fn age(at: u64) -> String {
    if at == 0 {
        return "never".into();
    }
    let current = now();
    if at <= current {
        let delta = current - at;
        if delta < 60 {
            "just now".into()
        } else if delta < 3600 {
            format!("{}m ago", delta / 60)
        } else if delta < 86400 {
            format!("{}h ago", delta / 3600)
        } else {
            format!("{}d ago", delta / 86400)
        }
    } else {
        let delta = at - current;
        if delta < 3600 {
            format!("in {}m", delta / 60)
        } else if delta < 86400 {
            format!("in {}h", delta / 3600)
        } else {
            format!("in {}d", delta / 86400)
        }
    }
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}
