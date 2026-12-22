//! Widgets for the shell: focus model, buttons, switches, icons, popups.
//! Geometry and colour arrive as arguments from `Theme`; nothing here is a
//! literal colour or radius.

use crate::fonts::Type;
use crate::tokens::Theme;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};

// The icon language lives in `icons.rs`; these re-exports keep every existing
// `widgets::Icon` / `widgets::icon` / `widgets::app_tile` caller unchanged.
pub use crate::icons::{app_color, app_icon, app_ink, app_tile, brand_mark, brand_mark_mono, icon, Icon};

/// Tab order and the visible ring. Every custom control registers here in draw
/// order, so focus follows the screen layout rather than the code layout.
#[derive(Default, Clone)]
pub struct Focus {
    pub order: Vec<egui::Id>,
    pub index: usize,
    pub ring: Option<Rect>,
    pub moved_at: Option<std::time::Instant>,
    /// The ring appears after the first Tab, not on a fresh screen: a ring
    /// around a control nobody focused is noise, not a state.
    pub visible: bool,
    /// Accessibility setting: draw the ring even before the first Tab.
    pub always_visible: bool,
    /// Controls painted this frame, for the accessibility tree.
    pub described: Vec<crate::a11y_tree::Described>,
}

impl Focus {
    pub fn begin(&mut self) {
        self.ring = None;
    }

    pub fn handle_navigation(&mut self, ctx: &egui::Context) {
        let (tab, shift) = ctx.input(|i| (i.key_pressed(egui::Key::Tab), i.modifiers.shift));
        if tab {
            self.visible = true;
        }
        if !self.order.is_empty() && tab {
            if shift {
                self.index = (self.index + self.order.len() - 1) % self.order.len();
            } else {
                self.index = (self.index + 1) % self.order.len();
            }
            self.moved_at = Some(std::time::Instant::now());
        }
    }

    /// Record a painted control for the accessibility tree, and publish it to
    /// the platform bridge so a screen reader can focus and activate it. Call
    /// this after `register`, so the focus ring is already known.
    pub fn describe(
        &mut self,
        response: &Response,
        rect: Rect,
        role: crate::a11y_tree::Role,
        name: &str,
        value: Option<&str>,
        action: Option<&str>,
        mut states: crate::a11y_tree::States,
    ) {
        if name.trim().is_empty() || self.described.len() >= 200 {
            return;
        }
        let focused = (self.visible || self.always_visible) && self.order.get(self.index) == Some(&response.id);
        states.focused = states.focused || focused;
        let enabled = !states.disabled;
        let label = name.to_string();
        response.widget_info(|| egui::WidgetInfo::labeled(role.widget(), enabled, &label));
        self.described.push(crate::a11y_tree::Described {
            id: format!("ctl:{}:{:016x}", role.key(), response.id.value()),
            role,
            name: label,
            value: value.map(str::to_string),
            bounds: rect,
            states,
            action: action.map(str::to_string),
        });
    }

    pub fn register(&mut self, id: egui::Id, rect: Rect) -> bool {
        if self.order.len() < 120 {
            self.order.push(id);
        }
        let focused = (self.visible || self.always_visible) && !self.order.is_empty() && self.order.get(self.index) == Some(&id);
        if focused {
            self.ring = Some(rect);
            if std::env::var("AETHER_FOCUS_LOG").is_ok() {
                eprintln!("focus-hit index={} rect={:.0},{:.0} {:.0}x{:.0}", self.index, rect.left(), rect.top(), rect.width(), rect.height());
            }
        }
        focused
    }

    pub fn clear_order(&mut self) {
        self.order.clear();
        self.described.clear();
        if self.index >= 120 {
            self.index = 0;
        }
    }
}

/// Tooltip with an explicit, testable delay. egui's built-in tooltip timer
/// starts from an internal pointer clock that a synthetic capture run cannot
/// advance reliably, so the shell owns the delay: hover for
/// `interaction.tooltip-delay-ms`, then the label appears next to the pointer.
pub fn tooltip(
    ui: &Ui,
    response: &egui::Response,
    label: &str,
    theme: &Theme,
    ty: &Type,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
) {
    let ctx = ui.ctx();
    let now = ctx.input(|i| i.time);
    let id = response.id.with("aether-tooltip");
    if !response.hovered() {
        ctx.data_mut(|d| d.remove::<f64>(id));
        return;
    }
    let start = match ctx.data(|d| d.get_temp::<f64>(id)) {
        Some(start) => start,
        None => {
            ctx.data_mut(|d| d.insert_temp(id, now));
            now
        }
    };
    let delay = theme.interaction().tooltip_delay_ms as f64 / 1000.0;
    if now - start < delay {
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        return;
    }
    let Some(pointer) = ctx.pointer_latest_pos() else { return };
    let font = ty.regular(ty.caption);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, theme.colors.text_primary());
    let pad = Vec2::new(8.0, 5.0);
    let size = galley.size() + pad * 2.0;
    let screen = ctx.screen_rect();
    let mut pos = pointer + Vec2::new(0.0, 18.0);
    if pos.y + size.y > screen.bottom() - 8.0 {
        pos.y = pointer.y - size.y - 28.0;
    }
    if pos.x + size.x > screen.right() - 8.0 {
        pos.x = screen.right() - 8.0 - size.x;
    }
    let rect = Rect::from_min_size(pos, size);
    let painter = ui.painter();
    painter.rect_filled(rect, theme.radii().component("popover"), theme.colors.surface(4));
    painter.rect_stroke(rect, theme.radii().component("popover"), Stroke::new(1.0, theme.colors.border_strong()));
    painter.galley(rect.min + pad, galley, theme.colors.text_primary());
}

/// Place a widget at an absolute rect inside an absolutely laid out screen.
pub fn put<R>(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        add,
    )
    .inner
}

/// Click, or Enter/Space while this control holds the keyboard focus.
pub fn activated(ctx: &egui::Context, response: &Response, focused: bool) -> bool {
    response.clicked()
        || (focused
            && ctx.memory(|m| m.focused().is_none())
            && ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)))
}

/// Ellipsis truncation measured against the real font, so a long path never
/// pushes the column it lives in.
pub fn ellipsis(p: &Painter, value: &str, font: FontId, max_width: f32) -> String {
    if p.layout_no_wrap(value.to_owned(), font.clone(), Color32::WHITE).size().x <= max_width {
        return value.to_owned();
    }
    let chars: Vec<char> = value.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = chars[..mid].iter().collect();
        let width = p
            .layout_no_wrap(format!("{candidate}\u{2026}"), font.clone(), Color32::WHITE)
            .size()
            .x;
        if width <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let head: String = chars[..lo].iter().collect();
    format!("{head}\u{2026}")
}

/// Word wrap at a measured width. Returns the lines; the caller places them.
pub fn wrap_lines(p: &Painter, value: &str, font: FontId, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in value.split_whitespace() {
        let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if p.layout_no_wrap(trial.clone(), font.clone(), Color32::WHITE).size().x > max_width && !line.is_empty() {
            lines.push(line);
            line = word.to_string();
        } else {
            line = trial;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

pub fn focus_ring(p: &Painter, theme: &Theme, rect: Rect) {
    p.rect_stroke(
        rect.expand(theme.interaction().focus_ring_offset),
        theme.radii().component("control"),
        Stroke::new(theme.interaction().focus_ring_width, theme.colors.focus_ring()),
    );
}

pub fn text(
    p: &Painter,
    pos: Pos2,
    value: impl Into<String>,
    font: FontId,
    color: Color32,
    align: Align2,
) -> Rect {
    p.text(pos, align, value.into(), font, color)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
}

/// A button painted by hand so hover, press and focus share one geometry.
pub fn button(
    ui: &mut Ui,
    theme: &Theme,
    ty: &Type,
    focus: &mut Focus,
    label: &str,
    kind: ButtonKind,
) -> Response {
    let font = ty.medium(theme.typ().meta);
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), theme.colors.text_primary());
    let pad_x = theme.space().scale[2];
    let height = theme.space().scale[6];
    let width = (galley.size().x + pad_x * 2.0).max(64.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let focused = focus.register(response.id, rect);
    focus.describe(&response, rect, crate::a11y_tree::Role::Button, label, None, None, crate::a11y_tree::States::default());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let (fill, border, color) = match kind {
        ButtonKind::Primary => (
            if hovered && !pressed { theme.colors.accent_hover() } else { theme.colors.accent() },
            theme.colors.accent(),
            theme.colors.on_accent(),
        ),
        ButtonKind::Secondary => (
            if pressed { theme.colors.surface(4) } else if hovered { theme.colors.surface(3) } else { theme.colors.surface(2) },
            theme.colors.border_strong(),
            theme.colors.text_primary(),
        ),
        ButtonKind::Ghost => (
            if hovered { theme.colors.surface(2) } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
            theme.colors.text_secondary(),
        ),
    };
    let radius = theme.radii().component("control");
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    if border != Color32::TRANSPARENT {
        painter.rect_stroke(rect, radius, Stroke::new(1.0, border));
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, label, font, color);
    if focused {
        focus_ring(painter, theme, rect);
    }
    response
}

/// A button painted inside a caller-chosen rect. Dialogs need fixed button
/// geometry, so the width is not derived from the label here.
pub fn button_in(
    ui: &mut Ui,
    theme: &Theme,
    ty: &Type,
    focus: &mut Focus,
    rect: Rect,
    label: &str,
    kind: ButtonKind,
) -> Response {
    let (_, response) = ui.allocate_exact_size(Vec2::ZERO, Sense::hover());
    let response = ui.interact(rect, response.id.with("sized"), Sense::click());
    let focused = focus.register(response.id, rect);
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let (fill, border, color) = match kind {
        ButtonKind::Primary => (
            if hovered && !pressed { theme.colors.accent_hover() } else { theme.colors.accent() },
            theme.colors.accent(),
            theme.colors.on_accent(),
        ),
        ButtonKind::Secondary => (
            if pressed { theme.colors.surface(4) } else if hovered { theme.colors.surface(3) } else { theme.colors.surface(2) },
            theme.colors.border_strong(),
            theme.colors.text_primary(),
        ),
        ButtonKind::Ghost => (
            if hovered { theme.colors.surface(2) } else { Color32::TRANSPARENT },
            Color32::TRANSPARENT,
            theme.colors.text_secondary(),
        ),
    };
    let radius = theme.radii().component("control");
    let painter = ui.painter();
    painter.rect_filled(rect, radius, fill);
    if border != Color32::TRANSPARENT {
        painter.rect_stroke(rect, radius, Stroke::new(1.0, border));
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, label, ty.medium(theme.typ().meta), color);
    if focused {
        focus_ring(painter, theme, rect);
    }
    response
}

pub fn switch(ui: &mut Ui, theme: &Theme, focus: &mut Focus, on: bool, id_source: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(36.0, 20.0), Sense::click());
    let focused = focus.register(egui::Id::new(("switch", id_source)), rect);
    let radius = theme.radii().component("switch");
    let painter = ui.painter();
    painter.rect_filled(rect, radius, if on { theme.colors.accent() } else { theme.colors.surface(1) });
    if !on {
        painter.rect_stroke(rect, radius, Stroke::new(1.0, theme.colors.border_strong()));
    }
    painter.circle_filled(
        Pos2::new(if on { rect.right() - 10.0 } else { rect.left() + 10.0 }, rect.center().y),
        7.0,
        if on { theme.colors.on_accent() } else { theme.colors.text_tertiary() },
    );
    if focused {
        focus_ring(painter, theme, rect);
    }
    response
}

/// Popover placement that flips at the window edges instead of being clipped.
pub fn popup_rect(anchor: Pos2, size: Vec2, bounds: Rect) -> Rect {
    let mut x = anchor.x;
    let mut y = anchor.y;
    if x + size.x > bounds.right() - 8.0 {
        x = anchor.x - size.x;
    }
    if y + size.y > bounds.bottom() - 8.0 {
        y = anchor.y - size.y;
    }
    x = x.max(bounds.left() + 8.0).min(bounds.right() - size.x - 8.0);
    y = y.max(bounds.top() + 8.0).min(bounds.bottom() - size.y - 8.0);
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// A horizontal rule separator with subtle contrast.
pub fn h_separator(
    ui: &mut Ui,
    theme: &Theme,
    focus: &mut Focus,
    y: f32,
) -> Response {
    let thickness = theme.space().scale[1];
    let y = y.clamp(0.0, ui.max_rect().height());
    let rect = Rect::from_min_max(Pos2::new(0.0, y), Pos2::new(ui.max_rect().width(), y + thickness));
    let response = ui.interact(rect, egui::Id::new("h-separator"), Sense::drag());
    let painter = ui.painter();
    let color = theme.colors.border_subtle();
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, color));
    response
}

/// A vertical rule separator with subtle contrast.
pub fn v_separator(
    ui: &mut Ui,
    theme: &Theme,
    focus: &mut Focus,
    x: f32,
) -> Response {
    let thickness = theme.space().scale[1];
    let x = x.clamp(0.0, ui.max_rect().width());
    let rect = Rect::from_min_max(Pos2::new(x, 0.0), Pos2::new(x + thickness, ui.max_rect().height()));
    let response = ui.interact(rect, egui::Id::new("v-separator"), Sense::drag());
    let painter = ui.painter();
    let color = theme.colors.border_subtle();
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, color));
    response
}
