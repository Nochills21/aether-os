//! Linux integration map: which services and fixed-argv tools this machine has.
//!
//! Control Centre and Settings read this map before they draw a control. A
//! control whose tool is missing is disabled and says why. Mutations use a fixed
//! argument list, never a shell string, and go through `pkexec` when the shell
//! is not root and polkit is present. No password or secret is ever an argument
//! or a log line.

use crate::store::{RealRunner, RunOutput, Runner};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Area {
    Display,
    Audio,
    Network,
    Bluetooth,
    Power,
    Services,
    Input,
    Appearance,
    Accessibility,
    Accounts,
    Privacy,
    Notifications,
    Storage,
    Startup,
    Hardware,
}

impl Area {
    pub const ALL: [Area; 15] = [
        Area::Display,
        Area::Audio,
        Area::Network,
        Area::Bluetooth,
        Area::Power,
        Area::Services,
        Area::Input,
        Area::Appearance,
        Area::Accessibility,
        Area::Accounts,
        Area::Privacy,
        Area::Notifications,
        Area::Storage,
        Area::Startup,
        Area::Hardware,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Area::Display => "Displays and scaling",
            Area::Audio => "Audio",
            Area::Network => "Wi-Fi and Ethernet",
            Area::Bluetooth => "Bluetooth",
            Area::Power => "Power",
            Area::Services => "System services",
            Area::Input => "Keyboard and mouse",
            Area::Appearance => "Appearance",
            Area::Accessibility => "Accessibility",
            Area::Accounts => "Accounts",
            Area::Privacy => "Privacy and firewall",
            Area::Notifications => "Notifications",
            Area::Storage => "Storage",
            Area::Startup => "Startup apps",
            Area::Hardware => "Hardware summary",
        }
    }

    pub fn service(self) -> &'static str {
        match self {
            Area::Display => "wlr-randr / xrandr / DRM sysfs",
            Area::Audio => "PipeWire / PulseAudio",
            Area::Network => "NetworkManager",
            Area::Bluetooth => "BlueZ",
            Area::Power => "power-profiles-daemon / UPower / logind",
            Area::Services => "systemd / polkit",
            Area::Input => "libinput / xkb / localectl",
            Area::Appearance => "gsettings / theme.toml",
            Area::Accessibility => "gsettings / shell settings",
            Area::Accounts => "AccountsService / logind",
            Area::Privacy => "nftables",
            Area::Notifications => "shell notification store",
            Area::Storage => "udisks2 / lsblk",
            Area::Startup => "XDG autostart",
            Area::Hardware => "sysfs / lspci / lsusb",
        }
    }

    pub fn tools(self) -> &'static [Tool] {
        match self {
            Area::Display => &[Tool::WlrRandr, Tool::Xrandr, Tool::Brightnessctl],
            Area::Audio => &[Tool::Pactl, Tool::Wpctl],
            Area::Network => &[Tool::Nmcli, Tool::Resolvectl, Tool::Rfkill, Tool::Wg, Tool::Openvpn],
            Area::Bluetooth => &[Tool::Bluetoothctl, Tool::Rfkill],
            Area::Power => &[Tool::PowerProfilesCtl, Tool::Upower],
            Area::Services => &[Tool::Systemctl, Tool::Loginctl, Tool::Pkexec, Tool::Timedatectl, Tool::SystemdAnalyze, Tool::Journalctl],
            Area::Input => &[Tool::Localectl, Tool::Gsettings],
            Area::Appearance => &[Tool::Gsettings],
            Area::Accessibility => &[Tool::Gsettings],
            Area::Accounts => &[Tool::Loginctl],
            Area::Privacy => &[Tool::Nft],
            Area::Notifications => &[],
            Area::Storage => &[Tool::Lsblk, Tool::Udisksctl, Tool::Df],
            Area::Startup => &[],
            Area::Hardware => &[Tool::Smartctl, Tool::Lsblk],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tool {
    Nmcli,
    Bluetoothctl,
    Wpctl,
    Pactl,
    PowerProfilesCtl,
    Upower,
    Systemctl,
    Loginctl,
    Pkexec,
    Nft,
    Lsblk,
    Udisksctl,
    Localectl,
    Timedatectl,
    Smartctl,
    Xrandr,
    WlrRandr,
    Brightnessctl,
    Gsettings,
    SystemdAnalyze,
    Journalctl,
    Df,
    Rfkill,
    Wg,
    Openvpn,
    Resolvectl,
}

impl Tool {
    pub const ALL: [Tool; 26] = [
        Tool::Nmcli,
        Tool::Bluetoothctl,
        Tool::Wpctl,
        Tool::Pactl,
        Tool::PowerProfilesCtl,
        Tool::Upower,
        Tool::Systemctl,
        Tool::Loginctl,
        Tool::Pkexec,
        Tool::Nft,
        Tool::Lsblk,
        Tool::Udisksctl,
        Tool::Localectl,
        Tool::Timedatectl,
        Tool::Smartctl,
        Tool::Xrandr,
        Tool::WlrRandr,
        Tool::Brightnessctl,
        Tool::Gsettings,
        Tool::SystemdAnalyze,
        Tool::Journalctl,
        Tool::Df,
        Tool::Rfkill,
        Tool::Wg,
        Tool::Openvpn,
        Tool::Resolvectl,
    ];

    pub fn program(self) -> &'static str {
        match self {
            Tool::Nmcli => "nmcli",
            Tool::Bluetoothctl => "bluetoothctl",
            Tool::Wpctl => "wpctl",
            Tool::Pactl => "pactl",
            Tool::PowerProfilesCtl => "powerprofilesctl",
            Tool::Upower => "upower",
            Tool::Systemctl => "systemctl",
            Tool::Loginctl => "loginctl",
            Tool::Pkexec => "pkexec",
            Tool::Nft => "nft",
            Tool::Lsblk => "lsblk",
            Tool::Udisksctl => "udisksctl",
            Tool::Localectl => "localectl",
            Tool::Timedatectl => "timedatectl",
            Tool::Smartctl => "smartctl",
            Tool::Xrandr => "xrandr",
            Tool::WlrRandr => "wlr-randr",
            Tool::Brightnessctl => "brightnessctl",
            Tool::Gsettings => "gsettings",
            Tool::SystemdAnalyze => "systemd-analyze",
            Tool::Journalctl => "journalctl",
            Tool::Df => "df",
            Tool::Rfkill => "rfkill",
            Tool::Wg => "wg",
            Tool::Openvpn => "openvpn",
            Tool::Resolvectl => "resolvectl",
        }
    }

    pub fn args(self) -> &'static [&'static str] {
        // Each tool is asked something it answers with status 0 when it
        // works. wpctl and wlr-randr have no --version; wpctl status also
        // proves that PipeWire answers.
        match self {
            Tool::Wpctl => &["status"],
            Tool::WlrRandr => &["--help"],
            Tool::PowerProfilesCtl => &["version"],
            Tool::Udisksctl => &["help"],
            _ => &["--version"],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Capability {
    pub tool: Tool,
    pub available: bool,
    /// One short line: the version when present, or why the control is off.
    pub detail: String,
}

impl Capability {
    pub fn reason(&self) -> String {
        if self.available {
            format!("Available: {}", self.detail)
        } else {
            format!("Not available: {}", self.detail)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    WifiOn,
    WifiOff,
    BluetoothOn,
    BluetoothOff,
    PowerSaver,
    PowerBalanced,
    PowerPerformance,
}

impl Action {
    pub const ALL: [Action; 7] = [
        Action::WifiOn,
        Action::WifiOff,
        Action::BluetoothOn,
        Action::BluetoothOff,
        Action::PowerSaver,
        Action::PowerBalanced,
        Action::PowerPerformance,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::WifiOn => "Turn Wi-Fi on",
            Action::WifiOff => "Turn Wi-Fi off",
            Action::BluetoothOn => "Turn Bluetooth on",
            Action::BluetoothOff => "Turn Bluetooth off",
            Action::PowerSaver => "Power saver",
            Action::PowerBalanced => "Balanced",
            Action::PowerPerformance => "Performance",
        }
    }

    pub fn tool(self) -> Tool {
        match self {
            Action::WifiOn | Action::WifiOff => Tool::Nmcli,
            Action::BluetoothOn | Action::BluetoothOff => Tool::Bluetoothctl,
            Action::PowerSaver | Action::PowerBalanced | Action::PowerPerformance => Tool::PowerProfilesCtl,
        }
    }

    pub fn program(self) -> &'static str {
        self.tool().program()
    }

    pub fn args(self) -> &'static [&'static str] {
        match self {
            Action::WifiOn => &["radio", "wifi", "on"],
            Action::WifiOff => &["radio", "wifi", "off"],
            Action::BluetoothOn => &["power", "on"],
            Action::BluetoothOff => &["power", "off"],
            Action::PowerSaver => &["set", "power-saver"],
            Action::PowerBalanced => &["set", "balanced"],
            Action::PowerPerformance => &["set", "performance"],
        }
    }
}

pub struct Integration {
    caps: Vec<Capability>,
    runner: Arc<dyn Runner>,
}

impl Integration {
    pub fn probe(runner: Arc<dyn Runner>) -> Self {
        let mut caps = Vec::new();
        for tool in Tool::ALL {
            let cap = match runner.run(tool.program(), tool.args()) {
                Ok(output) if output.code == 0 => {
                    let line = output
                        .stdout
                        .lines()
                        .chain(output.stderr.lines())
                        .map(str::trim)
                        .find(|line| !line.is_empty())
                        .unwrap_or("version reported");
                    Capability { tool, available: true, detail: line.chars().take(80).collect() }
                }
                Ok(output) => {
                    let line = output
                        .stderr
                        .lines()
                        .map(str::trim)
                        .find(|line| !line.is_empty())
                        .unwrap_or("the tool refused the version query");
                    Capability { tool, available: false, detail: format!("{} (exit {})", line.chars().take(70).collect::<String>(), output.code) }
                }
                Err(error) => Capability { tool, available: false, detail: format!("{} is not installed ({error})", tool.program()) },
            };
            caps.push(cap);
        }
        Self { caps, runner }
    }

    pub fn real() -> Self {
        Self::probe(Arc::new(RealRunner))
    }

    pub fn capability(&self, tool: Tool) -> &Capability {
        self.caps.iter().find(|cap| cap.tool == tool).expect("every tool is probed")
    }

    pub fn available(&self, tool: Tool) -> bool {
        self.capability(tool).available
    }

    pub fn reason(&self, tool: Tool) -> String {
        self.capability(tool).reason()
    }

    pub fn rows(&self) -> &[Capability] {
        &self.caps
    }

    /// True when at least one tool for the area answered.
    pub fn area_available(&self, area: Area) -> bool {
        let tools = area.tools();
        tools.is_empty() || tools.iter().any(|tool| self.available(*tool))
    }

    /// Why an area is off, or the first tool that answered.
    pub fn area_reason(&self, area: Area) -> String {
        let tools = area.tools();
        if tools.is_empty() {
            return "Handled inside the shell; no external service needed.".into();
        }
        if let Some(tool) = tools.iter().find(|tool| self.available(**tool)) {
            return format!("{}: {}", tool.program(), self.capability(*tool).detail);
        }
        let names: Vec<&str> = tools.iter().map(|tool| tool.program()).collect();
        format!("Not available: none of {} answered on this machine.", names.join(", "))
    }

    /// Run a mutation with a fixed argument list. Refuses when the tool is
    /// missing, and prefixes `pkexec` when not root and polkit is present.
    pub fn run_action(&self, action: Action) -> Result<String, String> {
        let tool = action.tool();
        if !self.available(tool) {
            return Err(format!("{} is not available on this machine; nothing was changed.", tool.program()));
        }
        let mut argv: Vec<&str> = Vec::new();
        let elevate = !is_root() && self.available(Tool::Pkexec);
        if elevate {
            argv.push(Tool::Pkexec.program());
        }
        argv.push(action.program());
        argv.extend_from_slice(action.args());
        let program = argv[0];
        let args = &argv[1..];
        match self.runner.run(program, args) {
            Ok(output) if output.code == 0 => Ok(format!("{}: done", action.label())),
            Ok(output) => {
                let line = output
                    .stderr
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                    .unwrap_or("the service refused the change");
                Err(format!("{}: {} (exit {})", action.label(), line.chars().take(120).collect::<String>(), output.code))
            }
            Err(error) => Err(format!("{}: {error}", action.label())),
        }
    }
}

fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        true
    }
}

// ---------------------------------------------------------------------------
// Self-test: scripted runner, no real service is touched.
// ---------------------------------------------------------------------------

struct ScriptRunner {
    replies: Mutex<Vec<(String, i32, String)>>,
    calls: Mutex<Vec<String>>,
}

impl ScriptRunner {
    fn new() -> Self {
        Self { replies: Mutex::new(Vec::new()), calls: Mutex::new(Vec::new()) }
    }

    fn add(&self, command: &str, code: i32, stdout: &str) {
        self.replies.lock().unwrap().push((command.to_string(), code, stdout.to_string()));
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Runner for ScriptRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String> {
        let command = if args.is_empty() { program.to_string() } else { format!("{program} {}", args.join(" ")) };
        self.calls.lock().unwrap().push(command.clone());
        let replies = self.replies.lock().unwrap();
        if let Some((_, code, stdout)) = replies.iter().find(|(key, _, _)| *key == command) {
            return Ok(RunOutput { code: *code, stdout: stdout.clone(), stderr: String::new() });
        }
        Ok(RunOutput { code: 1, stdout: String::new(), stderr: format!("{command}: not scripted") })
    }

    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        _cancel: &std::sync::atomic::AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let output = self.run(program, args)?;
        for line in output.stdout.lines() {
            on_line(line);
        }
        Ok(output.code)
    }
}

struct Checks {
    passed: usize,
    failed: usize,
}

impl Checks {
    fn check(&mut self, label: &str, ok: bool, detail: impl std::fmt::Display) {
        if ok {
            self.passed += 1;
            println!("  ok   {label}");
        } else {
            self.failed += 1;
            println!("  FAIL {label} — {detail}");
        }
    }
}

pub fn self_test() -> i32 {
    println!("linux integration self-test");
    let mut checks = Checks { passed: 0, failed: 0 };

    // 1. Every tool answers: every area is available and the version is shown.
    {
        let runner = Arc::new(ScriptRunner::new());
        for tool in Tool::ALL {
            runner.add(&format!("{} {}", tool.program(), tool.args().join(" ")), 0, &format!("{} 1.2.3\n", tool.program()));
        }
        let map = Integration::probe(runner.clone());
        checks.check("every tool is probed once", map.rows().len() == Tool::ALL.len(), map.rows().len());
        checks.check("all areas are available when the tools answer", Area::ALL.iter().all(|area| map.area_available(*area)), "an area is off");
        checks.check("the version line is kept", map.reason(Tool::Nmcli).contains("nmcli 1.2.3"), map.reason(Tool::Nmcli));
        checks.check("a missing area has no reason to hide", map.area_reason(Area::Notifications).contains("no external service"), map.area_reason(Area::Notifications));
    }

    // 2. No tool answers: every area is off with a reason, no control pretends.
    {
        let runner = Arc::new(ScriptRunner::new());
        let map = Integration::probe(runner.clone());
        checks.check("nothing is available on an empty host", Tool::ALL.iter().all(|tool| !map.available(*tool)), "a tool claimed available");
        checks.check("the reason names the missing tool", map.reason(Tool::Nmcli).contains("Not available") && map.reason(Tool::Nmcli).contains("nmcli"), map.reason(Tool::Nmcli));
        checks.check("the area reason lists the tools", map.area_reason(Area::Network).contains("nmcli"), map.area_reason(Area::Network));
        let before = runner.calls().len();
        let result = map.run_action(Action::WifiOn);
        checks.check("an action is refused when the tool is missing", result.is_err(), format!("{result:?}"));
        checks.check("a refused action runs no command", runner.calls().len() == before, format!("{:?}", runner.calls()));
        checks.check("the refusal says nothing changed", result.as_ref().err().is_some_and(|why| why.contains("nothing was changed")), "no refusal text");
    }

    // 3. Actions use a fixed argument list and never a shell.
    {
        let runner = Arc::new(ScriptRunner::new());
        for tool in Tool::ALL {
            runner.add(&format!("{} {}", tool.program(), tool.args().join(" ")), 0, "1.0\n");
        }
        let map = Integration::probe(runner.clone());
        // Non-root sessions correctly elevate mutations through pkexec. Script
        // that exact fixed argv rather than accidentally testing a root-only
        // path on CI.
        let elevated = !is_root() && map.available(Tool::Pkexec);
        let prefix = if elevated { "pkexec " } else { "" };
        runner.add(&format!("{prefix}nmcli radio wifi on"), 0, "");
        runner.add(&format!("{prefix}bluetoothctl power off"), 0, "");
        runner.add(&format!("{prefix}powerprofilesctl set power-saver"), 0, "");
        let before = runner.calls().len();
        let ok = map.run_action(Action::WifiOn);
        checks.check("a Wi-Fi change runs nmcli with fixed arguments", ok.is_ok() && runner.calls().iter().any(|call| call == &format!("{prefix}nmcli radio wifi on")), format!("{ok:?} {:?}", runner.calls()));
        let ok = map.run_action(Action::BluetoothOff);
        checks.check("a Bluetooth change runs bluetoothctl with fixed arguments", ok.is_ok() && runner.calls().iter().any(|call| call == &format!("{prefix}bluetoothctl power off")), format!("{ok:?}"));
        let ok = map.run_action(Action::PowerSaver);
        checks.check("a power profile change runs powerprofilesctl", ok.is_ok() && runner.calls().iter().any(|call| call == &format!("{prefix}powerprofilesctl set power-saver")), format!("{ok:?}"));
        let calls = runner.calls();
        checks.check("no action runs through a shell", !calls.iter().any(|call| call.contains("sh -c") || call.contains("bash -c") || call.contains("cmd /c")), format!("{calls:?}"));
        checks.check("no action carries a password or secret", !calls.iter().any(|call| call.to_lowercase().contains("password") || call.contains("secret")), format!("{calls:?}"));
        checks.check("every action ran after the probe", calls.len() > before, "no action ran");
    }

    // 4. A refused action is reported, not hidden.
    {
        let runner = Arc::new(ScriptRunner::new());
        for tool in Tool::ALL {
            runner.add(&format!("{} {}", tool.program(), tool.args().join(" ")), 0, "1.0\n");
        }
        runner.add("nmcli radio wifi off", 1, "");
        let map = Integration::probe(runner.clone());
        let result = map.run_action(Action::WifiOff);
        checks.check("a refused change is an error", result.is_err(), format!("{result:?}"));
        checks.check("the error names the action", result.as_ref().err().is_some_and(|why| why.contains("Turn Wi-Fi off")), "no action name");
    }

    // 5. Every area names a service and a tool list; the map is complete.
    {
        let runner = Arc::new(ScriptRunner::new());
        let map = Integration::probe(runner);
        checks.check("every area has a label and a service", Area::ALL.iter().all(|area| !area.label().is_empty() && !area.service().is_empty()), "empty area");
        checks.check("every tool belongs to at least one area", Tool::ALL.iter().all(|tool| Area::ALL.iter().any(|area| area.tools().contains(tool))), "orphan tool");
        checks.check("every tool has one harmless probe query", map.rows().iter().all(|cap| !cap.tool.args().is_empty() && cap.tool.args().len() <= 1), "unexpected argument list");
    }

    println!("\nlinux integration self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}
