//! Aether Image Builder screen: the visual surface for the organization image
//! builder. Reads the engine state from `crate::builder::Builder` and renders
//! the specification editor, build history, channel selector and deployment
//! queue as ordinary Aether widgets.

use crate::builder::Builder;
use crate::tokens::Theme;
use crate::fonts::Type;
use crate::widgets::{self, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Ui, Layout, Align, Vec2, UiBuilder};

const RAIL: f32 = 196.0;
const HEADER: f32 = 78.0;

#[allow(dead_code)]
pub fn draw(
    state: &mut Builder,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
) {
    ui.allocate_new_ui(
        UiBuilder::new()
            .max_rect(body)
            .layout(Layout::top_down(Align::Min)),
        |mut inner| {
            let painter = inner.painter();
            painter.rect_filled(body, 0.0, theme.colors.surface(0));

            state.begin();
            header(state, theme, ty, &mut inner, body, focus);

            let rail = Rect::from_min_max(
                Pos2::new(body.left(), body.top() + HEADER),
                Pos2::new(body.left() + RAIL, body.bottom()),
            );
            let p = inner.painter().clone();
            p.rect_filled(rail, 0.0, theme.colors.surface(1));
            p.line_segment(
                [Pos2::new(rail.right(), rail.top()), Pos2::new(rail.right(), rail.bottom())],
                Stroke::new(1.0_f32, theme.colors.border_subtle()),
            );

            let content = Rect::from_min_max(
                Pos2::new(body.left() + RAIL + 16.0, body.top()),
                Pos2::new(body.right(), body.bottom()),
            );

            section_title(&p, theme, "Image specification");
            spec_card(state, theme, ty, &mut inner, content);
            inner.separator();
            section_title(&p, theme, "Builds");
            builds_card(state, theme, ty, &mut inner, content);
            inner.separator();
            section_title(&p, theme, "Channels");
            channels_card(state, theme, ty, &mut inner, content, focus);
            inner.separator();
            section_title(&p, theme, "Deployment queue");
            jobs_card(state, theme, ty, &mut inner, content);
        },
    );
}

fn header(
    state: &mut Builder,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    _body: Rect,
    focus: &mut Focus,
) {
    let title = Rect::from_min_max(
        Pos2::new(_body.left(), _body.top()),
        Pos2::new(_body.left() + RAIL, _body.top() + HEADER),
    );

    ui.allocate_new_ui(
        UiBuilder::new()
            .max_rect(title)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            let painter = ui.painter().clone();
            ui.spacing_mut().item_spacing.y = 8.0;
            widgets::text(&painter, Pos2::new(ui.max_rect().left() + 16.0, ui.max_rect().top()), "Aether Image Builder", ty.semibold(ty.heading), theme.colors.text_primary(), Align2::LEFT_CENTER);
            ui.spacing_mut().item_spacing.y = 4.0;
            if let Some(channel) = &state.selected_channel {
                widgets::text(&painter, Pos2::new(ui.max_rect().left() + 16.0, ui.max_rect().top()), channel, ty.regular(ty.meta), theme.colors.text_secondary(), Align2::LEFT_CENTER);
            } else {
                widgets::text(&painter, Pos2::new(ui.max_rect().left() + 16.0, ui.max_rect().top()), "No channel selected", ty.regular(ty.meta), theme.colors.text_secondary(), Align2::LEFT_CENTER);
            }
            ui.spacing_mut().item_spacing.y = 12.0;
            widgets::text(&painter, Pos2::new(ui.max_rect().left() + 16.0, ui.max_rect().top()), &format!("Edition: {:?}", state.edition), ty.regular(ty.caption), theme.colors.text_secondary(), Align2::LEFT_CENTER);
            ui.spacing_mut().item_spacing.y = 8.0;
        },
    );
}

fn section_title(p: &egui::Painter, theme: &Theme, text: &str) {
    let font = egui::FontId::new(17.0, egui::FontFamily::Proportional);
    let text_width = p.layout_no_wrap(text.to_owned(), font.clone(), theme.colors.text_primary()).size().x;
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(text_width + 16.0, 17.0));
    p.text(
        egui::Pos2::new(rect.left() + 8.0, rect.top() + (rect.height() - 17.0) / 2.0),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        theme.colors.text_primary(),
    );
}

fn spec_card(state: &mut Builder, theme: &Theme, _ty: &Type, ui: &mut Ui, body: Rect) {
    let card = egui::Rect::from_min_size(body.min, egui::Vec2::new(body.width(), 200.0));
    ui.allocate_new_ui(
        UiBuilder::new()
            .max_rect(card)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            let painter = ui.painter().clone();
            let p = &painter;
            p.rect_filled(card, 8.0, theme.colors.surface(1));
            p.rect_stroke(card, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            let inner2 = Rect::from_min_size(card.min + Vec2::splat(12.0), card.size() - Vec2::splat(24.0));
            ui.allocate_new_ui(
                UiBuilder::new()
                    .max_rect(inner2)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    let font = _ty.regular(_ty.body);
                    let p2 = &ui.painter();
                    widgets::text(p2.clone(), inner2.min + Vec2::new(0.0, 0.0), "Branding", font.clone(), theme.colors.text_primary(), Align2::LEFT_CENTER);
                    widgets::text(p2.clone(), inner2.min + Vec2::new(0.0, 16.0), "Login message", font, theme.colors.text_primary(), Align2::LEFT_CENTER);
                },
            );
        },
    );
}

fn builds_card(state: &mut Builder, theme: &Theme, _ty: &Type, ui: &mut Ui, body: Rect) {
    let list = egui::Rect::from_min_size(body.min, egui::Vec2::new(body.width(), 150.0));
    ui.allocate_new_ui(
        UiBuilder::new()
            .max_rect(list)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            let painter = ui.painter().clone();
            let p = &painter;
            p.rect_filled(list, 8.0, theme.colors.surface(1));
            p.rect_stroke(list, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            let inner2 = Rect::from_min_size(list.min + Vec2::splat(12.0), list.size() - Vec2::splat(24.0));
            ui.allocate_new_ui(
                UiBuilder::new()
                    .max_rect(inner2)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    let font = _ty.regular(_ty.body);
                    let caption = _ty.regular(_ty.caption);
                    for build in &state.builds {
                        let p2 = &ui.painter();
                        widgets::text(p2.clone(), inner2.min, &build.id, font.clone(), theme.colors.text_primary(), Align2::LEFT_CENTER);
                        widgets::text(p2.clone(), inner2.min + Vec2::new(80.0, 0.0), build.state().label(), font.clone(), theme.colors.text_primary(), Align2::LEFT_CENTER);
                        widgets::text(p2.clone(), inner2.min + Vec2::new(160.0, 0.0), &build.digest, caption.clone(), theme.colors.text_secondary(), Align2::LEFT_CENTER);
                    }
                },
            );
        },
    );
}

fn channels_card(
    state: &mut Builder,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
) {
    let list = egui::Rect::from_min_size(body.min, egui::Vec2::new(body.width(), 100.0));
    ui.allocate_new_ui(
        UiBuilder::new()
            .max_rect(list)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            let painter = ui.painter().clone();
            let p = &painter;
            p.rect_filled(list, 8.0, theme.colors.surface(1));
            p.rect_stroke(list, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            let inner2 = Rect::from_min_size(list.min + Vec2::splat(12.0), list.size() - Vec2::splat(24.0));
            ui.allocate_new_ui(
                UiBuilder::new()
                    .max_rect(inner2)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    for channel in &state.channels {
                        let btn_rect = Rect::from_min_size(inner2.min, Vec2::new(channel.name.len() as f32 * 7.0 + 16.0, 24.0));
                        let selected = state.selected_channel.as_ref().map_or(false, |c| c == &channel.name);
                        let btn = widgets::button_in(
                            ui,
                            theme,
                            ty,
                            focus,
                            btn_rect,
                            &channel.name,
                            if selected { widgets::ButtonKind::Primary } else { widgets::ButtonKind::Ghost },
                        );
                        if btn.clicked() {
                            state.selected_channel = Some(channel.name.clone());
                        }
                    }
                },
            );
        },
    );
}

fn jobs_card(state: &mut Builder, theme: &Theme, _ty: &Type, ui: &mut Ui, body: Rect) {
    let list = egui::Rect::from_min_size(body.min, egui::Vec2::new(body.width(), 120.0));
    ui.allocate_new_ui(
        UiBuilder::new()
            .max_rect(list)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            let painter = ui.painter().clone();
            let p = &painter;
            p.rect_filled(list, 8.0, theme.colors.surface(1));
            p.rect_stroke(list, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            let inner2 = Rect::from_min_size(list.min + Vec2::splat(12.0), list.size() - Vec2::splat(24.0));
            ui.allocate_new_ui(
                UiBuilder::new()
                    .max_rect(inner2)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    let font = _ty.regular(_ty.body);
                    let caption = _ty.regular(_ty.caption);
                    for job in &state.jobs {
                        let p2 = &ui.painter();
                        widgets::text(p2.clone(), inner2.min, &job.id.to_string(), font.clone(), theme.colors.text_primary(), Align2::LEFT_CENTER);
                        widgets::text(p2.clone(), inner2.min + Vec2::new(80.0, 0.0), job.method.label(), font.clone(), theme.colors.text_primary(), Align2::LEFT_CENTER);
                        widgets::text(p2.clone(), inner2.min + Vec2::new(160.0, 0.0), job.stage.label(), caption.clone(), theme.colors.text_secondary(), Align2::LEFT_CENTER);
                    }
                },
            );
        },
    );
}

