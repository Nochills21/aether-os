//! Shell core: state, the desktop layer, the panel and dock, floating windows,
//! overlays and the frame loop. Every colour, size and radius comes from
//! `Theme`, which is parsed from design/theme.toml at startup and on demand.

use crate::capture;
use crate::fonts::{self, Type};
use crate::prefs::{DockPosition, DockSize, DockStyle, Wallpaper};
use crate::tokens::{self, Mode, Theme};
use crate::widgets::{self, Focus, Icon};
use crate::Args;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum WindowId {
    Files,
    FilesTab,
    Settings,
    Monitor,
    Assistant,
    Store,
    Recovery,
    Hardware,
    Power,
    Connect,
    Network,
    DisplayAudio,
    Dev,
    Gaming,
    Browser,
    Spaces,
    Skills,
    Organization,
    Builder,
    Terminal,
    Timeline,
    Hub,
    Weather,
    Trash,
    Tasky,
    Calendar,
}

impl WindowId {
    pub fn title(self) -> &'static str {
        match self {
            WindowId::Files => "Files - design",
            WindowId::FilesTab => "Files - design (tabs)",
            WindowId::Settings => "Settings",
            WindowId::Monitor => "System Monitor",
            WindowId::Assistant => "Aether",
            WindowId::Store => "Aether Store",
            WindowId::Recovery => "Aether Recovery",
            WindowId::Hardware => "Aether Hardware",
            WindowId::Power => "Aether Power",
            WindowId::Connect => "Aether Connect",
            WindowId::Network => "Aether Network Center",
            WindowId::DisplayAudio => "Aether Display & Audio",
            WindowId::Dev => "Aether Dev",
            WindowId::Gaming => "Aether Gaming",
            WindowId::Browser => "Zen-Lite",
            WindowId::Spaces => "Aether Spaces",
            WindowId::Skills => "Aether Flow - Skills",
            WindowId::Organization => "Aether Organization",
            WindowId::Builder => "Aether Image Builder",
            WindowId::Terminal => "Aether Terminal",
            WindowId::Timeline => "Activity Timeline",
            WindowId::Hub => "Aether Hub",
            WindowId::Weather => "Weather",
            WindowId::Trash => "Trash",
            WindowId::Tasky => "Tasky",
            WindowId::Calendar => "Calendar",
        }
    }
    pub fn app_name(self) -> &'static str {
        match self {
            WindowId::Files => "Files",
            WindowId::FilesTab => "Files",
            WindowId::Settings => "Settings",
            WindowId::Monitor => "System Monitor",
            WindowId::Assistant => "Aether AI",
            WindowId::Store => "Aether Store",
            WindowId::Recovery => "Aether Recovery",
            WindowId::Hardware => "Aether Hardware",
            WindowId::Power => "Aether Power",
            WindowId::Connect => "Aether Connect",
            WindowId::Network => "Network",
            WindowId::DisplayAudio => "Displays & Audio",
            WindowId::Dev => "Aether Dev",
            WindowId::Gaming => "Aether Gaming",
            WindowId::Browser => "Zen-Lite",
            WindowId::Spaces => "Aether Spaces",
            WindowId::Skills => "Aether Flow",
            WindowId::Organization => "Aether Organization",
            WindowId::Builder => "Aether Image Builder",
            WindowId::Terminal => "Aether Terminal",
            WindowId::Timeline => "Activity",
            WindowId::Hub => "Hub",
            WindowId::Weather => "Weather",
            WindowId::Trash => "Trash",
            WindowId::Tasky => "Tasky",
            WindowId::Calendar => "Calendar",
        }
    }
    /// Lower-case key used by the palette, the terminal and saved sessions.
    pub fn key(self) -> &'static str {
        match self {
            WindowId::Files => "files",
            WindowId::FilesTab => "files-tab",
            WindowId::Settings => "settings",
            WindowId::Monitor => "monitor",
            WindowId::Assistant => "assistant",
            WindowId::Store => "store",
            WindowId::Recovery => "recovery",
            WindowId::Hardware => "hardware",
            WindowId::Power => "power",
            WindowId::Connect => "connect",
            WindowId::Network => "network",
            WindowId::DisplayAudio => "display",
            WindowId::Dev => "dev",
            WindowId::Gaming => "gaming",
            WindowId::Browser => "browser",
            WindowId::Spaces => "spaces",
            WindowId::Skills => "skills",
            WindowId::Organization => "organization",
            WindowId::Builder => "builder",
            WindowId::Terminal => "terminal",
            WindowId::Timeline => "activity",
            WindowId::Hub => "hub",
            WindowId::Weather => "weather",
            WindowId::Trash => "trash",
            WindowId::Tasky => "tasky",
            WindowId::Calendar => "calendar",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        WindowId::all().into_iter().find(|id| id.key() == key)
    }
    pub fn all() -> [WindowId; 26] {
        [WindowId::Files, WindowId::FilesTab, WindowId::Monitor, WindowId::Settings, WindowId::Assistant, WindowId::Store, WindowId::Recovery, WindowId::Hardware, WindowId::Power, WindowId::Connect, WindowId::Network, WindowId::DisplayAudio, WindowId::Dev, WindowId::Gaming, WindowId::Browser, WindowId::Spaces, WindowId::Skills, WindowId::Organization, WindowId::Builder, WindowId::Terminal, WindowId::Timeline, WindowId::Hub, WindowId::Weather, WindowId::Trash, WindowId::Tasky, WindowId::Calendar]
    }
}

#[derive(Clone, Debug)]
pub struct FloatingWindow {
    pub id: WindowId,
    pub rect: Rect,
    pub open: bool,
    pub z: u8,
    pub maximized: bool,
    pub restore: Option<Rect>,
    pub workspace: usize,
    pub anim: f32,
    pub minimized: bool,
}

impl FloatingWindow {
    fn new(id: WindowId, rect: Rect) -> Self {
        Self { id, rect, open: false, z: 1, maximized: false, restore: None, workspace: 0, anim: 0.0, minimized: false }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OsdKind {
    Volume,
    Brightness,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Ask before permanently deleting one item from the trash.
    TrashForever(String),
    /// Ask before permanently deleting everything in the trash.
    TrashEmpty,
    Open(WindowId),
    Close(WindowId),
    Toggle(WindowId),
    Focus(WindowId),
    SetMode(Mode),
    ToggleMotion,
    ToggleNightLight,
    ReloadTokens,
    OpenLauncher(bool),
    OpenControl(bool),
    TextScale(f32),
    PixelsPerPoint(f32),
    Desktop(crate::desktop_settings::DesktopCmd),
    ResetAppearance,
    ShowMenu(Pos2, MenuKind),
    SetGlassMode(crate::materials::GlassMode),
    SetDockPosition(DockPosition),
    SetDockStyle(DockStyle),
    SetDockSize(DockSize),
    SetWallpaper(Wallpaper),
    ToggleShortcuts,
    ToggleWidget,
    LockScreen,
    TryUnlock,
    /// Leave the lock screen of an account that has no password.
    UnlockWithoutPassword,
    /// From the power menu: "lock", "signout", "restart" or "shutdown".
    Power(&'static str),
    CycleDockPosition,
    ToggleDockStyle,
    ToggleDockSize,
    CycleWallpaper,
    Workspace(usize),
    ToggleTiling,
    SnapWindow(WindowId, u8),
    ToggleNotifications(bool),
    ToggleCalendar(bool),
    DismissNotice(u64),
    ClearNotices,
    NudgeVolume(f32),
    NudgeBrightness(f32),
    Switcher(bool),
    SwitcherCommit,
    MonthStep(i32),
    SelectDay(u32),
    ToggleTransparency,
    ToggleContrast,
    CloseMenu,
    Toast(String),
    IntegrationAction(crate::integration::Action),
    RefreshIntegration,
    FocusSchedule(bool),
    Quit,
    Welcome,
    InstallAetherOS,
    /// Account menu, sign-in screen and per-user preferences (local only).
    AccountToggleMenu,
    AccountSignIn,
    AccountCreate,
    AccountSignedIn,
    AccountSignOut,
    AccountNew,
    AccountPasswordChange,
    AccountAvatar,
    AccountPref(String, String),
    Undo,
    Redo,
    FilesTrash(PathBuf),
    OpenPath(PathBuf),
    CopyPath(PathBuf),
    AskReset,
    AskReload,
    WindowDrag(WindowId, Vec2),
    WindowMaximize(WindowId),
    AssistantSend,
    AssistantAllow,
    AssistantDecline,
    AssistantStop,
    SkillNotify(String, String),
    ProcKill(u32),
    SettingsSection(usize),
    LauncherLaunch(usize),
    StoreInstall(String),
    StoreRemove(String),
    StoreUpdate(String),
    StoreUpdateAll,
    StoreRemoteAdd,
    StoreRemoteRemove(String),
    StoreOpen(String),
    RecoverySnapshotCreate,
    RecoverySnapshotRestore(String),
    RecoverySnapshotDelete(String),
    RecoveryRetention,
    RecoveryBackup(String),
    RecoveryVerify(String),
    RecoveryRestoreFiles(String),
    RecoveryPrepare(String),
    RecoveryTargetAdd,
    RecoveryRefresh,
    RecoveryUpdate(String),
    RecoveryUpdateAll,
    RecoveryRollback,
    RecoveryEnterEnvironment,
    RecoveryCheckFilesystem,
    RecoveryRebuildBootloader,
    RecoveryLoadLog,
    RecoveryCancel,
    HardwareRefresh,
    HardwareDiagnose(String),
    HardwareDiagnoseAll,
    HardwareInstall(String),
    HardwareFirmwareCheck,
    HardwareFirmwareUpdate,
    HardwareExport,
    HardwareCancel,
    PowerRefresh,
    PowerProfile(crate::power::Profile),
    PowerSuspend,
    PowerBackground(u8),
    PowerAppPolicy(usize),
    PowerPlan,
    PowerPlanTrip,
    PowerPlanApply,
    PowerPlanDismiss,
    PowerThreshold(u8),
    PowerToggleDim(bool),
    PowerBrightness(u8),
    PowerAutoSwitch(bool),
    PowerAcProfile,
    PowerBatteryProfile,
    ConnectRefresh,
    ConnectBeginPair(String),
    ConnectConfirmPair(String),
    ConnectCancelPair,
    ConnectQr(String),
    ConnectRevoke(String),
    ConnectToggle(String),
    ConnectCapability(String, crate::connect::Capability, bool),
    ConnectSend(String, String),
    ConnectPause(u64),
    ConnectResume(u64),
    ConnectCancelTransfer(u64),
    ConnectPlan(String),
    ConnectPlanRun,
    ConnectPlanDismiss,
    SpacesSwitch(String),
    SpacesNext,
    SpacesPrevious,
    SpacesCreate,
    SpacesDelete(String),
    SpacesPin(WindowId),
    SpacesMove(WindowId, usize),
    SpacesReapply,
    SpacesPlan(String),
    SpacesPlanRun,
    SpacesPlanDismiss,
    Palette(bool),
    PaletteRun,
    PaletteKind(bool),
    ShortcutsOpen(bool),
    ShortcutBind(String, String),
    ShortcutReset(String),
    ShortcutResetAll,
    TerminalSubmit,
    TerminalKill,
    TerminalClear,
    TerminalNewTab,
    TerminalCloseTab(usize),
    TerminalTab(usize),
    TerminalConfirm(bool),
    TerminalFont(f32),
    TerminalCursor,
    TerminalColors,
    TerminalOpacity(f32),
    TimelineRecord(bool),
    TimelineClear,
    TimelineOpen(String),
    WorkspaceCreate(String),
    WorkspaceRename(usize, String),
    WorkspaceDelete(usize),
    WorkspaceNext,
    WorkspacePrev,
    WindowLayout(usize),
    WindowMinimize(WindowId),
    WindowSnapZone(WindowId, u8),
    NotificationMarkAllRead,
    GroupsOpen(bool),
    GroupCreate(String),
    GroupRename(usize, String),
    GroupDelete(usize),
    GroupPin(usize),
    GroupAdd(usize, String),
    GroupRemove(usize, String),
    GroupApply(usize),
    GroupDesktop(usize),
    GroupSmart,
    IntelExec(String, Vec<(String, String)>),
    AutomationRun(u64),
    ClipboardCopyText(String),
    LibraryLaunch(String),
    ApplyProfile(crate::profiles::Effects),
    /// Read the real display list now.
    DisplaysScan,
    /// Apply a display list, for example one read by the watcher or fed by a test.
    DisplaysDetected(Vec<crate::displays::Display>),
    /// Put the shell window on this display.
    DisplaysMoveTo(String),
    /// Accept the update channel key.
    UpdatesTrust,
    /// Verify and stage the update from the channel.
    UpdatesFetch,
    /// Move a staged update to ready.
    UpdatesInstall,
    /// Put the ready update in the install folder. `None` means the folder the
    /// program runs from.
    UpdatesApply(Option<PathBuf>),
    QuitDialog,
    Confirm,
    CancelDialog,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuKind {
    Desktop,
    Dock,
    File,
}

#[derive(Clone, Debug)]
pub struct MenuState {
    pub anchor: Pos2,
    pub kind: MenuKind,
    pub target: Option<PathBuf>,
    pub focus: usize,
}

#[derive(Clone, Debug)]
pub struct Dialog {
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub action: &'static str,
    /// Where the dialog was requested. It is placed at the pointer and flips
    /// away from the screen edges; None centres it (keyboard, startup).
    pub anchor: Option<Pos2>,
    /// PID for a confirmed process termination; None for other actions.
    pub target: Option<u32>,
    /// Application id for store mutations; None for other actions.
    pub target_id: Option<String>,
}

pub struct ShellCore {
    pub theme: Theme,
    pub ty: Type,
    pub args: Args,
    pub windows: Vec<FloatingWindow>,
    pub active: Option<WindowId>,
    pub launcher_open: bool,
    pub control_open: bool,
    pub menu: Option<MenuState>,
    pub dialog: Option<Dialog>,
    pub toast: Option<(String, Instant)>,
    pub focus: Focus,
    pub reduced_motion: bool,
    pub night_light: bool,
    pub night_light_controller: crate::night_light::Controller,
    pub text_scale: f32,
    pub pixels_per_point: f32,
    pub workspace: usize,
    pub desktops: crate::workspaces::Workspaces,
    pub palette: crate::palette::Palette,
    pub shortcuts: crate::shortcuts::Shortcuts,
    pub shortcut_view: crate::screens::shortcuts::ShortcutView,
    pub shortcuts_open: bool,
    pub window_mgr: crate::windows::Manager,
    pub terminal: crate::terminal::Terminal,
    pub timeline: crate::activity::Timeline,
    pub timeline_view: crate::screens::timeline::TimelineView,
    pub groups: crate::groups::Groups,
    pub intel: crate::intel::Intel,
    pub focus_profiles: crate::focus::Focus,
    pub automations: crate::automations::Automations,
    pub clipboard: crate::clipboard::Clipboard,
    pub library: crate::library::Library,
    pub files2: crate::fileops::Files2,
    pub health: crate::health::Health,
    /// Which Linux services and fixed-argv tools this machine has (Batch B4).
    pub integration: crate::integration::Integration,
    /// Uptime, frame time, command time, memory and the trace (mission 57).
    pub obs: crate::observability::Observability,
    pub theme_studio: crate::theme_studio::Studio,
    pub widgets: crate::widgets_system::Widgets,
    pub profiles: crate::profiles::Profiles,
    pub a11y: crate::a11y::Accessibility,
    pub privacy: crate::privacy::Privacy,
    pub extensions: crate::extensions::Extensions,
    pub extrepo: crate::extrepo::Repository,
    pub console: crate::devconsole::Console,
    pub updates: crate::updates::Updates,
    pub capture: crate::capture_studio::Studio,
    pub displays: crate::displays::Displays,
    pub audio: crate::audio_center::AudioCenter,
    pub hub: crate::screens::hub::HubState,
    pub automation_busy: bool,
    pub clipboard_seen: Option<String>,
    pub clipboard_poll: Instant,
    pub dock_thumbs: crate::dock_thumbs::Thumbnails,
    /// The dock card that is open, with the rectangle drawn last frame.
    pub dock_card: Option<(usize, Rect)>,
    /// Demo and QA mode: keep this app's dock card open.
    pub dock_demo: Option<WindowId>,
    /// Demo and QA mode: one frame of the real window is saved when a
    /// thumbnail arrives. 0 = not yet, 1 = next frame, 2 = waiting, 3 = done.
    pub dock_shot: u8,
    /// The window rectangle in points, as the window system last reported it.
    pub window_rect: Option<(f32, f32, f32, f32)>,
    /// Distance from the outside of the window frame to its content, so a
    /// placement is where the content lands and not where the frame lands.
    pub window_chrome: Option<(f32, f32)>,
    /// A window placement the next frame sends to the window system.
    pub display_move: Option<crate::displays::Placement>,
    /// How many window moves the shell has asked the window system for.
    pub display_moves: u32,
    /// The saved home display is applied once, on the first real window frame.
    pub display_placed: bool,
    pub display_watch: crate::displays::Watch,
    /// Demo and QA mode for the display path.
    pub display_demo: bool,
    pub display_demo_step: u8,
    /// The accessibility tree of the last frame.
    pub a11y_tree: crate::a11y_tree::Tree,
    pub modules: crate::modules::Manager,
    /// Keep the developer log while its window is closed.
    pub console_pin: bool,
    /// `--memory-demo`: read this process and its children at each phase.
    pub memory_demo: bool,
    pub memory_step: usize,
    pub memory_started: Instant,
    pub memory_tick: Instant,
    pub memory_cycles: u32,
    pub memory_idle: Option<u64>,
    pub memory_meter: crate::memory::Meter,
    /// Demo and QA mode: print the tree, open an app, print it again.
    pub a11y_demo: bool,
    pub a11y_demo_step: u8,
    pub groups_open: bool,
    pub groups_view: crate::screens::groups::GroupsView,
    pub session: crate::session::Session,
    pub config_dir: PathBuf,
    pub file_index: Vec<crate::palette::Entry>,
    pub last_session_save: Instant,
    pub files: crate::screens::files::FilesState,
    pub settings: crate::screens::settings::SettingsState,
    pub monitor: crate::screens::monitor::MonitorState,
    pub assistant: crate::screens::assistant::AssistantState,
    pub skills_flow: crate::screens::skills::SkillsFlowState,
    pub launcher: crate::screens::launcher::LauncherState,
    pub store: crate::store::Store,
    pub recovery: crate::recovery::Recovery,
    pub hardware: crate::hardware::Hardware,
    pub power: crate::power::Power,
    pub connect: crate::connect::Connect,
    pub network: crate::network::Network,
    pub weather: crate::weather::Weather,
    pub trash_view: crate::screens::trash::TrashView,
    pub tasky: crate::tasky::Tasky,
    pub tasky_ai: crate::screens::tasky::AiState,
    pub calendar: crate::calendar::Calendar,
    pub calendar_view: crate::screens::calendar::View,
    pub display_audio: crate::display_audio::DisplayAudio,
    pub dev: crate::dev::Dev,
    pub gaming: crate::gaming::Gaming,
    pub browser: crate::browser::Browser,
    pub organization: crate::organization::Organization,
    pub builder: crate::builder::Builder,
    pub spaces: crate::spaces::Spaces,
    pub welcome_state: crate::screens::welcome::WelcomeState,
    /// Local accounts, the sign-in screen and the user menu.
    pub accounts: crate::accounts::Accounts,
    pub signin: crate::screens::accounts::SignInState,
    pub user_menu: crate::screens::accounts::UserMenuState,
    pub frames: u64,
    pub last_theme_error: Option<String>,
    pub pointer: Pos2,
    pub materials: crate::materials::Materials,
    pub glass_mode: crate::materials::GlassMode,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
    pub welcome_open: bool,
    /// Set when the first-run wizard closes: the desktop shows a short,
    /// real finishing screen (progress and current step) before it settles.
    pub setup_finish: Option<Instant>,
    pub backdrops: [Option<egui::TextureHandle>; 6],
    pub state_path: Option<std::path::PathBuf>,
    pub dock_position: DockPosition,
    pub dock_style: DockStyle,
    pub dock_size: DockSize,
    pub dock_pinned: Vec<WindowId>,
    pub dock_autohide: bool,
    pub wallpaper: Wallpaper,
    pub show_shortcuts: bool,
    pub clock_widget: bool,
    pub dock_hover: [f32; 7],
    pub locked: bool,
    pub lock_password: String,
    pub lock_error: Option<String>,
    pub lock_focus: bool,
    /// The account has no password, so the lock screen offers Unlock.
    pub lock_no_password: bool,
    /// Asks the system whether the account has a password; the test harness
    /// answers for a fixed account instead of the machine it runs on.
    pub account_probe: fn() -> Option<bool>,
    pub power_menu: bool,
    pub lock_attempts: crate::auth::Attempts,
    pub screen: Rect,
    pub tiling: bool,
    pub workspace_anim: f32,
    pub closing: Vec<(Rect, Instant)>,
    pub notices: crate::notifications::Center,
    pub notif_open: bool,
    pub calendar_open: bool,
    pub month_offset: i32,
    pub selected_day: Option<u32>,
    pub switcher: Option<usize>,
    pub switcher_alt: bool,
    pub volume: f32,
    pub brightness: f32,
    pub osd: Option<(OsdKind, Instant)>,
    pub enter_pressed: bool,
    pub shift_pressed: bool,
    /// Every persisted setting, including the ones that have no dedicated
    /// field above (scale, accent, pointer, widgets, custom wallpaper).
    pub prefs: crate::prefs::Prefs,
    /// The compositor this session runs under.
    pub compositor: crate::compositor::Kind,
    /// Displays as the compositor last reported them, or why it could not.
    pub outputs: Result<Vec<crate::compositor::Output>, String>,
    /// The scale chosen from pixel density, used while `prefs.scale` is auto.
    pub auto_scale: f32,
    /// True when the compositor scales the whole output, so the shell paints
    /// at the window system's native density instead of zooming itself.
    pub output_scaled: bool,
    /// Installed applications from .desktop entries.
    pub apps: Vec<crate::apps::DesktopApp>,
    pub app_usage: crate::apps::Usage,
    /// Installed-app scan running off the boot path; polled once per frame.
    app_scan: Option<std::sync::mpsc::Receiver<Vec<crate::apps::DesktopApp>>>,
    /// The person's own wallpaper picture, decoded once.
    pub custom_backdrop: Option<(PathBuf, egui::TextureHandle)>,
    /// What the last pointer or display change did, shown in Settings.
    pub settings_note: Option<(String, bool)>,
    /// Requests from the compositor's key bindings (see shell_ipc).
    pub ipc: Option<std::sync::mpsc::Receiver<String>>,
}

impl ShellCore {
    pub fn new(args: Args, theme: Theme) -> Self {
        let reduced = args.reduce_motion
            || std::env::var("AETHER_REDUCE_MOTION").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false)
            || system_reduced_motion();
        let ty = Type::new(theme.typ());
        let materials = crate::materials::Materials::locate(&theme.path)
            .unwrap_or_else(|e| panic!("Aether Flow materials: {e}"));
        // CLI beats environment, environment beats the saved file, and the
        // saved file beats the hardware recommendation. Accessibility toggles
        // in the file stay on unless a person turns them off in the UI.
        let saved = args.state_path.as_deref().map(crate::prefs::load);
        let glass_mode = args
            .glass
            .or_else(|| std::env::var("AETHER_GLASS_MODE").ok().and_then(|v| crate::materials::GlassMode::parse(&v)))
            .or(saved.as_ref().map(|p| p.glass))
            .unwrap_or_else(crate::materials::host_recommendation);
        let reduce_transparency = args.reduce_transparency || saved.as_ref().is_some_and(|p| p.reduce_transparency);
        let high_contrast = args.high_contrast || saved.as_ref().is_some_and(|p| p.high_contrast);
        let saved = saved.unwrap_or_default();
        let mut windows = vec![
            FloatingWindow::new(WindowId::Files, Rect::from_min_size(Pos2::new(200.0, 112.0), Vec2::new(880.0, 560.0))),
            FloatingWindow::new(WindowId::Monitor, Rect::from_min_size(Pos2::new(240.0, 128.0), Vec2::new(880.0, 560.0))),
            FloatingWindow::new(WindowId::Settings, Rect::from_min_size(Pos2::new(220.0, 100.0), Vec2::new(900.0, 600.0))),
            FloatingWindow::new(WindowId::Assistant, Rect::from_min_size(Pos2::new(400.0, 140.0), Vec2::new(408.0, 560.0))),
            FloatingWindow::new(WindowId::Store, Rect::from_min_size(Pos2::new(64.0, 104.0), Vec2::new(860.0, 600.0))),
            FloatingWindow::new(WindowId::Recovery, Rect::from_min_size(Pos2::new(72.0, 112.0), Vec2::new(940.0, 620.0))),
            FloatingWindow::new(WindowId::Hardware, Rect::from_min_size(Pos2::new(72.0, 96.0), Vec2::new(960.0, 640.0))),
            FloatingWindow::new(WindowId::Power, Rect::from_min_size(Pos2::new(72.0, 96.0), Vec2::new(960.0, 640.0))),
            FloatingWindow::new(WindowId::Connect, Rect::from_min_size(Pos2::new(72.0, 96.0), Vec2::new(960.0, 640.0))),
            FloatingWindow::new(WindowId::Network, Rect::from_min_size(Pos2::new(72.0, 96.0), Vec2::new(960.0, 600.0))),
            FloatingWindow::new(WindowId::DisplayAudio, Rect::from_min_size(Pos2::new(72.0, 96.0), Vec2::new(960.0, 660.0))),
            FloatingWindow::new(WindowId::Dev, Rect::from_min_size(Pos2::new(64.0, 88.0), Vec2::new(1040.0, 680.0))),
            FloatingWindow::new(WindowId::Gaming, Rect::from_min_size(Pos2::new(64.0, 88.0), Vec2::new(1040.0, 680.0))),
            FloatingWindow::new(WindowId::Browser, Rect::from_min_size(Pos2::new(60.0, 64.0), Vec2::new(1160.0, 700.0))),
            FloatingWindow::new(WindowId::Spaces, Rect::from_min_size(Pos2::new(72.0, 96.0), Vec2::new(960.0, 640.0))),
            FloatingWindow::new(WindowId::Skills, Rect::from_min_size(Pos2::new(72.0, 96.0), Vec2::new(1000.0, 600.0))),
            FloatingWindow::new(WindowId::Organization, Rect::from_min_size(Pos2::new(56.0, 56.0), Vec2::new(1180.0, 700.0))),
            FloatingWindow::new(WindowId::Builder, Rect::from_min_size(Pos2::new(56.0, 56.0), Vec2::new(1180.0, 700.0))),
            FloatingWindow::new(WindowId::Terminal, Rect::from_min_size(Pos2::new(120.0, 120.0), Vec2::new(900.0, 520.0))),
            FloatingWindow::new(WindowId::Timeline, Rect::from_min_size(Pos2::new(140.0, 110.0), Vec2::new(860.0, 580.0))),
            FloatingWindow::new(WindowId::Hub, Rect::from_min_size(Pos2::new(80.0, 80.0), Vec2::new(1080.0, 660.0))),
            FloatingWindow::new(WindowId::Weather, Rect::from_min_size(Pos2::new(120.0, 100.0), Vec2::new(760.0, 520.0))),
            FloatingWindow::new(WindowId::Trash, Rect::from_min_size(Pos2::new(140.0, 110.0), Vec2::new(720.0, 500.0))),
            FloatingWindow::new(WindowId::Tasky, Rect::from_min_size(Pos2::new(110.0, 90.0), Vec2::new(900.0, 580.0))),
            FloatingWindow::new(WindowId::Calendar, Rect::from_min_size(Pos2::new(160.0, 92.0), Vec2::new(1040.0, 640.0))),
        ];
        let mut core = Self {
            theme: theme.clone(),
            ty,
            args: args.clone(),
            windows: Vec::new(),
            active: None,
            launcher_open: false,
            control_open: false,
            menu: None,
            dialog: None,
            toast: None,
            focus: Focus::default(),
            reduced_motion: reduced,
            night_light: saved.night_light,
            night_light_controller: crate::night_light::Controller::default(),
            text_scale: 1.0,
            pixels_per_point: 1.0,
            workspace: 0,
            desktops: crate::workspaces::Workspaces::new(),
            palette: crate::palette::Palette::new(),
            shortcuts: crate::shortcuts::Shortcuts::new(),
            shortcut_view: crate::screens::shortcuts::ShortcutView::default(),
            shortcuts_open: false,
            window_mgr: crate::windows::Manager::new(),
            terminal: crate::terminal::Terminal::new(std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))),
            timeline: crate::activity::Timeline::new(),
            timeline_view: crate::screens::timeline::TimelineView::default(),
            groups: crate::groups::Groups::new(),
            intel: crate::intel::Intel::new(),
            focus_profiles: crate::focus::Focus::new(),
            automations: crate::automations::Automations::new(),
            clipboard: crate::clipboard::Clipboard::new(),
            library: crate::library::Library::new(),
            files2: crate::fileops::Files2::new(std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")), std::env::temp_dir().join("aether-trash")),
            health: crate::health::Health::new(),
            integration: crate::integration::Integration::real(),
            obs: crate::observability::Observability::new(),
            theme_studio: crate::theme_studio::Studio::new(theme.clone()),
            widgets: crate::widgets_system::Widgets::new(),
            profiles: crate::profiles::Profiles::new(),
            a11y: crate::a11y::Accessibility::new(),
            privacy: crate::privacy::Privacy::new(),
            extensions: crate::extensions::Extensions::new(PathBuf::from(".")),
            extrepo: crate::extrepo::Repository::new(),
            console: crate::devconsole::Console::new(),
            updates: crate::updates::Updates::new(PathBuf::from(".")),
            capture: crate::capture_studio::Studio::new(PathBuf::from(".")),
            displays: crate::displays::Displays::new(),
            audio: crate::audio_center::AudioCenter::new(),
            hub: crate::screens::hub::HubState::default(),
            automation_busy: false,
            clipboard_seen: None,
            clipboard_poll: Instant::now(),
            dock_thumbs: crate::dock_thumbs::Thumbnails::new(),
            dock_card: None,
            dock_demo: None,
            dock_shot: 0,
            window_rect: None,
            window_chrome: None,
            display_move: None,
            display_moves: 0,
            display_placed: false,
            display_watch: crate::displays::Watch::new(),
            display_demo: false,
            display_demo_step: 0,
            a11y_tree: crate::a11y_tree::Tree::new(),
            modules: crate::modules::Manager::new(PathBuf::new()),
            console_pin: false,
            memory_demo: false,
            memory_step: 0,
            memory_started: Instant::now(),
            memory_tick: Instant::now(),
            memory_cycles: 0,
            memory_idle: None,
            memory_meter: crate::memory::Meter::new(),
            a11y_demo: false,
            a11y_demo_step: 0,
            groups_open: false,
            groups_view: crate::screens::groups::GroupsView::default(),
            session: crate::session::Session {
                path: PathBuf::new(),
                restore: true,
                last: None,
                after_unexpected_stop: false,
                notice: None,
            },
            config_dir: PathBuf::new(),
            file_index: Vec::new(),
            last_session_save: Instant::now(),
            files: crate::screens::files::FilesState::new(),
            settings: crate::screens::settings::SettingsState::default(),
            monitor: crate::screens::monitor::MonitorState::new(),
            assistant: crate::screens::assistant::AssistantState::default(),
            skills_flow: crate::screens::skills::SkillsFlowState::new(),
            launcher: crate::screens::launcher::LauncherState::default(),
            store: crate::store::Store::new(Arc::new(crate::store::RealRunner)),
            recovery: crate::recovery::Recovery::new(Arc::new(crate::store::RealRunner)),
            hardware: crate::hardware::Hardware::new(Arc::new(crate::store::RealRunner)),
            power: crate::power::Power::new(Arc::new(crate::store::RealRunner)),
            connect: crate::connect::Connect::new(Arc::new(crate::store::RealRunner)),
            network: crate::network::Network::new(Arc::new(crate::store::RealRunner)),
            weather: crate::weather::Weather::load(args.state_path.as_deref().and_then(|path| path.parent())),
            trash_view: Default::default(),
            tasky: crate::tasky::Tasky::load(args.state_path.as_deref().and_then(|path| path.parent())),
            tasky_ai: crate::screens::tasky::AiState::default(),
            calendar: crate::calendar::Calendar::load(args.state_path.as_deref().and_then(|path| path.parent())),
            calendar_view: crate::screens::calendar::View::default(),
            display_audio: crate::display_audio::DisplayAudio::new(Arc::new(crate::store::RealRunner)),
            dev: crate::dev::Dev::new(Arc::new(crate::store::RealRunner)),
            gaming: crate::gaming::Gaming::new(Arc::new(crate::store::RealRunner)),
            // The Browser session is the largest optional state. It is not read
            // here: load_extras reads it only when the module is on.
            browser: crate::browser::Browser::deferred(Arc::new(crate::store::RealRunner)),
            organization: crate::organization::Organization::new(),
            builder: crate::builder::Builder::new(),
            spaces: crate::spaces::Spaces::load(Some(&crate::prefs::default_path().with_file_name("spaces.conf"))),
            welcome_state: crate::screens::welcome::WelcomeState::default(),
            accounts: crate::accounts::Accounts::load(
                args.state_path
                    .as_ref()
                    .and_then(|path| path.parent())
                    .map(|parent| parent.join("accounts.json"))
                    .unwrap_or_else(crate::accounts::default_path),
            ),
            signin: crate::screens::accounts::SignInState::default(),
            user_menu: crate::screens::accounts::UserMenuState::default(),
            frames: 0,
            last_theme_error: None,
            pointer: egui::Pos2::new(args.size.0 / 2.0, args.size.1 / 2.0),
            materials,
            glass_mode,
            reduce_transparency,
            high_contrast,
            welcome_open: args
                .state_path
                .as_deref()
                .map_or(true, |path| !path.exists()),
            setup_finish: None,
            backdrops: [None, None, None, None, None, None],
            state_path: args.state_path.clone(),
            dock_position: args.dock_position.unwrap_or(saved.dock_position),
            dock_style: args.dock_style.unwrap_or(saved.dock_style),
            dock_size: args.dock_size.unwrap_or(saved.dock_size),
            dock_pinned: vec![WindowId::Browser, WindowId::Files, WindowId::Tasky, WindowId::Terminal, WindowId::Settings, WindowId::Store],
            dock_autohide: false,
            wallpaper: args.wallpaper.unwrap_or(saved.wallpaper),
            show_shortcuts: saved.show_shortcuts && !args.hide_icons,
            clock_widget: saved.clock_widget || args.widgets,
            dock_hover: [0.0; 7],
            locked: false,
            lock_password: String::new(),
            lock_error: None,
            lock_focus: false,
            lock_no_password: false,
            account_probe: crate::auth::account_has_password,
            power_menu: false,
            lock_attempts: crate::auth::Attempts::default(),
            screen: Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0)),
            tiling: false,
            workspace_anim: 0.0,
            closing: Vec::new(),
            notices: crate::notifications::Center::new(),
            notif_open: false,
            calendar_open: false,
            month_offset: 0,
            selected_day: None,
            switcher: None,
            switcher_alt: false,
            volume: 0.62,
            brightness: 0.78,
            osd: None,
            enter_pressed: false,
            shift_pressed: false,
            prefs: saved.clone(),
            compositor: crate::compositor::detect(),
            outputs: Err(String::new()),
            auto_scale: 1.0,
            output_scaled: false,
            apps: Vec::new(),
            app_usage: crate::apps::Usage::default(),
            app_scan: None,
            custom_backdrop: None,
            settings_note: None,
            ipc: None,
        };
        // Window positions depend on the viewport size; set them once it is known.
        let size = core.args.size;
        let h = core.panel_height();
        let centered = |w: f32, ht: f32| {
            Rect::from_min_size(
                Pos2::new(((size.0 - w) / 2.0).max(16.0), ((size.1 - h - ht) / 2.0 + h).max(h + 8.0)),
                Vec2::new(w.min(size.0 - 32.0), ht.min(size.1 - h - 24.0)),
            )
        };
        windows[0].rect = centered(880.0, 560.0);
        windows[1].rect = centered(880.0, 560.0);
        windows[2].rect = centered(900.0, 600.0);
        windows[3].rect = Rect::from_min_size(
            Pos2::new(size.0 - 408.0 - 24.0, size.1 - 560.0 - 72.0),
            Vec2::new(408.0, 560.0),
        );
        windows[4].rect = centered(860.0, 600.0);
        windows[5].rect = centered(940.0, 620.0);
        windows[6].rect = centered(960.0, 640.0);
        core.windows = windows;
        // A person who signed out last time sees the sign-in screen again.
        core.signin.open = core.accounts.needs_sign_in();
        // Files opens in the person's home. Captures keep the design folder,
        // so renders do not depend on the machine they run on.
        let capturing = core.args.capture.is_some() || core.args.capture_all.is_some();
        let files_root = if capturing { core.design_dir() } else { crate::terminal::home_dir().unwrap_or_else(|| core.design_dir()) };
        core.files = crate::screens::files::FilesState::deferred(files_root);
        core.files.sidebar = if capturing { 1 } else { 0 };
        core.config_dir = core.args.state_path.as_ref().and_then(|path| path.parent().map(|parent| parent.to_path_buf())).unwrap_or_else(|| crate::prefs::default_path().parent().map(|parent| parent.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")));
        core.shortcuts = crate::shortcuts::Shortcuts::load(&core.config_path("shortcuts.conf"));
        core.palette = crate::palette::Palette::load(&core.config_path("palette.state"));
        core.desktops = crate::workspaces::Workspaces::load(&core.config_path("desktops.conf"));
        core.notices = crate::notifications::Center::load(&core.config_path("notifications.json"));
        core.timeline = crate::activity::Timeline::load(&core.config_path("activity.json"));
        core.groups = crate::groups::Groups::load(&core.config_path("groups.json"));
        let known: Vec<&str> = WindowId::all().iter().map(|id| id.key()).collect();
        core.groups.purge(&known);
        core.terminal.appearance = crate::terminal::Appearance::parse(&std::fs::read_to_string(core.config_path("terminal.conf")).unwrap_or_default());
        core.session = crate::session::Session::start(core.config_path("session.json"), true);
        core.workspace = core.desktops.current;
        core.extensions = crate::extensions::Extensions::new(crate::extensions::default_dir(&core.config_dir));
        core.extrepo = crate::extrepo::Repository::load(&core.config_path("repository.conf"));
        core.updates = crate::updates::Updates::new(crate::updates::default_source(&core.config_dir));
        core.capture = crate::capture_studio::Studio::new(crate::capture_studio::default_dir(&core.config_dir));
        core.files2 = crate::fileops::Files2::new(core.files.dir.clone(), if core.args.state_path.as_deref() == Some(crate::prefs::default_path().as_path()) { crate::trash::default_root() } else { core.config_dir.join("Trash") });
        core.init_intel();
        core.load_extras();
        // The global shell slider is not a saved preference: read the real
        // output level from PipeWire/PulseAudio on Linux so the first frame
        // reflects the hardware instead of the 62% placeholder.
        #[cfg(target_os = "linux")]
        {
            core.audio.scan();
            if core.audio.error.is_none() {
                core.volume = core.audio.master;
            }
        }
        // Reapply the saved output-level temperature after the Wayland session
        // exists. If the compositor/backend cannot do it, clear the saved
        // switch rather than showing a state that was never applied.
        if core.night_light {
            if let Err(why) = core.night_light_controller.set(true) {
                eprintln!("night light: could not restore saved setting: {why}");
                core.night_light = false;
                core.prefs.night_light = false;
                core.save_state();
            }
        }
        // Staging and the trust record live beside the channel, not in it.
        core.updates.set_store(core.config_dir.join("updates-store"));
        // One real scan at boot: it names the home display before the first frame.
        core.displays.scan();
        core.display_demo = args.display_demo;
        core.a11y_demo = args.a11y_tree;
        core.memory_demo = args.memory_demo;
        core.memory_started = Instant::now();
        core.restore_session();
        core.dock_demo = args.dock_demo.as_deref().and_then(WindowId::from_key);
        if let Some(id) = core.dock_demo {
            // Demo and QA mode: open the app and keep its dock card on screen.
            core.open(id);
        }

        match args.screen {
            crate::Screen::Desktop => {}
            crate::Screen::Files => core.open(WindowId::Files),
            crate::Screen::Settings => core.open(WindowId::Settings),
            crate::Screen::Monitor => core.open(WindowId::Monitor),
            crate::Screen::Assistant => {
                if let Some(files) = core.windows.iter_mut().find(|w| w.id == WindowId::Files) {
                    files.rect = Rect::from_min_size(Pos2::new(64.0, 104.0), Vec2::new(700.0, core.args.size.1 - 184.0));
                }
                core.open(WindowId::Files);
                core.open(WindowId::Assistant);
            }
            crate::Screen::Store => core.open(WindowId::Store),
            crate::Screen::Recovery => core.open(WindowId::Recovery),
            crate::Screen::Hardware => core.open(WindowId::Hardware),
            crate::Screen::Power => core.open(WindowId::Power),
            crate::Screen::Connect => core.open(WindowId::Connect),
            crate::Screen::Network => core.open(WindowId::Network),
            crate::Screen::DisplayAudio => core.open(WindowId::DisplayAudio),
            crate::Screen::Dev => core.open(WindowId::Dev),
            crate::Screen::Gaming => core.open(WindowId::Gaming),
            crate::Screen::Browser => core.open(WindowId::Browser),
            crate::Screen::Spaces => core.open(WindowId::Spaces),
            crate::Screen::Skills => core.open(WindowId::Skills),
            crate::Screen::Organization => core.open(WindowId::Organization),
            crate::Screen::Builder => core.open(WindowId::Builder),
            crate::Screen::Launcher => {
                core.launcher_open = true;
            }
            crate::Screen::ControlCenter => core.control_open = true,
            crate::Screen::Terminal => {
                core.terminal.active_mut().input = "help".into();
                core.handle(Cmd::TerminalSubmit);
                core.handle(Cmd::TerminalFont(-1.0));
                core.open(WindowId::Terminal);
            }
            crate::Screen::Timeline => {
                core.record_activity(crate::activity::Kind::App, "app:files", "Opened Files");
                core.record_activity(crate::activity::Kind::File, "design/theme.toml", "Opened theme.toml");
                core.record_activity(crate::activity::Kind::Workspace, "desktop-2", "Switched to Desktop 2");
                core.open(WindowId::Timeline);
            }
            crate::Screen::Palette => {
                core.open_palette();
                core.palette.set_query("files");
                core.palette.anim = 1.0;
            }
            crate::Screen::Menus => {
                core.menu = Some(MenuState {
                    anchor: Pos2::new(size.0 - 24.0, size.1 - 96.0),
                    kind: MenuKind::Desktop,
                    target: None,
                    focus: 0,
                });
                core.dialog = Some(Dialog {
                    title: "Empty the trash?".into(),
                    body: "Everything in the trash is deleted permanently and cannot be recovered. Escape cancels, Enter confirms.".into(),
                    confirm: "Empty trash".into(),
                    action: "empty-trash",
                    anchor: None,
                    target: None,
                    target_id: None,
                });
            }
        }
        core.pixels_per_point = core.args.pixels_per_point;
        core.apply_desktop_prefs();
        core
    }

    /// Scan installed applications off the boot path. The launcher uses the
    /// list as soon as it arrives; the first frame does not wait for every
    /// desktop entry on the machine.
    pub fn start_app_scan(&mut self) {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(crate::apps::scan());
        });
        self.app_scan = Some(receiver);
    }

    fn poll_app_scan(&mut self) -> bool {
        let received = match &self.app_scan {
            Some(receiver) => match receiver.try_recv() {
                Ok(apps) => Some(Some(apps)),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
            },
            None => return false,
        };
        match received {
            Some(Some(apps)) => {
                self.app_scan = None;
                self.apps = apps;
                true
            }
            Some(None) => {
                self.app_scan = None;
                false
            }
            None => false,
        }
    }

    pub fn dock_thickness(&self) -> f32 {
        match self.dock_size {
            DockSize::Compact => 50.0,
            DockSize::Expanded => 62.0,
        }
    }

    pub fn dock_clearance(&self) -> f32 {
        match self.dock_position {
            DockPosition::Left | DockPosition::Right => self.dock_thickness() + 16.0,
            _ => 0.0,
        }
    }

    /// The part of the screen a window may use: below the panel and clear of
    /// the dock wherever it sits.
    pub fn work_area(&self) -> Rect {
        let screen = self.screen;
        let dock = self.dock_thickness() + 18.0;
        let left = screen.left() + if self.dock_position == DockPosition::Left { dock } else { 0.0 };
        let right = screen.right() - if self.dock_position == DockPosition::Right { dock } else { 0.0 };
        let bottom = screen.bottom() - if self.dock_position == DockPosition::Bottom { dock } else { 0.0 };
        Rect::from_min_max(Pos2::new(left, screen.top() + self.top_inset()), Pos2::new(right, bottom))
    }

    /// Move and, if needed, shrink a window so it lies inside the work area.
    pub fn fit_window(&mut self, id: WindowId) {
        let area = self.work_area().shrink(8.0);
        if area.width() < 200.0 || area.height() < 160.0 {
            return;
        }
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            if w.maximized {
                return;
            }
            let size = Vec2::new(w.rect.width().min(area.width()), w.rect.height().min(area.height()));
            let x = w.rect.left().clamp(area.left(), area.right() - size.x);
            let y = w.rect.top().clamp(area.top(), area.bottom() - size.y);
            w.rect = Rect::from_min_size(Pos2::new(x, y), size);
        }
    }

    pub fn top_inset(&self) -> f32 {
        self.panel_height()
            + if self.dock_position == DockPosition::Top {
                self.dock_thickness() + 18.0
            } else {
                0.0
            }
    }

    pub fn panel_height(&self) -> f32 {
        crate::redesign::PANEL_HEIGHT
    }

    /// Re-seat every open, floating window inside the current work area. Called
    /// after a scale, display-mode or screen-size change so no window is left
    /// clipped beyond a screen edge.
    pub fn fit_all_windows(&mut self) {
        let ids: Vec<WindowId> = self.windows.iter().filter(|w| w.open && !w.maximized).map(|w| w.id).collect();
        for id in ids {
            self.fit_window(id);
        }
    }

    pub fn fonts(&self) -> Type {
        Type {
            body: self.theme.typ().body * self.text_scale,
            body_line: self.theme.typ().body_line * self.text_scale,
            caption: self.theme.typ().caption * self.text_scale,
            meta: self.theme.typ().meta * self.text_scale,
            window_title: self.theme.typ().window_title * self.text_scale,
            heading: self.theme.typ().heading * self.text_scale,
            section: self.theme.typ().section * self.text_scale,
            display: self.theme.typ().display * self.text_scale,
        }
    }

    /// Write the appearance state to the user's config file. Called on every
    /// change so a crash or a logout cannot lose the choice.
    pub fn save_state(&self) {
        let Some(path) = self.state_path.as_deref() else { return };
        let prefs = crate::prefs::Prefs {
            glass: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            dock_position: self.dock_position,
            dock_style: self.dock_style,
            dock_size: self.dock_size,
            wallpaper: self.wallpaper,
            show_shortcuts: self.show_shortcuts,
            clock_widget: self.clock_widget,
            mode: Some(self.theme.mode),
            ..self.prefs.clone()
        };
        if let Err(error) = crate::prefs::save(path, &prefs) {
            eprintln!("state: {error}");
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.theme.mode != mode {
            self.theme = self.theme.with_mode(mode);
        }
    }

    /// Read the extension folder once, if the module is on. A refusal is
    /// stated in the toast and returned, so no caller can ignore it.
    pub fn ensure_extensions(&mut self) -> Result<usize, String> {
        let on = self.modules.is_on("tool.extensions");
        match self.extensions.ensure(on) {
            Ok(count) => Ok(count),
            Err(why) => {
                self.toast = Some((why.clone(), Instant::now()));
                Err(why)
            }
        }
    }

    pub fn open(&mut self, id: WindowId) {
        // A module that a person turned off does not open.
        if let Some(module) = crate::modules::Manager::owner(id.key()) {
            if !self.modules.is_on(module.id) {
                self.toast = Some((format!("{} is off. Turn it on in the Hub Modules section.", module.name), Instant::now()));
                return;
            }
        }
        let workspace = self.workspace;
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            w.open = true;
            w.anim = 0.0;
            w.workspace = workspace;
            if !w.maximized {
                w.maximized = false;
            }
        }
        self.active = Some(id);
        self.bring_to_front(id);
        self.fit_window(id);
        self.window_mgr.open(id.key());
        if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
            window.minimized = false;
        }
        if let Some(window) = self.windows.iter().find(|window| window.id == id) {
            self.desktops.observe(self.workspace, id.key(), Self::rect4(window.rect), window.maximized);
        }
        self.record_activity(crate::activity::Kind::App, &format!("app:{}", id.key()), &format!("Opened {}", id.app_name()));
        if self.tiling {
            self.arrange_tiles();
        }
    }

    /// A picture of the live desktop for Spaces: absolute window geometry is
    /// converted to screen fractions so a monitor change can rescale it.
    pub fn spaces_live(&self) -> crate::spaces::Live {
        use crate::spaces::{Frame, Live, LiveWindow};
        let screen = (self.screen.width().max(1.0), self.screen.height().max(1.0));
        let space = self.spaces.active_space();
        let group = |id: WindowId| space.windows.iter().find(|window| window.id == id).and_then(|window| window.group.clone());
        let windows = WindowId::all()
            .into_iter()
            .filter_map(|id| {
                self.windows.iter().find(|window| window.id == id).map(|window| LiveWindow {
                    id,
                    open: window.open,
                    workspace: window.workspace,
                    frame: Frame::from_abs(window.rect.min.x, window.rect.min.y, window.rect.width(), window.rect.height(), screen),
                    group: group(id),
                })
            })
            .collect();
        Live { screen, workspace: self.workspace, tiling: self.tiling, wallpaper: self.wallpaper, mode: self.theme.mode, windows }
    }

    /// Apply one Space switch to the real windows. Hidden windows keep their
    /// process and state; nothing is closed or restarted.
    pub fn apply_space(&mut self, switch: crate::spaces::Switch) {
        self.set_mode(switch.mode);
        self.wallpaper = switch.wallpaper;
        self.tiling = switch.tiling;
        let screen = (self.screen.width().max(1.0), self.screen.height().max(1.0));
        for plan in &switch.windows {
            if let Some(window) = self.windows.iter_mut().find(|window| window.id == plan.id) {
                window.open = plan.open;
                window.workspace = plan.workspace.min(switch.desktops.saturating_sub(1)).min(3);
                if plan.open {
                    let (x, y, w, h) = plan.frame.absolute(screen);
                    window.rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
                    window.maximized = false;
                    window.restore = None;
                    window.anim = 0.0;
                }
            }
        }
        self.workspace = switch.workspace.min(switch.desktops.saturating_sub(1)).min(self.desktops.len().saturating_sub(1));
        self.desktops.current = self.workspace;
        self.workspace_anim = 1.0;
        self.active = self.windows.iter().filter(|window| window.open && window.workspace == self.workspace).max_by_key(|window| window.z).map(|window| window.id);
        let power_ok = if self.power.profile == switch.power { true } else { self.power.set_profile(switch.power, false) };
        if !power_ok {
            self.toast = Some((format!("{} power could not be applied here; the Space is still open", switch.power.label()), Instant::now()));
        }
        let dnd = switch.dnd || switch.notify == crate::spaces::Notify::None;
        let live = self.spaces_live();
        self.spaces.observe(&live);
        self.spaces.verify(&live, dnd, power_ok);
        self.save_state();
        self.spaces.save();
    }

    fn push_notice(&mut self, category: crate::notifications::Category, title: &str, body: &str) -> u64 {
        if self.spaces.silenced() {
            self.spaces.suppress();
            return 0;
        }
        let id = self.notices.push(category, title, body, chrono::Local::now().timestamp());
        self.save_notices();
        id
    }

    pub fn config_path(&self, name: &str) -> PathBuf {
        self.config_dir.join(name)
    }

    /// Queue a window placement when the window is off every display or no
    /// longer fits its display. Returns true when a move was queued.
    fn reconcile_window(&mut self) -> bool {
        let Some(placement) = self.displays.reconcile(self.window_rect, self.pixels_per_point) else { return false };
        self.display_move = Some(placement);
        self.display_moves += 1;
        true
    }

    /// Apply a display list from the watcher or from a test. A repeated scan of
    /// the same list stays quiet.
    fn apply_displays(&mut self, found: Vec<crate::displays::Display>, announce: bool) {
        if found.is_empty() {
            return;
        }
        let before = self.displays.home.clone();
        let change = self.displays.absorb(found);
        let home_changed = self.displays.home != before;
        if !(change.any() || home_changed || announce) {
            return;
        }
        let moved = self.reconcile_window();
        let text = self.display_report(self.displays.items().len(), moved);
        self.toast = Some((text, Instant::now()));
        self.save_extras();
    }

    /// A window title as it is painted.
    fn title_of(&self, id: WindowId) -> String {
        match id {
            WindowId::Files => format!("Files - {}", self.files.crumb()),
            other => other.title().to_string(),
        }
    }

    /// Build the accessibility tree from this frame's state: the surfaces that
    /// exist, the windows that are open, the overlays that are showing and the
    /// controls that were described while they were painted.
    fn a11y_nodes(&self, screen: Rect) -> Vec<crate::a11y_tree::Node> {
        use crate::a11y_tree::{Node, Role, States};
        let desktop = Some("desktop".to_string());
        let mut nodes: Vec<Node> = Vec::new();
        let open: Vec<&FloatingWindow> = self.windows.iter().filter(|window| window.open).collect();
        nodes.push(Node {
            id: "desktop".into(),
            parent: None,
            role: Role::Desktop,
            name: if self.locked { "Aether lock screen".into() } else { "Aether desktop".into() },
            value: Some(if self.locked { "locked".to_string() } else { format!("{} window(s) open", open.len()) }),
            bounds: Some(screen),
            states: States::default(),
            action: None,
        });
        if !self.locked {
            nodes.push(Node {
                id: "panel".into(),
                parent: desktop.clone(),
                role: Role::Panel,
                name: "Top panel".into(),
                value: None,
                bounds: Some(Rect::from_min_size(screen.min, Vec2::new(screen.width(), self.panel_height()))),
                states: States::default(),
                action: None,
            });
            let (dock, _) = self.dock_layout(screen);
            nodes.push(Node {
                id: "dock".into(),
                parent: desktop.clone(),
                role: Role::Dock,
                name: "Dock".into(),
                value: Some(format!("{} app(s), {} open", self.dock_pinned.len(), open.len())),
                bounds: Some(dock),
                states: States::default(),
                action: None,
            });
            let mut ordered = open.clone();
            ordered.sort_by(|a, b| b.z.cmp(&a.z));
            for window in ordered {
                let state = if window.minimized { "minimized" } else if self.active == Some(window.id) { "focused" } else { "open" };
                nodes.push(Node {
                    id: format!("window:{}", window.id.key()),
                    parent: desktop.clone(),
                    role: Role::Window,
                    name: self.title_of(window.id),
                    value: Some(state.into()),
                    bounds: Some(window.rect),
                    states: States { focused: self.active == Some(window.id), hidden: window.minimized, ..Default::default() },
                    action: Some(format!("focus:{}", window.id.key())),
                });
            }
        }
        if let Some(menu) = &self.menu {
            let name = match menu.kind {
                MenuKind::Desktop => "Desktop menu",
                MenuKind::Dock => "Dock menu",
                MenuKind::File => "File menu",
            };
            nodes.push(Node {
                id: "menu".into(),
                parent: desktop.clone(),
                role: Role::Menu,
                name: name.into(),
                value: Some(format!("item {} of the list", menu.focus + 1)),
                bounds: None,
                states: States { expanded: true, ..Default::default() },
                action: None,
            });
        }
        if let Some(dialog) = &self.dialog {
            nodes.push(Node {
                id: "dialog".into(),
                parent: desktop.clone(),
                role: Role::Dialog,
                name: dialog.title.clone(),
                value: Some(dialog.body.clone()),
                bounds: None,
                states: States { focused: true, ..Default::default() },
                action: None,
            });
        }
        if self.palette.open {
            nodes.push(Node {
                id: "palette".into(),
                parent: desktop.clone(),
                role: Role::Dialog,
                name: "Command palette".into(),
                value: Some(self.palette.query.clone()),
                bounds: None,
                states: States { expanded: true, ..Default::default() },
                action: None,
            });
        }
        for (shown, id, name) in [
            (self.launcher_open, "launcher", "Launcher"),
            (self.control_open, "control", "Control centre"),
            (self.notif_open, "notifications", "Notifications"),
            (self.calendar_open, "calendar", "Calendar"),
        ] {
            if shown {
                nodes.push(Node {
                    id: id.into(),
                    parent: desktop.clone(),
                    role: Role::Panel,
                    name: name.into(),
                    value: None,
                    bounds: None,
                    states: States { expanded: true, ..Default::default() },
                    action: None,
                });
            }
        }
        if let Some((text, _)) = &self.toast {
            nodes.push(Node {
                id: "toast".into(),
                parent: desktop.clone(),
                role: Role::Status,
                name: "Message".into(),
                value: Some(text.clone()),
                bounds: None,
                states: States::default(),
                action: None,
            });
        }
        // Controls painted this frame, under the window or surface that holds them.
        let (dock_rect, _) = self.dock_layout(screen);
        let panel_rect = Rect::from_min_size(screen.min, Vec2::new(screen.width(), self.panel_height()));
        for control in &self.focus.described {
            // A painted window frame is already a window node above.
            if control.role == crate::a11y_tree::Role::Window {
                continue;
            }
            let centre = control.bounds.center();
            let parent = self
                .windows
                .iter()
                .filter(|window| window.open && !window.minimized && window.rect.contains(centre))
                // The innermost window that holds the control owns it, so a
                // higher window behind it does not steal its buttons.
                .min_by(|a, b| (a.rect.width() * a.rect.height()).total_cmp(&(b.rect.width() * b.rect.height())))
                .map(|window| format!("window:{}", window.id.key()))
                .or_else(|| dock_rect.contains(centre).then(|| "dock".to_string()))
                .or_else(|| panel_rect.contains(centre).then(|| "panel".to_string()))
                .unwrap_or_else(|| "desktop".to_string());
            nodes.push(Node {
                id: control.id.clone(),
                parent: Some(parent),
                role: control.role,
                name: control.name.clone(),
                value: control.value.clone(),
                bounds: Some(control.bounds),
                states: control.states,
                action: control.action.clone(),
            });
        }
        nodes.truncate(300);
        nodes
    }

    /// What changed, and where the shell window is now.
    fn display_report(&self, count: usize, moved: bool) -> String {
        let mut text = self
            .displays
            .last_change
            .summary()
            .or_else(|| self.displays.notice.clone())
            .unwrap_or_else(|| format!("{count} display(s) found."));
        if let Some(name) = self.displays.home_display().map(|display| display.name.clone()) {
            if moved {
                text.push_str(&format!(" Aether moved to {name}."));
            } else {
                text.push_str(&format!(" Aether is on {name}."));
            }
        }
        text
    }

    /// `--display-demo`: show this host's real display list, then prove that a
    /// window move reaches the window system.
    fn draw_display_demo(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        self.display_demo_step = self.display_demo_step.saturating_add(1);
        match self.display_demo_step {
            2 => {
                let list: Vec<String> = self
                    .displays
                    .items()
                    .iter()
                    .map(|display| format!("{} at {},{} {}x{}", display.name, display.x, display.y, display.width, display.height))
                    .collect();
                eprintln!("display-demo: {} display(s): {}", list.len(), list.join("; "));
                eprintln!("display-demo: home {}", self.displays.home_display().map(|display| display.name.clone()).unwrap_or_else(|| "none".into()));
                if let Some(rect) = self.window_rect {
                    eprintln!("display-demo: window before {:.0},{:.0} {:.0}x{:.0}", rect.0, rect.1, rect.2, rect.3);
                }
                if let (Some(home), Some(rect)) = (self.displays.home_display().cloned(), self.window_rect) {
                    let (dx, dy, _, _) = home.rect(self.pixels_per_point);
                    let width = rect.2.min(home.width as f32 / self.pixels_per_point);
                    let height = rect.3.min(home.height as f32 / self.pixels_per_point);
                    self.display_move = Some(crate::displays::Placement { x: dx + 40.0, y: dy + 40.0, width, height });
                    self.display_moves += 1;
                    eprintln!("display-demo: asking the window system for {},{} {:.0}x{:.0}", dx + 40.0, dy + 40.0, width, height);
                }
            }
            45 => {
                if let Some(rect) = self.window_rect {
                    eprintln!("display-demo: window after {:.0},{:.0} {:.0}x{:.0}", rect.0, rect.1, rect.2, rect.3);
                }
                eprintln!("display-demo: {} move(s) issued", self.display_moves);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }

    fn save_notices(&self) {
        if let Err(error) = self.notices.save(&self.config_path("notifications.json")) {
            eprintln!("notifications: {error}");
        }
    }

    fn save_desktops(&self) {
        if let Err(error) = self.desktops.save(&self.config_path("desktops.conf")) {
            eprintln!("desktops: {error}");
        }
    }

    fn save_shortcuts(&self) {
        if let Err(error) = self.shortcuts.save(&self.config_path("shortcuts.conf")) {
            eprintln!("shortcuts: {error}");
        }
    }

    fn save_palette_state(&self) {
        if let Err(error) = self.palette.save(&self.config_path("palette.state")) {
            eprintln!("palette: {error}");
        }
    }

    /// Register every action the shell offers. Features call these ids instead
    /// of touching each other's state (mission 56).
    fn init_intel(&mut self) {
        use crate::intel::{ActionSpec, ArgKind, ArgSpec};
        use crate::intel::Permission::*;
        let specs = vec![
            ActionSpec::new("app.open", "Open an application", "Applications").detail("Open a registered Aether application.").needs(&[Windows]).arg(ArgSpec::text("app")),
            ActionSpec::new("app.close", "Close an application", "Applications").needs(&[Windows]).arg(ArgSpec::text("app")),
            ActionSpec::new("desktop.switch", "Switch desktop", "Desktops").needs(&[Windows]).arg(ArgSpec::number("index")),
            ActionSpec::new("theme.set", "Activate a theme", "Appearance").needs(&[Theme]).arg(ArgSpec::text("recipe")),
            ActionSpec::new("focus.activate", "Start a focus profile", "Focus").needs(&[Notifications, Audio]).arg(ArgSpec::text("profile")),
            ActionSpec::new("focus.off", "Leave focus mode", "Focus").needs(&[Notifications]),
            ActionSpec::new("notify", "Send a notification", "Notifications").needs(&[Notifications]).arg(ArgSpec::text("title")).arg(ArgSpec::optional("body", ArgKind::Text)),
            ActionSpec::new("search", "Search everything", "Search").needs(&[Files]).arg(ArgSpec::text("query")),
            ActionSpec::new("terminal.run", "Run a terminal command", "Terminal").needs(&[Terminal]).arg(ArgSpec::text("command")),
            ActionSpec::new("widget.add", "Add a desktop widget", "Widgets").arg(ArgSpec::text("kind")),
            ActionSpec::new("profile.activate", "Switch visual profile", "Profiles").needs(&[Theme]).arg(ArgSpec::text("profile")),
            ActionSpec::new("automation.run", "Run a workflow", "Automations").arg(ArgSpec::text("workflow")),
            ActionSpec::new("clipboard.clear", "Clear clipboard history", "Clipboard").needs(&[Clipboard]),
            ActionSpec::new("clipboard.read", "Read the clipboard now", "Clipboard").needs(&[Clipboard]),
            ActionSpec::new("hub.open", "Open the Aether Hub", "Applications"),
            ActionSpec::new("session.lock", "Lock the session", "System").needs(&[System]),
            ActionSpec::new("updates.check", "Check for updates", "Updates").needs(&[Network]),
            ActionSpec::new("capture.screen", "Capture the screen", "Studio"),
        ];
        for spec in specs {
            if let Err(why) = self.intel.register(spec) {
                self.console.error("intel", &why);
            }
        }
        // Subscribe the pieces that need to hear about events.
        let _ = self.intel.bus.subscribe("window.*", "automations");
        let _ = self.intel.bus.subscribe("theme.changed", "console");
        let _ = self.intel.bus.subscribe("action.failed", "console");
    }

    /// Start the platform clipboard listener once. The system then tells the
    /// shell about a copy, so nothing has to wait for a timer.
    pub fn start_clipboard_listener(&self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        crate::clipboard::Clipboard::start_listener(move || ctx.request_repaint());
    }

    /// Keep a text once. The same text twice does not create a second entry.
    pub(crate) fn admit_clipboard(&mut self, text: String) {
        if text.trim().is_empty() || self.clipboard_seen.as_deref() == Some(text.as_str()) {
            return;
        }
        self.clipboard_seen = Some(text.clone());
        match self.clipboard.admit(&text, "clipboard") {
            Ok(_) => self.save_extras(),
            Err(refusal) => self.console.info("clipboard", &refusal.reason()),
        }
    }

    /// Take the text the platform listener captured. Where the platform has no
    /// listener, read the clipboard on a slow timer instead.
    fn poll_clipboard(&mut self, ctx: &egui::Context) {
        let captured = crate::clipboard::Clipboard::drain_platform();
        if !self.clipboard.monitoring || !self.privacy.clipboard_history {
            // Text copied while history is off is dropped, not held for later.
            return;
        }
        for text in captured {
            self.admit_clipboard(text);
        }
        if crate::clipboard::Clipboard::listener_active() {
            ctx.request_repaint_after(Duration::from_millis(2000));
            return;
        }
        if self.clipboard_poll.elapsed() < Duration::from_millis(4000) {
            ctx.request_repaint_after(Duration::from_millis(4000));
            return;
        }
        self.clipboard_poll = Instant::now();
        if let Ok(text) = crate::clipboard::Clipboard::read_platform() {
            self.admit_clipboard(text);
        }
        ctx.request_repaint_after(Duration::from_millis(4000));
    }

    fn exec_action(&mut self, id: &str, args: &std::collections::BTreeMap<String, String>) -> Result<String, String> {
        let get = |key: &str| args.get(key).cloned().unwrap_or_default();
        match id {
            "app.open" => {
                let key = get("app");
                let window = WindowId::from_key(&key).ok_or_else(|| format!("{key} is not an application in this build."))?;
                self.handle(Cmd::Open(window));
                Ok(format!("Opened {}", window.app_name()))
            }
            "app.close" => {
                let key = get("app");
                let window = WindowId::from_key(&key).ok_or_else(|| format!("{key} is not an application in this build."))?;
                self.handle(Cmd::Close(window));
                Ok(format!("Closed {}", window.app_name()))
            }
            "desktop.switch" => {
                let index: usize = get("index").parse().map_err(|_| "The desktop index must be a number.".to_string())?;
                if index >= self.desktops.len() {
                    return Err(format!("Desktop {} does not exist.", index + 1));
                }
                self.switch_desktop(index);
                Ok(format!("Desktop {}", index + 1))
            }
            "theme.set" => {
                let recipe = get("recipe");
                self.theme_studio.activate(&recipe)?;
                let applied = self.theme_studio.apply(&mut self.theme);
                self.text_scale = self.a11y.settings.text_scale * applied.text_scale;
                self.reduced_motion = self.a11y.settings.reduced_motion || !applied.motion;
                if let Some(wallpaper) = crate::prefs::Wallpaper::parse(&applied.wallpaper) {
                    self.wallpaper = wallpaper;
                }
                self.emit("theme.changed", &[("recipe", &recipe)]);
                self.save_extras();
                Ok(format!("{} applied", applied.name))
            }
            "focus.activate" => {
                let effects = self.focus_profiles.activate(&get("profile"))?;
                self.apply_focus(&effects);
                Ok(format!("{} is active", effects.name))
            }
            "focus.off" => {
                if let Some(effects) = self.focus_profiles.deactivate() {
                    self.notices.dnd = false;
                    self.notices.important_only = false;
                    self.save_extras();
                    Ok(format!("{} is off", effects.name))
                } else {
                    Err("No focus profile is active.".into())
                }
            }
            "notify" => {
                let title = get("title");
                let body = get("body");
                let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|value| value.as_secs() as i64).unwrap_or(0);
                self.notices.push(crate::notifications::Category::System, &title, &body, at);
                self.save_notices();
                self.emit("notification.received", &[("title", &title)]);
                Ok(format!("Notified: {title}"))
            }
            "search" => {
                self.open_palette();
                self.palette.query = get("query");
                Ok("Palette open".into())
            }
            "terminal.run" => {
                self.terminal.active_mut().input = get("command");
                self.handle(Cmd::TerminalSubmit);
                Ok("Command sent".into())
            }
            "widget.add" => {
                let kind = crate::widgets_system::WidgetKind::parse(&get("kind")).ok_or_else(|| "Unknown widget kind.".to_string())?;
                self.widgets.add(kind).ok_or_else(|| "No room for another widget.".to_string())?;
                self.save_extras();
                Ok(format!("{} added", kind.label()))
            }
            "profile.activate" => {
                let effects = self.profiles.activate(&get("profile"))?;
                self.apply_profile_effects(&effects);
                Ok(format!("{} is active", effects.name))
            }
            "automation.run" => {
                let id: u64 = get("workflow").parse().map_err(|_| "The workflow id must be a number.".to_string())?;
                let context = self.automation_context();
                let mut automations = std::mem::replace(&mut self.automations, crate::automations::Automations::new());
                let result = automations.run(id, &context, &mut |action, args| self.exec_action(action, args));
                self.automations = automations;
                let report = result?;
                self.save_extras();
                Ok(report.summary())
            }
            "clipboard.clear" => {
                let count = self.clipboard.clear();
                self.save_extras();
                Ok(format!("{count} entr(ies) cleared"))
            }
            "clipboard.read" => {
                let report = self.clipboard.sync();
                self.save_extras();
                Ok(match (report.stored, report.refused) {
                    (_, Some(why)) => why,
                    (Some(_), None) => "Clipboard entry stored.".to_string(),
                    (None, None) => "Nothing new in the clipboard.".to_string(),
                })
            }
            "hub.open" => {
                self.handle(Cmd::Open(WindowId::Hub));
                Ok("Hub open".into())
            }
            "session.lock" => {
                self.handle(Cmd::LockScreen);
                Ok("Session locked".into())
            }
            "updates.check" => {
                let report = self.updates.check();
                self.save_extras();
                Ok(report.status)
            }
            "capture.screen" => {
                let shot = self.capture.capture_screen()?;
                Ok(format!("Saved {}", shot.path.display()))
            }
            other if other.starts_with("ext.") => {
                // An extension action is a real use, so this is where the
                // folder is read if it was never read before.
                self.ensure_extensions()?;
                let declared = self
                    .extensions
                    .items()
                    .iter()
                    .find_map(|extension| extension.manifest.actions.iter().find(|action| extension.manifest.action_id(&action.name) == other).map(|action| (extension.clone(), action.clone())));
                let Some((extension, action)) = declared else { return Err(format!("{other} belongs to an extension that is not installed.")) };
                if !extension.grants.has(action.primitive.permission()) {
                    return Err(format!("{} has not been allowed {}.", extension.manifest.name, action.primitive.permission().label()));
                }
                let mapped = match action.primitive {
                    crate::sdk::Primitive::OpenApp => "app.open",
                    crate::sdk::Primitive::CloseApp => "app.close",
                    crate::sdk::Primitive::Notify => "notify",
                    crate::sdk::Primitive::SetTheme => "theme.set",
                    crate::sdk::Primitive::SetFocus => "focus.activate",
                    crate::sdk::Primitive::SwitchDesktop => "desktop.switch",
                    crate::sdk::Primitive::TerminalRun => "terminal.run",
                    crate::sdk::Primitive::Search => "search",
                };
                self.exec_action(mapped, args)
            }
            _ => Err(format!("No executor is registered for {id}.")),
        }
    }

    pub fn run_action(&mut self, id: &str, pairs: Vec<(String, String)>) -> Result<String, String> {
        // Time the call from the caller's side, and keep what it did, but only
        // while the observability module is on.
        let started = Instant::now();
        let outcome = self.run_action_inner(id, pairs);
        if self.modules.is_on("tool.observability") {
            let micros = started.elapsed().as_micros() as u64;
            self.obs.note_command(id, micros, outcome.is_ok());
            match &outcome {
                Ok(value) => self.obs.trace("action", format!("{id} -> {value}")),
                Err(why) => self.obs.trace("refused", format!("{id}: {why}")),
            }
        }
        outcome
    }

    fn run_action_inner(&mut self, id: &str, pairs: Vec<(String, String)>) -> Result<String, String> {
        // The switch in Modules is real: with the layer off, nothing runs.
        if !self.modules.is_on("tool.intel") {
            let why = "The intelligence layer is off. Turn it on in Modules.".to_string();
            self.console.error("action", &format!("{id}: {why}"));
            return Err(why);
        }
        // An extension action needs the folder, so the module gate and the read
        // come before the registry can say "unknown action".
        if id.starts_with("ext.") {
            self.ensure_extensions()?;
        }
        let args: std::collections::BTreeMap<String, String> = pairs.into_iter().collect();
        let checked = args.clone();
        let mut intel = std::mem::replace(&mut self.intel, crate::intel::Intel::new());
        let grants = intel.grants.clone();
        let outcome = intel.execute(id, args, &grants, &mut |action, args| self.exec_action(action, args));
        self.intel = intel;
        match outcome {
            Ok(value) => {
                // Read the shell back: a claim that did not happen is a failure.
                if let Some((held, seen)) = self.verify_action(id, &checked) {
                    if !held {
                        let why = format!("{id} reported success, but the shell shows {seen}");
                        self.console.error("action", &why);
                        return Err(why);
                    }
                }
                self.console.info("action", &format!("{id} -> {value}"));
                Ok(value)
            }
            Err(error) => {
                let why = error.message();
                self.console.error("action", &format!("{id}: {why}"));
                Err(why)
            }
        }
    }

    /// `--intel-demo`: run the layer against the shell's own state and print
    /// what really happened, including the refusals.
    pub fn demo_intel(&mut self) -> Result<(), String> {
        let mut failures = 0u32;
        let actions = self.intel.actions().len();
        let categories = self.intel.categories().len();
        let granted = self.intel.grants.grants().len();
        intel_line(&mut failures, actions >= 18, format!("{actions} action(s) in {categories} categories, {granted} of {} permissions granted", crate::intel::Permission::ALL.len()));

        let _ = self.intel.bus.subscribe("window.*", "probe");
        match self.run_action("notify", vec![("title".into(), "Layer probe".into()), ("body".into(), "written by --intel-demo".into())]) {
            Ok(value) => {
                let seen = self.notices.latest().map(|notice| notice.title.clone()).unwrap_or_default();
                intel_line(&mut failures, seen == "Layer probe", format!("notify -> {value}; the notice store now holds \"{seen}\""));
            }
            Err(why) => intel_line(&mut failures, false, format!("notify was refused: {why}")),
        }

        let refusals: [(&str, Vec<(String, String)>, &str); 3] = [
            ("nope", Vec::new(), "is not a registered action"),
            ("app.open", Vec::new(), "is required"),
            ("desktop.switch", vec![("index".into(), "abc".into())], "expected a number"),
        ];
        for (id, pairs, expected) in refusals {
            match self.run_action(id, pairs) {
                Ok(value) => intel_line(&mut failures, false, format!("{id} was accepted: {value}")),
                Err(why) => intel_line(&mut failures, why.contains(expected), format!("{id} refused: {why}")),
            }
        }

        // A grant the layer lacks stops the call before the executor runs.
        self.intel.grants.revoke(crate::intel::Permission::Files);
        match self.run_action("search", vec![("query".into(), "probe".into())]) {
            Ok(value) => intel_line(&mut failures, false, format!("search ran without the Files grant: {value}")),
            Err(why) => intel_line(&mut failures, why.contains("Files"), format!("search refused: {why}")),
        }
        self.intel.grants.grant(crate::intel::Permission::Files);

        match self.intel.bus.subscribe("window.*", "probe") {
            Ok(_) => intel_line(&mut failures, false, "a second listener on window.* was accepted".into()),
            Err(why) => intel_line(&mut failures, true, format!("duplicate listener refused: {why}")),
        }
        let delivered = self.intel.bus.publish("window.opened", "probe", std::collections::BTreeMap::new());
        let missed = self.intel.bus.publish("window.frame.moved", "probe", std::collections::BTreeMap::new());
        intel_line(&mut failures, delivered >= 1 && missed == 0, format!("window.* reached {delivered} listeners for window.opened and {missed} for window.frame.moved"));

        let cap = self.intel.bus.cap();
        for _ in 0..cap + 25 {
            self.intel.bus.publish("probe.tick", "probe", std::collections::BTreeMap::new());
        }
        let kept = self.intel.bus.events().len();
        intel_line(&mut failures, kept == cap, format!("{} publishes kept {kept} record(s) (cap {cap})", cap + 25));

        // A publish that arrives while workflows run is recorded and refused.
        let before = self.intel.bus.refused();
        self.automation_busy = true;
        self.emit("window.opened", &[]);
        self.automation_busy = false;
        let refused = self.intel.bus.refused() - before;
        intel_line(&mut failures, refused == 1, format!("a nested publish was refused {refused} time(s)"));

        // The switch in Modules is real, both ways.
        self.modules.disable("tool.intel").ok();
        let off = self.run_action("hub.open", Vec::new());
        intel_line(&mut failures, matches!(&off, Err(why) if why.contains("off")), format!("layer off -> {}", off.err().unwrap_or_else(|| "accepted".into())));
        self.modules.enable("tool.intel").ok();
        let on = self.run_action("hub.open", Vec::new());
        let hub = self.windows.iter().any(|window| window.id == WindowId::Hub && window.open);
        intel_line(&mut failures, on.is_ok() && hub, format!("layer on -> hub.open {}, Hub window open: {hub}", if on.is_ok() { "accepted" } else { "refused" }));

        if failures > 0 {
            return Err(format!("intel: {failures} check(s) failed"));
        }
        Ok(())
    }

    /// The report the Hub shows and the demo prints: the same text from the
    /// same source, or the one sentence that says the module is off.
    pub fn observability_lines(&self) -> Vec<String> {
        if !self.modules.is_on("tool.observability") {
            return vec![crate::observability::OFF_LINE.to_string()];
        }
        self.obs.report().lines()
    }

    /// `--modules-demo`: drive the real module switch and print every step, so
    /// the gate is shown by output, not only by the interaction suite.
    pub fn demo_modules(&mut self) -> Result<(), String> {
        fn line(failures: &mut u32, ok: bool, text: String) {
            println!("modules: {}{text}", if ok { "" } else { "FAIL: " });
            if !ok {
                *failures += 1;
            }
        }

        let mut failures = 0u32;
        let rows = self.modules.rows(&self.config_dir);
        let core = rows.iter().filter(|row| row.core).count();
        println!("modules: {} row(s): {core} core, {} optional", rows.len(), rows.len() - core);
        for row in &rows {
            println!(
                "modules: row {} | {} | {} | v{} | needs {} | data {}",
                row.id,
                row.name,
                if row.core { "core" } else if row.on { "on" } else { "off" },
                row.version,
                if row.needs.is_empty() { "nothing".to_string() } else { row.needs.join(", ") },
                crate::health::human_size(row.size)
            );
        }
        println!("modules: summary: {}", self.modules.summary());

        // One optional app, switched off through the same call the Hub uses.
        let id = "app.files";
        line(&mut failures, self.modules.is_on(id), format!("{id} starts on"));
        match self.modules.disable(id) {
            Ok(text) => println!("modules: disable {id} -> {text}"),
            Err(why) => line(&mut failures, false, format!("disable {id} -> {why}")),
        }
        line(&mut failures, !self.modules.is_on(id), format!("{id} is off after the switch"));

        // The real open path, with the real refusal.
        self.handle(Cmd::Close(WindowId::Files));
        self.open(WindowId::Files);
        let opened = self.windows.iter().any(|window| window.id == WindowId::Files && window.open);
        let toast = self.toast.as_ref().map(|(text, _)| text.clone()).unwrap_or_default();
        line(
            &mut failures,
            !opened && toast.contains("Files is off"),
            format!("open {id} while off: window open {opened}, answer \"{toast}\""),
        );

        // What a restart would read back.
        self.save_extras();
        for text in self.modules.render().lines() {
            println!("modules: saved: {text}");
        }
        let path = self.config_path("modules.txt");
        let disk = std::fs::read_to_string(&path).unwrap_or_default();
        line(
            &mut failures,
            disk.contains("off|app.files"),
            format!("saved file {} keeps off|app.files ({} bytes)", path.display(), disk.len()),
        );

        // Back on, so the probe leaves the module usable and proves both ways.
        self.modules.enable(id).ok();
        self.open(WindowId::Files);
        let opened = self.windows.iter().any(|window| window.id == WindowId::Files && window.open);
        line(&mut failures, opened, format!("open {id} when on: window open {opened}"));
        self.handle(Cmd::Close(WindowId::Files));
        self.save_extras();
        for text in self.modules.render().lines() {
            println!("modules: saved after on: {text}");
        }
        println!("modules: summary after the switch: {}", self.modules.summary());
        if failures > 0 {
            return Err(format!("modules: {failures} check(s) failed"));
        }
        Ok(())
    }

    /// `--observability-demo`: draw real frames, run real actions, and print
    /// the report the Hub prints, including the memory fallback path.
    pub fn demo_observability(&mut self) -> Result<(), String> {
        let mut failures = 0u32;
        let ctx = egui::Context::default();
        crate::fonts::install(&ctx, &self.theme.doc.fonts);
        for _ in 0..90 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                ..Default::default()
            };
            let core = &mut *self;
            let _ = ctx.run(input, |ctx| core.draw(ctx));
        }

        let report = self.obs.report();
        for line in self.observability_lines() {
            println!("obs: {line}");
        }
        obs_line(&mut failures, !report.uptime.is_zero(), format!("uptime {} is measured from the run", crate::observability::uptime_text(report.uptime)));
        obs_line(&mut failures, report.frames + 1 == 90, format!("{} frame(s) recorded; the first draw only starts the clock", report.frames));
        obs_line(&mut failures, matches!((report.p50, report.p95), (Some(p50), Some(p95)) if p95 >= p50), format!("p50 {:?} µs, p95 {:?} µs, worst {:?} µs", report.p50, report.p95, report.worst));

        let _ = self.run_action("notify", vec![("title".into(), "Observed".into()), ("body".into(), "a measured call".into())]);
        let refused_now = self.run_action("nope", Vec::new()).is_err();
        let report = self.obs.report();
        obs_line(&mut failures, report.commands == 2 && report.refused == 1 && refused_now, format!("commands: {} ({} refused), slowest {:?}", report.commands, report.refused, report.slowest));
        obs_line(&mut failures, report.trace_len >= 2 && report.trace.first().is_some_and(|line| line.contains("refused nope")), format!("{} trace record(s), newest: {:?}", report.trace_len, report.trace.first()));

        // The rings hold their cap and drop the oldest.
        for index in 0..crate::observability::TRACE_CAP + 10 {
            self.obs.trace("probe", format!("line {index}"));
        }
        let kept = self.obs.trace_len();
        obs_line(&mut failures, kept == crate::observability::TRACE_CAP, format!("{} traces kept (cap {})", kept, crate::observability::TRACE_CAP));

        // A refused memory probe says so instead of inventing a number.
        self.obs.fail_memory("simulated: the platform probe refused");
        let fallback = self.obs.report().memory_line();
        println!("obs: {fallback}");
        obs_line(&mut failures, fallback.contains("unavailable") && !fallback.contains("MiB"), "the fallback names the failure and shows no figure".into());
        std::thread::sleep(Duration::from_millis(1_050));
        self.obs.sample_memory_if_due();
        let recovered = self.obs.report();
        obs_line(&mut failures, recovered.memory.is_some_and(|bytes| bytes > 0), format!("a later real reading: {}", recovered.memory_line()));

        // The module gate is real both ways.
        let before = self.obs.report().commands;
        self.modules.disable("tool.observability").ok();
        let off = self.observability_lines();
        let _ = self.run_action("hub.open", Vec::new());
        let after = self.obs.report().commands;
        obs_line(&mut failures, after == before && off == vec![crate::observability::OFF_LINE.to_string()], format!("module off -> \"{}\", commands {before} -> {after}", off.join(" / ")));
        self.modules.enable("tool.observability").ok();
        let on = self.observability_lines();
        obs_line(&mut failures, on.first().is_some_and(|line| line.starts_with("Uptime")), format!("module on -> {}", on.first().cloned().unwrap_or_default()));

        if failures > 0 {
            return Err(format!("observability: {failures} check(s) failed"));
        }
        Ok(())
    }

    /// Read an action's claimed effect back from the shell's own state. `None`
    /// means the effect is not observable here (a palette, a lock), so there is
    /// nothing to check rather than a silent pass.
    fn verify_action(&self, id: &str, args: &std::collections::BTreeMap<String, String>) -> Option<(bool, String)> {
        let get = |key: &str| args.get(key).cloned().unwrap_or_default();
        let window = |id: WindowId| self.windows.iter().any(|window| window.id == id && window.open);
        match id {
            "notify" => {
                let title = get("title");
                let seen = self.notices.latest().map(|notice| notice.title.clone()).unwrap_or_else(|| "no notice".into());
                Some((seen == title, format!("notice \"{seen}\"")))
            }
            "app.open" | "app.close" => {
                let key = get("app");
                let Some(window_id) = WindowId::from_key(&key) else { return Some((false, format!("no application {key}"))) };
                let open = window(window_id);
                let held = open == (id == "app.open");
                Some((held, format!("{} {}", window_id.app_name(), if open { "open" } else { "closed" })))
            }
            "desktop.switch" => {
                let index: usize = get("index").parse().unwrap_or(usize::MAX);
                Some((self.workspace == index, format!("desktop {}", self.workspace + 1)))
            }
            "theme.set" => {
                let recipe = get("recipe");
                let active = self.theme_studio.active().id.clone();
                Some((active == recipe, format!("theme {active}")))
            }
            "hub.open" => Some((window(WindowId::Hub), format!("hub {}", if window(WindowId::Hub) { "open" } else { "closed" }))),
            _ => None,
        }
    }

    fn automation_context(&self) -> std::collections::BTreeMap<String, String> {
        let mut context = std::collections::BTreeMap::new();
        context.insert("desktop".into(), self.workspace.to_string());
        context.insert("focus".into(), self.focus_profiles.active_id().unwrap_or("none").to_string());
        context.insert("profile".into(), self.profiles.active_id().to_string());
        context
    }

    /// Publish an event and let matching workflows run. Re-entrant publishes are
    /// ignored so a workflow cannot start itself in a loop.
    fn emit(&mut self, topic: &str, pairs: &[(&str, &str)]) {
        let mut payload = std::collections::BTreeMap::new();
        for (key, value) in pairs {
            payload.insert((*key).to_string(), (*value).to_string());
        }
        let reached = self.intel.bus.publish(topic, "shell", payload.clone());
        self.console.info("event", topic);
        if self.modules.is_on("tool.observability") {
            self.obs.trace("event", format!("{topic} reached {reached} listener(s)"));
        }
        if self.automation_busy {
            // A workflow started a topic while workflows run: the bus records
            // it, and the emitter refuses to start another round.
            self.intel.bus.note_refusal();
            return;
        }
        let workflows = self.automations.match_event(topic, &payload);
        if workflows.is_empty() {
            return;
        }
        self.automation_busy = true;
        for id in workflows {
            self.handle(Cmd::AutomationRun(id));
        }
        self.automation_busy = false;
    }

    /// Change the real default output, read it back, and keep the shell
    /// slider in sync. A failed backend operation never updates the UI with
    /// the requested value as though the hardware accepted it.
    fn set_system_volume(&mut self, level: f32, muted: bool) -> bool {
        match crate::audio_center::apply(level, muted) {
            Ok(system) => {
                self.volume = system.level;
                self.audio.master = system.level;
                self.audio.muted = system.muted;
                self.audio.error = None;
                self.audio.notice = Some(format!(
                    "System output set to {}%{}",
                    (system.level * 100.0).round() as u32,
                    if system.muted { ", muted" } else { "" }
                ));
                true
            }
            Err(why) => {
                self.audio.error = Some(why.clone());
                self.toast = Some((format!("Volume unavailable: {why}"), Instant::now()));
                false
            }
        }
    }

    fn apply_focus(&mut self, effects: &crate::focus::Effects) {
        self.notices.dnd = effects.notifications == Some(crate::focus::Notifications::None);
        self.notices.important_only = effects.notifications == Some(crate::focus::Notifications::Important);
        if let Some(volume) = effects.volume {
            let level = volume.clamp(0.0, 1.0);
            let muted = self.audio.muted && level <= 0.0;
            let _ = self.set_system_volume(level, muted);
        }
        if let Some(mode) = &effects.mode {
            self.theme = self.theme.with_mode(if mode == "light" { crate::tokens::Mode::Light } else { crate::tokens::Mode::Dark });
        }
        if let Some(shortcuts) = &effects.shortcuts {
            self.shortcuts = crate::shortcuts::Shortcuts::parse(shortcuts);
            self.save_shortcuts();
        }
        if let Some(apps) = &effects.open_apps {
            for app in apps {
                if let Some(window) = WindowId::from_key(app) {
                    if !self.windows.iter().any(|entry| entry.id == window && entry.open) {
                        self.handle(Cmd::Open(window));
                    }
                }
            }
        }
        if let Some(desktop) = effects.desktop {
            if desktop < self.desktops.len() {
                self.switch_desktop(desktop);
            }
        }
        let _ = self.focus_profiles.write_timer(&self.config_dir.join("systemd/user"));
        self.emit("focus.activated", &[("profile", &effects.profile)]);
        self.save_extras();
    }

    /// One local user timer tick: apply the scheduled profile inside its window,
    /// leave it outside. Does nothing when the schedule is off.
    pub fn focus_schedule_tick(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let schedule = self.focus_profiles.schedule().clone();
        if !schedule.enabled {
            return Ok(());
        }
        let now = chrono::Local::now().format("%H:%M").to_string();
        if crate::focus::in_window(&schedule.start, &schedule.end, &now) {
            if self.focus_profiles.active_id() != Some(schedule.profile.as_str()) {
                if let Ok(effects) = self.focus_profiles.activate(&schedule.profile) {
                    self.apply_focus(&effects);
                }
            }
        } else if self.focus_profiles.active_id() == Some(schedule.profile.as_str()) {
            if let Some(effects) = self.focus_profiles.deactivate() {
                self.apply_focus(&effects);
            }
        }
        Ok(())
    }

    fn apply_profile_effects(&mut self, effects: &crate::profiles::Effects) {
        if self.theme_studio.activate(&effects.recipe).is_ok() {
            let applied = self.theme_studio.apply(&mut self.theme);
            self.text_scale = crate::a11y::Settings::clamp_scale(effects.text_scale * applied.text_scale);
            self.reduced_motion = self.a11y.settings.reduced_motion || !applied.motion;
        }
        if let Some(wallpaper) = crate::prefs::Wallpaper::parse(&effects.wallpaper) {
            self.wallpaper = wallpaper;
        }
        if let Some(position) = crate::prefs::DockPosition::parse(&effects.dock_position) {
            self.dock_position = position;
        }
        if let Some(style) = crate::prefs::DockStyle::parse(&effects.dock_style) {
            self.dock_style = style;
        }
        if let Some(size) = crate::prefs::DockSize::parse(&effects.dock_size) {
            self.dock_size = size;
        }
        if let Some(shortcuts) = &effects.shortcuts {
            self.shortcuts = crate::shortcuts::Shortcuts::parse(shortcuts);
            self.save_shortcuts();
        }
        if let Some(focus) = &effects.focus {
            if let Ok(applied) = self.focus_profiles.activate(focus) {
                self.apply_focus(&applied);
            }
        }
        self.emit("profile.activated", &[("profile", &effects.profile)]);
        self.save_extras();
    }

    fn load_extras(&mut self) {
        let names = [
            "focus.txt", "automations.txt", "clipboard.txt", "library.txt", "profiles.txt", "a11y.txt", "privacy.txt", "widgets.txt", "themes.txt", "audio.txt", "displays.txt", "updates.txt", "permissions.txt", "modules.txt",
        ];
        let mut files = std::collections::BTreeMap::new();
        for name in names {
            files.insert(name, std::fs::read_to_string(self.config_path(name)).unwrap_or_default());
        }
        let text = |name: &str| files.get(name).cloned().unwrap_or_default();
        self.focus_profiles = crate::focus::Focus::parse(&text("focus.txt"));
        let automations = text("automations.txt");
        self.automations = if automations.trim().is_empty() { crate::automations::Automations::with_examples() } else { crate::automations::Automations::parse(&automations) };
        self.clipboard = crate::clipboard::Clipboard::parse(&text("clipboard.txt"));
        self.library = crate::library::Library::parse(&text("library.txt"));
        self.profiles = crate::profiles::Profiles::parse(&text("profiles.txt"));
        self.a11y = crate::a11y::Accessibility::parse(&text("a11y.txt"));
        self.privacy = crate::privacy::Privacy::parse(&text("privacy.txt"));
        let widgets = text("widgets.txt");
        self.widgets = if widgets.trim().is_empty() { crate::widgets_system::Widgets::new() } else { crate::widgets_system::Widgets::parse(&widgets) };
        let base = self.theme_studio.base().clone();
        self.theme_studio = crate::theme_studio::Studio::parse(base, &text("themes.txt"));
        self.audio = crate::audio_center::AudioCenter::parse(&text("audio.txt"));
        self.displays = crate::displays::Displays::parse(&text("displays.txt"));
        self.updates = crate::updates::Updates::parse(self.updates.source.clone(), &text("updates.txt"));
        self.modules = crate::modules::Manager::parse(&self.config_dir, &text("modules.txt"));
        // The Browser session loads only when its module is on. With it off,
        // the state file is never read and its lists never exist.
        if self.modules.is_on("app.browser") {
            self.browser.ensure_state();
        }
        self.intel.parse_grants(&text("permissions.txt"));
        let pins = text("dock-pins.txt");
        if !pins.trim().is_empty() {
            let parsed: Vec<WindowId> = pins.lines().filter_map(WindowId::from_key).filter(|id| *id != WindowId::FilesTab).collect();
            if !parsed.is_empty() {
                self.dock_pinned = parsed;
            }
        }
        self.dock_autohide = text("dock-autohide.txt").trim() == "1";
        self.clipboard.monitoring = self.privacy.clipboard_history;
        // The extension folder is not read at boot: no file, no parse, no
        // registered action until a person asks for it or calls one.
        // The prefs file and CLI were applied before this point. Do not let
        // an older a11y.txt turn a saved high-contrast choice back off.
        let saved_high_contrast = self.high_contrast;
        self.a11y.settings.high_contrast |= saved_high_contrast;
        self.text_scale = self.a11y.settings.text_scale;
        self.high_contrast = saved_high_contrast || self.a11y.settings.high_contrast;
        self.reduced_motion = self.a11y.settings.reduced_motion;
        self.focus.always_visible = self.a11y.settings.always_show_focus;
        if !text("themes.txt").trim().is_empty() {
            let applied = self.theme_studio.apply(&mut self.theme);
            self.text_scale = self.a11y.settings.text_scale * applied.text_scale;
            if let Some(wallpaper) = crate::prefs::Wallpaper::parse(&applied.wallpaper) {
                self.wallpaper = wallpaper;
            }
        }
        self.console.info("shell", "Aether Hub state loaded");
    }

    /// Put the signed-in person's saved preferences into the running desktop.
    /// Only keys the account actually has are touched.
    pub fn apply_account_prefs(&mut self) {
        if let Some(theme) = self.accounts.current_pref("theme") {
            let mode = if theme == "light" { crate::tokens::Mode::Light } else { crate::tokens::Mode::Dark };
            if self.theme.mode != mode {
                self.handle(Cmd::SetMode(mode));
            }
        }
        if let Some(scale) = self.accounts.current_pref("scale").and_then(|value| value.parse::<f32>().ok()) {
            let known = crate::prefs::SCALE_STEPS.iter().any(|step| (*step - scale).abs() < 0.01);
            let changed = self.prefs.scale.map(|current| (current - scale).abs() > 0.01).unwrap_or(true);
            if known && changed {
                self.handle(Cmd::Desktop(crate::desktop_settings::DesktopCmd::Scale(Some(scale))));
            }
        }
    }

    pub fn save_extras(&self) {
        let writes = [
            ("focus.txt", self.focus_profiles.render()),
            ("automations.txt", self.automations.render()),
            ("clipboard.txt", self.clipboard.render()),
            ("library.txt", self.library.render()),
            ("profiles.txt", self.profiles.render()),
            ("a11y.txt", self.a11y.render()),
            ("privacy.txt", self.privacy.render()),
            ("widgets.txt", self.widgets.render()),
            ("themes.txt", self.theme_studio.render()),
            ("audio.txt", self.audio.render()),
            ("displays.txt", self.displays.render()),
            ("modules.txt", self.modules.render()),
            ("updates.txt", self.updates.render()),
            ("permissions.txt", self.intel.render()),
            ("dock-pins.txt", self.dock_pinned.iter().map(|id| id.key()).collect::<Vec<_>>().join("
")),
            ("dock-autohide.txt", if self.dock_autohide { "1".to_string() } else { "0".to_string() }),
        ];
        for (name, text) in writes {
            if let Err(error) = std::fs::write(self.config_path(name), text) {
                eprintln!("hub state {name}: {error}");
            }
        }
    }

    fn save_groups(&self) {
        if let Err(error) = self.groups.save(&self.config_path("groups.json")) {
            eprintln!("groups: {error}");
        }
    }

    fn save_terminal_config(&self) {
        if let Err(error) = std::fs::write(self.config_path("terminal.conf"), self.terminal.appearance.render()) {
            eprintln!("terminal: {error}");
        }
    }

    fn record_activity(&mut self, kind: crate::activity::Kind, id: &str, label: &str) {
        if self.timeline.record(kind, id, label, chrono::Local::now().timestamp()) {
            if let Err(error) = self.timeline.save(&self.config_path("activity.json")) {
                eprintln!("activity: {error}");
            }
        }
    }

    fn rebuild_palette(&mut self) {
        let mut entries: Vec<crate::palette::Entry> = Vec::new();
        for id in WindowId::all() {
            if id == WindowId::FilesTab {
                continue;
            }
            entries.push(crate::palette::Entry::new(&format!("app:{}", id.key()), id.app_name(), id.title(), crate::palette::Kind::App).with_keywords(&["open", "window"]));
        }
        for (index, label) in ["Appearance", "Motion", "Display", "Aether AI", "Apps", "About"].iter().enumerate() {
            entries.push(crate::palette::Entry::new(&format!("settings:{index}"), *label, "Settings", crate::palette::Kind::Setting).with_keywords(&["preferences", "options", "configure"]));
        }
        let commands = [
            ("theme-dark", "Switch to the dark theme", "Appearance"),
            ("theme-light", "Switch to the light theme", "Appearance"),
            ("theme-toggle", "Toggle the theme", "Appearance"),
            ("wallpaper-next", "Next wallpaper", "Desktop"),
            ("dock-position", "Cycle the dock position", "Desktop"),
            ("tiling", "Toggle window tiling", "Windows"),
            ("layout-2", "Arrange windows in two columns", "Windows"),
            ("layout-3", "Arrange windows in three columns", "Windows"),
            ("layout-main", "Arrange windows as main and stack", "Windows"),
            ("layout-grid", "Arrange windows in a grid", "Windows"),
            ("lock", "Lock the screen", "System"),
            ("notifications", "Open notifications", "System"),
            ("timeline", "Open the activity timeline", "System"),
            ("shortcuts", "Keyboard shortcuts", "System"),
            ("terminal", "Open Aether Terminal", "Terminal"),
            ("terminal-new-tab", "New terminal tab", "Terminal"),
            ("workspace-new", "New workspace", "Workspaces"),
            ("session-toggle", "Toggle session restore", "System"),
            ("reset-appearance", "Reset appearance", "System"),
            ("palette", "Open the command palette", "Desktop"),
            ("groups", "Window groups", "Collections of windows used together"),
            ("groups-smart", "Group related windows", "Smart grouping of open windows"),
            ("hub", "Aether Hub", "Clipboard, focus, automation, panels and developer tools"),
            ("focus-toggle", "Leave focus mode", "Focus"),
            ("clipboard", "Clipboard history", "Recent copies, pins and privacy"),
            ("install", "Install AetherOS", "Install AetherOS to a disk"),
        ];
        for app in self.library.apps().iter().take(60) {
            entries.push(crate::palette::Entry::new(&format!("libapp:{}", app.id), &app.name, &app.detail, crate::palette::Kind::App).with_keywords(&[&app.category]));
        }
        for (id, title, detail) in commands {
            entries.push(crate::palette::Entry::new(&format!("cmd:{id}"), title, detail, crate::palette::Kind::Command));
        }
        for (index, desktop) in self.desktops.desktops.iter().enumerate() {
            entries.push(crate::palette::Entry::new(&format!("desktop:{index}"), &desktop.name, &format!("Workspace {} · {} windows", index + 1, desktop.count()), crate::palette::Kind::Workspace).with_keywords(&["desktop", "workspace", "switch"]));
        }
        for event in self.timeline.recent(crate::activity::Kind::File, 10) {
            entries.push(crate::palette::file_entry(&event.id));
        }
        for native in crate::terminal::NATIVES.iter() {
            entries.push(crate::palette::Entry::new(&format!("term:{}", native.name), native.usage, native.help, crate::palette::Kind::Terminal));
        }
        if self.file_index.is_empty() {
            let mut roots = if self.args.capture.is_some() || self.args.capture_all.is_some() { vec![self.design_dir()] } else { Vec::new() };
            if let Some(home) = crate::terminal::home_dir() {
                for name in ["Desktop", "Documents", "Downloads"] {
                    let path = home.join(name);
                    if path.is_dir() {
                        roots.push(path);
                    }
                }
            }
            self.file_index = crate::palette::index_files(&roots, 2, 240);
        }
        entries.extend(self.file_index.iter().cloned());
        self.palette.set_entries(entries);
    }

    pub fn open_palette(&mut self) {
        self.rebuild_palette();
        self.palette.show();
    }

    fn activate_palette(&mut self) {
        let Some(entry) = self.palette.results().get(self.palette.cursor).map(|entry| (*entry).clone()) else { return };
        let id = entry.id.clone();
        if self.palette.commit(&id).is_some() {
            self.save_palette_state();
            self.run_palette_id(&id);
        }
    }

    fn run_palette_id(&mut self, id: &str) {
        if let Some(key) = id.strip_prefix("app:") {
            if let Some(window) = WindowId::from_key(key) {
                self.handle(Cmd::Open(window));
            }
        } else if let Some(index) = id.strip_prefix("settings:") {
            if let Ok(index) = index.parse::<usize>() {
                self.settings.section = index;
                self.handle(Cmd::Open(WindowId::Settings));
            }
        } else if let Some(index) = id.strip_prefix("desktop:") {
            if let Ok(index) = index.parse::<usize>() {
                self.switch_desktop(index);
            }
        } else if let Some(path) = id.strip_prefix("file:") {
            let path = PathBuf::from(path);
            if path.exists() {
                self.files.open_path(path.clone());
                self.handle(Cmd::Open(WindowId::Files));
                self.record_activity(crate::activity::Kind::File, &path.display().to_string(), &format!("Opened {}", path.display()));
            } else {
                self.toast = Some((format!("{} is no longer there", path.display()), Instant::now()));
            }
        } else if let Some(name) = id.strip_prefix("term:") {
            self.handle(Cmd::Open(WindowId::Terminal));
            self.terminal.active_mut().input = format!("{name} ");
        } else if let Some(name) = id.strip_prefix("libapp:") {
            self.handle(Cmd::LibraryLaunch(name.to_string()));
        } else if let Some(name) = id.strip_prefix("cmd:") {
            self.run_command(name);
        }
    }

    fn run_command(&mut self, name: &str) {
        match name {
            "theme-dark" => self.set_mode(crate::tokens::Mode::Dark),
            "theme-light" => self.set_mode(crate::tokens::Mode::Light),
            "theme-toggle" => {
                let next = if self.theme.mode == crate::tokens::Mode::Dark { crate::tokens::Mode::Light } else { crate::tokens::Mode::Dark };
                self.set_mode(next);
            }
            "wallpaper-next" => self.handle(Cmd::CycleWallpaper),
            "dock-position" => self.handle(Cmd::CycleDockPosition),
            "tiling" => self.handle(Cmd::ToggleTiling),
            "layout-2" => self.handle(Cmd::WindowLayout(0)),
            "layout-3" => self.handle(Cmd::WindowLayout(1)),
            "layout-main" => self.handle(Cmd::WindowLayout(2)),
            "layout-grid" => self.handle(Cmd::WindowLayout(3)),
            "lock" => self.handle(Cmd::LockScreen),
            "notifications" => self.handle(Cmd::ToggleNotifications(!self.notif_open)),
            "timeline" => self.handle(Cmd::Open(WindowId::Timeline)),
            "shortcuts" => self.shortcuts_open = true,
            "terminal" => self.handle(Cmd::Open(WindowId::Terminal)),
            "terminal-new-tab" => self.handle(Cmd::TerminalNewTab),
            "workspace-new" => {
                let name = format!("Workspace {}", self.desktops.len() + 1);
                match self.desktops.create(&name) {
                    Ok(index) => {
                        self.save_desktops();
                        self.switch_desktop(index);
                        self.toast = Some((format!("{name} created"), Instant::now()));
                    }
                    Err(error) => self.toast = Some((error, Instant::now())),
                }
            }
            "session-toggle" => {
                self.session.set_restore(!self.session.restore);
                let state = if self.session.restore { "Session restore is on" } else { "Session restore is off" };
                self.toast = Some((state.into(), Instant::now()));
            }
            "reset-appearance" => self.handle(Cmd::AskReset),
            "groups" => self.groups_open = true,
            "groups-smart" => {
                self.handle(Cmd::GroupSmart);
                self.groups_open = true;
            }
            "hub" => self.handle(Cmd::Open(WindowId::Hub)),
            "focus-toggle" => self.handle(Cmd::IntelExec("focus.off".into(), Vec::new())),
            "clipboard" => {
                self.hub.section = crate::screens::hub::Section::Clipboard;
                self.handle(Cmd::Open(WindowId::Hub));
            }
            "install" => self.handle(Cmd::InstallAetherOS),
            _ => {}
        }
    }

    fn apply_terminal_effect(&mut self, effect: crate::terminal::Effect) {
        use crate::terminal::{Effect, Line, WorkspaceCmd};
        match effect {
            Effect::Open(target) => {
                if let Some(path) = target.strip_prefix("files:") {
                    let path = PathBuf::from(path);
                    self.files.open_path(path.clone());
                    self.handle(Cmd::Open(WindowId::Files));
                    self.record_activity(crate::activity::Kind::File, &path.display().to_string(), &format!("Opened {}", path.display()));
                } else if let Some(window) = WindowId::from_key(&target) {
                    self.handle(Cmd::Open(window));
                } else {
                    self.terminal.active_mut().push(Line { stream: crate::terminal::Stream::Err, text: format!("{target} is not an application in this build.") });
                }
            }
            Effect::Close(target) => {
                if let Some(window) = WindowId::from_key(&target) {
                    self.handle(Cmd::Close(window));
                    self.terminal.active_mut().push(Line::info(&format!("Closed {}.", window.app_name())));
                } else {
                    self.terminal.active_mut().push(Line { stream: crate::terminal::Stream::Err, text: format!("{target} is not an application in this build.") });
                }
            }
            Effect::Theme(value) => {
                let mode = match value.as_str() {
                    "dark" => crate::tokens::Mode::Dark,
                    "light" => crate::tokens::Mode::Light,
                    "toggle" | "next" => {
                        if self.theme.mode == crate::tokens::Mode::Dark { crate::tokens::Mode::Light } else { crate::tokens::Mode::Dark }
                    }
                    _ => self.theme.mode,
                };
                self.set_mode(mode);
                self.terminal.active_mut().push(Line::info(&format!("Theme: {}.", if mode == crate::tokens::Mode::Dark { "dark" } else { "light" })));
            }
            Effect::Settings(section) => {
                let index = match section.to_ascii_lowercase().as_str() {
                    "appearance" | "theme" => 0,
                    "motion" => 1,
                    "display" => 2,
                    "ai" | "aether-ai" => 3,
                    "apps" => 4,
                    "about" => 5,
                    _ => 0,
                };
                self.settings.section = index;
                self.handle(Cmd::Open(WindowId::Settings));
                self.terminal.active_mut().push(Line::info("Settings opened."));
            }
            Effect::Workspace(command) => self.terminal_workspace(command),
            Effect::Search(query) => {
                self.open_palette();
                self.palette.set_query(&query);
                self.record_activity(crate::activity::Kind::Search, &format!("search:{query}"), &format!("Searched for {query}"));
                self.terminal.active_mut().push(Line::info(&format!("Showing results for {query} in the command palette.")));
            }
            Effect::Clear => {}
        }
        let _ = WorkspaceCmd::List;
    }

    fn terminal_workspace(&mut self, command: crate::terminal::WorkspaceCmd) {
        use crate::terminal::{Line, WorkspaceCmd};
        match command {
            WorkspaceCmd::List => {
                let rows: Vec<String> = self
                    .desktops
                    .overview()
                    .iter()
                    .enumerate()
                    .map(|(index, (name, count, active))| format!("{}{}  {name}  ({count} windows)", if *active { "*" } else { " " }, index + 1))
                    .collect();
                for row in rows {
                    self.terminal.active_mut().push(Line::out(&row));
                }
            }
            WorkspaceCmd::New(name) => match self.desktops.create(&name) {
                Ok(index) => {
                    let created = self.desktops.desktops[index].name.clone();
                    self.save_desktops();
                    self.switch_desktop(index);
                    self.terminal.active_mut().push(Line::info(&format!("{created} created and opened.")));
                }
                Err(error) => self.terminal.active_mut().push(Line { stream: crate::terminal::Stream::Err, text: error }),
            },
            WorkspaceCmd::Rename(index, name) => {
                let index = index.saturating_sub(1);
                match self.desktops.rename(index, &name) {
                    Ok(()) => {
                        self.save_desktops();
                        self.terminal.active_mut().push(Line::info("Desktop renamed."));
                    }
                    Err(error) => self.terminal.active_mut().push(Line { stream: crate::terminal::Stream::Err, text: error }),
                }
            }
            WorkspaceCmd::Delete(index) => {
                let index = index.saturating_sub(1);
                match self.desktops.delete(index) {
                    Ok(target) => {
                        for window in self.windows.iter_mut() {
                            if window.workspace == index {
                                window.workspace = target;
                            } else if window.workspace > index {
                                window.workspace -= 1;
                            }
                        }
                        self.workspace = self.desktops.current;
                        self.capture_desktop_frames();
                        self.save_desktops();
                        self.save_session();
                        let note = self.desktops.notice.clone().unwrap_or_else(|| "Desktop removed.".into());
                        self.terminal.active_mut().push(Line::info(&note));
                    }
                    Err(error) => self.terminal.active_mut().push(Line { stream: crate::terminal::Stream::Err, text: error }),
                }
            }
            WorkspaceCmd::Switch(index) => {
                self.switch_desktop(index.saturating_sub(1));
                let name = self.desktops.active().name.clone();
                self.terminal.active_mut().push(Line::info(&format!("Switched to {name}.")));
            }
            WorkspaceCmd::Next => {
                self.next_desktop();
                let name = self.desktops.active().name.clone();
                self.terminal.active_mut().push(Line::info(&format!("Switched to {name}.")));
            }
            WorkspaceCmd::Prev => {
                self.previous_desktop();
                let name = self.desktops.active().name.clone();
                self.terminal.active_mut().push(Line::info(&format!("Switched to {name}.")));
            }
        }
    }

    fn rect4(rect: Rect) -> crate::workspaces::Rect4 {
        crate::workspaces::Rect4::new(rect.min.x, rect.min.y, rect.width(), rect.height())
    }

    fn from_rect4(rect: crate::workspaces::Rect4) -> Rect {
        Rect::from_min_size(Pos2::new(rect.x, rect.y), Vec2::new(rect.w, rect.h))
    }

    fn capture_desktop_frames(&mut self) {
        let current = self.workspace;
        let frames: Vec<(String, crate::workspaces::Rect4, bool)> = self
            .windows
            .iter()
            .filter(|window| window.open && window.workspace == current)
            .map(|window| (window.id.key().to_string(), ShellCore::rect4(window.rect), window.maximized))
            .collect();
        for (id, frame, maximized) in frames {
            self.desktops.observe(current, &id, frame, maximized);
        }
    }

    fn restore_desktop_frames(&mut self) {
        let current = self.workspace;
        for window in self.windows.iter_mut() {
            if !window.open {
                continue;
            }
            if let Some((frame, maximized)) = self.desktops.window_frame(current, window.id.key()) {
                window.rect = ShellCore::from_rect4(frame);
                window.maximized = maximized;
            }
        }
    }

    pub fn switch_desktop(&mut self, index: usize) {
        if index >= self.desktops.len() || index == self.workspace {
            return;
        }
        self.capture_desktop_frames();
        if !self.desktops.switch(index) {
            return;
        }
        self.workspace = index;
        for window in self.windows.iter_mut() {
            window.minimized = false;
        }
        self.restore_desktop_frames();
        self.workspace_anim = 1.0;
        self.active = self.windows.iter().filter(|w| w.open && !w.minimized && w.workspace == index).max_by_key(|w| w.z).map(|w| w.id);
        let name = self.desktops.desktops[index].name.clone();
        self.record_activity(crate::activity::Kind::Workspace, &format!("desktop-{index}"), &format!("Switched to {name}"));
        self.save_desktops();
        self.save_session();
    }

    fn next_desktop(&mut self) {
        let next = (self.workspace + 1) % self.desktops.len();
        self.switch_desktop(next);
    }

    fn previous_desktop(&mut self) {
        let next = (self.workspace + self.desktops.len() - 1) % self.desktops.len();
        self.switch_desktop(next);
    }

    pub fn snapshot(&self) -> crate::session::Snapshot {
        let windows = self
            .windows
            .iter()
            .map(|window| crate::session::WindowState {
                id: window.id.key().to_string(),
                open: window.open,
                desktop: window.workspace,
                frame: Self::rect4(window.rect),
                maximized: window.maximized,
                minimized: window.minimized,
            })
            .collect();
        crate::session::Snapshot {
            version: crate::session::VERSION,
            at: chrono::Local::now().timestamp(),
            clean: false,
            current: self.workspace,
            desktops: self.desktops.desktops.clone(),
            windows,
        }
    }

    pub fn save_session(&mut self) {
        if !self.session.restore {
            return;
        }
        self.session.save(self.snapshot());
    }

    /// Called on a normal exit, so the next start knows the stop was orderly.
    pub fn finish_session(&mut self) {
        if !self.session.restore {
            return;
        }
        self.capture_desktop_frames();
        let mut snapshot = self.snapshot();
        snapshot.clean = true;
        self.session.last = Some(snapshot);
        self.session.finish();
    }

    fn restore_session(&mut self) {
        if !self.session.restore {
            return;
        }
        let keys: Vec<&str> = WindowId::all().iter().map(|id| id.key()).collect();
        let Some((snapshot, notes)) = self.session.validate(&keys, self.args.size) else { return };
        if !snapshot.desktops.is_empty() {
            self.desktops.desktops = snapshot.desktops;
            if self.desktops.desktops.len() > crate::workspaces::MAX_DESKTOPS {
                self.desktops.desktops.truncate(crate::workspaces::MAX_DESKTOPS);
            }
            self.desktops.current = snapshot.current.min(self.desktops.desktops.len().saturating_sub(1));
        }
        self.workspace = snapshot.current.min(self.desktops.len().saturating_sub(1));
        self.desktops.current = self.workspace;
        for state in snapshot.windows {
            let Some(id) = WindowId::from_key(&state.id) else { continue };
            if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
                window.open = state.open;
                window.workspace = state.desktop.min(self.desktops.len().saturating_sub(1));
                window.rect = Self::from_rect4(state.frame).intersect(Rect::from_min_size(Pos2::ZERO, Vec2::new(self.args.size.0, self.args.size.1)));
                window.maximized = state.maximized;
                window.minimized = state.minimized;
                window.anim = 1.0;
            }
        }
        self.active = self.windows.iter().filter(|w| w.open && !w.minimized && w.workspace == self.workspace).max_by_key(|w| w.z).map(|w| w.id);
        if !notes.is_empty() {
            self.timeline.record(crate::activity::Kind::Session, "session:restore", &format!("Session restored; {} note(s)", notes.len()), chrono::Local::now().timestamp());
        }
        if let Some(notice) = self.session.notice.clone() {
            self.toast = Some((notice, Instant::now()));
        }
    }

    pub fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Open(id) => {
                self.open(id);
                if id == WindowId::Terminal {
                    // Opening or returning to the terminal puts the caret back in
                    // the prompt, so a person can type at once.
                    self.terminal.focus_requested = true;
                }
                self.launcher_open = false;
                self.control_open = false;
            }
            Cmd::Toggle(id) => {
                if self.windows.iter().any(|w| w.id == id && w.open) {
                    self.handle(Cmd::Close(id));
                } else {
                    self.handle(Cmd::Open(id));
                }
            }
            Cmd::Close(id) => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                    if w.open && !self.reduced_motion {
                        self.closing.push((w.rect, Instant::now()));
                    }
                    w.open = false;
                    w.anim = 0.0;
                }
                self.active = self.windows.iter().filter(|w| w.open && w.workspace == self.workspace).max_by_key(|w| w.z).map(|w| w.id);
            }
            Cmd::Focus(id) => {
                self.active = Some(id);
                self.bring_to_front(id);
            }
            Cmd::SetMode(mode) => self.set_mode_saved(mode),
            Cmd::SetGlassMode(mode) => {
                self.glass_mode = mode;
                self.save_state();
            }
            Cmd::ToggleTransparency => {
                self.reduce_transparency = !self.reduce_transparency;
                self.save_state();
            }
            Cmd::ToggleContrast => {
                self.high_contrast = !self.high_contrast;
                // Both files hold the choice; keep them in step so an older
                // a11y.txt cannot turn it back on at the next login.
                self.a11y.settings.high_contrast = self.high_contrast;
                self.save_state();
                self.save_extras();
            }
            Cmd::SetDockPosition(position) => {
                self.dock_position = position;
                self.save_state();
                self.sync_compositor();
            }
            Cmd::SetDockStyle(style) => {
                self.dock_style = style;
                self.save_state();
            }
            Cmd::SetDockSize(size) => {
                self.dock_size = size;
                self.save_state();
                self.sync_compositor();
            }
            Cmd::SetWallpaper(wallpaper) => {
                self.wallpaper = wallpaper;
                self.save_state();
            }
            Cmd::ToggleShortcuts => {
                self.show_shortcuts = !self.show_shortcuts;
                self.save_state();
            }
            Cmd::ToggleWidget => {
                let on = !self.widgets.items().iter().any(|w| w.kind == crate::widgets_system::WidgetKind::Clock);
                self.desktop_cmd(crate::desktop_settings::DesktopCmd::ClockWidget(on));
            }
            Cmd::LockScreen => {
                self.power_menu = false;
                self.lock_no_password = (self.account_probe)() == Some(false);
                self.locked = true;
                self.lock_password.clear();
                self.lock_error = None;
                self.lock_focus = true;
                self.lock_attempts.reset();
            }
            Cmd::TryUnlock => {
                if let Some(seconds) = self.lock_attempts.remaining(std::time::Instant::now()) {
                    self.lock_error = Some(format!("Too many attempts. Try again in {seconds} s."));
                    return;
                }
                match crate::auth::verify_account_password(&self.lock_password) {
                    Ok(()) => {
                        self.locked = false;
                        self.lock_password.clear();
                        self.lock_error = None;
                        self.lock_attempts.reset();
                    }
                    Err(error) => {
                        self.lock_attempts.record_failure(std::time::Instant::now());
                        self.lock_password.clear();
                        self.lock_focus = true;
                        self.lock_error = Some(error);
                    }
                }
            }
            Cmd::CycleDockPosition => {
                self.dock_position = self.dock_position.next();
                self.save_state();
            }
            Cmd::ToggleDockStyle => {
                self.dock_style = match self.dock_style {
                    DockStyle::Floating => DockStyle::Taskbar,
                    DockStyle::Taskbar => DockStyle::Floating,
                };
                self.save_state();
            }
            Cmd::ToggleDockSize => {
                self.dock_size = match self.dock_size {
                    DockSize::Compact => DockSize::Expanded,
                    DockSize::Expanded => DockSize::Compact,
                };
                self.save_state();
            }
            Cmd::CycleWallpaper => {
                self.wallpaper = self.wallpaper.next();
                self.save_state();
            }
            Cmd::Workspace(index) => self.switch_desktop(index),
            Cmd::ToggleTiling => {
                self.tiling = !self.tiling;
                if self.tiling {
                    self.arrange_tiles();
                }
            }
            Cmd::SnapWindow(id, zone) => self.snap_window(id, zone),
            Cmd::ToggleNotifications(open) => {
                self.notif_open = open;
                if open {
                    self.calendar_open = false;
                    self.launcher_open = false;
                    self.control_open = false;
                    self.notices.mark_all_read();
                    self.save_notices();
                }
            }
            Cmd::ToggleCalendar(open) => {
                self.calendar_open = open;
                if open {
                    self.notif_open = false;
                    self.launcher_open = false;
                    self.control_open = false;
                }
            }
            Cmd::DismissNotice(id) => {
                if self.notices.dismiss(id) {
                    self.save_notices();
                }
            }
            Cmd::ClearNotices => {
                self.notices.clear();
                self.save_notices();
            }
            Cmd::NudgeVolume(delta) => {
                let level = (self.volume + delta).clamp(0.0, 1.0);
                // Changing the level unmutes, as on other desktops.
                if self.set_system_volume(level, false) {
                    self.osd = Some((OsdKind::Volume, Instant::now()));
                }
            }
            Cmd::NudgeBrightness(delta) => {
                // Only a real backlight is changed. Without one (a desktop
                // monitor, a VM) the key does nothing rather than moving a
                // number that controls nothing.
                if let Some(current) = self.power.display.brightness_percent() {
                    let level = (current / 100.0 + delta).clamp(0.05, 1.0);
                    let percent = (level * 100.0).round() as u8;
                    if self.power.set_brightness(percent) {
                        if let Some(max) = self.power.display.max_brightness {
                            self.power.display.brightness = Some((max as f32 * level).round() as u32);
                        }
                        self.brightness = level;
                        self.osd = Some((OsdKind::Brightness, Instant::now()));
                    }
                }
            }
            Cmd::Switcher(advance) => {
                let open: Vec<WindowId> = self.windows.iter().filter(|w| w.open && w.workspace == self.workspace).map(|w| w.id).collect();
                if open.is_empty() {
                    self.switcher = None;
                } else {
                    self.switcher = Some(match (self.switcher, advance) {
                        (Some(index), true) => (index + 1) % open.len(),
                        (Some(index), false) => index,
                        (None, _) => 0,
                    });
                }
            }
            Cmd::SwitcherCommit => {
                if let Some(index) = self.switcher.take() {
                    let open: Vec<WindowId> = self.windows.iter().filter(|w| w.open && w.workspace == self.workspace).map(|w| w.id).collect();
                    if let Some(id) = open.get(index).copied() {
                        self.handle(Cmd::Focus(id));
                    }
                }
            }
            Cmd::MonthStep(delta) => {
                self.month_offset = (self.month_offset + delta).clamp(-24, 24);
                self.selected_day = None;
            }
            Cmd::SelectDay(day) => self.selected_day = Some(day),
            Cmd::ToggleMotion => {
                self.reduced_motion = !self.reduced_motion;
                self.a11y.settings.reduced_motion = self.reduced_motion;
                self.save_extras();
            }
            Cmd::ToggleNightLight => {
                let enabled = !self.night_light;
                match self.night_light_controller.set(enabled) {
                    Ok(()) => {
                        self.night_light = enabled;
                        self.prefs.night_light = enabled;
                        self.save_state();
                        let msg = if enabled {
                            "Night light enabled for the display"
                        } else {
                            "Night light disabled; display colours restored"
                        };
                        self.toast = Some((msg.into(), Instant::now()));
                    }
                    Err(why) => {
                        self.toast = Some((format!("Night light unavailable: {why}"), Instant::now()));
                    }
                }
            },
            Cmd::ReloadTokens => match self.theme.reload() {
                Ok(fresh) => {
                    self.theme = fresh;
                    self.ty = Type::new(self.theme.typ());
                    self.toast = Some(("Appearance reloaded".into(), Instant::now()));
                    self.last_theme_error = None;
                }
                Err(error) => {
                    // The parser's message names the host path and the bad line.
                    // Keep it for the log, show the user a short, path-free line.
                    eprintln!("tokens: reload failed: {error}");
                    self.last_theme_error = Some(error);
                    self.toast = Some(("Theme reload failed. The open theme is still in use.".into(), Instant::now()));
                }
            },
            Cmd::OpenLauncher(open) => {
                self.launcher_open = open;
                self.control_open = false;
                self.launcher.focus_search();
            }
            Cmd::OpenControl(open) => {
                self.control_open = open;
                self.launcher_open = false;
            }
            Cmd::TextScale(value) => self.desktop_cmd(crate::desktop_settings::DesktopCmd::TextScale(value)),
            Cmd::PixelsPerPoint(value) => self.desktop_cmd(crate::desktop_settings::DesktopCmd::Scale(Some(value))),
            Cmd::Desktop(cmd) => self.desktop_cmd(cmd),
            Cmd::DisplaysScan => {
                let count = self.displays.scan();
                match self.displays.error.clone() {
                    Some(why) => self.toast = Some((why, Instant::now())),
                    None => {
                        let moved = self.reconcile_window();
                        let text = self.display_report(count, moved);
                        self.toast = Some((text, Instant::now()));
                        self.save_extras();
                    }
                }
            }
            Cmd::DisplaysDetected(found) => self.apply_displays(found, false),
            Cmd::UpdatesTrust => match self.updates.trust_channel() {
                Ok(key) => {
                    self.toast = Some((format!("Channel key {} is trusted.", &key[..8]), Instant::now()));
                    self.save_extras();
                }
                Err(why) => self.toast = Some((why, Instant::now())),
            },
            Cmd::UpdatesFetch => match self.updates.fetch() {
                Ok(staged) => self.toast = Some((format!("{} {} verified and staged ({} bytes).", self.updates.source.display(), staged.version, staged.bytes), Instant::now())),
                Err(why) => self.toast = Some((why, Instant::now())),
            },
            Cmd::UpdatesInstall => {
                let result = self.updates.fetch().and_then(|staged| self.updates.promote(&staged));
                match result {
                    Ok(pending) => {
                        self.toast = Some((format!("{} is ready to install.", pending.version), Instant::now()));
                        self.save_extras();
                    }
                    Err(why) => self.toast = Some((why, Instant::now())),
                }
            }
            Cmd::UpdatesApply(target) => {
                let dir = target
                    .or_else(|| std::env::current_exe().ok().and_then(|exe| exe.parent().map(|parent| parent.to_path_buf())))
                    .unwrap_or_else(|| self.config_dir.clone());
                match self.updates.apply(&dir) {
                    Ok(version) => {
                        self.toast = Some((format!("{version} is in place. Restart when it is convenient."), Instant::now()));
                        self.save_extras();
                    }
                    Err(why) => self.toast = Some((why, Instant::now())),
                }
            }
            Cmd::DisplaysMoveTo(id) => {
                if self.displays.set_home(&id) {
                    let want = self.window_rect.map(|rect| (rect.2, rect.3)).unwrap_or(self.args.size);
                    if let Some(placement) = self.displays.placement(want, self.pixels_per_point) {
                        self.display_move = Some(placement);
                        self.display_moves += 1;
                        let name = self.displays.home_display().map(|display| display.name.clone()).unwrap_or_default();
                        self.toast = Some((format!("Aether moved to {name}."), Instant::now()));
                        self.save_extras();
                    }
                } else {
                    self.toast = Some(("That display is not connected.".into(), Instant::now()));
                }
            }
            Cmd::ResetAppearance => {
                let mode = self.theme.mode;
                self.prefs.accent = None;
                self.prefs.scale = None;
                self.prefs.custom_wallpaper = None;
                self.custom_backdrop = None;
                self.theme = self.theme.with_accent(None);
                self.a11y.set_text_scale(1.0);
                self.save_extras();
                self.save_state();
                self.apply_scale();
                self.text_scale = 1.0;
                self.reduced_motion = false;
                let night_light_error = if self.night_light {
                    match self.night_light_controller.set(false) {
                        Ok(()) => {
                            self.night_light = false;
                            self.prefs.night_light = false;
                            None
                        }
                        Err(why) => Some(why),
                    }
                } else {
                    None
                };
                if let Ok(fresh) = self.theme.reload() {
                    self.theme = fresh.with_mode(mode);
                }
                self.dialog = None;
                self.save_state();
                let message = night_light_error
                    .map(|why| format!("Appearance reset, but night light could not be disabled: {why}"))
                    .unwrap_or_else(|| "Appearance reset to the defaults".into());
                self.toast = Some((message, Instant::now()));
            }
            Cmd::ShowMenu(pos, kind) => {
                let target = if kind == MenuKind::File { self.files.selected_path() } else { None };
                self.menu = Some(MenuState { anchor: pos, kind, target, focus: 0 });
                self.control_open = false;
                self.launcher_open = false;
            }
            Cmd::CloseMenu => self.menu = None,
            Cmd::Welcome => {
                // Closing the first-run wizard writes the shell state, so the
                // wizard stays closed on the next start. On a live medium the
                // state survives only with a persistence volume or an install.
                let first_run = self.welcome_open;
                self.welcome_open = false;
                self.save_state();
                if first_run {
                    self.setup_finish = Some(Instant::now());
                }
            }
            Cmd::InstallAetherOS => {
                // The graphical installer lets the person pick a disk, install
                // next to Windows or replace it. The text installer stays as
                // the fallback when the graphical one is not on this system.
                let launcher = std::path::Path::new("/usr/bin/aether-installer-launcher");
                let started = launcher.exists()
                    && std::process::Command::new(launcher)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                        .is_ok();
                if started {
                    self.toast = Some(("Opening the AetherOS installer".into(), Instant::now()));
                } else {
                    self.handle(Cmd::Open(WindowId::Terminal));
                    self.terminal.active_mut().input = "sudo /usr/bin/aether-installer".into();
                    self.toast = Some(("The graphical installer is not available. The text installer is ready in the Terminal: press Enter to start.".into(), Instant::now()));
                }
            }
            Cmd::Toast(message) => self.toast = Some((message, Instant::now())),
            Cmd::AccountToggleMenu => {
                self.user_menu.toggle();
                self.launcher_open = false;
                self.control_open = false;
                self.menu = None;
            }
            Cmd::AccountSignIn => {
                if let Some(id) = self.signin.selected.clone() {
                    match self.accounts.sign_in(&id, &self.signin.password) {
                        Ok(()) => {
                            self.signin.close();
                            self.signin.attempts.reset();
                            self.user_menu.close();
                            self.apply_account_prefs();
                        }
                        Err(error) => {
                            self.signin.attempts.record_failure(Instant::now());
                            self.signin.password.clear();
                            self.signin.focus = true;
                            self.signin.error = Some(error);
                        }
                    }
                }
            }
            Cmd::AccountCreate => {
                if self.signin.password != self.signin.confirm {
                    self.signin.error = Some("The two passwords do not match.".into());
                } else {
                    let name = self.signin.name.clone();
                    let password = self.signin.password.clone();
                    match self.accounts.create(&name, &password) {
                        Ok(account) => {
                            self.accounts.set_avatar(&account.id, self.signin.avatar);
                            self.signin.close();
                            self.user_menu.close();
                            self.apply_account_prefs();
                            self.toast = Some((format!("{} is ready on this computer", account.name), Instant::now()));
                        }
                        Err(error) => self.signin.error = Some(error),
                    }
                }
            }
            Cmd::AccountSignedIn => self.apply_account_prefs(),
            Cmd::AccountSignOut => {
                self.accounts.sign_out();
                self.user_menu.close();
                self.signin.show(&self.accounts, None);
                self.launcher_open = false;
                self.control_open = false;
                self.palette.open = false;
            }
            Cmd::AccountNew => {
                self.user_menu.close();
                self.signin.create_mode();
            }
            Cmd::AccountPasswordChange => {
                if let (Some(form), Some(id)) = (self.user_menu.change.clone(), self.accounts.active.clone()) {
                    if form.new != form.confirm {
                        if let Some(current) = self.user_menu.change.as_mut() {
                            current.error = Some("The two new passwords do not match.".into());
                        }
                    } else {
                        match self.accounts.change_password(&id, &form.current, &form.new) {
                            Ok(()) => {
                                self.user_menu.change = None;
                                self.toast = Some(("Password changed".into(), Instant::now()));
                            }
                            Err(error) => {
                                if let Some(current) = self.user_menu.change.as_mut() {
                                    current.error = Some(error);
                                }
                            }
                        }
                    }
                }
            }
            Cmd::AccountAvatar => {
                if let Some(account) = self.accounts.current().cloned() {
                    self.accounts.set_avatar(&account.id, account.avatar.wrapping_add(1));
                }
            }
            Cmd::AccountPref(key, value) => {
                if let Some(id) = self.accounts.current().map(|account| account.id.clone()) {
                    self.accounts.set_pref(&id, &key, &value);
                }
                self.apply_account_prefs();
            }
            Cmd::IntegrationAction(action) => {
                let message = match self.integration.run_action(action) {
                    Ok(done) => done,
                    Err(why) => why,
                };
                self.toast = Some((message, Instant::now()));
            }
            Cmd::RefreshIntegration => {
                self.integration = crate::integration::Integration::real();
                self.toast = Some(("Service map refreshed".into(), Instant::now()));
            }
            Cmd::FocusSchedule(enabled) => {
                let schedule = self.focus_profiles.schedule().clone();
                match self.focus_profiles.set_schedule(enabled, &schedule.start, &schedule.end, &schedule.profile) {
                    Ok(()) => {
                        let written = self.focus_profiles.write_timer(&self.config_dir.join("systemd/user"));
                        let message = match written {
                            Ok(files) if files.is_empty() => "Focus schedule is off; the user timer was removed".to_string(),
                            Ok(files) => format!("Focus schedule is on; {} user timer file(s) written", files.len()),
                            Err(why) => format!("Focus schedule saved, but the timer was not written: {why}"),
                        };
                        self.toast = Some((message, Instant::now()));
                        self.save_extras();
                    }
                    Err(why) => self.toast = Some((why, Instant::now())),
                }
            }
            Cmd::Quit => {
                // std::process::exit skips Rust destructors, so stop the
                // session-owned gamma helper explicitly before logging out.
                let _ = self.night_light_controller.set(false);
                std::process::exit(0);
            }
            Cmd::OpenPath(path) => {
                self.files.open_path(path);
                self.handle(Cmd::Open(WindowId::Files));
            }
            Cmd::CopyPath(path) => {
                let value = path.to_string_lossy().to_string();
                match crate::clipboard::Clipboard::write_platform(&value) {
                    Ok(()) => self.toast = Some((format!("Copied {}", value), Instant::now())),
                    Err(why) => self.toast = Some((format!("Could not copy path: {why}"), Instant::now())),
                }
            }
            Cmd::FilesTrash(path) => {
                let parent = path.parent().unwrap_or_else(|| std::path::Path::new("/")).to_path_buf();
                self.files2.tab_mut().path = parent;
                self.files2.select_only(&path);
                match self.files2.delete_selected() {
                    Ok(count) => {
                        self.files.load_now();
                        self.files.begin_load();
                        self.trash_view.refresh(&self.files2.trash_dir);
                        self.toast = Some((format!("Moved {count} item(s) to Trash"), Instant::now()));
                    }
                    Err(why) => self.toast = Some((format!("Could not move to Trash: {why}"), Instant::now())),
                }
            }
            Cmd::Undo => {
                let message = self.files2.undo().unwrap_or_else(|| "Nothing to undo".into());
                self.files.load_now();
                self.files.begin_load();
                self.trash_view.refresh(&self.files2.trash_dir);
                self.toast = Some((message, Instant::now()));
            }
            Cmd::Redo => {
                let message = self.files2.redo().unwrap_or_else(|| "Nothing to redo".into());
                self.files.load_now();
                self.files.begin_load();
                self.trash_view.refresh(&self.files2.trash_dir);
                self.toast = Some((message, Instant::now()));
            }
            Cmd::AskReset => {
                self.dialog = Some(Dialog {
                    title: "Reset appearance?".into(),
                    body: "Theme, text size, motion, scale and night light return to the defaults.".into(),
                    confirm: "Reset".into(),
                    action: "reset",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::AskReload => {
                self.dialog = Some(Dialog {
                    title: "Reload appearance?".into(),
                    body: "The desktop re-reads its appearance settings and redraws every open window.".into(),
                    confirm: "Reload".into(),
                    action: "reload",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::Palette(open) => {
                if open {
                    self.open_palette();
                } else {
                    self.palette.hide();
                }
            }
            Cmd::PaletteRun => self.activate_palette(),
            Cmd::PaletteKind(forward) => self.palette.cycle_filter(forward),
            Cmd::ShortcutsOpen(open) => {
                self.shortcuts_open = open;
                self.shortcut_view.capturing = None;
            }
            Cmd::ShortcutBind(action, keys) => {
                let label = self.shortcuts.get(&action).map(|binding| binding.label).unwrap_or("The shortcut");
                match self.shortcuts.set(&action, &keys) {
                    Ok(()) => {
                        self.save_shortcuts();
                        let chord = self.shortcuts.chord(&action).unwrap_or(keys);
                        self.shortcut_view.message = Some(format!("{label} is now {chord}."));
                    }
                    Err(error) => self.shortcut_view.message = Some(error.message().into()),
                }
            }
            Cmd::ShortcutReset(action) => {
                if self.shortcuts.reset_action(&action) {
                    self.save_shortcuts();
                }
            }
            Cmd::ShortcutResetAll => {
                self.shortcuts.reset_all();
                self.save_shortcuts();
                self.shortcut_view.message = Some("Every shortcut is back to its default.".into());
            }
            Cmd::IntelExec(id, pairs) => match self.run_action(&id, pairs) {
                Ok(message) => {
                    self.toast = Some((message, Instant::now()));
                }
                Err(why) => {
                    self.toast = Some((why, Instant::now()));
                }
            },
            Cmd::AutomationRun(id) => {
                let context = self.automation_context();
                let mut automations = std::mem::replace(&mut self.automations, crate::automations::Automations::new());
                let result = automations.run(id, &context, &mut |action, args| self.exec_action(action, args));
                self.automations = automations;
                match result {
                    Ok(report) => {
                        self.console.info("automation", &report.summary());
                        self.toast = Some((report.summary(), Instant::now()));
                        self.save_extras();
                    }
                    Err(why) => {
                        self.console.warn("automation", &why);
                        self.toast = Some((why, Instant::now()));
                    }
                }
            }
            Cmd::ClipboardCopyText(text) => match crate::clipboard::Clipboard::write_platform(&text) {
                Ok(()) => {
                    self.clipboard.admit(&text, "hub");
                    self.toast = Some(("Copied to the clipboard.".into(), Instant::now()));
                }
                Err(why) => {
                    self.toast = Some((why, Instant::now()));
                }
            },
            Cmd::LibraryLaunch(id) => match self.library.launch(&id) {
                Ok(target) => {
                    if let Some(window) = WindowId::from_key(&target) {
                        self.handle(Cmd::Open(window));
                    }
                    self.save_extras();
                    self.toast = Some((format!("{id} started."), Instant::now()));
                }
                Err(why) => {
                    self.toast = Some((why, Instant::now()));
                }
            },
            Cmd::ApplyProfile(effects) => {
                self.apply_profile_effects(&effects);
                self.toast = Some((format!("{} is active.", effects.name), Instant::now()));
            }
            Cmd::TerminalSubmit => {
                let outcome = self.terminal.submit();
                self.handle_terminal_outcome(outcome);
                // The next command should be typeable without another click.
                self.terminal.focus_requested = true;
            }
            Cmd::TerminalKill => {
                self.terminal.stop();
            }
            Cmd::TerminalClear => {
                self.terminal.active_mut().lines.clear();
            }
            Cmd::TerminalNewTab => {
                self.terminal.new_tab();
                self.terminal.focus_requested = true;
            }
            Cmd::TerminalCloseTab(index) => {
                self.terminal.close_tab(index);
            }
            Cmd::TerminalTab(index) => {
                if index < self.terminal.tabs.len() {
                    self.terminal.active = index;
                    self.terminal.focus_requested = true;
                }
            }
            Cmd::TerminalConfirm(run) => {
                if run {
                    if let Some(command) = self.terminal.confirm.clone() {
                        if let Err(error) = self.terminal.run(&command) {
                            self.terminal.active_mut().push(crate::terminal::Line { stream: crate::terminal::Stream::Err, text: error });
                        }
                    }
                    self.terminal.confirm = None;
                } else {
                    self.terminal.cancel_confirm();
                }
            }
            Cmd::TerminalFont(delta) => {
                let size = self.terminal.appearance.font_size + delta;
                if self.terminal.appearance.set_font_size(size) {
                    self.save_terminal_config();
                }
            }
            Cmd::TerminalCursor => {
                let all = crate::terminal::CursorStyle::ALL;
                let index = all.iter().position(|style| *style == self.terminal.appearance.cursor).unwrap_or(0);
                self.terminal.appearance.cursor = all[(index + 1) % all.len()];
                self.save_terminal_config();
            }
            Cmd::TerminalColors => {
                let all = crate::terminal::ColorTheme::ALL;
                let index = all.iter().position(|theme| *theme == self.terminal.appearance.colors).unwrap_or(0);
                self.terminal.appearance.colors = all[(index + 1) % all.len()];
                self.save_terminal_config();
            }
            Cmd::TerminalOpacity(delta) => {
                let value = self.terminal.appearance.opacity + delta;
                if self.terminal.appearance.set_opacity(value) {
                    self.save_terminal_config();
                }
            }
            Cmd::TimelineRecord(on) => {
                self.timeline.set_recording(on);
                if let Err(error) = self.timeline.save(&self.config_path("activity.json")) {
                    eprintln!("activity: {error}");
                }
            }
            Cmd::TimelineClear => {
                self.timeline.clear();
                if let Err(error) = self.timeline.save(&self.config_path("activity.json")) {
                    eprintln!("activity: {error}");
                }
                self.toast = Some(("Activity history cleared on this device".into(), Instant::now()));
            }
            Cmd::TimelineOpen(target) => {
                if target.contains(':') {
                    self.run_palette_id(&target);
                } else if let Some(window) = WindowId::from_key(&target) {
                    self.handle(Cmd::Open(window));
                } else if PathBuf::from(&target).exists() {
                    let path = PathBuf::from(&target);
                    self.files.open_path(path.clone());
                    self.handle(Cmd::Open(WindowId::Files));
                } else {
                    self.toast = Some((format!("{target} is no longer available"), Instant::now()));
                }
            }
            Cmd::WorkspaceCreate(name) => {
                match self.desktops.create(&name) {
                    Ok(index) => {
                        let created = self.desktops.desktops[index].name.clone();
                        self.save_desktops();
                        self.switch_desktop(index);
                        self.toast = Some((format!("{created} created"), Instant::now()));
                    }
                    Err(error) => self.toast = Some((error, Instant::now())),
                }
            }
            Cmd::WorkspaceRename(index, name) => match self.desktops.rename(index, &name) {
                Ok(()) => {
                    self.save_desktops();
                    self.toast = Some(("Desktop renamed".into(), Instant::now()));
                }
                Err(error) => self.toast = Some((error, Instant::now())),
            },
            Cmd::WorkspaceDelete(index) => {
                match self.desktops.delete(index) {
                    Ok(target) => {
                        for window in self.windows.iter_mut() {
                            if window.workspace == index {
                                window.workspace = target;
                            } else if window.workspace > index {
                                window.workspace -= 1;
                            }
                        }
                        self.workspace = self.desktops.current;
                        self.capture_desktop_frames();
                        self.save_desktops();
                        self.save_session();
                        let note = self.desktops.notice.clone().unwrap_or_else(|| "Desktop removed".into());
                        self.toast = Some((note, Instant::now()));
                    }
                    Err(error) => self.toast = Some((error, Instant::now())),
                }
            }
            Cmd::WorkspaceNext => self.next_desktop(),
            Cmd::WorkspacePrev => self.previous_desktop(),
            Cmd::WindowLayout(index) => self.apply_layout(index),
            Cmd::WindowMinimize(id) => {
                if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
                    window.minimized = !window.minimized;
                    if window.minimized {
                        self.window_mgr.minimize(id.key());
                    } else {
                        self.window_mgr.restore(id.key());
                        self.bring_to_front(id);
                    }
                }
                self.active = self.windows.iter().filter(|w| w.open && !w.minimized && w.workspace == self.workspace).max_by_key(|w| w.z).map(|w| w.id);
            }
            Cmd::WindowSnapZone(id, zone) => self.snap_window(id, zone),
            Cmd::NotificationMarkAllRead => {
                self.notices.mark_all_read();
                self.save_notices();
            }
            Cmd::GroupsOpen(open) => self.groups_open = open,
            Cmd::GroupCreate(name) => {
                match self.groups.create(&name) {
                    Ok(index) => {
                        self.save_groups();
                        self.groups_view.editing = Some(index);
                        self.groups_view.edit_text = self.groups.collections[index].name.clone();
                    }
                    Err(error) => self.groups_view.message = Some(error),
                }
            }
            Cmd::GroupRename(index, name) => match self.groups.rename(index, &name) {
                Ok(()) => {
                    self.save_groups();
                    self.groups_view.message = Some("Collection renamed.".into());
                }
                Err(error) => self.groups_view.message = Some(error),
            },
            Cmd::GroupDelete(index) => {
                if self.groups.delete(index) {
                    self.save_groups();
                    self.groups_view.editing = None;
                }
            }
            Cmd::GroupPin(index) => {
                if self.groups.toggle_pin(index) {
                    self.save_groups();
                }
            }
            Cmd::GroupAdd(index, key) => match self.groups.add(index, &key) {
                Ok(()) => {
                    self.save_groups();
                    self.groups_view.message = Some(format!("{key} added to {}", self.groups.collections[index].name));
                }
                Err(error) => self.groups_view.message = Some(error),
            },
            Cmd::GroupRemove(index, key) => {
                if self.groups.remove(index, &key) {
                    self.save_groups();
                }
            }
            Cmd::GroupDesktop(index) => {
                let current = self.groups.collections.get(index).and_then(|collection| collection.desktop);
                let next = match current {
                    None => Some(self.workspace),
                    Some(value) if value + 1 < self.desktops.len() => Some(value + 1),
                    Some(_) => None,
                };
                self.groups.set_desktop(index, next);
                self.save_groups();
            }
            Cmd::GroupApply(index) => {
                let Some(collection) = self.groups.collections.get(index).cloned() else { return };
                if let Some(desktop) = collection.desktop {
                    self.switch_desktop(desktop.min(self.desktops.len().saturating_sub(1)));
                }
                let mut opened = 0usize;
                let mut missing = Vec::new();
                for key in &collection.members {
                    if let Some(id) = WindowId::from_key(key) {
                        self.handle(Cmd::Open(id));
                        opened += 1;
                    } else {
                        missing.push(key.clone());
                    }
                }
                self.groups_view.message = Some(if missing.is_empty() {
                    format!("{} opened ({opened} windows)", collection.name)
                } else {
                    format!("{opened} opened; {} no longer available", missing.join(", "))
                });
            }
            Cmd::GroupSmart => {
                let open: Vec<String> = self.windows.iter().filter(|w| w.open && w.workspace == self.workspace).map(|w| w.id.key().to_string()).collect();
                let refs: Vec<&str> = open.iter().map(String::as_str).collect();
                match self.groups.organize(&refs) {
                    Some((_, name)) => {
                        self.save_groups();
                        self.groups_view.message = Some(format!("{name} created from the open windows"));
                    }
                    None => self.groups_view.message = Some("Open two related windows, or add them to a collection yourself.".into()),
                }
            }
            Cmd::TrashForever(name) => {
                let bin = crate::trash::Trash::new(self.files2.trash_dir.clone());
                let shown = bin.list().into_iter().find(|entry| entry.name == name).map(|entry| entry.display_name()).unwrap_or_else(|| name.clone());
                self.dialog = Some(Dialog {
                    title: "Delete this permanently?".into(),
                    body: format!("{shown} is deleted for good and cannot be recovered."),
                    confirm: "Delete forever".into(),
                    action: "trash-forever",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(name),
                });
            }
            Cmd::TrashEmpty => {
                let count = crate::trash::Trash::new(self.files2.trash_dir.clone()).list().len();
                if count == 0 {
                    self.toast = Some(("The trash is already empty".into(), Instant::now()));
                } else {
                    self.dialog = Some(Dialog {
                        title: "Empty the trash?".into(),
                        body: format!("{count} item{} will be deleted permanently and cannot be recovered.", if count == 1 { "" } else { "s" }),
                        confirm: "Empty trash".into(),
                        action: "empty-trash",
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: None,
                    });
                }
            }
            Cmd::QuitDialog => {
                self.control_open = false;
                self.power_menu = true;
            }
            Cmd::UnlockWithoutPassword => {
                if self.lock_no_password {
                    self.locked = false;
                    self.lock_error = None;
                }
            }
            Cmd::Power(action) => {
                self.power_menu = false;
                match action {
                    "lock" => self.handle(Cmd::LockScreen),
                    // The session manager starts a fresh session when the shell
                    // exits cleanly.
                    "signout" => self.handle(Cmd::Quit),
                    "restart" | "shutdown" => {
                        let verb = if action == "restart" { "reboot" } else { "poweroff" };
                        let result = if cfg!(target_os = "linux") {
                            std::process::Command::new("systemctl").arg(verb).status().map_err(|e| e.to_string()).and_then(|s| if s.success() { Ok(()) } else { Err(format!("systemctl {verb} failed")) })
                        } else {
                            Err("Restart and shut down work on AetherOS only".to_string())
                        };
                        if let Err(why) = result {
                            self.toast = Some((why, Instant::now()));
                        }
                    }
                    _ => {}
                }
            }
            Cmd::ProcKill(pid) => {
                let name = self.monitor.proc_name(pid);
                self.dialog = Some(Dialog {
                    title: "End this task?".into(),
                    body: format!("{name} (PID {pid}) receives a termination request. Unsaved work in that process is lost."),
                    confirm: "End task".into(),
                    action: "kill",
                    anchor: Some(self.pointer),
                    target: Some(pid),
                    target_id: None,
                });
            }
            Cmd::Confirm => {
                let action = self.dialog.as_ref().map(|d| d.action);
                let target = self.dialog.as_ref().and_then(|d| d.target);
                let target_id = self.dialog.as_ref().and_then(|d| d.target_id.clone());
                self.dialog = None;
                match action {
                    Some("reset") => self.handle(Cmd::ResetAppearance),
                    Some("reload") => self.handle(Cmd::ReloadTokens),
                    Some("quit") => self.handle(Cmd::Quit),
                    Some("empty-trash") => {
                        let text = match crate::trash::Trash::new(self.files2.trash_dir.clone()).empty() {
                            Ok(0) => "The trash was already empty".to_string(),
                            Ok(count) => format!("Deleted {count} item{} permanently", if count == 1 { "" } else { "s" }),
                            Err(why) => why,
                        };
                        let root = self.files2.trash_dir.clone();
                        self.trash_view.refresh(&root);
                        self.toast = Some((text, Instant::now()));
                    }
                    Some("trash-forever") => {
                        if let Some(name) = target_id {
                            let text = match crate::trash::Trash::new(self.files2.trash_dir.clone()).delete_forever(&name) {
                                Ok(()) => "Deleted permanently".to_string(),
                                Err(why) => why,
                            };
                            let root = self.files2.trash_dir.clone();
                            self.trash_view.refresh(&root);
                            self.toast = Some((text, Instant::now()));
                        }
                    }
                    Some("kill") => {
                        if let Some(pid) = target {
                            let name = self.monitor.proc_name(pid);
                            if self.monitor.kill(pid) {
                                self.toast = Some((format!("Ended {name}"), Instant::now()));
                            } else {
                                self.toast = Some((format!("Could not end {name}"), Instant::now()));
                            }
                        }
                    }
                    Some("store-install") => {
                        if let Some(id) = target_id {
                            if self.store.install(&id) {
                                self.toast = Some((format!("Installing {id}"), Instant::now()));
                            } else {
                                self.toast = Some((format!("Install failed for {id}"), Instant::now()));
                            }
                        }
                    }
                    Some("store-remove") => {
                        if let Some(id) = target_id {
                            if self.store.remove(&id) {
                                self.toast = Some((format!("Removing {id}"), Instant::now()));
                            } else {
                                self.toast = Some((format!("Remove failed for {id}"), Instant::now()));
                            }
                        }
                    }
                    Some("store-update") => {
                        if let Some(id) = target_id {
                            if self.store.update(&id) {
                                self.toast = Some((format!("Updating {id}"), Instant::now()));
                            } else {
                                self.toast = Some((format!("Update failed for {id}"), Instant::now()));
                            }
                        }
                    }
                    Some("store-update-all") => {
                        if self.store.update_all() {
                            self.toast = Some(("Updating all installed packages".into(), Instant::now()));
                        } else {
                            self.toast = Some(("Update failed".into(), Instant::now()));
                        }
                    }
                    Some("store-remote-add") => {
                        if self.store.add_flathub() {
                            self.toast = Some(("Flathub remote added".into(), Instant::now()));
                        } else {
                            self.toast = Some(("Could not add the Flathub remote".into(), Instant::now()));
                        }
                    }
                    Some("store-remote-remove") => {
                        if let Some(id) = target_id {
                            if self.store.remove_remote(&id) {
                                self.toast = Some((format!("Removed remote {id}"), Instant::now()));
                            } else {
                                self.toast = Some((format!("Could not remove remote {id}"), Instant::now()));
                            }
                        }
                    }
                    Some("recovery-restore") => {
                        if let Some(id) = target_id {
                            if !self.recovery.restore_snapshot(&id, true) {
                                self.toast = Some(("This snapshot cannot be restored on this system".into(), Instant::now()));
                            }
                        }
                    }
                    Some("hardware-firmware") => {
                        self.hardware.firmware_update(true);
                    }
                    Some("recovery-delete") => {
                        if let Some(id) = target_id {
                            self.recovery.delete_snapshot(&id, true);
                        }
                    }
                    Some("recovery-retention") => {
                        self.recovery.apply_retention(true);
                    }
                    Some("recovery-backup") => {
                        if let Some(id) = target_id {
                            self.recovery.backup(&id);
                        }
                    }
                    Some("recovery-restore-files") => {
                        if let Some(id) = target_id {
                            self.recovery.restore_backup(&id, true);
                        }
                    }
                    Some("recovery-prepare") => {
                        if let Some(id) = target_id {
                            self.recovery.prepare_target(&id, true);
                        }
                    }
                    Some("recovery-update") => {
                        if let Some(id) = target_id {
                            self.recovery.install_updates(&[id]);
                        }
                    }
                    Some("recovery-update-all") => {
                        let ids: Vec<String> = self.recovery.updates.iter().map(|u| u.id.clone()).collect();
                        self.recovery.install_updates(&ids);
                    }
                    Some("recovery-rollback") => {
                        if !self.recovery.rollback(true) {
                            self.toast = Some(("No recovery point is available to roll back to".into(), Instant::now()));
                        }
                    }
                    Some("recovery-reboot") => {
                        if !self.recovery.enter_recovery(true) {
                            self.toast = Some(("The recovery entry is not installed on this system".into(), Instant::now()));
                        }
                    }
                    Some("recovery-bootloader") => {
                        self.recovery.rebuild_bootloader(true);
                    }
                    Some("hardware-install") => {
                        if let Some(id) = target_id {
                            if !self.hardware.install_driver(&id, true) {
                                self.toast = Some((self.hardware.notice.clone().unwrap_or_else(|| "That driver cannot be installed here".into()), Instant::now()));
                            }
                        }
                    }
                    Some("power-max") => {
                        if !self.power.set_profile(crate::power::Profile::Max, true) {
                            self.toast = Some((self.power.notice.clone().unwrap_or_else(|| "That profile cannot be applied here".into()), Instant::now()));
                        }
                    }
                    Some("power-suspend") => {
                        if !self.power.suspend(true) {
                            self.toast = Some((self.power.notice.clone().unwrap_or_else(|| "Suspend is not available here".into()), Instant::now()));
                        }
                    }
                    Some("power-background") => {
                        if let Some(id) = target_id {
                            if let Ok(percent) = id.parse::<u8>() {
                                if !self.power.set_background_limit(percent, true) {
                                    self.toast = Some((self.power.notice.clone().unwrap_or_else(|| "That limit cannot be applied here".into()), Instant::now()));
                                }
                            }
                        }
                    }
                    Some("power-plan") => {
                        if !self.power.execute_plan(true) {
                            self.toast = Some((self.power.notice.clone().unwrap_or_else(|| "That plan cannot be applied here".into()), Instant::now()));
                        }
                    }
                    Some("connect-pair") => {
                        let code = target_id.unwrap_or_default();
                        if !self.connect.confirm_pair(&code, true) {
                            self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "The pairing code did not match".into()), Instant::now()));
                        }
                    }
                    Some("connect-qr") => {
                        let code = target_id.unwrap_or_default();
                        if !self.connect.pair_from_qr(&code, true) {
                            self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That pairing code cannot be used".into()), Instant::now()));
                        } else {
                            self.connect.section = crate::connect::Section::Devices;
                        }
                    }
                    Some("connect-revoke") => {
                        if let Some(id) = target_id {
                            if !self.connect.revoke(&id, true) {
                                self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That device could not be revoked".into()), Instant::now()));
                            }
                        }
                    }
                    Some("connect-send") => {
                        if let Some(spec) = target_id {
                            if let Some((device, path)) = spec.split_once('|') {
                                if !self.connect.send(device, &[path.to_string()], true) {
                                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That file cannot be sent".into()), Instant::now()));
                                } else {
                                    self.connect.section = crate::connect::Section::Transfers;
                                }
                            }
                        }
                    }
                    Some("connect-plan") => {
                        if !self.connect.execute_plan(true) {
                            self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That plan cannot be started".into()), Instant::now()));
                        } else {
                            self.connect.section = crate::connect::Section::Transfers;
                        }
                    }
                    Some("spaces-delete") => {
                        if let Some(id) = target_id {
                            if !self.spaces.delete_space(&id) {
                                self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| "That Space cannot be removed".into()), Instant::now()));
                            }
                        }
                    }
                    Some("spaces-plan") => {
                        if !self.spaces.execute_plan(true) {
                            self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| "That plan cannot be prepared".into()), Instant::now()));
                        } else if let Some(switch) = self.spaces.take_switch() {
                            self.apply_space(switch);
                        }
                    }
                    _ => {}
                }
            }
            Cmd::CancelDialog => self.dialog = None,
            Cmd::WindowDrag(id, delta) => {
                if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                    if !w.maximized {
                        w.rect = w.rect.translate(delta);
                    }
                }
            }
            Cmd::WindowMaximize(id) => {
                let panel = self.panel_height();
                let top = self.top_inset();
                let size = self.args.size;
                if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                    if w.maximized {
                        if let Some(rect) = w.restore.take() {
                            w.rect = rect;
                        }
                        w.maximized = false;
                    } else {
                        w.restore = Some(w.rect);
                        w.rect = Rect::from_min_size(
                            Pos2::new(8.0, top + 8.0),
                            Vec2::new(size.0 - 16.0, size.1 - panel - 24.0),
                        );
                        w.maximized = true;
                    }
                }
            }
            Cmd::AssistantSend => self.assistant.send(),
            Cmd::AssistantAllow => self.assistant.allow(),
            Cmd::AssistantDecline => self.assistant.decline(),
            Cmd::AssistantStop => self.assistant.stop(),
            Cmd::SkillNotify(title, body) => {
                self.push_notice(crate::notifications::Category::Ai, &title, &body);
            }
            Cmd::SettingsSection(index) => self.settings.section = index,
            Cmd::LauncherLaunch(index) => {
                let flat: Vec<crate::screens::launcher::Entry> = self.launcher.sections(&self.apps, &self.app_usage).into_iter().flat_map(|(_, e)| e).collect();
                match flat.get(index) {
                    Some(crate::screens::launcher::Entry::Shell(id)) => self.desktop_cmd(crate::desktop_settings::DesktopCmd::OpenShellApp(*id)),
                    Some(crate::screens::launcher::Entry::App(i)) => {
                        if let Some(id) = self.apps.get(*i).map(|a| a.id.clone()) {
                            self.desktop_cmd(crate::desktop_settings::DesktopCmd::LaunchApp(id));
                        }
                    }
                    Some(crate::screens::launcher::Entry::Setting(i)) => {
                        let i = *i;
                        self.desktop_cmd(crate::desktop_settings::DesktopCmd::OpenShellApp(WindowId::Settings));
                        self.settings.section = i;
                    }
                    None => {}
                }
            }
            Cmd::StoreInstall(id) => {
                self.dialog = Some(Dialog {
                    title: format!("Install {id}?"),
                    body: "The package manager will resolve the package and install it. Confirm to run the install.".into(),
                    confirm: "Install".into(),
                    action: "store-install",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::StoreRemove(id) => {
                self.dialog = Some(Dialog {
                    title: format!("Remove {id}?"),
                    body: "This removes the installed package. Its files and history stay in the store for a while.".into(),
                    confirm: "Remove".into(),
                    action: "store-remove",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::StoreUpdate(id) => {
                self.dialog = Some(Dialog {
                    title: format!("Update {id}?"),
                    body: "The package manager will install the newer version. Confirm to run the update.".into(),
                    confirm: "Update".into(),
                    action: "store-update",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::StoreUpdateAll => {
                self.dialog = Some(Dialog {
                    title: "Update all installed packages?".into(),
                    body: "Every installed package with an available update will be updated.".into(),
                    confirm: "Update all".into(),
                    action: "store-update-all",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::StoreRemoteAdd => {
                self.dialog = Some(Dialog {
                    title: "Add the Flathub remote?".into(),
                    body: "Flathub is the default remote for Flatpak packages.".into(),
                    confirm: "Add remote".into(),
                    action: "store-remote-add",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::StoreRemoteRemove(id) => {
                self.dialog = Some(Dialog {
                    title: format!("Remove remote {id}?"),
                    body: "Packages from this remote will no longer be listed.".into(),
                    confirm: "Remove remote".into(),
                    action: "store-remote-remove",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::StoreOpen(id) => {
                self.store.open(&id);
                self.handle(Cmd::Open(WindowId::Store));
            }
            Cmd::RecoverySnapshotCreate => {
                if self.recovery.create_snapshot("Manual snapshot") {
                    self.toast = Some(("Creating a system snapshot".into(), Instant::now()));
                }
            }
            Cmd::RecoverySnapshotRestore(id) => {
                self.dialog = Some(Dialog {
                    title: "Restore this snapshot?".into(),
                    body: "System files return to the state in this snapshot. Personal files created after it are kept, and a restart finishes the restore.".into(),
                    confirm: "Restore snapshot".into(),
                    action: "recovery-restore",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::RecoverySnapshotDelete(id) => {
                self.dialog = Some(Dialog {
                    title: "Delete this snapshot?".into(),
                    body: "The snapshot and everything only it holds are removed. This cannot be undone.".into(),
                    confirm: "Delete snapshot".into(),
                    action: "recovery-delete",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::RecoveryRetention => {
                let count = self.recovery.retention_candidates().len();
                self.dialog = Some(Dialog {
                    title: "Apply the retention rule?".into(),
                    body: format!("{count} older automatic snapshots beyond the keep count are removed. The newest snapshots and every pre-update point are kept. This cannot be undone."),
                    confirm: "Remove older snapshots".into(),
                    action: "recovery-retention",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::RecoveryBackup(id) => {
                self.dialog = Some(Dialog {
                    title: "Back up now?".into(),
                    body: "Only the selected folders are copied, encrypted, to this location. Temporary and cache files are skipped; your personal documents are not.".into(),
                    confirm: "Start backup".into(),
                    action: "recovery-backup",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::RecoveryVerify(id) => {
                self.recovery.verify(&id);
            }
            Cmd::RecoveryRestoreFiles(id) => {
                self.dialog = Some(Dialog {
                    title: "Restore files from this backup?".into(),
                    body: "The selected files are written back to their original folders. Existing files with the same name are replaced, and nothing else on the system changes.".into(),
                    confirm: "Restore files".into(),
                    action: "recovery-restore-files",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::RecoveryPrepare(id) => {
                self.dialog = Some(Dialog {
                    title: "Prepare this backup location?".into(),
                    body: "An encrypted repository is created in the chosen folder. Nothing already in the folder is deleted.".into(),
                    confirm: "Prepare location".into(),
                    action: "recovery-prepare",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::RecoveryTargetAdd => {
                let path = self.recovery.draft_path.clone();
                let kind = self.recovery.draft_kind;
                if self.recovery.add_target("", &path, kind) {
                    self.recovery.draft_path.clear();
                }
            }
            Cmd::RecoveryRefresh => self.recovery.refresh(),
            Cmd::RecoveryUpdate(id) => {
                self.dialog = Some(Dialog {
                    title: "Install this update?".into(),
                    body: "A recovery point is created first when the system supports it, then the verified package is installed. You are not restarted without saying so.".into(),
                    confirm: "Install update".into(),
                    action: "recovery-update",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::RecoveryUpdateAll => {
                self.dialog = Some(Dialog {
                    title: "Install all available updates?".into(),
                    body: "A recovery point is created first when the system supports it, then every verified update is installed. A restart is offered afterwards, never forced.".into(),
                    confirm: "Install all".into(),
                    action: "recovery-update-all",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::RecoveryRollback => {
                self.dialog = Some(Dialog {
                    title: "Roll back the last change?".into(),
                    body: "The system returns to the recovery point made before the last update. Files in your home folder are not touched.".into(),
                    confirm: "Roll back".into(),
                    action: "recovery-rollback",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::RecoveryEnterEnvironment => {
                self.dialog = Some(Dialog {
                    title: "Restart into the recovery environment?".into(),
                    body: "The machine restarts now and starts the separate recovery environment. Save your work first; this desktop closes.".into(),
                    confirm: "Restart now".into(),
                    action: "recovery-reboot",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::RecoveryCheckFilesystem => {
                self.recovery.check_filesystem();
            }
            Cmd::RecoveryRebuildBootloader => {
                self.dialog = Some(Dialog {
                    title: "Rebuild the boot entries?".into(),
                    body: "The bootloader configuration is regenerated from the installed kernels. Existing entries are replaced, not deleted one by one.".into(),
                    confirm: "Rebuild entries".into(),
                    action: "recovery-bootloader",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::RecoveryLoadLog => {
                self.recovery.load_recovery_log();
            }
            Cmd::RecoveryCancel => self.recovery.cancel_job(),
            Cmd::HardwareRefresh => self.hardware.refresh(),
            Cmd::HardwareDiagnose(id) => {
                self.hardware.diagnose(&id);
            }
            Cmd::HardwareDiagnoseAll => {
                self.hardware.diagnose_all();
            }
            Cmd::HardwareInstall(id) => {
                let package = self.hardware.device(&id).and_then(|device| device.package).unwrap_or("the driver package");
                self.dialog = Some(Dialog {
                    title: "Install this driver?".into(),
                    body: format!("{package} is installed from the distribution's signed repositories, and nothing outside them is used. A driver that already works is never replaced. The new driver loads after a restart."),
                    confirm: "Install driver".into(),
                    action: "hardware-install",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::HardwareFirmwareCheck => {
                self.hardware.notice = None;
                if !self.hardware.firmware_check() {
                    if let Some(note) = self.hardware.notice.clone() {
                        self.toast = Some((note, Instant::now()));
                    }
                }
            }
            Cmd::HardwareFirmwareUpdate => {
                if self.hardware.firmware.tool.is_none() {
                    self.toast = Some(("fwupd is not installed; firmware updates are unavailable here.".into(), Instant::now()));
                } else {
                    self.dialog = Some(Dialog {
                        title: "Write firmware to this machine?".into(),
                        body: "fwupd writes only offers signed through LVFS. A firmware change can stop this machine from starting, so keep the power connected and do not interrupt it. This cannot be undone from Aether.".into(),
                        confirm: "Write firmware".into(),
                        action: "hardware-firmware".into(),
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: None,
                    });
                }
            }
            Cmd::HardwareExport => {
                let path = self.config_path("hardware-report.txt");
                match self.hardware.export_report(&path) {
                    Ok(lines) => self.toast = Some((format!("Hardware report: {lines} lines at {}", path.display()), Instant::now())),
                    Err(why) => self.toast = Some((why, Instant::now())),
                }
            }
            Cmd::HardwareCancel => self.hardware.cancel_job(),
            Cmd::PowerRefresh => self.power.refresh(),
            Cmd::PowerProfile(profile) => {
                if profile.needs_confirmation() {
                    self.dialog = Some(Dialog {
                        title: "Apply Maximum Performance?".into(),
                        body: "This removes the power cap the firmware allows: the machine runs at its highest sustained clocks, the fans are loudest and the battery drains fastest. It is refused if the firmware or thermal limits demand it.".into(),
                        confirm: "Apply".into(),
                        action: "power-max",
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: None,
                    });
                } else if !self.power.set_profile(profile, false) {
                    self.toast = Some((self.power.notice.clone().unwrap_or_else(|| "That profile cannot be applied here".into()), Instant::now()));
                }
            }
            Cmd::PowerSuspend => {
                self.dialog = Some(Dialog {
                    title: "Suspend this machine?".into(),
                    body: "Everything stops until you wake it. Applications that do not autosave can lose unsaved work. Aether asks the system's own suspend path, nothing else.".into(),
                    confirm: "Suspend".into(),
                    action: "power-suspend",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::PowerBackground(percent) => {
                self.dialog = Some(Dialog {
                    title: format!("Cap background CPU at {percent}%?"),
                    body: "Every application in this session shares the cap, so heavy builds and calls can slow down until it is removed. The cap ends when the session does.".into(),
                    confirm: "Apply cap".into(),
                    action: "power-background",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(percent.to_string()),
                });
            }
            Cmd::PowerAppPolicy(index) => self.power.cycle_app_policy(index),
            Cmd::PowerPlan => {
                let request = if self.power.request.trim().is_empty() { "Prepare my laptop for a long trip".to_string() } else { self.power.request.clone() };
                self.power.plan_for(&request);
            }
            Cmd::PowerPlanTrip => {
                self.power.request = "Prepare my laptop for a long trip".into();
                let request = self.power.request.clone();
                self.power.plan_for(&request);
                self.power.section = crate::power::Section::Optimize;
            }
            Cmd::PowerPlanApply => {
                self.dialog = Some(Dialog {
                    title: "Apply this power plan?".into(),
                    body: "Aether will switch the profile, dim the display below the low-battery threshold and cap background CPU. Each step can be changed back in Aether Power.".into(),
                    confirm: "Apply plan".into(),
                    action: "power-plan",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::PowerPlanDismiss => self.power.plan = None,
            Cmd::PowerThreshold(percent) => self.power.set_threshold(percent),
            Cmd::PowerToggleDim(on) => self.power.set_auto_dim(on),
            Cmd::PowerBrightness(percent) => {
                self.power.set_brightness(percent);
            }
            Cmd::PowerAutoSwitch(on) => self.power.set_auto_switch(on),
            Cmd::PowerAcProfile => {
                self.power.set_ac_profile(self.power.ac_profile.next());
                self.power.maybe_auto_switch();
            }
            Cmd::PowerBatteryProfile => {
                self.power.set_battery_profile(self.power.battery_profile.next());
                self.power.maybe_auto_switch();
            }
            Cmd::ConnectRefresh => self.connect.refresh(),
            Cmd::ConnectBeginPair(id) => {
                if !self.connect.begin_pair(&id) {
                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That device cannot be paired".into()), Instant::now()));
                } else {
                    self.connect.section = crate::connect::Section::Devices;
                }
            }
            Cmd::ConnectConfirmPair(code) => {
                if !self.connect.confirm_pair(&code, true) {
                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "The pairing code did not match".into()), Instant::now()));
                }
            }
            Cmd::ConnectCancelPair => self.connect.cancel_pair(),
            Cmd::ConnectQr(text) => {
                if text.trim().is_empty() {
                    self.toast = Some(("Paste the pairing code from the other device first".into(), Instant::now()));
                } else {
                    self.dialog = Some(Dialog {
                        title: "Pair with this code?".into(),
                        body: "Aether checks that the code points at a device on this local network, then asks you to compare the six-digit code on both screens. Nothing is paired until the codes match.".into(),
                        confirm: "Start pairing".into(),
                        action: "connect-qr",
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: Some(text),
                    });
                }
            }
            Cmd::ConnectRevoke(id) => {
                let name = self.connect.device(&id).map(|device| device.name.clone()).unwrap_or_else(|| "This device".into());
                self.dialog = Some(Dialog {
                    title: format!("Revoke {name}?"),
                    body: format!("{name} loses its key and every capability immediately: clipboard, notifications, files, links and messages. Pairing it again needs a new code on both screens."),
                    confirm: "Revoke access".into(),
                    action: "connect-revoke",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::ConnectToggle(id) => {
                let connected = self.connect.device(&id).is_some_and(|device| device.is_connected());
                if connected {
                    self.connect.disconnect_device(&id);
                }
                let ok = self.connect.device(&id).is_some_and(|device| device.is_connected() != connected);
                if !ok {
                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That device cannot connect".into()), Instant::now()));
                }
            }
            Cmd::ConnectCapability(id, capability, on) => {
                if !self.connect.set_capability(&id, capability, on) {
                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That capability cannot change".into()), Instant::now()));
                }
            }
            Cmd::ConnectSend(device, path) => {
                if crate::connect::sensitive_path(&path) {
                    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                    self.dialog = Some(Dialog {
                        title: format!("Send {name}?"),
                        body: "This file looks like a key, a password store or a wallet. It is sent encrypted to the paired device, but it leaves this machine and the receiver can read it. Approve only if you meant to move it.".into(),
                        confirm: "Send once".into(),
                        action: "connect-send",
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: Some(format!("{device}|{path}")),
                    });
                } else if !self.connect.send(&device, &[path], true) {
                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That file cannot be sent".into()), Instant::now()));
                } else {
                    self.connect.section = crate::connect::Section::Transfers;
                }
            }
            Cmd::ConnectPause(id) => self.connect.pause_transfer(id),
            Cmd::ConnectResume(id) => {
                if !self.connect.resume_transfer(id) {
                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "That transfer cannot resume".into()), Instant::now()));
                }
            }
            Cmd::ConnectCancelTransfer(id) => self.connect.cancel_transfer(id),
            Cmd::ConnectPlan(text) => {
                if !self.connect.plan_for(&text) {
                    self.toast = Some((self.connect.notice.clone().unwrap_or_else(|| "No paired device matches that request".into()), Instant::now()));
                }
            }
            Cmd::ConnectPlanRun => {
                if let Some(plan) = &self.connect.plan {
                    self.dialog = Some(Dialog {
                        title: format!("Send to {}?", plan.device_name),
                        body: format!("{}{}", plan.body, if plan.sensitive { " This file is sensitive, so it leaves the machine when you approve." } else { "" }),
                        confirm: "Send now".into(),
                        action: "connect-plan",
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: None,
                    });
                }
            }
            Cmd::ConnectPlanDismiss => self.connect.plan = None,
            Cmd::SpacesSwitch(id) => {
                self.spaces.observe(&self.spaces_live());
                if !self.spaces.switch_by_id(&id) {
                    self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| "That Space cannot be opened".into()), Instant::now()));
                } else if let Some(switch) = self.spaces.take_switch() {
                    self.apply_space(switch);
                }
            }
            Cmd::SpacesNext => {
                self.spaces.observe(&self.spaces_live());
                if self.spaces.next() {
                    if let Some(switch) = self.spaces.take_switch() {
                        self.apply_space(switch);
                    }
                } else if let Some(notice) = self.spaces.notice.clone() {
                    self.toast = Some((notice, Instant::now()));
                }
            }
            Cmd::SpacesPrevious => {
                self.spaces.observe(&self.spaces_live());
                if self.spaces.previous() {
                    if let Some(switch) = self.spaces.take_switch() {
                        self.apply_space(switch);
                    }
                } else if let Some(notice) = self.spaces.notice.clone() {
                    self.toast = Some((notice, Instant::now()));
                }
            }
            Cmd::SpacesCreate => {
                let name = self.spaces.name_input.clone();
                if self.spaces.create_space(&name) {
                    self.spaces.name_input.clear();
                    self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| "Space created".into()), Instant::now()));
                    self.spaces.save();
                } else {
                    self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| "That Space cannot be created".into()), Instant::now()));
                }
            }
            Cmd::SpacesDelete(id) => {
                let name = self.spaces.space(&id).map(|space| space.name.clone()).unwrap_or_else(|| "This Space".into());
                self.dialog = Some(Dialog {
                    title: format!("Remove {name}?"),
                    body: format!("{name} is removed from the list. Windows it opened stay in this session on their desktops, and no unsaved work is discarded. Built-in profiles cannot be removed."),
                    confirm: "Remove Space".into(),
                    action: "spaces-delete",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: Some(id),
                });
            }
            Cmd::SpacesPin(id) => {
                self.spaces.toggle_pin(id);
                self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| format!("{} pin updated", id.title())), Instant::now()));
                self.spaces.save();
            }
            Cmd::SpacesMove(id, workspace) => {
                self.spaces.drag_window(id);
                if self.spaces.drop_window(workspace) {
                    self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| "Window moved".into()), Instant::now()));
                }
            }
            Cmd::SpacesReapply => {
                self.spaces.observe(&self.spaces_live());
                if self.spaces.reapply() {
                    if let Some(switch) = self.spaces.take_switch() {
                        self.apply_space(switch);
                    }
                }
            }
            Cmd::SpacesPlan(text) => {
                self.spaces.observe(&self.spaces_live());
                if !self.spaces.plan_for(&text) {
                    self.toast = Some((self.spaces.notice.clone().unwrap_or_else(|| "No Space matches that request".into()), Instant::now()));
                } else if let Some(plan) = self.spaces.plan.clone() {
                    self.dialog = Some(Dialog {
                        title: format!("Prepare {}?", plan.name),
                        body: format!("{}\n\nAether will switch Space and apply the layout below. Existing windows are kept on their desktops, never closed.\n\n{}", plan.body, plan.steps.iter().map(|step| format!("• {step}")).collect::<Vec<_>>().join("\n")),
                        confirm: "Prepare Space".into(),
                        action: "spaces-plan",
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: None,
                    });
                }
            }
            Cmd::SpacesPlanRun => {
                self.dialog = Some(Dialog {
                    title: "Prepare this Space?".into(),
                    body: "Aether switches Space and applies the saved layout. It does not close applications or discard unsaved work; windows that do not belong are hidden on their desktops.".into(),
                    confirm: "Prepare".into(),
                    action: "spaces-plan",
                    anchor: Some(self.pointer),
                    target: None,
                    target_id: None,
                });
            }
            Cmd::SpacesPlanDismiss => self.spaces.plan = None,
        }
    }

    fn handle_terminal_outcome(&mut self, outcome: crate::terminal::Outcome) {
        use crate::terminal::Outcome;
        match outcome {
            Outcome::Done | Outcome::Refused(_) => {}
            Outcome::Effect(effect) => self.apply_terminal_effect(effect),
            Outcome::Run { command, confirm } => {
                if confirm {
                    self.dialog = Some(Dialog {
                        title: "Run this command?".into(),
                        body: format!("{command}\n\nThis command can delete data. Aether runs it through the system shell with your permissions."),
                        confirm: "Run command".into(),
                        action: "terminal-run",
                        anchor: Some(self.pointer),
                        target: None,
                        target_id: Some(command),
                    });
                } else if let Err(error) = self.terminal.run(&command) {
                    self.terminal.active_mut().push(crate::terminal::Line { stream: crate::terminal::Stream::Err, text: error });
                }
            }
        }
    }

    fn apply_layout(&mut self, index: usize) {
        let Some(layout) = crate::windows::Layout::ALL.get(index).copied() else { return };
        let dock_left = if self.dock_position == DockPosition::Left { self.dock_clearance() } else { 0.0 };
        let dock_right = if self.dock_position == DockPosition::Right { self.dock_clearance() } else { 0.0 };
        let screen = crate::windows::Area::new(self.screen.min.x, self.screen.min.y, self.screen.width(), self.screen.height());
        let work = crate::windows::work_area(screen, self.top_inset(), dock_left, dock_right);
        let areas = layout.areas(work, crate::windows::GAP);
        let mut open: Vec<(u8, WindowId)> = self.windows.iter().filter(|w| w.open && !w.minimized && w.workspace == self.workspace).map(|w| (w.z, w.id)).collect();
        open.sort_by_key(|(z, _)| *z);
        open.reverse();
        for (slot, area) in areas.iter().enumerate() {
            let Some((_, id)) = open.get(slot).copied() else { break };
            if let Some(window) = self.windows.iter_mut().find(|window| window.id == id) {
                window.maximized = false;
                window.restore = None;
                window.rect = Rect::from_min_size(Pos2::new(area.x, area.y), Vec2::new(area.w, area.h));
            }
        }
        self.toast = Some((format!("{} applied", layout.label()), Instant::now()));
    }

    fn bring_to_front(&mut self, id: WindowId) {
        let max = self.windows.iter().map(|w| w.z).max().unwrap_or(0);
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            w.z = max.saturating_add(1);
        }
    }

    pub fn draw(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        if self.poll_app_scan() {
            ctx.request_repaint();
        }
        if self.frames == 1 && self.args.capture.is_none() && self.args.capture_all.is_none() && std::env::var_os("AETHER_SESSION").is_some() {
            self.ipc = crate::shell_ipc::listen(ctx.clone());
        }
        let requests: Vec<String> = self.ipc.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
        for request in requests {
            match request.as_str() {
                "launcher" => {
                    let open = !self.launcher_open;
                    self.handle(Cmd::OpenLauncher(open));
                }
                "control" => {
                    let open = !self.control_open;
                    self.handle(Cmd::OpenControl(open));
                }
                "lock" => self.handle(Cmd::LockScreen),
                _ => {}
            }
        }
        // Health samples only while its surface is on screen; the Hub System
        // section turns this back on in the same frame.
        self.health.set_active(false);
        // Frame time and memory come from the running shell, not from a timer.
        if self.modules.is_on("tool.observability") {
            self.obs.tick_frame();
            self.obs.sample_memory_if_due();
        }
        let ty = self.fonts();
        // Terminal sessions stream on their own threads; drain them every frame.
        self.terminal.poll();
        // Dock previews are read on a worker; take any finished picture.
        self.dock_thumbs.poll(ctx);
        if self.dock_demo.is_some() {
            // Demo and QA mode: save one frame of this real window.
            if self.dock_shot == 1 {
                self.dock_shot = 2;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            } else if self.dock_shot == 2 {
                let image = ctx.input(|input| {
                    input.events.iter().find_map(|event| match event {
                        egui::Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    })
                });
                if let Some(image) = image {
                    self.dock_shot = 3;
                    let path = std::env::temp_dir().join("aether-dock-frame.png");
                    if crate::dock_thumbs::save_color_image(&image, &path) {
                        eprintln!("dock-demo: frame saved to {}", path.display());
                    }
                }
            }
        }
        // Displays: put the window on its saved display once, watch for a display
        // that is added, removed or resized, and follow the person when they move
        // the window to another screen.
        // Only a real window reports its rectangle. Without one (the headless
        // harness) the display list is driven by commands instead.
        let reported = ctx.input(|input| input.viewport().inner_rect);
        if let Some(rect) = reported {
            self.window_rect = Some((rect.min.x, rect.min.y, rect.width(), rect.height()));
        }
        let outer = ctx.input(|input| input.viewport().outer_rect);
        if let (Some(inner), Some(outer)) = (reported, outer) {
            self.window_chrome = Some((inner.min.x - outer.min.x, inner.min.y - outer.min.y));
        }
        if let (Some(window), true) = (self.window_rect, reported.is_some()) {
            if !self.display_placed {
                self.display_placed = true;
                if let Some(placement) = self.displays.boot(window, self.pixels_per_point) {
                    self.display_move = Some(placement);
                    self.display_moves += 1;
                }
            }
            if self.display_watch.due() {
                self.display_watch.request();
                ctx.request_repaint_after(Duration::from_millis(600));
            }
            if let Some(result) = self.display_watch.poll() {
                match result {
                    Ok(found) if !found.is_empty() => self.apply_displays(found, false),
                    Ok(_) => {}
                    Err(why) => self.displays.error = Some(why),
                }
            }
            if self.display_move.is_none() && self.display_placed {
                let (x, y, w, h) = window;
                if self.displays.adopt((x + w / 2.0) * self.pixels_per_point, (y + h / 2.0) * self.pixels_per_point) {
                    self.save_extras();
                }
            }
        }
        if let Some(placement) = self.display_move.take() {
            // In an AetherOS session the shell is the desktop and the
            // compositor keeps it fullscreen on the output. A remembered
            // window size from an earlier layout must never shrink it.
            if std::env::var_os("AETHER_SESSION").is_none() {
                // The window system places the frame, so take its chrome off first.
                let (chrome_x, chrome_y) = self.window_chrome.unwrap_or((0.0, 0.0));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::Pos2::new(placement.x - chrome_x, placement.y - chrome_y)));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::Vec2::new(placement.width, placement.height)));
                self.window_rect = Some((placement.x, placement.y, placement.width, placement.height));
            }
        }
        if self.display_demo {
            self.draw_display_demo(ctx);
        }
        if self.terminal.busy() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
        self.palette.tick();
        if self.palette.animating() {
            ctx.request_repaint();
        }
        // Store jobs stream through the engine; poll it every frame and
        // announce finished installs, removals and updates.
        self.store.poll();
        if let Some((id, ok, msg)) = self.store.take_completion() {
            let title = if ok {
                format!("{id} installed")
            } else {
                format!("{id} could not be installed")
            };
            self.push_notice(crate::notifications::Category::Apps, &title, &msg);
        }
        // Recovery runs long jobs (snapshots, backups, updates) on a worker and
        // reports one completion notice per finished job.
        self.recovery.poll();
        if let Some((what, ok, msg)) = self.recovery.take_completion() {
            let line = if ok { what.clone() } else { format!("{what} did not finish") };
            let id = self.push_notice(crate::notifications::Category::Apps, &line, &msg);
            if ok {
                self.notices.with_actions(id, vec![crate::notifications::Action::new("app:store", "Open Store")]);
                self.save_notices();
            }
        }
        // Hardware is read on a slow timer, and only while its window is open.
        self.hardware.poll();
        if self.windows.iter().any(|w| w.id == WindowId::Hardware && w.open) {
            self.hardware.tick();
        }
        if let Some((what, ok, msg)) = self.hardware.take_completion() {
            let line = if ok { what.clone() } else { format!("{what} did not finish") };
            let id = self.push_notice(crate::notifications::Category::Apps, &line, &msg);
            if ok {
                self.notices.with_actions(id, vec![crate::notifications::Action::new("app:store", "Open Store")]);
                self.save_notices();
            }
        }
        // Calendar reminders become ordinary notifications, once per event.
        {
            let now = chrono::Local::now();
            let today = now.format("%Y-%m-%d").to_string();
            let minutes = now.format("%H").to_string().parse::<u32>().unwrap_or(0) * 60 + now.format("%M").to_string().parse::<u32>().unwrap_or(0);
            for (title, body) in self.calendar.take_due(&today, minutes) {
                self.push_notice(crate::notifications::Category::System, &title, &body);
            }
        }
        // Power is read on its own slow timer, and only while its window is
        // open, so a closed window costs nothing.
        self.power.poll();
        if self.windows.iter().any(|w| w.id == WindowId::Power && w.open) {
            self.power.tick();
        }
        self.connect.poll();
        if self.windows.iter().any(|w| w.id == WindowId::Connect && w.open) {
            self.connect.tick();
        }
        // Network Center reads on a slow timer and only while its window is
        // open. Diagnostics and speed tests run only when a person starts them.
        self.network.poll();
        // The setup's network step lists nearby Wi-Fi too.
        let setup_network_step = self.welcome_open && self.welcome_state.step == 3;
        if setup_network_step || self.windows.iter().any(|w| w.id == WindowId::Network && w.open) {
            self.network.tick();
        }
        // Displays and audio are read on the same slow cadence. The tick keeps
        // running while a display layout awaits confirmation, even if the
        // window was closed, so an unreadable mode still reverts on time.
        self.display_audio.poll();
        self.dev.poll();
        if self.windows.iter().any(|w| w.id == WindowId::Dev && w.open) {
            self.dev.begin();
            self.dev.tick();
        }
        // Gaming is lazy too. Its tick keeps running while a gaming session is
        // active even if the window is closed, so the previous power profile is
        // restored without needing the window on screen.
        self.gaming.poll();
        if self.windows.iter().any(|w| w.id == WindowId::Gaming && w.open) || self.gaming.session_active() {
            self.gaming.begin();
            self.gaming.tick();
        }
        // Zen-Lite probes only while its window is open. Its sleeping policy
        // runs on the same tick, and nothing is ever closed by it.
        self.browser.poll();
        if self.windows.iter().any(|w| w.id == WindowId::Browser && w.open) {
            self.browser.begin();
            self.browser.tick();
        }
        if self.display_audio.confirm.is_some()
            || self.windows.iter().any(|w| w.id == WindowId::DisplayAudio && w.open)
        {
            self.display_audio.tick();
        }
        if let Some((what, ok, msg)) = self.connect.take_completion() {
            let line = if ok { what.clone() } else { format!("{what} did not finish") };
            let id = self.push_notice(crate::notifications::Category::Apps, &line, &msg);
            if ok {
                self.notices.with_actions(id, vec![crate::notifications::Action::new("app:store", "Open Store")]);
                self.save_notices();
            }
        }
        if self.windows.iter().any(|w| w.id == WindowId::Spaces && w.open) {
            let hour = chrono::Timelike::hour(&chrono::Local::now()) as u8;
            let battery = self.power.battery.percent.unwrap_or(100.0) as u8;
            self.spaces.observe(&self.spaces_live());
            if self.spaces.tick(hour, battery) {
                if let Some(switch) = self.spaces.take_switch() {
                    self.apply_space(switch);
                }
            }
        }
        if let Some((what, ok, msg)) = self.power.take_completion() {
            let line = if ok { what.clone() } else { format!("{what} did not finish") };
            let id = self.push_notice(crate::notifications::Category::Apps, &line, &msg);
            if ok {
                self.notices.with_actions(id, vec![crate::notifications::Action::new("app:store", "Open Store")]);
                self.save_notices();
            }
        }
        if let Some(pos) = ctx.pointer_latest_pos() {
            self.pointer = pos;
        }
        apply_style(ctx, &self.theme, &ty, self.reduced_motion);
        // When the compositor scales the output, the window system already
        // reports that density; otherwise the shell zooms itself.
        let ppp = if self.output_scaled { ctx.native_pixels_per_point().unwrap_or(1.0) } else { self.pixels_per_point };
        if (ctx.pixels_per_point() - ppp).abs() > 0.01 {
            ctx.set_pixels_per_point(ppp);
        }

        self.focus.handle_navigation(ctx);
        if ctx.input(|i| i.pointer.any_pressed()) {
            self.focus.visible = false;
        }
        if let Some(index) = self.args.focus_index {
            self.focus.index = index;
            self.focus.visible = true;
        }
        self.focus.clear_order();
        self.enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space))
            && ctx.memory(|m| m.focused().is_none());
        self.shift_pressed = ctx.input(|i| i.modifiers.shift);

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.palette.open {
                self.palette.hide();
            } else if self.shortcuts_open {
                self.shortcuts_open = false;
                self.shortcut_view.capturing = None;
            } else if self.groups_open {
                self.groups_open = false;
            } else if self.dialog.is_some() {
                self.dialog = None;
            } else if self.menu.is_some() {
                self.menu = None;
            } else if self.launcher_open {
                self.launcher_open = false;
            } else if self.control_open {
                self.control_open = false;
            } else if self.notif_open || self.calendar_open {
                self.notif_open = false;
                self.calendar_open = false;
            } else if self.switcher.is_some() {
                self.switcher = None;
            }
        }

        let mut cmds: Vec<Cmd> = Vec::new();
        let screen = ctx.screen_rect();
        let old_screen = self.screen;
        self.screen = screen;
        if (old_screen.size() - screen.size()).length_sq() > 0.01 {
            self.fit_all_windows();
        }
        self.workspace_anim = (self.workspace_anim - 0.08).max(0.0);
        self.closing.retain(|(_, at)| at.elapsed().as_secs_f32() < 0.16);
        let backdrop = self.backdrop(ctx);
        if self.locked {
            self.lock_screen(ctx, screen, &ty, &backdrop, &mut cmds);
            for cmd in cmds {
                self.handle(cmd);
            }
            // The lock screen is a state of the shell too, so the tree is
            // refreshed here as well and never shows the desktop behind it.
            self.a11y_tree.refresh(self.a11y_nodes(screen));
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        let alt = ctx.input(|i| i.modifiers.alt);
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) && alt {
            cmds.push(Cmd::Switcher(true));
        } else if self.switcher.is_some() && !alt && self.switcher_alt {
            self.switcher_alt = false;
            cmds.push(Cmd::SwitcherCommit);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) && alt {
            self.switcher_alt = true;
        }
        if ctx.input(|i| i.modifiers.command && i.modifiers.alt) {
            if ctx.input(|i| i.key_pressed(egui::Key::S)) {
                if ctx.input(|i| i.modifiers.shift) {
                    cmds.push(Cmd::SpacesPrevious);
                } else {
                    cmds.push(Cmd::SpacesNext);
                }
            }
            for (index, key) in [egui::Key::Num1, egui::Key::Num2, egui::Key::Num3, egui::Key::Num4, egui::Key::Num5].into_iter().enumerate() {
                if ctx.input(|i| i.key_pressed(key)) {
                    if let Some(space) = self.spaces.spaces.get(index) {
                        cmds.push(Cmd::SpacesSwitch(space.id.clone()));
                    }
                }
            }
        }
        // Shortcut manager: one registry owns every other chord, so a rebinding
        // in the shortcuts surface takes effect here without a restart.
        if let Some(action) = self.shortcut_view.capturing {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.shortcut_view.capturing = None;
            } else if let Some(chord) = pressed_chord(ctx) {
                self.shortcut_view.capturing = None;
                cmds.push(Cmd::ShortcutBind(action.to_string(), chord.text()));
            }
        } else if let Some(chord) = pressed_chord(ctx) {
            let text_focus = ctx.memory(|memory| memory.focused().is_some());
            let app = match self.active {
                Some(WindowId::Terminal) => Some(crate::shortcuts::App::Terminal),
                Some(WindowId::Files | WindowId::FilesTab) => Some(crate::shortcuts::App::Files),
                Some(WindowId::Browser) => Some(crate::shortcuts::App::Browser),
                Some(WindowId::Assistant) => Some(crate::shortcuts::App::Assistant),
                _ => None,
            };
            // Let text inputs keep their native editing shortcuts. Files
            // history chords are active only when no text field owns focus.
            let file_text_editing = text_focus && app == Some(crate::shortcuts::App::Files);
            let action = if file_text_editing { None } else { self.shortcuts.dispatch(&chord, app, text_focus) };
            if let Some(action) = action {
                match action {
                    "palette" | "search" => cmds.push(Cmd::Palette(true)),
                    "launcher" => cmds.push(Cmd::OpenLauncher(!self.launcher_open)),
                    "notifications" => cmds.push(Cmd::ToggleNotifications(!self.notif_open)),
                    "activity" => cmds.push(Cmd::Open(WindowId::Timeline)),
                    "terminal" => cmds.push(Cmd::Open(WindowId::Terminal)),
                    "tiling" => cmds.push(Cmd::ToggleTiling),
                    "snap-left" => {
                        if let Some(id) = self.active {
                            cmds.push(Cmd::WindowSnapZone(id, 0));
                        }
                    }
                    "snap-right" => {
                        if let Some(id) = self.active {
                            cmds.push(Cmd::WindowSnapZone(id, 1));
                        }
                    }
                    "maximize" => {
                        if let Some(id) = self.active {
                            cmds.push(Cmd::WindowMaximize(id));
                        }
                    }
                    "minimize" => {
                        if let Some(id) = self.active {
                            cmds.push(Cmd::WindowMinimize(id));
                        }
                    }
                    "switcher" => cmds.push(Cmd::Switcher(true)),
                    "close-window" => {
                        if let Some(id) = self.active {
                            cmds.push(Cmd::Close(id));
                        }
                    }
                    "workspace-next" => cmds.push(Cmd::WorkspaceNext),
                    "workspace-prev" => cmds.push(Cmd::WorkspacePrev),
                    "lock" => cmds.push(Cmd::LockScreen),
                    "clipboard" => {
                        self.hub.section = crate::screens::hub::Section::Clipboard;
                        cmds.push(Cmd::Open(WindowId::Hub));
                    }
                    "volume-up" => cmds.push(Cmd::NudgeVolume(0.06)),
                    "volume-down" => cmds.push(Cmd::NudgeVolume(-0.06)),
                    "brightness-up" => cmds.push(Cmd::NudgeBrightness(0.06)),
                    "brightness-down" => cmds.push(Cmd::NudgeBrightness(-0.06)),
                    "groups" => cmds.push(Cmd::GroupsOpen(true)),
                    "assistant" => cmds.push(Cmd::Open(WindowId::Assistant)),
                    "files-undo" => cmds.push(Cmd::Undo),
                    "files-redo" => cmds.push(Cmd::Redo),
                    "terminal-tab" => cmds.push(Cmd::TerminalNewTab),
                    "terminal-kill" => cmds.push(Cmd::TerminalKill),
                    "terminal-clear" => cmds.push(Cmd::TerminalClear),
                    other if other.starts_with("workspace-") => {
                        if let Ok(number) = other.trim_start_matches("workspace-").parse::<usize>() {
                            if number >= 1 && number <= self.desktops.len() {
                                cmds.push(Cmd::Workspace(number - 1));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        // A Control Center or keyboard change to night light is mirrored into
        // the window's engine before it is drawn.
        self.display_audio.night_light = self.night_light;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(self.theme.colors.surface(0)))
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                self.desktop(ui, screen, &backdrop, &ty, &mut cmds);
                self.panel(ui, screen, &ty, &mut cmds);
                self.windows_layer(ui, screen, &ty, &mut cmds);
                self.dock(ui, screen, &ty, &mut cmds);
                self.quick_cluster(ui, screen, &ty, &mut cmds);
                if self.notif_open {
                    self.notification_center(ui, screen, &ty, &mut cmds);
                }
                if self.calendar_open {
                    self.calendar_panel(ui, screen, &ty, &mut cmds);
                }
                self.volume_overlay(ui, screen, &ty);
                self.switcher_overlay(ui, screen, &ty, &mut cmds);
                let glass_opts = self.glass_options();
                if self.launcher_open {
                    crate::screens::launcher::draw(&mut self.launcher, &self.theme, &ty, ui, screen, &mut self.focus, &mut cmds, &self.materials, glass_opts, &self.apps, &self.app_usage);
                }
                if self.control_open {
                    let mode = self.theme.mode;
                    let tokens_path = self.relative_tokens_path();
                    crate::screens::control::draw(
                        &self.theme,
                        &ty,
                        ui,
                        screen,
                        &mut self.focus,
                        &mut cmds,
                        mode,
                        self.reduced_motion,
                        self.night_light,
                        self.monitor.network_up(),
                        &self.monitor.network_label(),
                        &tokens_path,
                        self.pixels_per_point,
                        self.text_scale,
                        self.glass_mode,
                        self.reduce_transparency,
                        self.high_contrast,
                        &mut self.display_audio,
                        &self.materials,
                        glass_opts,
                        &self.integration,
                    );
                }
                if self.welcome_open {
                    let info = crate::screens::welcome::Context { scale: self.prefs.scale, online: self.monitor.network_up() };
                    crate::screens::welcome::draw(&mut self.welcome_state, &self.theme, &ty, ui, &mut self.focus, &mut cmds, &info, &mut self.network, &mut self.accounts);
                }
                if self.user_menu.open {
                    crate::screens::accounts::draw_user_menu(&mut self.user_menu, &mut self.accounts, &self.theme, &ty, ui, screen, &mut self.focus, &mut cmds, self.theme.mode);
                }
                if self.signin.open {
                    crate::screens::accounts::draw_signin(&mut self.signin, &mut self.accounts, &self.theme, &ty, ui, screen, &mut self.focus, &mut cmds);
                }
                // Finishing screen after the wizard: a real progress bar with
                // the step that is actually being prepared, so the desktop
                // never appears to hang after the last click.
                if let Some(started) = self.setup_finish {
                    let elapsed = started.elapsed().as_secs_f32();
                    let total = 1.8_f32;
                    if elapsed >= total {
                        self.setup_finish = None;
                    } else {
                        ui.ctx().request_repaint();
                        let progress = (elapsed / total).clamp(0.0, 1.0);
                        let phase = if progress < 0.35 {
                            "Saving your choices"
                        } else if progress < 0.65 {
                            "Preparing your account and desktop"
                        } else if progress < 0.90 {
                            "Checking network and sound"
                        } else {
                            "Starting your desktop"
                        };
                        let painter = ui.painter();
                        painter.rect_filled(screen, 0.0, self.theme.colors.surface(0).gamma_multiply(0.96));
                        let cx = screen.center().x;
                        let cy = screen.center().y;
                        let mark = Rect::from_center_size(Pos2::new(cx, cy - 58.0), Vec2::new(44.0, 40.0));
                        crate::icons::brand_mark(&painter, mark, &self.theme);
                        painter.text(Pos2::new(cx, cy + 2.0), Align2::CENTER_BOTTOM, "Setting up your desktop", ty.semibold(ty.heading), self.theme.colors.text_primary());
                        let bar = Rect::from_center_size(Pos2::new(cx, cy + 24.0), Vec2::new((screen.width() * 0.28).clamp(200.0, 360.0), 4.0));
                        painter.rect_filled(bar, 2.0, self.theme.colors.surface(3));
                        painter.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * progress, bar.height())), 2.0, self.theme.colors.accent());
                        painter.text(Pos2::new(cx, bar.bottom() + 14.0), Align2::CENTER_TOP, phase, ty.regular(ty.meta), self.theme.colors.text_secondary());
                        painter.text(Pos2::new(cx, bar.bottom() + 38.0), Align2::CENTER_TOP, "AetherOS", ty.regular(ty.caption), self.theme.colors.text_tertiary());
                    }
                }
                if let Some(menu) = &mut self.menu {
                    crate::screens::menus::draw_menu(menu, &self.theme, &ty, ui, screen, &mut self.focus, &mut cmds, &self.materials, glass_opts);
                }
                self.palette_overlay(ui, screen, &ty, &mut cmds);
                if self.shortcuts_open {
                    crate::screens::shortcuts::draw(&mut self.shortcuts, &mut self.shortcut_view, &self.theme, &ty, ui, screen, &mut self.focus, &mut cmds);
                }
                if self.groups_open {
                    let open: Vec<(String, String)> = self
                        .windows
                        .iter()
                        .filter(|window| window.open && window.workspace == self.workspace)
                        .map(|window| (window.id.key().to_string(), window.id.app_name().to_string()))
                        .collect();
                    crate::screens::groups::draw(&mut self.groups, &mut self.groups_view, &open, &self.theme, &ty, ui, screen, &mut self.focus, &mut cmds);
                }
                if self.power_menu {
                    self.draw_power_menu(ui, screen, &ty, &mut cmds);
                }
                if let Some(dialog) = &mut self.dialog {
                    crate::screens::menus::draw_dialog(dialog, &self.theme, &ty, ui, screen, &mut self.focus, &mut cmds, &self.materials, glass_opts);
                }
                if let Some((message, when)) = &self.toast {
                    let elapsed = when.elapsed().as_secs_f32();
                    let alpha = if self.reduced_motion {
                        if elapsed > 2.6 { 0.0 } else { 1.0 }
                    } else {
                        ((3.0 - elapsed) / 0.4).clamp(0.0, 1.0) * (elapsed / 0.12).clamp(0.0, 1.0)
                    };
                    if alpha > 0.0 {
                        let painter = ui.painter();
                        let galley = painter.layout_no_wrap(message.clone(), ty.regular(self.theme.typ().meta), self.theme.colors.text_primary());
                        let size = Vec2::new(galley.size().x + 32.0, 36.0);
                        let rect = Rect::from_min_size(
                            Pos2::new(screen.center().x - size.x / 2.0, screen.bottom() - 120.0),
                            size,
                        );
                        painter.rect_filled(rect, self.theme.radii().component("card"), self.theme.colors.surface(4).gamma_multiply(alpha));
                        painter.galley(Pos2::new(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0), galley, self.theme.colors.text_primary().gamma_multiply(alpha));
                    }
                }
            });

        for cmd in cmds {
            self.handle(cmd);
        }

        // A click or key changes state in the middle of a frame; the screen
        // must be drawn again at once, not at the next idle tick (3 s), or the
        // desktop looks as if nothing responds.
        if ctx.input(|i| !i.events.is_empty()) {
            ctx.request_repaint();
        }
        let toast_live = self
            .toast
            .as_ref()
            .map(|(_, when)| when.elapsed() < Duration::from_secs(3))
            .unwrap_or(false);
        if toast_live || self.launcher_open {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        // Only the open System Monitor needs the full process list every
        // 0.7 s. Otherwise the panel and the desktop widget take a light
        // sample every 3 s, so an idle desktop does not keep a core busy.
        let monitor_open = self.windows.iter().any(|w| w.id == WindowId::Monitor && w.open && !w.minimized);
        if monitor_open {
            if self.monitor.wants_refresh(Instant::now()) {
                self.monitor.tick();
                ctx.request_repaint_after(Duration::from_millis(700));
            }
        } else if self.monitor.last_sample().elapsed() > Duration::from_secs(3) {
            self.monitor.refresh_light();
            ctx.request_repaint_after(Duration::from_secs(3));
        } else {
            ctx.request_repaint_after(Duration::from_secs(3));
        }
        // A slow session checkpoint keeps the snapshot close to the live desktop
        // without writing on every frame.
        if self.last_session_save.elapsed() > Duration::from_secs(10) {
            self.last_session_save = Instant::now();
            self.capture_desktop_frames();
            let snapshot = self.snapshot();
            self.session.save(snapshot);
        }
        // The developer console records only while its window is open or a
        // person pinned it, and only while its module is on. Closed means no
        // line is formatted, kept or held.
        let dev_open = self.windows.iter().any(|window| window.id == WindowId::Dev && window.open);
        self.console.set_capture(self.modules.is_on("tool.developer-console") && (self.console_pin || dev_open));
        // The accessibility tree is rebuilt from the frame that was just drawn,
        // so it always describes the surfaces and controls that are on screen.
        self.a11y_tree.refresh(self.a11y_nodes(ctx.screen_rect()));
        if self.a11y_demo {
            self.draw_a11y_demo(ctx);
        }
        if self.memory_demo {
            self.draw_memory_demo(ctx);
        }
    }

    /// `--memory-demo`: read the real numbers at cold start, while three apps
    /// and the Hub are open, after closing them, and after ten open/close
    /// cycles. This process is the whole of Aether unless the terminal runs a
    /// shell, so the children are counted too.
    fn draw_memory_demo(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        self.memory_meter.take();
        let elapsed = self.memory_started.elapsed().as_secs_f64();
        match self.memory_step {
            0 if elapsed > 1.0 => {
                self.memory_step = 1;
                println!("memory: metric {}", crate::memory::metric());
                println!(
                    "memory: modules: {} · shared binary {} · config {}",
                    self.modules.summary(),
                    crate::memory::mib(crate::modules::binary_bytes()),
                    self.config_dir.display()
                );
                // The Browser session is the largest optional state. Say
                // whether it was read, so a memory figure can be read with it.
                println!(
                    "memory: browser session: {}",
                    if self.browser.state_pending() {
                        "not read (the Browser module is off)".to_string()
                    } else {
                        format!(
                            "{} tab(s), {} history entry(ies), {} bookmark(s) read from {}",
                            self.browser.tabs.len(),
                            self.browser.history.len(),
                            self.browser.bookmarks.len(),
                            self.browser.session_path().display()
                        )
                    }
                );
                self.print_memory("cold start", crate::memory::IDLE_BUDGET);
                for id in [WindowId::Files, WindowId::Terminal, WindowId::Hub] {
                    self.open(id);
                }
            }
            1 if elapsed > 4.0 => {
                self.memory_step = 2;
                self.print_memory("multitasking: Files, Terminal and Hub open", crate::memory::MULTITASK_BUDGET);
                for id in [WindowId::Files, WindowId::Terminal, WindowId::Hub] {
                    self.handle(Cmd::Close(id));
                }
            }
            2 if elapsed > 7.0 => {
                self.memory_step = 3;
                self.print_memory("idle after closing them", crate::memory::IDLE_TARGET);
                self.memory_idle = self.memory_meter.latest().map(|sample| sample.working_set);
            }
            3 => {
                if self.memory_cycles < 10 && self.memory_tick.elapsed().as_millis() > 250 {
                    self.memory_tick = Instant::now();
                    self.memory_cycles += 1;
                    if self.memory_cycles % 2 == 1 {
                        for id in [WindowId::Files, WindowId::Hub] {
                            self.open(id);
                        }
                    } else {
                        for id in [WindowId::Files, WindowId::Hub] {
                            self.handle(Cmd::Close(id));
                        }
                    }
                }
                if self.memory_cycles >= 10 && elapsed > 10.5 {
                    self.memory_step = 4;
                    let now = self.memory_meter.latest().map(|sample| sample.working_set).unwrap_or(0);
                    let idle = self.memory_idle.unwrap_or(now);
                    println!(
                        "memory: after 10 open/close cycles: {} ({} from idle)",
                        crate::memory::mib(now),
                        crate::memory::signed(now, idle)
                    );
                    self.print_memory("settled after the cycles", crate::memory::IDLE_TARGET);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            _ => {}
        }
    }

    fn print_memory(&self, label: &str, budget: u64) {
        let Some(sample) = self.memory_meter.latest() else {
            println!("memory: {label}: the platform refused a reading");
            return;
        };
        let children = crate::memory::children();
        let child_bytes: u64 = children.iter().map(|child| child.working_set).sum();
        let total = sample.working_set + child_bytes;
        let verdict = self.memory_meter.verdict(total, budget);
        println!(
            "memory: {label}: {} working set, {} private, peak {}; {} child process(es) {}, total {} (budget {}: {})",
            crate::memory::mib(sample.working_set),
            crate::memory::mib(sample.private),
            crate::memory::mib(sample.peak),
            children.len(),
            crate::memory::mib(child_bytes),
            crate::memory::mib(total),
            crate::memory::mib(budget),
            verdict
        );
    }

    /// `--a11y-tree`: print the tree, open an app, print the tree again. The
    /// second snapshot shows the same code tracking a changed UI.
    fn draw_a11y_demo(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        self.a11y_demo_step = self.a11y_demo_step.saturating_add(1);
        match self.a11y_demo_step {
            4 => {
                println!("a11y: snapshot 1 ({} frame(s))", self.frames);
                print!("{}", self.a11y_tree.json());
                self.hub.section = crate::screens::hub::Section::Access;
                self.handle(Cmd::Open(WindowId::Hub));
            }
            30 => {
                println!("a11y: snapshot 2 ({} frame(s))", self.frames);
                print!("{}", self.a11y_tree.json());
                let platform = ctx.output(|output| output.accesskit_update.is_some());
                println!("a11y: platform tree update this frame: {platform} (a screen reader must be attached for the OS to ask)");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }

    fn palette_overlay(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        let input_id = egui::Id::new("palette-input");
        if !self.palette.open && self.palette.anim <= 0.0 {
            // Closing the palette must hand the keyboard back, or a bare
            // shortcut would stay blocked by a field that is no longer drawn.
            if ui.memory(|memory| memory.has_focus(input_id)) {
                ui.memory_mut(|memory| memory.surrender_focus(input_id));
            }
            return;
        }
        let painter = ui.painter().clone();
        let appear = self.palette.anim.clamp(0.0, 1.0);
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha((96.0 * appear) as u8));
        let width = 620.0_f32.min(screen.width() - 64.0);
        let height = 448.0_f32.min(screen.height() - 140.0);
        let rect = Rect::from_min_size(Pos2::new(screen.center().x - width / 2.0, screen.top() + 84.0), Vec2::new(width, height));
        painter.rect_filled(rect, self.theme.radii().component("card"), self.theme.colors.surface(1).gamma_multiply(appear));
        painter.rect_stroke(rect, self.theme.radii().component("card"), Stroke::new(1.0, self.theme.colors.border_strong().gamma_multiply(appear)));
        let input = Rect::from_min_size(rect.min, Vec2::new(width, 48.0));
        painter.line_segment([input.left_bottom(), input.right_bottom()], Stroke::new(1.0, self.theme.colors.border_subtle().gamma_multiply(appear)));
        widgets::icon(&painter, Rect::from_center_size(Pos2::new(input.left() + 20.0, input.center().y), Vec2::splat(14.0)), Icon::Search, self.theme.colors.text_tertiary());
        let field = Rect::from_min_max(Pos2::new(input.left() + 36.0, input.top() + 8.0), Pos2::new(input.right() - 12.0, input.bottom() - 8.0));
        if self.palette.focus_requested {
            self.palette.focus_requested = false;
            ui.memory_mut(|memory| memory.request_focus(input_id));
        }
        let had_focus = ui.memory(|memory| memory.has_focus(input_id));
        let response = widgets::put(ui, field, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.palette.query).id(input_id).frame(false).hint_text("Search apps, settings, files and commands").font(ty.regular(ty.body)).desired_width(field.width()))
        });
        let filter_label = self.palette.filter.map(|kind| kind.label()).unwrap_or("Everything");
        painter.text(Pos2::new(input.right() - 12.0, input.center().y), Align2::RIGHT_CENTER, filter_label, ty.regular(ty.caption), self.theme.colors.text_tertiary());
        if response.has_focus() || had_focus {
            let shift = ui.input(|i| i.modifiers.shift);
            let results = self.palette.results().len();
            // Consume these keys so a text edit cannot also act on them: Tab
            // must change the result kind, not move keyboard focus away.
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                cmds.push(Cmd::PaletteRun);
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)) {
                self.palette.move_cursor(1, results);
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)) {
                self.palette.move_cursor(-1, results);
            }
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
                self.palette.cycle_filter(!shift);
            }
        }
        let results: Vec<crate::palette::Entry> = self.palette.results().into_iter().cloned().collect();
        let mut y = input.bottom() + 6.0;
        if results.is_empty() {
            painter.text(Pos2::new(rect.left() + 20.0, y + 12.0), Align2::LEFT_TOP, "No match. Try a shorter word, or Tab to widen the filter.", ty.regular(ty.body), self.theme.colors.text_tertiary());
        }
        for (index, entry) in results.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(rect.left() + 8.0, y), Vec2::new(width - 16.0, 44.0));
            let selected = index == self.palette.cursor;
            let resp = ui.interact(row, egui::Id::new(("palette-row", index)), Sense::click());
            if selected {
                painter.rect_filled(row, self.theme.radii().component("control"), self.theme.colors.surface(3).gamma_multiply(appear));
                painter.rect_filled(Rect::from_min_size(row.left_top(), Vec2::new(2.0, row.height())), 1.0, self.theme.colors.accent().gamma_multiply(appear));
            } else if resp.hovered() {
                painter.rect_filled(row, self.theme.radii().component("control"), self.theme.colors.surface(2).gamma_multiply(appear));
            }
            painter.text(Pos2::new(row.left() + 16.0, row.top() + 7.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &entry.title, ty.medium(ty.body), row.width() - 160.0), ty.medium(ty.body), self.theme.colors.text_primary().gamma_multiply(appear));
            painter.text(Pos2::new(row.left() + 16.0, row.top() + 26.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &entry.detail, ty.regular(ty.caption), row.width() - 160.0), ty.regular(ty.caption), self.theme.colors.text_tertiary().gamma_multiply(appear));
            painter.text(Pos2::new(row.right() - 12.0, row.center().y), Align2::RIGHT_CENTER, entry.kind.label(), ty.regular(ty.caption), self.theme.colors.text_tertiary().gamma_multiply(appear));
            if resp.clicked() {
                self.palette.cursor = index;
                cmds.push(Cmd::PaletteRun);
            }
            y += 46.0;
        }
        let footer = Rect::from_min_size(Pos2::new(rect.left() + 16.0, rect.bottom() - 30.0), Vec2::new(width - 32.0, 20.0));
        painter.text(footer.left_center(), Align2::LEFT_CENTER, "Up and Down move · Enter opens · Tab filters · Esc closes", ty.regular(ty.caption), self.theme.colors.text_tertiary().gamma_multiply(appear));
        let count = self.palette.results().len();
        painter.text(footer.right_center(), Align2::RIGHT_CENTER, format!("{count} results"), ty.regular(ty.caption), self.theme.colors.text_tertiary().gamma_multiply(appear));
    }

    fn mode(&self) -> Mode {
        self.theme.mode
    }

    fn desktop(&mut self, ui: &mut Ui, screen: Rect, backdrop: &egui::TextureHandle, ty: &Type, cmds: &mut Vec<Cmd>) {
        let painter = ui.painter().clone();
        painter.image(backdrop.id(), screen, crate::desktop_settings::cover_uv(backdrop.size(), screen), Color32::WHITE);
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: 1.0,
        };
        let theme_name = self.theme_studio.active().name.clone();
        let widget_top = self.top_inset();
        let left_shift = if self.dock_position == DockPosition::Left { self.dock_clearance() } else { 0.0 };
        // The widget grid spans the screen except the icon column on the left
        // (when shown) and any dock on a side.
        let widget_screen = Rect::from_min_max(
            Pos2::new(screen.left() + left_shift + if self.show_shortcuts { 260.0 } else { 0.0 }, screen.top()),
            Pos2::new(screen.right() - if self.dock_position == DockPosition::Right { self.dock_clearance() } else { 0.0 }, screen.bottom()),
        );
        // Cap the widget grid so the three default cards stay a tidy ~280 px
        // right rail on large displays, as in the reference.
        let widget_screen = if widget_screen.width() > 1236.0 {
            Rect::from_min_max(Pos2::new(widget_screen.right() - 1236.0, widget_screen.top()), widget_screen.max)
        } else {
            widget_screen
        };

        // The desktop click target is registered first, so it sits underneath
        // the shortcuts and widgets. When it was registered last it covered
        // them and swallowed every click on the left-hand icons.
        let bg = ui.interact(
            Rect::from_min_max(Pos2::new(0.0, self.panel_height()), Pos2::new(screen.right(), screen.bottom() - 96.0)),
            egui::Id::new("desktop-bg"),
            Sense::click(),
        );
        if bg.secondary_clicked() {
            if let Some(pos) = bg.interact_pointer_pos() {
                cmds.push(Cmd::ShowMenu(pos, MenuKind::Desktop));
            }
        }
        if bg.clicked() {
            cmds.push(Cmd::CloseMenu);
        }

        // Large glowing Aether mark centred on the desktop, behind the widgets
        // and windows. It has no ring or disc, and the glow is two cheap scaled
        // copies of the same two planes.
        let brand_center = crate::redesign::brand_center(
            screen,
            widget_screen,
            self.show_shortcuts,
            self.widgets.items().is_empty(),
            self.top_inset(),
            screen.bottom() - 76.0,
        );
        let mark_w = crate::redesign::brand_size(screen);
        let mark = Rect::from_center_size(brand_center, Vec2::new(mark_w, mark_w * 0.92));
        let mut mark_painter = painter.clone();
        mark_painter.multiply_opacity(0.90);
        widgets::brand_mark(&mark_painter, mark, &self.theme);
        // Letter-spaced bottom-left signature from the reference. Tracking is
        // measured per glyph and capped so the caption never runs under the
        // dock on narrower screens such as 1024x768.
        let caption = "AETHEROS • BEYOND THE ORDINARY";
        let cap_font = ty.regular(ty.caption);
        let cap_color = self.theme.colors.text_tertiary().gamma_multiply(0.92);
        let cap_y = screen.bottom() - 28.0;
        let cap_base = painter.layout_no_wrap(caption.to_string(), cap_font.clone(), cap_color).size().x;
        let cap_room = (screen.width() * 0.22 - 12.0).max(140.0);
        let cap_gaps = caption.chars().count().saturating_sub(1).max(1) as f32;
        let tracking = ((cap_room - cap_base) / cap_gaps).clamp(0.0, 1.8);
        let mut cx = screen.left() + 28.0 + left_shift;
        for ch in caption.chars() {
            let galley = painter.layout_no_wrap(ch.to_string(), cap_font.clone(), cap_color);
            let w = galley.size().x;
            painter.galley(Pos2::new(cx, cap_y - galley.size().y * 0.5), galley, cap_color);
            cx += w + tracking;
        }

        let glass_opts = self.glass_options();
        crate::screens::desktop_widgets::draw(&mut self.widgets, &self.monitor, &self.library, &self.theme, ty, ui, widget_screen, widget_top, self.workspace, &theme_name, self.calendar_open, &self.materials, glass_opts, cmds);

        if self.show_shortcuts {
            // Reference desktop column: Home, Trash and Apps, stacked at the top
            // left with generous spacing and a label under each tile.
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_default();
            let items: [(&str, PathBuf, Icon, &str); 3] = [
                ("Home", home, Icon::Folder, "home"),
                ("Trash", PathBuf::new(), Icon::Trash, "trash"),
                ("Apps", PathBuf::new(), Icon::Grid, "apps"),
            ];
            let top0 = screen.top() + self.top_inset() + 30.0;
            let column_x = screen.left() + 28.0 + left_shift + 30.0;
            let pitch = 104.0;
            for (index, (name, path, icon, key)) in items.iter().enumerate() {
                let center = Pos2::new(column_x, top0 + 32.0 + index as f32 * pitch);
                let tile = Rect::from_center_size(center, Vec2::splat(54.0));
                let cell = Rect::from_min_max(Pos2::new(center.x - 46.0, center.y - 38.0), Pos2::new(center.x + 46.0, center.y + 46.0));
                let response = ui.interact(cell, egui::Id::new(("shortcut", *name)), Sense::click());
                let focused = self.focus.register(response.id, cell);
                if response.hovered() {
                    painter.rect_filled(cell, self.theme.radii().component("card"), self.theme.colors.surface(2).gamma_multiply(0.42));
                }
                if focused {
                    widgets::focus_ring(&painter, &self.theme, cell);
                }
                widgets::app_tile(&painter, &self.theme, tile, *icon, key, self.theme.radii().component("card"), 28.0);
                painter.text(
                    Pos2::new(center.x, tile.bottom() + 7.0),
                    Align2::CENTER_TOP,
                    *name,
                    ty.regular(ty.caption),
                    self.theme.colors.text_primary().gamma_multiply(0.94),
                );
                if response.clicked() {
                    match *name {
                        "Trash" => cmds.push(Cmd::Open(WindowId::Trash)),
                        "Apps" => cmds.push(Cmd::OpenLauncher(true)),
                        _ => cmds.push(Cmd::OpenPath(path.clone())),
                    }
                }
                if response.secondary_clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        cmds.push(Cmd::ShowMenu(pos, MenuKind::Desktop));
                    }
                }
            }
            if crate::desktop_settings::is_live_session() || (self.args.capture_all.is_some() && self.args.capture_filter.is_none()) {
                let rect = Rect::from_min_size(Pos2::new(screen.left() + 20.0 + left_shift, screen.bottom() - 112.0), Vec2::new(228.0, 44.0));
                let install_resp = ui.interact(rect, egui::Id::new(("shortcut", "install")), Sense::click());
                let install_focused = self.focus.register(install_resp.id, rect);
                if install_resp.hovered() {
                    crate::materials::panel(&painter, &glass, rect, self.theme.radii().component("card"), "glass-clear", true);
                }
                if install_focused {
                    widgets::focus_ring(&painter, &self.theme, rect);
                }
                widgets::icon(&painter, Rect::from_center_size(Pos2::new(rect.left() + 24.0, rect.center().y), Vec2::splat(20.0)), Icon::Drive, self.theme.colors.text_secondary());
                painter.text(Pos2::new(rect.left() + 46.0, rect.top() + 5.0), Align2::LEFT_TOP, "Install AetherOS", ty.medium(ty.meta), self.theme.colors.text_primary());
                painter.text(Pos2::new(rect.left() + 46.0, rect.bottom() - 6.0), Align2::LEFT_BOTTOM, "Put AetherOS on this computer", ty.regular(ty.caption), self.theme.colors.text_tertiary());
                if install_resp.clicked() {
                    cmds.push(Cmd::InstallAetherOS);
                }
                if install_resp.secondary_clicked() {
                    if let Some(pos) = install_resp.interact_pointer_pos() {
                        cmds.push(Cmd::ShowMenu(pos, MenuKind::Desktop));
                    }
                }
            }
        }
    }

    fn arrange_tiles(&mut self) {
        let open: Vec<usize> = (0..self.windows.len()).filter(|i| self.windows[*i].open && self.windows[*i].workspace == self.workspace).collect();
        if open.is_empty() {
            return;
        }
        let screen = self.screen;
        let top = self.top_inset() + 10.0;
        let bottom = screen.bottom() - 74.0;
        let count = open.len();
        let gap = 8.0;
        // Keep each tile wide enough for the densest screen. Below ~720 px the
        // Settings and Monitor layouts start clipping, so use a grid instead of
        // squeezing every window into one row.
        let per_row = if count <= 1 {
            1
        } else if (screen.width() - 16.0) / count as f32 >= 720.0 {
            count
        } else {
            2
        };
        let rows = (count + per_row - 1) / per_row;
        let width = (screen.width() - 8.0 * 2.0 - gap * (per_row - 1) as f32) / per_row as f32;
        let height = (bottom - top - gap * (rows - 1) as f32) / rows as f32;
        for (slot, index) in open.iter().enumerate() {
            let w = &mut self.windows[*index];
            if w.maximized {
                continue;
            }
            if w.restore.is_none() {
                w.restore = Some(w.rect);
            }
            let col = slot % per_row;
            let row = slot / per_row;
            w.rect = Rect::from_min_size(
                Pos2::new(8.0 + col as f32 * (width + gap), top + row as f32 * (height + gap)),
                Vec2::new(width, height),
            );
        }
    }

    fn snap_window(&mut self, id: WindowId, zone: u8) {
        let screen = self.screen;
        let top = self.top_inset() + 8.0;
        let bottom = screen.bottom() - 72.0;
        let half = (screen.width() - 24.0) / 2.0;
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            if w.restore.is_none() {
                w.restore = Some(w.rect);
            }
            w.maximized = false;
            w.rect = match zone {
                0 => Rect::from_min_size(Pos2::new(8.0, top), Vec2::new(half, bottom - top)),
                1 => Rect::from_min_size(Pos2::new(screen.right() - half - 8.0, top), Vec2::new(half, bottom - top)),
                _ => Rect::from_min_size(Pos2::new(8.0, top), Vec2::new(screen.width() - 16.0, bottom - top)),
            };
            if zone == 2 {
                w.maximized = true;
            }
        }
        self.active = Some(id);
        self.bring_to_front(id);
    }

    fn notification_center(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        let painter = ui.painter().clone();
        let width = 344.0;
        let rect = Rect::from_min_size(
            Pos2::new(screen.right() - width - 12.0 - if self.dock_position == DockPosition::Right { self.dock_clearance() } else { 0.0 }, self.panel_height() + 10.0),
            Vec2::new(width, (screen.height() * 0.46).max(280.0)),
        );
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: 1.0,
        };
        painter.rect_filled(rect, self.theme.radii().component("card"), self.theme.colors.surface(1).gamma_multiply(0.94));
        crate::materials::panel(&painter, &glass, rect, self.theme.radii().component("card"), "glass-thick", false);
        painter.text(Pos2::new(rect.left() + 18.0, rect.top() + 16.0), Align2::LEFT_TOP, "Notifications", ty.medium(ty.body), self.theme.colors.text_primary());
        let clear = Rect::from_min_size(Pos2::new(rect.right() - 82.0, rect.top() + 12.0), Vec2::new(66.0, 24.0));
        let cresp = ui.interact(clear.expand(self.hit_pad()), egui::Id::new("notif-clear"), Sense::click());
        let cfocused = self.focus.register(cresp.id, clear);
        if cresp.hovered() || cfocused {
            painter.rect_filled(clear, self.theme.radii().component("control"), self.theme.colors.surface(3));
        }
        painter.text(clear.center(), Align2::CENTER_CENTER, "Clear all", ty.regular(ty.caption), self.theme.colors.text_secondary());
        if widgets::activated(ui.ctx(), &cresp, cfocused) {
            cmds.push(Cmd::ClearNotices);
        }
        let unread = self.notices.unread();
        let mark = Rect::from_min_size(Pos2::new(rect.right() - 172.0, rect.top() + 12.0), Vec2::new(84.0, 24.0));
        let mresp = ui.interact(mark.expand(self.hit_pad()), egui::Id::new("notif-mark"), Sense::click());
        let mfocused = self.focus.register(mresp.id, mark);
        if mresp.hovered() || mfocused {
            painter.rect_filled(mark, self.theme.radii().component("control"), self.theme.colors.surface(3));
        }
        painter.text(mark.center(), Align2::CENTER_CENTER, if unread > 0 { format!("Mark {unread} read") } else { "All read".to_string() }, ty.regular(ty.caption), self.theme.colors.text_secondary());
        if widgets::activated(ui.ctx(), &mresp, mfocused) && unread > 0 {
            cmds.push(Cmd::NotificationMarkAllRead);
        }
        let mut y = rect.top() + 48.0;
        let now = chrono::Local::now().timestamp();
        if self.notices.items.is_empty() {
            painter.text(Pos2::new(rect.left() + 18.0, y), Align2::LEFT_TOP, "Nothing new.", ty.regular(ty.body), self.theme.colors.text_tertiary());
        }
        for (index, notice) in self.notices.items.iter().enumerate() {
            let row = Rect::from_min_size(Pos2::new(rect.left() + 10.0, y), Vec2::new(rect.width() - 20.0, 82.0));
            let hover = ui.interact(row, egui::Id::new(("notice", index)), Sense::click());
            if hover.hovered() {
                painter.rect_filled(row, self.theme.radii().component("control"), self.theme.colors.surface(3));
            }
            if !notice.read {
                painter.circle_filled(Pos2::new(row.left() + 10.0, row.top() + 18.0), 3.0, self.theme.colors.accent());
            }
            painter.text(Pos2::new(row.left() + 20.0, row.top() + 10.0), Align2::LEFT_TOP, widgets::ellipsis(&painter, &notice.title, ty.medium(ty.caption), row.width() - 52.0), ty.medium(ty.caption), self.theme.colors.text_primary());
            let body = widgets::ellipsis(&painter, &notice.body, ty.regular(ty.caption), row.width() - 32.0);
            painter.text(Pos2::new(row.left() + 20.0, row.top() + 28.0), Align2::LEFT_TOP, body, ty.regular(ty.caption), self.theme.colors.text_secondary());
            painter.text(
                Pos2::new(row.left() + 20.0, row.bottom() - 8.0),
                Align2::LEFT_BOTTOM,
                format!("{} · {}", notice.category.label(), notice.age(now)),
                ty.regular(ty.caption),
                self.theme.colors.text_tertiary(),
            );
            let mut ax = row.right() - 12.0;
            for (slot, action) in notice.actions.iter().rev().enumerate().take(2) {
                let width = 20.0 + action.label.chars().count() as f32 * 6.4;
                let chip = Rect::from_min_size(Pos2::new(ax - width, row.bottom() - 26.0), Vec2::new(width, 20.0));
                let aresp = ui.interact(chip, egui::Id::new(("notice-action", index, slot)), Sense::click());
                if aresp.hovered() {
                    painter.rect_filled(chip, self.theme.radii().component("control"), self.theme.colors.surface(4));
                }
                painter.text(chip.center(), Align2::CENTER_CENTER, &action.label, ty.regular(ty.caption), self.theme.colors.accent());
                if aresp.clicked() {
                    cmds.push(Cmd::TimelineOpen(action.id.clone()));
                }
                ax = chip.left() - 6.0;
            }
            let close = Rect::from_center_size(Pos2::new(row.right() - 12.0, row.top() + 16.0), Vec2::splat(20.0));
            let dresp = ui.interact(close.expand(self.hit_pad()), egui::Id::new(("notice-close", index)), Sense::click());
            if dresp.clicked() {
                cmds.push(Cmd::DismissNotice(notice.id));
            }
            widgets::icon(&painter, Rect::from_center_size(close.center(), Vec2::splat(9.0)), Icon::Close, self.theme.colors.text_tertiary());
            y += 90.0;
        }
        // Quick settings at the foot of the panel: real values, fixed steps.
        let footer = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.bottom() - 96.0), Vec2::new(rect.width() - 20.0, 86.0));
        painter.line_segment([footer.left_top(), footer.right_top()], Stroke::new(1.0, self.theme.colors.border_subtle()));
        let mut rows = Vec::new();
        let volume_unavailable = self.audio.error.is_some();
        if !volume_unavailable {
            rows.push(("Volume", self.volume, OsdKind::Volume));
        } else {
            painter.text(
                Pos2::new(footer.left() + 8.0, footer.top() + 16.0),
                Align2::LEFT_CENTER,
                "Volume unavailable",
                ty.regular(ty.caption),
                self.theme.colors.text_tertiary(),
            );
        }
        if (self.power.support.brightnessctl || self.power.support.sysfs_backlight) {
            if let Some(percent) = self.power.display.brightness_percent() {
                rows.push(("Brightness", percent / 100.0, OsdKind::Brightness));
            }
        }
        for (row_index, (label, value, kind)) in rows.into_iter().enumerate() {
            let y = footer.top() + 16.0 + (if volume_unavailable { 34.0 } else { 0.0 }) + row_index as f32 * 34.0;
            painter.text(Pos2::new(footer.left() + 8.0, y), Align2::LEFT_CENTER, label, ty.regular(ty.caption), self.theme.colors.text_secondary());
            let track = Rect::from_min_size(Pos2::new(footer.left() + 92.0, y - 2.0), Vec2::new(footer.width() - 176.0, 4.0));
            painter.rect_filled(track, 2.0, self.theme.colors.surface(3));
            let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * value, track.height()));
            painter.rect_filled(fill, 2.0, self.theme.colors.accent());
            // The track is a real slider: click or drag it to set the level.
            let hit = Rect::from_min_size(Pos2::new(track.left(), y - 13.0), Vec2::new(track.width(), 26.0));
            let slide = ui.interact(hit, egui::Id::new(("quick-slider", row_index)), Sense::click_and_drag());
            if let Some(pos) = slide.interact_pointer_pos() {
                if slide.clicked() || slide.dragged() {
                    let target = ((pos.x - track.left()) / track.width()).clamp(0.05, 1.0);
                    let delta = target - value;
                    if delta.abs() > 0.004 {
                        cmds.push(match kind {
                            OsdKind::Volume => Cmd::NudgeVolume(delta),
                            OsdKind::Brightness => Cmd::NudgeBrightness(delta),
                        });
                    }
                }
            }
            painter.circle_filled(Pos2::new(track.left() + track.width() * value, y), if slide.hovered() || slide.dragged() { 6.5 } else { 5.0 }, self.theme.colors.text_primary());
            for (slot, delta) in [(0, -0.08), (1, 0.08)] {
                let button = Rect::from_center_size(Pos2::new(track.right() + 24.0 + slot as f32 * 24.0, y), Vec2::splat(20.0));
                let resp = ui.interact(button, egui::Id::new(("quick", row_index, slot)), Sense::click());
                if resp.hovered() {
                    painter.rect_filled(button, self.theme.radii().component("control"), self.theme.colors.surface(3));
                }
                painter.text(button.center(), Align2::CENTER_CENTER, if delta < 0.0 { "-" } else { "+" }, ty.regular(ty.caption), self.theme.colors.text_secondary());
                if resp.clicked() {
                    cmds.push(match kind {
                        OsdKind::Volume => Cmd::NudgeVolume(delta),
                        OsdKind::Brightness => Cmd::NudgeBrightness(delta),
                    });
                }
            }
        }
    }

    fn calendar_panel(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        use chrono::{Datelike, Local, NaiveDate};
        let painter = ui.painter().clone();
        let rect = Rect::from_min_size(
            Pos2::new(screen.right() - 332.0 - if self.dock_position == DockPosition::Right { self.dock_clearance() } else { 0.0 }, self.panel_height() + 10.0),
            Vec2::new(320.0, 336.0),
        );
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: 1.0,
        };
        painter.rect_filled(rect, self.theme.radii().component("card"), self.theme.colors.surface(1).gamma_multiply(0.94));
        crate::materials::panel(&painter, &glass, rect, self.theme.radii().component("card"), "glass-thick", false);
        let today = Local::now().date_naive();
        let base = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).expect("first of month");
        let first = if self.month_offset >= 0 {
            let mut date = base;
            for _ in 0..self.month_offset {
                date = date.with_month(date.month() + 1).or_else(|| NaiveDate::from_ymd_opt(date.year() + 1, 1, 1)).expect("next month");
            }
            date
        } else {
            let mut date = base;
            for _ in 0..(-self.month_offset) {
                date = date.with_month(date.month() - 1).or_else(|| NaiveDate::from_ymd_opt(date.year() - 1, 12, 1)).expect("previous month");
            }
            date
        };
        painter.text(
            Pos2::new(rect.left() + 18.0, rect.top() + 14.0),
            Align2::LEFT_TOP,
            first.format("%B %Y").to_string(),
            ty.medium(ty.body),
            self.theme.colors.text_primary(),
        );
        for (slot, delta) in [(0usize, -1), (1usize, 1)] {
            let button = Rect::from_center_size(Pos2::new(rect.right() - 58.0 + slot as f32 * 30.0, rect.top() + 26.0), Vec2::splat(24.0));
            let resp = ui.interact(button, egui::Id::new(("month", slot)), Sense::click());
            if resp.hovered() {
                painter.rect_filled(button, self.theme.radii().component("control"), self.theme.colors.surface(3));
            }
            let label = if delta < 0 { "<" } else { ">" };
            painter.text(button.center(), Align2::CENTER_CENTER, label, ty.regular(ty.caption), self.theme.colors.text_secondary());
            if widgets::activated(ui.ctx(), &resp, false) {
                cmds.push(Cmd::MonthStep(delta));
            }
        }
        let weekdays = ["M", "T", "W", "T", "F", "S", "S"];
        let x0 = rect.left() + 20.0;
        let y0 = rect.top() + 58.0;
        let cell_w = (rect.width() - 40.0) / 7.0;
        for (slot, day) in weekdays.iter().enumerate() {
            painter.text(
                Pos2::new(x0 + slot as f32 * cell_w + cell_w / 2.0, y0),
                Align2::CENTER_TOP,
                *day,
                ty.regular(ty.caption),
                self.theme.colors.text_tertiary(),
            );
        }
        let offset = first.weekday().num_days_from_monday() as i32;
        let days = if first.month() == 12 { 31 } else { (NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1).expect("next") - first).num_days() as u32 };
        for day in 1..=days {
            let slot = offset + day as i32 - 1;
            let col = (slot % 7) as f32;
            let row = (slot / 7) as f32;
            let center = Pos2::new(x0 + col * cell_w + cell_w / 2.0, y0 + 26.0 + row * 30.0 + 10.0);
            let cell = Rect::from_center_size(center, Vec2::splat(26.0));
            let resp = ui.interact(cell, egui::Id::new(("day", day)), Sense::click());
            let is_today = today.year() == first.year() && today.month() == first.month() && today.day() == day;
            let selected = self.selected_day == Some(day);
            if selected || (resp.hovered() && !is_today) {
                painter.circle_filled(center, 12.0, self.theme.colors.surface(3));
            }
            if is_today {
                painter.circle_filled(center, 12.0, self.theme.colors.accent());
            }
            painter.text(
                center,
                Align2::CENTER_CENTER,
                day.to_string(),
                ty.regular(ty.caption),
                if is_today { self.theme.colors.surface(0) } else { self.theme.colors.text_secondary() },
            );
            if resp.clicked() {
                cmds.push(Cmd::SelectDay(day));
            }
        }
        let detail = match self.selected_day {
            Some(day) => format!("Selected {} {}", first.format("%B"), day),
            None => "No events today".to_string(),
        };
        painter.text(
            Pos2::new(rect.left() + 18.0, rect.bottom() - 18.0),
            Align2::LEFT_BOTTOM,
            detail,
            ty.regular(ty.caption),
            self.theme.colors.text_tertiary(),
        );
    }

    fn switcher_overlay(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        let Some(selected) = self.switcher else { return };
        let open: Vec<WindowId> = self.windows.iter().filter(|w| w.open && w.workspace == self.workspace).map(|w| w.id).collect();
        if open.is_empty() {
            return;
        }
        let painter = ui.painter().clone();
        let tile_w = 116.0;
        let width = open.len() as f32 * tile_w + 32.0;
        let rect = Rect::from_center_size(screen.center(), Vec2::new(width.min(screen.width() - 80.0), 148.0));
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: 1.0,
        };
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(104));
        painter.rect_filled(rect, self.theme.radii().component("card"), self.theme.colors.surface(0).gamma_multiply(0.98));
        crate::materials::panel(&painter, &glass, rect, self.theme.radii().component("card"), "glass-thick", true);
        for (index, id) in open.iter().enumerate() {
            let tile = Rect::from_center_size(
                Pos2::new(rect.left() + 16.0 + tile_w * (index as f32 + 0.5), rect.center().y),
                Vec2::new(tile_w - 10.0, 104.0),
            );
            if index == selected {
                painter.rect_filled(tile, self.theme.radii().component("control"), self.theme.colors.surface(3));
                painter.rect_stroke(tile, self.theme.radii().component("control"), Stroke::new(1.0, self.theme.colors.accent()));
            }
            widgets::icon(&painter, Rect::from_center_size(Pos2::new(tile.center().x, tile.top() + 38.0), Vec2::splat(24.0)), match id {
                WindowId::Files => Icon::Files,
                WindowId::FilesTab => Icon::Files,
                WindowId::Monitor => Icon::Monitor,
                WindowId::Settings => Icon::Settings,
                WindowId::Assistant => Icon::Aether,
                WindowId::Store => Icon::Store,
                WindowId::Recovery => Icon::Shield,
                WindowId::Hardware => Icon::Chip,
                WindowId::Power => Icon::Bolt,
                WindowId::Connect => Icon::Network,
                WindowId::Network => Icon::Network,
                WindowId::DisplayAudio => Icon::Monitor,
                WindowId::Dev => Icon::Code,
                WindowId::Gaming => Icon::Gamepad,
                WindowId::Browser => Icon::Globe,
                WindowId::Hub => Icon::Grid,
                WindowId::Weather => Icon::Sun,
                WindowId::Trash => Icon::Trash,
                WindowId::Tasky => Icon::Tasks,
                WindowId::Calendar => Icon::Calendar,
                WindowId::Spaces => Icon::Grid,
                WindowId::Skills => Icon::Aether,
                WindowId::Organization => Icon::Network,
                WindowId::Builder => Icon::Chip,
                WindowId::Terminal => Icon::Code,
                WindowId::Timeline => Icon::Refresh,
            }, self.theme.colors.text_primary());
            painter.text(
                Pos2::new(tile.center().x, tile.bottom() - 16.0),
                Align2::CENTER_BOTTOM,
                id.title(),
                ty.regular(ty.caption),
                self.theme.colors.text_secondary(),
            );
            let resp = ui.interact(tile, egui::Id::new(("switch", index)), Sense::click());
            if resp.clicked() {
                self.switcher = Some(index);
                cmds.push(Cmd::SwitcherCommit);
            }
        }
    }

    fn volume_overlay(&mut self, ui: &mut Ui, screen: Rect, ty: &Type) {
        let Some((kind, at)) = self.osd else { return };
        let elapsed = at.elapsed().as_secs_f32();
        if elapsed > 1.1 {
            return;
        }
        let alpha = if self.reduced_motion {
            1.0
        } else {
            ((1.1 - elapsed) / 0.3).clamp(0.0, 1.0) * (elapsed / 0.08).clamp(0.0, 1.0)
        };
        let painter = ui.painter().clone();
        let rect = Rect::from_center_size(
            Pos2::new(screen.center().x, screen.bottom() - 118.0),
            Vec2::new(260.0, 52.0),
        );
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: alpha,
        };
        crate::materials::panel(&painter, &glass, rect, self.theme.radii().component("card"), "glass-regular", false);
        let (label, value, icon) = match kind {
            OsdKind::Volume => ("Volume", self.volume, Icon::ControlCenter),
            OsdKind::Brightness => ("Brightness", self.brightness, Icon::Sun),
        };
        widgets::icon(&painter, Rect::from_center_size(Pos2::new(rect.left() + 26.0, rect.center().y), Vec2::splat(16.0)), icon, self.theme.colors.text_primary());
        let track = Rect::from_min_size(Pos2::new(rect.left() + 48.0, rect.center().y - 2.0), Vec2::new(rect.width() - 96.0, 4.0));
        painter.rect_filled(track, 2.0, self.theme.colors.surface(3));
        painter.rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * value, 4.0)), 2.0, self.theme.colors.accent());
        painter.text(
            Pos2::new(rect.right() - 16.0, rect.center().y),
            Align2::RIGHT_CENTER,
            format!("{}%", (value * 100.0).round() as i32),
            ty.regular(ty.caption),
            self.theme.colors.text_secondary(),
        );
        let _ = label;
    }

    fn lock_screen(&mut self, ctx: &egui::Context, screen: Rect, ty: &Type, backdrop: &egui::TextureHandle, cmds: &mut Vec<Cmd>) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(self.theme.colors.surface(0)))
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                let painter = ui.painter().clone();
                painter.image(backdrop.id(), screen, crate::desktop_settings::cover_uv(backdrop.size(), screen), Color32::WHITE);
                painter.rect_filled(screen, 0.0, Color32::from_black_alpha(64));
                let now = chrono::Local::now();
                painter.text(
                    Pos2::new(screen.left() + 40.0, screen.top() + 28.0),
                    Align2::LEFT_TOP,
                    "AETHEROS",
                    ty.semibold(ty.section),
                    self.theme.colors.text_secondary(),
                );
                painter.text(
                    Pos2::new(screen.center().x, screen.center().y - 60.0),
                    Align2::CENTER_CENTER,
                    now.format("%H:%M").to_string(),
                    ty.regular(72.0),
                    self.theme.colors.text_primary(),
                );
                painter.text(
                    Pos2::new(screen.center().x, screen.center().y + 14.0),
                    Align2::CENTER_CENTER,
                    now.format("%A, %-d %B").to_string(),
                    ty.regular(ty.body),
                    self.theme.colors.text_secondary(),
                );
                widgets::icon(
                    &painter,
                    Rect::from_center_size(Pos2::new(screen.center().x, screen.center().y + 82.0), Vec2::splat(18.0)),
                    Icon::Lock,
                    self.theme.colors.text_tertiary(),
                );
                if self.lock_no_password {
                    painter.text(
                        Pos2::new(screen.center().x, screen.center().y + 118.0),
                        Align2::CENTER_CENTER,
                        "This account has no password yet. Set one in Settings to protect it.",
                        ty.regular(ty.caption),
                        self.theme.colors.text_tertiary(),
                    );
                    let button = Rect::from_center_size(Pos2::new(screen.center().x, screen.center().y + 156.0), Vec2::new(160.0, 38.0));
                    let response = widgets::button_in(ui, &self.theme, ty, &mut self.focus, button, "Unlock", widgets::ButtonKind::Primary);
                    if response.clicked() || ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                        cmds.push(Cmd::UnlockWithoutPassword);
                    }
                    return;
                }
                painter.text(
                    Pos2::new(screen.center().x, screen.center().y + 118.0),
                    Align2::CENTER_CENTER,
                    "Account password",
                    ty.regular(ty.caption),
                    self.theme.colors.text_tertiary(),
                );
                let field = Rect::from_center_size(
                    Pos2::new(screen.center().x, screen.center().y + 152.0),
                    Vec2::new(300.0, 38.0),
                );
                painter.rect_filled(field, self.theme.radii().component("control"), self.theme.colors.surface(2));
                painter.rect_stroke(
                    field,
                    self.theme.radii().component("control"),
                    Stroke::new(1.0, self.theme.colors.border_subtle()),
                );
                let response = ui.put(
                    field.shrink2(Vec2::new(10.0, 6.0)),
                    egui::TextEdit::singleline(&mut self.lock_password)
                        .password(true)
                        .hint_text("Password")
                        .font(ty.regular(ty.body))
                        .text_color(self.theme.colors.text_primary())
                        .frame(false),
                );
                if self.lock_focus {
                    response.request_focus();
                    self.lock_focus = false;
                }
                if let Some(seconds) = self.lock_attempts.remaining(std::time::Instant::now()) {
                    painter.text(
                        Pos2::new(screen.center().x, screen.center().y + 190.0),
                        Align2::CENTER_CENTER,
                        format!("Too many attempts. Try again in {seconds} s."),
                        ty.regular(ty.caption),
                        self.theme.colors.danger(),
                    );
                } else if let Some(error) = &self.lock_error {
                    painter.text(
                        Pos2::new(screen.center().x, screen.center().y + 190.0),
                        Align2::CENTER_CENTER,
                        error,
                        ty.regular(ty.caption),
                        self.theme.colors.danger(),
                    );
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !self.lock_password.is_empty() {
                    cmds.push(Cmd::TryUnlock);
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.lock_password.clear();
                    self.lock_error = None;
                }
            });
    }

    /// Lock, sign out, restart or shut down. Escape or a click outside closes it.
    fn draw_power_menu(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        let painter = ui.painter().clone();
        painter.rect_filled(screen, 0.0, Color32::from_black_alpha(110));
        let card = Rect::from_center_size(screen.center(), Vec2::new(420.0_f32.min(screen.width() - 32.0), 200.0));
        let outside = ui.interact(screen, egui::Id::new("power-menu-backdrop"), Sense::click());
        let radius = self.theme.radii().component("card");
        painter.rect_filled(card, radius, self.theme.colors.surface(1));
        painter.rect_stroke(card, radius, Stroke::new(1.0, self.theme.colors.border_subtle()));
        painter.text(Pos2::new(card.left() + 24.0, card.top() + 24.0), Align2::LEFT_TOP, "Power", ty.semibold(ty.heading), self.theme.colors.text_primary());
        let actions: [(&str, &'static str, Icon); 4] = [("Lock", "lock", Icon::Lock), ("Sign out", "signout", Icon::Pointer), ("Restart", "restart", Icon::Refresh), ("Shut down", "shutdown", Icon::Bolt)];
        let gap = 10.0;
        let w = (card.width() - 48.0 - gap * 3.0) / 4.0;
        let mut chosen = None;
        for (i, (label, key, icon)) in actions.iter().enumerate() {
            let tile = Rect::from_min_size(Pos2::new(card.left() + 24.0 + i as f32 * (w + gap), card.top() + 72.0), Vec2::new(w, 84.0));
            let response = ui.interact(tile, egui::Id::new(("power-menu", *key)), Sense::click());
            let focused = self.focus.register(response.id, tile);
            let fill = if response.hovered() { self.theme.colors.surface(3) } else { self.theme.colors.surface(2) };
            painter.rect_filled(tile, self.theme.radii().component("control"), fill);
            widgets::icon(&painter, Rect::from_center_size(Pos2::new(tile.center().x, tile.top() + 30.0), Vec2::splat(20.0)), *icon, self.theme.colors.text_primary());
            painter.text(Pos2::new(tile.center().x, tile.bottom() - 18.0), Align2::CENTER_CENTER, *label, ty.medium(ty.caption), self.theme.colors.text_primary());
            if focused {
                widgets::focus_ring(&painter, &self.theme, tile);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                chosen = Some(*key);
            }
        }
        if let Some(key) = chosen {
            cmds.push(Cmd::Power(key));
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) || (outside.clicked() && !card.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default())) {
            self.power_menu = false;
        }
    }

    /// Thin reference top bar: brand on the left, status on the right.
    /// Everything else stays reachable: the brand opens the account and session
    /// menu, the clock opens the calendar, and the system pill carries night
    /// light, notifications and Control Center.
    fn panel(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        let painter = ui.painter().clone();
        let rect = Rect::from_min_size(screen.min, Vec2::new(screen.width(), self.panel_height()));
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: 1.0,
        };
        // Deep translucent strip, quieter than the glass cards below it.
        painter.rect_filled(rect, 0.0, self.theme.colors.surface(0).gamma_multiply(0.58));
        crate::materials::panel(&painter, &glass, rect, 0.0, "glass-regular", false);
        painter.line_segment(
            [Pos2::new(rect.left(), rect.bottom() - 1.0), Pos2::new(rect.right(), rect.bottom() - 1.0)],
            Stroke::new(1.0, self.theme.colors.border_subtle().gamma_multiply(0.65)),
        );

        let now = chrono::Local::now();
        let clock_text = if self.prefs.panel_seconds {
            now.format("%a, %-d %b %H:%M:%S").to_string()
        } else {
            now.format("%a, %-d %b %H:%M").to_string()
        };
        let clock_font = ty.regular(ty.meta);
        let text_width = painter
            .layout_no_wrap(clock_text.clone(), clock_font.clone(), self.theme.colors.text_primary())
            .size()
            .x
            .max(96.0);
        let clock_w = text_width + 16.0;
        // Always reserve the battery slot so the status group keeps the
        // reference rhythm; a machine without one shows it muted.
        let cluster_width = 8.0 + 34.0 + 2.0 + 34.0 + 2.0 + 34.0 + 2.0 + clock_w + 6.0;
        let layout = crate::redesign::panel_layout(screen, cluster_width);

        // Left: glowing mark and wordmark. Click opens the account/session menu.
        let brand_resp = ui.interact(layout.brand.expand(self.hit_pad()), egui::Id::new("panel-brand"), Sense::click());
        let brand_focused = self.focus.register(brand_resp.id, layout.brand);
        if brand_resp.hovered() || self.user_menu.open {
            painter.rect_filled(layout.brand, self.theme.radii().component("control"), self.theme.colors.surface(3).gamma_multiply(0.50));
        }
        let mark = Rect::from_center_size(Pos2::new(layout.brand.left() + 16.0, layout.brand.center().y), Vec2::new(20.0, 18.0));
        widgets::brand_mark(&painter, mark, &self.theme);
        painter.text(
            Pos2::new(mark.right() + 9.0, layout.brand.center().y),
            Align2::LEFT_CENTER,
            "AetherOS",
            ty.semibold(ty.body),
            self.theme.colors.text_primary(),
        );
        self.focus.describe(
            &brand_resp,
            layout.brand,
            crate::a11y_tree::Role::Button,
            "AetherOS account and session menu",
            None,
            Some("panel.menu"),
            crate::a11y_tree::States { expanded: self.user_menu.open, ..Default::default() },
        );
        if brand_focused {
            widgets::focus_ring(&painter, &self.theme, layout.brand);
        }
        if widgets::activated(ui.ctx(), &brand_resp, brand_focused) {
            cmds.push(Cmd::AccountToggleMenu);
        }
        widgets::tooltip(ui, &brand_resp, "Account, display and session", &self.theme, ty, &self.materials, self.glass_options());

        // Right: Wi-Fi, volume, battery, then date and time. Nothing else.
        let cy = layout.cluster.center().y;
        let control_radius = self.theme.radii().component("control");
        let mut cursor = layout.cluster.left() + 8.0;

        let wifi = Rect::from_center_size(Pos2::new(cursor + 17.0, cy), Vec2::new(34.0, 34.0));
        cursor = wifi.right() + 2.0;
        let network = self.monitor.network_label();
        let net_up = self.monitor.network_up();
        let net_tip = if net_up {
            if network.is_empty() { "Connected".to_string() } else { format!("Connected: {network}") }
        } else {
            "Not connected".to_string()
        };
        let nresp = ui.interact(wifi.expand(self.hit_pad()), egui::Id::new("panel-network"), Sense::click());
        let nfocused = self.focus.register(nresp.id, wifi);
        if nresp.hovered() {
            painter.rect_filled(wifi, control_radius, self.theme.colors.surface(3).gamma_multiply(0.70));
        }
        widgets::icon(
            &painter,
            Rect::from_center_size(wifi.center(), Vec2::splat(18.0)),
            Icon::Wifi,
            if net_up { self.theme.colors.text_primary() } else { self.theme.colors.text_tertiary() },
        );
        self.focus.describe(&nresp, wifi, crate::a11y_tree::Role::Button, "Network", Some(&net_tip), Some("panel.network"), crate::a11y_tree::States::default());
        if nfocused {
            widgets::focus_ring(&painter, &self.theme, wifi);
        }
        if widgets::activated(ui.ctx(), &nresp, nfocused) {
            cmds.push(Cmd::Open(WindowId::Network));
        }
        widgets::tooltip(ui, &nresp, &net_tip, &self.theme, ty, &self.materials, self.glass_options());

        let vol = Rect::from_center_size(Pos2::new(cursor + 17.0, cy), Vec2::new(34.0, 34.0));
        cursor = vol.right() + 2.0;
        let volume_tip = if let Some(error) = &self.audio.error {
            format!("Sound unavailable: {error}")
        } else if self.audio.muted {
            "Sound muted".to_string()
        } else {
            format!("Volume {:.0}%", self.volume * 100.0)
        };
        let vresp = ui.interact(vol.expand(self.hit_pad()), egui::Id::new("panel-volume"), Sense::click());
        let vfocused = self.focus.register(vresp.id, vol);
        if vresp.hovered() {
            painter.rect_filled(vol, control_radius, self.theme.colors.surface(3).gamma_multiply(0.70));
        }
        widgets::icon(
            &painter,
            Rect::from_center_size(vol.center(), Vec2::splat(18.0)),
            Icon::Volume,
            if self.audio.muted { self.theme.colors.text_tertiary() } else { self.theme.colors.text_primary() },
        );
        if self.audio.muted {
            let slash = Rect::from_center_size(vol.center(), Vec2::new(20.0, 20.0));
            painter.line_segment([slash.left_bottom(), slash.right_top()], Stroke::new(1.5, self.theme.colors.text_tertiary()));
        }
        self.focus.describe(&vresp, vol, crate::a11y_tree::Role::Button, "Volume", Some(&volume_tip), Some("panel.volume"), crate::a11y_tree::States::default());
        if vfocused {
            widgets::focus_ring(&painter, &self.theme, vol);
        }
        if widgets::activated(ui.ctx(), &vresp, vfocused) {
            cmds.push(Cmd::Open(WindowId::DisplayAudio));
        }
        widgets::tooltip(ui, &vresp, &volume_tip, &self.theme, ty, &self.materials, self.glass_options());

        let battery = Rect::from_center_size(Pos2::new(cursor + 17.0, cy), Vec2::new(34.0, 34.0));
        let has_battery = self.power.battery.present;
        let percent = self.power.battery.percent.unwrap_or(0.0);
        let charging = matches!(self.power.battery.state, Some(crate::power::ChargeState::Charging) | Some(crate::power::ChargeState::Full));
        let battery_tip = if has_battery {
            format!("Battery {percent:.0}%{}", if charging { ", charging" } else { "" })
        } else {
            "No battery".to_string()
        };
        let bresp = ui.interact(battery.expand(self.hit_pad()), egui::Id::new("panel-battery"), Sense::click());
        let bfocused = self.focus.register(bresp.id, battery);
        if bresp.hovered() {
            painter.rect_filled(battery, control_radius, self.theme.colors.surface(3).gamma_multiply(0.70));
        }
        let battery_color = if !has_battery {
            self.theme.colors.text_tertiary()
        } else if percent <= 15.0 && !charging {
            self.theme.colors.warning()
        } else {
            self.theme.colors.text_primary()
        };
        widgets::icon(&painter, Rect::from_center_size(battery.center(), Vec2::splat(18.0)), Icon::Battery, battery_color);
        self.focus.describe(&bresp, battery, crate::a11y_tree::Role::Button, "Battery", Some(&battery_tip), Some("panel.battery"), crate::a11y_tree::States::default());
        if bfocused {
            widgets::focus_ring(&painter, &self.theme, battery);
        }
        if widgets::activated(ui.ctx(), &bresp, bfocused) {
            cmds.push(Cmd::Open(WindowId::Power));
        }
        widgets::tooltip(ui, &bresp, &battery_tip, &self.theme, ty, &self.materials, self.glass_options());

        let clock_rect = Rect::from_min_max(
            Pos2::new(layout.cluster.right() - 6.0 - clock_w, cy - 16.0),
            Pos2::new(layout.cluster.right() - 6.0, cy + 16.0),
        );
        let cresp = ui.interact(clock_rect.expand(self.hit_pad()), egui::Id::new("panel-clock"), Sense::click());
        let cfocused = self.focus.register(cresp.id, clock_rect);
        if cresp.hovered() || self.calendar_open {
            painter.rect_filled(clock_rect, control_radius, self.theme.colors.surface(3).gamma_multiply(0.62));
        }
        let clock_color = if cresp.hovered() { self.theme.colors.text_primary() } else { self.theme.colors.text_primary().gamma_multiply(0.90) };
        painter.text(Pos2::new(clock_rect.right() - 8.0, cy), Align2::RIGHT_CENTER, &clock_text, clock_font, clock_color);
        self.focus.describe(
            &cresp,
            clock_rect,
            crate::a11y_tree::Role::Button,
            "Calendar",
            Some(&clock_text),
            Some("panel.calendar"),
            crate::a11y_tree::States { expanded: self.calendar_open, ..Default::default() },
        );
        if cfocused {
            widgets::focus_ring(&painter, &self.theme, clock_rect);
        }
        if widgets::activated(ui.ctx(), &cresp, cfocused) {
            cmds.push(Cmd::ToggleCalendar(!self.calendar_open));
        }
        widgets::tooltip(ui, &cresp, "Calendar", &self.theme, ty, &self.materials, self.glass_options());
    }

    /// Small bottom-right glass pill from the reference: moon (night light),
    /// bell (notifications) and upward chevron (Control Center). Each control
    /// keeps its existing command.
    fn quick_cluster(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        let painter = ui.painter().clone();
        let (dock_rect, _) = self.dock_layout(screen);
        let dock_right = self.dock_position == DockPosition::Right;
        let taskbar_bottom = self.dock_style == DockStyle::Taskbar && self.dock_position == DockPosition::Bottom;
        let rect = crate::redesign::quick_cluster_rect(screen, dock_rect, dock_right, taskbar_bottom);
        let radius = (self.theme.radii().component("window") + 10.0).min(rect.height() * 0.5);
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: 1.0,
        };
        crate::materials::shadow(&painter, rect, radius, self.theme.mode == Mode::Light);
        crate::materials::panel(&painter, &glass, rect, radius, "glass-regular", false);

        let unread = self.notices.unread();
        let buttons: [(&str, Icon, bool, &str, Cmd); 3] = [
            ("quick-night", Icon::Moon, self.night_light, "Night light", Cmd::ToggleNightLight),
            ("quick-bell", Icon::Bell, self.notif_open, "Notifications", Cmd::ToggleNotifications(!self.notif_open)),
            ("quick-control", Icon::ChevronUp, self.control_open, "Control Center", Cmd::OpenControl(!self.control_open)),
        ];
        let slot = 36.0;
        let gap = 2.0;
        let start = rect.center().x - (3.0 * slot + 2.0 * gap) / 2.0;
        for (index, (key, icon, active, tip, cmd)) in buttons.into_iter().enumerate() {
            let center = Pos2::new(start + slot / 2.0 + index as f32 * (slot + gap), rect.center().y);
            let hit = Rect::from_center_size(center, Vec2::splat(slot));
            let response = ui.interact(hit.expand(self.hit_pad()), egui::Id::new(key), Sense::click());
            let focused = self.focus.register(response.id, hit);
            if response.hovered() || active {
                let fill = if active { self.theme.colors.accent().gamma_multiply(0.20) } else { self.theme.colors.surface(3).gamma_multiply(0.75) };
                painter.rect_filled(hit, self.theme.radii().component("control"), fill);
            }
            let color = if active { self.theme.colors.accent() } else { self.theme.colors.text_secondary() };
            widgets::icon(&painter, Rect::from_center_size(hit.center(), Vec2::splat(18.0)), icon, color);
            if index == 1 && unread > 0 {
                let badge = Pos2::new(hit.right() - 3.0, hit.top() + 4.0);
                let text = if unread > 9 { "9+".to_string() } else { unread.to_string() };
                let width = if unread > 9 { 16.0 } else { 13.0 };
                let pill = Rect::from_center_size(badge, Vec2::new(width, 13.0));
                painter.rect_filled(pill, 6.5, self.theme.colors.accent());
                painter.text(badge, Align2::CENTER_CENTER, text, ty.semibold(8.5), self.theme.colors.on_accent());
            }
            if focused {
                widgets::focus_ring(&painter, &self.theme, hit);
            }
            if widgets::activated(ui.ctx(), &response, focused) {
                cmds.push(cmd);
            }
            widgets::tooltip(ui, &response, tip, &self.theme, ty, &self.materials, self.glass_options());
        }
    }

    fn windows_layer(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        let glass_opts = self.glass_options();
        let panel = self.panel_height();
        if self.tiling {
            self.arrange_tiles();
        }
        let ws_alpha = if self.reduced_motion { 1.0 } else { (1.0 - self.workspace_anim).clamp(0.0, 1.0) };
        let dx = if self.reduced_motion { 0.0 } else { screen.width() * 0.03 * self.workspace_anim };
        let ghost_painter = ui.painter().clone();
        for (ghost, at) in &self.closing {
            let fade = 1.0 - (at.elapsed().as_secs_f32() / 0.16).clamp(0.0, 1.0);
            let shrink = 0.02 * (1.0 - fade);
            let rect = ghost.shrink(ghost.width() * shrink * 0.5);
            ghost_painter.rect_filled(rect, self.theme.radii().component("window"), self.theme.colors.surface(0).gamma_multiply(fade * 0.5));
            ghost_painter.rect_stroke(rect, self.theme.radii().component("window"), Stroke::new(1.0, self.theme.colors.border_subtle().gamma_multiply(fade)));
        }
        let mut ordered: Vec<usize> = (0..self.windows.len()).filter(|i| self.windows[*i].open && !self.windows[*i].minimized && self.windows[*i].workspace == self.workspace).collect();
        ordered.sort_by_key(|i| self.windows[*i].z);
        for index in ordered {
            if self.windows[index].anim < 1.0 {
                self.windows[index].anim = (self.windows[index].anim + if self.reduced_motion { 1.0 } else { 0.20 }).min(1.0);
                ui.ctx().request_repaint();
            }
            let anim = self.windows[index].anim;
            let alpha = anim * ws_alpha;
            let id = self.windows[index].id;
            if self.windows[index].maximized {
                self.windows[index].rect = Rect::from_min_size(
                    Pos2::new(8.0, self.top_inset() + 8.0),
                    Vec2::new(screen.width() - 16.0, screen.height() - self.top_inset() - 24.0),
                );
            }
            let rect = self.windows[index].rect.translate(Vec2::new(dx, 0.0));
            let hit = ui.interact(rect, egui::Id::new(("window-hit", id)), Sense::click());
            if hit.clicked() {
                cmds.push(Cmd::Focus(id));
            }
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(alpha);
            let radius = self.theme.radii().component("window");
            let active = self.active == Some(id);
            crate::materials::shadow(&painter, rect, radius, self.theme.mode == Mode::Light);
            painter.rect_filled(rect, radius, self.theme.colors.surface(0));
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(
                    if active { 1.4 } else { 1.0 },
                    if active { self.theme.colors.accent().gamma_multiply(0.55) } else { self.theme.colors.border_subtle() },
                ),
            );
            let glass = crate::materials::GlassContext {
                theme: &self.theme,
                materials: &self.materials,
                mode: self.glass_mode,
                reduce_transparency: self.reduce_transparency,
                high_contrast: self.high_contrast,
                appear: 1.0,
            };

            let title_h = 44.0;
            let window_title = self.title_of(id);
            let window_state = if self.windows[index].minimized { "minimized" } else if self.active == Some(id) { "focused" } else { "open" };
            self.focus.describe(
                &hit,
                rect,
                crate::a11y_tree::Role::Window,
                &window_title,
                Some(window_state),
                Some(&format!("focus:{}", id.key())),
                crate::a11y_tree::States { focused: self.active == Some(id), ..Default::default() },
            );
            let title = Rect::from_min_size(rect.min, Vec2::new(rect.width(), title_h));
            let style = glass.style("glass-regular");
            crate::materials::paint(&painter, title, radius, &style);
            let body_edge = Rect::from_min_size(Pos2::new(title.left(), title.bottom() - radius), Vec2::new(title.width(), radius));
            painter.rect_filled(body_edge, 0.0, self.theme.colors.surface(0));
            painter.line_segment([title.left_bottom(), title.right_bottom()], Stroke::new(1.0, self.theme.colors.border_subtle()));
            // Window actions are laid out before the title so the title text can
            // be measured against their left edge and never run under them.
            let size = 28.0;
            let gap = 4.0;
            let close = Rect::from_center_size(Pos2::new(title.right() - 18.0 - size / 2.0, title.center().y), Vec2::splat(size));
            let maximize = Rect::from_center_size(Pos2::new(close.left() - gap - size / 2.0, title.center().y), Vec2::splat(size));
            let app_glyph = crate::screens::launcher::shell_icon(id);
            let title_tile = Rect::from_center_size(Pos2::new(rect.left() + 22.0, title.center().y), Vec2::splat(20.0));
            widgets::app_tile(&painter, &self.theme, title_tile, app_glyph, id.key(), self.theme.radii().component("control"), 12.0);
            let title_font = ty.medium(self.theme.typ().window_title * self.text_scale);
            let title_avail = (maximize.left() - 10.0 - (rect.left() + 42.0)).max(40.0);
            let title_shown = widgets::ellipsis(&painter, &window_title, title_font.clone(), title_avail);
            painter.text(
                Pos2::new(rect.left() + 42.0, title.center().y),
                Align2::LEFT_CENTER,
                title_shown,
                title_font,
                self.theme.colors.text_primary(),
            );
            if active {
                painter.line_segment(
                    [Pos2::new(rect.left() + 14.0, title.top() + 1.0), Pos2::new(rect.left() + 14.0 + 28.0, title.top() + 1.0)],
                    Stroke::new(2.0, self.theme.colors.accent()),
                );
            }

            // Window actions.
            for (slot, (r, glyph, cmd, label)) in [
                (0usize, (maximize, Icon::Window, Cmd::WindowMaximize(id), "Maximize")),
                (1usize, (close, Icon::Close, Cmd::Close(id), "Close")),
            ] {
                let response = ui.interact(r, egui::Id::new(("action", id, slot)), Sense::click());
                let focused = self.focus.register(response.id, r);
                let action = if slot == 1 { "window.close" } else { "window.maximize" };
                self.focus.describe(&response, r, crate::a11y_tree::Role::Button, label, None, Some(action), crate::a11y_tree::States::default());
                if response.hovered() {
                    let hover_fill = if slot == 1 {
                        self.theme.colors.warning().gamma_multiply(0.22)
                    } else {
                        self.theme.colors.surface(3)
                    };
                    painter.rect_filled(r, self.theme.radii().component("control"), hover_fill);
                }
                if focused {
                    widgets::focus_ring(&painter, &self.theme, r);
                }
                let glyph_color = if response.hovered() && slot == 1 {
                    self.theme.colors.warning()
                } else if response.hovered() {
                    self.theme.colors.text_primary()
                } else {
                    self.theme.colors.text_secondary()
                };
                widgets::icon(&painter, Rect::from_center_size(r.center(), Vec2::splat(14.0)), glyph, glyph_color);
                if widgets::activated(ui.ctx(), &response, focused) {
                    cmds.push(cmd);
                }
                response.on_hover_text_at_pointer(label);
            }

            let drag_area = Rect::from_min_max(title.min, Pos2::new(maximize.left() - 8.0, title.bottom()));
            let drag = ui.interact(drag_area, egui::Id::new(("title-drag", id)), Sense::drag());
            if drag.dragged() {
                cmds.push(Cmd::WindowDrag(id, drag.drag_delta()));
            }
            if drag.double_clicked() {
                cmds.push(Cmd::WindowMaximize(id));
            }
            if drag.drag_stopped() {
                if let Some(pos) = ui.ctx().pointer_latest_pos() {
                    let zone = if pos.y <= self.panel_height() + 12.0 {
                        Some(2)
                    } else if pos.x <= 18.0 {
                        Some(0)
                    } else if pos.x >= screen.right() - 18.0 {
                        Some(1)
                    } else {
                        None
                    };
                    if let Some(zone) = zone {
                        cmds.push(Cmd::SnapWindow(id, zone));
                    }
                }
            }

            let body = Rect::from_min_max(Pos2::new(rect.left(), rect.top() + title_h), rect.max);
            let tokens_path = self.relative_tokens_path();
            let wallpaper_thumbs = if id == WindowId::Settings && self.settings.section == 0 { self.wallpaper_thumbs(ui.ctx()) } else { [None; 3] };
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body), |body_ui| {
                body_ui.set_clip_rect(body);
                body_ui.set_opacity(alpha);
                body_ui.set_width(body.width());
                match id {
                    WindowId::Files => crate::screens::files::draw(&mut self.files, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::FilesTab => crate::screens::files::draw(&mut self.files, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::Settings => {
                        let _ = &tokens_path;
                        let view = crate::screens::settings::View {
                            theme: &self.theme,
                            ty,
                            prefs: &self.prefs,
                            text_scale: self.a11y.settings.text_scale,
                            effective_scale: if self.output_scaled { self.effective_scale() } else { self.pixels_per_point },
                            auto_scale: self.auto_scale,
                            output_scaled: self.output_scaled,
                            outputs: &self.outputs,
                            compositor: self.compositor,
                            glass: self.glass_mode,
                            reduce_transparency: self.reduce_transparency,
                            high_contrast: self.high_contrast,
                            reduced_motion: self.reduced_motion,
                            night_light: self.night_light,
                            dock_position: self.dock_position,
                            dock_style: self.dock_style,
                            dock_size: self.dock_size,
                            wallpaper: self.wallpaper,
                            wallpaper_thumbs,
                            show_shortcuts: self.show_shortcuts,
                            clock_widget: self.widgets.items().iter().any(|w| w.kind == crate::widgets_system::WidgetKind::Clock),
                            system_widget: self.widgets.items().iter().any(|w| w.kind == crate::widgets_system::WidgetKind::Monitor),
                            calendar_widget: self.widgets.items().iter().any(|w| w.kind == crate::widgets_system::WidgetKind::Calendar),
                            a11y: &self.a11y.settings,
                            integration: &self.integration,
                            power_profile: self.power.profile,
                            battery: if self.power.battery.present { self.power.battery.percent } else { None },
                            volume: if self.audio.error.is_none() || cfg!(not(target_os = "linux")) { Some((self.volume, self.audio.muted)) } else { None },
                            note: self.settings_note.as_ref(),
                            apps: self.apps.len(),
                            about: crate::screens::settings::about_rows(),
                        };
                        crate::screens::settings::draw(&mut self.settings, &view, body_ui, body, &mut self.focus, cmds)
                    }
                    WindowId::Monitor => {
                        let store_status = self.store.status_label();
                        crate::screens::monitor::draw(&mut self.monitor, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &store_status)
                    }
                    WindowId::Assistant => crate::screens::assistant::draw(&mut self.assistant, &self.theme, ty, body_ui, body, &mut self.focus, cmds),
                    WindowId::Store => crate::screens::store::draw(&mut self.store, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::Recovery => crate::screens::recovery::draw(&mut self.recovery, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::Hardware => crate::screens::hardware::draw(&mut self.hardware, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::Power => crate::screens::power::draw(&mut self.power, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::Connect => crate::screens::connect::draw(&mut self.connect, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::Network => crate::screens::network::draw(&mut self.network, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Weather => crate::screens::weather::draw(&mut self.weather, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Tasky => crate::screens::tasky::draw(&mut self.tasky, &mut self.tasky_ai, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Calendar => crate::screens::calendar::draw(&mut self.calendar, &mut self.calendar_view, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Trash => crate::screens::trash::draw(&mut self.trash_view, &self.files2.trash_dir, &self.theme, ty, body_ui, body, &mut self.focus, cmds),
                    WindowId::DisplayAudio => crate::screens::display_audio::draw(&mut self.display_audio, &self.theme, ty, body_ui, body, &mut self.focus, cmds),
                    WindowId::Dev => crate::screens::dev::draw(&mut self.dev, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Gaming => crate::screens::gaming::draw(&mut self.gaming, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Browser => {
                        // A late enable reads the session on the first frame
                        // that needs it; when it is already on this is a no-op.
                        if self.modules.is_on("app.browser") {
                            self.browser.ensure_state();
                        }
                        crate::screens::browser::draw(&mut self.browser, &self.theme, ty, body_ui, body, &mut self.focus)
                    }
                    WindowId::Spaces => crate::screens::spaces::draw(&mut self.spaces, &self.theme, ty, body_ui, body, &mut self.focus, cmds, &self.materials, glass_opts),
                    WindowId::Skills => crate::screens::skills::draw(&mut self.skills_flow, &self.theme, ty, body_ui, body, &mut self.focus, cmds),
                    WindowId::Organization => crate::screens::organization::draw(&mut self.organization, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Builder => crate::screens::builder::draw(&mut self.builder, &self.theme, ty, body_ui, body, &mut self.focus),
                    WindowId::Terminal => crate::screens::terminal::draw(&mut self.terminal, &self.theme, ty, body_ui, body, &mut self.focus, cmds),
                    WindowId::Timeline => crate::screens::timeline::draw(&mut self.timeline, &mut self.timeline_view, &self.theme, ty, body_ui, body, &mut self.focus, cmds),
                    WindowId::Hub => {
                        if crate::screens::hub::draw(self, body_ui, body, cmds) {
                            self.save_extras();
                        }
                    }
                }
            });

            let grip = Rect::from_min_size(Pos2::new(rect.right() - 18.0, rect.bottom() - 18.0), Vec2::splat(18.0));
            let grow = ui.interact(grip, egui::Id::new(("resize", id)), Sense::drag());
            if grow.dragged() {
                if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
                    let d = grow.drag_delta();
                    w.rect = Rect::from_min_size(
                        w.rect.min,
                        Vec2::new((w.rect.width() + d.x).max(560.0), (w.rect.height() + d.y).max(400.0)),
                    );
                    w.maximized = false;
                }
            }
        }
    }

    /// Dock order shared by the paint path and the hit geometry: the Apps
    /// launcher, every pinned app, then the desktop/window button after a
    /// divider. Pinned apps keep ids `("dock", index)`.
    fn dock_slots(&self, slot: f32, gap: f32, pad: f32) -> (usize, f32, f32) {
        let pins = self
            .dock_pinned
            .iter()
            .filter(|id| **id != WindowId::FilesTab)
            .count()
            .clamp(4, 7);
        let extra_divider = 14.0;
        let count = pins as f32 + 2.0;
        let length = pad * 2.0 + count * slot + (count - 1.0) * gap + extra_divider;
        (pins, length, extra_divider)
    }

    fn dock_along(&self, rect: Rect, vertical: bool, order: usize, pins: usize, slot: f32, gap: f32, pad: f32, divider: f32) -> f32 {
        let extra = if order >= pins + 1 { divider } else { 0.0 };
        let offset = pad + order as f32 * (slot + gap) + extra + slot / 2.0;
        if vertical {
            rect.top() + offset
        } else if self.dock_style == DockStyle::Taskbar {
            let content = pad * 2.0 + (pins as f32 + 2.0) * slot + (pins as f32 + 1.0) * gap + divider;
            rect.center().x - content / 2.0 + offset
        } else {
            rect.left() + offset
        }
    }

    /// The dock geometry is shared by the paint path and the interaction
    /// harness, so a test asserting an edge is asserting the rectangle a person
    /// actually sees.
    pub fn dock_layout(&self, screen: Rect) -> (Rect, bool) {
        let (slot, pad, gap, thickness) = match self.dock_size {
            DockSize::Compact => (38.0, 8.0, 8.0, 50.0),
            DockSize::Expanded => (48.0, 12.0, 10.0, 62.0),
        };
        // Launcher + pinned apps + workspace button after a divider.
        let (_, length, _) = self.dock_slots(slot, gap, pad);
        let vertical = matches!(self.dock_position, DockPosition::Left | DockPosition::Right);
        let panel_h = self.panel_height();
        let margin = 14.0;
        match self.dock_style {
            DockStyle::Taskbar => match self.dock_position {
                DockPosition::Bottom => (
                    Rect::from_min_size(Pos2::new(screen.left(), screen.bottom() - thickness), Vec2::new(screen.width(), thickness)),
                    false,
                ),
                DockPosition::Top => (
                    Rect::from_min_size(Pos2::new(screen.left(), panel_h), Vec2::new(screen.width(), thickness)),
                    false,
                ),
                DockPosition::Left => (
                    Rect::from_min_max(Pos2::new(screen.left(), panel_h), Pos2::new(screen.left() + thickness, screen.bottom())),
                    true,
                ),
                DockPosition::Right => (
                    Rect::from_min_max(Pos2::new(screen.right() - thickness, panel_h), Pos2::new(screen.right(), screen.bottom())),
                    true,
                ),
            },
            DockStyle::Floating => {
                let inner = if vertical {
                    Vec2::new(thickness, length)
                } else {
                    Vec2::new(length, thickness)
                };
                let rect = match self.dock_position {
                    DockPosition::Bottom => Rect::from_min_size(Pos2::new(screen.center().x - inner.x / 2.0, screen.bottom() - inner.y - margin), inner),
                    DockPosition::Top => Rect::from_min_size(Pos2::new(screen.center().x - inner.x / 2.0, panel_h + margin), inner),
                    DockPosition::Left => Rect::from_min_size(Pos2::new(margin, screen.center().y - inner.y / 2.0), inner),
                    DockPosition::Right => Rect::from_min_size(Pos2::new(screen.right() - inner.x - margin, screen.center().y - inner.y / 2.0), inner),
                };
                (rect, vertical)
            }
        }
    }

    fn dock(&mut self, ui: &mut Ui, screen: Rect, ty: &Type, cmds: &mut Vec<Cmd>) {
        // Existing dock slots use the same unique emblems as the launcher.
        fn dock_icon(id: WindowId) -> Icon {
            crate::screens::launcher::shell_icon(id)
        }
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        let (slot, glyph, pad, gap, thickness) = match self.dock_size {
            DockSize::Compact => (38.0, 18.0, 8.0, 8.0, 50.0),
            DockSize::Expanded => (48.0, 23.0, 12.0, 10.0, 62.0),
        };
        // Pinned dock slots. FilesTab is a capture-only variant and never gets a slot.
        let mut apps: Vec<WindowId> = self.dock_pinned.iter().copied().filter(|id| *id != WindowId::FilesTab).collect();
        apps.truncate(7);
        if apps.is_empty() {
            apps = vec![WindowId::Files, WindowId::Monitor, WindowId::Settings, WindowId::Assistant, WindowId::Store];
        }
        let glyphs: Vec<Icon> = apps.iter().map(|id| dock_icon(*id)).collect();
        let (rect, vertical) = self.dock_layout(screen);
        // Auto hide: the dock is only drawn while the pointer is near its edge.
        if self.dock_autohide {
            let near = ui.ctx().pointer_hover_pos().map(|pos| rect.expand(30.0).contains(pos)).unwrap_or(true);
            if !near {
                return;
            }
        }
        let (pins, _length, divider) = self.dock_slots(slot, gap, pad);
        let radius = if self.dock_style == DockStyle::Taskbar { 0.0 } else { thickness * 0.5 };
        let glass = crate::materials::GlassContext {
            theme: &self.theme,
            materials: &self.materials,
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear: 1.0,
        };
        if self.dock_style != DockStyle::Taskbar {
            crate::materials::shadow(&painter, rect, radius, self.theme.mode == Mode::Light);
        }
        crate::materials::panel(&painter, &glass, rect, radius, "glass-regular", false);
        let dock_bg = ui.interact(rect, egui::Id::new("dock-bg"), Sense::click());
        if dock_bg.secondary_clicked() {
            if let Some(pos) = dock_bg.interact_pointer_pos() {
                cmds.push(Cmd::ShowMenu(pos, MenuKind::Dock));
            }
        }

        let centers: Vec<Pos2> = (0..pins + 2)
            .map(|order| {
                let along = self.dock_along(rect, vertical, order, pins, slot, gap, pad, divider);
                if vertical {
                    Pos2::new(rect.center().x, along)
                } else {
                    Pos2::new(along, rect.center().y)
                }
            })
            .collect();

        // Divider between the pinned apps and the workspace button.
        let last_pin = centers[pins];
        let workspace_center = centers[pins + 1];
        let divider_center = Pos2::new((last_pin.x + workspace_center.x) / 2.0, (last_pin.y + workspace_center.y) / 2.0);
        if vertical {
            painter.line_segment(
                [Pos2::new(divider_center.x - 12.0, divider_center.y), Pos2::new(divider_center.x + 12.0, divider_center.y)],
                Stroke::new(1.0, self.theme.colors.border_subtle().gamma_multiply(0.9)),
            );
        } else {
            painter.line_segment(
                [Pos2::new(divider_center.x, divider_center.y - 14.0), Pos2::new(divider_center.x, divider_center.y + 14.0)],
                Stroke::new(1.0, self.theme.colors.border_subtle().gamma_multiply(0.9)),
            );
        }

        // Launcher tile at the left/top of the dock, as in the reference.
        let launcher_center = centers[0];
        let launcher_base = Rect::from_center_size(launcher_center, Vec2::splat(slot));
        let launcher_resp = ui.interact(launcher_base.expand(self.hit_pad()), egui::Id::new("dock-launcher"), Sense::click());
        let launcher_focused = self.focus.register(launcher_resp.id, launcher_base);
        self.focus.describe(
            &launcher_resp,
            launcher_base,
            crate::a11y_tree::Role::Button,
            "Applications",
            Some(if self.launcher_open { "open" } else { "closed" }),
            Some("open:launcher"),
            crate::a11y_tree::States { expanded: self.launcher_open, ..Default::default() },
        );
        if launcher_resp.hovered() {
            crate::materials::panel(&painter, &glass, launcher_base.shrink(1.0), self.theme.radii().component("control"), "glass-clear", true);
        }
        if launcher_focused {
            widgets::focus_ring(&painter, &self.theme, launcher_base);
        }
        let launcher_tile = Rect::from_center_size(launcher_center + Vec2::new(0.0, if launcher_resp.hovered() { -3.0 } else { 0.0 }), Vec2::splat(slot * 0.96));
        widgets::app_tile(&painter, &self.theme, launcher_tile, Icon::Grid, "apps", self.theme.radii().component("card"), glyph * 1.05);
        if launcher_resp.hovered() || self.launcher_open {
            let dot = Rect::from_center_size(Pos2::new(launcher_center.x, (launcher_tile.bottom() + 4.0).min(rect.bottom() - 5.0)), Vec2::splat(5.0));
            painter.circle_filled(dot.center(), 2.5, self.theme.colors.accent());
        }
        if widgets::activated(ui.ctx(), &launcher_resp, launcher_focused) {
            cmds.push(Cmd::OpenLauncher(!self.launcher_open));
        }
        widgets::tooltip(ui, &launcher_resp, "Applications", &self.theme, ty, &self.materials, self.glass_options());

        let mut hover_moving = false;
        for (index, id) in apps.iter().enumerate() {
            let center = centers[index + 1];
            let base = Rect::from_center_size(center, Vec2::splat(slot));
            let response = ui.interact(base.expand(self.hit_pad()), egui::Id::new(("dock", index)), Sense::click());
            let focused = self.focus.register(response.id, base);
            let running = self.windows.iter().any(|window| window.id == *id && window.open);
            let states = crate::a11y_tree::States { checked: running, selected: self.active == Some(*id), ..Default::default() };
            self.focus.describe(
                &response,
                base,
                crate::a11y_tree::Role::Button,
                id.title(),
                Some(if running { "running" } else { "not running" }),
                Some(&format!("open:{}", id.key())),
                states,
            );
            let target = if response.hovered() { 1.0 } else { 0.0 };
            let step = if self.reduced_motion { 1.0 } else { 0.28 };
            self.dock_hover[index] += (target - self.dock_hover[index]).clamp(-step, step);
            if (target - self.dock_hover[index]).abs() > 0.01 {
                hover_moving = true;
            }
            let lift = self.dock_hover[index];
            let grow = 1.0 + 0.10 * lift;
            let lift_px = 3.0 * lift
                * match self.dock_position {
                    DockPosition::Bottom => -1.0,
                    DockPosition::Top => 1.0,
                    DockPosition::Left => 1.0,
                    DockPosition::Right => -1.0,
                };
            let drift = if vertical {
                Vec2::new(lift_px, 0.0)
            } else {
                Vec2::new(0.0, lift_px)
            };
            let hit = Rect::from_center_size(center + drift, Vec2::splat(slot * grow));
            let open = self.windows.iter().any(|w| w.id == *id && w.open);
            if lift > 0.01 {
                crate::materials::panel(&painter, &glass, hit, self.theme.radii().component("control"), "glass-clear", true);
            }
            if focused {
                widgets::focus_ring(&painter, &self.theme, hit);
            }
            // The same distinct application glyph used in the launcher and desktop.
            let tile = Rect::from_center_size(hit.center(), Vec2::splat(slot * 0.86 * grow));
            widgets::app_tile(&painter, &self.theme, tile, glyphs[index], id.key(), self.theme.radii().component("card"), glyph * 0.95 * grow);
            // Running applications get one small violet status dot beside the glyph.
            if open {
                let color = if self.active == Some(*id) { self.theme.colors.accent() } else { self.theme.colors.accent().gamma_multiply(0.75) };
                if vertical {
                    painter.circle_filled(Pos2::new(rect.left() + 4.0, hit.center().y), 2.5, color);
                } else {
                    let y = (tile.bottom() + 5.0).min(rect.bottom() - 5.0);
                    painter.circle_filled(Pos2::new(hit.center().x, y), 2.5, color);
                }
            }
            let running = self.windows.iter().filter(|window| window.open && window.id == *id).count();
            if running > 1 {
                let badge = Rect::from_center_size(Pos2::new(hit.right() - 4.0, hit.top() + 4.0), Vec2::splat(13.0));
                painter.circle_filled(badge.center(), 6.5, self.theme.colors.accent());
                painter.text(badge.center(), Align2::CENTER_CENTER, running.to_string(), ty.regular(9.0), self.theme.colors.surface(0));
            }
            let label = if running > 0 { format!("{} · {} open", id.app_name(), running) } else { id.app_name().to_string() };
            if running == 0 {
                // Running apps get the window card instead of a tooltip.
                widgets::tooltip(ui, &response, &label, &self.theme, ty, &self.materials, self.glass_options());
            }
            // A live preview of the app's own pane, cut from the real rendered
            // window. When it cannot be read, the card says why. The card stays
            // open while the pointer is on it, so it can be clicked.
            let pointer = ctx.pointer_hover_pos();
            let keep_open = self.dock_card.as_ref().is_some_and(|(open_index, rect)| *open_index == index && pointer.is_some_and(|pos| rect.contains(pos)));
            let show_card = response.hovered() || keep_open || self.dock_demo == Some(*id);
            if !show_card && self.dock_card.as_ref().is_some_and(|(open_index, _)| *open_index == index) {
                self.dock_card = None;
            }
            if show_card {
                let open_windows: Vec<(usize, bool, bool)> = self
                    .windows
                    .iter()
                    .filter(|window| window.open && window.id == *id)
                    .map(|window| (window.workspace, window.minimized, window.maximized))
                    .collect();
                if !open_windows.is_empty() {
                    let top_window = self.windows.iter().filter(|window| window.open && window.id == *id).max_by_key(|window| window.z).cloned();
                    let pane = top_window.as_ref().map(|window| window.rect);
                    let minimized_top = top_window.as_ref().is_some_and(|window| window.minimized);
                    let cover = match (pane, top_window.as_ref()) {
                        (Some(pane), Some(top_window)) => self
                            .windows
                            .iter()
                            .filter(|window| window.open && window.id != *id && window.z > top_window.z && window.rect.intersects(pane))
                            .map(|window| window.id.app_name().to_string())
                            .next(),
                        _ => None,
                    };
                    let mut reason: Option<String> = None;
                    let mut picture: Option<(egui::TextureId, f32, f32)> = None;
                    if minimized_top {
                        reason = Some("Minimized. Click to restore it.".into());
                    } else if let Some(name) = cover {
                        reason = Some(format!("Covered by {name}: this app is not on screen."));
                    } else if let Some(pane) = pane {
                        if pane.width() < 40.0 || pane.height() < 40.0 {
                            reason = Some("The window is too small to preview.".into());
                        } else {
                            self.dock_thumbs.request(*id, pane, screen, &ctx);
                            if let Some(thumb) = self.dock_thumbs.texture(*id) {
                                picture = Some((thumb.texture.id(), thumb.width as f32, (thumb.height as f32).max(24.0)));
                                if self.dock_demo == Some(*id) && self.dock_shot == 0 {
                                    self.dock_shot = 1;
                                    eprintln!("dock-demo: thumbnail {}x{} from a {:.0}x{:.0} pane", thumb.width, thumb.height, pane.width(), pane.height());
                                }
                            }
                            // No picture (still reading, or the compositor
                            // does not allow it): the card just lists windows.
                        }
                    }
                    if self.dock_thumbs.is_pending(*id) {
                        ctx.request_repaint_after(Duration::from_millis(120));
                    }
                    let width = 224.0;
                    let picture_height = picture.map(|(_, _, shown)| shown + 8.0).unwrap_or(0.0);
                    let note_height = if reason.is_some() { 34.0 } else { 0.0 };
                    let height = 26.0 + picture_height + note_height + open_windows.len() as f32 * 18.0;
                    let top = if self.dock_position == DockPosition::Top { hit.bottom() + 8.0 } else { hit.top() - 8.0 - height };
                    let card = Rect::from_min_size(Pos2::new(hit.center().x - width / 2.0, top), Vec2::new(width, height));
                    let card = Rect::from_min_max(
                        Pos2::new(card.left().max(screen.left() + 8.0), card.top().max(screen.top() + 8.0)),
                        Pos2::new((card.right()).min(screen.right() - 8.0), (card.bottom()).min(screen.bottom() - 8.0)),
                    );
                    let card_radius = self.theme.radii().component("card");
                    crate::materials::shadow(&painter, card, card_radius, self.theme.mode == Mode::Light);
                    let card_style = glass.style("glass-thick");
                    crate::materials::paint(&painter, card, card_radius, &card_style);
                    painter.text(Pos2::new(card.left() + 10.0, card.top() + 7.0), Align2::LEFT_TOP, id.app_name(), ty.regular(ty.caption), self.theme.colors.text_primary());
                    let mut py = card.top() + 26.0;
                    if let Some((texture_id, picture_width, picture_shown)) = picture {
                        let image_rect = Rect::from_min_size(
                            Pos2::new(card.left() + (width - picture_width) / 2.0, py),
                            Vec2::new(picture_width, picture_shown),
                        );
                        painter.image(
                            texture_id,
                            image_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        py = image_rect.bottom() + 8.0;
                    } else if let Some(why) = &reason {
                        painter.text(
                            Pos2::new(card.left() + 10.0, py),
                            Align2::LEFT_TOP,
                            widgets::ellipsis(&painter, why, ty.regular(ty.meta), width - 20.0),
                            ty.regular(ty.meta),
                            self.theme.colors.text_tertiary(),
                        );
                        py += 34.0;
                    }
                    for (workspace, minimized, maximized) in &open_windows {
                        let state = if *minimized { "minimized" } else if *maximized { "maximized" } else { "open" };
                        painter.text(Pos2::new(card.left() + 10.0, py), Align2::LEFT_TOP, format!("Window · desktop {} · {state}", workspace + 1), ty.regular(ty.meta), self.theme.colors.text_secondary());
                        py += 18.0;
                    }
                    self.dock_card = Some((index, card));
                    // A click anywhere on the card brings the app back.
                    let card_hit = ui.interact(card, egui::Id::new(("dock-card", index)), Sense::click());
                    if widgets::activated(&ctx, &card_hit, false) {
                        cmds.push(if minimized_top { Cmd::Open(*id) } else { Cmd::Focus(*id) });
                    }
                }
            }
            if widgets::activated(&ctx, &response, focused) {
                cmds.push(Cmd::Toggle(*id));
            }
            if response.secondary_clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    cmds.push(Cmd::ShowMenu(pos, MenuKind::Dock));
                }
            }
        }

        // Window / workspace button after the divider: cycles to the next desktop.
        let workspace_base = Rect::from_center_size(workspace_center, Vec2::splat(slot));
        let workspace_resp = ui.interact(workspace_base.expand(self.hit_pad()), egui::Id::new("dock-workspace"), Sense::click());
        let workspace_focused = self.focus.register(workspace_resp.id, workspace_base);
        self.focus.describe(
            &workspace_resp,
            workspace_base,
            crate::a11y_tree::Role::Button,
            "Next desktop",
            Some(&format!("Desktop {}", self.workspace + 1)),
            Some("open:workspace"),
            crate::a11y_tree::States::default(),
        );
        if workspace_resp.hovered() {
            crate::materials::panel(&painter, &glass, workspace_base.shrink(1.0), self.theme.radii().component("control"), "glass-clear", true);
        }
        if workspace_focused {
            widgets::focus_ring(&painter, &self.theme, workspace_base);
        }
        let workspace_tile = Rect::from_center_size(workspace_center + Vec2::new(0.0, if workspace_resp.hovered() { -3.0 } else { 0.0 }), Vec2::splat(slot * 0.84));
        painter.rect_filled(
            workspace_tile,
            self.theme.radii().component("card"),
            self.theme.colors.surface(3).gamma_multiply(0.72),
        );
        painter.rect_stroke(
            workspace_tile,
            self.theme.radii().component("card"),
            Stroke::new(1.0, self.theme.colors.border_subtle()),
        );
        widgets::icon(
            &painter,
            Rect::from_center_size(workspace_tile.center(), Vec2::splat(glyph * 0.82)),
            Icon::Window,
            self.theme.colors.text_primary(),
        );
        if widgets::activated(ui.ctx(), &workspace_resp, workspace_focused) {
            cmds.push(Cmd::WorkspaceNext);
        }
        widgets::tooltip(ui, &workspace_resp, "Next desktop", &self.theme, ty, &self.materials, self.glass_options());

        if hover_moving {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    /// The glyph a pinned app shows on the dock.
    /// Extra hit area for people who turned on larger targets. The paint keeps
    /// its size; only the clickable rectangle grows.
    pub fn hit_pad(&self) -> f32 {
        if self.a11y.settings.larger_targets {
            3.0
        } else {
            0.0
        }
    }

    /// Material settings, copied so screens can paint glass without borrowing
    /// the whole shell.
    pub fn glass_options(&self) -> crate::materials::GlassOptions {
        crate::materials::GlassOptions {
            mode: self.glass_mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
        }
    }

    fn backdrop(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        if let Some(picture) = self.custom_backdrop(ctx) {
            return picture;
        }
        // Both appearances of the selected wallpaper are cached. A theme or
        // wallpaper switch swaps a texture instead of regenerating one during
        // an interaction. Variant*2 + mode indexes the six slots.
        let variant = self.wallpaper.index() as u8;
        let dark = variant as usize * 2;
        let light = dark + 1;
        if self.backdrops[dark].is_none() || self.backdrops[light].is_none() {
            self.backdrops[dark] = Some(crate::materials::backdrop_variant(ctx, &self.theme.with_mode(Mode::Dark), variant));
            self.backdrops[light] = Some(crate::materials::backdrop_variant(ctx, &self.theme.with_mode(Mode::Light), variant));
        }
        let index = dark + if self.theme.mode == Mode::Light { 1 } else { 0 };
        self.backdrops[index].as_ref().expect("backdrop built").clone()
    }

    /// Small previews of the built-in wallpapers in the current appearance.
    fn wallpaper_thumbs(&mut self, ctx: &egui::Context) -> [Option<egui::TextureId>; 3] {
        let light = usize::from(self.theme.mode == Mode::Light);
        let mut out = [None; 3];
        for (variant, slot) in out.iter_mut().enumerate() {
            let index = variant * 2 + light;
            if self.backdrops[index].is_none() {
                self.backdrops[index] = Some(crate::materials::backdrop_variant(ctx, &self.theme, variant as u8));
            }
            *slot = self.backdrops[index].as_ref().map(|t| t.id());
        }
        out
    }

    /// Show the token path the way a person would type it, not the host path.
    pub fn relative_tokens_path(&self) -> String {
        let cwd = std::env::current_dir().unwrap_or_default();
        self.theme
            .path
            .strip_prefix(&cwd)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "design/theme.toml".to_string())
    }

    pub fn design_dir(&self) -> PathBuf {
        self.theme.path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("design"))
    }

    pub fn docs_dir(&self) -> PathBuf {
        self.design_dir().parent().map(|p| p.join("docs")).unwrap_or_else(|| PathBuf::from("docs"))
    }
}

/// Canonical key name for a chord, from egui's own key name. Digits and arrows
/// must match the names the registry and its saved files already use.
fn chord_key_name(key: egui::Key) -> String {
    let raw = format!("{key:?}").to_ascii_lowercase();
    match raw.as_str() {
        "arrowup" => "up".into(),
        "arrowdown" => "down".into(),
        "arrowleft" => "left".into(),
        "arrowright" => "right".into(),
        other => match other.strip_prefix("num") {
            Some(digit) if digit.len() == 1 && digit.chars().all(|c| c.is_ascii_digit()) => digit.to_string(),
            _ => raw,
        },
    }
}

/// The chord pressed in this frame, if any. The name comes from the key itself,
/// so any letter, digit, function key or punctuation mark can be captured, not
/// just the keys the shell binds by default. Escape is left to the overlays, and
/// text fields decide separately whether a bare key counts.
fn pressed_chord(ctx: &egui::Context) -> Option<crate::shortcuts::Chord> {
    let mut found = None;
    ctx.input(|input| {
        for event in &input.events {
            let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event else { continue };
            // Escape closes overlays and Tab drives focus and the switcher;
            // both keep their own handling and cannot be captured as chords.
            if matches!(key, egui::Key::Escape | egui::Key::Tab) {
                continue;
            }
            let name = chord_key_name(*key);
            found = Some(crate::shortcuts::Chord {
                primary: modifiers.command,
                alt: modifiers.alt,
                shift: modifiers.shift,
                key: name,
            });
            break;
        }
    });
    found
}

fn apply_style(ctx: &egui::Context, theme: &Theme, ty: &Type, reduced: bool) {
    let mut style = (*ctx.style()).clone();
    style.animation_time = if reduced { 0.0 } else { theme.motion().base_ms / 1000.0 };
    style.interaction.tooltip_delay = theme.interaction().tooltip_delay_ms / 1000.0;
    style.interaction.tooltip_grace_time = 0.0;
    style.interaction.show_tooltips_only_when_still = false;
    style.spacing.item_spacing = Vec2::new(theme.space().scale[1], theme.space().scale[2]);
    style.spacing.button_padding = Vec2::new(theme.space().scale[2], theme.space().scale[1]);
    style.spacing.scroll.bar_width = theme.interaction().scrollbar_width;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_outer_margin = 2.0;
    // Use the dark widget fill for the handle (not the default light text
    // stroke) so scrollbars read as quiet glass tracks on every screen.
    style.spacing.scroll.foreground_color = false;
    style.spacing.interact_size.y = theme.space().scale[6];
    style.text_styles = [
        (egui::TextStyle::Body, ty.regular(ty.body)),
        (egui::TextStyle::Button, ty.medium(ty.meta)),
        (egui::TextStyle::Small, ty.regular(ty.caption)),
        (egui::TextStyle::Heading, ty.semibold(ty.heading)),
        (egui::TextStyle::Monospace, ty.mono(ty.meta)),
    ]
    .into();
    style.visuals.override_text_color = Some(theme.colors.text_primary());
    style.visuals.selection.bg_fill = theme.colors.selection();
    style.visuals.selection.stroke = Stroke::new(1.0, theme.colors.focus_ring());
    style.visuals.extreme_bg_color = theme.colors.surface(0);
    style.visuals.faint_bg_color = theme.colors.surface(1);
    style.visuals.panel_fill = theme.colors.surface(0);
    style.visuals.window_fill = theme.colors.surface(4);
    style.visuals.window_stroke = Stroke::new(1.0, theme.colors.border_strong());
    style.visuals.window_rounding = theme.radii().component("menu").into();
    style.visuals.window_shadow = egui::epaint::Shadow::NONE;
    style.visuals.popup_shadow = egui::epaint::Shadow::NONE;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, theme.colors.border_subtle());
    style.visuals.widgets.inactive.bg_fill = theme.colors.surface(1);
    style.visuals.widgets.inactive.weak_bg_fill = theme.colors.surface(1);
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.colors.border_subtle());
    style.visuals.widgets.hovered.bg_fill = theme.colors.surface(2);
    style.visuals.widgets.hovered.weak_bg_fill = theme.colors.surface(2);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.colors.border_strong());
    style.visuals.widgets.active.bg_fill = theme.colors.surface(3);
    style.visuals.widgets.active.weak_bg_fill = theme.colors.surface(3);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, theme.colors.border_strong());
    ctx.set_style(style);
}

pub fn audit(theme: &Theme) {
    println!("theme {} v{} ({} mode)", theme.doc.name, theme.doc.version, theme.mode.key());
    println!("tokens: {}", theme.path.display());
    for level in 0..=4u8 {
        println!("text-primary on surface-{level}: {:.2}:1", tokens::contrast(theme.colors.text_primary(), theme.colors.surface(level)));
    }
    println!("text-secondary on surface-0: {:.2}:1", tokens::contrast(theme.colors.text_secondary(), theme.colors.surface(0)));
    for level in 0..=4u8 {
        println!("focus-ring on surface-{level}: {:.2}:1", tokens::contrast(theme.colors.focus_ring(), theme.colors.surface(level)));
    }
    println!("border-strong on surface-2: {:.2}:1", tokens::contrast(theme.colors.border_strong(), theme.colors.surface(2)));
    println!("on-accent on accent: {:.2}:1", tokens::contrast(theme.colors.on_accent(), theme.colors.accent()));
    println!(
        "radii: window {} card {} control {}",
        theme.radii().component("window"),
        theme.radii().component("card"),
        theme.radii().component("control")
    );
    println!(
        "type: body {} window-title {} heading {} section {} display {}",
        theme.typ().body, theme.typ().window_title, theme.typ().heading, theme.typ().section, theme.typ().display
    );
}

fn system_reduced_motion() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        #[link(name = "user32")]
        extern "system" {
            fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, win_ini: u32) -> i32;
        }
        let mut enabled: i32 = 1;
        let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut enabled as *mut i32 as *mut c_void, 0) };
        if ok != 0 {
            return enabled == 0;
        }
    }
    false
}

pub struct Shell {
    pub core: ShellCore,
    start: Instant,
    capture_done: bool,
}

impl Shell {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Args, theme: Theme) -> Self {
        fonts::install(&cc.egui_ctx, &theme.doc.fonts);
        // Publish the accessibility tree from the first frame, not only after a
        // screen reader asks for it: the described controls then reach the
        // operating system as soon as the window is up.
        cc.egui_ctx.enable_accesskit();
        let core = ShellCore::new(args, theme);
        core.start_clipboard_listener(&cc.egui_ctx);
        Self { core, start: Instant::now(), capture_done: false }
    }
}

impl eframe::App for Shell {
    fn on_exit(&mut self, _gl: Option<&glow::Context>) {
        self.core.finish_session();
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.core.night_light {
            if let Err(why) = self.core.night_light_controller.check() {
                self.core.night_light = false;
                self.core.prefs.night_light = false;
                self.core.save_state();
                self.core.toast = Some((format!("Night light stopped: {why}"), Instant::now()));
            }
        }
        self.core.poll_clipboard(ctx);
        self.core.draw(ctx);
        if let Some(path) = self.core.args.capture.clone() {
            if self.core.frames >= 4 && !self.capture_done {
                self.capture_done = true;
                if let Some(gl) = frame.gl() {
                    let size = self.core.args.size;
                    let ppp = self.core.args.pixels_per_point;
                    match capture::render_offscreen(gl, &mut self.core, size, ppp, &path, &capture::RenderOpts::default()) {
                        Ok(()) => println!("capture: {}", path.display()),
                        Err(error) => eprintln!("capture failed: {error}"),
                    }
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if let Some(ms) = self.core.args.exit_after_ms {
            if self.start.elapsed() > Duration::from_millis(ms) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

/// One line of the `--intel-demo` report; a failed check is marked.
fn intel_line(failures: &mut u32, held: bool, text: String) {
    if held {
        println!("intel: {text}");
    } else {
        println!("intel: FAIL {text}");
        *failures += 1;
    }
}

/// One line of the `--observability-demo` report.
fn obs_line(failures: &mut u32, held: bool, text: String) {
    if held {
        println!("obs: {text}");
    } else {
        println!("obs: FAIL {text}");
        *failures += 1;
    }
}

/// The folders shown on the desktop: the person's home and the standard
/// folders inside it that exist.
fn desktop_folders() -> Vec<(&'static str, PathBuf, Icon)> {
    let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from) else {
        return Vec::new();
    };
    let mut out = vec![("Home", home.clone(), Icon::Home)];
    for (name, icon) in [("Documents", Icon::Doc), ("Downloads", Icon::Download), ("Pictures", Icon::Image), ("Music", Icon::Music)] {
        let path = home.join(name);
        if path.is_dir() {
            out.push((name, path, icon));
        }
    }
    // Trash is a window, not a folder: its path is never opened.
    out.push(("Trash", PathBuf::new(), Icon::Trash));
    out
}
