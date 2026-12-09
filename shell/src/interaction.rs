//! Synthetic-input acceptance tests for the Liquid Desktop.
//!
//! These do not call the command handlers directly for the behaviour under test:
//! they feed real `egui::RawInput` events (pointer moves, drags, modifier keys,
//! Escape/Enter/Tab) into the same `ShellCore::draw` the live window uses, then
//! assert on the resulting desktop and window state. Commands are used only to
//! put an app or panel on screen first; every listed interaction is then
//! exercised through input.

use std::path::PathBuf;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};

use crate::app::{Cmd, ShellCore, WindowId};
use crate::fonts;
use crate::prefs::{DockPosition, DockSize, DockStyle, Wallpaper};

pub struct RunSummary {
    pub passed: usize,
    pub failed: usize,
    pub lines: Vec<String>,
}

struct Checker {
    passed: usize,
    failed: usize,
    lines: Vec<String>,
    label: String,
}

impl Checker {
    fn new(label: String) -> Self {
        Self { passed: 0, failed: 0, lines: Vec::new(), label }
    }

    fn check(&mut self, name: &str, ok: bool, detail: String) {
        if ok {
            self.passed += 1;
            self.lines.push(format!("PASS  {} :: {}", self.label, name));
        } else {
            self.failed += 1;
            self.lines.push(format!("FAIL  {} :: {} ({detail})", self.label, name));
        }
    }

    fn eq<T: PartialEq + std::fmt::Debug>(&mut self, name: &str, actual: T, expected: T) {
        let ok = actual == expected;
        self.check(name, ok, format!("got {actual:?}, expected {expected:?}"));
    }

    fn truth(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        self.check(name, ok, detail.into());
    }
}

struct Harness {
    ctx: egui::Context,
    core: ShellCore,
    screen: Rect,
    time: f64,
}

impl Harness {
    fn new(args: &crate::Args, theme: &crate::tokens::Theme, size: (f32, f32), ppp: f32, state: PathBuf) -> Self {
        let mut args = args.clone();
        args.size = size;
        args.pixels_per_point = ppp;
        args.screen = crate::Screen::Desktop;
        args.state_path = Some(state);
        args.focus_index = None;
        let core = ShellCore::new(args, theme.clone());
        let ctx = egui::Context::default();
        fonts::install(&ctx, &theme.doc.fonts);
        ctx.set_pixels_per_point(ppp);
        Self { ctx, core, screen: Rect::from_min_size(Pos2::ZERO, Vec2::new(size.0, size.1)), time: 0.0 }
    }

    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 0.05;
        let raw = RawInput {
            screen_rect: Some(self.screen),
            time: Some(self.time),
            modifiers,
            events,
            focused: true,
            ..Default::default()
        };
        let core = &mut self.core;
        let _ = self.ctx.run(raw, |ctx| core.draw(ctx));
    }

    fn settle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(Vec::new(), Modifiers::NONE);
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(
            vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }],
            modifiers,
        );
        self.frame(
            vec![Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }],
            modifiers,
        );
    }

    fn move_to(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    }

    fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.frame(
            vec![Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }],
            Modifiers::NONE,
        );
    }

    fn click(&mut self, pos: Pos2) {
        self.move_to(pos);
        self.button(pos, PointerButton::Primary, true);
        self.button(pos, PointerButton::Primary, false);
        self.settle(1);
    }

    fn right_click(&mut self, pos: Pos2) {
        self.move_to(pos);
        self.button(pos, PointerButton::Secondary, true);
        self.button(pos, PointerButton::Secondary, false);
        self.settle(1);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.move_to(from);
        self.button(from, PointerButton::Primary, true);
        self.move_to(Pos2::new(from.x + 12.0, from.y + 4.0));
        self.move_to(Pos2::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0));
        self.move_to(to);
        self.button(to, PointerButton::Primary, false);
        self.settle(2);
    }

    /// Ask the menu code where the row is, so the test clicks exactly what a
    /// person sees. `items` stays for call-site readability; the painted list
    /// is the source of truth.
    fn click_menu_item(&mut self, index: usize, items: usize) -> bool {
        let _ = items;
        let Some(menu) = self.core.menu.as_ref() else {
            return false;
        };
        let Some(point) = crate::screens::menus::item_point(menu, self.screen, index) else {
            return false;
        };
        self.click(point);
        true
    }

    fn dock_point(&self) -> Pos2 {
        let panel = self.core.panel_height();
        let thickness = self.core.dock_thickness();
        let compact = self.core.dock_size == DockSize::Compact;
        let length = 4.0 * if compact { 38.0 } else { 48.0 } + 3.0 * if compact { 8.0 } else { 10.0 } + 2.0 * if compact { 8.0 } else { 12.0 };
        let point = match (self.core.dock_style, self.core.dock_position) {
            (DockStyle::Floating, DockPosition::Bottom) => Pos2::new(self.screen.center().x, self.screen.bottom() - 14.0 - thickness / 2.0),
            (DockStyle::Floating, DockPosition::Top) => Pos2::new(self.screen.center().x, panel + 14.0 + thickness / 2.0),
            (DockStyle::Floating, DockPosition::Left) => Pos2::new(14.0 + thickness / 2.0, self.screen.center().y),
            (DockStyle::Floating, DockPosition::Right) => Pos2::new(self.screen.right() - 14.0 - thickness / 2.0, self.screen.center().y),
            (DockStyle::Taskbar, DockPosition::Bottom) => Pos2::new(self.screen.center().x, self.screen.bottom() - thickness / 2.0),
            (DockStyle::Taskbar, DockPosition::Top) => Pos2::new(self.screen.center().x, panel + thickness / 2.0),
            (DockStyle::Taskbar, DockPosition::Left) => Pos2::new(thickness / 2.0, self.screen.center().y),
            (DockStyle::Taskbar, DockPosition::Right) => Pos2::new(self.screen.right() - thickness / 2.0, self.screen.center().y),
        };
        let _ = length;
        point
    }
}

fn state_path(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("aether-interaction-{}-{tag}.toml", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

fn ctrl(alt: bool) -> Modifiers {
    Modifiers { alt, ctrl: true, command: true, ..Default::default() }
}

fn shortcuts(args: &crate::Args, theme: &crate::tokens::Theme, size: (f32, f32), ppp: f32, c: &mut Checker) {
    let tag = format!("{}x{}@{ppp}-shortcuts", size.0 as u32, size.1 as u32);
    let mut h = Harness::new(args, theme, size, ppp, state_path(&tag));
    h.settle(2);

    h.key(Key::Num3, ctrl(false));
    c.eq("Ctrl+3 selects workspace 3", h.core.workspace, 2);
    h.key(Key::Num1, ctrl(false));
    c.eq("Ctrl+1 selects workspace 1", h.core.workspace, 0);
    h.key(Key::Num2, ctrl(false));
    c.eq("Ctrl+2 selects workspace 2", h.core.workspace, 1);
    h.key(Key::Num4, ctrl(false));
    c.eq("Ctrl+4 selects workspace 4", h.core.workspace, 3);

    h.core.handle(Cmd::Open(WindowId::Files));
    h.core.handle(Cmd::Open(WindowId::Monitor));
    h.settle(2);
    h.key(Key::T, ctrl(true));
    c.truth("Ctrl+Alt+T enables tiling", h.core.tiling, "tiling stayed off");
    let open: Vec<Rect> = h.core.windows.iter().filter(|w| w.open).map(|w| w.rect).collect();
    c.truth(
        "Ctrl+Alt+T gives tiled windows distinct columns",
        open.len() == 2 && open[0].left() < open[1].left() && (open[0].width() - open[1].width()).abs() < 1.0,
        format!("rects {open:?}"),
    );
    h.key(Key::T, ctrl(true));
    c.truth("Ctrl+Alt+T toggles tiling off", !h.core.tiling, "still tiling");

    let volume = h.core.volume;
    h.key(Key::ArrowUp, ctrl(true));
    c.truth("Ctrl+Alt+Up raises volume", h.core.volume > volume, format!("{} -> {}", volume, h.core.volume));
    c.eq("volume overlay is shown", h.core.osd.map(|(kind, _)| kind), Some(crate::app::OsdKind::Volume));
    h.key(Key::ArrowDown, ctrl(true));
    c.truth(
        "Ctrl+Alt+Down lowers volume back",
        (h.core.volume - volume).abs() < 0.001,
        format!("got {} want {}", h.core.volume, volume),
    );
    c.eq("volume overlay still shown", h.core.osd.map(|(kind, _)| kind), Some(crate::app::OsdKind::Volume));
    let brightness = h.core.brightness;
    h.key(Key::ArrowRight, ctrl(true));
    c.truth("Ctrl+Alt+Right raises brightness", h.core.brightness > brightness, "unchanged");
    let raised = h.core.brightness;
    h.key(Key::ArrowLeft, ctrl(true));
    c.truth(
        "Ctrl+Alt+Left lowers brightness back",
        (h.core.brightness - (raised - 0.06)).abs() < 0.001,
        format!("got {}", h.core.brightness),
    );
    c.eq("brightness overlay is shown", h.core.osd.map(|(kind, _)| kind), Some(crate::app::OsdKind::Brightness));

    // Open Control Center with a real click on the panel button, then Escape.
    h.click(Pos2::new(52.0, h.core.panel_height() / 2.0 + 2.0));
    c.truth("panel click opens Control Center", h.core.control_open, "control center did not open");
    h.key(Key::Escape, Modifiers::NONE);
    c.truth("Escape closes Control Center", !h.core.control_open, "still open");

    h.core.handle(Cmd::ToggleNotifications(true));
    h.settle(1);
    c.truth("notification panel opens for the test", h.core.notif_open, "not open");
    h.key(Key::Escape, Modifiers::NONE);
    c.truth("Escape closes the notification panel", !h.core.notif_open, "still open");
    h.core.handle(Cmd::ToggleCalendar(true));
    h.settle(1);
    h.key(Key::Escape, Modifiers::NONE);
    c.truth("Escape closes the calendar", !h.core.calendar_open, "still open");

    h.key(Key::L, ctrl(true));
    c.truth("Ctrl+Alt+L locks the desktop", h.core.locked, "not locked");
    h.settle(1);
    h.key(Key::Enter, Modifiers::NONE);
    c.truth("Enter unlocks the lock screen", !h.core.locked, "still locked");
}

fn alt_tab(args: &crate::Args, theme: &crate::tokens::Theme, size: (f32, f32), ppp: f32, c: &mut Checker) {
    let tag = format!("{}x{}@{ppp}-alttab", size.0 as u32, size.1 as u32);
    let mut h = Harness::new(args, theme, size, ppp, state_path(&tag));
    h.settle(2);
    h.core.handle(Cmd::Open(WindowId::Files));
    h.core.handle(Cmd::Open(WindowId::Monitor));
    h.settle(2);
    let before = h.core.active;
    c.eq("last opened window is active before Alt+Tab", before, Some(WindowId::Monitor));

    h.frame(
        vec![Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers { alt: true, ..Default::default() } }],
        Modifiers { alt: true, ..Default::default() },
    );
    c.truth("Alt+Tab opens the application switcher", h.core.switcher.is_some(), "switcher absent");
    h.frame(Vec::new(), Modifiers { alt: true, ..Default::default() });
    h.frame(Vec::new(), Modifiers::NONE);
    c.truth("releasing Alt commits and closes the switcher", h.core.switcher.is_none(), "switcher stayed open");
    c.eq("Alt+Tab focuses the other window", h.core.active, Some(WindowId::Files));
}

fn snapping(args: &crate::Args, theme: &crate::tokens::Theme, size: (f32, f32), ppp: f32, c: &mut Checker) {
    let tag = format!("{}x{}@{ppp}-snap", size.0 as u32, size.1 as u32);
    let mut h = Harness::new(args, theme, size, ppp, state_path(&tag));
    h.settle(2);
    h.core.handle(Cmd::Open(WindowId::Files));
    h.settle(3);
    let rect = h.core.windows.iter().find(|w| w.id == WindowId::Files).map(|w| w.rect).expect("files window");
    let title = Pos2::new(rect.center().x, rect.top() + 20.0);

    h.drag(title, Pos2::new(5.0, h.screen.center().y));
    let left = h.core.windows.iter().find(|w| w.id == WindowId::Files).map(|w| w.rect).expect("files");
    c.truth(
        "drag to the left edge snaps to the left half",
        (left.left() - 8.0).abs() < 1.0 && (left.width() - (h.screen.width() - 24.0) / 2.0).abs() < 1.0,
        format!("rect {left:?} screen {}", h.screen.width()),
    );

    let title = Pos2::new(left.center().x, left.top() + 20.0);
    h.drag(title, Pos2::new(h.screen.right() - 5.0, h.screen.center().y));
    let right = h.core.windows.iter().find(|w| w.id == WindowId::Files).map(|w| w.rect).expect("files");
    c.truth(
        "drag to the right edge snaps to the right half",
        (right.right() - (h.screen.right() - 8.0)).abs() < 1.0,
        format!("rect {right:?}"),
    );

    let title = Pos2::new(right.center().x, right.top() + 20.0);
    h.drag(title, Pos2::new(h.screen.center().x, h.core.panel_height() + 4.0));
    let top = h.core.windows.iter().find(|w| w.id == WindowId::Files).map(|w| (w.rect, w.maximized)).expect("files");
    c.truth(
        "drag to the top edge maximizes",
        top.1 && (top.0.left() - 8.0).abs() < 1.0,
        format!("rect {top:?}"),
    );
}

fn dock(args: &crate::Args, theme: &crate::tokens::Theme, size: (f32, f32), ppp: f32, c: &mut Checker) {
    let tag = format!("{}x{}@{ppp}-dock", size.0 as u32, size.1 as u32);
    let mut h = Harness::new(args, theme, size, ppp, state_path(&tag));
    h.settle(2);
    c.eq("dock starts bottom", h.core.dock_position, DockPosition::Bottom);
    c.eq("dock starts floating", h.core.dock_style, DockStyle::Floating);
    c.eq("dock starts expanded", h.core.dock_size, DockSize::Expanded);

    // Dock context menu, item 4 rotates position, item 5 style, item 6 size.
    for (expected, item) in [(DockPosition::Left, 4), (DockPosition::Top, 4), (DockPosition::Right, 4), (DockPosition::Bottom, 4)] {
        let point = h.dock_point();
        h.right_click(point);
        c.truth("right-click on the dock opens its context menu", h.core.menu.is_some(), format!("at {point:?}"));
        c.truth("dock menu item is reachable", h.click_menu_item(item, 11), "no menu to click");
        c.eq("dock rotates to the requested edge", h.core.dock_position, expected);
        let (rect, vertical) = h.core.dock_layout(h.screen);
        match expected {
            DockPosition::Left => c.truth(
                "dock geometry is a floating left column",
                vertical && (rect.left() - 14.0).abs() < 0.5 && rect.height() > rect.width(),
                format!("{rect:?} vertical={vertical}"),
            ),
            DockPosition::Top => c.truth(
                "dock geometry sits below the panel at the top",
                !vertical && (rect.top() - (h.core.panel_height() + 14.0)).abs() < 0.5,
                format!("{rect:?}"),
            ),
            DockPosition::Right => c.truth(
                "dock geometry is a floating right column",
                vertical && (rect.right() - (h.screen.right() - 14.0)).abs() < 0.5,
                format!("{rect:?}"),
            ),
            DockPosition::Bottom => c.truth(
                "dock geometry is a floating bottom bar",
                !vertical && (rect.bottom() - (h.screen.bottom() - 14.0)).abs() < 0.5,
                format!("{rect:?}"),
            ),
        }
    }

    let point = h.dock_point();
    h.right_click(point);
    h.click_menu_item(5, 11);
    c.eq("dock context action switches to taskbar", h.core.dock_style, DockStyle::Taskbar);
    let (taskbar, _) = h.core.dock_layout(h.screen);
    c.truth(
        "taskbar geometry spans the full screen width",
        (taskbar.width() - h.screen.width()).abs() < 0.5 && (taskbar.height() - 62.0).abs() < 0.5,
        format!("{taskbar:?}"),
    );
    let point = h.dock_point();
    h.right_click(point);
    h.click_menu_item(6, 11);
    c.eq("dock context action switches to compact", h.core.dock_size, DockSize::Compact);
    let (compact, _) = h.core.dock_layout(h.screen);
    c.truth(
        "compact taskbar is 50 px thick",
        (compact.height() - 50.0).abs() < 0.5,
        format!("{compact:?}"),
    );
    let point = h.dock_point();
    h.right_click(point);
    h.click_menu_item(5, 11);
    c.eq("dock context action returns to floating", h.core.dock_style, DockStyle::Floating);
    let (floating, _) = h.core.dock_layout(h.screen);
    c.truth(
        "floating dock is inset from the screen edge",
        (floating.bottom() - (h.screen.bottom() - 14.0)).abs() < 0.5 && floating.width() < h.screen.width(),
        format!("{floating:?}"),
    );
}

fn desktop_menu(args: &crate::Args, theme: &crate::tokens::Theme, size: (f32, f32), ppp: f32, c: &mut Checker) {
    let tag = format!("{}x{}@{ppp}-desktop-menu", size.0 as u32, size.1 as u32);
    let mut h = Harness::new(args, theme, size, ppp, state_path(&tag));
    h.settle(2);
    let start = h.core.wallpaper;
    let point = Pos2::new(100.0, h.screen.center().y);
    h.right_click(point);
    c.truth("right-click on the desktop opens the desktop menu", h.core.menu.is_some(), "no menu");
    h.click_menu_item(3, 12);
    c.truth("desktop action advances the wallpaper", h.core.wallpaper == start.next(), format!("{:?}", h.core.wallpaper));
    h.right_click(point);
    h.click_menu_item(4, 12);
    c.truth("desktop action hides the shortcut grid", !h.core.show_shortcuts, "icons still visible");
    h.right_click(point);
    h.click_menu_item(5, 12);
    c.truth("desktop action enables the clock widget", h.core.clock_widget, "widget off");
    h.right_click(point);
    h.click_menu_item(6, 12);
    c.truth("desktop action locks the desktop", h.core.locked, "not locked");
    c.eq("desktop wallpaper stayed on the chosen variant", h.core.wallpaper, Wallpaper::Dusk);

    // Unlock again and use two more menu actions, driven by the same pointer.
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(1);
    h.right_click(point);
    h.click_menu_item(0, 12);
    c.truth(
        "desktop action opens Files",
        h.core.windows.iter().any(|w| w.id == WindowId::Files && w.open),
        "Files did not open",
    );
    h.right_click(point);
    h.click_menu_item(1, 12);
    c.truth(
        "desktop action opens Settings",
        h.core.windows.iter().any(|w| w.id == WindowId::Settings && w.open),
        "Settings did not open",
    );
}

pub fn run(args: &crate::Args, theme: &crate::tokens::Theme) -> RunSummary {
    let mut results = RunSummary { passed: 0, failed: 0, lines: Vec::new() };
    for (size, ppp) in [((1280.0, 800.0), 1.0), ((1920.0, 1080.0), 1.0), ((1280.0, 800.0), 1.5)] {
        let mut c = Checker::new(format!("{}x{}@{}x", size.0 as u32, size.1 as u32, ppp));
        shortcuts(args, theme, size, ppp, &mut c);
        alt_tab(args, theme, size, ppp, &mut c);
        snapping(args, theme, size, ppp, &mut c);
        dock(args, theme, size, ppp, &mut c);
        desktop_menu(args, theme, size, ppp, &mut c);
        results.passed += c.passed;
        results.failed += c.failed;
        results.lines.extend(c.lines);
        results.lines.push(format!("RESULT {}x{}@{}x: {} passed, {} failed", size.0 as u32, size.1 as u32, ppp, c.passed, c.failed));
    }
    results.lines.push(format!("interaction: total {} passed, {} failed", results.passed, results.failed));
    results
}
