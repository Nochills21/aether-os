//! The Weather window.
//!
//! Two views. With no place chosen it asks for one and says exactly what gets
//! sent to the weather service. With a place it shows the current conditions
//! and the next five days, read from the service, with the time of the reading.
//! If the machine is offline it says so and offers a retry instead of showing
//! numbers from earlier.

use crate::fonts::Type;
use crate::tokens::Theme;
use crate::weather::{self, Status, Weather};
use crate::widgets::{self, ButtonKind, Focus};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};

const PAD: f32 = 28.0;

pub fn draw(weather: &mut Weather, theme: &Theme, ty: &Type, ui: &mut Ui, body: Rect, focus: &mut Focus) {
    let ctx = ui.ctx().clone();
    weather.poll(&ctx);
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let area = body.shrink2(Vec2::new(PAD, PAD));
    if area.width() < 200.0 || area.height() < 160.0 {
        return;
    }
    if weather.place.is_none() {
        choose_place(weather, theme, ty, ui, area, focus);
    } else {
        forecast_view(weather, theme, ty, ui, area, focus);
    }
}

/// Paint wrapped text and return the height it took.
fn paragraph(ui: &Ui, pos: Pos2, width: f32, text: &str, font: egui::FontId, color: egui::Color32) -> f32 {
    let painter = ui.painter();
    let galley = painter.layout(text.to_string(), font, color, width);
    let height = galley.size().y;
    painter.galley(pos, galley, color);
    height
}

fn choose_place(weather: &mut Weather, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    let mut y = area.top();
    painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "Weather", ty.semibold(ty.heading * 1.3), theme.colors.text_primary());
    y += ty.heading * 1.3 + 12.0;
    y += paragraph(
        ui,
        Pos2::new(area.left(), y),
        area.width().min(560.0),
        "Search for your city. Aether sends the name you type to open-meteo.com to find it, and the place you choose to get its forecast. Nothing is sent before you press Search, and nothing about this computer or you is included.",
        ty.regular(ty.body),
        theme.colors.text_secondary(),
    ) + 18.0;

    let button_w = 110.0;
    let field = Rect::from_min_size(Pos2::new(area.left(), y), Vec2::new((area.width() - button_w - 12.0).min(520.0), 40.0));
    let radius = theme.radii().component("input");
    painter.rect_filled(field, radius, theme.colors.surface(1));
    painter.rect_stroke(field, radius, Stroke::new(1.0, theme.colors.border_strong()));
    let id = egui::Id::new("weather-search");
    let response = widgets::put(ui, field.shrink2(Vec2::new(12.0, 8.0)), |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut weather.query)
                .id(id)
                .frame(false)
                .hint_text(egui::RichText::new("City name").color(theme.colors.text_disabled()))
                .font(ty.regular(ty.body))
                .desired_width(field.width() - 24.0)
                .text_color(theme.colors.text_primary()),
        )
    });
    if response.has_focus() {
        painter.rect_stroke(field.expand(1.0), radius, Stroke::new(2.0, theme.colors.accent()));
    }
    let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let button = Rect::from_min_size(Pos2::new(field.right() + 12.0, y), Vec2::new(button_w, 40.0));
    let resp = widgets::button_in(ui, theme, ty, focus, button, "Search", ButtonKind::Primary);
    if widgets::activated(&ctx, &resp, focus.ring == Some(button)) || enter {
        weather.search(&ctx);
    }
    y += 40.0 + 14.0;

    match &weather.status {
        Status::Searching => {
            painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, "Searching…", ty.regular(ty.body), theme.colors.text_secondary());
        }
        Status::Notice(text) => {
            y += paragraph(ui, Pos2::new(area.left(), y), area.width().min(560.0), text, ty.regular(ty.body), theme.colors.warning());
        }
        _ => {}
    }
    y += 8.0;

    let results = weather.results.clone();
    for (index, place) in results.iter().enumerate() {
        let row = Rect::from_min_size(Pos2::new(area.left(), y + index as f32 * 48.0), Vec2::new(area.width().min(560.0), 44.0));
        if row.bottom() > area.bottom() {
            break;
        }
        let resp = ui.interact(row, egui::Id::new(("weather-place", index)), Sense::click());
        let focused = focus.register(resp.id, row);
        painter.rect_filled(row, theme.radii().component("control"), if resp.hovered() { theme.colors.surface(3) } else { theme.colors.surface(1) });
        painter.text(Pos2::new(row.left() + 14.0, row.center().y), Align2::LEFT_CENTER, place.label(), ty.regular(ty.body), theme.colors.text_primary());
        if focused {
            widgets::focus_ring(&painter, theme, row);
        }
        if widgets::activated(&ctx, &resp, focused) {
            weather.choose(place.clone(), &ctx);
            return;
        }
    }
}

fn forecast_view(weather: &mut Weather, theme: &Theme, ty: &Type, ui: &mut Ui, area: Rect, focus: &mut Focus) {
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    let place = weather.place.clone().expect("checked by the caller");

    // Header: the place on the left, the three actions on the right.
    let mut right = area.right();
    for (label, action) in [("Change place", 0), ("Refresh", 1), (if weather.fahrenheit { "Show °C" } else { "Show °F" }, 2)] {
        let w = if action == 0 { 124.0 } else { 96.0 };
        let rect = Rect::from_min_size(Pos2::new(right - w, area.top()), Vec2::new(w, 34.0));
        right = rect.left() - 10.0;
        let resp = widgets::button_in(ui, theme, ty, focus, rect, label, ButtonKind::Secondary);
        if widgets::activated(&ctx, &resp, focus.ring == Some(rect)) {
            match action {
                0 => {
                    weather.change_place();
                    return;
                }
                1 => weather.refresh(&ctx),
                _ => {
                    let on = !weather.fahrenheit;
                    weather.set_fahrenheit(on);
                }
            }
        }
    }
    let header_w = (right - area.left()).max(120.0);
    let header = painter.layout(place.label(), ty.semibold(ty.heading), theme.colors.text_primary(), header_w);
    let header_h = header.size().y;
    painter.galley(Pos2::new(area.left(), area.top() + 4.0), header, theme.colors.text_primary());

    let mut y = area.top() + header_h.max(34.0) + 24.0;
    let Some(forecast) = weather.forecast.clone() else {
        let text = match &weather.status {
            Status::Notice(why) => format!("{why}\n\nPress Refresh to try again."),
            _ => "Loading the forecast…".to_string(),
        };
        let color = if matches!(weather.status, Status::Notice(_)) { theme.colors.warning() } else { theme.colors.text_secondary() };
        paragraph(ui, Pos2::new(area.left(), y), area.width().min(560.0), &text, ty.regular(ty.body), color);
        return;
    };

    // Current conditions.
    painter.text(Pos2::new(area.left(), y), Align2::LEFT_TOP, weather.show_temp(forecast.temp), ty.semibold(64.0), theme.colors.text_primary());
    let big_w = 190.0_f32.min(area.width() * 0.4);
    painter.text(Pos2::new(area.left() + big_w, y + 10.0), Align2::LEFT_TOP, weather::describe(forecast.code), ty.medium(ty.section), theme.colors.text_primary());
    painter.text(
        Pos2::new(area.left() + big_w, y + 10.0 + ty.section + 8.0),
        Align2::LEFT_TOP,
        if forecast.is_day { "Daytime" } else { "Night" },
        ty.regular(ty.meta),
        theme.colors.text_tertiary(),
    );
    y += 84.0;
    let details = format!("Feels like {}   ·   Humidity {}%   ·   Wind {:.0} km/h", weather.show_temp(forecast.feels), forecast.humidity, forecast.wind);
    y += paragraph(ui, Pos2::new(area.left(), y), area.width(), &details, ty.regular(ty.body), theme.colors.text_secondary()) + 28.0;

    // The next days.
    let days: Vec<_> = forecast.days.iter().take(5).collect();
    if !days.is_empty() {
        let gap = 12.0;
        let count = days.len() as f32;
        let card_w = ((area.width() - gap * (count - 1.0)) / count).max(70.0);
        let card_h = 118.0_f32.min((area.bottom() - y - 40.0).max(80.0));
        for (index, day) in days.iter().enumerate() {
            let card = Rect::from_min_size(Pos2::new(area.left() + index as f32 * (card_w + gap), y), Vec2::new(card_w, card_h));
            if card.right() > area.right() + 1.0 {
                break;
            }
            painter.rect_filled(card, theme.radii().component("card"), theme.colors.surface(1));
            painter.rect_stroke(card, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
            let name = if index == 0 { "Today".to_string() } else { weather::weekday_of(&day.date) };
            painter.text(Pos2::new(card.left() + 12.0, card.top() + 12.0), Align2::LEFT_TOP, name, ty.medium(ty.meta), theme.colors.text_secondary());
            paragraph(ui, Pos2::new(card.left() + 12.0, card.top() + 34.0), card_w - 24.0, weather::describe(day.code), ty.regular(ty.caption), theme.colors.text_tertiary());
            painter.text(
                Pos2::new(card.left() + 12.0, card.bottom() - 12.0),
                Align2::LEFT_BOTTOM,
                format!("{} / {}", weather.show_temp(day.max), weather.show_temp(day.min)),
                ty.medium(ty.body),
                theme.colors.text_primary(),
            );
        }
        y += card_h + 18.0;
    }

    let note = match &weather.status {
        Status::Loading => "Refreshing…".to_string(),
        Status::Notice(why) => format!("{why} The forecast above is from the last successful update."),
        _ => format!("Updated {} (local time at {}). Data by Open-Meteo.com.", weather::clock_of(&forecast.time), place.name),
    };
    let color = if matches!(weather.status, Status::Notice(_)) { theme.colors.warning() } else { theme.colors.text_tertiary() };
    paragraph(ui, Pos2::new(area.left(), y.min(area.bottom() - 20.0)), area.width(), &note, ty.regular(ty.caption), color);
}
