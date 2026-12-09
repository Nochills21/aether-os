//! Aether Gaming engine.
//!
//! The window is optional and reads what the machine already has: the Steam
//! library, Proton/GE-Proton compatibility tools, Wine, UMU, DXVK/VKD3D,
//! GameMode, MangoHud, controllers and the compositor's display modes. Nothing
//! is overclocked, no application is terminated, and no security protection is
//! weakened.
//!
//! Steam already gives every Windows game its own `compatdata/<appid>` prefix;
//! Aether reports that path instead of claiming it can move Steam's prefixes.
//! Aether does not rewrite Steam's launch options either — it shows the profile
//! and the launch options the user can apply in Steam, and launches through
//! Steam itself.
//!
//! Frame metrics are read from MangoHud CSV logs. Latency is not invented: there
//! is no portable input-latency counter here, so the UI says "not measured".
//! Gaming mode saves the previous power profile and restores it when the session
//! ends; it never kills the game or any other application.

use crate::store::{RunOutput, Runner};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod support;

#[allow(unused_imports)]
pub use support::{demo_gaming, self_test, ScriptRunner};

pub const REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const GAME_POLL: Duration = Duration::from_secs(5);
const SESSION_MISSES: u8 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Section {
    Overview,
    Library,
    Performance,
    Controllers,
    Runtimes,
    Compatibility,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::Overview,
        Section::Library,
        Section::Performance,
        Section::Controllers,
        Section::Runtimes,
        Section::Compatibility,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Library => "Library",
            Section::Performance => "Performance",
            Section::Controllers => "Controllers",
            Section::Runtimes => "Runtimes",
            Section::Compatibility => "Compatibility",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Section::Overview => "What this machine can play, and the session controls that keep it light.",
            Section::Library => "Installed Steam games, their storage and the profile each one launches with.",
            Section::Performance => "Power, scheduling, overlay, refresh and real frame-time evidence.",
            Section::Controllers => "Detected gamepads, button testing and stored mappings.",
            Section::Runtimes => "Steam, Proton, GE-Proton, Wine, UMU, DXVK, VKD3D-Proton, GameMode and MangoHud.",
            Section::Compatibility => "What Proton can and cannot promise, prefixes, anti-cheat and DRM.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Compatibility {
    #[default]
    Unknown,
    Working,
    Issues,
    NoLaunch,
}

impl Compatibility {
    pub const ALL: [Compatibility; 4] = [Compatibility::Unknown, Compatibility::Working, Compatibility::Issues, Compatibility::NoLaunch];

    pub fn label(self) -> &'static str {
        match self {
            Compatibility::Unknown => "Unverified",
            Compatibility::Working => "Reported working",
            Compatibility::Issues => "Reported issues",
            Compatibility::NoLaunch => "Won't launch",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Compatibility::Unknown => "unknown",
            Compatibility::Working => "working",
            Compatibility::Issues => "issues",
            Compatibility::NoLaunch => "nolaunch",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "working" => Compatibility::Working,
            "issues" => Compatibility::Issues,
            "nolaunch" => Compatibility::NoLaunch,
            _ => Compatibility::Unknown,
        }
    }
}

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tool {
    Steam,
    Proton,
    GeProton,
    Wine,
    Umu,
    Dxvk,
    Vkd3d,
    GameMode,
    MangoHud,
}

impl Tool {
    pub const ALL: [Tool; 9] = [
        Tool::Steam,
        Tool::Proton,
        Tool::GeProton,
        Tool::Wine,
        Tool::Umu,
        Tool::Dxvk,
        Tool::Vkd3d,
        Tool::GameMode,
        Tool::MangoHud,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Steam => "Steam",
            Tool::Proton => "Proton",
            Tool::GeProton => "GE-Proton",
            Tool::Wine => "Wine",
            Tool::Umu => "UMU Launcher",
            Tool::Dxvk => "DXVK",
            Tool::Vkd3d => "VKD3D-Proton",
            Tool::GameMode => "GameMode",
            Tool::MangoHud => "MangoHud",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Tool::Steam => "The store, library and Proton runtime manager.",
            Tool::Proton => "Valve's Wine fork with DXVK and VKD3D-Proton.",
            Tool::GeProton => "Community Proton with extra game fixes; UMU outside Steam.",
            Tool::Wine => "Runs Windows applications without Steam.",
            Tool::Umu => "Runs Proton outside Steam inside the Steam Linux Runtime.",
            Tool::Dxvk => "Direct3D 8–11 to Vulkan; bundled with Proton.",
            Tool::Vkd3d => "Direct3D 12 to Vulkan; bundled with Proton.",
            Tool::GameMode => "Temporarily applies CPU governor and priority hints.",
            Tool::MangoHud => "Vulkan/OpenGL overlay and frame-time logging.",
        }
    }

    /// Tools Steam manages itself cannot be installed by Aether.
    pub fn managed_by_steam(self) -> bool {
        matches!(self, Tool::Proton | Tool::GeProton | Tool::Dxvk | Tool::Vkd3d)
    }

    pub fn package(self, source: PackageSource) -> &'static [&'static str] {
        match (self, source) {
            (Tool::Steam, PackageSource::Pacman) => &["steam"],
            (Tool::Steam, PackageSource::Apt) => &["steam-installer"],
            (Tool::Steam, PackageSource::Dnf) => &["steam"],
            (Tool::Steam, PackageSource::Zypper) => &["steam"],
            (Tool::Wine, _) => &["wine"],
            (Tool::Umu, _) => &["umu-launcher"],
            (Tool::GameMode, PackageSource::Pacman) => &["gamemode", "lib32-gamemode"],
            (Tool::GameMode, _) => &["gamemode"],
            (Tool::MangoHud, PackageSource::Pacman) => &["mangohud", "lib32-mangohud"],
            (Tool::MangoHud, _) => &["mangohud"],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PackageSource {
    Pacman,
    Apt,
    Dnf,
    Zypper,
    #[default]
    Unknown,
}

impl PackageSource {
    pub fn label(self) -> &'static str {
        match self {
            PackageSource::Pacman => "pacman",
            PackageSource::Apt => "APT",
            PackageSource::Dnf => "DNF",
            PackageSource::Zypper => "Zypper",
            PackageSource::Unknown => "no package manager",
        }
    }

    fn program(self) -> &'static str {
        match self {
            PackageSource::Pacman => "pacman",
            PackageSource::Apt => "apt-get",
            PackageSource::Dnf => "dnf",
            PackageSource::Zypper => "zypper",
            PackageSource::Unknown => "",
        }
    }

    fn install_args(self) -> &'static [&'static str] {
        match self {
            PackageSource::Pacman => &["-S", "--needed", "--noconfirm"],
            PackageSource::Apt => &["install", "-y"],
            PackageSource::Dnf => &["install", "-y"],
            PackageSource::Zypper => &["--non-interactive", "install"],
            PackageSource::Unknown => &[],
        }
    }
}

#[derive(Clone, Debug)]
pub struct ToolState {
    pub tool: Tool,
    pub installed: bool,
    pub version: String,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct InstallPlan {
    pub tool: Tool,
    pub program: String,
    pub args: Vec<String>,
    pub detail: String,
}

impl InstallPlan {
    pub fn display(&self) -> String {
        if self.args.is_empty() {
            self.program.clone()
        } else {
            format!("{} {}", self.program, self.args.join(" "))
        }
    }
}

pub fn install_plan(tool: Tool, source: PackageSource, pkexec: bool) -> Result<InstallPlan, String> {
    if tool.managed_by_steam() {
        return Err(format!("{} is managed by Steam; install it through Steam or ProtonUp-Qt.", tool.label()));
    }
    if source == PackageSource::Unknown {
        return Err("No supported package manager (pacman, apt, dnf, zypper) was found.".into());
    }
    let packages = tool.package(source);
    if packages.is_empty() {
        return Err(format!("{} is not packaged for {} here; install it from its upstream project.", tool.label(), source.label()));
    }
    let (program, args) = if pkexec {
        let mut args = vec![source.program().to_string()];
        args.extend(source.install_args().iter().map(|arg| arg.to_string()));
        args.extend(packages.iter().map(|package| package.to_string()));
        ("pkexec".to_string(), args)
    } else {
        let mut args: Vec<String> = source.install_args().iter().map(|arg| arg.to_string()).collect();
        args.extend(packages.iter().map(|package| package.to_string()));
        (source.program().to_string(), args)
    };
    Ok(InstallPlan {
        tool,
        program,
        args,
        detail: format!(
            "{} will install {} from the signed repositories. {}",
            source.label(),
            packages.join(", "),
            if pkexec { "The desktop asks for authentication; Aether never handles your password." } else { "No authentication helper was found." }
        ),
    })
}

// ---------------------------------------------------------------------------
// Support and Steam libraries
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Support {
    pub steam_root: Option<PathBuf>,
    pub steam_binary: bool,
    pub libraries: Vec<PathBuf>,
    pub proton: Vec<ProtonTool>,
    pub wine: bool,
    pub umu: bool,
    pub gamemode: bool,
    pub mangohud: bool,
    pub evtest: bool,
    pub pgrep: bool,
    pub power_profiles: bool,
    pub power_current: String,
    pub source: PackageSource,
    pub pkexec: bool,
    pub wlr_randr: bool,
}

impl Support {
    pub fn ge_proton(&self) -> Vec<&ProtonTool> {
        self.proton.iter().filter(|tool| tool.ge).collect()
    }

    pub fn valve_proton(&self) -> Vec<&ProtonTool> {
        self.proton.iter().filter(|tool| !tool.ge).collect()
    }

    pub fn proton_label(&self) -> String {
        let latest = self.proton.first();
        match latest {
            Some(tool) => tool.name.clone(),
            None => "no Proton installed".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProtonTool {
    pub name: String,
    pub path: PathBuf,
    pub ge: bool,
    pub version: String,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub appid: String,
    pub name: String,
    pub library: PathBuf,
    pub installdir: String,
    pub size: u64,
    pub last_played: u64,
    pub buildid: String,
    pub prefix: PathBuf,
    pub prefix_exists: bool,
    pub compat: Compatibility,
    pub proton: String,
    pub gamemode: bool,
    pub overlay: bool,
    pub launch_args: String,
}

impl Game {
    pub fn size_label(&self) -> String {
        format_bytes(self.size)
    }

    pub fn last_played_label(&self) -> String {
        if self.last_played == 0 {
            "never played".into()
        } else {
            format_epoch(self.last_played)
        }
    }

    pub fn folder(&self) -> PathBuf {
        self.library.join("steamapps").join("common").join(&self.installdir)
    }

    pub fn compatibility_note(&self) -> &'static str {
        match self.compat {
            Compatibility::Unknown => "Aether has not verified this game; anti-cheat or DRM may block it.",
            Compatibility::Working => "You reported this game works; that is not a guarantee.",
            Compatibility::Issues => "You reported issues; try another Proton version in Steam.",
            Compatibility::NoLaunch => "You reported this game does not launch under Proton.",
        }
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn format_epoch(seconds: u64) -> String {
    use chrono::TimeZone;
    chrono::Local
        .timestamp_opt(seconds as i64, 0)
        .single()
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "unknown".into())
}

// ---------------------------------------------------------------------------
// Minimal Valve KeyValues parser
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Vdf {
    Str(String),
    Map(BTreeMap<String, Vdf>),
}

impl Vdf {
    fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Map(map) => map.get(key),
            _ => None,
        }
    }

    fn string(&self) -> Option<&str> {
        match self {
            Vdf::Str(value) => Some(value),
            _ => None,
        }
    }

}

fn vdf_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
        } else if ch == '/' && chars.get(index + 1) == Some(&'/') {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
        } else if ch == '{' || ch == '}' {
            tokens.push(ch.to_string());
            index += 1;
        } else if ch == '"' {
            index += 1;
            let mut value = String::new();
            while index < chars.len() {
                match chars[index] {
                    '\\' if index + 1 < chars.len() => {
                        value.push(chars[index + 1]);
                        index += 2;
                    }
                    '"' => {
                        index += 1;
                        break;
                    }
                    other => {
                        value.push(other);
                        index += 1;
                    }
                }
            }
            tokens.push(value);
        } else {
            let mut value = String::new();
            while index < chars.len() && !chars[index].is_whitespace() && chars[index] != '{' && chars[index] != '}' {
                value.push(chars[index]);
                index += 1;
            }
            tokens.push(value);
        }
    }
    tokens
}

fn parse_vdf_tokens(tokens: &[String], index: &mut usize) -> BTreeMap<String, Vdf> {
    let mut map = BTreeMap::new();
    while *index < tokens.len() {
        let key = tokens[*index].clone();
        if key == "}" {
            *index += 1;
            break;
        }
        if key == "{" {
            *index += 1;
            continue;
        }
        *index += 1;
        if *index >= tokens.len() {
            break;
        }
        if tokens[*index] == "{" {
            *index += 1;
            let child = parse_vdf_tokens(tokens, index);
            map.insert(key, Vdf::Map(child));
        } else if tokens[*index] == "}" {
            *index += 1;
            break;
        } else {
            map.insert(key, Vdf::Str(tokens[*index].clone()));
            *index += 1;
        }
    }
    map
}

fn parse_vdf(text: &str) -> Vdf {
    let tokens = vdf_tokens(text);
    let mut index = 0;
    Vdf::Map(parse_vdf_tokens(&tokens, &mut index))
}

/// All library root paths in `libraryfolders.vdf`, including the Steam root.
pub fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    let root = parse_vdf(text);
    let mut paths = Vec::new();
    fn walk(value: &Vdf, paths: &mut Vec<PathBuf>) {
        match value {
            Vdf::Map(map) => {
                for (key, child) in map {
                    if key == "path" {
                        if let Some(path) = child.string() {
                            paths.push(PathBuf::from(path));
                        }
                    }
                    walk(child, paths);
                }
            }
            Vdf::Str(_) => {}
        }
    }
    walk(&root, &mut paths);
    paths.sort();
    paths.dedup();
    paths
}

#[derive(Clone, Debug, Default)]
pub struct Manifest {
    pub appid: String,
    pub name: String,
    pub installdir: String,
    pub size: u64,
    pub last_played: u64,
    pub buildid: String,
    pub state_flags: u64,
}

pub fn parse_app_manifest(text: &str) -> Option<Manifest> {
    let root = parse_vdf(text);
    let state = root.get("AppState")?;
    let number = |key: &str| state.get(key).and_then(Vdf::string).and_then(|value| value.parse().ok()).unwrap_or(0);
    let string = |key: &str| state.get(key).and_then(Vdf::string).unwrap_or("").to_string();
    let manifest = Manifest {
        appid: string("appid"),
        name: string("name"),
        installdir: string("installdir"),
        size: number("SizeOnDisk"),
        last_played: number("LastPlayed"),
        buildid: string("buildid"),
        state_flags: number("StateFlags"),
    };
    if manifest.appid.is_empty() || manifest.name.is_empty() {
        None
    } else {
        Some(manifest)
    }
}

fn steam_roots() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut roots = Vec::new();
    if let Ok(value) = std::env::var("AETHER_STEAM_ROOT") {
        roots.push(PathBuf::from(value));
    }
    if let Some(home) = &home {
        for path in [
            home.join(".local/share/Steam"),
            home.join(".steam/steam"),
            home.join(".steam/root"),
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        ] {
            if path.join("steamapps").is_dir() {
                roots.push(path);
            }
        }
    }
    roots.sort();
    roots.dedup();
    roots
}

fn first_existing(paths: &[&str]) -> bool {
    paths.iter().any(|path| Path::new(path).exists())
}

pub fn collect_support(runner: &dyn Runner) -> Support {
    let steam_root = steam_roots().into_iter().next();
    let steam_binary = first_existing(&[
        "/usr/bin/steam",
        "/usr/games/steam",
        "/var/lib/flatpak/exports/bin/com.valvesoftware.Steam",
    ]);
    let mut libraries = Vec::new();
    if let Some(root) = &steam_root {
        libraries.push(root.clone());
        if let Ok(text) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            libraries.extend(parse_library_folders(&text));
        }
    }
    libraries.sort();
    libraries.dedup();
    libraries.retain(|path| path.join("steamapps").is_dir());

    let mut proton = Vec::new();
    for library in &libraries {
        scan_proton(&library.join("steamapps").join("common"), &mut proton);
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for base in [home.join(".steam/steam/compatibilitytools.d"), home.join(".local/share/Steam/compatibilitytools.d")] {
            scan_proton(&base, &mut proton);
        }
    }
    proton.sort_by(|a, b| b.name.cmp(&a.name));
    proton.dedup_by(|a, b| a.path == b.path);

    let source = if exists(runner, "pacman", &["-V"]) {
        PackageSource::Pacman
    } else if exists(runner, "apt-get", &["--version"]) {
        PackageSource::Apt
    } else if exists(runner, "dnf", &["--version"]) {
        PackageSource::Dnf
    } else if exists(runner, "zypper", &["--version"]) {
        PackageSource::Zypper
    } else {
        PackageSource::Unknown
    };
    let power_current = runner
        .run("powerprofilesctl", &["get"])
        .ok()
        .filter(|out| out.code == 0)
        .map(|out| out.stdout.trim().to_string())
        .unwrap_or_default();
    Support {
        steam_root,
        steam_binary,
        libraries,
        proton,
        wine: exists(runner, "wine", &["--version"]),
        umu: exists(runner, "umu-run", &["--version"]) || Path::new("/usr/bin/umu-run").exists(),
        gamemode: exists(runner, "gamemoderun", &["--version"]),
        mangohud: exists(runner, "mangohud", &["--version"]),
        evtest: exists(runner, "evtest", &["--version"]),
        pgrep: exists(runner, "pgrep", &["--version"]),
        power_profiles: !power_current.is_empty(),
        power_current,
        source,
        pkexec: exists(runner, "pkexec", &["--version"]),
        wlr_randr: exists(runner, "wlr-randr", &["--version"]),
    }
}

fn scan_proton(dir: &Path, out: &mut Vec<ProtonTool>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
        let lower = name.to_lowercase();
        if !lower.contains("proton") {
            continue;
        }
        if !path.join("proton").exists() && !path.join("files/bin/wine").exists() {
            continue;
        }
        let ge = lower.contains("ge-proton") || lower.contains("ge_proton");
        let version = std::fs::read_to_string(path.join("version")).unwrap_or_default();
        out.push(ProtonTool {
            name: name.clone(),
            path,
            ge,
            version: if version.trim().is_empty() { name } else { version.trim().to_string() },
        });
    }
}

fn exists(runner: &dyn Runner, program: &str, args: &[&str]) -> bool {
    runner.run(program, args).map(|out| out.code == 0).unwrap_or(false)
}

pub fn collect_tools(runner: &dyn Runner, support: &Support) -> Vec<ToolState> {
    let git_bundled = !support.proton.is_empty();
    Tool::ALL
        .iter()
        .map(|tool| {
            let (installed, version, detail) = match tool {
                Tool::Steam => (
                    support.steam_root.is_some() && support.steam_binary,
                    support.steam_root.as_ref().map(|root| root.display().to_string()).unwrap_or_default(),
                    "Library and Proton are managed by Steam.".to_string(),
                ),
                Tool::Proton => (
                    !support.valve_proton().is_empty(),
                    support.valve_proton().first().map(|tool| tool.version.clone()).unwrap_or_default(),
                    "Installed through Steam; Aether does not replace it.".to_string(),
                ),
                Tool::GeProton => (
                    !support.ge_proton().is_empty(),
                    support.ge_proton().first().map(|tool| tool.version.clone()).unwrap_or_default(),
                    "Community build; use through Steam compatibilitytools.d or UMU.".to_string(),
                ),
                Tool::Wine => (support.wine, runner.run("wine", &["--version"]).ok().map(|out| first_line(&out.stdout)).unwrap_or_default(), "Standalone Wine for non-Steam applications.".to_string()),
                Tool::Umu => (support.umu, String::new(), "Supported way to run Proton outside Steam in the Steam Linux Runtime.".to_string()),
                Tool::Dxvk => (git_bundled, String::new(), "Bundled with Proton/GE-Proton; no separate install is required.".to_string()),
                Tool::Vkd3d => (git_bundled, String::new(), "Bundled with Proton/GE-Proton for Direct3D 12.".to_string()),
                Tool::GameMode => (support.gamemode, String::new(), "CPU governor and process priority hints through its daemon.".to_string()),
                Tool::MangoHud => (support.mangohud, String::new(), "Overlay and CSV frame-time logging.".to_string()),
            };
            ToolState { tool: *tool, installed, version, detail }
        })
        .collect()
}

fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("").chars().take(80).collect()
}

pub fn scan_games(support: &Support) -> Vec<Game> {
    let mut games = Vec::new();
    for library in &support.libraries {
        let steamapps = library.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&steamapps) else { continue };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let Some(manifest) = parse_app_manifest(&text) else { continue };
            let lower = manifest.name.to_lowercase();
            if lower.contains("steam linux runtime")
                || lower.starts_with("proton")
                || lower.contains("steamworks common redistributables")
            {
                continue;
            }
            let prefix = steamapps.join("compatdata").join(&manifest.appid);
            games.push(Game {
                appid: manifest.appid,
                name: manifest.name,
                library: library.clone(),
                installdir: manifest.installdir,
                size: manifest.size,
                last_played: manifest.last_played,
                buildid: manifest.buildid,
                prefix_exists: prefix.is_dir(),
                prefix,
                compat: Compatibility::Unknown,
                proton: "Steam default".into(),
                gamemode: true,
                overlay: true,
                launch_args: String::new(),
            });
        }
        if games.len() > 80 {
            break;
        }
    }
    games.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.name.cmp(&b.name)));
    games
}

// ---------------------------------------------------------------------------
// Display, metrics, controllers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DisplayMode {
    pub width: u32,
    pub height: u32,
    pub refresh: f64,
    pub current: bool,
}

impl DisplayMode {
    pub fn label(&self) -> String {
        format!("{}×{} @ {:.0} Hz", self.width, self.height, self.refresh)
    }

    pub fn wlr_arg(&self) -> String {
        format!("{}x{}@{:.3}Hz", self.width, self.height, self.refresh)
    }
}

#[derive(Clone, Debug)]
pub struct Output {
    pub name: String,
    pub current: Option<DisplayMode>,
    pub modes: Vec<DisplayMode>,
}

pub fn parse_wlr_outputs(text: &str) -> Vec<Output> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let Some(array) = value.as_array() else { return Vec::new() };
    let mut outputs = Vec::new();
    for item in array {
        let Some(name) = item.get("name").and_then(|name| name.as_str()) else { continue };
        let mut modes = Vec::new();
        if let Some(list) = item.get("modes").and_then(|modes| modes.as_array()) {
            for mode in list {
                let width = mode.get("width").and_then(|value| value.as_u64()).unwrap_or(0) as u32;
                let height = mode.get("height").and_then(|value| value.as_u64()).unwrap_or(0) as u32;
                let refresh = mode.get("refresh").and_then(|value| value.as_f64()).unwrap_or(0.0) / 1000.0;
                let current = mode.get("current").and_then(|value| value.as_bool()).unwrap_or(false);
                if width > 0 && height > 0 {
                    modes.push(DisplayMode { width, height, refresh, current });
                }
            }
        }
        let current = modes.iter().find(|mode| mode.current).cloned();
        outputs.push(Output { name: name.to_string(), current, modes });
    }
    outputs
}

pub fn refresh_args(output: &str, mode: &DisplayMode) -> Result<(String, Vec<String>), String> {
    if output.trim().is_empty() {
        return Err("No output selected.".into());
    }
    Ok(("wlr-randr".into(), vec!["--output".into(), output.into(), "--mode".into(), mode.wlr_arg()]))
}

// ---------------------------------------------------------------------------
// MangoHud metrics
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Metrics {
    pub source: String,
    pub samples: Vec<f32>,
    pub average_fps: f64,
    pub one_percent_low: f64,
    pub point_one_percent_low: f64,
    pub median_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub stutter_percent: f64,
    pub cpu_load: Option<f64>,
    pub gpu_load: Option<f64>,
    pub duration_seconds: f64,
}

fn percentile(sorted: &[f32], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = ((sorted.len() - 1) as f64 * fraction).round() as usize;
    sorted[index.min(sorted.len() - 1)] as f64
}

/// Parse the CSV MangoHud writes. It accepts the current header-based format and
/// does not guess columns: it finds `fps` and `frametime` by name.
pub fn parse_mangohud_csv(text: &str) -> Metrics {
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let Some(header) = lines.next() else { return Metrics::default() };
    let columns: Vec<String> = header.split(',').map(|name| name.trim().trim_matches('"').to_lowercase()).collect();
    let find = |name: &str| columns.iter().position(|column| column == name);
    let fps_at = find("fps");
    let frame_at = find("frametime");
    let cpu_at = find("cpu_load");
    let gpu_at = find("gpu_load");
    if fps_at.is_none() && frame_at.is_none() {
        return Metrics::default();
    }
    let mut frames = Vec::new();
    let mut cpu = Vec::new();
    let mut gpu = Vec::new();
    for line in lines {
        let fields: Vec<&str> = line.split(',').collect();
        let value = |index: Option<usize>| index.and_then(|index| fields.get(index)).and_then(|value| value.trim().parse::<f64>().ok());
        let frame = match value(frame_at) {
            Some(frame) if frame > 0.0 => frame,
            _ => match value(fps_at) {
                Some(fps) if fps > 0.0 => 1000.0 / fps,
                _ => continue,
            },
        };
        frames.push(frame as f32);
        if let Some(value) = value(cpu_at) {
            cpu.push(value);
        }
        if let Some(value) = value(gpu_at) {
            gpu.push(value);
        }
        if frames.len() > 20_000 {
            break;
        }
    }
    if frames.is_empty() {
        return Metrics::default();
    }
    let total: f64 = frames.iter().map(|frame| *frame as f64).sum();
    let mean = total / frames.len() as f64;
    let mut sorted = frames.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = percentile(&sorted, 0.5);
    let p95 = percentile(&sorted, 0.95);
    let p99 = percentile(&sorted, 0.99);
    let slow_tail = percentile(&sorted, 0.99);
    let slowest = percentile(&sorted, 0.999);
    let stutters = sorted.iter().filter(|frame| **frame as f64 > median * 2.0).count();
    let mut samples = frames.clone();
    if samples.len() > 240 {
        let step = samples.len() as f64 / 240.0;
        samples = (0..240).map(|index| samples[(index as f64 * step) as usize]).collect();
    }
    let average = |values: &[f64]| if values.is_empty() { None } else { Some(values.iter().sum::<f64>() / values.len() as f64) };
    Metrics {
        source: String::new(),
        samples,
        average_fps: 1000.0 / mean,
        one_percent_low: 1000.0 / slow_tail,
        point_one_percent_low: 1000.0 / slowest,
        median_ms: median,
        p95_ms: p95,
        p99_ms: p99,
        stutter_percent: stutters as f64 * 100.0 / frames.len() as f64,
        cpu_load: average(&cpu),
        gpu_load: average(&gpu),
        duration_seconds: total / 1000.0,
    }
}

pub fn load_latest_metrics(dir: &Path) -> Option<Metrics> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut latest: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.eq_ignore_ascii_case("csv")) != Some(true) {
            continue;
        }
        let modified = entry.metadata().and_then(|meta| meta.modified()).unwrap_or(std::time::UNIX_EPOCH);
        if latest.as_ref().map(|(time, _)| modified > *time).unwrap_or(true) {
            latest = Some((modified, path));
        }
    }
    let (_, path) = latest?;
    let text = std::fs::read_to_string(&path).ok()?;
    let mut metrics = parse_mangohud_csv(&text);
    metrics.source = path.display().to_string();
    if metrics.samples.is_empty() { None } else { Some(metrics) }
}

pub fn metrics_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("AETHER_GAMING_LOG_DIR") {
        return PathBuf::from(dir);
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("aether/gaming/logs");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(".local/share/aether/gaming/logs")
}

// ---------------------------------------------------------------------------
// Controllers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Controller {
    pub name: String,
    pub event: String,
    pub js: Option<String>,
    pub vendor: String,
    pub product: String,
}

pub fn parse_input_devices(text: &str) -> Vec<Controller> {
    let mut controllers = Vec::new();
    for block in text.split("\n\n") {
        let mut name = String::new();
        let mut handlers = String::new();
        let mut vendor = String::new();
        let mut product = String::new();
        for line in block.lines() {
            if let Some(value) = line.strip_prefix("N: Name=") {
                name = value.trim().trim_matches('"').to_string();
            } else if let Some(value) = line.strip_prefix("H: Handlers=") {
                handlers = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix("I: Bus=") {
                let parts: Vec<&str> = value.split_whitespace().collect();
                vendor = parts.iter().find_map(|part| part.strip_prefix("Vendor=")).unwrap_or("").to_string();
                product = parts.iter().find_map(|part| part.strip_prefix("Product=")).unwrap_or("").to_string();
            }
        }
        let lower = name.to_lowercase();
        let known = ["xbox", "dualsense", "dualshock", "controller", "gamepad", "8bitdo", "nintendo", "steam deck"].iter().any(|needle| lower.contains(needle));
        let event = handlers
            .split_whitespace()
            .find(|handler| handler.starts_with("event"))
            .map(|handler| format!("/dev/input/{handler}"));
        let js = handlers.split_whitespace().find(|handler| handler.starts_with("js")).map(str::to_string);
        if let Some(event) = event {
            if known || js.is_some() {
                controllers.push(Controller { name, event, js, vendor, product });
            }
        }
    }
    controllers
}

#[derive(Clone, Debug)]
pub struct ButtonEvent {
    pub code: u32,
    pub name: String,
    pub value: i32,
}

const BUTTON_CODES: &[(u32, &str)] = &[
    (304, "South / A"),
    (305, "East / B"),
    (307, "North / Y"),
    (308, "West / X"),
    (310, "Left bumper"),
    (311, "Right bumper"),
    (314, "Back / Select"),
    (315, "Start"),
    (316, "Guide"),
    (317, "Left stick"),
    (318, "Right stick"),
    (288, "DPad up"),
    (289, "DPad down"),
    (290, "DPad left"),
    (291, "DPad right"),
    (312, "Left trigger"),
    (313, "Right trigger"),
];

pub fn button_name(code: u32) -> &'static str {
    BUTTON_CODES.iter().find(|(value, _)| *value == code).map(|(_, name)| *name).unwrap_or("other button")
}

pub fn parse_evtest_line(line: &str) -> Option<ButtonEvent> {
    if !line.contains("type 1 (EV_KEY)") {
        return None;
    }
    let code = line.split("code ").nth(1)?.split_whitespace().next()?.parse().ok()?;
    let value = line.split("value ").nth(1)?.trim().parse().ok()?;
    Some(ButtonEvent { code, name: button_name(code).to_string(), value })
}

pub const MAPPING_ROLES: [&str; 12] = [
    "South", "East", "North", "West", "L1", "R1", "L2", "R2", "Select", "Start", "L3", "R3",
];

pub fn default_mapping() -> BTreeMap<String, u32> {
    let mut map = BTreeMap::new();
    for (role, code) in [
        ("South", 304),
        ("East", 305),
        ("North", 307),
        ("West", 308),
        ("L1", 310),
        ("R1", 311),
        ("L2", 312),
        ("R2", 313),
        ("Select", 314),
        ("Start", 315),
        ("L3", 317),
        ("R3", 318),
    ] {
        map.insert(role.into(), code);
    }
    map
}

pub fn cycle_mapping(code: u32) -> u32 {
    let index = BUTTON_CODES.iter().position(|(value, _)| *value == code).unwrap_or(0);
    BUTTON_CODES[(index + 1) % BUTTON_CODES.len()].0
}

// ---------------------------------------------------------------------------
// Overlay, profiles and launch
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Overlay {
    pub enabled: bool,
    pub fps: bool,
    pub frametime: bool,
    pub cpu: bool,
    pub gpu: bool,
    pub graph: bool,
}

impl Default for Overlay {
    fn default() -> Self {
        Self { enabled: true, fps: true, frametime: true, cpu: false, gpu: false, graph: true }
    }
}

impl Overlay {
    pub fn config(&self, fps_limit: Option<u32>) -> String {
        self.config_with_dir(fps_limit, None)
    }

    /// Include the MangoHud log destination so the frame graph has real evidence
    /// after a session. Without this, MangoHud writes to its default directory and
    /// Aether would have nothing to read.
    pub fn config_with_dir(&self, fps_limit: Option<u32>, log_dir: Option<&Path>) -> String {
        let mut parts = Vec::new();
        if self.fps {
            parts.push("fps".to_string());
        }
        if self.frametime {
            parts.push("frametime".to_string());
        }
        if self.graph {
            parts.push("frame_timing".to_string());
        }
        if self.cpu {
            parts.push("cpu_stats".to_string());
        }
        if self.gpu {
            parts.push("gpu_stats".to_string());
        }
        parts.push("position=top-left".into());
        parts.push("font_size=20".into());
        if let Some(limit) = fps_limit {
            parts.push(format!("fps_limit={limit}"));
        }
        if let Some(dir) = log_dir {
            parts.push(format!("output_folder={}", dir.display()));
            parts.push("autostart_log=1".into());
        }
        parts.join(",")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PowerProfile {
    Performance,
    #[default]
    Balanced,
    PowerSaver,
}

impl PowerProfile {
    pub const ALL: [PowerProfile; 3] = [PowerProfile::Performance, PowerProfile::Balanced, PowerProfile::PowerSaver];

    pub fn label(self) -> &'static str {
        match self {
            PowerProfile::Performance => "Performance",
            PowerProfile::Balanced => "Balanced",
            PowerProfile::PowerSaver => "Power saver",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            PowerProfile::Performance => "performance",
            PowerProfile::Balanced => "balanced",
            PowerProfile::PowerSaver => "power-saver",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "performance" => PowerProfile::Performance,
            "power-saver" => PowerProfile::PowerSaver,
            _ => PowerProfile::Balanced,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub detail: String,
    pub uses_gamemode: bool,
    pub uses_overlay: bool,
}

impl LaunchPlan {
    pub fn display(&self) -> String {
        let mut parts: Vec<String> = self.env.iter().map(|(key, value)| format!("{key}={value}")).collect();
        parts.push(self.program.clone());
        parts.extend(self.args.iter().cloned());
        parts.join(" ")
    }
}

/// A clean `env` invocation: no shell, no injected launch-option string.
pub fn launch_plan(game: &Game, overlay: &Overlay, fps_limit: Option<u32>, gamemode: bool, support: &Support) -> Result<LaunchPlan, String> {
    if !support.steam_binary {
        return Err("Steam is not installed (or its executable was not found).".into());
    }
    let mut env = Vec::new();
    if overlay.enabled && game.overlay {
        env.push(("MANGOHUD".into(), "1".into()));
        let log_dir = metrics_dir();
        let config = overlay.config_with_dir(fps_limit, Some(&log_dir));
        if !config.is_empty() {
            env.push(("MANGOHUD_CONFIG".into(), config));
        }
    }
    let use_gm = gamemode && game.gamemode && support.gamemode;
    let (program, mut args) = if use_gm {
        ("gamemoderun".to_string(), vec!["steam".to_string()])
    } else {
        ("steam".to_string(), Vec::new())
    };
    args.extend(["-applaunch".to_string(), game.appid.clone()]);
    let mut argv = Vec::new();
    for (key, value) in &env {
        argv.push(format!("{key}={value}"));
    }
    argv.push(program.clone());
    argv.extend(args.iter().cloned());
    Ok(LaunchPlan {
        program: "env".into(),
        args: argv,
        env,
        detail: format!(
            "Steam launches app {}. {}{}",
            game.appid,
            if use_gm { "GameMode wraps the Steam launch. " } else { "" },
            if overlay.enabled && game.overlay { "MangoHud is enabled for the child process." } else { "MangoHud is off." }
        ),
        uses_gamemode: use_gm,
        uses_overlay: overlay.enabled && game.overlay,
    })
}

// ---------------------------------------------------------------------------
// Persistence
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedGame {
    pub appid: String,
    pub compat: String,
    pub proton: String,
    pub gamemode: bool,
    pub overlay: bool,
    pub launch_args: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedGaming {
    pub games: Vec<SavedGame>,
    pub gaming_mode: bool,
    pub power: String,
    pub overlay: OverlaySaved,
    pub fps_limit: Option<u32>,
    pub mapping: BTreeMap<String, u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OverlaySaved {
    pub enabled: bool,
    pub fps: bool,
    pub frametime: bool,
    pub cpu: bool,
    pub gpu: bool,
    pub graph: bool,
}

impl Default for SavedGaming {
    fn default() -> Self {
        Self {
            games: Vec::new(),
            gaming_mode: true,
            power: "performance".into(),
            overlay: OverlaySaved { enabled: true, fps: true, frametime: true, cpu: false, gpu: false, graph: true },
            fps_limit: None,
            mapping: default_mapping(),
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Ok(path) = std::env::var("AETHER_GAMING_CONFIG") {
        return PathBuf::from(path);
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("aether/gaming.conf");
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(".config/aether/gaming.conf")
}

pub fn save_to(path: &Path, saved: &SavedGaming) -> Result<(), String> {
    let text = serde_json::to_string_pretty(saved).map_err(|error| error.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_from(path: &Path) -> SavedGaming {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<SavedGaming>(&text).ok())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum PendingAction {
    Launch(usize),
    Install(Tool),
    Refresh(usize, DisplayMode),
    TestController(usize),
}

#[derive(Clone, Debug)]
pub struct Pending {
    pub title: String,
    pub body: String,
    pub detail: String,
    pub action: PendingAction,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub game: String,
    pub appid: String,
    pub started: Instant,
    pub previous_power: String,
    pub misses: u8,
    pub last_poll: Instant,
}

struct Snapshot {
    support: Support,
    tools: Vec<ToolState>,
    games: Vec<Game>,
    outputs: Vec<Output>,
    controllers: Vec<Controller>,
    metrics: Option<Metrics>,
}

enum Event {
    Snapshot(Box<Snapshot>),
}

enum TestEvent {
    Line(String),
    Done(Result<i32, String>),
}

pub struct Gaming {
    pub section: Section,
    pub support: Support,
    pub tools: Vec<ToolState>,
    pub games: Vec<Game>,
    pub outputs: Vec<Output>,
    pub controllers: Vec<Controller>,
    pub metrics: Option<Metrics>,
    pub selected: Option<usize>,
    pub gaming_mode: bool,
    pub power: PowerProfile,
    pub overlay: Overlay,
    pub fps_limit: Option<u32>,
    pub mappings: BTreeMap<String, u32>,
    pub session: Option<Session>,
    pub pending: Option<Pending>,
    pub notice: Option<String>,
    pub last_change: String,
    pub test_events: Vec<ButtonEvent>,
    pub testing: Option<usize>,
    pub loaded: bool,
    pub loading: bool,
    pub demo: bool,
    saved: SavedGaming,
    runner: Arc<dyn Runner>,
    config_path: PathBuf,
    rx: Option<Receiver<Event>>,
    install_rx: Option<Receiver<Result<RunOutput, String>>>,
    install_tool: Option<Tool>,
    launch_rx: Option<Receiver<Result<RunOutput, String>>>,
    test_rx: Option<Receiver<TestEvent>>,
    test_cancel: Arc<AtomicBool>,
    last_refresh: Instant,
    last_tick: Instant,
}

impl Gaming {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let config_path = config_path();
        let saved = load_from(&config_path);
        let mut gaming = Self::blank(runner, config_path, saved);
        gaming.apply_saved_settings();
        gaming
    }

    fn blank(runner: Arc<dyn Runner>, config_path: PathBuf, saved: SavedGaming) -> Self {
        Self {
            section: Section::Overview,
            support: Support::default(),
            tools: Vec::new(),
            games: Vec::new(),
            outputs: Vec::new(),
            controllers: Vec::new(),
            metrics: None,
            selected: None,
            gaming_mode: saved.gaming_mode,
            power: PowerProfile::from_key(&saved.power),
            overlay: Overlay {
                enabled: saved.overlay.enabled,
                fps: saved.overlay.fps,
                frametime: saved.overlay.frametime,
                cpu: saved.overlay.cpu,
                gpu: saved.overlay.gpu,
                graph: saved.overlay.graph,
            },
            fps_limit: saved.fps_limit,
            mappings: if saved.mapping.is_empty() { default_mapping() } else { saved.mapping.clone() },
            session: None,
            pending: None,
            notice: None,
            last_change: String::new(),
            test_events: Vec::new(),
            testing: None,
            loaded: false,
            loading: false,
            demo: false,
            saved,
            runner,
            config_path,
            rx: None,
            install_rx: None,
            install_tool: None,
            launch_rx: None,
            test_rx: None,
            test_cancel: Arc::new(AtomicBool::new(false)),
            last_refresh: Instant::now() - REFRESH_INTERVAL,
            last_tick: Instant::now(),
        }
    }

    fn apply_saved_settings(&mut self) {
        for game in self.games.iter_mut() {
            if let Some(saved) = self.saved.games.iter().find(|saved| saved.appid == game.appid) {
                game.compat = Compatibility::from_key(&saved.compat);
                game.proton = saved.proton.clone();
                game.gamemode = saved.gamemode;
                game.overlay = saved.overlay;
                game.launch_args = saved.launch_args.clone();
            }
        }
    }

    pub fn fixture(
        runner: Arc<dyn Runner>,
        support: Support,
        tools: Vec<ToolState>,
        games: Vec<Game>,
        outputs: Vec<Output>,
        controllers: Vec<Controller>,
        metrics: Option<Metrics>,
    ) -> Self {
        let mut gaming = Self::blank(runner, std::env::temp_dir().join("aether-gaming-fixture.json"), SavedGaming::default());
        gaming.support = support;
        gaming.tools = tools;
        gaming.games = games;
        gaming.outputs = outputs;
        gaming.controllers = controllers;
        gaming.metrics = metrics;
        gaming.selected = if gaming.games.is_empty() { None } else { Some(0) };
        gaming.loaded = true;
        gaming.demo = true;
        gaming
    }

    pub fn begin(&mut self) {
        if !self.loaded && !self.loading && !self.demo {
            self.refresh();
        }
    }

    pub fn selected_game(&self) -> Option<&Game> {
        self.selected.and_then(|index| self.games.get(index))
    }

    pub fn selected_game_mut(&mut self) -> Option<&mut Game> {
        self.selected.and_then(|index| self.games.get_mut(index))
    }

    pub fn select(&mut self, index: usize) {
        if index < self.games.len() {
            self.selected = Some(index);
        }
    }

    pub fn refresh(&mut self) {
        if self.loading || self.demo {
            return;
        }
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        self.last_refresh = Instant::now();
        std::thread::spawn(move || {
            let support = collect_support(runner.as_ref());
            let tools = collect_tools(runner.as_ref(), &support);
            let mut games = scan_games(&support);
            let mut gaming_saved = load_from(&config_path());
            if gaming_saved.games.is_empty() {
                gaming_saved = SavedGaming::default();
            }
            for game in games.iter_mut() {
                if let Some(saved) = gaming_saved.games.iter().find(|saved| saved.appid == game.appid) {
                    game.compat = Compatibility::from_key(&saved.compat);
                    game.proton = saved.proton.clone();
                    game.gamemode = saved.gamemode;
                    game.overlay = saved.overlay;
                    game.launch_args = saved.launch_args.clone();
                }
            }
            let outputs = runner
                .run("wlr-randr", &["--json"])
                .ok()
                .filter(|out| out.code == 0)
                .map(|out| parse_wlr_outputs(&out.stdout))
                .unwrap_or_default();
            let controllers = std::fs::read_to_string("/proc/bus/input/devices")
                .map(|text| parse_input_devices(&text))
                .unwrap_or_default();
            let metrics = load_latest_metrics(&metrics_dir());
            let _ = tx.send(Event::Snapshot(Box::new(Snapshot { support, tools, games, outputs, controllers, metrics })));
        });
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = self.rx.take() {
            let mut done = false;
            loop {
                match rx.try_recv() {
                    Ok(Event::Snapshot(snapshot)) => {
                        self.apply(*snapshot);
                        changed = true;
                    }
                    Err(TryRecvError::Empty) => {
                        self.rx = Some(rx);
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        done = true;
                        break;
                    }
                }
            }
            if done {
                self.loading = false;
            }
        }
        changed |= self.poll_install();
        changed |= self.poll_launch();
        changed |= self.poll_test();
        changed
    }

    pub fn tick(&mut self) {
        if self.session.is_some() {
            self.poll_session();
        }
        if self.session.is_none() && !self.demo && self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
        }
    }

    fn apply(&mut self, snapshot: Snapshot) {
        self.loading = false;
        self.loaded = true;
        let previous = self.selected_game().map(|game| game.appid.clone());
        self.support = snapshot.support;
        self.tools = snapshot.tools;
        self.games = snapshot.games;
        self.outputs = snapshot.outputs;
        self.controllers = snapshot.controllers;
        self.metrics = snapshot.metrics;
        self.selected = previous
            .and_then(|appid| self.games.iter().position(|game| game.appid == appid))
            .or(if self.games.is_empty() { None } else { Some(0) });
        self.apply_saved_settings();
    }

    pub fn session_active(&self) -> bool {
        self.session.is_some()
    }

    pub fn current_power_label(&self) -> &str {
        if self.support.power_current.is_empty() {
            "not reported"
        } else {
            &self.support.power_current
        }
    }

    // -- settings ----------------------------------------------------------

    pub fn save(&mut self) {
        self.saved = SavedGaming {
            games: self
                .games
                .iter()
                .map(|game| SavedGame {
                    appid: game.appid.clone(),
                    compat: game.compat.key().into(),
                    proton: game.proton.clone(),
                    gamemode: game.gamemode,
                    overlay: game.overlay,
                    launch_args: game.launch_args.clone(),
                })
                .collect(),
            gaming_mode: self.gaming_mode,
            power: self.power.key().into(),
            overlay: OverlaySaved {
                enabled: self.overlay.enabled,
                fps: self.overlay.fps,
                frametime: self.overlay.frametime,
                cpu: self.overlay.cpu,
                gpu: self.overlay.gpu,
                graph: self.overlay.graph,
            },
            fps_limit: self.fps_limit,
            mapping: self.mappings.clone(),
        };
        match save_to(&self.config_path, &self.saved) {
            Ok(()) => self.last_change = "Gaming settings saved under your config directory.".into(),
            Err(error) => self.notice = Some(format!("Could not save gaming settings: {error}")),
        }
    }

    pub fn set_gaming_mode(&mut self, on: bool) {
        self.gaming_mode = on;
        self.save();
    }

    pub fn set_power(&mut self, power: PowerProfile) {
        self.power = power;
        self.save();
    }

    pub fn toggle_overlay(&mut self) {
        self.overlay.enabled = !self.overlay.enabled;
        self.save();
    }

    pub fn toggle_overlay_field(&mut self, field: &str) {
        match field {
            "fps" => self.overlay.fps = !self.overlay.fps,
            "frametime" => self.overlay.frametime = !self.overlay.frametime,
            "cpu" => self.overlay.cpu = !self.overlay.cpu,
            "gpu" => self.overlay.gpu = !self.overlay.gpu,
            "graph" => self.overlay.graph = !self.overlay.graph,
            _ => return,
        }
        self.save();
    }

    pub fn set_fps_limit(&mut self, limit: Option<u32>) {
        self.fps_limit = limit;
        self.save();
    }

    pub fn set_compat(&mut self, value: Compatibility) {
        if let Some(game) = self.selected_game_mut() {
            game.compat = value;
        }
        self.save();
    }

    pub fn toggle_game_boolean(&mut self, field: &str) {
        if let Some(game) = self.selected_game_mut() {
            match field {
                "gamemode" => game.gamemode = !game.gamemode,
                "overlay" => game.overlay = !game.overlay,
                "proton" => {
                    game.proton = if game.proton == "Steam default" { "GE-Proton".into() } else { "Steam default".into() };
                }
                _ => return,
            }
        }
        self.save();
    }

    pub fn cycle_mapping(&mut self, role: &str) {
        let code = self.mappings.get(role).copied().unwrap_or(304);
        self.mappings.insert(role.to_string(), cycle_mapping(code));
        self.save();
    }

    // -- installs ----------------------------------------------------------

    pub fn request_install(&mut self, tool: Tool) {
        match install_plan(tool, self.support.source, self.support.pkexec) {
            Ok(plan) => {
                self.pending = Some(Pending {
                    title: format!("Install {}?", tool.label()),
                    body: plan.detail.clone(),
                    detail: plan.display(),
                    action: PendingAction::Install(tool),
                });
            }
            Err(error) => self.notice = Some(error),
        }
    }

    fn start_install(&mut self, tool: Tool) {
        let plan = match install_plan(tool, self.support.source, self.support.pkexec) {
            Ok(plan) => plan,
            Err(error) => {
                self.notice = Some(error);
                return;
            }
        };
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.install_rx = Some(rx);
        self.install_tool = Some(tool);
        self.notice = Some(format!("Installing {}…", tool.label()));
        std::thread::spawn(move || {
            let args: Vec<&str> = plan.args.iter().map(String::as_str).collect();
            let _ = tx.send(runner.run(&plan.program, &args));
        });
    }

    fn poll_install(&mut self) -> bool {
        let Some(rx) = self.install_rx.take() else { return false };
        match rx.try_recv() {
            Ok(result) => {
                let tool = self.install_tool.take().unwrap_or(Tool::Steam);
                match result {
                    Ok(out) if out.code == 0 => {
                        self.notice = Some(format!("{} installed. Re-reading runtimes.", tool.label()));
                        self.last_change = format!("{} installed from the distribution source.", tool.label());
                        self.loading = false;
                        self.refresh();
                    }
                    Ok(out) => self.notice = Some(format!("{} was not installed: {}", tool.label(), first_line(if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr }))),
                    Err(error) => self.notice = Some(format!("{} was not installed: {error}", tool.label())),
                }
                true
            }
            Err(TryRecvError::Empty) => {
                self.install_rx = Some(rx);
                false
            }
            Err(TryRecvError::Disconnected) => {
                self.install_tool = None;
                self.notice = Some("The installer stopped before reporting a result.".into());
                true
            }
        }
    }

    // -- launch and session ------------------------------------------------

    pub fn request_launch(&mut self) {
        let Some(index) = self.selected else {
            self.notice = Some("Select an installed game first.".into());
            return;
        };
        let Some(game) = self.games.get(index) else { return };
        match launch_plan(game, &self.overlay, self.fps_limit, true, &self.support) {
            Ok(plan) => {
                let body = format!(
                    "{} launches through Steam{}. {}",
                    game.name,
                    if self.gaming_mode && self.support.power_profiles { " and the selected power profile is applied" } else { "" },
                    game.compatibility_note()
                );
                self.pending = Some(Pending {
                    title: format!("Launch {}?", game.name),
                    body,
                    detail: plan.display(),
                    action: PendingAction::Launch(index),
                });
            }
            Err(error) => self.notice = Some(error),
        }
    }

    pub fn approve(&mut self) {
        let Some(pending) = self.pending.take() else { return };
        match pending.action {
            PendingAction::Install(tool) => self.start_install(tool),
            PendingAction::Launch(index) => self.start_launch(index),
            PendingAction::Refresh(index, mode) => self.apply_refresh(index, mode),
            PendingAction::TestController(index) => self.start_test(index),
        }
    }

    pub fn cancel_pending(&mut self) {
        self.pending = None;
        self.notice = Some("Nothing ran.".into());
    }

    fn start_launch(&mut self, index: usize) {
        let Some(game) = self.games.get(index).cloned() else { return };
        let plan = match launch_plan(&game, &self.overlay, self.fps_limit, true, &self.support) {
            Ok(plan) => plan,
            Err(error) => {
                self.notice = Some(error);
                return;
            }
        };
        let _ = std::fs::create_dir_all(metrics_dir());
        let previous_power = if self.support.power_current.is_empty() { String::new() } else { self.support.power_current.clone() };
        if self.gaming_mode && self.support.power_profiles {
            let desired = self.power.key();
            if previous_power != desired {
                let _ = self.runner.run("powerprofilesctl", &["set", desired]);
            }
        }
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.launch_rx = Some(rx);
        self.session = Some(Session {
            game: game.name.clone(),
            appid: game.appid.clone(),
            started: Instant::now(),
            previous_power,
            misses: 0,
            last_poll: Instant::now(),
        });
        self.last_change = format!("{} launched; gaming session started.", game.name);
        self.notice = Some(format!(
            "{} is launching. Aether will restore the previous power profile when the game exits; it will not close anything.",
            game.name
        ));
        std::thread::spawn(move || {
            let refs: Vec<&str> = plan.args.iter().map(String::as_str).collect();
            let _ = tx.send(runner.run(&plan.program, &refs));
        });
    }

    fn poll_launch(&mut self) -> bool {
        let Some(rx) = self.launch_rx.take() else { return false };
        match rx.try_recv() {
            Ok(result) => {
                match result {
                    Ok(out) if out.code == 0 => {
                        self.notice = Some("Steam accepted the launch request. The session ends when the game process exits.".into());
                    }
                    Ok(out) => {
                        self.notice = Some(format!("Steam did not launch the game: {}", first_line(if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr })));
                        self.end_session(false);
                    }
                    Err(error) => {
                        self.notice = Some(format!("Steam did not launch the game: {error}"));
                        self.end_session(false);
                    }
                }
                true
            }
            Err(TryRecvError::Empty) => {
                self.launch_rx = Some(rx);
                false
            }
            Err(TryRecvError::Disconnected) => {
                self.notice = Some("The launch command stopped before reporting a result.".into());
                self.end_session(false);
                true
            }
        }
    }

    fn poll_session(&mut self) {
        let Some(session) = self.session.as_ref() else { return };
        if session.last_poll.elapsed() < GAME_POLL {
            return;
        }
        let game_name = session.game.clone();
        let installdir = self
            .games
            .iter()
            .find(|game| game.appid == session.appid)
            .map(|game| game.folder().display().to_string())
            .unwrap_or_else(|| game_name.clone());
        let elapsed = session.started.elapsed().as_secs();
        let running = self
            .runner
            .run("pgrep", &["-f", &installdir])
            .map(|out| out.code == 0 && !out.stdout.trim().is_empty())
            .unwrap_or(false);
        if let Some(session) = self.session.as_mut() {
            session.last_poll = Instant::now();
            if running {
                session.misses = 0;
            } else if elapsed > 40 {
                session.misses = session.misses.saturating_add(1);
                if session.misses >= SESSION_MISSES {
                    self.end_session(true);
                }
            }
        }
    }

    pub fn end_session(&mut self, restore: bool) {
        if let Some(session) = self.session.take() {
            if restore && self.gaming_mode && self.support.power_profiles && !session.previous_power.is_empty() {
                let _ = self.runner.run("powerprofilesctl", &["set", &session.previous_power]);
                self.support.power_current = session.previous_power.clone();
                self.last_change = format!("Gaming session ended; power restored to {}.", session.previous_power);
            } else {
                self.last_change = "Gaming session ended.".into();
            }
            self.notice = Some("The game was not closed. Only Aether's gaming session settings were restored.".into());
        }
    }

    // -- refresh rate ------------------------------------------------------

    pub fn request_refresh(&mut self, output_index: usize, mode_index: usize) {
        let Some(output) = self.outputs.get(output_index) else { return };
        let Some(mode) = output.modes.get(mode_index) else { return };
        if let Err(error) = refresh_args(&output.name, mode) {
            self.notice = Some(error);
            return;
        }
        self.pending = Some(Pending {
            title: format!("Set {} to {}?", output.name, mode.label()),
            body: "This changes the compositor output mode. If the screen goes blank, wait for the automatic revert or use another display.".into(),
            detail: format!("wlr-randr --output {} --mode {}", output.name, mode.wlr_arg()),
            action: PendingAction::Refresh(output_index, mode.clone()),
        });
    }

    fn apply_refresh(&mut self, output_index: usize, mode: DisplayMode) {
        let Some(output) = self.outputs.get(output_index) else { return };
        let (program, args) = match refresh_args(&output.name, &mode) {
            Ok(args) => args,
            Err(error) => {
                self.notice = Some(error);
                return;
            }
        };
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        match self.runner.run(&program, &refs) {
            Ok(out) if out.code == 0 => {
                self.notice = Some(format!("{} is using {}.", output.name, mode.label()));
                self.last_change = format!("{} refreshed at {:.0} Hz.", output.name, mode.refresh);
                self.refresh();
            }
            Ok(out) => self.notice = Some(format!("The mode change failed: {}", first_line(if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr }))),
            Err(error) => self.notice = Some(format!("The mode change failed: {error}")),
        }
    }

    // -- controllers -------------------------------------------------------

    pub fn request_test(&mut self, index: usize) {
        let Some(controller) = self.controllers.get(index) else { return };
        self.pending = Some(Pending {
            title: format!("Test {}?", controller.name),
            body: "Aether opens the input device read-only to show button events. It does not change or remap the device.".into(),
            detail: format!("evtest {}", controller.event),
            action: PendingAction::TestController(index),
        });
    }

    fn start_test(&mut self, index: usize) {
        let Some(controller) = self.controllers.get(index) else { return };
        if !self.support.evtest {
            self.notice = Some("evtest is not installed; install it from the distribution or test in Steam Input.".into());
            return;
        }
        let runner = self.runner.clone();
        let path = controller.event.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.test_cancel = cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.test_events.clear();
        self.testing = Some(index);
        self.test_rx = Some(rx);
        self.notice = Some(format!("Listening for buttons on {}. Press Stop when finished.", controller.name));
        std::thread::spawn(move || {
            let result = runner.run_stream("evtest", &[&path], &cancel, &mut |line| {
                let _ = tx.send(TestEvent::Line(line.to_string()));
            });
            let _ = tx.send(TestEvent::Done(result));
        });
    }

    pub fn stop_test(&mut self) {
        self.test_cancel.store(true, Ordering::Relaxed);
    }

    fn poll_test(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = self.test_rx.take() {
            let mut done = None;
            loop {
                match rx.try_recv() {
                    Ok(TestEvent::Line(line)) => {
                        if let Some(event) = parse_evtest_line(&line) {
                            self.test_events.push(event);
                            if self.test_events.len() > 16 {
                                self.test_events.remove(0);
                            }
                            changed = true;
                        }
                    }
                    Ok(TestEvent::Done(result)) => {
                        done = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => {
                        self.test_rx = Some(rx);
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        done = Some(Ok(-1));
                        break;
                    }
                }
            }
            if let Some(result) = done {
                self.testing = None;
                match result {
                    Ok(code) => self.notice = Some(format!("Button test finished (exit {code}). Nothing was remapped.")),
                    Err(error) => self.notice = Some(error),
                }
                changed = true;
            }
        }
        changed
    }

    pub fn metrics_dir(&self) -> PathBuf {
        metrics_dir()
    }
}
