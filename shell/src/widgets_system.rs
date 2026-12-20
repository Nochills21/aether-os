//! Desktop widgets (mission 45).
//!
//! Widgets sit on a fixed cell grid and are placed, resized and removed with the
//! pointer. Each kind draws from live data the shell already owns; the layout is
//! saved so it survives a restart. Third-party widgets can arrive later through
//! the extension API because a widget is only an id, a kind and a config map.

use std::collections::BTreeMap;

pub const GRID_COLS: u32 = 12;
pub const GRID_ROWS: u32 = 8;
pub const MIN_W: u32 = 2;
pub const MIN_H: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WidgetKind {
    Clock,
    Calendar,
    Notes,
    Monitor,
    Shortcuts,
    Info,
}

impl WidgetKind {
    pub const ALL: [WidgetKind; 6] = [WidgetKind::Clock, WidgetKind::Calendar, WidgetKind::Notes, WidgetKind::Monitor, WidgetKind::Shortcuts, WidgetKind::Info];

    pub fn key(self) -> &'static str {
        match self {
            WidgetKind::Clock => "clock",
            WidgetKind::Calendar => "calendar",
            WidgetKind::Notes => "notes",
            WidgetKind::Monitor => "monitor",
            WidgetKind::Shortcuts => "shortcuts",
            WidgetKind::Info => "info",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            WidgetKind::Clock => "Clock",
            WidgetKind::Calendar => "Calendar",
            WidgetKind::Notes => "Notes",
            WidgetKind::Monitor => "System monitor",
            WidgetKind::Shortcuts => "App shortcuts",
            WidgetKind::Info => "Information",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            WidgetKind::Clock => "Time, date and the next desktop.",
            WidgetKind::Calendar => "This month with today marked.",
            WidgetKind::Notes => "A scratch note that is saved with the layout.",
            WidgetKind::Monitor => "CPU, memory and disk from the health sample.",
            WidgetKind::Shortcuts => "Four favourite applications.",
            WidgetKind::Info => "Session, desktop and theme in one line.",
        }
    }
    pub fn default_size(self) -> (u32, u32) {
        match self {
            WidgetKind::Clock => (3, 2),
            WidgetKind::Calendar => (3, 3),
            WidgetKind::Notes => (4, 3),
            WidgetKind::Monitor => (4, 2),
            WidgetKind::Shortcuts => (3, 1),
            WidgetKind::Info => (4, 1),
        }
    }
    pub fn parse(key: &str) -> Option<Self> {
        WidgetKind::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Widget {
    pub id: u64,
    pub kind: WidgetKind,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub config: BTreeMap<String, String>,
}

impl Widget {
    pub fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    fn overlaps(&self, x: u32, y: u32, w: u32, h: u32) -> bool {
        x < self.x + self.w && x + w > self.x && y < self.y + self.h && y + h > self.y
    }
}

#[derive(Clone, Debug)]
pub struct Widgets {
    items: Vec<Widget>,
    next_id: u64,
    pub editing: bool,
    pub selected: Option<u64>,
    pub notice: Option<String>,
    pub refresh_seconds: u64,
}

impl Default for Widgets {
    fn default() -> Self {
        Self::new()
    }
}

impl Widgets {
    pub fn new() -> Self {
        let mut widgets = Self { items: Vec::new(), next_id: 1, editing: false, selected: None, notice: None, refresh_seconds: 30 };
        widgets.place_default_layout();
        widgets
    }

    /// The layout the design reference shows: a column down the right edge
    /// with the clock, the calendar and the system monitor, and the desktop
    /// icons on the left. The grid is 12 columns by 8 rows.
    fn place_default_layout(&mut self) {
        self.items.clear();
        self.next_id = 1;
        self.selected = None;
        for (kind, x, y, w, h) in [
            (WidgetKind::Clock, GRID_COLS - 3, 0, 3, 2),
            (WidgetKind::Calendar, GRID_COLS - 3, 2, 3, 3),
            (WidgetKind::Monitor, GRID_COLS - 3, 5, 3, 2),
        ] {
            let id = self.next_id;
            self.next_id += 1;
            self.items.push(Widget { id, kind, x, y, w, h, config: BTreeMap::new() });
        }
    }

    pub fn items(&self) -> &[Widget] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, id: u64) -> Option<&Widget> {
        self.items.iter().find(|widget| widget.id == id)
    }

    fn free_spot(&self, w: u32, h: u32) -> Option<(u32, u32)> {
        for y in 0..=GRID_ROWS.saturating_sub(h) {
            for x in 0..=GRID_COLS.saturating_sub(w) {
                if self.items.iter().all(|widget| !widget.overlaps(x, y, w, h)) {
                    return Some((x, y));
                }
            }
        }
        None
    }

    pub fn add(&mut self, kind: WidgetKind) -> Option<u64> {
        if self.items.len() >= 12 {
            self.notice = Some("The desktop holds up to 12 widgets.".into());
            return None;
        }
        let (w, h) = kind.default_size();
        let (x, y) = match self.free_spot(w, h) {
            Some(spot) => spot,
            None => {
                self.notice = Some("No free room on the desktop for this widget.".into());
                return None;
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Widget { id, kind, x, y, w, h, config: BTreeMap::new() });
        self.selected = Some(id);
        self.notice = Some(format!("{} added.", kind.label()));
        Some(id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|widget| widget.id != id);
        if self.selected == Some(id) {
            self.selected = None;
        }
        before != self.items.len()
    }

    pub fn move_by(&mut self, id: u64, dx: i32, dy: i32) -> bool {
        let Some(widget) = self.items.iter().find(|widget| widget.id == id).cloned() else { return false };
        let x = (widget.x as i32 + dx).clamp(0, (GRID_COLS - widget.w) as i32) as u32;
        let y = (widget.y as i32 + dy).clamp(0, (GRID_ROWS - widget.h) as i32) as u32;
        if x == widget.x && y == widget.y {
            return false;
        }
        if self.items.iter().any(|other| other.id != id && other.overlaps(x, y, widget.w, widget.h)) {
            self.notice = Some("That spot is taken by another widget.".into());
            return false;
        }
        if let Some(slot) = self.items.iter_mut().find(|widget| widget.id == id) {
            slot.x = x;
            slot.y = y;
        }
        true
    }

    pub fn resize_by(&mut self, id: u64, dw: i32, dh: i32) -> bool {
        let Some(widget) = self.items.iter().find(|widget| widget.id == id).cloned() else { return false };
        let w = (widget.w as i32 + dw).clamp(MIN_W as i32, GRID_COLS as i32) as u32;
        let h = (widget.h as i32 + dh).clamp(MIN_H as i32, GRID_ROWS as i32) as u32;
        let w = w.min(GRID_COLS - widget.x).max(MIN_W);
        let h = h.min(GRID_ROWS - widget.y).max(MIN_H);
        if w == widget.w && h == widget.h {
            return false;
        }
        if self.items.iter().any(|other| other.id != id && other.overlaps(widget.x, widget.y, w, h)) {
            self.notice = Some("The widget would cover another one.".into());
            return false;
        }
        if let Some(slot) = self.items.iter_mut().find(|widget| widget.id == id) {
            slot.w = w;
            slot.h = h;
        }
        true
    }

    pub fn set_config(&mut self, id: u64, key: &str, value: &str) -> bool {
        match self.items.iter_mut().find(|widget| widget.id == id) {
            Some(widget) => {
                widget.config.insert(key.into(), value.into());
                true
            }
            None => false,
        }
    }

    pub fn reset_layout(&mut self) {
        self.place_default_layout();
    }

    /// The topmost widget at a grid point, for hit testing a drop.
    pub fn at(&self, x: u32, y: u32) -> Option<&Widget> {
        self.items.iter().rev().find(|widget| widget.contains(x, y))
    }

    /// Grid cell for a pointer position on the desktop, excluding reserved areas.
    pub fn cell_at(pos: (f32, f32), area: (f32, f32, f32, f32)) -> Option<(u32, u32)> {
        let (left, top, width, height) = area;
        if width <= 0.0 || height <= 0.0 || pos.0 < left || pos.1 < top || pos.0 >= left + width || pos.1 >= top + height {
            return None;
        }
        let x = (((pos.0 - left) / width) * GRID_COLS as f32).floor() as u32;
        let y = (((pos.1 - top) / height) * GRID_ROWS as f32).floor() as u32;
        Some((x.min(GRID_COLS - 1), y.min(GRID_ROWS - 1)))
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether widgets\n");
        for widget in &self.items {
            let config: Vec<String> = widget.config.iter().map(|(key, value)| format!("{key}={}", value.replace(';', ","))).collect();
            out.push_str(&format!(
                "{}|{}|{}|{}|{}|{}|{}\n",
                widget.id,
                widget.kind.key(),
                widget.x,
                widget.y,
                widget.w,
                widget.h,
                config.join(";")
            ));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut widgets = Widgets { items: Vec::new(), next_id: 1, editing: false, selected: None, notice: None, refresh_seconds: 30 };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 7 {
                continue;
            }
            let (Ok(id), Some(kind)) = (parts[0].parse::<u64>(), WidgetKind::parse(parts[1])) else { continue };
            let (Ok(x), Ok(y), Ok(w), Ok(h)) = (parts[2].parse::<u32>(), parts[3].parse::<u32>(), parts[4].parse::<u32>(), parts[5].parse::<u32>()) else { continue };
            let mut config = BTreeMap::new();
            for pair in parts[6].split(';').filter(|pair| !pair.is_empty()) {
                if let Some((key, value)) = pair.split_once('=') {
                    config.insert(key.into(), value.into());
                }
            }
            widgets.items.push(Widget { id, kind, x, y, w: w.clamp(MIN_W, GRID_COLS), h: h.clamp(MIN_H, GRID_ROWS), config });
            widgets.next_id = widgets.next_id.max(id + 1);
        }
        widgets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_layout_has_clock_calendar_and_monitor_on_the_right() {
        let widgets = Widgets::new();
        assert_eq!(widgets.len(), 3);
        for kind in [WidgetKind::Clock, WidgetKind::Calendar, WidgetKind::Monitor] {
            assert!(widgets.items().iter().any(|widget| widget.kind == kind), "{kind:?} is in the default layout");
        }
        assert!(widgets.items().iter().all(|widget| widget.x + widget.w <= GRID_COLS));
        // The reference's right-hand column: every default widget sits in the last three columns.
        assert!(widgets.items().iter().all(|widget| widget.x >= GRID_COLS - 3));
    }

    #[test]
    fn placement_never_overlaps_and_respects_limits() {
        let mut widgets = Widgets::new();
        for kind in [WidgetKind::Calendar, WidgetKind::Notes, WidgetKind::Monitor, WidgetKind::Shortcuts] {
            assert!(widgets.add(kind).is_some());
        }
        for a in widgets.items() {
            for b in widgets.items() {
                if a.id != b.id {
                    assert!(!a.overlaps(b.x, b.y, b.w, b.h), "{a:?} overlaps {b:?}");
                }
            }
        }
        let clock = widgets.items()[0].id;
        assert!(!widgets.move_by(clock, 100, 0), "out of range moves are clamped to the same spot or blocked");
    }

    #[test]
    fn resize_and_move_are_bounded() {
        let mut widgets = Widgets::new();
        let id = widgets.items()[0].id;
        let others: Vec<u64> = widgets.items().iter().map(|w| w.id).filter(|other| *other != id).collect();
        for other in others {
            assert!(widgets.remove(other));
        }
        // The clock starts in the right column; move it to the left edge for the test.
        assert!(widgets.move_by(id, -9, 0));
        assert!(widgets.resize_by(id, 1, 1));
        assert_eq!((widgets.get(id).unwrap().w, widgets.get(id).unwrap().h), (4, 3));
        assert!(widgets.resize_by(id, -99, -99));
        let resized = widgets.get(id).unwrap();
        assert_eq!((resized.w, resized.h), (MIN_W, MIN_H));
        assert!(!widgets.resize_by(id, -1, -1));
        assert!(widgets.move_by(id, 9, 0));
        let moved = widgets.get(id).unwrap();
        assert_eq!(moved.x, 9);
        assert!(moved.x + moved.w <= GRID_COLS);
        assert!(widgets.move_by(id, 1, 0));
        assert_eq!(widgets.get(id).unwrap().x, GRID_COLS - MIN_W);
        assert!(!widgets.move_by(id, 1, 0), "already at the edge");
    }

    #[test]
    fn removal_and_reset_work() {
        let mut widgets = Widgets::new();
        let id = widgets.items()[0].id;
        assert!(widgets.remove(id));
        assert!(widgets.get(id).is_none());
        assert_eq!(widgets.len(), 2);
        widgets.reset_layout();
        assert_eq!(widgets.len(), 3);
        assert!(widgets.editing == false);
    }

    #[test]
    fn pointer_cells_and_hit_testing() {
        let area = (100.0, 100.0, 1200.0, 800.0);
        assert_eq!(Widgets::cell_at((100.0, 100.0), area), Some((0, 0)));
        assert_eq!(Widgets::cell_at((1299.0, 899.0), area), Some((11, 7)));
        assert_eq!(Widgets::cell_at((1300.0, 900.0), area), None);
        assert_eq!(Widgets::cell_at((20.0, 20.0), area), None);
        let widgets = Widgets::new();
        let clock = &widgets.items()[0];
        assert!(widgets.at(clock.x, clock.y).is_some());
        assert!(widgets.at(GRID_COLS - 1, GRID_ROWS - 1).is_none());
    }

    #[test]
    fn layout_survives_a_round_trip() {
        let mut widgets = Widgets::new();
        let id = widgets.add(WidgetKind::Notes).unwrap();
        widgets.set_config(id, "text", "Remember the copper");
        let text = widgets.render();
        let back = Widgets::parse(&text);
        assert_eq!(back.len(), 4);
        let notes = back.items().iter().find(|widget| widget.kind == WidgetKind::Notes).unwrap();
        assert_eq!(notes.config.get("text").map(String::as_str), Some("Remember the copper"));
        assert!(back.next_id > id);
    }
}
