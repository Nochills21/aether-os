//! Settings. Every control here changes the running system and is saved;
//! nothing is decorative. A control whose backend is missing says so instead
//! of pretending.
//!
//! Layout is flow-based: each page is a scrolling column of groups, and each
//! row puts its label (which wraps) beside its control, or above it when the
//! window is narrow. Nothing is placed at a fixed coordinate, so text size,
//! interface scale and window size cannot make labels overlap.

use crate::app::{Cmd, WindowId};
use crate::compositor::{Kind, Output};
use crate::desktop_settings::{DesktopCmd, ACCENTS};
use crate::fonts::Type;
use crate::prefs::{Accel, DockPosition, DockSize, DockStyle, Pointer, Prefs, Wallpaper};
use crate::tokens::{Mode, Theme};
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align, Align2, Color32, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

#[derive(Default)]
pub struct SettingsState {
    pub section: usize,
    pub ai_read_allowed: bool,
    pub search: String,
    pub bar_y: f32,
    pub bar_init: bool,
    /// Pictures offered as wallpaper, read when Appearance first opens.
    pub pictures: Option<Vec<std::path::PathBuf>>,
    /// Pointer settings being dragged; sent once the drag ends so libinput
    /// is not reloaded every frame.
    pub pointer_draft: Option<Pointer>,
    pub text_draft: Option<f32>,
    pub volume_draft: Option<f32>,
}

/// Everything a Settings page reads, borrowed from the shell for one frame.
pub struct View<'a> {
    pub theme: &'a Theme,
    pub ty: &'a Type,
    pub prefs: &'a Prefs,
    pub text_scale: f32,
    pub effective_scale: f32,
    pub auto_scale: f32,
    pub output_scaled: bool,
    pub outputs: &'a Result<Vec<Output>, String>,
    pub compositor: Kind,
    pub glass: crate::materials::GlassMode,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub night_light: bool,
    pub dock_position: DockPosition,
    pub dock_style: DockStyle,
    pub dock_size: DockSize,
    pub wallpaper: Wallpaper,
    pub wallpaper_thumbs: [Option<egui::TextureId>; 3],
    pub show_shortcuts: bool,
    pub clock_widget: bool,
    pub system_widget: bool,
    pub calendar_widget: bool,
    pub a11y: &'a crate::a11y::Settings,
    pub integration: &'a crate::integration::Integration,
    pub power_profile: crate::power::Profile,
    pub battery: Option<f32>,
    pub volume: Option<(f32, bool)>,
    pub note: Option<&'a (String, bool)>,
    pub apps: usize,
    pub about: &'a [(String, String)],
}

pub const SECTIONS: [(&str, Icon); 12] = [
    ("Appearance", Icon::Sun),
    ("Display", Icon::Monitor),
    ("Desktop and dock", Icon::Window),
    ("Mouse and touchpad", Icon::Pointer),
    ("Keyboard", Icon::Keyboard),
    ("Network", Icon::Wifi),
    ("Sound", Icon::Volume),
    ("Power", Icon::Battery),
    ("Accessibility", Icon::Accessibility),
    ("Apps", Icon::Grid),
    ("Privacy and security", Icon::Lock),
    ("About", Icon::Info),
];

/// Searchable rows: (words, section).
const INDEX: &[(&str, usize)] = &[
    ("theme light dark mode", 0),
    ("accent colour color", 0),
    ("wallpaper background picture photo", 0),
    ("transparency glass blur", 0),
    ("contrast", 0),
    ("scale zoom size hidpi dpi", 1),
    ("text size font", 1),
    ("resolution refresh rate rotation orientation monitor screen", 1),
    ("night light", 1),
    ("dock position size taskbar", 2),
    ("desktop icons shortcuts widgets clock calendar", 2),
    ("panel seconds battery percentage", 2),
    ("mouse pointer speed acceleration cursor", 3),
    ("touchpad tap click scroll natural typing", 3),
    ("keyboard shortcuts keys", 4),
    ("wi-fi wifi ethernet network internet bluetooth", 5),
    ("sound audio volume mute speaker microphone", 6),
    ("power battery profile saver performance", 7),
    ("accessibility focus motion animation contrast larger", 8),
    ("apps applications installed store", 9),
    ("privacy security firewall permissions", 10),
    ("about system version kernel memory processor", 11),
];

const NARROW: f32 = 560.0;

/// True when the search words of page `section` contain `needle`.
pub fn index_matches(section: usize, needle: &str) -> bool {
    INDEX.iter().any(|(words, s)| *s == section && words.contains(needle))
}

pub fn draw(state: &mut SettingsState, v: &View, ui: &mut Ui, body: Rect, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let theme = v.theme;
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let compact = body.width() < 720.0;
    let sidebar_w = if compact { 64.0 } else { (body.width() * 0.26).clamp(208.0, 260.0) };
    let sidebar = Rect::from_min_size(body.min, Vec2::new(sidebar_w, body.height()));
    crate::materials::glass_tokens(&painter, theme, sidebar, 0.0, "glass-clear", true);
    painter.line_segment([sidebar.right_top(), sidebar.right_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));

    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(sidebar.shrink2(Vec2::new(10.0, 12.0))).layout(Layout::top_down(Align::Min)));
    sidebar_ui(state, v, &mut side, compact, focus, cmds);

    let content = Rect::from_min_max(Pos2::new(sidebar.right(), body.top()), body.max);
    let mut page = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(Layout::top_down(Align::Min)));
    page.set_clip_rect(content);
    egui::ScrollArea::vertical()
        .id_salt(("settings-scroll", state.section, state.search.is_empty()))
        .auto_shrink([false, false])
        .show(&mut page, |ui| {
            let margin = if content.width() < NARROW { 16.0 } else { 32.0 };
            let column = (content.width() - margin * 2.0).min(760.0);
            ui.add_space(24.0);
            ui.horizontal(|ui| {
                ui.add_space(margin.max((content.width() - column) / 2.0) - 8.0);
                ui.vertical(|ui| {
                    ui.set_width(column);
                    ui.set_max_width(column);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 12.0);
                    if !state.search.trim().is_empty() {
                        search_results(state, v, ui, focus);
                    } else {
                        page_ui(state, v, ui, focus, cmds);
                    }
                    ui.add_space(32.0);
                });
            });
        });
}

fn sidebar_ui(state: &mut SettingsState, v: &View, ui: &mut Ui, compact: bool, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let theme = v.theme;
    let ty = v.ty;
    if !compact {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, theme.radii().component("input"), theme.colors.surface(0));
        painter.rect_stroke(rect, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_subtle()));
        widgets::icon(painter, Rect::from_center_size(Pos2::new(rect.left() + 16.0, rect.center().y), Vec2::splat(13.0)), Icon::Search, theme.colors.text_tertiary());
        let field = Rect::from_min_max(Pos2::new(rect.left() + 30.0, rect.top() + 2.0), Pos2::new(rect.right() - 8.0, rect.bottom() - 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field).layout(Layout::left_to_right(Align::Center)));
        let resp = child.add(
            egui::TextEdit::singleline(&mut state.search)
                .hint_text(RichText::new("Search settings").color(theme.colors.text_tertiary()))
                .font(ty.regular(ty.body))
                .text_color(theme.colors.text_primary())
                .frame(false)
                .desired_width(field.width()),
        );
        if resp.has_focus() {
            widgets::focus_ring(ui.painter(), theme, rect);
        }
        ui.add_space(12.0);
    }
    egui::ScrollArea::vertical().id_salt("settings-sidebar").auto_shrink([false, false]).show(ui, |ui| {
    for (index, (label, icon)) in SECTIONS.iter().enumerate() {
        let height = 38.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
        let focused = focus.register(response.id, rect);
        focus.describe(&response, rect, crate::a11y_tree::Role::Button, label, None, Some("open"), crate::a11y_tree::States::default());
        let active = state.section == index && state.search.trim().is_empty();
        let painter = ui.painter();
        if active {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(3));
            painter.rect_filled(Rect::from_min_size(Pos2::new(rect.left(), rect.center().y - 10.0), Vec2::new(3.0, 20.0)), 2.0, theme.colors.accent());
        } else if response.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        let icon_center = if compact { rect.center() } else { Pos2::new(rect.left() + 20.0, rect.center().y) };
        widgets::icon(painter, Rect::from_center_size(icon_center, Vec2::splat(16.0)), *icon, if active { theme.colors.accent() } else { theme.colors.text_secondary() });
        if !compact {
            let font = ty.regular(ty.body);
            let text = widgets::ellipsis(painter, label, font.clone(), rect.width() - 48.0);
            painter.text(Pos2::new(rect.left() + 40.0, rect.center().y), Align2::LEFT_CENTER, text, font, if active { theme.colors.text_primary() } else { theme.colors.text_secondary() });
        } else if response.hovered() {
            let _ = response.clone().on_hover_text(*label);
        }
        if focused {
            widgets::focus_ring(painter, theme, rect);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            cmds.push(Cmd::SettingsSection(index));
            state.search.clear();
        }
        ui.add_space(2.0);
    }
    });
}

fn search_results(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus) {
    let needle = state.search.trim().to_lowercase();
    title(v, ui, "Search", Some(&format!("Settings matching \"{}\"", state.search.trim())));
    let mut hits: Vec<usize> = Vec::new();
    for (index, (label, _)) in SECTIONS.iter().enumerate() {
        if label.to_lowercase().contains(&needle) || INDEX.iter().any(|(words, s)| *s == index && words.contains(&needle)) {
            hits.push(index);
        }
    }
    if hits.is_empty() {
        body_text(v, ui, "No setting matches. Try a word such as \"wallpaper\", \"mouse\" or \"scale\".", true);
        return;
    }
    group(v, ui, None, |ui| {
        for index in hits {
            let (label, icon) = SECTIONS[index];
            let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
            let focused = focus.register(response.id, rect);
            let painter = ui.painter();
            if response.hovered() {
                painter.rect_filled(rect, v.theme.radii().component("control"), v.theme.colors.surface(2));
            }
            widgets::icon(painter, Rect::from_center_size(Pos2::new(rect.left() + 20.0, rect.center().y), Vec2::splat(16.0)), icon, v.theme.colors.accent());
            painter.text(Pos2::new(rect.left() + 44.0, rect.center().y), Align2::LEFT_CENTER, label, v.ty.medium(v.ty.body), v.theme.colors.text_primary());
            if focused {
                widgets::focus_ring(painter, v.theme, rect);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                state.section = index;
                state.search.clear();
            }
        }
    });
}

fn page_ui(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    match state.section {
        0 => appearance(state, v, ui, focus, cmds),
        1 => display(state, v, ui, focus, cmds),
        2 => desktop(v, ui, focus, cmds),
        3 => pointer(state, v, ui, focus, cmds),
        4 => keyboard(v, ui, focus, cmds),
        5 => network(v, ui, focus, cmds),
        6 => sound(state, v, ui, focus, cmds),
        7 => power(v, ui, focus, cmds),
        8 => accessibility(state, v, ui, focus, cmds),
        9 => apps(v, ui, focus, cmds),
        10 => privacy(state, v, ui, focus, cmds),
        _ => about(v, ui),
    }
}

// ---------------------------------------------------------------- layout --

fn title(v: &View, ui: &mut Ui, text: &str, sub: Option<&str>) {
    ui.label(RichText::new(text).font(v.ty.semibold(v.ty.heading * 1.25)).color(v.theme.colors.text_primary()));
    if let Some(sub) = sub {
        ui.add(egui::Label::new(RichText::new(sub).font(v.ty.regular(v.ty.body)).color(v.theme.colors.text_secondary())).wrap());
    }
    ui.add_space(4.0);
}

fn body_text(v: &View, ui: &mut Ui, text: &str, muted: bool) {
    let color = if muted { v.theme.colors.text_tertiary() } else { v.theme.colors.text_secondary() };
    ui.add(egui::Label::new(RichText::new(text).font(v.ty.regular(v.ty.meta)).color(color)).wrap());
}

/// A card that holds related rows, with an optional heading above it.
fn group(v: &View, ui: &mut Ui, heading: Option<&str>, add: impl FnOnce(&mut Ui)) {
    if let Some(heading) = heading {
        ui.add_space(4.0);
        ui.label(RichText::new(heading).font(v.ty.medium(v.ty.meta)).color(v.theme.colors.text_tertiary()));
    }
    egui::Frame::none()
        .fill(v.theme.colors.surface(1))
        .stroke(Stroke::new(1.0, v.theme.colors.border_subtle()))
        .rounding(v.theme.radii().component("card"))
        .inner_margin(egui::Margin::symmetric(16.0, 6.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// One setting: label and optional description on the left (wrapping), the
/// control on the right. Below `NARROW` the control moves under the label.
fn row(v: &View, ui: &mut Ui, label: &str, desc: Option<&str>, control_w: f32, control: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let stacked = width < control_w + 200.0 || width < NARROW - 80.0;
    let text = |ui: &mut Ui| {
        ui.label(RichText::new(label).font(v.ty.medium(v.ty.body)).color(v.theme.colors.text_primary()));
        if let Some(desc) = desc {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(desc).font(v.ty.regular(v.ty.meta)).color(v.theme.colors.text_secondary())).wrap());
        }
    };
    ui.add_space(12.0);
    if stacked {
        ui.vertical(|ui| {
            ui.set_width(width);
            text(ui);
            ui.add_space(8.0);
            control(ui);
        });
    } else {
        ui.horizontal(|ui| {
            ui.set_width(width);
            let text_w = width - control_w - 24.0;
            ui.allocate_ui_with_layout(Vec2::new(text_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(text_w);
                text(ui);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.set_min_width(control_w);
                control(ui);
            });
        });
    }
    ui.add_space(12.0);
}

fn separator(v: &View, ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([rect.left_center(), rect.right_center()], Stroke::new(1.0, v.theme.colors.border_subtle()));
}

fn note_line(v: &View, ui: &mut Ui) {
    if let Some((text, ok)) = v.note {
        let color = if *ok { v.theme.colors.success() } else { v.theme.colors.warning() };
        egui::Frame::none()
            .fill(color.gamma_multiply(0.12))
            .rounding(v.theme.radii().component("control"))
            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(text).font(v.ty.regular(v.ty.meta)).color(v.theme.colors.text_primary())).wrap());
            });
    }
}

// --------------------------------------------------------------- controls --

fn switch(v: &View, ui: &mut Ui, focus: &mut Focus, on: bool, id: &str) -> bool {
    let resp = widgets::switch(ui, v.theme, focus, on, id);
    widgets::activated(ui.ctx(), &resp, focus.ring == Some(resp.rect))
}

/// Segmented choice laid out in the flow. Returns the picked index.
fn choice(v: &View, ui: &mut Ui, focus: &mut Focus, id: &str, options: &[&str], selected: usize, width: f32) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    segmented_with_id(ui, v.theme, v.ty, focus, rect, options, selected, id)
}

fn choice_width(v: &View, ui: &Ui, options: &[&str]) -> f32 {
    let font = v.ty.medium(v.ty.meta);
    let widest = options.iter().map(|o| ui.painter().layout_no_wrap(o.to_string(), font.clone(), Color32::WHITE).size().x).fold(0.0, f32::max);
    ((widest + 28.0) * options.len() as f32).max(120.0)
}

fn button(v: &View, ui: &mut Ui, focus: &mut Focus, label: &str, primary: bool) -> bool {
    let kind = if primary { widgets::ButtonKind::Primary } else { widgets::ButtonKind::Secondary };
    let resp = widgets::button(ui, v.theme, v.ty, focus, label, kind);
    widgets::activated(ui.ctx(), &resp, focus.ring == Some(resp.rect))
}

/// A slider in the flow. Returns the new value while it is dragged, and
/// whether the drag ended this frame.
fn value_slider(v: &View, ui: &mut Ui, focus: &mut Focus, id: &str, value: f32, range: (f32, f32), width: f32, label: String) -> (Option<f32>, bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 34.0), Sense::hover());
    let label_w = 56.0;
    let track = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.center().y - 2.0), Vec2::new(rect.width() - label_w - 16.0, 4.0));
    let fraction = ((value - range.0) / (range.1 - range.0)).clamp(0.0, 1.0);
    let changed = slider(ui, v.theme, focus, id, track, fraction).map(|f| range.0 + f * (range.1 - range.0));
    ui.painter().text(Pos2::new(rect.right(), rect.center().y), Align2::RIGHT_CENTER, label, v.ty.mono(v.ty.meta), v.theme.colors.text_secondary());
    // A drag commits when the button comes up; a key press or a click
    // commits at once.
    let released = ui.input(|i| i.pointer.any_released()) || (changed.is_some() && !ui.input(|i| i.pointer.any_down()));
    (changed, released)
}

// ------------------------------------------------------------------ pages --

fn appearance(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Appearance", Some("Colours, wallpaper and materials. Changes apply at once and are saved."));
    group(v, ui, Some("Style"), |ui| {
        let options = ["Light", "Dark"];
        let w = choice_width(v, ui, &options);
        row(v, ui, "Theme", None, w, |ui| {
            let selected = if v.theme.mode == Mode::Dark { 1 } else { 0 };
            if let Some(pick) = choice(v, ui, focus, "theme", &options, selected, w) {
                cmds.push(Cmd::SetMode(if pick == 0 { Mode::Light } else { Mode::Dark }));
            }
        });
        separator(v, ui);
        row(v, ui, "Accent colour", Some("Used for selection, focus and primary buttons."), 8.0 * 34.0, |ui| {
            let current = v.prefs.accent.clone().unwrap_or_else(|| ACCENTS[0].1.to_string());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (name, hex) in ACCENTS.iter().rev() {
                    let fill = crate::tokens::parse_hex(hex).unwrap_or(v.theme.colors.border_strong());
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let focused = focus.register(resp.id, rect);
                    let painter = ui.painter();
                    painter.circle_filled(rect.center(), 11.0, fill);
                    if current.eq_ignore_ascii_case(hex) {
                        painter.circle_stroke(rect.center(), 13.5, Stroke::new(2.0, v.theme.colors.text_primary()));
                    } else if resp.hovered() {
                        painter.circle_stroke(rect.center(), 13.5, Stroke::new(1.0, v.theme.colors.border_strong()));
                    }
                    if focused {
                        widgets::focus_ring(painter, v.theme, rect);
                    }
                    let resp = resp.on_hover_text(*name);
                    if widgets::activated(ui.ctx(), &resp, focused) {
                        cmds.push(Cmd::Desktop(DesktopCmd::Accent(if *hex == ACCENTS[0].1 { None } else { Some(hex.to_string()) })));
                    }
                }
            });
        });
    });

    group(v, ui, Some("Wallpaper"), |ui| {
        ui.add_space(12.0);
        let tile = Vec2::new(((ui.available_width() - 24.0) / 3.0).min(200.0), 0.0);
        let tile = Vec2::new(tile.x, tile.x * 10.0 / 16.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
            for (index, wp) in Wallpaper::ALL.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(tile + Vec2::new(0.0, 24.0), Sense::click());
                let focused = focus.register(resp.id, rect);
                let pic = Rect::from_min_size(rect.min, tile);
                let painter = ui.painter();
                match v.wallpaper_thumbs[index] {
                    Some(tex) => {
                        painter.image(tex, pic, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    }
                    None => {
                        painter.rect_filled(pic, 8.0, v.theme.colors.surface(3));
                    }
                }
                let chosen = v.prefs.custom_wallpaper.is_none() && v.wallpaper == *wp;
                painter.rect_stroke(pic, 8.0, if chosen { Stroke::new(2.5, v.theme.colors.accent()) } else { Stroke::new(1.0, v.theme.colors.border_subtle()) });
                painter.text(Pos2::new(pic.left(), pic.bottom() + 6.0), Align2::LEFT_TOP, wp.label(), v.ty.regular(v.ty.meta), if chosen { v.theme.colors.text_primary() } else { v.theme.colors.text_secondary() });
                if focused {
                    widgets::focus_ring(painter, v.theme, pic);
                }
                if widgets::activated(ui.ctx(), &resp, focused) {
                    cmds.push(Cmd::SetWallpaper(*wp));
                    cmds.push(Cmd::Desktop(DesktopCmd::CustomWallpaper(None)));
                }
            }
        });
        ui.add_space(12.0);
        separator(v, ui);
        if state.pictures.is_none() {
            state.pictures = Some(crate::desktop_settings::find_pictures());
        }
        let has_pictures = state.pictures.as_ref().is_some_and(|p| !p.is_empty());
        let mut look_again = false;
        row(v, ui, "Your pictures", Some(if has_pictures { "Pictures from your Pictures and Downloads folders." } else { "Put PNG or JPEG pictures in your Pictures folder and they appear here." }), 110.0, |ui| {
            if button(v, ui, focus, "Look again", false) {
                look_again = true;
            }
        });
        if look_again {
            state.pictures = None;
        }
        if let Some(pictures) = state.pictures.as_deref().filter(|p| !p.is_empty()) {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                for path in pictures.iter().take(24) {
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let chosen = v.prefs.custom_wallpaper.as_deref() == Some(path.as_path());
                    let font = v.ty.regular(v.ty.meta);
                    let text = widgets::ellipsis(ui.painter(), &name, font.clone(), 180.0);
                    let galley_w = ui.painter().layout_no_wrap(text.clone(), font.clone(), Color32::WHITE).size().x;
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(galley_w + 24.0, 32.0), Sense::click());
                    let focused = focus.register(resp.id, rect);
                    let painter = ui.painter();
                    painter.rect_filled(rect, v.theme.radii().component("control"), if chosen { v.theme.colors.accent_muted() } else if resp.hovered() { v.theme.colors.surface(3) } else { v.theme.colors.surface(2) });
                    painter.rect_stroke(rect, v.theme.radii().component("control"), Stroke::new(1.0, if chosen { v.theme.colors.accent() } else { v.theme.colors.border_subtle() }));
                    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, v.theme.colors.text_primary());
                    if focused {
                        widgets::focus_ring(painter, v.theme, rect);
                    }
                    if widgets::activated(ui.ctx(), &resp, focused) {
                        cmds.push(Cmd::Desktop(DesktopCmd::CustomWallpaper(Some(path.clone()))));
                    }
                }
            });
            ui.add_space(12.0);
        }
    });

    group(v, ui, Some("Materials"), |ui| {
        let labels: Vec<&str> = crate::materials::GlassMode::ALL.iter().map(|m| m.label()).collect();
        let w = choice_width(v, ui, &labels).min(ui.available_width());
        let selected = crate::materials::GlassMode::ALL.iter().position(|m| *m == v.glass).unwrap_or(0);
        row(v, ui, "Glass quality", Some("Lower settings draw faster on older graphics."), w, |ui| {
            if let Some(pick) = choice(v, ui, focus, "glass", &labels, selected, w) {
                cmds.push(Cmd::SetGlassMode(crate::materials::GlassMode::ALL[pick]));
            }
        });
        separator(v, ui);
        row(v, ui, "Transparency", Some("Panels show the wallpaper through them."), 40.0, |ui| {
            if switch(v, ui, focus, !v.reduce_transparency, "transparency") {
                cmds.push(Cmd::ToggleTransparency);
            }
        });
        separator(v, ui);
        row(v, ui, "High contrast", Some("Stronger borders and text."), 40.0, |ui| {
            if switch(v, ui, focus, v.high_contrast, "contrast") {
                cmds.push(Cmd::ToggleContrast);
            }
        });
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if button(v, ui, focus, "Reset appearance", false) {
            cmds.push(Cmd::AskReset);
        }
    });
}

fn display(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Display", Some("Scale, text size and the connected displays."));
    note_line(v, ui);
    group(v, ui, Some("Size"), |ui| {
        let labels = ["Auto", "100%", "125%", "150%", "175%", "200%"];
        let w = choice_width(v, ui, &labels).min(ui.available_width());
        let selected = match v.prefs.scale {
            None => 0,
            Some(s) => crate::prefs::SCALE_STEPS.iter().position(|x| (*x - s).abs() < 0.01).map(|i| i + 1).unwrap_or(0),
        };
        let desc = format!(
            "Makes everything larger or smaller, including the pointer and other apps.{} Now {:.0}%.",
            if v.prefs.scale.is_none() { format!(" Automatic picks {:.0}% for this display.", v.auto_scale * 100.0) } else { String::new() },
            v.effective_scale * 100.0
        );
        row(v, ui, "Interface scale", Some(&desc), w, |ui| {
            if let Some(pick) = choice(v, ui, focus, "scale", &labels, selected, w) {
                let value = if pick == 0 { None } else { Some(crate::prefs::SCALE_STEPS[pick - 1]) };
                cmds.push(Cmd::Desktop(DesktopCmd::Scale(value)));
            }
        });
        separator(v, ui);
        let current = state.text_draft.unwrap_or(v.text_scale);
        row(v, ui, "Text size", Some("Only text grows; layouts make room for it."), 260.0, |ui| {
            let (changed, released) = value_slider(v, ui, focus, "text-size", current, (0.85, 1.6), 260.0, format!("{:.0}%", current * 100.0));
            if let Some(value) = changed {
                state.text_draft = Some((value * 20.0).round() / 20.0);
            }
            if released {
                if let Some(value) = state.text_draft.take() {
                    cmds.push(Cmd::Desktop(DesktopCmd::TextScale(value)));
                }
            }
        });
        separator(v, ui);
        row(v, ui, "Night light", Some("Warms the screen colour to ease the eyes in the evening."), 40.0, |ui| {
            if switch(v, ui, focus, v.night_light, "night-light") {
                cmds.push(Cmd::ToggleNightLight);
            }
        });
    });

    match v.outputs {
        Ok(outputs) if !outputs.is_empty() => {
            for output in outputs {
                output_group(v, ui, focus, cmds, output);
            }
        }
        Ok(_) => group(v, ui, Some("Displays"), |ui| {
            ui.add_space(12.0);
            body_text(v, ui, "No display is connected.", true);
            ui.add_space(12.0);
        }),
        Err(why) => group(v, ui, Some("Displays"), |ui| {
            ui.add_space(12.0);
            let text = if why.is_empty() { "Display details appear here on AetherOS." } else { why.as_str() };
            body_text(v, ui, text, true);
            ui.add_space(12.0);
        }),
    }
    ui.horizontal(|ui| {
        if button(v, ui, focus, "Detect displays", false) {
            cmds.push(Cmd::Desktop(DesktopCmd::RefreshOutputs));
        }
    });
}

fn output_group(v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>, output: &Output) {
    let heading = if output.description.is_empty() || output.description == output.name { output.name.clone() } else { format!("{}  ({})", output.description, output.name) };
    group(v, ui, Some(&heading), |ui| {
        let current = output.current_mode().cloned();
        let res_text = current.as_ref().map(|m| format!("{} x {}", m.width, m.height)).unwrap_or_else(|| "Unknown".into());
        let size = if output.mm.0 > 0 { format!("{:.1}-inch panel", ((output.mm.0 * output.mm.0 + output.mm.1 * output.mm.1) as f32).sqrt() / 25.4) } else { "Size not reported".into() };
        row(v, ui, "Resolution", Some(&size), 200.0, |ui| {
            egui::ComboBox::from_id_salt(("res", &output.name))
                .selected_text(RichText::new(&res_text).font(v.ty.regular(v.ty.body)))
                .width(190.0)
                .show_ui(ui, |ui| {
                    for (w, h) in output.resolutions() {
                        let chosen = current.as_ref().is_some_and(|m| m.width == w && m.height == h);
                        if ui.selectable_label(chosen, RichText::new(format!("{w} x {h}")).font(v.ty.regular(v.ty.body))).clicked() && !chosen {
                            cmds.push(Cmd::Desktop(DesktopCmd::OutputMode { output: output.name.clone(), width: w, height: h, refresh: None }));
                        }
                    }
                });
        });
        if let Some(mode) = &current {
            let rates = output.refresh_rates(mode.width, mode.height);
            if rates.len() > 1 {
                separator(v, ui);
                row(v, ui, "Refresh rate", None, 200.0, |ui| {
                    egui::ComboBox::from_id_salt(("hz", &output.name))
                        .selected_text(RichText::new(format!("{:.0} Hz", mode.refresh)).font(v.ty.regular(v.ty.body)))
                        .width(190.0)
                        .show_ui(ui, |ui| {
                            for rate in rates {
                                let chosen = (rate - mode.refresh).abs() < 0.5;
                                if ui.selectable_label(chosen, RichText::new(format!("{rate:.0} Hz")).font(v.ty.regular(v.ty.body))).clicked() && !chosen {
                                    cmds.push(Cmd::Desktop(DesktopCmd::OutputMode { output: output.name.clone(), width: mode.width, height: mode.height, refresh: Some(rate) }));
                                }
                            }
                        });
                });
            }
        }
        separator(v, ui);
        let rotations = ["normal", "90", "180", "270"];
        let labels = ["Normal", "90°", "180°", "270°"];
        let selected = rotations.iter().position(|r| *r == output.transform).unwrap_or(0);
        let w = choice_width(v, ui, &labels);
        row(v, ui, "Rotation", None, w, |ui| {
            if let Some(pick) = choice(v, ui, focus, &format!("rot-{}", output.name), &labels, selected, w) {
                cmds.push(Cmd::Desktop(DesktopCmd::OutputTransform { output: output.name.clone(), transform: rotations[pick].to_string() }));
            }
        });
    });
}

fn desktop(v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Desktop and dock", Some("What sits on the desktop, and where the dock lives."));
    group(v, ui, Some("Dock"), |ui| {
        let labels: Vec<&str> = DockPosition::ALL.iter().map(|p| p.label()).collect();
        let w = choice_width(v, ui, &labels);
        let selected = DockPosition::ALL.iter().position(|p| *p == v.dock_position).unwrap_or(0);
        row(v, ui, "Position", None, w, |ui| {
            if let Some(pick) = choice(v, ui, focus, "dock-pos", &labels, selected, w) {
                cmds.push(Cmd::SetDockPosition(DockPosition::ALL[pick]));
            }
        });
        separator(v, ui);
        let labels = ["Floating", "Taskbar"];
        let w = choice_width(v, ui, &labels);
        row(v, ui, "Style", Some("A floating dock, or a bar along the whole edge."), w, |ui| {
            if let Some(pick) = choice(v, ui, focus, "dock-style", &labels, if v.dock_style == DockStyle::Floating { 0 } else { 1 }, w) {
                cmds.push(Cmd::SetDockStyle(if pick == 0 { DockStyle::Floating } else { DockStyle::Taskbar }));
            }
        });
        separator(v, ui);
        let labels = ["Compact", "Large"];
        let w = choice_width(v, ui, &labels);
        row(v, ui, "Size", None, w, |ui| {
            if let Some(pick) = choice(v, ui, focus, "dock-size", &labels, if v.dock_size == DockSize::Compact { 0 } else { 1 }, w) {
                cmds.push(Cmd::SetDockSize(if pick == 0 { DockSize::Compact } else { DockSize::Expanded }));
            }
        });
    });
    group(v, ui, Some("Desktop"), |ui| {
        row(v, ui, "Folder shortcuts", Some("Home, Documents, Downloads and Pictures on the desktop."), 40.0, |ui| {
            if switch(v, ui, focus, v.show_shortcuts, "desk-icons") {
                cmds.push(Cmd::Desktop(DesktopCmd::DesktopIcons(!v.show_shortcuts)));
            }
        });
        separator(v, ui);
        row(v, ui, "Clock widget", None, 40.0, |ui| {
            if switch(v, ui, focus, v.clock_widget, "w-clock") {
                cmds.push(Cmd::Desktop(DesktopCmd::ClockWidget(!v.clock_widget)));
            }
        });
        separator(v, ui);
        row(v, ui, "Calendar widget", None, 40.0, |ui| {
            if switch(v, ui, focus, v.calendar_widget, "w-cal") {
                cmds.push(Cmd::Desktop(DesktopCmd::CalendarWidget(!v.calendar_widget)));
            }
        });
        separator(v, ui);
        row(v, ui, "System widget", Some("Processor, memory and disk use."), 40.0, |ui| {
            if switch(v, ui, focus, v.system_widget, "w-sys") {
                cmds.push(Cmd::Desktop(DesktopCmd::SystemWidget(!v.system_widget)));
            }
        });
        separator(v, ui);
        row(v, ui, "Arrange widgets", Some("Drag widgets to move them; select one to remove it."), 120.0, |ui| {
            if button(v, ui, focus, "Arrange", false) {
                cmds.push(Cmd::Desktop(DesktopCmd::ArrangeWidgets));
            }
        });
    });
    group(v, ui, Some("Top panel"), |ui| {
        row(v, ui, "Show seconds", None, 40.0, |ui| {
            if switch(v, ui, focus, v.prefs.panel_seconds, "panel-sec") {
                cmds.push(Cmd::Desktop(DesktopCmd::PanelSeconds(!v.prefs.panel_seconds)));
            }
        });
        separator(v, ui);
        row(v, ui, "Battery percentage", None, 40.0, |ui| {
            if switch(v, ui, focus, v.prefs.panel_battery_percent, "panel-bat") {
                cmds.push(Cmd::Desktop(DesktopCmd::PanelBatteryPercent(!v.prefs.panel_battery_percent)));
            }
        });
    });
}

fn pointer(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Mouse and touchpad", Some("Applied by the compositor through libinput as soon as you change them."));
    if v.compositor != Kind::Labwc {
        let why = match v.compositor {
            Kind::Cage => "This session runs the fallback compositor, which cannot change pointer settings. They are saved and apply in a normal session.",
            _ => "Pointer settings belong to the host system here. They are saved for AetherOS.",
        };
        group(v, ui, None, |ui| {
            ui.add_space(12.0);
            body_text(v, ui, why, false);
            ui.add_space(12.0);
        });
    }
    note_line(v, ui);
    let mut p = state.pointer_draft.clone().unwrap_or_else(|| v.prefs.pointer.clone());
    let mut commit = false;
    let mut dragging = false;
    group(v, ui, Some("Pointer"), |ui| {
        row(v, ui, "Pointer speed", Some("How far the pointer moves for the same hand movement."), 260.0, |ui| {
            let label = format!("{:+.0}", p.speed * 10.0);
            let (changed, released) = value_slider(v, ui, focus, "ptr-speed", p.speed, (-1.0, 1.0), 260.0, label);
            if let Some(value) = changed {
                p.speed = (value * 20.0).round() / 20.0;
                dragging = true;
            }
            commit |= released && (state.pointer_draft.is_some() || changed.is_some());
        });
        separator(v, ui);
        let labels = ["Adaptive", "Flat"];
        let w = choice_width(v, ui, &labels);
        row(v, ui, "Acceleration", Some("Adaptive moves further when you move faster. Flat is the same at any speed."), w, |ui| {
            if let Some(pick) = choice(v, ui, focus, "accel", &labels, if p.accel == Accel::Adaptive { 0 } else { 1 }, w) {
                p.accel = if pick == 0 { Accel::Adaptive } else { Accel::Flat };
                commit = true;
            }
        });
        separator(v, ui);
        let labels = ["24", "32", "48", "64"];
        let w = choice_width(v, ui, &labels);
        let selected = [24, 32, 48, 64].iter().position(|s| *s == p.cursor_size).unwrap_or(0);
        row(v, ui, "Pointer size", None, w, |ui| {
            if let Some(pick) = choice(v, ui, focus, "cursor", &labels, selected, w) {
                p.cursor_size = [24, 32, 48, 64][pick];
                commit = true;
            }
        });
        separator(v, ui);
        row(v, ui, "Left-handed buttons", None, 40.0, |ui| {
            if switch(v, ui, focus, p.left_handed, "left-handed") {
                p.left_handed = !p.left_handed;
                commit = true;
            }
        });
    });
    group(v, ui, Some("Scrolling"), |ui| {
        row(v, ui, "Natural scrolling", Some("Content follows your fingers, as on a phone."), 40.0, |ui| {
            if switch(v, ui, focus, p.natural_scroll, "natural") {
                p.natural_scroll = !p.natural_scroll;
                commit = true;
            }
        });
        separator(v, ui);
        row(v, ui, "Scroll speed", None, 260.0, |ui| {
            let (changed, released) = value_slider(v, ui, focus, "scroll", p.scroll_factor, (0.25, 4.0), 260.0, format!("{:.2}x", p.scroll_factor));
            if let Some(value) = changed {
                p.scroll_factor = (value * 4.0).round() / 4.0;
                dragging = true;
            }
            commit |= released && (state.pointer_draft.is_some() || changed.is_some());
        });
    });
    group(v, ui, Some("Touchpad"), |ui| {
        row(v, ui, "Tap to click", None, 40.0, |ui| {
            if switch(v, ui, focus, p.tap_to_click, "tap") {
                p.tap_to_click = !p.tap_to_click;
                commit = true;
            }
        });
        separator(v, ui);
        row(v, ui, "Ignore touchpad while typing", None, 40.0, |ui| {
            if switch(v, ui, focus, p.disable_while_typing, "dwt") {
                p.disable_while_typing = !p.disable_while_typing;
                commit = true;
            }
        });
    });
    if commit {
        state.pointer_draft = None;
        cmds.push(Cmd::Desktop(DesktopCmd::Pointer(p)));
    } else if dragging || state.pointer_draft.is_some() {
        state.pointer_draft = Some(p);
    }
    ui.horizontal(|ui| {
        if button(v, ui, focus, "Restore defaults", false) {
            state.pointer_draft = None;
            cmds.push(Cmd::Desktop(DesktopCmd::Pointer(Pointer::default())));
        }
    });
}

fn keyboard(v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Keyboard", Some("Shortcuts for the desktop and for other apps' windows."));
    group(v, ui, Some("Desktop shortcuts"), |ui| {
        row(v, ui, "Shortcut editor", Some("Every Aether shortcut, with conflicts shown before they are saved."), 120.0, |ui| {
            if button(v, ui, focus, "Edit shortcuts", true) {
                cmds.push(Cmd::ShortcutsOpen(true));
            }
        });
    });
    group(v, ui, Some("Windows of other apps"), |ui| {
        for (keys, what) in [
            ("Alt + Tab", "Switch between app windows"),
            ("Alt + F4", "Close the window"),
            ("Super + Up", "Maximise or restore"),
            ("Super + Left / Right", "Snap to half of the screen"),
            ("Super + Down", "Minimise"),
            ("Super + D", "Show the desktop"),
            ("F11", "Full screen"),
        ] {
            row(v, ui, what, None, 180.0, |ui| {
                ui.label(RichText::new(keys).font(v.ty.mono(v.ty.meta)).color(v.theme.colors.text_secondary()));
            });
        }
    });
}

fn network(v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    use crate::integration::Action;
    title(v, ui, "Network", Some("Wi-Fi, Ethernet and Bluetooth through NetworkManager and BlueZ."));
    group(v, ui, None, |ui| {
        row(v, ui, "Network Center", Some("Find Wi-Fi networks, connect, forget saved networks and see addresses."), 160.0, |ui| {
            if button(v, ui, focus, "Open Network", true) {
                cmds.push(Cmd::Open(WindowId::Network));
            }
        });
    });
    group(v, ui, Some("Radios"), |ui| {
        for (label, on, off) in [("Wi-Fi", Action::WifiOn, Action::WifiOff), ("Bluetooth", Action::BluetoothOn, Action::BluetoothOff)] {
            let available = v.integration.available(on.tool());
            // An unavailable radio says which tool is missing instead of
            // offering buttons that would fail.
            let why = format!("Not available here: {}", v.integration.reason(on.tool()));
            let desc = if available { None } else { Some(why.as_str()) };
            row(v, ui, label, desc, 180.0, |ui| {
                ui.add_enabled_ui(available, |ui| {
                    if button(v, ui, focus, "Turn off", false) {
                        cmds.push(Cmd::IntegrationAction(off));
                    }
                    if button(v, ui, focus, "Turn on", false) {
                        cmds.push(Cmd::IntegrationAction(on));
                    }
                });
            });
        }
    });
}

fn sound(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Sound", Some("Output volume through PipeWire."));
    group(v, ui, None, |ui| match v.volume {
        Some((level, muted)) => {
            let shown = state.volume_draft.unwrap_or(level);
            row(v, ui, "Output volume", None, 260.0, |ui| {
                let (changed, released) = value_slider(v, ui, focus, "volume", shown, (0.0, 1.0), 260.0, format!("{:.0}%", shown * 100.0));
                if let Some(value) = changed {
                    state.volume_draft = Some((value * 50.0).round() / 50.0);
                }
                if released {
                    if let Some(value) = state.volume_draft.take() {
                        cmds.push(Cmd::Desktop(DesktopCmd::Volume(value)));
                    }
                }
            });
            separator(v, ui);
            row(v, ui, "Mute", None, 40.0, |ui| {
                if switch(v, ui, focus, muted, "mute") {
                    cmds.push(Cmd::Desktop(DesktopCmd::Mute(!muted)));
                }
            });
        }
        None => {
            ui.add_space(12.0);
            body_text(v, ui, "No audio service answered. Sound settings appear when PipeWire is running.", true);
            ui.add_space(12.0);
        }
    });
    group(v, ui, None, |ui| {
        row(v, ui, "Devices", Some("Choose speakers and microphones, and test them."), 160.0, |ui| {
            if button(v, ui, focus, "Open Audio", false) {
                cmds.push(Cmd::Open(WindowId::DisplayAudio));
            }
        });
    });
}

fn power(v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    use crate::integration::Action;
    title(v, ui, "Power", Some("Power mode and battery."));
    group(v, ui, None, |ui| {
        let battery = match v.battery {
            Some(p) => format!("Battery at {p:.0}%."),
            None => "No battery: this computer runs on mains power.".into(),
        };
        row(v, ui, "Battery", Some(&battery), 160.0, |ui| {
            if button(v, ui, focus, "Open Power", false) {
                cmds.push(Cmd::Open(WindowId::Power));
            }
        });
        separator(v, ui);
        let available = v.integration.available(Action::PowerBalanced.tool());
        let labels = ["Saver", "Balanced", "Performance"];
        let w = choice_width(v, ui, &labels);
        let selected = match v.power_profile {
            crate::power::Profile::Saver => 0,
            crate::power::Profile::Balanced => 1,
            _ => 2,
        };
        let desc = if available { "Saver stretches the battery; Performance lets the processor run faster and warmer." } else { "Power modes need power-profiles-daemon, which is not running." };
        row(v, ui, "Power mode", Some(desc), w, |ui| {
            ui.add_enabled_ui(available, |ui| {
                if let Some(pick) = choice(v, ui, focus, "power", &labels, selected, w) {
                    cmds.push(Cmd::IntegrationAction([Action::PowerSaver, Action::PowerBalanced, Action::PowerPerformance][pick]));
                }
            });
        });
    });
}

fn accessibility(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Accessibility", Some("Make the desktop easier to see, read and use."));
    group(v, ui, None, |ui| {
        let current = state.text_draft.unwrap_or(v.text_scale);
        row(v, ui, "Text size", None, 260.0, |ui| {
            let (changed, released) = value_slider(v, ui, focus, "a11y-text", current, (0.85, 1.6), 260.0, format!("{:.0}%", current * 100.0));
            if let Some(value) = changed {
                state.text_draft = Some((value * 20.0).round() / 20.0);
            }
            if released {
                if let Some(value) = state.text_draft.take() {
                    cmds.push(Cmd::Desktop(DesktopCmd::TextScale(value)));
                }
            }
        });
        separator(v, ui);
        row(v, ui, "High contrast", None, 40.0, |ui| {
            if switch(v, ui, focus, v.high_contrast, "a11y-contrast") {
                cmds.push(Cmd::ToggleContrast);
            }
        });
        separator(v, ui);
        row(v, ui, "Reduce motion", Some("Changes happen at once instead of animating."), 40.0, |ui| {
            if switch(v, ui, focus, v.reduced_motion, "a11y-motion") {
                cmds.push(Cmd::ToggleMotion);
            }
        });
        separator(v, ui);
        row(v, ui, "Always show keyboard focus", None, 40.0, |ui| {
            if switch(v, ui, focus, v.a11y.always_show_focus, "a11y-focus") {
                cmds.push(Cmd::Desktop(DesktopCmd::A11y("focus")));
            }
        });
        separator(v, ui);
        row(v, ui, "Larger click targets", None, 40.0, |ui| {
            if switch(v, ui, focus, v.a11y.larger_targets, "a11y-targets") {
                cmds.push(Cmd::Desktop(DesktopCmd::A11y("targets")));
            }
        });
    });
}

fn apps(v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Apps", Some("Install, update and remove software."));
    group(v, ui, None, |ui| {
        let desc = format!("{} applications are installed and listed in the launcher.", v.apps);
        row(v, ui, "Aether Store", Some(&desc), 160.0, |ui| {
            if button(v, ui, focus, "Open Store", true) {
                cmds.push(Cmd::Open(WindowId::Store));
            }
        });
        separator(v, ui);
        row(v, ui, "Refresh the app list", Some("Read installed applications again, after installing from a terminal."), 120.0, |ui| {
            if button(v, ui, focus, "Refresh", false) {
                cmds.push(Cmd::Desktop(DesktopCmd::RescanApps));
            }
        });
    });
}

fn privacy(state: &mut SettingsState, v: &View, ui: &mut Ui, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    title(v, ui, "Privacy and security", None);
    group(v, ui, None, |ui| {
        row(v, ui, "Let Aether read Documents", Some("Off by default. The local assistant only reads folders you allow."), 40.0, |ui| {
            if switch(v, ui, focus, state.ai_read_allowed, "ai-read") {
                state.ai_read_allowed = !state.ai_read_allowed;
            }
        });
        separator(v, ui);
        row(v, ui, "Lock the screen", Some("Super + L locks too."), 120.0, |ui| {
            if button(v, ui, focus, "Lock now", false) {
                cmds.push(Cmd::LockScreen);
            }
        });
    });
}

fn about(v: &View, ui: &mut Ui) {
    title(v, ui, "About this computer", None);
    group(v, ui, None, |ui| {
        for (index, (key, value)) in v.about.iter().enumerate() {
            if index > 0 {
                separator(v, ui);
            }
            row(v, ui, key, None, (ui.available_width() * 0.55).max(160.0), |ui| {
                ui.add(egui::Label::new(RichText::new(value).font(v.ty.regular(v.ty.body)).color(v.theme.colors.text_secondary())).wrap());
            });
        }
    });
}

// ------------------------------------------- shared with the other screens --

#[allow(clippy::too_many_arguments)]
pub fn segmented(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, cmds: &mut Vec<Cmd>, rect: Rect, options: &[&str], selected: usize) -> Option<usize> {
    let _ = cmds;
    let id = options.join("|");
    segmented_with_id(ui, theme, ty, focus, rect, options, selected, &id)
}

/// Segmented control whose pieces are keyed by `id`, so two controls with the
/// same labels on one page stay apart.
#[allow(clippy::too_many_arguments)]
pub fn segmented_with_id(ui: &mut Ui, theme: &Theme, ty: &Type, focus: &mut Focus, rect: Rect, options: &[&str], selected: usize, id: &str) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
    painter.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_subtle()));
    let piece = rect.width() / options.len().max(1) as f32;
    let mut chosen = None;
    for (index, label) in options.iter().enumerate() {
        let piece_rect = Rect::from_min_size(Pos2::new(rect.left() + index as f32 * piece, rect.top()), Vec2::new(piece, rect.height()));
        let response = ui.interact(piece_rect, egui::Id::new(("segment", id, index)), Sense::click());
        let focused = focus.register(response.id, piece_rect);
        if index == selected {
            painter.rect_filled(piece_rect.shrink(3.0), theme.radii().component("control"), theme.colors.accent());
        } else if response.hovered() {
            painter.rect_filled(piece_rect.shrink(3.0), theme.radii().component("control"), theme.colors.surface(3));
        }
        let font = ty.medium(ty.meta);
        let text = widgets::ellipsis(&painter, label, font.clone(), piece - 8.0);
        painter.text(piece_rect.center(), Align2::CENTER_CENTER, text, font, if index == selected { theme.colors.on_accent() } else { theme.colors.text_secondary() });
        if focused {
            widgets::focus_ring(&painter, theme, piece_rect);
        }
        if widgets::activated(ui.ctx(), &response, focused) {
            chosen = Some(index);
        }
    }
    chosen
}

/// Track + knob slider. Returns the new fraction while the thumb is dragged
/// or clicked; arrow keys step it while it holds the keyboard focus.
pub fn slider(ui: &mut Ui, theme: &Theme, focus: &mut Focus, id: &str, track: Rect, fraction: f32) -> Option<f32> {
    let hit = Rect::from_min_max(Pos2::new(track.left() - 10.0, track.top() - 14.0), Pos2::new(track.right() + 10.0, track.bottom() + 14.0));
    let response = ui.interact(hit, egui::Id::new(("slider", id)), Sense::click_and_drag());
    let focused = focus.register(response.id, hit);
    let painter = ui.painter();
    let f = fraction.clamp(0.0, 1.0);
    painter.rect_filled(track, 2.0, theme.colors.surface(3));
    painter.rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * f, track.height())), 2.0, theme.colors.accent());
    let knob = Pos2::new(track.left() + track.width() * f, track.center().y);
    painter.circle_filled(knob, if response.hovered() || response.dragged() { 9.0 } else { 8.0 }, theme.colors.accent());
    painter.circle_stroke(knob, 8.0, Stroke::new(1.5, theme.colors.on_accent()));
    if focused {
        widgets::focus_ring(painter, theme, hit);
        let step = ui.input(|i| if i.key_pressed(egui::Key::ArrowRight) { 0.05 } else if i.key_pressed(egui::Key::ArrowLeft) { -0.05 } else { 0.0 });
        if step != 0.0 {
            return Some((f + step).clamp(0.0, 1.0));
        }
    }
    if response.dragged() || response.clicked() {
        if let Some(pos) = ui.ctx().pointer_interact_pos() {
            return Some(((pos.x - track.left()) / track.width()).clamp(0.0, 1.0));
        }
    }
    None
}

/// A shared helper for the other screens: a settings-style section header.
pub fn section(painter: &egui::Painter, theme: &Theme, ty: &Type, x: f32, y: f32, text: &str) {
    painter.text(Pos2::new(x, y), Align2::LEFT_BOTTOM, text, ty.medium(ty.caption), theme.colors.text_tertiary());
}

/// Facts about this computer, read once.
pub fn about_rows() -> &'static [(String, String)] {
    static ROWS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
        let sys = System::new_with_specifics(RefreshKind::new().with_cpu(CpuRefreshKind::new()).with_memory(MemoryRefreshKind::new().with_ram()));
        let gib = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1024.0 / 1024.0 / 1024.0);
        let mut rows = vec![("System".to_string(), format!("AetherOS {}", env!("CARGO_PKG_VERSION")))];
        if let Some(host) = System::host_name() {
            rows.push(("Device name".into(), host));
        }
        if let Some(cpu) = sys.cpus().first() {
            let brand = cpu.brand().trim();
            if !brand.is_empty() {
                rows.push(("Processor".into(), format!("{brand} ({} threads)", sys.cpus().len())));
            }
        }
        if sys.total_memory() > 0 {
            rows.push(("Memory".into(), gib(sys.total_memory())));
        }
        let disks = sysinfo::Disks::new_with_refreshed_list();
        if let Some(root) = disks.list().iter().find(|d| d.mount_point() == std::path::Path::new("/")).or_else(|| disks.list().first()) {
            rows.push(("Storage".into(), format!("{} free of {}", gib(root.available_space()), gib(root.total_space()))));
        }
        if let Some(kernel) = System::kernel_version() {
            rows.push(("Kernel".into(), kernel));
        }
        rows
    })
}
