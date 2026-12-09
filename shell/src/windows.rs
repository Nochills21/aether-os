//! Advanced window management (Mission 25).
//!
//! Snapping, split layouts, focus order and z-order live here as plain
//! geometry, so the shell can paint them and the tests can measure them. A
//! window never overlaps a panel or leaves the work area, and a resize cannot
//! shrink below a readable size.

use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
    pub fn overlaps(&self, other: &Area) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }
    pub fn inset(&self, amount: f32) -> Self {
        Self::new(self.x + amount, self.y + amount, (self.w - amount * 2.0).max(1.0), (self.h - amount * 2.0).max(1.0))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

impl Zone {
    pub const ALL: [Zone; 9] = [
        Zone::Left,
        Zone::Right,
        Zone::Top,
        Zone::Bottom,
        Zone::TopLeft,
        Zone::TopRight,
        Zone::BottomLeft,
        Zone::BottomRight,
        Zone::Center,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Zone::Left => "Left half",
            Zone::Right => "Right half",
            Zone::Top => "Top half",
            Zone::Bottom => "Bottom half",
            Zone::TopLeft => "Top-left quarter",
            Zone::TopRight => "Top-right quarter",
            Zone::BottomLeft => "Bottom-left quarter",
            Zone::BottomRight => "Bottom-right quarter",
            Zone::Center => "Centre",
        }
    }
    /// The zone a window gets when it is dragged against an edge. The corners
    /// win over the edges because they are the smaller target.
    pub fn from_edge(px: f32, py: f32, work: Area) -> Option<Self> {
        if !work.contains(px, py) {
            return None;
        }
        let near_left = px < work.x + work.w * 0.08;
        let near_right = px > work.right() - work.w * 0.08;
        let near_top = py < work.y + work.h * 0.08;
        let near_bottom = py > work.bottom() - work.h * 0.08;
        match (near_left, near_right, near_top, near_bottom) {
            (true, _, true, _) => Some(Zone::TopLeft),
            (true, _, _, true) => Some(Zone::BottomLeft),
            (_, true, true, _) => Some(Zone::TopRight),
            (_, true, _, true) => Some(Zone::BottomRight),
            (true, _, _, _) => Some(Zone::Left),
            (_, true, _, _) => Some(Zone::Right),
            (_, _, true, _) => Some(Zone::Top),
            (_, _, _, true) => Some(Zone::Bottom),
            _ => None,
        }
    }
}

/// Gap between a window and the work-area edge, and between two split windows.
pub const GAP: f32 = 8.0;
pub const MIN_WIDTH: f32 = 320.0;
pub const MIN_HEIGHT: f32 = 220.0;

pub fn zone_rect(zone: Zone, work: Area, gap: f32) -> Area {
    let half_w = ((work.w - gap * 3.0) / 2.0).max(MIN_WIDTH);
    let half_h = ((work.h - gap * 3.0) / 2.0).max(MIN_HEIGHT);
    let x = work.x + gap;
    let y = work.y + gap;
    let right = work.right() - gap;
    let bottom = work.bottom() - gap;
    match zone {
        Zone::Left => Area::new(x, y, half_w, (bottom - y).max(MIN_HEIGHT)),
        Zone::Right => Area::new(right - half_w, y, half_w, (bottom - y).max(MIN_HEIGHT)),
        Zone::Top => Area::new(x, y, (right - x).max(MIN_WIDTH), half_h),
        Zone::Bottom => Area::new(x, bottom - half_h, (right - x).max(MIN_WIDTH), half_h),
        Zone::TopLeft => Area::new(x, y, half_w, half_h),
        Zone::TopRight => Area::new(right - half_w, y, half_w, half_h),
        Zone::BottomLeft => Area::new(x, bottom - half_h, half_w, half_h),
        Zone::BottomRight => Area::new(right - half_w, bottom - half_h, half_w, half_h),
        Zone::Center => Area::new(x, y, (right - x).max(MIN_WIDTH), (bottom - y).max(MIN_HEIGHT)),
    }
}

/// Split layouts a person can pick from the panel or a shortcut. `areas`
/// returns exactly `count` non-overlapping rectangles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout {
    TwoColumns,
    ThreeColumns,
    MainAndStack,
    Grid2x2,
}

impl Layout {
    pub const ALL: [Layout; 4] = [Layout::TwoColumns, Layout::ThreeColumns, Layout::MainAndStack, Layout::Grid2x2];
    pub fn label(self) -> &'static str {
        match self {
            Layout::TwoColumns => "Two columns",
            Layout::ThreeColumns => "Three columns",
            Layout::MainAndStack => "Main and stack",
            Layout::Grid2x2 => "Grid",
        }
    }
    pub fn max_windows(self) -> usize {
        match self {
            Layout::TwoColumns => 2,
            Layout::ThreeColumns => 3,
            Layout::MainAndStack => 3,
            Layout::Grid2x2 => 4,
        }
    }
    pub fn areas(self, work: Area, gap: f32) -> Vec<Area> {
        let x = work.x + gap;
        let y = work.y + gap;
        let w = (work.w - gap * 2.0).max(MIN_WIDTH);
        let h = (work.h - gap * 2.0).max(MIN_HEIGHT);
        match self {
            Layout::TwoColumns => {
                let each = ((w - gap) / 2.0).max(MIN_WIDTH);
                vec![Area::new(x, y, each, h), Area::new(x + each + gap, y, each, h)]
            }
            Layout::ThreeColumns => {
                let each = ((w - gap * 2.0) / 3.0).max(MIN_WIDTH);
                vec![
                    Area::new(x, y, each, h),
                    Area::new(x + each + gap, y, each, h),
                    Area::new(x + (each + gap) * 2.0, y, each, h),
                ]
            }
            Layout::MainAndStack => {
                let main = ((w - gap) * 0.62).max(MIN_WIDTH);
                let side = (w - main - gap).max(MIN_WIDTH);
                let top = ((h - gap) / 2.0).max(MIN_HEIGHT);
                vec![
                    Area::new(x, y, main, h),
                    Area::new(x + main + gap, y, side, top),
                    Area::new(x + main + gap, y + top + gap, side, top),
                ]
            }
            Layout::Grid2x2 => {
                let each_w = ((w - gap) / 2.0).max(MIN_WIDTH);
                let each_h = ((h - gap) / 2.0).max(MIN_HEIGHT);
                vec![
                    Area::new(x, y, each_w, each_h),
                    Area::new(x + each_w + gap, y, each_w, each_h),
                    Area::new(x, y + each_h + gap, each_w, each_h),
                    Area::new(x + each_w + gap, y + each_h + gap, each_w, each_h),
                ]
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    Corner,
}

/// Resize one window from the pointer delta. The result stays inside the work
/// area and keeps at least the minimum readable size, so a fast drag cannot
/// produce a one-pixel window or one that hides behind the panel.
pub fn resize(area: Area, edge: Edge, dx: f32, dy: f32, work: Area) -> Area {
    let mut next = area;
    match edge {
        Edge::Right => next.w = (area.w + dx).max(MIN_WIDTH),
        Edge::Left => {
            next.w = (area.w - dx).max(MIN_WIDTH);
            next.x = area.right() - next.w;
        }
        Edge::Bottom => next.h = (area.h + dy).max(MIN_HEIGHT),
        Edge::Top => {
            next.h = (area.h - dy).max(MIN_HEIGHT);
            next.y = area.bottom() - next.h;
        }
        Edge::Corner => {
            next.w = (area.w + dx).max(MIN_WIDTH);
            next.h = (area.h + dy).max(MIN_HEIGHT);
        }
    }
    clamp(next, work)
}

pub fn clamp(area: Area, work: Area) -> Area {
    let w = area.w.min(work.w.max(MIN_WIDTH));
    let h = area.h.min(work.h.max(MIN_HEIGHT));
    let x = area.x.max(work.x).min((work.right() - w).max(work.x));
    let y = area.y.max(work.y).min((work.bottom() - h).max(work.y));
    Area::new(x, y, w, h)
}

/// Drawing and focus order. The last entry is on top.
#[derive(Clone, Debug, Default)]
pub struct Manager {
    pub order: Vec<String>,
    pub minimized: HashSet<String>,
    pub focused: Option<String>,
}

impl Manager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, id: &str) {
        if !self.order.iter().any(|value| value == id) {
            self.order.push(id.to_string());
        }
        self.minimized.remove(id);
        self.focus(id);
    }

    pub fn close(&mut self, id: &str) {
        self.order.retain(|value| value != id);
        self.minimized.remove(id);
        if self.focused.as_deref() == Some(id) {
            self.focused = self.order.last().cloned();
        }
    }

    /// Raise a window to the top of the stack and give it keyboard focus.
    pub fn focus(&mut self, id: &str) -> bool {
        let Some(index) = self.order.iter().position(|value| value == id) else { return false };
        let value = self.order.remove(index);
        self.order.push(value);
        self.minimized.remove(id);
        self.focused = Some(id.to_string());
        true
    }

    pub fn minimize(&mut self, id: &str) -> bool {
        if !self.order.iter().any(|value| value == id) {
            return false;
        }
        self.minimized.insert(id.to_string());
        if self.focused.as_deref() == Some(id) {
            self.focused = self.visible().last().map(|value| value.to_string());
        }
        true
    }

    pub fn restore(&mut self, id: &str) -> bool {
        let known = self.order.iter().any(|value| value == id);
        self.minimized.remove(id);
        known
    }

    pub fn is_minimized(&self, id: &str) -> bool {
        self.minimized.contains(id)
    }

    pub fn visible(&self) -> Vec<&String> {
        self.order.iter().filter(|id| !self.minimized.contains(*id)).collect()
    }

    /// Alt+Tab order: the most recently focused window is first, the current
    /// window is last, so one press moves to the other window.
    pub fn cycle(&self, step: i32) -> Option<&String> {
        let visible = self.visible();
        if visible.is_empty() {
            return None;
        }
        let current = self
            .focused
            .as_ref()
            .and_then(|id| visible.iter().position(|value| *value == id))
            .unwrap_or(0);
        let next = (current as i32 + step).rem_euclid(visible.len() as i32) as usize;
        visible.get(next).copied()
    }

    /// Drop ids the shell no longer draws, e.g. after a session restore that
    /// skipped an application.
    pub fn retain_known(&mut self, known: &[String]) {
        self.order.retain(|id| known.contains(id));
        self.minimized.retain(|id| known.contains(id));
        if self.focused.as_ref().is_some_and(|id| !known.contains(id)) {
            self.focused = self.order.last().cloned();
        }
    }
}

/// Work area from the viewport and the panel, dock and window gaps.
pub fn work_area(screen: Area, panel: f32, dock_left: f32, dock_right: f32) -> Area {
    Area::new(
        screen.x + dock_left,
        screen.y + panel,
        (screen.w - dock_left - dock_right).max(MIN_WIDTH),
        (screen.h - panel).max(MIN_HEIGHT),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> Area {
        Area::new(0.0, 40.0, 1280.0, 760.0)
    }

    #[test]
    fn halves_cover_the_work_area_without_overlap() {
        let left = zone_rect(Zone::Left, work(), GAP);
        let right = zone_rect(Zone::Right, work(), GAP);
        assert!(!left.overlaps(&right));
        assert!((right.right() - (work().right() - GAP)).abs() < 0.01);
    }

    #[test]
    fn layouts_do_not_overlap() {
        for layout in Layout::ALL {
            let areas = layout.areas(work(), GAP);
            assert_eq!(areas.len(), layout.max_windows());
            for (index, area) in areas.iter().enumerate() {
                assert!(area.w >= MIN_WIDTH && area.h >= MIN_HEIGHT);
                for other in areas.iter().skip(index + 1) {
                    assert!(!area.overlaps(other), "{} overlaps", layout.label());
                }
            }
        }
    }

    #[test]
    fn focus_moves_to_the_top() {
        let mut manager = Manager::new();
        manager.open("files");
        manager.open("settings");
        manager.focus("files");
        assert_eq!(manager.order.last().map(String::as_str), Some("files"));
        assert_eq!(manager.focused.as_deref(), Some("files"));
    }
}
