//! AetherOS shell. One native process that draws the desktop, the panel and
//! dock, and every first-party window as ordinary widgets, using only values
//! parsed from `design/theme.toml`.

mod activity;
mod ai_client;
mod a11y;
mod apps;
mod compositor;
mod desktop_settings;
mod shell_ipc;
mod auth;
mod a11y_tree;
mod app;
mod accounts;
mod audio_center;
mod backlight;
mod automations;
mod capture_studio;
mod clipboard;
mod devconsole;
mod displays;
mod extensions;
mod extrepo;
mod dock_thumbs;
mod fileops;
mod trash;
mod focus;
mod health;
mod integration;
mod hardware_compat;
mod intel;
mod library;
mod privacy;
mod profiles;
mod sdk;
mod theme_studio;
mod updates;
mod memory;
mod modules;
mod widgets_system;
mod tasky;
mod greeter;
mod weather;
mod capture;
mod interaction;
mod fonts;
mod icons;
mod materials;
mod redesign;
mod pacing;
mod prefs;
mod branding;
mod browser;
mod calendar;
mod hardware;
mod power;
mod connect;
mod dev;
mod display_audio;
mod gaming;
mod groups;
mod management;
mod network;
mod night_light;
mod notifications;
mod observability;
mod palette;
mod session;
mod shortcuts;
mod terminal;
mod windows;
mod workspaces;
mod builder;
mod organization;
mod spaces;
mod recovery;
mod screens;
mod store;
mod tokens;
mod widgets;

use aether_shell::security;
use eframe::egui;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Args {
    pub tokens: Option<String>,
    pub screen: Screen,
    pub size: (f32, f32),
    pub mode: Option<tokens::Mode>,
    pub pixels_per_point: f32,
    pub borderless: bool,
    pub capture: Option<PathBuf>,
    pub capture_all: Option<PathBuf>,
    /// Only capture jobs whose output file contains this text, so a visual
    /// check of one screen does not need the full 179-frame session.
    pub capture_filter: Option<String>,
    pub exit_after_ms: Option<u64>,
    pub audit: bool,
    pub dump_theme: bool,
    pub glass: Option<materials::GlassMode>,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
    pub dock_position: Option<prefs::DockPosition>,
    pub dock_style: Option<prefs::DockStyle>,
    pub dock_size: Option<prefs::DockSize>,
    pub wallpaper: Option<prefs::Wallpaper>,
    pub widgets: bool,
    pub hide_icons: bool,
    pub bench_glass: Option<u32>,
    pub bench_frames: Option<u32>,
    pub report: Option<PathBuf>,
    pub state_path: Option<PathBuf>,
    pub print_state: bool,
    pub glass_status: bool,
    pub write_state: bool,
    /// Demo and QA mode: open this app and keep its dock card on screen.
    pub dock_demo: Option<String>,
    /// `--sdk <verb> ...`: the developer toolchain, then exit.
    pub sdk: Vec<String>,
    /// Demo and QA mode: show the real display list and prove a window move.
    pub display_demo: bool,
    /// Demo and QA mode: print the accessibility tree before and after an app opens.
    pub a11y_tree: bool,
    /// Demo and QA mode: run the update channel against fixture packages.
    pub update_demo: bool,
    /// Demo and QA mode: print the real memory of the process and its children.
    pub memory_demo: bool,
    /// Demo and QA mode: show that extensions are read only when asked.
    pub extensions_demo: bool,
    /// Demo and QA mode: show what the developer console keeps.
    pub console_demo: bool,
    /// Demo and QA mode: set the system volume, read it back and restore it.
    pub audio_demo: bool,
    /// Demo and QA mode: run the intelligence layer and print what it did.
    pub intel_demo: bool,
    /// Demo and QA mode: print uptime, frame time, command time, memory and the trace.
    pub observability_demo: bool,
    /// Demo and QA mode: print the compatibility database and export a report.
    pub compat_demo: bool,
    /// Demo and QA mode: drive the module switch and print the rows, the refusal and the saved state.
    pub modules_demo: bool,
    pub test_interactions: bool,
    /// Run as greetd's sign-in screen instead of the desktop.
    pub greeter: bool,
    pub test_store: bool,
    /// Linux probe: search, inspect, install and remove one real package.
    pub store_probe: bool,
    pub store_probe_package: String,
    pub test_recovery: bool,
    pub test_hardware: bool,
    pub test_health: bool,
    pub test_integration: bool,
    pub health_probe: bool,
    pub focus_schedule_tick: bool,
    pub test_power: bool,
    pub test_connect: bool,
    pub test_network: bool,
    pub test_display_audio: bool,
    pub test_dev: bool,
    pub test_gaming: bool,
    pub test_browser: bool,
    pub test_organization: bool,
    pub test_builder: bool,
    pub test_clipboard: bool,
    pub test_window_capture: bool,
    pub test_spaces: bool,
    pub test_security: bool,
    pub test_skills: bool,
    pub sample: Option<(String, Vec<(u32, u32)>)>,
    pub diff: Option<(String, String)>,
    pub reduce_motion: bool,
    pub seed: u64,
    pub hover: Option<egui::Pos2>,
    pub press: bool,
    pub focus_index: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Desktop,
    Files,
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
    Organization,
    Builder,
    Spaces,
    Launcher,
    ControlCenter,
    Menus,
    Skills,
    Terminal,
    Timeline,
    Palette,
}

impl Screen {
    fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "desktop" => Screen::Desktop,
            "files" => Screen::Files,
            "settings" => Screen::Settings,
            "monitor" => Screen::Monitor,
            "assistant" => Screen::Assistant,
            "store" => Screen::Store,
            "recovery" => Screen::Recovery,
            "hardware" => Screen::Hardware,
            "power" => Screen::Power,
            "connect" => Screen::Connect,
            "network" | "network-center" => Screen::Network,
            "display-audio" | "displays" | "audio" => Screen::DisplayAudio,
            "dev" | "developer" => Screen::Dev,
            "gaming" | "games" => Screen::Gaming,
            "browser" | "zen-lite" => Screen::Browser,
            "organization" | "admin" | "aether-org" => Screen::Organization,
            "builder" | "image-builder" | "aether-builder" => Screen::Builder,
            "spaces" => Screen::Spaces,
            "launcher" => Screen::Launcher,
            "control" | "control-center" => Screen::ControlCenter,
            "menus" => Screen::Menus,
            "skills" | "flow" => Screen::Skills,
            "terminal" | "cli" => Screen::Terminal,
            "timeline" | "activity" => Screen::Timeline,
            "palette" | "command-palette" => Screen::Palette,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Screen::Desktop => "desktop",
            Screen::Files => "files",
            Screen::Settings => "settings",
            Screen::Monitor => "monitor",
            Screen::Assistant => "assistant",
            Screen::Store => "store",
            Screen::Recovery => "recovery",
            Screen::Hardware => "hardware",
            Screen::Power => "power",
            Screen::Connect => "connect",
            Screen::Network => "network",
            Screen::DisplayAudio => "display-audio",
            Screen::Dev => "dev",
            Screen::Gaming => "gaming",
            Screen::Browser => "browser",
            Screen::Organization => "organization",
            Screen::Builder => "builder",
            Screen::Spaces => "spaces",
            Screen::Launcher => "launcher",
            Screen::ControlCenter => "control-center",
            Screen::Menus => "menus",
            Screen::Skills => "skills",
            Screen::Terminal => "terminal",
            Screen::Timeline => "timeline",
            Screen::Palette => "palette",
        }
    }
    pub fn all() -> [Screen; 25] {
        [
            Screen::Desktop,
            Screen::Files,
            Screen::Settings,
            Screen::Monitor,
            Screen::Assistant,
            Screen::Store,
            Screen::Recovery,
            Screen::Hardware,
            Screen::Power,
            Screen::Connect,
            Screen::Network,
            Screen::DisplayAudio,
            Screen::Dev,
            Screen::Gaming,
            Screen::Browser,
            Screen::Organization,
            Screen::Builder,
            Screen::Spaces,
            Screen::Launcher,
            Screen::ControlCenter,
            Screen::Menus,
            Screen::Skills,
            Screen::Terminal,
            Screen::Timeline,
            Screen::Palette,
        ]
    }
}

impl Default for Args {
    fn default() -> Self {
        Self {
            tokens: None,
            screen: Screen::Desktop,
            size: (1280.0, 800.0),
            mode: None,
            pixels_per_point: 1.0,
            borderless: false,
            capture: None,
            capture_all: None,
            capture_filter: None,
            exit_after_ms: None,
            audit: false,
            dump_theme: false,
            glass: None,
            reduce_transparency: false,
            high_contrast: false,
            dock_position: None,
            dock_style: None,
            dock_size: None,
            wallpaper: None,
            widgets: false,
            hide_icons: false,
            bench_glass: None,
            bench_frames: None,
            report: None,
            state_path: None,
            print_state: false,
            glass_status: false,
            write_state: false,
            dock_demo: None,
            sdk: Vec::new(),
            display_demo: false,
            a11y_tree: false,
            update_demo: false,
            memory_demo: false,
            extensions_demo: false,
            console_demo: false,
            audio_demo: false,
            intel_demo: false,
            observability_demo: false,
            compat_demo: false,
            modules_demo: false,
            test_interactions: false,
            greeter: false,
            test_store: false,
            store_probe: false,
            store_probe_package: "hello".to_string(),
            test_recovery: false,
            test_hardware: false,
            test_health: false,
            test_integration: false,
            health_probe: false,
            focus_schedule_tick: false,
            test_power: false,
            test_connect: false,
            test_network: false,
            test_display_audio: false,
            test_dev: false,
            test_gaming: false,
            test_browser: false,
            test_organization: false,
            test_builder: false,
            test_clipboard: false,
            test_window_capture: false,
            test_spaces: false,
            test_security: false,
            test_skills: false,
            sample: None,
            diff: None,
            reduce_motion: false,
            seed: 7,
            hover: None,
            press: false,
            focus_index: None,
        }
    }
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--tokens" => args.tokens = Some(it.next().ok_or("--tokens needs a path")?),
            "--screen" => {
                let value = it.next().ok_or("--screen needs a name")?;
                args.screen = Screen::parse(&value).ok_or_else(|| format!("unknown screen '{value}'"))?;
            }
            "--size" => {
                let value = it.next().ok_or("--size needs WxH")?;
                let (w, h) = value.split_once('x').ok_or("--size expects 1280x800")?;
                args.size = (
                    w.parse().map_err(|_| "bad width")?,
                    h.parse().map_err(|_| "bad height")?,
                );
            }
            "--mode" => {
                let value = it.next().ok_or("--mode needs dark|light")?;
                args.mode = Some(match value.as_str() {
                    "dark" => tokens::Mode::Dark,
                    "light" => tokens::Mode::Light,
                    _ => return Err("--mode expects dark or light".into()),
                });
            }
            "--scale" => {
                args.pixels_per_point = it
                    .next()
                    .ok_or("--scale needs a number")?
                    .parse()
                    .map_err(|_| "--scale expects 1, 1.5 or 2")?;
            }
            "--borderless" => args.borderless = true,
            "--capture" => args.capture = Some(PathBuf::from(it.next().ok_or("--capture needs a path")?)),
            "--capture-all" => {
                args.capture_all = Some(PathBuf::from(it.next().ok_or("--capture-all needs a dir")?))
            }
            "--capture-filter" => {
                args.capture_filter = Some(it.next().ok_or("--capture-filter needs text")?.to_string())
            }
            "--exit-after" => {
                args.exit_after_ms = Some(
                    it.next()
                        .ok_or("--exit-after needs milliseconds")?
                        .parse()
                        .map_err(|_| "--exit-after expects milliseconds")?,
                )
            }
            "--reduce-motion" => args.reduce_motion = true,
            "--audit" => args.audit = true,
            "--dump-theme" => args.dump_theme = true,
            "--glass" => {
                let value = it.next().ok_or("--glass needs enhanced|balanced|lightweight|instant")?;
                args.glass = Some(materials::GlassMode::parse(&value).ok_or("unknown glass mode")?);
            }
            "--reduce-transparency" => args.reduce_transparency = true,
            "--high-contrast" => args.high_contrast = true,
            "--dock" => {
                let value = it.next().ok_or("--dock needs bottom|top|left|right")?;
                args.dock_position = Some(prefs::DockPosition::parse(&value).ok_or("bad dock position")?);
            }
            "--dock-style" => {
                let value = it.next().ok_or("--dock-style needs floating|taskbar")?;
                args.dock_style = Some(prefs::DockStyle::parse(&value).ok_or("bad dock style")?);
            }
            "--dock-size" => {
                let value = it.next().ok_or("--dock-size needs compact|expanded")?;
                args.dock_size = Some(prefs::DockSize::parse(&value).ok_or("bad dock size")?);
            }
            "--wallpaper" => {
                let value = it.next().ok_or("--wallpaper needs flow|dusk|meadow")?;
                args.wallpaper = Some(prefs::Wallpaper::parse(&value).ok_or("bad wallpaper")?);
            }
            "--widgets" => args.widgets = true,
            "--hide-icons" => args.hide_icons = true,
            "--bench-frames" => {
                args.bench_frames = Some(
                    it.next().ok_or("--bench-frames needs a frame count")?
                        .parse()
                        .map_err(|_| "frame count must be a number")?,
                );
            }
            "--report" => args.report = Some(PathBuf::from(it.next().ok_or("--report needs a path")?)),
            "--state" => args.state_path = Some(PathBuf::from(it.next().ok_or("--state needs a path")?)),
            "--print-state" => args.print_state = true,
            "--glass-status" => args.glass_status = true,
            "--write-state" => args.write_state = true,
            "--test-interactions" => args.test_interactions = true,
            "--greeter" => args.greeter = true,
            "--test-store" => args.test_store = true,
            "--store-probe" => args.store_probe = true,
            "--store-package" => {
                args.store_probe_package = it
                    .next()
                    .ok_or("--store-package needs a package name")?
                    .to_string();
            }
            "--test-recovery" => args.test_recovery = true,
            "--test-hardware" => args.test_hardware = true,
            "--test-health" => args.test_health = true,
            "--test-integration" => args.test_integration = true,
            "--health-probe" => args.health_probe = true,
            "--focus-schedule-tick" => args.focus_schedule_tick = true,
            "--test-power" => args.test_power = true,
            "--test-connect" => args.test_connect = true,
            "--test-network" => args.test_network = true,
            "--test-display-audio" => args.test_display_audio = true,
            "--test-dev" => args.test_dev = true,
            "--test-gaming" => args.test_gaming = true,
            "--test-browser" => args.test_browser = true,
            "--test-organization" => args.test_organization = true,
            "--test-builder" => args.test_builder = true,
            "--display-demo" => args.display_demo = true,
            "--a11y-tree" => args.a11y_tree = true,
            "--update-demo" => args.update_demo = true,
            "--memory-demo" => args.memory_demo = true,
            "--extensions-demo" => args.extensions_demo = true,
            "--console-demo" => args.console_demo = true,
            "--audio-demo" => args.audio_demo = true,
            "--intel-demo" => args.intel_demo = true,
            "--observability-demo" => args.observability_demo = true,
            "--compat-demo" => args.compat_demo = true,
            "--modules-demo" => args.modules_demo = true,
            "--sdk" => {
                // Everything after the verb belongs to the SDK, which runs
                // before any window opens and keeps nothing.
                let verb = it.next().ok_or("--sdk needs a verb: new, check, pack or docs")?;
                args.sdk = std::iter::once(verb).chain(it.by_ref()).collect();
            }
            "--dock-demo" => {
                args.dock_demo = Some(it.next().ok_or("--dock-demo needs an app key")?.to_string());
            }
            "--test-clipboard" => args.test_clipboard = true,
            "--test-window-capture" => args.test_window_capture = true,
            "--test-spaces" => args.test_spaces = true,
            "--test-security" => args.test_security = true,
            "--test-skills" => args.test_skills = true,
            "--bench-glass" => {
                args.bench_glass = Some(
                    it.next().ok_or("--bench-glass needs a frame count")?
                        .parse()
                        .map_err(|_| "frame count must be a number")?,
                );
            }
            "--sample" => {
                let file = it.next().ok_or("--sample needs a PNG path")?;
                let mut points = Vec::new();
                for pair in it.next().ok_or("--sample needs X,Y[,X,Y...]")?.split(',') {
                    // pairs are read two at a time below
                    points.push(pair.parse::<u32>().map_err(|_| "bad sample coordinate")?);
                }
                let mut coords = Vec::new();
                for pair in points.chunks(2) {
                    if pair.len() != 2 {
                        return Err("--sample expects pairs".into());
                    }
                    coords.push((pair[0], pair[1]));
                }
                args.sample = Some((file, coords));
            }
            "--diff" => {
                let a = it.next().ok_or("--diff needs two PNGs")?;
                let b = it.next().ok_or("--diff needs two PNGs")?;
                args.diff = Some((a, b));
            }
            "--hover" => {
                let value = it.next().ok_or("--hover needs X,Y")?;
                let (x, y) = value.split_once(',').ok_or("--hover expects X,Y")?;
                args.hover = Some(egui::Pos2::new(x.parse().map_err(|_| "bad x")?, y.parse().map_err(|_| "bad y")?));
            }
            "--press" => args.press = true,
            "--focus" => {
                args.focus_index = Some(it.next().ok_or("--focus needs an index")?.parse().map_err(|_| "bad index")?)
            }
            "--seed" => {
                args.seed = it.next().ok_or("--seed needs a number")?.parse().map_err(|_| "bad seed")?
            }
            "--help" | "-h" => {
                println!(
                    "aether-shell [--screen <name>] [--size WxH] [--mode dark|light] [--scale N]\n\
                     [--borderless] [--capture PATH] [--capture-all DIR] [--audit] [--tokens PATH]\n\
                     screens: desktop files settings monitor assistant store recovery hardware power connect network display-audio dev launcher control-center menus skills\n\
                     [--test-store] [--store-probe] [--store-package <name>] [--test-recovery] [--test-hardware] [--test-health] [--test-integration] [--health-probe] [--test-power] [--test-connect] [--test-network] [--test-display-audio] [--test-dev] [--test-spaces] [--test-security] [--test-skills] [--test-organization] [--test-builder] [--test-clipboard] [--test-window-capture]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(args)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `aether-shell --request <word>` talks to the running shell and exits.
    {
        let raw: Vec<String> = std::env::args().collect();
        if raw.get(1).map(String::as_str) == Some("--labwc-config") {
            // The system default for /etc/xdg/labwc/rc.xml: default pointer
            // settings, a 48 px panel and the floating dock at the bottom.
            let p = crate::prefs::Pointer::default();
            let input = crate::compositor::Input {
                speed: p.speed,
                flat: p.accel == crate::prefs::Accel::Flat,
                natural_scroll: p.natural_scroll,
                tap_to_click: p.tap_to_click,
                disable_while_typing: p.disable_while_typing,
                scroll_factor: p.scroll_factor,
                left_handed: p.left_handed,
                cursor_size: p.cursor_size,
                margin: [48, 0, 68, 0],
            };
            print!("{}", crate::compositor::input_config(&input));
            return Ok(());
        }
        if raw.get(1).map(String::as_str) == Some("--request") {
            let word = raw.get(2).map(String::as_str).unwrap_or("");
            return crate::shell_ipc::send(word).map_err(|e| e.into());
        }
    }
    let mut args = parse_args()?;
    // The SDK toolchain touches the disk and returns; it opens no window and
    // loads no theme, tokens or state.
    if !args.sdk.is_empty() {
        sdk::run(&args.sdk)?;
        return Ok(());
    }
    if args.test_clipboard {
        std::process::exit(clipboard::self_test());
    }
    if args.test_window_capture {
        std::process::exit(capture_studio::self_test());
    }
    if args.test_store {
        std::process::exit(store::self_test());
    }
    if args.store_probe {
        std::process::exit(store::apt_probe(&args.store_probe_package));
    }
    if args.test_recovery {
        std::process::exit(recovery::self_test());
    }
    if args.test_hardware {
        std::process::exit(hardware::self_test());
    }
    if args.test_health {
        std::process::exit(health::self_test());
    }
    if args.test_integration {
        std::process::exit(integration::self_test());
    }
    if args.health_probe {
        match health::probe_lines() {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                std::process::exit(0);
            }
            Err(why) => {
                println!("error={why}");
                std::process::exit(1);
            }
        }
    }
    if args.test_power {
        std::process::exit(power::self_test());
    }
    if args.test_connect {
        std::process::exit(connect::self_test());
    }
    if args.test_network {
        std::process::exit(network::self_test());
    }
    if args.test_display_audio {
        std::process::exit(display_audio::self_test());
    }
    if args.test_dev {
        std::process::exit(dev::self_test());
    }
    if args.test_gaming {
        std::process::exit(gaming::self_test());
    }
    if args.test_browser {
        std::process::exit(browser::self_test());
    }
    if args.test_organization {
        std::process::exit(aether_shell::organization::self_test());
    }
    if args.test_builder {
        std::process::exit(aether_shell::builder::self_test());
    }
    if args.test_spaces {
        std::process::exit(spaces::self_test());
    }
    if args.test_security {
        std::process::exit(security::self_test());
    }
    if args.test_skills {
        std::process::exit(aether_shell::skills::self_test());
    }

    if args.state_path.is_none() {
        args.state_path = Some(prefs::default_path());
    }
    let path = tokens::locate_tokens(args.tokens.as_deref())?;
    let mut theme = tokens::Theme::load(&path)?;
    if let Some(mode) = args.mode {
        theme = theme.with_mode(mode);
    }
    if !(args.audit || args.dump_theme || args.sample.is_some() || args.diff.is_some()) {
    println!(
        "aether-shell {} tokens={} version={} mode={} screen={} size={}x{}",
        env!("CARGO_PKG_VERSION"),
        path.display(),
        theme.doc.version,
        theme.mode.key(),
        args.screen.name(),
        args.size.0,
        args.size.1
    );
    }

    if args.audit {
        app::audit(&theme);
        return Ok(());
    }

    if args.focus_schedule_tick {
        let mut core = app::ShellCore::new(args.clone(), theme.clone());
        core.focus_schedule_tick()?;
        return Ok(());
    }

    if args.intel_demo {
        let mut core = app::ShellCore::new(args.clone(), theme.clone());
        core.demo_intel()?;
        return Ok(());
    }

    if args.observability_demo {
        let mut core = app::ShellCore::new(args.clone(), theme.clone());
        core.demo_observability()?;
        return Ok(());
    }

    if args.compat_demo {
        hardware::demo_compat()?;
        return Ok(());
    }

    if args.modules_demo {
        // The probe writes its own state folder and removes it again.
        let root = std::env::temp_dir().join(format!("aether-modules-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let mut demo = args.clone();
        demo.state_path = Some(root.join("state.toml"));
        let mut core = app::ShellCore::new(demo, theme.clone());
        let result = core.demo_modules();
        let _ = std::fs::remove_dir_all(&root);
        result?;
        return Ok(());
    }

    if args.dump_theme {
        // The same Theme object the widgets paint with; the drift test compares
        // these resolved values against design/theme.toml.
        println!("mode {}", theme.mode.key());
        for (name, color) in theme.colors.named() {
            println!("color.{name} #{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        }
        println!("radius.window {}", theme.radii().component("window"));
        println!("radius.card {}", theme.radii().component("card"));
        println!("type.body {}", theme.typ().body);
        println!("motion.base_ms {}", theme.motion().base_ms);
        println!("interaction.tooltip_delay_ms {}", theme.interaction().tooltip_delay_ms);
        return Ok(());
    }

    if let Some((file, points)) = &args.sample {
        let image = image::open(file).map_err(|e| format!("{file}: {e}"))?.to_rgba8();
        for (x, y) in points {
            let pixel = image.get_pixel(*x, *y);
            println!("#{:02X}{:02X}{:02X} at {},{}", pixel[0], pixel[1], pixel[2], x, y);
        }
        return Ok(());
    }

    if let Some((a, b)) = &args.diff {
        let left = image::open(a).map_err(|e| format!("{a}: {e}"))?.to_rgba8();
        let right = image::open(b).map_err(|e| format!("{b}: {e}"))?.to_rgba8();
        if left.dimensions() != right.dimensions() {
            return Err("--diff needs images of the same size".into());
        }
        let mut differing = 0u64;
        let mut total = 0u64;
        for (p, q) in left.pixels().zip(right.pixels()) {
            let delta: u32 = (0..3).map(|i| (p[i] as i32 - q[i] as i32).unsigned_abs()).sum();
            total += delta as u64;
            if delta > 6 {
                differing += 1;
            }
        }
        println!(
            "differing pixels: {differing} of {} ({:.3}%), mean channel delta: {:.3}",
            left.pixels().len(),
            differing as f64 * 100.0 / left.pixels().len() as f64,
            total as f64 / (left.pixels().len() as f64 * 3.0)
        );
        return Ok(());
    }

    if args.glass_status {
        let materials = materials::Materials::locate(&path)?;
        println!("{}", materials::blur_status());
        for mode in materials::GlassMode::ALL {
            let options = materials::GlassOptions { mode, reduce_transparency: false, high_contrast: false };
            let glass = options.context(&theme, &materials, 1.0);
            for name in ["glass-clear", "glass-regular", "glass-thick", "surface-solid", "glass-active"] {
                let style = glass.style(name);
                println!(
                    "glass.mode={} material={} blur_px={:.0} solid={} fill_alpha={}",
                    mode.key(), name, style.blur_px, style.solid, style.fill.a()
                );
            }
        }
        return Ok(());
    }

    if args.test_interactions {
        let summary = interaction::run(&args, &theme);
        for line in &summary.lines {
            println!("{line}");
        }
        if summary.failed > 0 {
            return Err(format!("interaction tests failed: {} of {}", summary.failed, summary.passed + summary.failed).into());
        }
        return Ok(());
    }

    if args.audio_demo {
        audio_center::demo()?;
        return Ok(());
    }

    if args.console_demo {
        devconsole::demo()?;
        return Ok(());
    }

    if args.extensions_demo {
        let root = std::env::temp_dir().join(format!("aether-extensions-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let result = extensions::demo(&root);
        let _ = std::fs::remove_dir_all(&root);
        result?;
        return Ok(());
    }

    if args.update_demo {
        let root = std::env::temp_dir().join(format!("aether-update-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root)?;
        let result = updates::demo(&root);
        let _ = std::fs::remove_dir_all(&root);
        result?;
        return Ok(());
    }

    if args.print_state || args.write_state {
        let mut core = app::ShellCore::new(args.clone(), theme.clone());
        if args.write_state {
            core.handle(app::Cmd::SetGlassMode(core.glass_mode));
            if args.reduce_transparency {
                core.reduce_transparency = true;
            }
            if args.high_contrast {
                core.high_contrast = true;
            }
            core.save_state();
        }
        let path = args.state_path.as_deref().expect("state path set");
        println!("state.path {}", path.display());
        println!("state.glass {}", core.glass_mode.key());
        println!("state.reduce_transparency {}", core.reduce_transparency);
        println!("state.high_contrast {}", core.high_contrast);
        println!("state.dock_position {}", core.dock_position.key());
        println!("state.dock_style {}", core.dock_style.key());
        println!("state.dock_size {}", core.dock_size.key());
        println!("state.wallpaper {}", core.wallpaper.key());
        println!("state.show_shortcuts {}", core.show_shortcuts);
        println!("state.clock_widget {}", core.clock_widget);
        println!("{}", crate::materials::blur_status());
        return Ok(());
    }

    if let Some(frames) = args.bench_frames {
        pacing::run(args, theme, frames)?;
        return Ok(());
    }

    if let Some(frames) = args.bench_glass {
        capture::bench_glass(&args, &theme, frames)?;
        return Ok(());
    }

    if args.capture_all.is_some() {
        // Offscreen capture runs through the same paint path as the live window,
        // but does not need a visible window big enough for 1920x1080 or 2x.
        capture::run_capture_session(args, theme)?;
        return Ok(());
    }

    if args.greeter {
        let viewport = egui::ViewportBuilder::default()
            .with_title("AetherOS sign in")
            .with_app_id("aether-greeter")
            .with_inner_size([1280.0, 800.0])
            // Fullscreen under greetd; a normal window anywhere else.
            .with_fullscreen(std::env::var_os("GREETD_SOCK").is_some());
        let options = eframe::NativeOptions { viewport, ..Default::default() };
        eframe::run_native("AetherOS sign in", options, Box::new(move |cc| Ok(Box::new(greeter::Greeter::new(cc, theme)))))?;
        return Ok(());
    }

    let (w, h) = args.size;
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([w, h])
        .with_min_inner_size([640.0, 400.0])
        .with_title("AetherOS Shell")
        .with_app_id("aether-shell")
        .with_decorations(!args.borderless)
        // In an AetherOS session the shell is the desktop: it covers the
        // whole output, under every other window.
        .with_fullscreen(std::env::var_os("AETHER_SESSION").is_some())
        .with_resizable(true);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "AetherOS Shell",
        options,
        Box::new(move |cc| Ok(Box::new(app::Shell::new(cc, args, theme)))),
    )?;
    Ok(())
}
