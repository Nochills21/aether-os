//! Aether Image Builder screen: the visual surface for the organization image
//! builder. Reads the engine state from `crate::builder::Builder` and renders
//! the specification, build history, channel selector and deployment queue as
//! glass cards inside the shared 44 px window chrome.

use crate::builder::Builder;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Ui, Vec2};

const RAIL: f32 = 196.0;
const HEADER: f32 = 78.0;

pub fn draw(
    state: &mut Builder,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    state.begin();

    // Header: glass toolbar across the top, with the app tile and live counts.
    let header = Rect::from_min_size(body.min, Vec2::new(body.width(), HEADER));
    crate::materials::glass_tokens(&painter, theme, header, 0.0, "glass-clear", false);
    painter.line_segment([header.left_bottom(), header.right_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));
    let mark = Rect::from_center_size(Pos2::new(header.left() + 34.0, header.center().y), Vec2::splat(28.0));
    widgets::app_tile(&painter, theme, mark, widgets::Icon::Chip, "builder", theme.radii().component("control"), 12.0);
    painter.text(
        Pos2::new(header.left() + 60.0, header.center().y - 10.0),
        Align2::LEFT_CENTER,
        "Aether Image Builder",
        ty.semibold(ty.heading),
        theme.colors.text_primary(),
    );
    let subtitle = format!(
        "{} · {} build{} · {} channel{}",
        state.edition.label(),
        state.builds.len(),
        if state.builds.len() == 1 { "" } else { "s" },
        state.channels.len(),
        if state.channels.len() == 1 { "" } else { "s" }
    );
    painter.text(
        Pos2::new(header.left() + 60.0, header.center().y + 11.0),
        Align2::LEFT_CENTER,
        widgets::ellipsis(&painter, &subtitle, ty.regular(ty.meta), (header.width() - 320.0).max(120.0)),
        ty.regular(ty.meta),
        theme.colors.text_secondary(),
    );
    let channel_text = match &state.selected_channel {
        Some(name) => format!("Channel: {name}"),
        None => "No channel selected".into(),
    };
    painter.text(
        Pos2::new(header.right() - 24.0, header.center().y),
        Align2::RIGHT_CENTER,
        widgets::ellipsis(&painter, &channel_text, ty.regular(ty.meta), 220.0),
        ty.regular(ty.meta),
        theme.colors.text_secondary(),
    );

    // Left rail: glass panel with the current image summary.
    let rail = Rect::from_min_max(Pos2::new(body.left(), header.bottom()), Pos2::new(body.left() + RAIL, body.bottom()));
    crate::materials::glass_tokens(&painter, theme, rail, 0.0, "glass-clear", true);
    painter.line_segment([rail.right_top(), rail.right_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));
    let left = rail.left() + 18.0;
    let mut ry = rail.top() + 24.0;
    painter.text(Pos2::new(left, ry), Align2::LEFT_TOP, "IMAGE WORKSPACE", ty.medium(ty.caption), theme.colors.text_tertiary());
    ry += 26.0;
    let channel_rail = state.selected_channel.clone().unwrap_or_else(|| "None".into());
    let summary = [
        ("Edition", state.edition.label().to_string()),
        ("Channel", channel_rail),
        ("Builds", state.builds.len().to_string()),
        ("Channels", state.channels.len().to_string()),
        ("Deploy jobs", state.jobs.len().to_string()),
        ("Actor", state.actor_name.clone()),
    ];
    for (label, value) in &summary {
        painter.text(Pos2::new(left, ry), Align2::LEFT_TOP, *label, ty.regular(ty.caption), theme.colors.text_tertiary());
        painter.text(
            Pos2::new(left, ry + 15.0),
            Align2::LEFT_TOP,
            widgets::ellipsis(&painter, value, ty.medium(ty.meta), rail.width() - 36.0),
            ty.medium(ty.meta),
            theme.colors.text_primary(),
        );
        ry += 42.0;
    }
    let foot = Rect::from_min_max(Pos2::new(rail.left() + 12.0, rail.bottom() - 82.0), Pos2::new(rail.right() - 12.0, rail.bottom() - 12.0));
    if foot.top() > ry + 8.0 && foot.height() > 40.0 {
        crate::materials::glass_tokens(&painter, theme, foot, theme.radii().component("card"), "glass-regular", false);
        painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 10.0), Align2::LEFT_TOP, "Local records only.", ty.medium(ty.caption), theme.colors.text_secondary());
        painter.text(Pos2::new(foot.left() + 12.0, foot.top() + 28.0), Align2::LEFT_TOP, "Publish and deploy ask first.", ty.regular(ty.caption), theme.colors.text_tertiary());
    }

    // Content: four glass cards. A single column on tall windows, a 2 x 2 grid
    // when the window is short so nothing paints outside the body.
    let content = Rect::from_min_max(Pos2::new(rail.right() + 20.0, header.bottom() + 14.0), Pos2::new(body.right() - 20.0, body.bottom() - 14.0));
    if content.width() < 240.0 || content.height() < 120.0 {
        return;
    }
    let title_h = 22.0;
    let gap = 12.0;
    if content.height() >= 460.0 {
        let usable = content.height() - 4.0 * title_h - 3.0 * gap;
        let spec_h = (usable * 0.24).clamp(78.0, 122.0);
        let builds_h = (usable * 0.29).clamp(82.0, 160.0);
        let channels_h = (usable * 0.18).clamp(66.0, 108.0);
        let jobs_h = (usable - spec_h - builds_h - channels_h).max(72.0);
        let mut y = content.top();
        for (title, height, kind) in [
            ("Image specification", spec_h, Card::Spec),
            ("Builds", builds_h, Card::Builds),
            ("Channels", channels_h, Card::Channels),
            ("Deployment queue", jobs_h, Card::Jobs),
        ] {
            painter.text(Pos2::new(content.left(), y + 2.0), Align2::LEFT_TOP, title, ty.semibold(ty.section * 0.78), theme.colors.text_primary());
            y += title_h;
            let rect = Rect::from_min_size(Pos2::new(content.left(), y), Vec2::new(content.width(), height.min((content.bottom() - y).max(44.0))));
            card(state, theme, ty, ui, focus, &painter, rect, kind);
            y = rect.bottom() + gap;
            if y >= content.bottom() {
                break;
            }
        }
    } else {
        let col_w = ((content.width() - gap) / 2.0).max(120.0);
        let row_h = ((content.height() - gap) / 2.0).max(60.0);
        let cells = [
            ("Image specification", Card::Spec, 0usize, 0usize),
            ("Builds", Card::Builds, 1, 0),
            ("Channels", Card::Channels, 0, 1),
            ("Deployment queue", Card::Jobs, 1, 1),
        ];
        for (title, kind, col, row) in cells {
            let x = content.left() + col as f32 * (col_w + gap);
            let y = content.top() + row as f32 * (row_h + gap);
            painter.text(Pos2::new(x, y + 1.0), Align2::LEFT_TOP, title, ty.semibold(ty.section * 0.72), theme.colors.text_primary());
            let card_h = (row_h - title_h).max(36.0);
            let rect = Rect::from_min_size(Pos2::new(x, y + title_h), Vec2::new(col_w, card_h));
            card(state, theme, ty, ui, focus, &painter, rect, kind);
        }
    }
}

#[derive(Clone, Copy)]
enum Card {
    Spec,
    Builds,
    Channels,
    Jobs,
}

#[allow(clippy::too_many_arguments)]
fn card(
    state: &mut Builder,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    focus: &mut Focus,
    painter: &egui::Painter,
    rect: Rect,
    kind: Card,
) {
    crate::materials::glass_tokens(painter, theme, rect, theme.radii().component("card"), "glass-regular", false);
    let clip = painter.with_clip_rect(rect.shrink(1.0));
    match kind {
        Card::Spec => {
            let left = rect.left() + 16.0;
            let mut y = rect.top() + 10.0;
            let value_w = (rect.width() - 150.0).max(60.0);
            let rows = [
                ("Organisation", state.spec.branding.org_name.clone()),
                ("Edition", state.edition.label().to_string()),
                ("Login message", state.spec.login_message.clone()),
                ("Appearance", format!("{} · {} dock · {}", state.spec.theme, state.spec.dock_position, if state.spec.show_shortcuts { "icons shown" } else { "icons hidden" })),
            ];
            for (label, value) in rows {
                if y + 18.0 > rect.bottom() - 6.0 {
                    break;
                }
                clip.text(Pos2::new(left, y), Align2::LEFT_TOP, label, ty.regular(ty.meta), theme.colors.text_tertiary());
                clip.text(
                    Pos2::new(left + 120.0, y),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(painter, &value, ty.medium(ty.meta), value_w),
                    ty.medium(ty.meta),
                    theme.colors.text_primary(),
                );
                y += 22.0;
            }
        }
        Card::Builds => {
            let left = rect.left() + 16.0;
            let mut y = rect.top() + 10.0;
            if state.builds.is_empty() {
                clip.text(Pos2::new(left, y), Align2::LEFT_TOP, "No builds yet.", ty.regular(ty.meta), theme.colors.text_tertiary());
            }
            for build in &state.builds {
                if y + 20.0 > rect.bottom() - 6.0 {
                    break;
                }
                clip.text(Pos2::new(left, y), Align2::LEFT_TOP, &build.id, ty.medium(ty.meta), theme.colors.text_primary());
                clip.text(Pos2::new(left + 78.0, y), Align2::LEFT_TOP, &build.version, ty.regular(ty.meta), theme.colors.text_secondary());
                clip.text(Pos2::new(left + 150.0, y), Align2::LEFT_TOP, build.state().label(), ty.regular(ty.meta), build_state_color(theme, build));
                let digest_x = (left + 240.0).min(rect.right() - 140.0);
                let digest_w = (rect.right() - 16.0 - digest_x).max(0.0);
                if digest_w > 40.0 {
                    clip.text(
                        Pos2::new(digest_x, y),
                        Align2::LEFT_TOP,
                        widgets::ellipsis(painter, &build.digest, ty.regular(ty.caption), digest_w),
                        ty.regular(ty.caption),
                        theme.colors.text_tertiary(),
                    );
                }
                y += 22.0;
            }
        }
        Card::Channels => {
            let left = rect.left() + 16.0;
            let mut x = left;
            let mut y = rect.top() + 10.0;
            let mut picked: Option<String> = None;
            for channel in &state.channels {
                let width = (channel.name.chars().count() as f32 * 7.0 + 26.0).clamp(54.0, 160.0);
                if x + width > rect.right() - 12.0 {
                    x = left;
                    y += 32.0;
                }
                if y + 28.0 > rect.bottom() - 6.0 {
                    break;
                }
                let btn_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(width, 28.0));
                let selected = state.selected_channel.as_ref().is_some_and(|name| name == &channel.name);
                let btn = widgets::button_in(
                    ui,
                    theme,
                    ty,
                    focus,
                    btn_rect,
                    &channel.name,
                    if selected { widgets::ButtonKind::Primary } else { widgets::ButtonKind::Ghost },
                );
                if widgets::activated(ui.ctx(), &btn, focus.visible && focus.ring == Some(btn_rect)) {
                    picked = Some(channel.name.clone());
                }
                x += width + 8.0;
            }
            if let Some(name) = picked {
                state.selected_channel = Some(name);
            }
            if state.channels.is_empty() {
                clip.text(Pos2::new(left, y), Align2::LEFT_TOP, "No channels yet.", ty.regular(ty.meta), theme.colors.text_tertiary());
            } else if let Some(channel) = state.channels.iter().find(|channel| state.selected_channel.as_deref() == Some(channel.name.as_str())) {
                let info = format!("{} · rollout {}% · {} published", channel.version, channel.rollout, if channel.frozen { "frozen" } else { "open" });
                clip.text(
                    Pos2::new(left, rect.bottom() - 24.0),
                    Align2::LEFT_TOP,
                    widgets::ellipsis(painter, &info, ty.regular(ty.caption), rect.width() - 32.0),
                    ty.regular(ty.caption),
                    theme.colors.text_tertiary(),
                );
            }
        }
        Card::Jobs => {
            let left = rect.left() + 16.0;
            let mut y = rect.top() + 10.0;
            if state.jobs.is_empty() {
                clip.text(Pos2::new(left, y), Align2::LEFT_TOP, "No deployment jobs yet.", ty.regular(ty.meta), theme.colors.text_tertiary());
            }
            for job in &state.jobs {
                if y + 20.0 > rect.bottom() - 6.0 {
                    break;
                }
                clip.text(Pos2::new(left, y), Align2::LEFT_TOP, format!("#{} {}@{}", job.id, job.build, job.version), ty.medium(ty.meta), theme.colors.text_primary());
                clip.text(Pos2::new(left + 190.0, y), Align2::LEFT_TOP, job.method.label(), ty.regular(ty.meta), theme.colors.text_secondary());
                let right_x = (rect.right() - 16.0).max(left + 250.0);
                let state_text = format!("{} · {}%", job.stage.label(), job.progress);
                clip.text(Pos2::new(right_x, y), Align2::RIGHT_TOP, state_text, ty.regular(ty.caption), theme.colors.text_tertiary());
                y += 22.0;
            }
        }
    }
}

fn build_state_color(theme: &Theme, build: &crate::builder::Build) -> egui::Color32 {
    use crate::builder::BuildState;
    match build.state() {
        BuildState::Published => theme.colors.success(),
        BuildState::RolledBack => theme.colors.warning(),
        BuildState::Ready => theme.colors.accent(),
        BuildState::Blocked => theme.colors.text_secondary(),
    }
}
