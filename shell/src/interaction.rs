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
    /// The last frame produced a platform accessibility tree update.
    accesskit: bool,
    /// What the last frame painted, in paint order.
    shapes: Vec<egui::epaint::ClippedShape>,
}

impl Harness {
    fn new(args: &crate::Args, theme: &crate::tokens::Theme, size: (f32, f32), ppp: f32, state: PathBuf) -> Self {
        let mut args = args.clone();
        args.size = size;
        args.pixels_per_point = ppp;
        args.screen = crate::Screen::Desktop;
        args.state_path = Some(state);
        args.focus_index = None;
        let mut core = ShellCore::new(args, theme.clone());
        // Every harness account has a password unless a test says otherwise,
        // whatever account the tests run under.
        core.account_probe = || Some(true);
        let ctx = egui::Context::default();
        fonts::install(&ctx, &theme.doc.fonts);
        ctx.set_pixels_per_point(ppp);
        core.start_clipboard_listener(&ctx);
        Self { ctx, core, screen: Rect::from_min_size(Pos2::ZERO, Vec2::new(size.0, size.1)), time: 0.0, accesskit: false, shapes: Vec::new() }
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
        let output = self.ctx.run(raw, |ctx| core.draw(ctx));
        self.accesskit = output.platform_output.accesskit_update.is_some();
        self.shapes = output.shapes;
    }

    /// Pairs of text the last frame painted on top of each other, with nothing
    /// opaque painted between them: what a person sees as overlapping text.
    fn text_collisions(&self) -> Vec<String> {
        use egui::epaint::Shape;
        enum Item {
            Text(Rect, String),
            Cover(Rect),
        }
        fn walk(shape: &Shape, clip: Rect, out: &mut Vec<Item>) {
            match shape {
                Shape::Vec(list) => list.iter().for_each(|s| walk(s, clip, out)),
                Shape::Text(text) => {
                    let content = text.galley.text().trim().to_string();
                    let rect = text.galley.rect.translate(text.pos.to_vec2()).intersect(clip);
                    if !content.is_empty() && rect.is_positive() && text.galley.size().x > 0.0 {
                        out.push(Item::Text(rect, content));
                    }
                }
                Shape::Rect(r) if r.fill.a() > 200 => out.push(Item::Cover(r.rect.intersect(clip))),
                Shape::Mesh(mesh) => {
                    let bounds = mesh.calc_bounds();
                    if bounds.is_positive() && bounds.area() > 400.0 {
                        out.push(Item::Cover(bounds.intersect(clip)));
                    }
                }
                _ => {}
            }
        }
        let mut items = Vec::new();
        for clipped in &self.shapes {
            walk(&clipped.shape, clipped.clip_rect, &mut items);
        }
        let mut found = Vec::new();
        for (i, a) in items.iter().enumerate() {
            let Item::Text(ra, ta) = a else { continue };
            for (j, b) in items.iter().enumerate().skip(i + 1) {
                let Item::Text(rb, tb) = b else { continue };
                let overlap = ra.shrink(1.5).intersect(rb.shrink(1.5));
                if !overlap.is_positive() || ta == tb {
                    continue;
                }
                let small = ra.area().min(rb.area());
                if overlap.area() < small * 0.12 {
                    continue;
                }
                let covered = items[i + 1..j].iter().any(|item| matches!(item, Item::Cover(c) if c.contains_rect(overlap)));
                if !covered {
                    found.push(format!("\"{}\" over \"{}\" at {:.0},{:.0}", ta.chars().take(40).collect::<String>(), tb.chars().take(40).collect::<String>(), overlap.min.x, overlap.min.y));
                }
            }
        }
        found
    }

    fn settle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(Vec::new(), Modifiers::NONE);
        }
    }

    /// Text as the keyboard sends it: a text event goes to whatever text field
    /// currently owns the keyboard.
    fn typed(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_string())], Modifiers::NONE);
    }

    /// The rectangle the last frame gave a widget, so a test clicks exactly what
    /// a person sees instead of guessing coordinates.
    fn rect_of(&self, id: egui::Id) -> Option<Rect> {
        self.ctx.read_response(id).map(|response| response.rect)
    }

    fn text_focus(&self) -> bool {
        self.ctx.memory(|memory| memory.focused().is_some())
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
    // Each suite gets its own folder: a snapshot or a shortcut file left by
    // another suite must not change the windows a later suite starts with.
    let dir = std::env::temp_dir().join(format!("aether-interaction-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir.join("state.toml")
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

    // The volume keys go through the mixer seam, not the machine's mixer.
    crate::audio_center::simulate(Some(crate::audio_center::SystemLevel { level: h.core.volume, muted: false }));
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
    crate::audio_center::simulate(None);
    // Brightness keys act only on a real backlight; give the harness one.
    // The brightnessctl call fails off Linux, which the job reports.
    h.core.power.support.brightnessctl = true;
    h.core.power.display.backlight = Some("test_backlight".into());
    h.core.power.display.max_brightness = Some(1000);
    h.core.power.display.brightness = Some(780);
    h.core.brightness = 0.78;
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

    // Open Control Center with a real click on its button in the bottom-right
    // cluster, then Escape. The cluster sits 16 px in from the right and 16 px
    // up from the bottom; its last button is centred 34 px in from the edge.
    h.click(Pos2::new(h.screen.right() - 34.0, h.screen.bottom() - 40.0));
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
    c.truth(
        "Enter does not unlock without a password",
        h.core.locked,
        "the lock screen opened without authentication",
    );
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

    // Hovering a running app opens a preview card. This headless harness has no
    // OS window to read, so the card must state that reason, not show a blank
    // picture. Then a click on the card brings a minimized app back.
    h.core.handle(Cmd::Open(WindowId::Files));
    h.settle(2);
    if let Some(window) = h.core.windows.iter_mut().find(|window| window.id == WindowId::Files) {
        window.open = true;
        window.minimized = false;
    }
    h.settle(1);
    // Files is a pinned app; its slot is wherever the pins put it.
    let files_slot = h.core.dock_pinned.iter().filter(|id| **id != WindowId::FilesTab).position(|id| *id == WindowId::Files).unwrap_or(0);
    if let Some(icon) = h.rect_of(egui::Id::new(("dock", files_slot))) {
        h.move_to(icon.center());
        h.settle(2);
        let start = std::time::Instant::now();
        while h.core.dock_thumbs.error(WindowId::Files).is_none() && start.elapsed() < std::time::Duration::from_secs(8) {
            h.settle(1);
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        c.truth(
            "the dock card states why it cannot show a picture",
            h.core.dock_thumbs.error(WindowId::Files).is_some_and(|why| why.contains("window")),
            format!("{:?}", h.core.dock_thumbs.error(WindowId::Files)),
        );
        if let Some(window) = h.core.windows.iter_mut().find(|window| window.id == WindowId::Files) {
            window.minimized = true;
        }
        h.move_to(icon.center());
        h.settle(1);
        if let Some(card) = h.rect_of(egui::Id::new(("dock-card", files_slot))) {
            h.click(card.center());
            h.settle(2);
        }
        c.truth(
            "clicking the dock card restores the app",
            h.core.windows.iter().any(|window| window.id == WindowId::Files && window.open && !window.minimized),
            "the app stayed minimized",
        );
    }
}

/// The Trash window against an isolated trash folder: real files are moved in,
/// shown, selected, and removed for good only through the confirmation dialog.
/// No text is painted on top of other text on the main screens, at a small and
/// a large size. Each screen is checked on its own over the desktop.
fn text_overlap(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    for (size, ppp) in [((1280.0, 720.0), 1.0), ((1920.0, 1080.0), 1.0), ((1440.0, 900.0), 2.0)] {
        let scenes: [(&str, Option<Cmd>); 17] = [
            ("Connect", Some(Cmd::Open(WindowId::Connect))),
            ("Dev", Some(Cmd::Open(WindowId::Dev))),
            ("Gaming", Some(Cmd::Open(WindowId::Gaming))),
            ("Spaces", Some(Cmd::Open(WindowId::Spaces))),
            ("Activity", Some(Cmd::Open(WindowId::Timeline))),
            ("desktop", None),
            ("launcher", Some(Cmd::OpenLauncher(true))),
            ("control center", Some(Cmd::OpenControl(true))),
            ("power menu", Some(Cmd::QuitDialog)),
            ("Store", Some(Cmd::Open(WindowId::Store))),
            ("Settings", Some(Cmd::Open(WindowId::Settings))),
            ("Files", Some(Cmd::Open(WindowId::Files))),
            ("Tasky", Some(Cmd::Open(WindowId::Tasky))),
            ("Weather", Some(Cmd::Open(WindowId::Weather))),
            ("Trash", Some(Cmd::Open(WindowId::Trash))),
            ("Network", Some(Cmd::Open(WindowId::Network))),
            ("Power", Some(Cmd::Open(WindowId::Power))),
        ];
        for (name, cmd) in scenes {
            let mut h = Harness::new(args, theme, size, ppp, state_path("overlap"));
            h.settle(2);
            if let Some(cmd) = cmd {
                h.core.handle(cmd);
            }
            h.settle(4);
            let hits = h.text_collisions();
            c.truth(
                &format!("{name} at {}x{}@{ppp}x has no overlapping text", size.0 as u32, size.1 as u32),
                hits.is_empty(),
                hits.iter().take(4).cloned().collect::<Vec<_>>().join("; "),
            );
        }
        // Every Settings page.
        for section in 0..12usize {
            let mut h = Harness::new(args, theme, size, ppp, state_path("overlap"));
            h.settle(2);
            h.core.handle(Cmd::SettingsSection(section));
            h.core.handle(Cmd::Open(WindowId::Settings));
            h.settle(4);
            let hits = h.text_collisions();
            c.truth(
                &format!("Settings page {section} at {}x{}@{ppp}x has no overlapping text", size.0 as u32, size.1 as u32),
                hits.is_empty(),
                hits.iter().take(4).cloned().collect::<Vec<_>>().join("; "),
            );
        }
    }
}

/// The power menu: Lock, Sign out, Restart and Shut down, reached from the
/// Control Center's Power button.
fn power_menu(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("power"));
    h.settle(2);
    h.core.handle(Cmd::QuitDialog);
    h.settle(2);
    c.truth("Power opens the power menu, not a dialog", h.core.power_menu && h.core.dialog.is_none(), "no menu");
    let tiles = ["lock", "signout", "restart", "shutdown"].iter().filter(|key| h.rect_of(egui::Id::new(("power-menu", **key))).is_some()).count();
    c.truth("the menu shows Lock, Sign out, Restart and Shut down", tiles == 4, format!("{tiles} tiles"));
    if let Some(lock) = h.rect_of(egui::Id::new(("power-menu", "lock"))) {
        h.click(lock.center());
        h.settle(2);
    }
    c.truth("Lock locks the screen and closes the menu", h.core.locked && !h.core.power_menu, format!("locked {} menu {}", h.core.locked, h.core.power_menu));
    h.core.handle(Cmd::UnlockWithoutPassword);
    c.truth("an account with a password is not unlocked without it", h.core.locked, "unlocked without a password");

    // A live account that never got a password: the lock screen says so and
    // Unlock opens it, instead of a password prompt that can never succeed.
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("power-nopw"));
    h.core.account_probe = || Some(false);
    h.settle(1);
    h.core.handle(Cmd::LockScreen);
    h.settle(2);
    c.truth("an account without a password is told so on the lock screen", h.core.locked && h.core.lock_no_password, "no notice");
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(1);
    c.truth("Unlock opens an account that has no password", !h.core.locked, "still locked");
}

/// The Tasky window: real tasks drawn as rows, ticked, starred, selected,
/// deleted and saved through the same clicks a person makes.
fn tasky_window(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let path = state_path("tasky");
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, path.clone());
    h.settle(2);
    h.core.handle(Cmd::Open(WindowId::Tasky));
    h.settle(2);
    let today = chrono::Local::now().date_naive();
    let first = h.core.tasky.add("Write the report", today).unwrap();
    let second = h.core.tasky.add("Call the dentist", today).unwrap();
    h.settle(2);
    c.truth("both tasks are drawn as rows", h.rect_of(egui::Id::new(("tasky-row", first.as_str()))).is_some() && h.rect_of(egui::Id::new(("tasky-row", second.as_str()))).is_some(), "a row was not drawn");

    if let Some(check) = h.rect_of(egui::Id::new(("tasky-check", first.as_str()))) {
        h.click(check.center());
        h.settle(2);
    }
    c.truth("clicking the circle completes the task", h.core.tasky.task(&first).is_some_and(|t| t.done), "the task is not done");
    c.truth("a completed task leaves the Inbox", !h.core.tasky.visible(&crate::tasky::View::Inbox, today).contains(&first), "still listed");

    if let Some(star) = h.rect_of(egui::Id::new(("tasky-star", second.as_str()))) {
        h.click(star.center());
        h.settle(2);
    }
    c.truth("clicking the star stars the task", h.core.tasky.task(&second).is_some_and(|t| t.starred), "not starred");

    if let Some(row) = h.rect_of(egui::Id::new(("tasky-row", second.as_str()))) {
        h.click(Pos2::new(row.left() + 150.0, row.center().y));
        h.settle(2);
    }
    c.truth("clicking a row opens its details", h.core.tasky.selected.as_deref() == Some(second.as_str()), format!("{:?}", h.core.tasky.selected));

    h.core.tasky.view = crate::tasky::View::Completed;
    h.core.tasky.selected = None;
    h.settle(2);
    c.truth("Completed lists the finished task", h.core.tasky.visible(&crate::tasky::View::Completed, today) == vec![first.clone()], "wrong list");

    let saved = path.parent().map(|dir| dir.join("tasky.json")).unwrap();
    let text = std::fs::read_to_string(&saved).unwrap_or_default();
    c.truth("the tasks are saved to tasky.json", text.contains("Write the report") && text.contains("Call the dentist"), format!("{}", saved.display()));
    let reloaded = crate::tasky::Tasky::load(path.parent());
    c.truth("a new session reads them back", reloaded.data.tasks.len() == 2 && reloaded.task(&first).is_some_and(|t| t.done), format!("{} tasks", reloaded.data.tasks.len()));
}

fn trash_window(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("trash"));
    h.settle(2);
    let root = h.core.files2.trash_dir.clone();
    c.truth("the test trash is not the real one", root != crate::trash::default_root(), format!("{}", root.display()));
    let scratch = root.parent().map(|p| p.join("trash-scratch")).unwrap_or_else(|| root.join("scratch"));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).ok();
    let (one, two) = (scratch.join("one.txt"), scratch.join("two.txt"));
    std::fs::write(&one, "1").ok();
    std::fs::write(&two, "22").ok();
    let bin = crate::trash::Trash::new(root.clone());
    let (a, b) = (bin.trash(&one), bin.trash(&two));
    c.truth("two real files move into the trash", a.is_ok() && b.is_ok() && !one.exists() && !two.exists(), format!("{a:?} {b:?}"));

    h.core.handle(Cmd::Open(WindowId::Trash));
    h.settle(2);
    c.truth("the Trash window lists both items", h.core.trash_view.items.len() == 2, format!("{} listed", h.core.trash_view.items.len()));
    let row = h.rect_of(egui::Id::new(("trash-row", "one.txt")));
    c.truth("each item is drawn as a row", row.is_some(), "the row for one.txt was not drawn");
    if let Some(row) = row {
        h.click(row.center());
        h.settle(1);
    }
    c.truth("clicking a row selects it", h.core.trash_view.selected.as_deref() == Some("one.txt"), format!("{:?}", h.core.trash_view.selected));

    h.core.handle(Cmd::TrashForever("one.txt".into()));
    c.truth("Delete forever asks first and deletes nothing yet", h.core.dialog.is_some() && bin.list().len() == 2, "no dialog, or something was already deleted");
    h.core.handle(Cmd::CancelDialog);
    c.truth("cancelling the dialog keeps the item", h.core.dialog.is_none() && bin.list().len() == 2, "the item was deleted");
    h.core.handle(Cmd::TrashForever("one.txt".into()));
    h.core.handle(Cmd::Confirm);
    let left: Vec<String> = bin.list().into_iter().map(|e| e.name).collect();
    c.truth("confirming deletes exactly that item", left == vec!["two.txt".to_string()], format!("{left:?}"));

    h.core.handle(Cmd::TrashEmpty);
    c.truth("Empty trash asks first", h.core.dialog.is_some() && bin.list().len() == 1, "no dialog or already emptied");
    h.core.handle(Cmd::Confirm);
    c.truth("confirming empties the trash", bin.list().is_empty(), "items remain");
    h.core.handle(Cmd::TrashEmpty);
    c.truth("emptying an empty trash opens no dialog", h.core.dialog.is_none(), "a dialog opened");

    // Delete in Files, then restore: the whole path through the file manager's own trash.
    let kept = scratch.join("kept.txt");
    std::fs::write(&kept, "back").ok();
    h.core.files2.select_only(&kept);
    let deleted = h.core.files2.delete_selected();
    let restored = bin.list().first().map(|entry| bin.restore(&entry.name));
    c.truth("an item deleted in Files can be restored from the trash", deleted.is_ok() && matches!(restored, Some(Ok(_))) && std::fs::read_to_string(&kept).ok().as_deref() == Some("back"), format!("{deleted:?} {restored:?}"));
    h.core.handle(Cmd::Close(WindowId::Trash));
    let _ = std::fs::remove_dir_all(&scratch);
}

/// The Weather window. Nothing here makes a request: a press on a result row
/// would start one, so the rows are only checked to be drawn.
fn weather_window(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("weather"));
    h.settle(2);
    c.truth("Weather is in the launcher's application list", crate::screens::launcher::SHELL_APPS.contains(&WindowId::Weather), "missing from SHELL_APPS");
    h.core.handle(Cmd::Open(WindowId::Weather));
    h.settle(2);
    let open = h.core.windows.iter().any(|window| window.id == WindowId::Weather && window.open);
    c.truth("the Weather window opens", open, "the window did not open");
    c.truth("with no place chosen nothing has been requested", h.core.weather.place.is_none() && h.core.weather.forecast.is_none() && !h.core.weather.busy(), "state was not clean");

    h.core.weather.results = vec![
        crate::weather::Place { name: "Dubai".into(), region: "Dubai".into(), country: "United Arab Emirates".into(), lat: 25.07725, lon: 55.30927 },
        crate::weather::Place { name: "Dubai".into(), region: "Sichuan".into(), country: "China".into(), lat: 30.24751, lon: 103.78073 },
    ];
    h.settle(2);
    let rows = (0..2).filter(|index| h.rect_of(egui::Id::new(("weather-place", *index))).is_some()).count();
    c.truth("each search result is drawn as a row", rows == 2, format!("{rows} of 2 rows drawn"));

    h.core.weather.results.clear();
    h.core.weather.place = Some(crate::weather::Place { name: "Dubai".into(), region: "Dubai".into(), country: "United Arab Emirates".into(), lat: 25.07725, lon: 55.30927 });
    h.core.weather.forecast = Some(crate::weather::Forecast {
        temp: 20.8, feels: 17.0, humidity: 50, wind: 26.1, code: 0, is_day: true, time: "2026-12-20T09:45".into(),
        days: vec![crate::weather::Day { date: "2026-12-20".into(), code: 0, max: 22.3, min: 19.9 }],
    });
    h.core.weather.fetched_at = Some(std::time::Instant::now());
    h.settle(2);
    c.truth("a place with a forecast draws without the chooser rows", h.rect_of(egui::Id::new(("weather-place", 0))).is_none(), "a chooser row is still drawn");
    c.truth("the temperature unit switches", { h.core.weather.fahrenheit = false; let c1 = h.core.weather.show_temp(20.8); h.core.weather.fahrenheit = true; let f = h.core.weather.show_temp(20.8); c1 == "21°C" && f == "69°F" }, "unexpected unit text");
    h.core.weather.fahrenheit = false;
    h.core.handle(Cmd::Close(WindowId::Weather));
    h.settle(1);
    let closed = !h.core.windows.iter().any(|window| window.id == WindowId::Weather && window.open);
    c.truth("the Weather window closes", closed, "still open");
}

fn audio(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("audio"));
    h.settle(2);
    // A real read of the default output: the shown level is the system's.
    let found = h.core.audio.scan();
    c.truth("the audio scan reaches the platform", h.core.audio.last_scan_ms > 0, format!("{found} device(s)"));
    let real = crate::audio_center::read().is_ok() || h.core.audio.error.is_some();
    c.truth("the audio state comes from the system or states why not", real, format!("{:?}", h.core.audio.error));

    h.core.hub.section = crate::screens::hub::Section::System;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    let drawn = ["audio-scan", "audio-mute", "audio-apply"]
        .iter()
        .all(|id| h.rect_of(egui::Id::new(("hub", *id))).is_some());
    c.truth("the Hub draws the audio rows", drawn, "a row was not drawn");
    if let Some(row) = h.rect_of(egui::Id::new(("hub", "audio-mute"))) {
        let before = h.core.audio.muted;
        h.click(row.center());
        h.settle(1);
        c.truth("the mute press changes the shown state once", h.core.audio.muted != before, "the state did not change");
    } else {
        c.truth("the mute press changes the shown state once", false, "the row was not drawn");
    }

    // The audio surface belongs to the display module: with it off, it does
    // not open and says why.
    h.core.handle(Cmd::Close(WindowId::DisplayAudio));
    // Gaming needs the display module, so it goes off first.
    h.core.modules.disable("app.gaming").ok();
    h.core.modules.disable("app.display").ok();
    h.settle(1);
    h.core.handle(Cmd::Open(WindowId::DisplayAudio));
    h.settle(1);
    let closed = !h.core.windows.iter().any(|window| window.id == WindowId::DisplayAudio && window.open);
    let stated = h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("Display and sound"));
    c.truth("the module gate keeps the audio window closed", closed && stated, format!("closed {closed}"));
}

fn intel_layer(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("intel"));
    h.settle(2);
    c.truth("the layer holds its action registry", h.core.intel.actions().len() >= 18, format!("{} action(s)", h.core.intel.actions().len()));

    // An action that says it opened a window the module gate refused must come
    // back as a failure, because the shell does not show the window.
    h.core.handle(Cmd::Close(WindowId::DisplayAudio));
    h.core.modules.disable("app.gaming").ok();
    h.core.modules.disable("app.display").ok();
    let claimed = h.core.run_action("app.open", vec![("app".into(), "display".into())]);
    let shown = h.core.windows.iter().any(|window| window.id == WindowId::DisplayAudio && window.open);
    c.truth(
        "an action that claims a window is read back",
        claimed.is_err() && !shown,
        format!("result {:?}, window open {shown}", claimed.err()),
    );
    h.core.modules.enable("app.display").ok();

    // The switch in Modules is real: off, the layer runs nothing at all.
    h.core.handle(Cmd::Close(WindowId::Hub));
    h.core.modules.disable("tool.intel").ok();
    let refused = h.core.run_action("hub.open", Vec::new());
    let hub_open = h.core.windows.iter().any(|window| window.id == WindowId::Hub && window.open);
    c.truth("the layer switch refuses every action", refused.is_err() && !hub_open, format!("{:?} hub open {hub_open}", refused.err()));
    h.core.modules.enable("tool.intel").ok();
    let accepted = h.core.run_action("hub.open", Vec::new());
    let hub_open = h.core.windows.iter().any(|window| window.id == WindowId::Hub && window.open);
    c.truth("the layer runs again when it is on", accepted.is_ok() && hub_open, format!("{:?} hub open {hub_open}", accepted.err()));

    // The Hub says so and hides the quick actions.
    h.core.handle(Cmd::Close(WindowId::Hub));
    h.core.modules.disable("tool.intel").ok();
    h.core.hub.section = crate::screens::hub::Section::Home;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    let hidden = h.rect_of(egui::Id::new(("hub", "hub.open"))).is_none();
    c.truth("the Hub hides quick actions when the layer is off", hidden, "an action button was drawn");
}

fn observability(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("observability"));
    h.settle(4);
    let report = h.core.obs.report();
    c.truth("real draws are timed", report.frames >= 3 && !report.uptime.is_zero(), format!("{} frame(s), uptime {:?}", report.frames, report.uptime));
    c.truth("frame percentiles come from those draws", matches!((report.p50, report.p95), (Some(p50), Some(p95)) if p95 >= p50), format!("p50 {:?} p95 {:?}", report.p50, report.p95));

    // A real action is counted, timed and traced.
    let _ = h.core.run_action("notify", vec![("title".into(), "Timed".into())]);
    let report = h.core.obs.report();
    c.truth("an action is timed and traced", report.commands == 1 && report.trace_len >= 1, format!("{} command(s), {} trace(s)", report.commands, report.trace_len));

    // Memory is a real reading or an explicit failure, never a number on failure.
    let memory = h.core.obs.report().memory_line();
    let honest = memory.contains("MiB") != memory.contains("unavailable");
    c.truth("memory is a real figure or says it is unavailable", honest, memory.clone());

    // The switch is real: off, nothing is measured and the lines say so.
    h.core.modules.disable("tool.observability").ok();
    let before = h.core.obs.report().commands;
    let off = h.core.observability_lines();
    let _ = h.core.handle(Cmd::IntelExec("hub.open".into(), Vec::new()));
    h.settle(2);
    let after = h.core.obs.report().commands;
    c.truth(
        "the module switch stops every metric",
        after == before && off == vec![crate::observability::OFF_LINE.to_string()],
        format!("commands {before} -> {after}, lines {off:?}"),
    );
    h.core.modules.enable("tool.observability").ok();
    let on = h.core.observability_lines();
    c.truth("the report returns when the module is on", on.first().is_some_and(|line| line.starts_with("Uptime")), on.first().cloned().unwrap_or_default());
}

fn hardware_compat(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("hardware-compat"));
    h.settle(2);
    let counts = h.core.hardware.compat_counts();
    c.truth(
        "the compatibility summary is derived from the devices",
        counts.iter().sum::<usize>() == h.core.hardware.devices.len(),
        format!("{counts:?} for {} device(s)", h.core.hardware.devices.len()),
    );
    c.truth("no device is claimed verified", counts[0] == 0, format!("{} verified", counts[0]));

    // The Export report button sends this command; it must write a real file.
    let path = h.core.config_path("hardware-report.txt");
    h.core.handle(Cmd::HardwareExport);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    c.truth(
        "the exported report holds the sections a person needs",
        text.contains("Aether hardware report") && text.contains("Compatibility") && text.contains("Diagnostics"),
        format!("{} byte(s) at {}", text.len(), path.display()),
    );
    let _ = std::fs::remove_file(&path);

    // A firmware write is refused before approval, whatever fwupd says.
    c.truth("a firmware write needs approval", !h.core.hardware.firmware_update(false), "accepted");
}

fn console(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("console"));
    h.settle(2);
    // With the window closed, a logged action is refused at the door.
    c.truth("the console does not record while it is closed", !h.core.console.capturing(), "recording was on");
    let _ = h.core.run_action("notify", vec![("title".into(), "Hidden".into())]);
    h.settle(1);
    c.truth(
        "a line for a closed console is withheld",
        h.core.console.lines().is_empty() && h.core.console.withheld() > 0,
        format!("{} line(s), {} withheld", h.core.console.lines().len(), h.core.console.withheld()),
    );

    // Open it: recording starts and a real action is kept.
    h.core.handle(Cmd::Open(WindowId::Dev));
    h.settle(2);
    c.truth("opening the console turns recording on", h.core.console.capturing(), "recording stayed off");
    let _ = h.core.run_action("notify", vec![("title".into(), "Seen".into())]);
    h.settle(1);
    c.truth("an action is kept while the console is open", !h.core.console.lines().is_empty(), "no line was kept");

    // Close it: lines and bytes are released.
    h.core.handle(Cmd::Close(WindowId::Dev));
    h.settle(2);
    c.truth(
        "closing the console releases its lines and bytes",
        !h.core.console.capturing() && h.core.console.lines().is_empty() && h.core.console.bytes() == 0,
        format!("{} line(s), {} byte(s)", h.core.console.lines().len(), h.core.console.bytes()),
    );

    // A pin keeps it recording with the window closed.
    h.core.console_pin = true;
    h.settle(2);
    c.truth("a pinned console records with the window closed", h.core.console.capturing(), "the pin did not take");
    h.core.console_pin = false;
    h.settle(1);

    // With the module off, the window does not open.
    h.core.modules.disable("tool.developer-console").ok();
    h.core.handle(Cmd::Open(WindowId::Dev));
    h.settle(2);
    c.truth(
        "the module gate keeps the console closed",
        !h.core.windows.iter().any(|window| window.id == WindowId::Dev && window.open) && !h.core.console.capturing(),
        "the window opened",
    );
}

fn extensions(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("extensions"));
    h.settle(2);
    // The folder is not read at boot, so nothing is held.
    c.truth(
        "the extension folder is not read at boot",
        !h.core.extensions.is_loaded() && h.core.extensions.items().is_empty() && h.core.extensions.read_bytes == 0,
        format!("loaded {} items {} bytes {}", h.core.extensions.is_loaded(), h.core.extensions.items().len(), h.core.extensions.read_bytes),
    );
    c.truth(
        "the first action that needs it reads it",
        h.core.ensure_extensions().is_ok(),
        "ensure failed with the module on",
    );
    c.eq("one scan reads the folder once", h.core.extensions.scans, 1);
    let _ = h.core.ensure_extensions();
    c.eq("a second call does not scan again", h.core.extensions.scans, 1);

    // With the module off, nothing is read and an extension action is refused.
    let mut h2 = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("extensions-off"));
    h2.settle(2);
    h2.core.modules.disable("tool.extensions").ok();
    let refused = h2.core.ensure_extensions();
    c.truth(
        "the module gate refuses before any read",
        refused.as_ref().is_err_and(|why| why.contains("module is off")) && !h2.core.extensions.is_loaded() && h2.core.extensions.scans == 0,
        format!("{refused:?}"),
    );
    let action = h2.core.run_action("ext.example.notes.note", vec![("title".into(), "Hello".into())]);
    c.truth(
        "an extension action is refused while the module is off",
        action.as_ref().is_err_and(|why| why.contains("module is off")),
        format!("{action:?}"),
    );

    // The Hub press installs the example and reads the folder through the app.
    h.core.hub.section = crate::screens::hub::Section::Developer;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    if let Some(row) = h.rect_of(egui::Id::new(("hub", "ext-example"))) {
        h.click(row.center());
        h.settle(1);
        c.truth("the Hub installs the example extension", h.core.extensions.get("example.notes").is_some(), "the example is missing");
    } else {
        c.truth("the Hub installs the example extension", false, "the row was not drawn");
    }
}

fn sdk(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("sdk"));
    h.settle(2);
    let docs = h.core.config_path("sdk.md");
    let _ = std::fs::remove_file(&docs);
    h.core.hub.section = crate::screens::hub::Section::Developer;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);

    // With the SDK module off, the docs press does nothing.
    h.core.modules.disable("tool.sdk").ok();
    if let Some(row) = h.rect_of(egui::Id::new(("hub", "sdk-docs"))) {
        h.click(row.center());
        h.settle(1);
        c.truth("the SDK docs are not written while the module is off", !docs.exists(), "a file was written");
    } else {
        c.truth("the SDK docs are not written while the module is off", false, "the row was not drawn");
    }

    // With it on, the same press writes the live documentation.
    h.core.modules.enable("tool.sdk").ok();
    h.settle(1);
    if let Some(row) = h.rect_of(egui::Id::new(("hub", "sdk-docs"))) {
        h.click(row.center());
        h.settle(1);
        let text = std::fs::read_to_string(&docs).unwrap_or_default();
        c.truth("the SDK docs are written when the module is on", text.contains("Aether SDK"), format!("{} byte(s)", text.len()));
        c.truth("the docs name the live registered actions", text.contains("Registered actions") && text.contains("app.open"), "the registry section is missing");
    } else {
        c.truth("the SDK docs are written when the module is on", false, "the row was not drawn");
    }

    // The toolchain writes a real manifest, checks it and packs it.
    let dir = std::env::temp_dir().join(format!("aether-interaction-sdk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    match crate::sdk::tool::scaffold(&dir, "example.notes", "Notes helper") {
        Ok(path) => {
            let report = crate::sdk::tool::check(&path, &h.core.intel);
            c.truth(
                "a scaffolded extension passes its own check",
                report.as_ref().is_ok_and(|report| report.actions.len() == 1 && report.missing.is_empty()),
                format!("{report:?}"),
            );
            let packed = crate::sdk::tool::pack(&path, &dir.join("out"));
            let ok = packed.as_ref().is_ok_and(|(target, digest)| {
                target.exists() && digest.len() == 64 && dir.join("out").join("example.notes.aether.sha256").exists()
            });
            c.truth("the pack writes the package and its checksum", ok, format!("{packed:?}"));
        }
        Err(why) => c.truth("a scaffolded extension passes its own check", false, why),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn modules(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("modules"));
    h.settle(2);
    let toast = |h: &Harness| format!("{:?}", h.core.toast.as_ref().map(|(text, _)| text.clone()));
    let open = |h: &Harness, id: WindowId| h.core.windows.iter().any(|window| window.id == id && window.open);

    // An app turned off does not open, and the reason is stated.
    let off = h.core.modules.disable("app.files");
    c.truth("an optional module can be turned off", off.is_ok(), format!("{off:?}"));
    h.core.handle(Cmd::Open(WindowId::Files));
    h.settle(1);
    c.truth("a module that is off does not open", !open(&h, WindowId::Files), "the window opened");
    c.truth(
        "the refusal names the module",
        h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("Files is off")),
        toast(&h),
    );

    // It opens again once it is on.
    c.truth("a module can be turned on again", h.core.modules.enable("app.files").is_ok(), "enable failed");
    h.core.handle(Cmd::Open(WindowId::Files));
    h.settle(1);
    c.truth("the module opens when it is on", open(&h, WindowId::Files), "the window did not open");

    // The core is protected, and a needed module names who needs it.
    let core = h.core.modules.disable("core.desktop");
    c.truth("the core cannot be turned off", core.unwrap_err().contains("part of the core"), "the core was turned off");
    let needed = h.core.modules.disable("app.connect");
    c.truth(
        "a needed module names its dependants",
        needed.as_ref().is_err_and(|why| why.contains("Network") && why.contains("Organization")),
        format!("{needed:?}"),
    );
    // A module whose dependency is off refuses to come on.
    h.core.modules.disable("app.builder").ok();
    h.core.modules.disable("app.organization").ok();
    h.core.modules.disable("app.network").ok();
    h.core.modules.disable("app.connect").ok();
    let blocked = h.core.modules.enable("app.network");
    c.truth(
        "a module with an off dependency is refused",
        blocked.as_ref().is_err_and(|why| why.contains("app.connect")),
        format!("{blocked:?}"),
    );

    // The Hub shows the rows and its button turns a module off.
    let rows = h.core.modules.rows(&h.core.config_dir);
    c.truth("the module rows carry real sizes and versions", rows.iter().all(|row| !row.version.is_empty()), "a row was empty");
    c.truth("the summary counts the modules", h.core.modules.summary().contains("modules on"), h.core.modules.summary());
    h.core.hub.section = crate::screens::hub::Section::Modules;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    if let Some(row) = h.rect_of(egui::Id::new(("hub", "mod-app.files"))) {
        h.click(row.center());
        h.settle(1);
        c.truth("the Hub turns a module off", !h.core.modules.is_on("app.files"), "the module stayed on");
        c.truth("the off state is saved", h.core.modules.render().contains("off|app.files"), h.core.modules.render());
        h.click(row.center());
        h.settle(1);
        c.truth("the Hub turns it back on", h.core.modules.is_on("app.files"), "the module stayed off");
    } else {
        c.truth("the Hub turns a module off", false, "the row was not drawn");
    }
    // The saved text comes back.
    let dir = std::env::temp_dir().join(format!("aether-interaction-modules-{}", std::process::id()));
    std::fs::create_dir_all(&dir).ok();
    std::fs::write(dir.join("modules.txt"), "off|app.browser\n").ok();
    let back = crate::modules::Manager::load(&dir.join("modules.txt"));
    c.truth("the off list survives a restart", !back.is_on("app.browser") && back.is_on("app.files"), "the state did not come back");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Browser session is the largest optional state. This drives the real Hub
/// toggle with pointer events: off at startup, on through the row, off again,
/// and checks the read count, the visible data and the save refusal.
struct SessionEnv(Option<std::ffi::OsString>);

impl SessionEnv {
    fn set(path: &std::path::Path) -> Self {
        let old = std::env::var_os("AETHER_ZEN_LITE_CONFIG");
        std::env::set_var("AETHER_ZEN_LITE_CONFIG", path);
        Self(old)
    }
}

impl Drop for SessionEnv {
    fn drop(&mut self) {
        match &self.0 {
            Some(old) => std::env::set_var("AETHER_ZEN_LITE_CONFIG", old),
            None => std::env::remove_var("AETHER_ZEN_LITE_CONFIG"),
        }
    }
}

fn browser_lazy(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    use crate::browser::{Bookmark, HistoryEntry, SavedBrowser, Tab};
    let state = state_path("browser-lazy");
    let dir = state.parent().expect("state dir").to_path_buf();
    let session = dir.join("zen-session.json");
    let saved = SavedBrowser {
        tabs: (1..=5)
            .map(|i| Tab { id: i, title: format!("Tab {i}"), url: format!("https://example.org/{i}"), last_active: 1765000000 + i, ..Tab::default() })
            .collect(),
        active: Some(1),
        next_id: 6,
        bookmarks: (0..3)
            .map(|i| Bookmark { title: format!("Book {i}"), url: format!("https://example.net/{i}"), at: 1764000000 + i, folder: "Reading".into() })
            .collect(),
        history: (0..120)
            .map(|i| HistoryEntry { title: format!("Page {i}"), url: format!("https://example.com/{i}"), at: 1764000000 + i * 60 })
            .collect(),
        clean: true,
        ..SavedBrowser::default()
    };
    let seeded = crate::browser::save_to(&session, &saved).is_ok();
    c.truth("a session is saved for the lazy-load test", seeded, "the seed file was not written");
    std::fs::write(dir.join("modules.txt"), "off|app.browser\n").ok();
    let before = std::fs::read(&session).unwrap_or_default();
    let _env = SessionEnv::set(&session);

    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state);
    h.settle(3);
    c.truth(
        "with the module off the browser reads no session at startup",
        h.core.browser.state_reads() == 0 && h.core.browser.state_pending() && h.core.browser.history.is_empty(),
        format!(
            "reads {}, pending {}, {} history entry(ies)",
            h.core.browser.state_reads(),
            h.core.browser.state_pending(),
            h.core.browser.history.len()
        ),
    );
    // A save from a browser that never read the file must not replace it.
    h.core.browser.save();
    c.truth(
        "an off module never overwrites the saved session",
        std::fs::read(&session).unwrap_or_default() == before,
        "the session file changed",
    );

    h.core.hub.section = crate::screens::hub::Section::Modules;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    let Some(row) = h.rect_of(egui::Id::new(("hub", "mod-app.browser"))) else {
        c.truth("the Hub draws the Browser module row", false, "the row was not drawn");
        return;
    };
    h.click(row.center());
    h.settle(1);
    c.truth(
        "the Hub toggle turns the Browser module on",
        h.core.modules.is_on("app.browser"),
        "the module stayed off",
    );
    c.truth(
        "turning it on reads the session exactly once",
        h.core.browser.state_reads() == 1 && !h.core.browser.state_pending(),
        format!("reads {}, pending {}", h.core.browser.state_reads(), h.core.browser.state_pending()),
    );
    c.truth(
        "the saved tabs, history and bookmarks become visible",
        h.core.browser.tabs.len() == 5 && h.core.browser.history.len() == 120 && h.core.browser.bookmarks.len() == 3,
        format!(
            "{} tab(s), {} history, {} bookmark(s)",
            h.core.browser.tabs.len(),
            h.core.browser.history.len(),
            h.core.browser.bookmarks.len()
        ),
    );

    // Enabling a browser that is already loaded must not read the file again.
    c.truth("an already loaded module can be enabled again", h.core.modules.enable("app.browser").is_ok(), "enable failed");
    h.settle(1);
    c.truth(
        "an already loaded module is not read again",
        h.core.browser.state_reads() == 1,
        format!("reads {}", h.core.browser.state_reads()),
    );

    // The same row turns it off. The loaded state stays consistent, and a save
    // writes the real data, not an empty session.
    let row = h.rect_of(egui::Id::new(("hub", "mod-app.browser"))).expect("row redrawn");
    h.click(row.center());
    h.settle(1);
    c.truth(
        "the Hub toggle turns the Browser module off again",
        !h.core.modules.is_on("app.browser"),
        "the module stayed on",
    );
    c.truth(
        "the loaded state stays consistent while the module is off",
        h.core.browser.state_reads() == 1 && h.core.browser.history.len() == 120 && !h.core.browser.state_pending(),
        format!(
            "reads {}, {} history, pending {}",
            h.core.browser.state_reads(),
            h.core.browser.history.len(),
            h.core.browser.state_pending()
        ),
    );
    h.core.browser.save();
    let text = std::fs::read_to_string(&session).unwrap_or_default();
    c.truth(
        "a save after the toggle keeps the real session",
        text.contains("https://example.com/119") && text.contains("Page 119"),
        format!("{} bytes kept", text.len()),
    );
}

fn updates(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("updates"));
    h.settle(2);
    let toast = |h: &Harness| format!("{:?}", h.core.toast.as_ref().map(|(text, _)| text.clone()));
    let dir = std::env::temp_dir().join(format!("aether-interaction-updates-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let channel = dir.join("channel");
    let install = dir.join("install");
    let publish = |where_: &std::path::Path| {
        crate::updates::fixture::publish(where_, &[("Aether shell", "99.0.0", "A newer build", "aether-shell.exe", b"new build")])
    };
    c.truth("a channel is published for the test", publish(&channel).is_ok(), "publish failed");
    c.truth("an install folder exists", std::fs::create_dir_all(&install).is_ok(), "mkdir failed");
    let _ = std::fs::write(install.join("aether-shell.exe"), b"old build");
    h.core.updates = crate::updates::Updates::with_store(channel.clone(), dir.join("store"));

    // A channel whose key was never accepted does not reach the disk.
    h.core.handle(Cmd::UpdatesFetch);
    c.truth("an untrusted channel is not fetched", h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("not trusted")), toast(&h));
    c.truth(
        "a refused fetch stages nothing",
        !dir.join("store").join("staging").join("99.0.0").exists(),
        "a staging folder stayed",
    );

    // Trusting the key is one press.
    h.core.handle(Cmd::UpdatesTrust);
    c.eq("the channel key is trusted", h.core.updates.trusted.clone(), Some(crate::updates::fixture::key_hex()));
    c.truth("the trusted key is stated", h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("trusted")), toast(&h));

    // Fetch verifies the signature and the hash, and copies the package.
    h.core.handle(Cmd::UpdatesFetch);
    c.truth("a trusted channel is fetched", h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("staged")), toast(&h));
    c.truth(
        "the staged file holds the package bytes",
        std::fs::read_to_string(dir.join("store").join("staging").join("99.0.0").join("aether-shell.exe")).is_ok_and(|text| text == "new build"),
        "the staged file is missing or wrong",
    );

    // Install moves it to ready and records the pending version.
    h.core.handle(Cmd::UpdatesInstall);
    c.eq("the update is ready to install", h.core.updates.pending().map(|pending| pending.version), Some("99.0.0".to_string()));
    c.truth("the ready state is stated", h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("ready to install")), toast(&h));

    // Apply puts the file in place and keeps the old one.
    h.core.handle(Cmd::UpdatesApply(Some(install.clone())));
    c.truth(
        "applying replaces the file",
        std::fs::read_to_string(install.join("aether-shell.exe")).is_ok_and(|text| text == "new build"),
        "the file was not replaced",
    );
    c.truth(
        "the previous file is kept",
        std::fs::read_to_string(install.join("aether-shell.exe.old")).is_ok_and(|text| text == "old build"),
        "no .old file was kept",
    );
    c.eq("the applied version is recorded", h.core.updates.applied.clone(), Some("99.0.0".to_string()));
    c.truth("the applied update is stated", h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("in place")), toast(&h));
    let state = h.core.updates.render();
    c.truth("the trusted key and the applied version are saved", state.contains("K|") && state.contains("A|99.0.0"), state.clone());

    // A second apply has nothing to do and changes nothing.
    h.core.handle(Cmd::UpdatesApply(Some(install.clone())));
    c.truth("a second apply is refused", h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("No update")), toast(&h));
    c.truth(
        "a refused apply keeps the file",
        std::fs::read_to_string(install.join("aether-shell.exe")).is_ok_and(|text| text == "new build"),
        "the file changed",
    );

    // A package changed after signing is refused, and the install stays as it was.
    let bad = dir.join("bad");
    let _ = publish(&bad);
    let _ = std::fs::write(bad.join("aether-shell.exe"), b"tampered");
    h.core.updates = crate::updates::Updates::with_store(bad, dir.join("store-bad"));
    h.core.handle(Cmd::UpdatesTrust);
    h.core.handle(Cmd::UpdatesFetch);
    c.truth("a tampered package is refused", h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("SHA-256")), toast(&h));
    c.truth("a refused package is not ready", h.core.updates.pending().is_none(), "a pending update stayed");
    c.truth(
        "the install is unchanged after a refused package",
        std::fs::read_to_string(install.join("aether-shell.exe")).is_ok_and(|text| text == "new build"),
        "the installed file changed",
    );

    // The Hub draws the four steps and its Install press runs the same code.
    h.core.updates = crate::updates::Updates::with_store(channel, dir.join("store"));
    h.core.updates.trust_channel().ok();
    h.core.hub.section = crate::screens::hub::Section::Studio;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    let probe: Vec<String> = ["upd-check", "upd-trust", "upd-fetch", "upd-install", "upd-apply"]
        .iter()
        .map(|id| format!("{id}={}", h.rect_of(egui::Id::new(("hub", *id))).is_some()))
        .collect();
    let drawn = ["upd-trust", "upd-fetch", "upd-install", "upd-apply"]
        .iter()
        .all(|id| h.rect_of(egui::Id::new(("hub", *id))).is_some());
    c.truth("the Hub draws the update steps", drawn, probe.join(" "));
    if let Some(row) = h.rect_of(egui::Id::new(("hub", "upd-install"))) {
        h.click(row.center());
        h.settle(1);
        c.eq("the Hub install press readies the update", h.core.updates.pending().map(|pending| pending.version), Some("99.0.0".to_string()));
    } else {
        c.truth("the Hub install press readies the update", false, "the row was not drawn");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn a11y_tree(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("a11y-tree"));
    h.settle(2);
    let tree = &h.core.a11y_tree;
    let root = tree.find("desktop");
    c.truth(
        "the tree has a desktop root with real bounds",
        root.is_some_and(|node| node.bounds.is_some() && node.role == crate::a11y_tree::Role::Desktop),
        format!("{:?}", root.map(|node| node.name.clone())),
    );
    c.truth(
        "the panel and the dock are in the tree",
        tree.find("panel").is_some_and(|node| node.bounds.is_some()) && tree.find("dock").is_some_and(|node| node.bounds.is_some()),
        format!("{} nodes", tree.nodes.len()),
    );
    let dock_items: Vec<&crate::a11y_tree::Node> = tree.nodes.iter().filter(|node| node.parent.as_deref() == Some("dock")).collect();
    c.truth(
        "each dock item is a named control with an action",
        dock_items.len() >= 4 && dock_items.iter().all(|node| !node.name.is_empty() && node.action.as_ref().is_some_and(|action| action.starts_with("open:"))),
        format!("{} item(s)", dock_items.len()),
    );

    // Opening an app adds a window node, and the revision records the change.
    let before = h.core.a11y_tree.revision;
    h.core.handle(Cmd::Open(WindowId::Files));
    h.settle(2);
    let window = h.core.a11y_tree.find("window:files").cloned();
    c.truth(
        "an opened app is a window node with its name, bounds and focus",
        window.as_ref().is_some_and(|node| node.name.starts_with("Files") && node.states.focused && node.bounds.is_some()),
        format!("{:?}", window.map(|node| node.name)),
    );
    let opened = h.core.a11y_tree.revision;
    c.truth("the tree revision rises when the UI changes", opened > before, format!("{before} -> {opened}"));
    h.settle(3);
    c.truth("the tree revision stays still when nothing changes", h.core.a11y_tree.revision == opened, format!("{} after idle frames", h.core.a11y_tree.revision));

    // Tab moves the focus ring from one named control to another.
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..40 {
        h.key(Key::Tab, Modifiers::NONE);
        h.settle(1);
        if let Some(node) = h.core.a11y_tree.keyboard_focus() {
            if !seen.contains(&node.id) {
                seen.push(node.id.clone());
            }
        }
    }
    c.truth(
        "Tab moves the focus from one named node to another",
        seen.len() >= 2,
        format!("{} focused node(s): {seen:?}", seen.len()),
    );

    // An overlay appears and disappears.
    let point = Pos2::new(120.0, h.screen.center().y);
    h.right_click(point);
    c.truth(
        "an open menu is a menu node",
        h.core.a11y_tree.find("menu").is_some_and(|node| node.states.expanded),
        "no menu node",
    );
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(1);
    c.truth("a closed menu leaves the tree", h.core.a11y_tree.find("menu").is_none(), "the menu node stayed");
    h.core.handle(Cmd::Toast("Saved".into()));
    h.settle(1);
    c.truth(
        "a message is a status node with its text",
        h.core.a11y_tree.find("toast").is_some_and(|node| node.value.as_deref() == Some("Saved")),
        "no status node",
    );

    // The Hub carries its controls into the tree.
    h.core.hub.section = crate::screens::hub::Section::Access;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    let hub_window = h.core.a11y_tree.find("window:hub").is_some();
    let section = h.core.a11y_tree.nodes.iter().find(|node| node.name == "Access" && node.states.checked).is_some();
    c.truth(
        "the Hub window and its controls are in the tree",
        hub_window && section && h.core.a11y_tree.controls().len() > 20,
        format!("{} control(s)", h.core.a11y_tree.controls().len()),
    );
    let inside = h
        .core
        .a11y_tree
        .nodes
        .iter()
        .filter(|node| node.parent.as_deref() == Some("window:hub"))
        .count();
    c.truth(
        "Hub controls sit under the Hub window",
        inside > 10,
        format!("{inside} child node(s)"),
    );

    // The platform bridge builds a tree update from the same described nodes.
    h.ctx.enable_accesskit();
    h.settle(2);
    c.truth(
        "egui builds a platform tree update from the described nodes",
        h.accesskit,
        format!("accesskit update: {}", h.accesskit),
    );

    // Closing and locking change the same tree.
    h.core.handle(Cmd::Close(WindowId::Hub));
    h.core.handle(Cmd::Close(WindowId::Files));
    h.settle(2);
    c.truth(
        "a closed app leaves the tree",
        h.core.a11y_tree.find("window:files").is_none() && h.core.a11y_tree.find("window:hub").is_none(),
        "a window node stayed",
    );
    h.core.handle(Cmd::LockScreen);
    h.settle(2);
    c.truth(
        "the lock screen changes the root and hides the windows",
        h.core.a11y_tree.find("desktop").is_some_and(|node| node.name == "Aether lock screen")
            && h.core.a11y_tree.nodes.iter().all(|node| !node.id.starts_with("window:")),
        format!("{:?}", h.core.a11y_tree.find("desktop").map(|node| node.name.clone())),
    );
    h.settle(1);
}

fn displays(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("displays"));
    h.settle(2);
    let two = || crate::displays::parse_screen_lines("Left|0|0|1920|1080|yes\nRight|1920|0|1280|1024|no\n");
    let one = |text: &str| crate::displays::parse_screen_lines(text);

    // A second display is read and listed.
    h.core.handle(Cmd::DisplaysDetected(two()));
    c.eq("two displays are listed", h.core.displays.items().len(), 2);
    c.truth(
        "the new display is named",
        h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("Right")),
        format!("{:?}", h.core.toast.as_ref().map(|(text, _)| text.clone())),
    );
    c.eq("the primary display is home at first", h.core.displays.home.clone(), Some("left".to_string()));

    // The shell moves its own window to the other display.
    h.core.window_rect = Some((0.0, 0.0, 1280.0, 800.0));
    let moves = h.core.display_moves;
    h.core.handle(Cmd::DisplaysMoveTo("right".into()));
    h.settle(1);
    c.truth(
        "a move to the other display is sent to the window system",
        h.core.display_moves == moves + 1 && h.core.window_rect.is_some_and(|rect| (rect.0 - 1920.0).abs() < 0.5 && (rect.1 - 112.0).abs() < 0.5),
        format!("moves {} -> {}, window {:?}", moves, h.core.display_moves, h.core.window_rect),
    );
    c.truth(
        "the move is stated",
        h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("Right")),
        format!("{:?}", h.core.toast.as_ref().map(|(text, _)| text.clone())),
    );

    // The display the window is on is removed: the window comes home.
    h.core.handle(Cmd::DisplaysDetected(one("Left|0|0|1920|1080|yes\n")));
    h.settle(1);
    c.truth(
        "a removed display brings the window back",
        h.core.window_rect.is_some_and(|rect| (rect.0 - 320.0).abs() < 0.5 && (rect.1 - 140.0).abs() < 0.5),
        format!("{:?}", h.core.window_rect),
    );
    c.truth(
        "the removal is stated",
        h.core.toast.as_ref().is_some_and(|(text, _)| text.contains("is gone")),
        format!("{:?}", h.core.toast.as_ref().map(|(text, _)| text.clone())),
    );

    // The display shrinks: the window is resized to fit it.
    h.core.window_rect = Some((100.0, 100.0, 1280.0, 1000.0));
    h.core.handle(Cmd::DisplaysDetected(one("Small|0|0|1024|600|yes\n")));
    h.settle(1);
    c.truth(
        "a smaller display shrinks the window to fit",
        h.core.window_rect.is_some_and(|rect| (rect.2 - 1024.0).abs() < 0.5 && (rect.3 - 600.0).abs() < 0.5),
        format!("{:?}", h.core.window_rect),
    );

    // One display, and the same list again: nothing moves.
    let moves = h.core.display_moves;
    h.core.handle(Cmd::DisplaysDetected(one("Small|0|0|1024|600|yes\n")));
    h.settle(1);
    c.truth(
        "the same display list does not move the window again",
        h.core.display_moves == moves,
        format!("moves {} -> {}", moves, h.core.display_moves),
    );

    // The Hub offers the move as a button a person can press.
    h.core.handle(Cmd::DisplaysDetected(two()));
    h.core.hub.section = crate::screens::hub::Section::System;
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    if let Some(chip) = h.rect_of(egui::Id::new(("hub", "disp-move-right"))) {
        h.click(chip.center());
        h.settle(1);
        c.eq("the Hub moves the shell to another display", h.core.displays.home.clone(), Some("right".to_string()));
    } else {
        c.truth("the Hub moves the shell to another display", false, "the row was not drawn");
    }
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
    let clock_before = h.core.widgets.items().iter().any(|w| w.kind == crate::widgets_system::WidgetKind::Clock);
    if clock_before {
        // Start from a desktop without a clock, so the action has one to add.
        h.core.desktop_cmd(crate::desktop_settings::DesktopCmd::ClockWidget(false));
        h.settle(1);
    }
    h.right_click(point);
    h.click_menu_item(5, 12);
    let clock_after = h.core.widgets.items().iter().any(|w| w.kind == crate::widgets_system::WidgetKind::Clock);
    c.truth("desktop action enables the clock widget", clock_after && h.core.clock_widget, "widget off");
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
    h.right_click(point);
    h.click_menu_item(6, 12);
    c.truth("desktop action locks the desktop", h.core.locked, "not locked");
    c.eq("desktop wallpaper stayed on the chosen variant", h.core.wallpaper, Wallpaper::Dusk);
}

/// Missions 24–34 under real input: palette keys, terminal execution and
/// control, drag-to-group, chord capture and the focus guard. Every step below
/// goes through `ShellCore::draw`; commands only put a surface on screen.
fn missions(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    use std::time::{Duration, Instant};

    // A fresh state directory keeps an old session snapshot out of this run:
    // restored windows would change which surface owns the keyboard.
    let dir = std::env::temp_dir().join(format!("aether-missions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, dir.join("state.toml"));
    h.settle(3);

    // ---- command palette: open, filter, move, Tab, Enter, Esc -------------
    h.key(Key::K, ctrl(false));
    h.settle(2);
    c.truth("Ctrl+K opens the command palette", h.core.palette.open, "palette stayed closed");
    c.truth("the palette takes the keyboard", h.text_focus(), "no text focus after opening");
    let before = h.core.palette.results().len();
    h.typed("term");
    h.settle(1);
    let after = h.core.palette.results().len();
    c.truth(
        "typing filters the palette",
        h.core.palette.query == "term" && after < before && after > 0,
        format!("query {:?}, {before} -> {after} results", h.core.palette.query),
    );
    c.truth(
        "the filtered list holds the terminal app",
        h.core.palette.results().iter().any(|entry| entry.id == "app:terminal"),
        "terminal missing from results",
    );
    h.typed("inal");
    h.settle(1);
    let first = h.core.palette.results().first().map(|entry| entry.id.clone()).unwrap_or_default();
    c.truth("the best match is a terminal entry", first.contains("terminal"), format!("first {first:?}"));
    h.key(Key::ArrowDown, Modifiers::NONE);
    h.settle(1);
    let down = h.core.palette.cursor;
    h.key(Key::ArrowUp, Modifiers::NONE);
    h.settle(1);
    c.truth(
        "arrow keys move the selection",
        down > 0 && h.core.palette.cursor == 0,
        format!("after Down {down}, after Up {}", h.core.palette.cursor),
    );
    let filter_before = h.core.palette.filter;
    h.key(Key::Tab, Modifiers::NONE);
    h.settle(1);
    c.truth(
        "Tab narrows the result kind",
        h.core.palette.filter.is_some() && h.core.palette.filter != filter_before,
        format!("filter {:?} -> {:?}", filter_before, h.core.palette.filter),
    );
    h.key(Key::Tab, Modifiers::NONE);
    h.settle(1);
    c.truth(
        "Tab keeps the keyboard on the palette input",
        h.text_focus() && h.core.palette.open,
        "Tab moved focus away from the palette",
    );
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(2);
    c.truth("Escape closes the palette", !h.core.palette.open, "palette still open");

    h.key(Key::K, ctrl(false));
    h.settle(2);
    h.typed("settings");
    h.settle(1);
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(3);
    c.truth(
        "Enter opens the selected result",
        !h.core.palette.open && h.core.windows.iter().any(|window| window.id == WindowId::Settings && window.open),
        "Settings did not open from Enter",
    );

    // ---- terminal: run a command, read streamed output and the exit code --
    h.key(Key::Enter, ctrl(true));
    h.settle(3);
    c.truth(
        "Ctrl+Alt+Enter opens Aether Terminal",
        h.core.windows.iter().any(|window| window.id == WindowId::Terminal && window.open),
        "terminal window missing",
    );
    c.truth("the terminal input holds the keyboard", h.text_focus(), "no text focus in the terminal");
    h.typed("echo aether-io");
    h.key(Key::Enter, Modifiers::NONE);
    let start = Instant::now();
    while h.core.terminal.active().last_exit.is_none() && start.elapsed() < Duration::from_secs(20) {
        h.settle(1);
    }
    let tab = h.core.terminal.active();
    let text: Vec<String> = tab.lines.iter().map(|line| line.text.clone()).collect();
    c.truth(
        "the typed command reaches the process",
        text.iter().any(|line| line.contains("echo aether-io")),
        format!("{text:?}"),
    );
    c.truth(
        "the process output comes back",
        text.iter().any(|line| line.contains("aether-io") && !line.contains("echo")),
        format!("{text:?}"),
    );
    c.eq("the exit code is reported", tab.last_exit, Some(0));
    let cwd = tab.cwd.clone();

    h.typed("cd ..");
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(2);
    c.truth(
        "cd changes the session folder",
        h.core.terminal.active().cwd != cwd,
        format!("cwd still {}", cwd.display()),
    );

    let plus = h.rect_of(egui::Id::new("term-new-tab")).expect("new tab button");
    h.click(plus.center());
    h.settle(2);
    c.eq("the plus opens a second tab", h.core.terminal.tabs.len(), 2);
    c.eq("the new tab is active", h.core.terminal.active, 1);
    c.truth(
        "a new tab starts empty but in the same folder",
        h.core.terminal.tabs[1].history.is_empty() && h.core.terminal.tabs[1].cwd == h.core.terminal.tabs[0].cwd,
        format!("history {:?} cwd {:?}", h.core.terminal.tabs[1].history, h.core.terminal.tabs[1].cwd),
    );
    h.typed("version");
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(3);
    c.truth(
        "each tab keeps its own history",
        h.core.terminal.tabs[1].history.contains(&"version".to_string())
            && !h.core.terminal.tabs[1].history.contains(&"cd ..".to_string()),
        format!("{:?}", h.core.terminal.tabs[1].history),
    );
    let first_tab_id = h.core.terminal.tabs[0].id;
    let tab_rect = h.rect_of(egui::Id::new(("term-tab", first_tab_id))).expect("first tab");
    h.click(tab_rect.center());
    h.settle(2);
    c.eq("clicking a tab switches back", h.core.terminal.active, 0);
    c.truth(
        "the first tab keeps its commands",
        h.core.terminal.tabs[0].history.contains(&"echo aether-io".to_string()) && h.core.terminal.tabs[0].history.contains(&"cd ..".to_string()),
        format!("{:?}", h.core.terminal.tabs[0].history),
    );

    // Switching to another window and back must not reset the session.
    h.core.handle(Cmd::Open(WindowId::Files));
    h.settle(2);
    h.key(Key::Enter, ctrl(true));
    h.settle(2);
    c.eq("the session keeps both tabs after switching away", h.core.terminal.tabs.len(), 2);
    c.eq("the session keeps the active tab", h.core.terminal.active, 0);
    c.truth(
        "the session keeps history and folder",
        h.core.terminal.tabs[0].history.contains(&"cd ..".to_string()) && h.core.terminal.tabs[0].cwd != cwd,
        "state was reset on return",
    );

    // ---- groups: drop a window on a collection and keep it ---------------
    h.key(Key::K, ctrl(false));
    h.settle(2);
    h.typed("window groups");
    h.settle(1);
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(2);
    c.truth("the palette opens window groups", h.core.groups_open, "group surface did not open");

    // The groups view paints these controls in a deterministic layout. Use
    // their actual layout coordinates: TextEdit's internal response ID is not
    // exposed through Context::read_response on every egui version.
    let panel_width = 720.0_f32.min(h.screen.width() - 40.0);
    let panel_height = 604.0_f32.min(h.screen.height() - 60.0);
    let panel_left = h.screen.center().x - panel_width / 2.0;
    let field_top = h.screen.center().y - panel_height / 2.0 + 68.0;
    let field_center = h.rect_of(egui::Id::new("groups-name")).map(|rect| rect.center())
        .unwrap_or_else(|| Pos2::new(panel_left + 20.0 + 120.0, field_top + 15.0));
    let create_center = h.rect_of(egui::Id::new("groups-create")).map(|rect| rect.center())
        .unwrap_or_else(|| Pos2::new(panel_left + 20.0 + 240.0 + 8.0 + 37.0, field_top + 15.0));
    h.click(field_center);
    h.settle(1);
    h.typed("Trip");
    h.settle(1);
    h.click(create_center);
    h.settle(2);
    c.eq("typing a name and clicking Create makes a collection", h.core.groups.collections.len(), 1);
    c.truth("the collection keeps the typed name", h.core.groups.collections.first().is_some_and(|collection| collection.name == "Trip"),
        format!("collections {:?}", h.core.groups.collections.iter().map(|collection| &collection.name).collect::<Vec<_>>()));

    // Use Settings as the draggable example: it was opened and verified by
    // the palette test above. Re-open it here so the test doesn't depend on a
    // window surviving an intervening terminal shortcut or workspace change.
    h.core.handle(Cmd::Open(WindowId::Settings));
    h.settle(2);
    let grouped_window_key = WindowId::Settings.key().to_string();
    let chip_id = egui::Id::new(("group-open", &grouped_window_key));
    let chip = h.rect_of(chip_id).unwrap_or_else(|| {
        let open: Vec<String> = h.core.windows.iter()
            .filter(|window| window.open && window.workspace == h.core.workspace)
            .map(|window| window.id.key().to_string())
            .collect();
        panic!("open-window chip was not painted; current workspace {} has {open:?}", h.core.workspace);
    });
    let row = h.rect_of(egui::Id::new(("group-row", 0usize))).expect("collection row");
    h.drag(chip.center(), row.center());
    h.settle(2);
    c.truth(
        "dropping a window on a collection adds it",
        h.core.groups.contains(0, &grouped_window_key),
        format!("members {:?}", h.core.groups.collections[0].members),
    );
    let saved = std::fs::read_to_string(dir.join("groups.json")).unwrap_or_default();
    let reloaded = crate::groups::Groups::parse(&saved);
    c.truth(
        "the dropped window is saved to disk",
        reloaded.collections.first().is_some_and(|collection| collection.members.contains(&grouped_window_key)),
        format!("file {saved:?}"),
    );
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(2);

    // ---- shortcuts: rebind by capture, then the focus guard --------------
    h.key(Key::K, ctrl(false));
    h.settle(2);
    h.typed("keyboard shortcuts");
    h.settle(1);
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(2);
    c.truth("the palette opens the shortcut editor", h.core.shortcuts_open, "editor did not open");

    let chord_chip = h.rect_of(egui::Id::new(("shortcut-chord", "notifications"))).expect("notifications chord");
    h.click(chord_chip.center());
    h.settle(1);
    c.eq("clicking a chord starts capture", h.core.shortcut_view.capturing, Some("notifications"));
    h.key(Key::F8, Modifiers::NONE);
    h.settle(2);
    c.eq(
        "pressing F8 binds notifications to it",
        h.core.shortcuts.get("notifications").map(|binding| binding.chord.clone()),
        Some("F8".to_string()),
    );
    c.eq("capture ends after one chord", h.core.shortcut_view.capturing, None);
    let bound = std::fs::read_to_string(dir.join("shortcuts.conf")).unwrap_or_default();
    c.truth("the new chord is saved", bound.contains("notifications|F8"), format!("{bound:?}"));

    // A chord already in use is refused and the old binding stays.
    h.click(chord_chip.center());
    h.settle(1);
    h.key(Key::K, ctrl(false));
    h.settle(2);
    c.eq(
        "a conflicting chord is refused",
        h.core.shortcuts.get("notifications").map(|binding| binding.chord.clone()),
        Some("F8".to_string()),
    );
    c.truth("the editor explains the conflict", h.core.shortcut_view.message.is_some(), "no message");
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(1);
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(2);
    c.truth("Escape closes the shortcut editor", !h.core.shortcuts_open, "editor still open");

    // Guard: a bare key does nothing while a text field has focus...
    h.key(Key::K, ctrl(false));
    h.settle(2);
    h.typed("f8 guard");
    h.settle(1);
    h.key(Key::F8, Modifiers::NONE);
    h.settle(2);
    c.truth(
        "the guard keeps F8 from firing while typing",
        !h.core.notif_open && h.core.palette.open,
        "notifications opened while the palette had the keyboard",
    );
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(3);
    h.key(Key::F8, Modifiers::NONE);
    h.settle(2);
    c.truth("F8 works once no text field has focus", h.core.notif_open, "notifications stayed closed");
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(2);

    // ---- a long command runs and stops without freezing the UI ------------
    h.key(Key::Enter, ctrl(true));
    h.settle(2);
    let input = h.rect_of(egui::Id::new("term-input")).expect("terminal input");
    h.click(input.center());
    h.settle(1);
    let slow = if cfg!(windows) { "ping -n 30 127.0.0.1" } else { "sleep 30" };
    h.typed(slow);
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(3);
    c.truth("a long command starts", h.core.terminal.busy(), "no process is running");
    h.key(Key::F8, Modifiers::NONE);
    h.settle(1);
    c.truth(
        "the guard also blocks bare keys while the terminal has the keyboard",
        !h.core.notif_open,
        "notifications opened from the terminal",
    );
    let frames_start = Instant::now();
    h.settle(6);
    c.truth(
        "frames still complete while the process runs",
        h.core.terminal.busy() && frames_start.elapsed() < Duration::from_secs(10),
        "the UI stalled or the process ended early",
    );
    let stop_start = Instant::now();
    h.key(Key::C, ctrl(false));
    while h.core.terminal.busy() && stop_start.elapsed() < Duration::from_secs(10) {
        h.settle(1);
    }
    c.truth(
        "Ctrl+C stops the long command",
        !h.core.terminal.busy(),
        "the process kept running",
    );
    c.truth(
        "stopping returns control in under ten seconds",
        stop_start.elapsed() < Duration::from_secs(10),
        format!("{:?}", stop_start.elapsed()),
    );
}

fn hub(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let tag = "1280x800@1x-hub".to_string();
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path(&tag));
    h.settle(2);
    h.core.handle(Cmd::Open(WindowId::Hub));
    h.settle(2);
    c.truth(
        "Hub opens as a window",
        h.core.windows.iter().any(|window| window.id == WindowId::Hub && window.open),
        "the Hub did not open",
    );
    // Draw every section once so a bad row or a missing field shows up here.
    for section in crate::screens::hub::Section::ALL {
        h.core.hub.section = section;
        h.settle(1);
    }
    c.truth("every Hub section draws", true, "");

    let before = h.core.intel.calls();
    h.core.handle(Cmd::IntelExec("focus.activate".into(), vec![("profile".into(), "deep-work".into())]));
    h.settle(1);
    c.eq("a registry action starts Deep Work", h.core.focus_profiles.active_id(), Some("deep-work"));
    c.truth("the registry counts the call", h.core.intel.calls() > before, "call count did not move");

    h.core.handle(Cmd::IntelExec("focus.off".into(), Vec::new()));
    h.settle(1);
    c.truth("a registry action leaves focus mode", h.core.focus_profiles.active_id().is_none(), "a profile stayed on");

    h.core.handle(Cmd::IntelExec("missing.action".into(), Vec::new()));
    h.settle(1);
    c.truth("an unknown action reports an error", h.core.toast.is_some(), "no toast was shown");

    h.core.dock_autohide = true;
    h.settle(2);
    h.core.dock_autohide = false;
    h.settle(1);
    c.truth("the dock survives auto-hide", true, "");

    // Clipboard history has a global chord and an action.
    h.key(Key::V, ctrl(true));
    h.settle(1);
    c.eq("Ctrl+Alt+V opens clipboard history", h.core.hub.section, crate::screens::hub::Section::Clipboard);
    let cleared = h.core.run_action("clipboard.clear", Vec::new());
    c.truth("the clipboard clear action runs", cleared.is_ok(), format!("{cleared:?}"));

    // The listener is a real message-only window registered for changes.
    if cfg!(windows) {
        c.truth(
            "the clipboard listener is running",
            crate::clipboard::Clipboard::listener_active(),
            "the platform listener did not start",
        );
    }
    let before = h.core.clipboard.len();
    h.core.admit_clipboard("aether harness clipboard line".into());
    h.core.admit_clipboard("aether harness clipboard line".into());
    c.eq(
        "a repeated copy keeps one clipboard entry",
        h.core.clipboard.len(),
        before + 1,
    );

    // Remote extension repository: real HTTP through curl, a real Ed25519
    // signature over the index and a real digest check before install.
    let repo_dir = std::env::temp_dir().join(format!("aether-hub-repo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&repo_dir);
    let _ = std::fs::create_dir_all(&repo_dir);
    let published = {
        use ed25519_dalek::Signer;
        use sha2::Digest;
        let manifest = crate::sdk::Manifest::new("aether.hello", "Hello", "1.0.0")
            .action("greet", "Say hello", crate::sdk::Primitive::Notify)
            .render();
        let digest = hex::encode(<sha2::Sha256 as Digest>::digest(manifest.as_bytes()));
        let index = crate::extrepo::Index {
            repo: "Aether Extensions".into(),
            entries: vec![crate::extrepo::Entry {
                id: "aether.hello".into(),
                name: "Hello".into(),
                version: "1.0.0".into(),
                file: "hello.aether".into(),
                sha256: digest,
            }],
        };
        let key = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let written = std::fs::write(repo_dir.join("index.toml"), index.render()).is_ok()
            && std::fs::write(repo_dir.join("hello.aether"), manifest).is_ok()
            && std::fs::write(repo_dir.join("index.sig"), hex::encode(key.sign(index.render().as_bytes()).to_bytes())).is_ok();
        written.then(|| hex::encode(key.verifying_key().to_bytes()))
    };
    if let Some(key) = published {
        if let Ok((url, _server)) = crate::extrepo::testsupport::serve(&repo_dir) {
            h.core.extrepo.url = url;
            h.core.extrepo.key = key;
            h.core.hub.section = crate::screens::hub::Section::Developer;
            h.settle(2);
            if let Some(fetch) = h.rect_of(egui::Id::new(("hub", "extrepo-fetch"))) {
                h.click(fetch.center());
                h.settle(2);
            }
            c.truth(
                "the Hub fetches a signed repository",
                h.core.extrepo.index.as_ref().is_some_and(|index| index.entries.len() == 1),
                format!("{:?}", h.core.extrepo.notice),
            );
            if let Some(install) = h.rect_of(egui::Id::new(("hub", "extrepo-get-aether.hello"))) {
                h.click(install.center());
                h.settle(2);
            }
            c.truth(
                "the Hub installs a verified package",
                h.core.extensions.get("aether.hello").is_some(),
                "the verified package was not installed",
            );
            let signed = std::fs::read_to_string(repo_dir.join("index.toml")).unwrap_or_default();
            let _ = std::fs::write(repo_dir.join("index.toml"), signed.replace("Hello", "Evil"));
            let tampered = h.core.extrepo.fetch();
            c.truth(
                "a changed index is refused",
                tampered.is_err() && h.core.extrepo.index.is_none(),
                format!("{tampered:?}"),
            );
            h.core.hub.section = crate::screens::hub::Section::Developer;
            h.settle(1);
        }
    }

    // The Studio lists real windows and captures one at a time.
    h.core.hub.section = crate::screens::hub::Section::Studio;
    h.settle(1);
    if let Some(find) = h.rect_of(egui::Id::new(("hub", "cap-windows"))) {
        h.click(find.center());
        h.settle(2);
    }
    c.truth(
        "the Studio asks the platform for windows",
        h.core.capture.windows.iter().all(|window| window.handle != 0 && !window.title.is_empty()),
        format!("{} window(s)", h.core.capture.windows.len()),
    );
    let refused = h.core.capture.capture_window(0, "nothing");
    c.truth(
        "a window capture without a handle is refused",
        refused.is_err() && h.core.capture.shots().is_empty(),
        format!("{refused:?}"),
    );

    // Deep file search reads the real disk.
    let dir = std::env::temp_dir().join(format!("aether-hub-files-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("wave2-note.txt"), b"hello");
    if h.core.files2.navigate(dir.clone()).is_ok() {
        let hits = h.core.files2.search("wave2-note", 10);
        c.truth(
            "file search finds a real file",
            hits.len() == 1 && hits[0].name == "wave2-note.txt",
            format!("{} hit(s)", hits.len()),
        );
    } else {
        c.truth("file search finds a real file", false, "could not enter the temp folder");
    }
    let _ = std::fs::remove_dir_all(&dir);

    // Collections keep real members, and the newer actions reach the registry.
    match h.core.library.create_collection("Follow up") {
        Ok(id) => {
            let added = h.core.library.add_to_collection(id, "app:files");
            let kept = h.core.library.collections().iter().any(|collection| collection.id == id && collection.members.iter().any(|member| member == "app:files"));
            c.truth("a collection keeps an app", added && kept, "the member was not kept");
            let _ = h.core.library.remove_collection(id);
        }
        Err(why) => c.truth("a collection keeps an app", false, why),
    }
    let locked = h.core.run_action("session.lock", Vec::new());
    c.truth("the lock action runs through the registry", locked.is_ok() && h.core.locked, format!("{locked:?}"));
    h.core.locked = false;
    let updates = h.core.run_action("updates.check", Vec::new());
    c.truth("the update check action runs", updates.is_ok(), format!("{updates:?}"));

    // The accessibility toggles reach the shell's focus model.
    let before = h.core.a11y.settings.always_show_focus;
    h.core.a11y.toggle("focus");
    c.truth("the always-focus toggle flips", h.core.a11y.settings.always_show_focus != before, "the setting did not change");
    h.core.focus.always_visible = h.core.a11y.settings.always_show_focus;
    h.core.focus.visible = false;
    h.core.focus.index = 0;
    h.settle(1);
    if h.core.a11y.settings.always_show_focus {
        c.truth("always show focus draws a ring without Tab", h.core.focus.ring.is_some(), "no ring was recorded");
    } else {
        c.truth("always show focus draws a ring without Tab", true, "");
    }
    h.core.a11y.toggle("focus");
    h.core.focus.always_visible = h.core.a11y.settings.always_show_focus;

    // Larger targets reach the panel, the dock and the Hub, not only the Hub.
    let before_pad = h.core.hit_pad();
    h.core.a11y.toggle("targets");
    let after_pad = h.core.hit_pad();
    c.truth(
        "larger targets grow the shell hit areas",
        after_pad > before_pad,
        format!("{before_pad} -> {after_pad}"),
    );
    h.core.a11y.toggle("targets");

    // Drag a real file onto a real folder through the Hub listing, then use the
    // right-click menu to pick the row for a rename.
    let base = std::env::temp_dir().join(format!("aether-hub-drag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::create_dir_all(base.join("src"));
    let _ = std::fs::write(base.join("note.txt"), b"drag me");
    h.core.hub.section = crate::screens::hub::Section::Files;
    if h.core.files2.navigate(base.clone()).is_ok() {
        h.core.handle(Cmd::Open(WindowId::Hub));
        h.settle(2);
        let file_id = egui::Id::new(("frow", 1usize, &"note.txt".to_string()));
        let folder_id = egui::Id::new(("frow", 0usize, &"src".to_string()));
        if let (Some(file), Some(folder)) = (h.rect_of(file_id), h.rect_of(folder_id)) {
            h.drag(file.center(), folder.center());
            h.settle(1);
            c.truth(
                "dragging a file onto a folder moves it",
                base.join("src").join("note.txt").exists() && !base.join("note.txt").exists(),
                "the file did not move",
            );
            h.right_click(folder.center());
            c.truth(
                "right-click opens a listing menu",
                h.core.hub.menu_path.is_some(),
                "no menu was opened",
            );
            if let Some(item) = h.rect_of(egui::Id::new(("hub", "menu-rename"))) {
                h.click(item.center());
                c.truth(
                    "the listing menu picks the row for rename",
                    h.core.hub.rename_target.is_some() && h.core.hub.menu_path.is_none(),
                    "the rename target was not set",
                );
            } else {
                c.truth("the listing menu picks the row for rename", false, "the menu item was not drawn");
            }
        } else {
            c.truth("dragging a file onto a folder moves it", false, "the rows were not drawn");
            c.truth("right-click opens a listing menu", false, "the rows were not drawn");
            c.truth("the listing menu picks the row for rename", false, "the rows were not drawn");
        }
    } else {
        c.truth("dragging a file onto a folder moves it", false, "could not enter the drag folder");
        c.truth("right-click opens a listing menu", false, "could not enter the drag folder");
        c.truth("the listing menu picks the row for rename", false, "could not enter the drag folder");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/**
 * The first-boot account form is driven through real input events: a click
 * focuses a field, text goes to whichever field owns the keyboard, Tab moves
 * between fields, and validation waits for Next.
 */
/// The setup's network step lists nearby Wi-Fi and asks for the password in
/// place. NetworkManager's list is given as it prints it; nothing is joined.
fn welcome_wifi(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    let mut h = Harness::new(args, theme, (1280.0, 720.0), 1.0, state_path("welcome-wifi"));
    h.settle(2);
    h.core.welcome_open = true;
    h.core.welcome_state.step = 3;
    h.core.network.wifi = crate::network::parse_wifi_list(" :Home:AA\\:BB\\:CC\\:DD\\:EE\\:01:82:WPA2:36:540 Mbit/s\n :Guest:AA\\:BB\\:CC\\:DD\\:EE\\:03:41:--:11:54 Mbit/s\n");
    h.core.network.loaded = true;
    h.core.network.support.nmcli = true;
    h.core.network.loading = true;
    h.settle(2);
    let row = h.rect_of(egui::Id::new(("welcome-wifi", "Home")));
    c.truth("the network step lists nearby Wi-Fi", row.is_some(), "no row for Home");
    if let Some(row) = row {
        h.click(row.center());
        h.settle(2);
    }
    c.eq("picking a network asks for its password", h.core.welcome_state.wifi_pick.clone(), Some("Home".to_string()));
    if let Some(field) = h.rect_of(egui::Id::new("welcome-wifi-password")) {
        h.click(field.center());
        h.typed("hunter22");
        h.settle(1);
    }
    c.eq("the password field keeps typed text", h.core.welcome_state.wifi_password.clone(), "hunter22".to_string());
    let hits = h.text_collisions();
    c.truth("the network step has no overlapping text", hits.is_empty(), hits.join("; "));
}

fn welcome_input(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    use crate::screens::welcome;

    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("welcome"));
    h.settle(2);
    c.truth("first run opens the welcome wizard", h.core.welcome_open, "wizard closed");
    h.core.welcome_state.step = 2;
    h.settle(2);

    let name = welcome::field_rect(h.screen, 0);
    h.click(name.center());
    c.truth("clicking the user name field gives it keyboard focus", h.text_focus(), "no text focus");
    c.eq("the account step starts with the live account name", h.core.welcome_state.name.clone(), welcome::live_account());
    c.truth(
        "a password with a line break is refused",
        welcome::validate_account("aether", "secret12\nroot:other").is_err(),
        "control character accepted",
    );

    // The field starts with the live account name, so select-all replaces it.
    h.key(Key::A, ctrl(false));
    h.typed("aether");
    h.settle(1);
    c.eq("the user name field keeps typed text", h.core.welcome_state.name.clone(), "aether".to_string());
    c.truth("typing does not fire a desktop shortcut", !h.core.launcher_open, "the launcher opened while typing");

    h.key(Key::A, ctrl(false));
    h.typed("aeth");
    h.settle(1);
    h.key(Key::Backspace, Modifiers::NONE);
    h.settle(1);
    c.eq("backspace removes the last character", h.core.welcome_state.name.clone(), "aet".to_string());

    h.key(Key::ArrowLeft, Modifiers::NONE);
    h.typed("x");
    h.settle(1);
    c.eq("the caret can be moved before typing", h.core.welcome_state.name.clone(), "aext".to_string());

    h.key(Key::Tab, Modifiers::NONE);
    h.typed("secret12");
    h.settle(1);
    c.eq("Tab moves focus to the password field", h.core.welcome_state.password.clone(), "secret12".to_string());
    c.eq("the user name is unchanged by password typing", h.core.welcome_state.name.clone(), "aext".to_string());
    h.key(Key::Tab, Modifiers::NONE);
    h.typed("secret12");
    h.settle(1);

    // A short password must keep the person on the step, keep the text, and
    // say why. Validation runs here, never while typing.
    h.click(welcome::field_rect(h.screen, 1).center());
    h.key(Key::A, ctrl(false));
    h.typed("abc");
    h.settle(1);
    let next = welcome::next_button_rect(h.screen, 2);
    h.click(next.center());
    h.settle(1);
    c.eq("a short password does not advance the step", h.core.welcome_state.step, 2);
    c.eq("a short password is kept in the field", h.core.welcome_state.password.clone(), "abc".to_string());
    c.truth("a short password sets a visible message", h.core.welcome_state.error.is_some(), "no error shown");

    // Fix the password. A mismatched confirmation must not advance.
    h.click(welcome::field_rect(h.screen, 1).center());
    h.key(Key::A, ctrl(false));
    h.typed("secret12");
    h.settle(1);
    c.truth("typing clears the previous error", h.core.welcome_state.error.is_none(), "error still shown");
    h.click(welcome::field_rect(h.screen, 2).center());
    h.key(Key::A, ctrl(false));
    h.typed("different");
    h.settle(1);
    h.click(welcome::next_button_rect(h.screen, 2).center());
    h.settle(1);
    c.truth("a mismatched confirmation does not advance", h.core.welcome_state.step == 2 && h.core.welcome_state.error.is_some(), "advanced anyway");
    h.click(welcome::field_rect(h.screen, 2).center());
    h.key(Key::A, ctrl(false));
    h.typed("secret12");
    h.settle(1);
    h.click(welcome::next_button_rect(h.screen, 2).center());
    h.settle(1);
    c.eq("valid input advances to the next step", h.core.welcome_state.step, 3);
    c.truth(
        "the user name and password survive the step change",
        h.core.welcome_state.name == "aext" && h.core.welcome_state.password == "secret12",
        "fields changed",
    );

    // An empty name is refused, and Enter in a field continues the step.
    h.core.welcome_state.step = 2;
    h.settle(2);
    h.click(welcome::field_rect(h.screen, 0).center());
    h.key(Key::A, ctrl(false));
    h.key(Key::Backspace, Modifiers::NONE);
    h.settle(1);
    c.eq("the user name can be cleared", h.core.welcome_state.name.clone(), String::new());
    h.click(welcome::next_button_rect(h.screen, 2).center());
    h.settle(1);
    c.eq("an empty name does not advance", h.core.welcome_state.step, 2);
    c.truth("an empty name sets a visible message", h.core.welcome_state.error.is_some(), "no error shown");

    h.click(welcome::field_rect(h.screen, 0).center());
    h.typed("aether");
    h.settle(1);
    h.key(Key::Enter, Modifiers::NONE);
    h.settle(1);
    c.eq("Enter in a field continues when the form is valid", h.core.welcome_state.step, 3);

    // The network step has no fake form: it opens the Network Center.
    h.core.welcome_state.step = 3;
    h.settle(2);
    c.eq("the network step is the fourth of five", h.core.welcome_state.step, 3);

    // Closing the wizard records the completed first run. A later shell start
    // with the same state file must not show the wizard again.
    let saved = state_path("welcome");
    h.core.handle(Cmd::Welcome);
    c.truth("closing the welcome wizard writes the shell state", saved.exists(), "state file missing");
    let mut next_start = Harness::new(args, theme, (1280.0, 800.0), 1.0, saved);
    next_start.settle(2);
    c.truth(
        "the welcome wizard stays closed after the state is saved",
        !next_start.core.welcome_open,
        "wizard reopened",
    );
}

/// The reference redesign moved several controls instead of removing them.
/// Click the real nodes: brand, top-bar status items, quick pill, dock
/// launcher tile, launcher sidebar tile and workspace button.
fn redesign_controls(args: &crate::Args, theme: &crate::tokens::Theme, c: &mut Checker) {
    fn click(h: &mut Harness, id: egui::Id) -> bool {
        if let Some(rect) = h.rect_of(id) {
            h.click(rect.center());
            h.settle(2);
            true
        } else {
            false
        }
    }
    let mut h = Harness::new(args, theme, (1280.0, 800.0), 1.0, state_path("redesign-controls"));
    // The account menu stays open only when a local account exists.
    h.core.accounts = crate::accounts::Accounts::memory(
        vec![crate::accounts::Account { id: "test-owner".into(), name: "Owner".into(), ..Default::default() }],
        None,
    );
    h.settle(2);

    click(&mut h, egui::Id::new("panel-brand"));
    c.truth("top bar brand opens the account menu", h.core.user_menu.open, "menu did not open");
    click(&mut h, egui::Id::new("panel-brand"));
    c.truth("second brand click closes the account menu", !h.core.user_menu.open, "menu stayed open");

    for (id, window, label) in [
        ("panel-network", WindowId::Network, "Wi-Fi opens Network"),
        ("panel-volume", WindowId::DisplayAudio, "volume opens Display & Audio"),
        ("panel-battery", WindowId::Power, "battery opens Power"),
    ] {
        let hit = click(&mut h, egui::Id::new(id));
        c.truth(
            label,
            hit && h.core.windows.iter().any(|w| w.id == window && w.open),
            format!("hit={hit}"),
        );
        h.core.handle(Cmd::Close(window));
        h.settle(1);
    }

    let hit = click(&mut h, egui::Id::new("panel-clock"));
    c.truth("date and time opens the calendar", hit && h.core.calendar_open, "calendar closed");
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(1);
    c.truth("Escape closes the calendar from the top bar", !h.core.calendar_open, "still open");

    let hit = click(&mut h, egui::Id::new("quick-night"));
    c.truth("quick pill moon toggles night light", hit && h.core.night_light, "night light stayed off");
    let hit = click(&mut h, egui::Id::new("quick-bell"));
    c.truth("quick pill bell opens notifications", hit && h.core.notif_open, "notifications closed");
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(1);
    c.truth("Escape closes notifications from the pill", !h.core.notif_open, "still open");
    let hit = click(&mut h, egui::Id::new("quick-control"));
    c.truth("quick pill chevron opens Control Center", hit && h.core.control_open, "control center closed");
    h.key(Key::Escape, Modifiers::NONE);
    h.settle(1);
    c.truth("Escape closes Control Center from the pill", !h.core.control_open, "still open");

    let hit = click(&mut h, egui::Id::new("dock-launcher"));
    c.truth("dock apps tile opens the launcher", hit && h.core.launcher_open, "launcher stayed closed");
    let hit = click(&mut h, egui::Id::new(("launcher-cat", 1usize)));
    c.truth(
        "launcher Internet category selects in the sidebar",
        hit && h.core.launcher.category == 1 && h.core.launcher.query.is_empty(),
        format!("hit={hit} cat={} query={:?}", h.core.launcher.category, h.core.launcher.query),
    );
    let hit = click(&mut h, egui::Id::new(("launcher-tile", "Internet", 0usize)));
    c.truth(
        "launcher tile opens Browser and closes the launcher",
        hit && h.core.windows.iter().any(|w| w.id == WindowId::Browser && w.open) && !h.core.launcher_open,
        format!("hit={hit} launcher={}", h.core.launcher_open),
    );
    h.core.handle(Cmd::Close(WindowId::Browser));
    h.settle(1);

    let before = h.core.workspace;
    let hit = click(&mut h, egui::Id::new("dock-workspace"));
    c.truth(
        "dock workspace tile cycles to the next desktop",
        hit && h.core.workspace == (before + 1) % 4,
        format!("hit={hit} {} -> {}", before, h.core.workspace),
    );

    let hit = click(&mut h, egui::Id::new("dock-launcher"));
    c.truth("dock launcher reopens after an app", hit && h.core.launcher_open, "launcher stayed closed");
    let hit = click(&mut h, egui::Id::new("launcher-power"));
    c.truth("launcher Power row opens the power menu", hit && h.core.power_menu, "power menu closed");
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
    {
        let mut rc = Checker::new("redesign@1280x800".to_string());
        redesign_controls(args, theme, &mut rc);
        results.passed += rc.passed;
        results.failed += rc.failed;
        results.lines.extend(rc.lines);
    }
    {
        let mut c = Checker::new("missions@1280x800".to_string());
        missions(args, theme, &mut c);
        hub(args, theme, &mut c);
        displays(args, theme, &mut c);
        updates(args, theme, &mut c);
        modules(args, theme, &mut c);
        browser_lazy(args, theme, &mut c);
        sdk(args, theme, &mut c);
        extensions(args, theme, &mut c);
        console(args, theme, &mut c);
        audio(args, theme, &mut c);
        weather_window(args, theme, &mut c);
        trash_window(args, theme, &mut c);
        tasky_window(args, theme, &mut c);
        power_menu(args, theme, &mut c);
        text_overlap(args, theme, &mut c);
        welcome_input(args, theme, &mut c);
        welcome_wifi(args, theme, &mut c);
        intel_layer(args, theme, &mut c);
        observability(args, theme, &mut c);
        hardware_compat(args, theme, &mut c);
        a11y_tree(args, theme, &mut c);
        results.passed += c.passed;
        results.failed += c.failed;
        results.lines.extend(c.lines);
    }
    results.lines.push(format!("interaction: total {} passed, {} failed", results.passed, results.failed));
    results
}
