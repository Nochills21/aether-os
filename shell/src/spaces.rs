//! Aether Spaces: activity profiles that own a desktop arrangement, pinned
//! applications, wallpaper, notification rules, power profile and an optional
//! Aether workflow.
//!
//! A Space never starts a second copy of an application. Switching snapshots the
//! live window geometry, stores it with the Space being left, and hands the
//! destination's saved geometry back to the shell. Windows that do not belong to
//! the destination are hidden on another desktop, never closed: their process
//! and unsaved state stay exactly where they were.
//!
//! Everything here is model and decision. `app.rs` applies a `Switch` to the
//! real windows; `support.rs` drives the same decisions against a scripted
//! desktop for the `--test-spaces` harness.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::app::WindowId;
use crate::power::Profile;
use crate::prefs::Wallpaper;
use crate::tokens::Mode;

mod engine;
mod support;

pub use engine::MAX_SPACES;
pub use support::{demo_spaces, self_test};

/// The order the sidebar lists, and the badges beside each name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Overview,
    Spaces,
    Layout,
    Focus,
}

impl Section {
    pub const ALL: [Section; 4] = [Section::Overview, Section::Spaces, Section::Layout, Section::Focus];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Spaces => "Spaces",
            Section::Layout => "Layout",
            Section::Focus => "Focus",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Section::Overview => "Every activity, the desktop behind it, and the one in front of you.",
            Section::Spaces => "Built-in profiles and your own, each with its own resources and workflow.",
            Section::Layout => "Desktops, window placement, groups and pinned applications.",
            Section::Focus => "What switching does, what may trigger it, and what Aether may prepare.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProfileKind {
    Study,
    Work,
    Gaming,
    Personal,
    Creative,
    Custom,
}

impl ProfileKind {
    pub const ALL: [ProfileKind; 6] = [
        ProfileKind::Study,
        ProfileKind::Work,
        ProfileKind::Gaming,
        ProfileKind::Personal,
        ProfileKind::Creative,
        ProfileKind::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ProfileKind::Study => "Study",
            ProfileKind::Work => "Work",
            ProfileKind::Gaming => "Gaming",
            ProfileKind::Personal => "Personal",
            ProfileKind::Creative => "Creative",
            ProfileKind::Custom => "Custom",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            ProfileKind::Study => "Reading, notes and one quiet assistant beside the page.",
            ProfileKind::Work => "Three desktops of productivity tools, notifications intact.",
            ProfileKind::Gaming => "One full-screen desktop, performance power, notifications held.",
            ProfileKind::Personal => "A light desktop for messages, files and the people nearby.",
            ProfileKind::Creative => "Files and monitors together, with a place for references.",
            ProfileKind::Custom => "A Space you shaped yourself. Every part is editable.",
        }
    }

    pub fn accent(self) -> &'static str {
        match self {
            ProfileKind::Study => "flow",
            ProfileKind::Work => "dusk",
            ProfileKind::Gaming => "meadow",
            ProfileKind::Personal => "flow",
            ProfileKind::Creative => "dusk",
            ProfileKind::Custom => "neutral",
        }
    }
}

/// A frame as a fraction of the screen, so a monitor change rescales instead of
/// leaving windows off-screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Frame {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_abs(x: f32, y: f32, w: f32, h: f32, screen: (f32, f32)) -> Self {
        let sw = screen.0.max(1.0);
        let sh = screen.1.max(1.0);
        Self { x: (x / sw).clamp(0.0, 1.0), y: (y / sh).clamp(0.0, 1.0), w: (w / sw).clamp(0.05, 1.0), h: (h / sh).clamp(0.05, 1.0) }
    }

    pub fn absolute(self, screen: (f32, f32)) -> (f32, f32, f32, f32) {
        let sw = screen.0.max(1.0);
        let sh = screen.1.max(1.0);
        let w = (self.w * sw).max(320.0).min(sw);
        let h = (self.h * sh).max(240.0).min(sh);
        let x = (self.x * sw).clamp(0.0, (sw - w).max(0.0));
        let y = (self.y * sh).clamp(0.0, (sh - h).max(0.0));
        (x, y, w, h)
    }

    /// After a monitor shrinks, a frame keeps its left/top and is pulled inside.
    pub fn reflow(self, screen: (f32, f32)) -> Self {
        let (x, y, w, h) = self.absolute(screen);
        Self::from_abs(x, y, w, h, screen)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notify {
    All,
    Important,
    None,
}

impl Notify {
    pub const ALL: [Notify; 3] = [Notify::All, Notify::Important, Notify::None];

    pub fn label(self) -> &'static str {
        match self {
            Notify::All => "Everything",
            Notify::Important => "Important only",
            Notify::None => "Nothing",
        }
    }

    pub fn detail(self) -> &'static str {
        match self {
            Notify::All => "Every notification arrives and pops up.",
            Notify::Important => "Only completions and warnings are kept; the rest wait in the centre.",
            Notify::None => "Nothing interrupts this Space. The centre still records what came in.",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Notify::All => Notify::Important,
            Notify::Important => Notify::None,
            Notify::None => Notify::All,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Startup {
    Restore,
    Fresh,
    PinnedOnly,
}

impl Startup {
    pub const ALL: [Startup; 3] = [Startup::Restore, Startup::Fresh, Startup::PinnedOnly];

    pub fn label(self) -> &'static str {
        match self {
            Startup::Restore => "Restore last layout",
            Startup::Fresh => "Start with nothing open",
            Startup::PinnedOnly => "Open pinned apps only",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Startup::Restore => Startup::PinnedOnly,
            Startup::PinnedOnly => Startup::Fresh,
            Startup::Fresh => Startup::Restore,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trigger {
    Manual,
    OnLogin,
    TimeWindow(u8, u8),
    OnBatteryLow(u8),
}

impl Trigger {
    pub fn label(&self) -> String {
        match self {
            Trigger::Manual => "Manual only".into(),
            Trigger::OnLogin => "When this session starts".into(),
            Trigger::TimeWindow(start, end) => format!("Between {start:02}:00 and {end:02}:00"),
            Trigger::OnBatteryLow(percent) => format!("When the battery is below {percent}%"),
        }
    }

    pub fn key(&self) -> String {
        match self {
            Trigger::Manual => "manual".into(),
            Trigger::OnLogin => "login".into(),
            Trigger::TimeWindow(a, b) => format!("time:{a}-{b}"),
            Trigger::OnBatteryLow(p) => format!("battery:{p}"),
        }
    }

    pub fn summary(&self) -> String {
        match self {
            Trigger::Manual => "You switch by hand, from here or the keyboard.".into(),
            Trigger::OnLogin => "Aether opens this Space once when the session starts.".into(),
            Trigger::TimeWindow(a, b) => format!("Aether offers this Space between {a:02}:00 and {b:02}:00; it asks before switching."),
            Trigger::OnBatteryLow(p) => format!("Aether offers this Space below {p}% battery; it asks before switching."),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct WindowPlan {
    pub id: WindowId,
    pub workspace: usize,
    pub frame: Frame,
    pub open: bool,
    pub group: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Space {
    pub id: String,
    pub name: String,
    pub profile: ProfileKind,
    pub builtin: bool,
    pub wallpaper: Wallpaper,
    pub mode: Mode,
    pub desktops: usize,
    pub desktop_names: Vec<String>,
    pub pinned: Vec<WindowId>,
    pub tiling: bool,
    pub windows: Vec<WindowPlan>,
    pub notify: Notify,
    pub dnd: bool,
    pub power: Profile,
    pub startup: Startup,
    pub workflow: String,
    pub triggers: Vec<Trigger>,
    pub auto: bool,
}

impl Space {
    pub fn desktop_name(&self, index: usize) -> String {
        self.desktop_names.get(index).cloned().filter(|name| !name.is_empty()).unwrap_or_else(|| format!("Desktop {}", index + 1))
    }

    pub fn enabled(&self) -> usize {
        self.windows.iter().filter(|window| window.open).count()
    }

    pub fn pinned_label(&self) -> String {
        if self.pinned.is_empty() {
            "No pinned apps".into()
        } else {
            self.pinned.iter().map(|id| id.title()).collect::<Vec<_>>().join(" · ")
        }
    }

    pub fn trigger_label(&self) -> String {
        if !self.auto {
            return "Manual only".into();
        }
        self.triggers.iter().find(|trigger| !matches!(trigger, Trigger::Manual)).map(|trigger| trigger.label()).unwrap_or_else(|| "Manual only".into())
    }
}

/// One window as it exists on the live desktop right now.
#[derive(Clone, PartialEq, Debug)]
pub struct LiveWindow {
    pub id: WindowId,
    pub open: bool,
    pub workspace: usize,
    pub frame: Frame,
    pub group: Option<String>,
}

/// A snapshot of what a person is looking at, captured before a switch.
#[derive(Clone, PartialEq, Debug)]
pub struct Live {
    pub screen: (f32, f32),
    pub workspace: usize,
    pub tiling: bool,
    pub wallpaper: Wallpaper,
    pub mode: Mode,
    pub windows: Vec<LiveWindow>,
}

impl Live {
    pub fn blank(screen: (f32, f32)) -> Self {
        Self { screen, workspace: 0, tiling: false, wallpaper: Wallpaper::Flow, mode: Mode::Dark, windows: Vec::new() }
    }

    pub fn window(&self, id: WindowId) -> Option<&LiveWindow> {
        self.windows.iter().find(|window| window.id == id)
    }

    pub fn open(&self) -> usize {
        self.windows.iter().filter(|window| window.open).count()
    }
}

/// What the shell should apply. `windows` is the complete desired state for
/// every application: open windows are shown on their desktop, closed ones are
/// only hidden and keep their state.
#[derive(Clone, PartialEq, Debug)]
pub struct Switch {
    pub space_id: String,
    pub name: String,
    pub profile: ProfileKind,
    pub wallpaper: Wallpaper,
    pub mode: Mode,
    pub desktops: usize,
    pub workspace: usize,
    pub tiling: bool,
    pub pinned: Vec<WindowId>,
    pub windows: Vec<WindowPlan>,
    pub notify: Notify,
    pub dnd: bool,
    pub power: Profile,
    pub startup: Startup,
    pub workflow: String,
    pub restored: bool,
    pub steps: Vec<String>,
    pub ai: bool,
}

impl Switch {
    pub fn open_count(&self) -> usize {
        self.windows.iter().filter(|window| window.open).count()
    }

    pub fn desktop_name(&self, index: usize) -> String {
        format!("Desktop {}", index + 1)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Event {
    pub at: String,
    pub action: String,
    pub detail: String,
    pub ok: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    pub space_id: String,
    pub name: String,
    pub body: String,
    pub steps: Vec<String>,
    pub sensitive: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Check {
    pub label: String,
    pub ok: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.checks.iter().all(|check| check.ok)
    }

    pub fn passed(&self) -> usize {
        self.checks.iter().filter(|check| check.ok).count()
    }
}

/// The only mutable state. The five built-in Spaces exist from the first frame;
/// custom Spaces are appended and every one of them is bounded by what the
/// session can hold, not by a plan tier.
pub struct Spaces {
    pub section: Section,
    pub spaces: Vec<Space>,
    pub active: usize,
    pub snapshots: Vec<Option<Live>>,
    pub screen: (f32, f32),
    pub pending: Option<Switch>,
    pub last_switch: Option<Switch>,
    pub report: Option<Report>,
    pub plan: Option<Plan>,
    pub request: String,
    pub notice: Option<String>,
    pub events: Vec<Event>,
    pub flash: Option<(String, Instant)>,
    pub drag: Option<WindowId>,
    pub selected: usize,
    pub name_input: String,
    pub workflow_input: String,
    pub last_live: Live,
    pub switches: u32,
    pub suppressed: u32,
    pub recovered: bool,
    pub login_done: bool,
    pub last_trigger: Option<(String, u8)>,
    pub path: Option<PathBuf>,
    pub saved: bool,
}

impl Spaces {
    /// Five profiles, no process started, no file written.
    pub fn new() -> Self {
        let spaces = engine::default_spaces();
        let snapshots = spaces.iter().map(|_| None).collect::<Vec<_>>();
        let spaces_count = spaces.len();
        let active = spaces.iter().position(|space| space.profile == ProfileKind::Study).unwrap_or(0);
        let mut state = Self {
            section: Section::Overview,
            spaces,
            active,
            snapshots,
            screen: (1280.0, 800.0),
            pending: None,
            last_switch: None,
            report: None,
            plan: None,
            request: String::new(),
            notice: None,
            events: Vec::new(),
            flash: None,
            drag: None,
            selected: 0,
            name_input: String::new(),
            workflow_input: String::new(),
            last_live: Live::blank((1280.0, 800.0)),
            switches: 0,
            suppressed: 0,
            recovered: false,
            login_done: false,
            last_trigger: None,
            path: None,
            saved: false,
        };
        state.selected = state.active;
        state.events.push(Event {
            at: "09:02".into(),
            action: "spaces".into(),
            detail: format!("{spaces_count} Spaces ready · no window started twice"),
            ok: true,
        });
        state
    }

    /// Load a previously saved session, or start with the built-ins when there
    /// is nothing to read. A corrupt file never erases the defaults.
    pub fn load(path: Option<&Path>) -> Self {
        let mut state = Self::new();
        state.path = path.map(Path::to_path_buf);
        let Some(path) = path else {
            return state;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return state;
        };
        match engine::decode(&text) {
            Ok((spaces, active, section)) if !spaces.is_empty() => {
                state.snapshots = spaces.iter().map(|_| None).collect();
                state.spaces = spaces;
                state.active = active.min(state.spaces.len().saturating_sub(1));
                state.selected = state.active;
                state.section = section;
                state.recovered = true;
                state.notice = Some(format!("Recovered {} Spaces from the last session", state.spaces.len()));
            }
            Ok(_) => {}
            Err(error) => {
                state.notice = Some(format!("The saved Spaces file could not be read ({error}); built-in profiles are loaded instead"));
            }
        }
        state
    }

    pub fn save(&mut self) {
        let Some(path) = self.path.clone() else { return };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match engine::encode(&self.spaces, self.active, self.section) {
            Ok(text) => {
                if std::fs::write(&path, text).is_ok() {
                    self.saved = true;
                }
            }
            Err(error) => self.notice = Some(error),
        }
    }

    pub fn active_space(&self) -> &Space {
        &self.spaces[self.active]
    }

    pub fn space(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|space| space.id == id)
    }

    pub fn space_mut(&mut self, id: &str) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|space| space.id == id)
    }

    pub fn selected_space(&self) -> &Space {
        &self.spaces[self.selected.min(self.spaces.len() - 1)]
    }

    pub fn custom_count(&self) -> usize {
        self.spaces.iter().filter(|space| !space.builtin).count()
    }

    pub fn observe(&mut self, live: &Live) {
        self.last_live = live.clone();
        self.screen = live.screen;
    }

    /// Apply edited settings to the Space that is already active without
    /// counting it as a switch or overwriting its saved layout.
    pub fn reapply(&mut self) -> bool {
        engine::reapply(self)
    }

    pub fn take_switch(&mut self) -> Option<Switch> {
        self.pending.take()
    }

    pub fn switch_to(&mut self, index: usize) -> bool {
        let live = self.last_live.clone();
        engine::switch_index(self, index, &live)
    }

    pub fn switch_by_id(&mut self, id: &str) -> bool {
        let live = self.last_live.clone();
        engine::switch_id(self, id, &live)
    }

    pub fn next(&mut self) -> bool {
        let index = (self.active + 1) % self.spaces.len();
        self.switch_to(index)
    }

    pub fn previous(&mut self) -> bool {
        let index = (self.active + self.spaces.len() - 1) % self.spaces.len();
        self.switch_to(index)
    }

    pub fn create_space(&mut self, name: &str) -> bool {
        engine::create_space(self, name)
    }

    pub fn delete_space(&mut self, id: &str) -> bool {
        engine::delete_space(self, id)
    }

    pub fn move_space(&mut self, from: usize, to: usize) -> bool {
        engine::move_space(self, from, to)
    }

    pub fn plan_for(&mut self, request: &str) -> bool {
        engine::plan_for(self, request)
    }

    pub fn execute_plan(&mut self, approved: bool) -> bool {
        engine::execute_plan(self, approved)
    }

    pub fn tick(&mut self, hour: u8, battery: u8) -> bool {
        engine::tick(self, hour, battery)
    }

    pub fn verify(&mut self, live: &Live, dnd: bool, power_ok: bool) {
        engine::verify(self, live, dnd, power_ok)
    }

    /// Notification centre gate: nothing pops while Do Not Disturb or a silent
    /// notification preference is set.
    pub fn silenced(&self) -> bool {
        let space = self.active_space();
        space.dnd || space.notify == Notify::None
    }

    pub fn suppress(&mut self) {
        self.suppressed = self.suppressed.saturating_add(1);
    }

    pub fn drag_window(&mut self, id: WindowId) {
        self.drag = Some(id);
    }

    pub fn drop_window(&mut self, workspace: usize) -> bool {
        let Some(id) = self.drag.take() else { return false };
        engine::move_window(self, id, workspace)
    }

    pub fn toggle_pin(&mut self, id: WindowId) -> bool {
        let space = &mut self.spaces[self.active];
        if let Some(index) = space.pinned.iter().position(|pinned| *pinned == id) {
            space.pinned.remove(index);
            true
        } else {
            if space.pinned.len() >= 6 {
                self.notice = Some("Six pinned applications is the limit for one Space.".into());
                return false;
            }
            space.pinned.push(id);
            true
        }
    }

    pub fn hint(&self) -> Option<(String, String)> {
        let space = self.active_space();
        if self.spaces.len() > 1 && self.custom_count() == 0 {
            return Some((
                "Make this machine yours".into(),
                "Duplicate a profile from Spaces and change its wallpaper, desktops or workflow. Every Space reuses the same applications.".into(),
            ));
        }
        if space.workflow.is_empty() {
            return Some((
                format!("{} has no Aether workflow", space.name),
                "Add one in Focus and Aether can prepare the Space — switch, open the right windows and set the mood — after you approve the plan.".into(),
            ));
        }
        if self.report.as_ref().is_some_and(|report| !report.ok()) {
            return Some(("The last switch did not land exactly".into(), "Aether verified what it could and kept the windows it could not place instead of closing them.".into()));
        }
        None
    }
}
