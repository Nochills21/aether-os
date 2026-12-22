//! Aether's owned icon language.
//!
//! System glyphs are drawn on one 24 x 24 optical grid with a single stroke
//! weight, rounded caps and joins, and consistent margins. Application icons
//! use the same grid on an Aether jewel tile: a deep-toned face derived from
//! the decorative `app-*` tokens, a top sheen, crisp edge light, a small
//! offset shadow and one unique emblem per application. No icon pack and no
//! image assets are involved.

use crate::tokens::Theme;
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Files,
    Settings,
    Monitor,
    Aether,
    Wifi,
    Search,
    Lock,
    Close,
    Grid,
    Folder,
    Doc,
    Check,
    Chevron,
    Network,
    Drive,
    Sun,
    Trash,
    Window,
    ControlCenter,
    ChevronLeft,
    Bell,
    Store,
    Refresh,
    Shield,
    Chip,
    Bolt,
    Code,
    Gamepad,
    Pointer,
    Keyboard,
    Volume,
    Battery,
    Accessibility,
    Info,
    Home,
    Image,
    Download,
    Music,
    /// Compass: the Zen-Lite web browser.
    Globe,
    Tasks,
    Calendar,
    /// Two linked nodes: Aether Connect.
    Link,
    /// Stacked planes: Aether Spaces.
    Layers,
    /// Flowing nodes: Aether Flow skills.
    Flow,
    /// Two people: Aether Organization.
    People,
    /// Stacked blocks: Aether Image Builder.
    Blocks,
    /// Terminal prompt: a distinct face from the developer tools.
    Prompt,
    /// Activity pulse: the desktop timeline.
    Activity,
    /// Hub node cluster.
    Hub,
    /// Sun and cloud.
    Weather,
    /// Upward chevron for the system pill.
    ChevronUp,
    /// Swirl for Aether Browser.
    Swirl,
    /// Crescent moon for night light.
    Moon,
}

/// One faceted Aether "A" mark, shared by the shelf, desktop, lock and setup
/// screens: a violet left leg and crossbar, a light right leg, one facet. There
/// is no ring or background disc.
pub fn brand_mark(p: &Painter, rect: Rect, theme: &Theme) {
    let w = rect.width();
    let h = rect.height();
    let at = |x: f32, y: f32| Pos2::new(rect.left() + x * w, rect.top() + y * h);
    let left = vec![at(0.00, 1.00), at(0.36, 0.00), at(0.50, 0.00), at(0.22, 1.00)];
    let right = vec![at(0.50, 0.00), at(0.64, 0.00), at(1.00, 1.00), at(0.78, 1.00)];
    let crossbar = vec![at(0.235, 0.66), at(0.765, 0.66), at(0.81, 0.78), at(0.195, 0.78)];
    let facet = vec![at(0.36, 0.00), at(0.50, 0.00), at(0.30, 0.58)];
    // Light lavender right leg keeps the mark violet-to-light-violet instead of stark white.
    let light_leg = crate::materials::composite(theme.colors.accent().gamma_multiply(0.36), theme.colors.text_primary());
    p.add(Shape::convex_polygon(right, light_leg, Stroke::NONE));
    p.add(Shape::convex_polygon(left, theme.colors.accent(), Stroke::NONE));
    p.add(Shape::convex_polygon(crossbar, theme.colors.accent(), Stroke::NONE));
    p.add(Shape::convex_polygon(facet, Color32::from_white_alpha(30), Stroke::NONE));
}

/// The same mark in one ink, for monochrome icon contexts.
pub fn brand_mark_mono(p: &Painter, rect: Rect, color: Color32) {
    let w = rect.width();
    let h = rect.height();
    let at = |x: f32, y: f32| Pos2::new(rect.left() + x * w, rect.top() + y * h);
    let left = vec![at(0.00, 1.00), at(0.36, 0.00), at(0.50, 0.00), at(0.22, 1.00)];
    let right = vec![at(0.50, 0.00), at(0.64, 0.00), at(1.00, 1.00), at(0.78, 1.00)];
    let crossbar = vec![at(0.235, 0.66), at(0.765, 0.66), at(0.81, 0.78), at(0.195, 0.78)];
    p.add(Shape::convex_polygon(right, color, Stroke::NONE));
    p.add(Shape::convex_polygon(left, color, Stroke::NONE));
    p.add(Shape::convex_polygon(crossbar, color, Stroke::NONE));
}

/// The unique emblem for one application key.
pub fn app_icon(key: &str, fallback: Icon) -> Icon {
    match key {
        "files" | "files-tab" | "documents" => Icon::Files,
        "home" => Icon::Folder,
        "downloads" => Icon::Download,
        "pictures" => Icon::Image,
        "music" => Icon::Music,
        "trash" => Icon::Trash,
        "apps" => Icon::Grid,
        "settings" => Icon::Settings,
        "monitor" => Icon::Monitor,
        "assistant" => Icon::Aether,
        "store" => Icon::Store,
        "recovery" => Icon::Shield,
        "hardware" => Icon::Chip,
        "power" => Icon::Bolt,
        "connect" => Icon::Link,
        "network" => Icon::Network,
        "display" => Icon::Sun,
        "dev" => Icon::Code,
        "gaming" => Icon::Gamepad,
        "browser" => Icon::Swirl,
        "spaces" => Icon::Layers,
        "skills" => Icon::Flow,
        "organization" => Icon::People,
        "builder" => Icon::Blocks,
        "terminal" => Icon::Prompt,
        "activity" | "timeline" => Icon::Activity,
        "hub" => Icon::Hub,
        "weather" => Icon::Weather,
        "tasky" => Icon::Tasks,
        "calendar" => Icon::Calendar,
        _ => fallback,
    }
}

/// Decorative tile colour for an application icon. Text and state never use
/// these tokens.
pub fn app_color(theme: &Theme, key: &str) -> Color32 {
    match key {
        "home" | "files" | "files-tab" | "documents" | "dev" | "spaces" | "store" | "weather" => theme.colors.get("app-blue"),
        "downloads" | "network" | "connect" | "activity" | "timeline" => theme.colors.get("app-teal"),
        "browser" | "assistant" | "skills" | "hub" | "music" => theme.colors.get("app-violet"),
        "display" | "hardware" | "builder" => theme.colors.get("app-amber"),
        "recovery" | "gaming" | "calendar" | "pictures" => theme.colors.get("app-rose"),
        "monitor" | "power" | "tasky" | "organization" => theme.colors.get("app-green"),
        "settings" | "terminal" | "apps" | "trash" => theme.colors.surface(4),
        _ => theme.colors.accent(),
    }
}

/// Ink on an application tile: white on the deep jewel face, primary text on
/// the dark terminal/apps face; the lavender Apps tile uses the accent dots.
pub fn app_ink(theme: &Theme, key: &str) -> Color32 {
    match key {
        "apps" => theme.colors.accent(),
        "settings" | "terminal" | "trash" => theme.colors.text_primary(),
        _ => theme.colors.on_accent(),
    }
}

/// One Aether jewel tile. The face is the app token mixed into `surface-0`
/// (kept opaque through `materials::composite`), then lit with a top sheen,
/// edge light and offset shadow so it reads as a crafted object at every size.
pub fn app_tile(p: &Painter, theme: &Theme, rect: Rect, glyph: Icon, key: &str, radius: f32, glyph_size: f32) {
    let token = app_color(theme, key);
    let face = crate::materials::composite(token.gamma_multiply(0.94), theme.colors.surface(0));
    let lit = crate::materials::composite(token.gamma_multiply(0.84), theme.colors.text_primary());
    let deep = crate::materials::composite(token.gamma_multiply(0.60), theme.colors.surface(0));
    // Soft squircle: large tiles use a 30% corner, small chrome keeps the token.
    let radius = if rect.width() >= 36.0 { (rect.width() * 0.30).min(radius.max(rect.width() * 0.24)) } else { radius.min(rect.width() * 0.4) };
    let dy = (rect.height() * 0.075).max(1.0);
    p.rect_filled(rect.translate(Vec2::new(0.0, dy)).expand(0.5), radius + 0.5, Color32::from_black_alpha(56));
    p.rect_filled(rect.translate(Vec2::new(0.0, dy * 0.45)), radius, Color32::from_black_alpha(36));
    p.rect_filled(rect, radius, face);
    // Smooth vertical jewel gradient: a rounded top cap, flat horizontal bands
    // blended from lit to deep, then a rounded bottom cap. No texture, no blur;
    // every band stays inside the squircle outline, so the tile keeps its shape.
    let cap = radius.min(rect.height() * 0.5);
    let top_round = egui::Rounding { nw: radius, ne: radius, sw: 0.0, se: 0.0 };
    let bottom_round = egui::Rounding { nw: 0.0, ne: 0.0, sw: radius, se: radius };
    p.rect_filled(Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + cap)), top_round, lit);
    p.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - cap), rect.max), bottom_round, deep);
    let mid_top = rect.top() + cap;
    let mid_bottom = rect.bottom() - cap;
    let bands = 8;
    if mid_bottom > mid_top {
        for band in 0..bands {
            let t0 = band as f32 / bands as f32;
            let t1 = (band + 1) as f32 / bands as f32;
            let band_rect = Rect::from_min_max(
                Pos2::new(rect.left(), mid_top + (mid_bottom - mid_top) * t0),
                Pos2::new(rect.right(), if band + 1 == bands { mid_bottom } else { mid_top + (mid_bottom - mid_top) * t1 + 0.5 }),
            );
            let color = crate::materials::composite(deep.gamma_multiply(t0), lit);
            p.rect_filled(band_rect, 0.0, color);
        }
    }
    let sheen = Rect::from_min_size(
        Pos2::new(rect.left() + rect.width() * 0.12, rect.top() + rect.height() * 0.07),
        Vec2::new(rect.width() * 0.76, rect.height() * 0.24),
    );
    p.rect_filled(sheen, (radius * 0.60).min(sheen.height() * 0.5), Color32::from_white_alpha(18));
    let edge_y = rect.top() + 1.0;
    let inset = radius.min(rect.width() * 0.35);
    p.line_segment([Pos2::new(rect.left() + inset, edge_y), Pos2::new(rect.right() - inset, edge_y)], Stroke::new(1.0, Color32::from_white_alpha(72)));
    p.rect_stroke(rect, radius, Stroke::new(1.0, Color32::from_white_alpha(44)));
    let icon_rect = Rect::from_center_size(rect.center() + Vec2::new(0.0, -rect.height() * 0.015), Vec2::splat(glyph_size));
    let emblem = app_icon(key, glyph);
    icon(p, icon_rect.translate(Vec2::new(0.0, (glyph_size * 0.045).max(1.0))), emblem, Color32::from_black_alpha(64));
    icon(p, icon_rect, emblem, app_ink(theme, key));
}

/// Draw one system or application emblem on the 24-unit optical grid.
pub fn icon(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    if matches!(icon, Icon::Aether) {
        let w = rect.width().min(rect.height()) * 0.88;
        let mark = Rect::from_center_size(rect.center(), Vec2::new(w, w * 0.92));
        brand_mark_mono(p, mark, color);
        return;
    }
    let span = rect.width().min(rect.height());
    let s = span / 24.0;
    let ox = rect.left() + (rect.width() - span) / 2.0;
    let oy = rect.top() + (rect.height() - span) / 2.0;
    let stroke_w = (1.85 * s).max(1.15);
    let stroke = Stroke::new(stroke_w, color);
    let pt = |x: f32, y: f32| Pos2::new(ox + x * s, oy + y * s);
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| p.line_segment([pt(x1, y1), pt(x2, y2)], stroke);
    let poly = |points: &[(f32, f32)], closed: bool, round: bool| {
        let mut pts: Vec<Pos2> = points.iter().map(|&(x, y)| pt(x, y)).collect();
        if closed && !pts.is_empty() {
            pts.push(pts[0]);
        }
        p.add(Shape::line(pts.clone(), stroke));
        if round {
            for q in &pts {
                p.circle_filled(*q, stroke_w * 0.5, color);
            }
        }
    };
    let dot = |x: f32, y: f32, r: f32| p.circle_filled(pt(x, y), r * s, color);
    let ring = |x: f32, y: f32, r: f32| p.circle_stroke(pt(x, y), r * s, stroke);
    let rrect = |x1: f32, y1: f32, x2: f32, y2: f32, r: f32| {
        p.rect_stroke(Rect::from_min_max(pt(x1, y1), pt(x2, y2)), r * s, stroke);
    };
    let arc = |cx: f32, cy: f32, r: f32, a0: f32, a1: f32, steps: usize| {
        let pts: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                pt(cx + r * a.cos(), cy + r * a.sin())
            })
            .collect();
        p.add(Shape::line(pts, stroke));
    };
    let fill_poly = |points: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(points.iter().map(|&(x, y)| pt(x, y)).collect(), color, Stroke::NONE));
    };

    match icon {
        Icon::Aether => {}
        Icon::Files | Icon::Folder => {
            rrect(3.0, 8.0, 21.0, 19.5, 2.2);
            poly(&[(3.0, 8.0), (3.0, 6.2), (9.2, 6.2), (11.4, 8.6), (16.0, 8.6)], false, true);
        }
        Icon::Settings => {
            ring(12.0, 12.0, 3.4);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0 + std::f32::consts::FRAC_PI_8;
                line(12.0 + 6.2 * a.cos(), 12.0 + 6.2 * a.sin(), 12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin());
            }
        }
        Icon::Monitor => {
            rrect(3.0, 4.0, 21.0, 16.8, 2.4);
            line(9.0, 20.2, 15.0, 20.2);
            line(12.0, 16.8, 12.0, 20.2);
            poly(&[(6.2, 10.8), (9.0, 10.8), (10.6, 7.4), (13.0, 14.0), (14.6, 10.8), (17.8, 10.8)], false, true);
        }
        Icon::Wifi => {
            for r in [9.4, 6.1, 2.9] {
                arc(12.0, 18.6, r, -2.356, -0.785, 14);
            }
            dot(12.0, 18.6, 1.35);
        }
        Icon::Search => {
            ring(10.4, 10.4, 6.0);
            line(14.8, 14.8, 20.0, 20.0);
        }
        Icon::Lock => {
            rrect(5.0, 10.5, 19.0, 20.5, 2.8);
            arc(12.0, 10.5, 4.0, std::f32::consts::PI, std::f32::consts::TAU, 16);
            dot(12.0, 14.8, 1.1);
            line(12.0, 15.4, 12.0, 17.4);
        }
        Icon::Close => {
            line(6.0, 6.0, 18.0, 18.0);
            line(18.0, 6.0, 6.0, 18.0);
        }
        Icon::Grid => {
            for x in [5.5, 12.0, 18.5] {
                for y in [5.5, 12.0, 18.5] {
                    dot(x, y, 1.85);
                }
            }
        }
        Icon::Doc => {
            rrect(6.0, 3.0, 18.0, 21.0, 2.4);
            line(9.0, 8.2, 15.0, 8.2);
            line(9.0, 12.0, 15.0, 12.0);
            line(9.0, 15.8, 13.0, 15.8);
        }
        Icon::Check => poly(&[(5.0, 12.4), (10.0, 17.4), (19.0, 7.0)], false, true),
        Icon::Chevron => poly(&[(9.4, 5.8), (15.6, 12.0), (9.4, 18.2)], false, true),
        Icon::ChevronLeft => poly(&[(14.6, 5.8), (8.4, 12.0), (14.6, 18.2)], false, true),
        Icon::ChevronUp => poly(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)], false, true),
        Icon::Swirl => {
            let pts: Vec<Pos2> = (0..=44)
                .map(|i| {
                    let t = i as f32 / 44.0;
                    let a = -0.6 + t * std::f32::consts::TAU * 1.35;
                    let r = 1.4 + t * 6.6;
                    pt(12.0 + r * a.cos(), 12.0 + r * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, stroke));
        }
        Icon::Network => {
            ring(12.0, 12.0, 8.2);
            line(3.8, 12.0, 20.2, 12.0);
            let meridian: Vec<Pos2> = (0..=28)
                .map(|i| {
                    let a = i as f32 / 28.0 * std::f32::consts::TAU;
                    pt(12.0 + 3.7 * a.cos(), 12.0 + 8.2 * a.sin())
                })
                .collect();
            p.add(Shape::line(meridian, stroke));
            line(5.4, 8.2, 18.6, 8.2);
            line(5.4, 15.8, 18.6, 15.8);
        }
        Icon::Drive => {
            rrect(3.0, 7.0, 21.0, 17.0, 2.6);
            line(3.6, 12.0, 20.4, 12.0);
            dot(17.2, 14.5, 1.3);
        }
        Icon::Sun => {
            ring(12.0, 12.0, 3.7);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                line(12.0 + 6.4 * a.cos(), 12.0 + 6.4 * a.sin(), 12.0 + 9.0 * a.cos(), 12.0 + 9.0 * a.sin());
            }
        }
        Icon::Moon => {
            // Filled crescent: outer disc minus a smaller offset disc. Each
            // arc step fills one convex quad, so no concave path or clip is
            // needed and the moon stays crisp at 18 px.
            let center = pt(11.4, 12.2);
            let radius = 6.4 * s;
            let cut = Pos2::new(center.x + 3.6 * s, center.y - 1.8 * s);
            let cut_r = 5.6 * s;
            let steps = 56usize;
            let mut ring: Vec<Option<(Pos2, Pos2)>> = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = i as f32 / steps as f32 * std::f32::consts::TAU;
                let u = Vec2::new(a.cos(), a.sin());
                let outer = Pos2::new(center.x + u.x * radius, center.y + u.y * radius);
                if outer.distance(cut) > cut_r + 0.02 * s {
                    let ox = cut.x - center.x;
                    let oy = cut.y - center.y;
                    let along = ox * u.x + oy * u.y;
                    let disc = along * along - ((ox * ox + oy * oy) - cut_r * cut_r);
                    let far = if disc > 0.0 { along + disc.sqrt() } else { 0.0 };
                    let inner = Pos2::new(center.x + u.x * far, center.y + u.y * far);
                    ring.push(Some((outer, inner)));
                } else {
                    ring.push(None);
                }
            }
            for pair in ring.windows(2) {
                if let (Some((o0, i0)), Some((o1, i1))) = (pair[0], pair[1]) {
                    p.add(Shape::convex_polygon(vec![i0, o0, o1, i1], color, Stroke::NONE));
                }
            }
        }
        Icon::Trash => {
            line(4.0, 7.0, 20.0, 7.0);
            poly(&[(9.5, 7.0), (9.5, 4.5), (14.5, 4.5), (14.5, 7.0)], false, true);
            poly(&[(6.0, 7.0), (7.0, 20.0), (17.0, 20.0), (18.0, 7.0)], false, true);
            line(10.2, 10.6, 10.8, 16.4);
            line(13.8, 10.6, 13.2, 16.4);
        }
        Icon::Window => {
            rrect(3.0, 4.5, 21.0, 19.5, 2.6);
            line(3.5, 9.2, 20.5, 9.2);
            line(7.0, 6.9, 7.2, 6.9);
            line(9.5, 6.9, 9.7, 6.9);
        }
        Icon::ControlCenter => {
            line(3.5, 8.2, 20.5, 8.2);
            dot(15.6, 8.2, 2.2);
            line(3.5, 15.8, 20.5, 15.8);
            dot(8.4, 15.8, 2.2);
        }
        Icon::Bell => {
            poly(
                &[
                    (5.0, 18.5),
                    (6.6, 16.5),
                    (6.6, 11.8),
                    (8.2, 8.4),
                    (10.2, 6.8),
                    (12.0, 6.4),
                    (13.8, 6.8),
                    (15.8, 8.4),
                    (17.4, 11.8),
                    (17.4, 16.5),
                    (19.0, 18.5),
                ],
                true,
                true,
            );
            line(12.0, 4.5, 12.0, 6.4);
            arc(12.0, 18.6, 2.2, 0.3, std::f32::consts::PI - 0.3, 10);
        }
        Icon::Store => {
            rrect(5.0, 8.8, 19.0, 20.5, 2.8);
            arc(12.0, 9.0, 3.8, std::f32::consts::PI, std::f32::consts::TAU, 16);
            dot(9.2, 12.4, 0.85);
            dot(14.8, 12.4, 0.85);
        }
        Icon::Refresh => {
            let a0 = -0.55;
            let a1 = 4.75;
            arc(12.0, 12.0, 7.0, a0, a1, 26);
            let end = (12.0 + 7.0 * a1.cos(), 12.0 + 7.0 * a1.sin());
            let t = (12.0 + 7.0 * (a1 - std::f32::consts::FRAC_PI_2).cos(), 12.0 + 7.0 * (a1 - std::f32::consts::FRAC_PI_2).sin());
            poly(&[(end.0 + t.0 - 16.2, end.1 + t.1 - 7.8), (end.0, end.1), (t.0 + 0.4, t.1)], false, true);
        }
        Icon::Shield => {
            poly(&[(12.0, 3.2), (19.0, 5.8), (18.6, 12.6), (12.0, 20.6), (5.4, 12.6), (5.0, 5.8)], true, true);
            poly(&[(8.8, 11.8), (11.1, 14.1), (15.4, 9.4)], false, true);
        }
        Icon::Chip => {
            rrect(7.0, 7.0, 17.0, 17.0, 2.2);
            rrect(10.0, 10.0, 14.0, 14.0, 1.2);
            for x in [9.4, 14.6] {
                line(x, 3.4, x, 7.0);
                line(x, 17.0, x, 20.6);
            }
            for y in [9.4, 14.6] {
                line(3.4, y, 7.0, y);
                line(17.0, y, 20.6, y);
            }
        }
        Icon::Bolt => {
            let mut pts = Vec::new();
            let start = -1.35_f32;
            let sweep = std::f32::consts::TAU - 0.70;
            for i in 0..=26 {
                let a = start + sweep * i as f32 / 26.0;
                pts.push((12.0 + 6.6 * a.cos(), 13.0 + 6.6 * a.sin()));
            }
            let refs: Vec<(f32, f32)> = pts;
            poly(&refs, false, true);
            line(12.0, 4.4, 12.0, 12.4);
        }
        Icon::Code => {
            poly(&[(8.4, 7.4), (3.6, 12.0), (8.4, 16.6)], false, true);
            poly(&[(15.6, 7.4), (20.4, 12.0), (15.6, 16.6)], false, true);
            line(14.0, 4.8, 10.0, 19.2);
        }
        Icon::Gamepad => {
            rrect(3.0, 7.4, 21.0, 17.2, 4.6);
            line(7.0, 12.2, 11.0, 12.2);
            line(9.0, 10.2, 9.0, 14.2);
            dot(15.2, 10.8, 1.25);
            dot(17.4, 13.4, 1.25);
        }
        Icon::Pointer => poly(
            &[(6.0, 3.4), (6.0, 19.2), (10.1, 15.2), (13.2, 20.6), (15.5, 19.4), (12.5, 14.3), (18.2, 14.0)],
            true,
            true,
        ),
        Icon::Keyboard => {
            rrect(2.5, 6.5, 21.5, 17.5, 2.6);
            for x in [6.4, 9.4, 12.4, 15.4, 18.4] {
                dot(x, 9.9, 0.88);
                if x != 12.4 {
                    dot(x, 12.4, 0.88);
                }
            }
            line(9.2, 14.8, 14.8, 14.8);
        }
        Icon::Volume => {
            poly(&[(3.5, 9.5), (7.0, 9.5), (11.5, 5.5), (11.5, 18.5), (7.0, 14.5), (3.5, 14.5)], true, true);
            arc(11.5, 12.0, 4.2, -0.72, 0.72, 10);
            arc(11.5, 12.0, 7.0, -0.72, 0.72, 12);
        }
        Icon::Battery => {
            rrect(3.0, 7.5, 19.0, 16.5, 2.6);
            line(21.0, 10.5, 21.0, 13.5);
            p.rect_filled(Rect::from_min_max(pt(5.8, 10.2), pt(12.6, 13.8)), 1.1 * s, color);
        }
        Icon::Accessibility => {
            dot(12.0, 4.8, 1.7);
            line(5.0, 9.2, 19.0, 9.2);
            line(12.0, 9.2, 12.0, 13.8);
            line(12.0, 13.8, 8.5, 20.5);
            line(12.0, 13.8, 15.5, 20.5);
        }
        Icon::Info => {
            ring(12.0, 12.0, 8.0);
            dot(12.0, 7.8, 1.15);
            line(12.0, 11.0, 12.0, 16.8);
        }
        Icon::Home => {
            poly(&[(3.0, 11.2), (12.0, 3.4), (21.0, 11.2)], false, true);
            poly(&[(5.6, 10.2), (5.6, 20.0), (18.4, 20.0), (18.4, 10.2)], false, true);
            poly(&[(10.0, 20.0), (10.0, 14.4), (14.0, 14.4), (14.0, 20.0)], false, true);
        }
        Icon::Image => {
            rrect(3.0, 4.5, 21.0, 19.5, 2.6);
            dot(8.2, 9.2, 1.5);
            poly(&[(4.5, 17.5), (9.5, 12.2), (13.0, 15.6), (16.0, 12.6), (20.0, 17.0)], false, true);
        }
        Icon::Download => {
            line(12.0, 3.4, 12.0, 15.2);
            poly(&[(7.6, 11.0), (12.0, 15.4), (16.4, 11.0)], false, true);
            line(4.2, 20.0, 19.8, 20.0);
        }
        Icon::Music => {
            line(9.0, 17.0, 9.0, 5.5);
            line(9.0, 5.5, 18.0, 3.5);
            line(18.0, 3.5, 18.0, 15.0);
            line(9.0, 9.2, 18.0, 7.2);
            dot(6.6, 17.4, 2.4);
            dot(15.6, 15.4, 2.4);
        }
        Icon::Globe => {
            ring(12.0, 12.0, 8.4);
            fill_poly(&[(16.4, 7.6), (13.8, 13.8), (7.6, 16.4), (10.2, 10.2)]);
        }
        Icon::Tasks => {
            rrect(4.0, 4.5, 20.0, 20.0, 3.2);
            poly(&[(8.2, 12.3), (11.0, 15.1), (16.2, 9.2)], false, true);
        }
        Icon::Calendar => {
            rrect(4.0, 5.5, 20.0, 20.5, 2.6);
            line(4.5, 10.2, 19.5, 10.2);
            line(8.2, 3.4, 8.2, 7.2);
            line(15.8, 3.4, 15.8, 7.2);
            p.rect_filled(Rect::from_min_max(pt(8.4, 13.0), pt(12.0, 16.6)), 1.2 * s, color);
        }
        Icon::Link => {
            ring(6.8, 12.0, 3.2);
            ring(17.2, 12.0, 3.2);
            line(8.8, 12.0, 15.2, 12.0);
        }
        Icon::Layers => {
            poly(&[(12.0, 4.2), (20.0, 8.6), (12.0, 13.0), (4.0, 8.6)], true, true);
            poly(&[(4.0, 12.4), (12.0, 16.8), (20.0, 12.4)], false, true);
            poly(&[(4.0, 16.2), (12.0, 20.6), (20.0, 16.2)], false, true);
        }
        Icon::Flow => {
            poly(&[(4.4, 17.8), (8.0, 14.4), (11.8, 12.4), (15.6, 8.6), (19.8, 6.6)], false, true);
            dot(4.4, 17.8, 2.0);
            dot(12.0, 12.2, 2.2);
            dot(19.6, 6.7, 2.0);
        }
        Icon::People => {
            ring(8.2, 9.0, 3.0);
            ring(15.8, 9.6, 2.6);
            poly(&[(3.0, 19.2), (3.2, 17.0), (5.2, 14.8), (8.2, 14.0), (11.2, 14.8), (13.2, 17.0), (13.4, 19.2)], false, true);
            poly(&[(13.6, 15.6), (16.2, 14.6), (19.0, 15.4), (21.0, 17.6), (21.0, 19.2)], false, true);
        }
        Icon::Blocks => {
            rrect(4.0, 4.0, 11.0, 11.0, 1.8);
            rrect(13.0, 4.0, 20.0, 11.0, 1.8);
            rrect(8.5, 13.0, 15.5, 20.0, 1.8);
        }
        Icon::Prompt => {
            rrect(3.5, 4.5, 20.5, 19.5, 2.8);
            poly(&[(7.4, 9.0), (10.8, 12.0), (7.4, 15.0)], false, true);
            line(12.8, 15.0, 16.8, 15.0);
        }
        Icon::Activity => {
            line(3.0, 12.0, 7.0, 12.0);
            poly(&[(7.0, 12.0), (9.8, 6.5), (12.8, 17.8), (15.2, 10.2), (17.2, 12.0), (21.0, 12.0)], false, true);
        }
        Icon::Hub => {
            ring(12.0, 12.0, 8.2);
            line(12.0, 12.0, 12.0, 5.0);
            line(12.0, 12.0, 18.4, 15.4);
            line(12.0, 12.0, 5.6, 15.4);
            dot(12.0, 4.8, 2.0);
            dot(18.6, 15.6, 2.0);
            dot(5.4, 15.6, 2.0);
        }
        Icon::Weather => {
            ring(9.0, 8.8, 3.2);
            line(9.0, 2.2, 9.0, 4.1);
            line(3.1, 8.8, 5.0, 8.8);
            line(4.8, 4.6, 6.1, 5.9);
            poly(
                &[
                    (8.2, 19.2),
                    (5.8, 17.4),
                    (5.8, 15.2),
                    (7.6, 13.6),
                    (9.6, 13.8),
                    (11.2, 11.8),
                    (14.2, 11.6),
                    (16.2, 13.4),
                    (18.2, 13.8),
                    (19.4, 15.6),
                    (19.2, 17.8),
                    (17.2, 19.2),
                ],
                true,
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const SHELL_APP_KEYS: [&str; 25] = [
        "files",
        "settings",
        "monitor",
        "assistant",
        "store",
        "recovery",
        "hardware",
        "power",
        "connect",
        "network",
        "display",
        "dev",
        "gaming",
        "browser",
        "spaces",
        "skills",
        "organization",
        "builder",
        "terminal",
        "activity",
        "hub",
        "weather",
        "trash",
        "tasky",
        "calendar",
    ];

    #[test]
    fn app_icon_every_shell_app_has_an_emblem() {
        for key in SHELL_APP_KEYS {
            let emblem = app_icon(key, Icon::Window);
            assert_ne!(emblem, Icon::Window, "{key} fell back to the generic window icon");
        }
        assert_eq!(app_icon("files-tab", Icon::Window), Icon::Files);
        for key in ["home", "documents", "downloads", "pictures", "music", "apps"] {
            assert_ne!(app_icon(key, Icon::Window), Icon::Window, "desktop shortcut {key} has no emblem");
        }
    }

    #[test]
    fn app_icon_emblems_are_unique_per_app() {
        let mut seen: HashSet<Icon> = HashSet::new();
        for key in SHELL_APP_KEYS {
            let emblem = app_icon(key, Icon::Window);
            assert!(seen.insert(emblem), "{key} shares its emblem with another application: {emblem:?}");
        }
        assert_eq!(seen.len(), SHELL_APP_KEYS.len());
    }
}
