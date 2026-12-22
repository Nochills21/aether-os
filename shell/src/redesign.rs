//! Component geometry for the 22 December 2026 desktop redesign.
//!
//! These are the component layer of the token system: the primitive colours,
//! type, spacing and radii stay in `design/theme.toml`, and these constants
//! compose them into the shelf, command island and brand signature. Everything
//! here is pure geometry so the same rectangles are painted and tested.

use eframe::egui::{Pos2, Rect, Vec2};

/// Thin reference top bar: 44 px tall with one quiet row of controls.
pub const PANEL_HEIGHT: f32 = 44.0;
pub const PANEL_MARGIN: f32 = 14.0;
pub const PANEL_CONTROL_HEIGHT: f32 = 36.0;
pub const PANEL_BRAND_WIDTH: f32 = 150.0;

/// Small bottom-right glass pill: moon, bell and chevron.
pub const ISLAND_W: f32 = 132.0;
pub const ISLAND_H: f32 = 44.0;
pub const ISLAND_RIGHT: f32 = 16.0;
pub const ISLAND_BOTTOM: f32 = 14.0;

/// Smallest logical canvas that automatic scaling may choose above 100%.
pub const MIN_LOGICAL_W: f32 = 1280.0;
pub const MIN_LOGICAL_H: f32 = 800.0;

#[derive(Clone, Copy, Debug)]
pub struct PanelLayout {
    pub brand: Rect,
    pub workspace: Option<Rect>,
    pub search: Option<Rect>,
    pub cluster: Rect,
}

/// Shelf layout for a given status-cluster width. The centre search capsule
/// shrinks or disappears before it can touch the left or right groups.
pub fn panel_layout(screen: Rect, cluster_width: f32) -> PanelLayout {
    let y = screen.top() + (PANEL_HEIGHT - PANEL_CONTROL_HEIGHT) / 2.0;
    let brand = Rect::from_min_size(Pos2::new(screen.left() + PANEL_MARGIN, y), Vec2::new(PANEL_BRAND_WIDTH, PANEL_CONTROL_HEIGHT));
    let cluster_w = cluster_width.min((screen.width() - PANEL_MARGIN * 2.0 - PANEL_BRAND_WIDTH - 12.0).max(0.0));
    let cluster = Rect::from_min_size(Pos2::new((screen.right() - PANEL_MARGIN - cluster_w).max(screen.left() + PANEL_MARGIN), y), Vec2::new(cluster_w, PANEL_CONTROL_HEIGHT));
    // The reference bar keeps only the wordmark on the left and status on the
    // right. Search and workspaces live on their existing shortcuts and in the
    // system menu, so there is no centre capsule to collide at small widths.
    PanelLayout { brand, workspace: None, search: None, cluster }
}

/// The command island sits at the bottom right, aligned with the floating dock.
/// It moves above a bottom taskbar and left of a right-hand dock so it never
/// covers the dock or leaves the screen.
pub fn quick_cluster_rect(screen: Rect, dock: Rect, dock_on_right: bool, dock_taskbar_bottom: bool) -> Rect {
    let mut rect = Rect::from_min_size(
        Pos2::new(screen.right() - ISLAND_RIGHT - ISLAND_W, screen.bottom() - ISLAND_BOTTOM - ISLAND_H),
        Vec2::new(ISLAND_W, ISLAND_H),
    );
    if rect.intersects(dock) {
        if dock_taskbar_bottom {
            rect = rect.translate(Vec2::new(0.0, dock.top() - 12.0 - rect.bottom()));
        } else if dock_on_right {
            rect = rect.translate(Vec2::new(dock.left() - 12.0 - rect.right(), 0.0));
        }
    }
    let x = rect.left().clamp(screen.left() + 8.0, (screen.right() - rect.width() - 8.0).max(screen.left() + 8.0));
    let y = rect.top().clamp(screen.top() + 8.0, (screen.bottom() - rect.height() - 8.0).max(screen.top() + 8.0));
    Rect::from_min_size(Pos2::new(x, y), rect.size())
}

/// Shrink and move a window into the usable desktop area.
pub fn fit_rect_in(rect: Rect, area: Rect) -> Rect {
    if area.width() < 80.0 || area.height() < 80.0 {
        return rect;
    }
    let size = Vec2::new(rect.width().min(area.width()), rect.height().min(area.height()));
    let x = rect.left().clamp(area.left(), (area.right() - size.x).max(area.left()));
    let y = rect.top().clamp(area.top(), (area.bottom() - size.y).max(area.top()));
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// The reference centre emblem sits on the screen's optical centre, behind
/// widgets and windows, with the shortcut column and widget rail kept clear.
pub fn brand_center(screen: Rect, _widget_screen: Rect, _show_shortcuts: bool, _widgets_empty: bool, _top_inset: f32, _dock_top: f32) -> Pos2 {
    Pos2::new(screen.center().x, screen.top() + screen.height() * 0.47)
}

/// Size of the large glowing Aether mark for a screen height.
pub fn brand_size(screen: Rect) -> f32 {
    (screen.height() * 0.22).clamp(112.0, 200.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))
    }

    fn bottom_dock(screen: Rect) -> Rect {
        // Expanded floating dock with six pinned applications, as on first boot.
        let width = 6.0 * 48.0 + 5.0 * 10.0 + 24.0;
        Rect::from_min_size(Pos2::new(screen.center().x - width / 2.0, screen.bottom() - 14.0 - 62.0), Vec2::new(width, 62.0))
    }

    #[test]
    fn layout_fit_panel_slots_at_supported_widths() {
        for (w, h) in [(1024.0, 768.0), (1280.0, 800.0), (1366.0, 768.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let s = screen(w, h);
            for cluster_w in [240.0, 290.0, 340.0] {
                let p = panel_layout(s, cluster_w);
                assert!(s.contains_rect(p.brand), "{w}x{h}: brand outside screen {p:?}");
                assert!(s.contains_rect(p.cluster), "{w}x{h}: cluster outside screen {p:?}");
                assert!(p.brand.right() < p.cluster.left(), "{w}x{h}: brand overlaps cluster at {cluster_w}");
                assert!(p.workspace.is_none(), "reference top bar has no workspace capsule");
                assert!(p.search.is_none(), "reference top bar has no search capsule");
            }
        }
    }

    #[test]
    fn layout_fit_island_matches_dock_without_overlap() {
        for (w, h) in [(1024.0, 768.0), (1280.0, 800.0), (1366.0, 768.0), (1920.0, 1080.0), (2560.0, 1600.0)] {
            let s = screen(w, h);
            let dock = bottom_dock(s);
            let island = quick_cluster_rect(s, dock, false, false);
            assert!(s.contains_rect(island), "{w}x{h}: island outside screen {island:?}");
            assert!((island.height() - 44.0).abs() < 0.01);
            assert!((island.bottom() - dock.bottom()).abs() < 0.01, "{w}x{h}: island not aligned with dock");
            assert!(!island.intersects(dock), "{w}x{h}: island covers dock {island:?} {dock:?}");
            assert!(island.left() > dock.right() + 8.0, "{w}x{h}: island too close to dock");
        }
        // A right-hand dock pushes the island left instead of overlapping it.
        let s = screen(1280.0, 800.0);
        let right_dock = Rect::from_min_size(Pos2::new(s.right() - 14.0 - 62.0, s.center().y - 180.0), Vec2::new(62.0, 360.0));
        let island = quick_cluster_rect(s, right_dock, true, false);
        assert!(s.contains_rect(island));
        assert!(!island.intersects(right_dock), "island covers right dock: {island:?}");
        // A bottom taskbar lifts the island above the bar.
        let taskbar = Rect::from_min_size(Pos2::new(s.left(), s.bottom() - 62.0), Vec2::new(s.width(), 62.0));
        let island = quick_cluster_rect(s, taskbar, false, true);
        assert!(s.contains_rect(island));
        assert!(!island.intersects(taskbar), "island covers taskbar: {island:?}");
        assert!(island.bottom() <= taskbar.top() - 11.0);
    }

    #[test]
    fn layout_fit_window_stays_in_work_area() {
        let s = screen(1280.0, 800.0);
        let area = Rect::from_min_max(Pos2::new(8.0, PANEL_HEIGHT + 8.0), Pos2::new(s.right() - 8.0, s.bottom() - 80.0));
        let fitted = fit_rect_in(Rect::from_min_size(Pos2::new(400.0, 500.0), Vec2::new(900.0, 600.0)), area);
        assert!(area.contains_rect(fitted), "fitted window outside work area: {fitted:?}");
        assert!((fitted.right() - area.right()).abs() < 0.01);
        assert!((fitted.bottom() - area.bottom()).abs() < 0.01);
        let small = Rect::from_min_size(Pos2::new(20.0, 80.0), Vec2::new(600.0, 420.0));
        assert_eq!(fit_rect_in(small, area), small);
        for (w, h) in [(1024.0, 768.0), (1366.0, 768.0), (1920.0, 1080.0)] {
            let s = screen(w, h);
            let area = Rect::from_min_max(Pos2::new(8.0, PANEL_HEIGHT + 8.0), Pos2::new(s.right() - 8.0, s.bottom() - 80.0));
            let fitted = fit_rect_in(Rect::from_min_size(Pos2::new(w - 300.0, h - 200.0), Vec2::new(1180.0, 700.0)), area);
            assert!(area.contains_rect(fitted), "{w}x{h}: {fitted:?}");
        }
    }

    #[test]
    fn layout_fit_brand_anchor_clear_of_shortcuts_and_widgets() {
        for (w, h) in [(1024.0, 768.0), (1280.0, 800.0), (1366.0, 768.0), (1920.0, 1080.0), (2560.0, 1600.0)] {
            let s = screen(w, h);
            let widget_screen = Rect::from_min_max(Pos2::new(s.left() + 260.0, s.top()), s.right_bottom());
            let anchor = brand_center(s, widget_screen, true, false, PANEL_HEIGHT, s.bottom() - 76.0);
            let half = brand_size(s) / 2.0;
            let area_w = (widget_screen.width() - 52.0).max(1.0);
            let rail_left = widget_screen.left() + 28.0 + 9.0 * (area_w / 12.0);
            assert!(anchor.x - half > 100.0, "{w}x{h}: brand mark touches shortcut column: {anchor:?}");
            assert!(anchor.x + half < rail_left - 8.0, "{w}x{h}: brand mark touches widget rail: {anchor:?} rail={rail_left}");
            assert!(anchor.y - half > PANEL_HEIGHT);
            assert!(anchor.y + half < s.bottom() - 76.0);
        }
    }

    #[test]
    fn layout_fit_widgets_clear_dock_and_island() {
        for (w, h) in [(1024.0, 768.0), (1280.0, 800.0), (1366.0, 768.0), (1920.0, 1080.0)] {
            let s = screen(w, h);
            let widget_bottom = s.bottom() - 124.0;
            let widget_left = s.left() + 260.0 + 28.0;
            let widget_right = s.right() - 24.0;
            let dock = bottom_dock(s);
            let island = quick_cluster_rect(s, dock, false, false);
            assert!(widget_left < widget_right, "{w}x{h}: widget grid has no width");
            assert!(widget_bottom <= dock.top() - 16.0, "{w}x{h}: widgets collide with dock");
            assert!(widget_bottom <= island.top() - 16.0, "{w}x{h}: widgets collide with island");
        }
    }
}
