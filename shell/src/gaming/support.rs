//! Scripted backend, demo fixture and `--test-gaming` for Aether Gaming.
//!
//! These helpers only run during tests, the self-test or the screenshot pass.
//! The demo never launches Steam, changes a power profile or touches a device.

use super::*;
use std::sync::Mutex;

#[derive(Clone)]
struct Reply {
    command: String,
    code: i32,
    stdout: String,
    stderr: String,
}

pub struct ScriptRunner {
    replies: Mutex<Vec<Reply>>,
    calls: Mutex<Vec<String>>,
}

impl ScriptRunner {
    pub fn new() -> Self {
        Self { replies: Mutex::new(Vec::new()), calls: Mutex::new(Vec::new()) }
    }

    pub fn add(&self, command: &str, code: i32, stdout: &str) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: stdout.to_string(),
            stderr: String::new(),
        });
    }

    pub fn add_error(&self, command: &str, code: i32, stderr: &str) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: String::new(),
            stderr: stderr.to_string(),
        });
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    pub fn clear_calls(&self) {
        self.calls.lock().unwrap().clear();
    }

    fn reply(&self, command: &str) -> Option<Reply> {
        self.replies
            .lock()
            .unwrap()
            .iter()
            .find(|reply| reply.command == command || reply.command.strip_suffix('*').is_some_and(|prefix| command.starts_with(prefix)))
            .cloned()
    }
}

fn key(program: &str, args: &[&str]) -> String {
    if args.is_empty() {
        program.to_string()
    } else {
        format!("{program} {}", args.join(" "))
    }
}

impl Runner for ScriptRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String> {
        let command = key(program, args);
        self.calls.lock().unwrap().push(command.clone());
        match self.reply(&command) {
            Some(reply) => Ok(RunOutput { code: reply.code, stdout: reply.stdout, stderr: reply.stderr }),
            None => Ok(RunOutput { code: 127, stdout: String::new(), stderr: format!("{command}: not found") }),
        }
    }

    fn run_stream(&self, program: &str, args: &[&str], cancel: &AtomicBool, on_line: &mut dyn FnMut(&str)) -> Result<i32, String> {
        let command = key(program, args);
        self.calls.lock().unwrap().push(command.clone());
        if let Some(reply) = self.reply(&command) {
            for line in reply.stdout.lines() {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(130);
                }
                on_line(line);
            }
            return Ok(reply.code);
        }
        Ok(127)
    }
}

fn proton(name: &str, ge: bool) -> ProtonTool {
    ProtonTool {
        name: name.into(),
        path: PathBuf::from(format!("/home/aether/.local/share/Steam/compatibilitytools.d/{name}")),
        ge,
        version: name.into(),
    }
}

fn demo_game(appid: &str, name: &str, size: u64, played: u64, compat: Compatibility, proton: &str, gamemode: bool) -> Game {
    let library = PathBuf::from("/home/aether/.local/share/Steam");
    Game {
        appid: appid.into(),
        name: name.into(),
        installdir: name.replace(' ', ""),
        prefix: library.join("steamapps/compatdata").join(appid),
        prefix_exists: true,
        library,
        size,
        last_played: played,
        buildid: "17421000".into(),
        compat,
        proton: proton.into(),
        gamemode,
        overlay: true,
        launch_args: String::new(),
    }
}

pub fn demo_gaming() -> Gaming {
    let runner = Arc::new(ScriptRunner::new());
    let support = Support {
        steam_root: Some(PathBuf::from("/home/aether/.local/share/Steam")),
        steam_binary: true,
        libraries: vec![
            PathBuf::from("/home/aether/.local/share/Steam"),
            PathBuf::from("/mnt/games/SteamLibrary"),
        ],
        proton: vec![proton("Proton - Experimental", false), proton("GE-Proton11-15", true)],
        wine: true,
        umu: true,
        gamemode: true,
        mangohud: true,
        evtest: true,
        pgrep: true,
        power_profiles: true,
        power_current: "balanced".into(),
        source: PackageSource::Pacman,
        pkexec: true,
        wlr_randr: true,
    };
    let tools = Tool::ALL
        .iter()
        .map(|tool| ToolState {
            tool: *tool,
            installed: true,
            version: match tool {
                Tool::Steam => "/home/aether/.local/share/Steam".into(),
                Tool::Proton => "Proton - Experimental".into(),
                Tool::GeProton => "GE-Proton11-15".into(),
                Tool::Wine => "10.0".into(),
                Tool::Umu => "1.1.4".into(),
                Tool::Dxvk => "3.2 (bundled)".into(),
                Tool::Vkd3d => "3.1 (bundled)".into(),
                Tool::GameMode => "1.8.2".into(),
                Tool::MangoHud => "0.8.4".into(),
                _ => String::new(),
            },
            detail: tool.summary().into(),
        })
        .collect();
    let games = vec![
        demo_game("1245620", "ELDEN RING", 51_200_000_000, 1_796_000_000, Compatibility::Working, "GE-Proton", true),
        demo_game("1091500", "Cyberpunk 2077", 76_400_000_000, 1_795_500_000, Compatibility::Issues, "Proton - Experimental", true),
        demo_game("730", "Counter-Strike 2", 38_100_000_000, 1_795_000_000, Compatibility::NoLaunch, "Steam default", false),
        demo_game("1086940", "Baldur's Gate 3", 122_600_000_000, 1_794_000_000, Compatibility::Unknown, "GE-Proton", true),
    ];
    let modes = vec![
        DisplayMode { width: 2560, height: 1440, refresh: 60.0, current: false },
        DisplayMode { width: 2560, height: 1440, refresh: 144.0, current: true },
        DisplayMode { width: 1920, height: 1080, refresh: 240.0, current: false },
    ];
    let outputs = vec![Output { name: "DP-1".into(), current: Some(modes[1].clone()), modes }];
    let controllers = vec![
        Controller {
            name: "Sony Interactive Entertainment DualSense Wireless Controller".into(),
            event: "/dev/input/event18".into(),
            js: Some("js0".into()),
            vendor: "054c".into(),
            product: "0ce6".into(),
        },
        Controller {
            name: "Xbox Wireless Controller".into(),
            event: "/dev/input/event22".into(),
            js: Some("js1".into()),
            vendor: "045e".into(),
            product: "0b13".into(),
        },
    ];
    let mut frames = Vec::new();
    for index in 0..1800 {
        let base = if index % 420 > 400 { 13.8 } else { 7.4 };
        let jitter = if index % 97 == 0 { 5.6 } else { 0.0 };
        frames.push(format!("{:.3}", base + jitter));
    }
    let csv = format!("fps,frametime,cpu_load,gpu_load\n{}", frames.iter().map(|frame| format!("{:.1},{frame},42.5,68.0", 1000.0 / frame.parse::<f64>().unwrap())).collect::<Vec<_>>().join("\n"));
    let mut metrics = parse_mangohud_csv(&csv);
    metrics.source = "/home/aether/.local/share/aether/gaming/logs/ELDENRING_2026-12-06.csv".into();
    let mut gaming = Gaming::fixture(runner, support, tools, games, outputs, controllers, Some(metrics));
    gaming.notice = Some("Demo state: sample library and sample frame log, no hardware was touched.".into());
    gaming
}

fn check(ok: bool, message: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(message.to_string()) }
}

pub fn self_test() -> i32 {
    let mut passed = 0;
    let mut failures = Vec::new();
    macro_rules! check {
        ($condition:expr, $message:expr) => {
            match check($condition, $message) {
                Ok(()) => passed += 1,
                Err(error) => failures.push(error),
            }
        };
    }

    check!(Tool::ALL.len() == 9, "nine platform tools");
    check!(Tool::Steam.package(PackageSource::Apt)[0] == "steam-installer", "Steam APT package");
    check!(Tool::GameMode.package(PackageSource::Pacman).contains(&"lib32-gamemode"), "32-bit GameMode package");
    check!(Tool::MangoHud.package(PackageSource::Pacman).contains(&"lib32-mangohud"), "32-bit MangoHud package");
    let plan = install_plan(Tool::MangoHud, PackageSource::Pacman, true).unwrap();
    check!(plan.program == "pkexec", "install uses authentication helper");
    check!(plan.args.join(" ") == "pacman -S --needed --noconfirm mangohud lib32-mangohud", "exact pacman install argv");
    check!(install_plan(Tool::Proton, PackageSource::Pacman, true).is_err(), "Proton is never package-installed");
    check!(install_plan(Tool::GeProton, PackageSource::Pacman, true).is_err(), "GE-Proton is never package-installed");
    check!(install_plan(Tool::Wine, PackageSource::Unknown, false).is_err(), "no package manager is explained");

    let folders = r#"
"libraryfolders"
{
    "0" { "path" "/home/aether/.local/share/Steam" "apps" { "730" "38100000000" } }
    "1" { "path" "/mnt/games/SteamLibrary" }
}
"#;
    check!(parse_library_folders(folders) == vec![PathBuf::from("/home/aether/.local/share/Steam"), PathBuf::from("/mnt/games/SteamLibrary")], "library folders parsed");
    let app = r#"
"AppState"
{
    "appid" "1245620"
    "name" "ELDEN RING"
    "StateFlags" "4"
    "installdir" "ELDEN RING"
    "SizeOnDisk" "51200000000"
    "LastPlayed" "1796000000"
    "buildid" "17421000"
}
"#;
    let manifest = parse_app_manifest(app).unwrap();
    check!(manifest.appid == "1245620", "appid");
    check!(manifest.name == "ELDEN RING", "game name");
    check!(manifest.size == 51_200_000_000, "game size");
    check!(manifest.last_played == 1_796_000_000, "last played");
    check!(manifest.installdir == "ELDEN RING", "install dir");
    check!(parse_app_manifest("\"AppState\" { \"name\" \"No id\" }").is_none(), "invalid manifest rejected");

    check!(Compatibility::ALL.len() == 4, "four compatibility reports");
    check!(Compatibility::from_key("nolaunch") == Compatibility::NoLaunch, "compatibility key");
    check!(PowerProfile::from_key("power-saver") == PowerProfile::PowerSaver, "power key");

    let json = r#"[{"name":"DP-1","modes":[{"width":2560,"height":1440,"refresh":143999,"current":true},{"width":1920,"height":1080,"refresh":60000}]}]"#;
    let outputs = parse_wlr_outputs(json);
    check!(outputs.len() == 1, "one output");
    check!(outputs[0].modes.len() == 2, "two modes");
    check!(outputs[0].current.as_ref().unwrap().refresh > 143.0, "current refresh");
    let (program, args) = refresh_args("DP-1", &outputs[0].modes[1]).unwrap();
    check!(program == "wlr-randr", "refresh program");
    check!(args == vec!["--output", "DP-1", "--mode", "1920x1080@60.000Hz"], "refresh argv");
    check!(parse_wlr_outputs("not json").is_empty(), "invalid JSON rejected");

    let csv = "fps,frametime,cpu_load,gpu_load\n100,10.0,40,60\n80,12.5,50,70\n50,20.0,60,80\n200,5.0,30,50\n25,40.0,45,65\n";
    let metrics = parse_mangohud_csv(csv);
    check!(metrics.samples.len() == 5, "five frame samples");
    check!((metrics.average_fps - 57.143).abs() < 0.01, "average fps from frame time");
    check!(metrics.p99_ms >= 40.0, "99th percentile frame time");
    check!(metrics.cpu_load == Some(45.0), "average CPU load");
    check!(metrics.gpu_load == Some(65.0), "average GPU load");
    check!(metrics.stutter_percent > 0.0, "stutter is counted");
    check!(parse_mangohud_csv("fps,frametime\n").samples.is_empty(), "empty log is empty metrics");
    check!(parse_mangohud_csv("a,b\n1,2\n").samples.is_empty(), "unknown header refused");

    let devices = r#"
I: Bus=0003 Vendor=054c Product=0ce6 Version=0111
N: Name="Sony Interactive Entertainment DualSense Wireless Controller"
H: Handlers=event18 js0

I: Bus=0003 Vendor=0000 Product=0000 Version=0000
N: Name="AT Translated Set 2 keyboard"
H: Handlers=sysrq kbd event3
"#;
    let controllers = parse_input_devices(devices);
    check!(controllers.len() == 1, "one gamepad detected");
    check!(controllers[0].event == "/dev/input/event18", "event device");
    check!(controllers[0].js.as_deref() == Some("js0"), "joystick device");
    check!(controllers[0].vendor == "054c", "vendor");
    let event = parse_evtest_line("Event: time 1.0, type 1 (EV_KEY), code 304 (BTN_SOUTH), value 1").unwrap();
    check!(event.code == 304 && event.name.contains("South"), "button event parsed");
    check!(parse_evtest_line("type 3 (EV_ABS), code 0, value 128").is_none(), "axes are not buttons");
    check!(MAPPING_ROLES.len() == 12, "twelve mapping roles");
    check!(default_mapping()["South"] == 304, "default south button");
    check!(cycle_mapping(318) != 318, "mapping cycles");
    check!(button_name(311) == "Right bumper", "button names");

    let overlay = Overlay::default();
    let config = overlay.config(Some(120));
    check!(config.contains("fps"), "overlay fps");
    check!(config.contains("frame_timing"), "overlay graph");
    check!(config.contains("fps_limit=120"), "overlay frame limit");
    check!(!config.contains("cpu_stats"), "CPU stats off by default");
    check!(Overlay { enabled: false, ..Overlay::default() }.config(None).contains("font_size"), "config is still well formed");

    let support = Support { steam_binary: true, gamemode: true, mangohud: true, ..Support::default() };
    let game = demo_game("1245620", "ELDEN RING", 1, 0, Compatibility::Unknown, "Steam default", true);
    let launch = launch_plan(&game, &overlay, Some(120), true, &support).unwrap();
    check!(launch.program == "env", "launch avoids a shell");
    check!(launch.args[0] == "MANGOHUD=1", "overlay environment first");
    check!(launch.args.iter().any(|arg| arg == "gamemoderun"), "GameMode wrapper used");
    check!(launch.args.windows(2).any(|pair| pair == ["-applaunch", "1245620"]), "Steam app launch");
    check!(launch.display().contains("MANGOHUD_CONFIG="), "overlay config shown");
    let no_steam = launch_plan(&game, &overlay, None, true, &Support::default());
    check!(no_steam.is_err(), "launch refuses without Steam");

    let mut saved = SavedGaming::default();
    saved.games.push(SavedGame {
        appid: "730".into(),
        compat: "nolaunch".into(),
        proton: "Steam default".into(),
        gamemode: false,
        overlay: false,
        launch_args: String::new(),
    });
    saved.mapping.insert("South".into(), 305);
    let dir = std::env::temp_dir().join(format!("aether-gaming-selftest-{}", std::process::id()));
    let path = dir.join("gaming.conf");
    let wrote = save_to(&path, &saved).is_ok();
    let loaded = load_from(&path);
    check!(wrote, "settings write");
    check!(loaded.games.len() == 1 && loaded.games[0].appid == "730", "settings round trip");
    check!(loaded.mapping["South"] == 305, "mapping round trip");
    let _ = std::fs::remove_dir_all(&dir);

    let demo = demo_gaming();
    check!(demo.games.len() == 4, "demo library");
    check!(demo.support.ge_proton().len() == 1, "demo GE-Proton");
    check!(demo.controllers.len() == 2, "demo controllers");
    check!(demo.metrics.as_ref().map(|metrics| metrics.samples.len()).unwrap_or(0) == 240, "demo frame graph");
    check!(demo.session.is_none(), "demo starts no session");
    check!(demo.pending.is_none(), "demo has no pending action");

    for failure in &failures {
        println!("FAIL: {failure}");
    }
    println!("gaming self-test: {passed} passed, {} failed", failures.len());
    if failures.is_empty() { 0 } else { 1 }
}
