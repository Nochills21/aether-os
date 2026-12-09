//! Integration tests for the optional Aether Gaming engine.
//!
//! They use scripted command output and temporary Steam libraries, so they run
//! on a machine without Steam, a GPU, Proton, a controller or a Linux session.
//! They prove the library reads, launch/approval boundaries, Gaming Mode
//! restore, runtime policy, frame-time analysis and settings isolation.

use aether_shell::gaming::{
    collect_support, cycle_mapping, default_mapping, launch_plan, load_from, parse_app_manifest,
    parse_evtest_line, parse_input_devices, parse_library_folders, parse_mangohud_csv,
    metrics_dir, parse_wlr_outputs, refresh_args, save_to, scan_games, Compatibility, Controller,
    Game, Gaming, Metrics, Overlay, PackageSource, PowerProfile, ScriptRunner, Support, Tool,
    ToolState,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

fn runner() -> Arc<ScriptRunner> {
    Arc::new(ScriptRunner::new())
}

fn support() -> Support {
    Support {
        steam_root: Some(PathBuf::from("/tmp/Steam")),
        steam_binary: true,
        libraries: vec![PathBuf::from("/tmp/Steam")],
        proton: Vec::new(),
        wine: false,
        umu: false,
        gamemode: true,
        mangohud: true,
        evtest: true,
        pgrep: true,
        power_profiles: true,
        power_current: "balanced".into(),
        source: PackageSource::Pacman,
        pkexec: true,
        wlr_randr: true,
    }
}

fn game() -> Game {
    Game {
        appid: "1245620".into(),
        name: "ELDEN RING".into(),
        library: PathBuf::from("/tmp/Steam"),
        installdir: "ELDEN RING".into(),
        size: 51_000_000_000,
        last_played: 1_796_000_000,
        buildid: "17421000".into(),
        prefix: PathBuf::from("/tmp/Steam/steamapps/compatdata/1245620"),
        prefix_exists: true,
        compat: Compatibility::Unknown,
        proton: "Steam default".into(),
        gamemode: true,
        overlay: true,
        launch_args: String::new(),
    }
}

fn fixture(runner: Arc<ScriptRunner>, games: Vec<Game>) -> Gaming {
    let tools: Vec<ToolState> = Tool::ALL
        .iter()
        .map(|tool| ToolState {
            tool: *tool,
            installed: !matches!(tool, Tool::Wine | Tool::Umu),
            version: if *tool == Tool::Proton { "Proton 11.0-3".into() } else { String::new() },
            detail: tool.summary().into(),
        })
        .collect();
    Gaming::fixture(runner, support(), tools, games, Vec::new(), vec![], None)
}

#[test]
fn parses_steam_libraries_and_manifests() {
    let folders = r#"
"libraryfolders"
{
    "0" { "path" "/home/aether/.local/share/Steam" "apps" { "730" "38100000000" } }
    "1" { "path" "/mnt/games/SteamLibrary" }
}
"#;
    assert_eq!(
        parse_library_folders(folders),
        vec![PathBuf::from("/home/aether/.local/share/Steam"), PathBuf::from("/mnt/games/SteamLibrary")]
    );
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
    assert_eq!(manifest.appid, "1245620");
    assert_eq!(manifest.name, "ELDEN RING");
    assert_eq!(manifest.size, 51_200_000_000);
    assert_eq!(manifest.last_played, 1_796_000_000);
    assert_eq!(manifest.installdir, "ELDEN RING");
    assert!(parse_app_manifest("\"AppState\" { \"name\" \"missing id\" }").is_none());
    assert!(parse_library_folders("not a library").is_empty());
}

#[test]
fn scans_installed_games_and_ignores_runtime_manifests() {
    let root = std::env::temp_dir().join(format!("aether-gaming-library-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let steamapps = root.join("steamapps");
    std::fs::create_dir_all(&steamapps).unwrap();
    std::fs::write(
        steamapps.join("appmanifest_1245620.acf"),
        "\"AppState\" { \"appid\" \"1245620\" \"name\" \"ELDEN RING\" \"installdir\" \"ELDEN RING\" \"SizeOnDisk\" \"51200000000\" \"LastPlayed\" \"1796000000\" \"buildid\" \"1\" }",
    )
    .unwrap();
    std::fs::write(
        steamapps.join("appmanifest_1493710.acf"),
        "\"AppState\" { \"appid\" \"1493710\" \"name\" \"Proton Experimental\" \"installdir\" \"Proton - Experimental\" }",
    )
    .unwrap();
    std::fs::create_dir_all(steamapps.join("compatdata/1245620")).unwrap();
    let games = scan_games(&Support { libraries: vec![root.clone()], ..Support::default() });
    assert_eq!(games.len(), 1, "runtime manifests are not games");
    assert_eq!(games[0].name, "ELDEN RING");
    assert!(games[0].prefix_exists);
    assert!(games[0].prefix.ends_with("compatdata/1245620"));
    assert_eq!(games[0].size_label(), "47.7 GiB");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn probes_runtime_tools_and_package_source() {
    let runner = runner();
    runner.add("pacman -V", 0, "Pacman v7.0.0");
    runner.add("pkexec --version", 0, "pkexec 126");
    runner.add("powerprofilesctl get", 0, "performance\n");
    runner.add("wine --version", 0, "wine-10.0\n");
    runner.add("gamemoderun --version", 0, "gamemoderun 1.8.2\n");
    runner.add("mangohud --version", 0, "0.8.4\n");
    runner.add("evtest --version", 0, "evtest 1.35\n");
    runner.add("pgrep --version", 0, "pgrep from procps-ng\n");
    runner.add("wlr-randr --version", 0, "wlr-randr 0.4.0\n");
    let support = collect_support(runner.as_ref());
    assert_eq!(support.source, PackageSource::Pacman);
    assert!(support.pkexec);
    assert!(support.wine && support.gamemode && support.mangohud && support.evtest && support.pgrep);
    assert!(support.power_profiles);
    assert_eq!(support.power_current, "performance");
    assert!(support.umu == false);
}

#[test]
fn installs_only_supported_unmanaged_tools() {
    let plan = aether_shell::gaming::install_plan(Tool::GameMode, PackageSource::Pacman, true).unwrap();
    assert_eq!(plan.program, "pkexec");
    assert_eq!(plan.args.join(" "), "pacman -S --needed --noconfirm gamemode lib32-gamemode");
    assert!(!plan.display().contains("curl"));
    assert!(!plan.display().contains("sh -c"));
    assert!(aether_shell::gaming::install_plan(Tool::Proton, PackageSource::Pacman, true).is_err());
    assert!(aether_shell::gaming::install_plan(Tool::GeProton, PackageSource::Pacman, true).is_err());
    assert!(aether_shell::gaming::install_plan(Tool::Steam, PackageSource::Unknown, false).is_err());
}

#[test]
fn overlay_options_are_explicit() {
    let overlay = Overlay { enabled: true, fps: true, frametime: true, cpu: true, gpu: false, graph: true };
    let config = overlay.config(Some(144));
    assert!(config.contains("fps"));
    assert!(config.contains("cpu_stats"));
    assert!(!config.contains("gpu_stats"));
    assert!(config.contains("fps_limit=144"));
}

#[test]
fn launch_plan_uses_no_shell_and_respects_gamemode() {
    let overlay = Overlay::default();
    let plan = launch_plan(&game(), &overlay, Some(120), true, &support()).unwrap();
    assert_eq!(plan.program, "env");
    assert_eq!(plan.args[0], "MANGOHUD=1");
    let overlay_config = plan.args.iter().find(|arg| arg.starts_with("MANGOHUD_CONFIG=")).unwrap();
    assert!(overlay_config.contains("fps,frametime,frame_timing"));
    assert!(overlay_config.contains("fps_limit=120"));
    assert!(overlay_config.contains("output_folder="));
    assert!(overlay_config.contains("autostart_log=1"));
    assert!(plan.args.iter().any(|arg| arg == "gamemoderun"));
    assert!(plan.args.windows(2).any(|pair| pair == ["-applaunch", "1245620"]));
    assert!(!plan.display().contains(';'));
    let no_shell = launch_plan(&game(), &overlay, None, false, &Support::default());
    assert!(no_shell.is_err());
    let no_gm = launch_plan(&game(), &overlay, None, true, &Support { gamemode: false, ..support() }).unwrap();
    assert!(!no_gm.uses_gamemode);
    assert!(no_gm.args.iter().any(|arg| arg == "steam"));
}

#[test]
fn launch_requires_approval_and_runs_the_exact_plan() {
    let runner = runner();
    runner.add("powerprofilesctl set performance", 0, "");
    let config = Overlay::default().config_with_dir(None, Some(&metrics_dir()));
    let env_command = format!("env MANGOHUD=1 MANGOHUD_CONFIG={config} gamemoderun steam -applaunch 1245620");
    runner.add(&env_command, 0, "");
    let mut state = fixture(runner.clone(), vec![game()]);
    state.select(0);
    state.request_launch();
    assert!(state.pending.is_some());
    assert!(runner.calls().is_empty(), "nothing runs before approval");
    state.approve();
    for _ in 0..50 {
        state.poll();
        if runner.calls().iter().any(|call| call == &env_command) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(runner.calls()[0], "powerprofilesctl set performance");
    assert!(runner.calls().iter().any(|call| call == &env_command));
    assert!(!runner.calls().iter().any(|call| call.contains("kill") || call.contains("pkill")));
}

#[test]
fn gaming_mode_restores_the_previous_power_profile() {
    let runner = runner();
    runner.add("powerprofilesctl set performance", 0, "");
    runner.add("powerprofilesctl set balanced", 0, "");
    let config = Overlay::default().config_with_dir(None, Some(&metrics_dir()));
    runner.add(&format!("env MANGOHUD=1 MANGOHUD_CONFIG={config} gamemoderun steam -applaunch 1245620"), 0, "");
    let mut state = fixture(runner.clone(), vec![game()]);
    state.select(0);
    state.request_launch();
    state.approve();
    std::thread::sleep(Duration::from_millis(30));
    state.poll();
    assert!(state.session_active());
    state.end_session(true);
    assert!(!state.session_active());
    assert!(runner.calls().iter().any(|call| call == "powerprofilesctl set balanced"));
}

#[test]
fn cancelling_an_approval_runs_nothing() {
    let runner = runner();
    let mut state = fixture(runner.clone(), vec![game()]);
    state.select(0);
    state.request_launch();
    state.cancel_pending();
    state.poll();
    assert!(state.pending.is_none());
    assert!(runner.calls().is_empty());
}

#[test]
fn parses_mangohud_frame_times_and_utilization() {
    let csv = "fps,frametime,cpu_load,gpu_load\n100,10.0,40,60\n80,12.5,50,70\n50,20.0,60,80\n200,5.0,30,50\n25,40.0,45,65\n";
    let metrics = parse_mangohud_csv(csv);
    assert_eq!(metrics.samples.len(), 5);
    assert!((metrics.average_fps - 57.143).abs() < 0.01);
    assert!(metrics.p99_ms >= 40.0);
    assert_eq!(metrics.cpu_load, Some(45.0));
    assert_eq!(metrics.gpu_load, Some(65.0));
    assert!(metrics.stutter_percent > 0.0);
    assert!(parse_mangohud_csv("fps,frametime\n").samples.is_empty());
    assert!(parse_mangohud_csv("os,cpu\n1,2\n").samples.is_empty());
    let metrics = Metrics { source: "/tmp/log.csv".into(), ..Default::default() };
    assert!(metrics.samples.is_empty());
}

#[test]
fn parses_controllers_and_button_events_without_remapping() {
    let devices = r#"
I: Bus=0003 Vendor=054c Product=0ce6 Version=0111
N: Name="Sony Interactive Entertainment DualSense Wireless Controller"
H: Handlers=event18 js0

I: Bus=0003 Vendor=0000 Product=0000 Version=0000
N: Name="AT Translated Set 2 keyboard"
H: Handlers=sysrq kbd event3
"#;
    let controllers: Vec<Controller> = parse_input_devices(devices);
    assert_eq!(controllers.len(), 1);
    assert_eq!(controllers[0].event, "/dev/input/event18");
    assert_eq!(controllers[0].js.as_deref(), Some("js0"));
    assert_eq!(controllers[0].vendor, "054c");
    let event = parse_evtest_line("Event: time 1.0, type 1 (EV_KEY), code 304 (BTN_SOUTH), value 1").unwrap();
    assert_eq!(event.code, 304);
    assert!(event.name.contains("South"));
    assert!(parse_evtest_line("type 3 (EV_ABS), code 0, value 128").is_none());
    assert_eq!(default_mapping()["South"], 304);
    assert_ne!(cycle_mapping(318), 318);
}

#[test]
fn refresh_arguments_match_wlr_randr() {
    let json = r#"[{"name":"DP-1","modes":[{"width":2560,"height":1440,"refresh":143999,"current":true},{"width":1920,"height":1080,"refresh":60000}]}]"#;
    let outputs = parse_wlr_outputs(json);
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs[0].modes.len(), 2);
    assert!(outputs[0].current.as_ref().unwrap().refresh > 143.0);
    let (program, args) = refresh_args("DP-1", &outputs[0].modes[1]).unwrap();
    assert_eq!(program, "wlr-randr");
    assert_eq!(args, vec!["--output", "DP-1", "--mode", "1920x1080@60.000Hz"]);
    assert!(parse_wlr_outputs("not json").is_empty());
}

#[test]
fn settings_round_trip_outside_game_folders() {
    let dir = std::env::temp_dir().join(format!("aether-gaming-config-{}", std::process::id()));
    let path = dir.join("gaming.conf");
    let mut saved = aether_shell::gaming::SavedGaming::default();
    saved.games.push(aether_shell::gaming::SavedGame {
        appid: "730".into(),
        compat: "nolaunch".into(),
        proton: "Steam default".into(),
        gamemode: false,
        overlay: false,
        launch_args: String::new(),
    });
    saved.mapping.insert("South".into(), 305);
    saved.power = "balanced".into();
    save_to(&path, &saved).unwrap();
    let loaded = load_from(&path);
    assert_eq!(loaded.games.len(), 1);
    assert_eq!(loaded.games[0].appid, "730");
    assert_eq!(loaded.mapping["South"], 305);
    assert_eq!(loaded.power, "balanced");
    assert!(path.starts_with(std::env::temp_dir()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn approvals_do_not_run_expensive_actions_before_consent() {
    let runner = runner();
    let mut state = fixture(runner.clone(), vec![game()]);
    state.request_install(Tool::MangoHud);
    assert!(state.pending.is_some());
    assert!(runner.calls().is_empty());
    state.cancel_pending();
    assert!(runner.calls().is_empty());
}

#[test]
fn power_profiles_are_labels_not_firmware_changes() {
    assert_eq!(PowerProfile::Performance.key(), "performance");
    assert_eq!(PowerProfile::Balanced.key(), "balanced");
    assert_eq!(PowerProfile::PowerSaver.key(), "power-saver");
    let overlay = Overlay::default().config(None);
    assert!(!overlay.contains("clock"));
    assert!(!overlay.contains("voltage"));
    assert!(launch_plan(&game(), &Overlay::default(), None, true, &support()).unwrap().display().find("nvidia-smi").is_none());
}
