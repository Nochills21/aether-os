//! System Health Center (mission 42, Batch B4).
//!
//! Every number here comes from the operating system at the moment of the
//! sample: Windows through one CIM/process query, Linux through `/proc`, `/sys`
//! and fixed-argv read-only tools (`df`, `systemctl`, `journalctl`,
//! `systemd-analyze`, `smartctl`). When a value is not readable it stays `None`
//! or empty and the surface says why. Nothing is invented and no synthetic graph
//! is drawn. Sampling runs only while the Health surface is open; there is no
//! daemon.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::store::{RealRunner, Runner};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
}

impl Memory {
    pub fn percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.used as f32 / self.total as f32 * 100.0).clamp(0.0, 100.0)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    pub name: String,
    pub total: u64,
    pub free: u64,
}

impl Disk {
    pub fn used_percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            ((self.total.saturating_sub(self.free)) as f32 / self.total as f32 * 100.0).clamp(0.0, 100.0)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    /// Percent of one core when the platform reports it; None when the platform
    /// only reports accumulated CPU time.
    pub cpu: Option<f32>,
    pub memory: u64,
    pub cpu_seconds: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gpu {
    pub card: String,
    pub driver: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Temperature {
    pub label: String,
    pub celsius: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Battery {
    pub name: String,
    pub percent: f32,
    pub status: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SmartDisk {
    pub device: String,
    pub passed: Option<bool>,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BootTime {
    pub firmware_ms: Option<u64>,
    pub loader_ms: Option<u64>,
    pub kernel_ms: Option<u64>,
    pub userspace_ms: Option<u64>,
    pub total_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NetState {
    pub name: String,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub at_ms: u64,
    pub cpu: Option<f32>,
    pub memory: Option<Memory>,
    pub disks: Vec<Disk>,
    pub processes: Vec<Proc>,
    pub error: Option<String>,
    pub load: Option<(f32, f32, f32)>,
    pub gpus: Vec<Gpu>,
    pub temperatures: Vec<Temperature>,
    pub battery: Option<Battery>,
    pub smart: Vec<SmartDisk>,
    pub boot: Option<BootTime>,
    pub failed_units: Vec<String>,
    pub recent_errors: Vec<String>,
    pub network: Vec<NetState>,
}

impl Sample {
    pub fn empty(error: Option<String>) -> Self {
        Self {
            at_ms: now_ms(),
            cpu: None,
            memory: None,
            disks: Vec::new(),
            processes: Vec::new(),
            error,
            load: None,
            gpus: Vec::new(),
            temperatures: Vec::new(),
            battery: None,
            smart: Vec::new(),
            boot: None,
            failed_units: Vec::new(),
            recent_errors: Vec::new(),
            network: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Good,
    Warning,
    Critical,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub level: Level,
    pub text: String,
}

#[derive(Clone)]
pub struct Health {
    samples: VecDeque<Sample>,
    pub interval_ms: u64,
    pub paused: bool,
    /// True only while the Health surface is on screen. No sample is taken when
    /// it is false, so a closed window costs nothing and no daemon runs.
    active: bool,
    last_refresh: u64,
    previous: Option<Sample>,
    /// Linux CPU counters from the previous read, so the next read can show a
    /// percentage. Windows returns None because it reports the percentage.
    counters: Option<(u64, u64)>,
    runner: Arc<dyn Runner>,
}

impl Default for Health {
    fn default() -> Self {
        Self::new()
    }
}

impl Health {
    pub fn new() -> Self {
        Self::with_runner(Arc::new(RealRunner))
    }

    pub fn with_runner(runner: Arc<dyn Runner>) -> Self {
        Self {
            samples: VecDeque::new(),
            interval_ms: 2_000,
            paused: false,
            active: false,
            last_refresh: 0,
            previous: None,
            counters: None,
            runner,
        }
    }

    pub fn samples(&self) -> &VecDeque<Sample> {
        &self.samples
    }

    pub fn latest(&self) -> Option<&Sample> {
        self.samples.front()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// The screen calls this when it opens and when it closes.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    pub fn ingest(&mut self, sample: Sample) {
        self.previous = self.samples.front().cloned();
        self.samples.push_front(sample);
        self.samples.truncate(180);
    }

    pub fn record(&mut self, sample: Sample) {
        self.ingest(sample);
        self.last_refresh = now_ms();
    }

    /// Take a fresh sample, at most once per interval unless forced. Returns
    /// false when the surface is closed, paused, or the interval has not passed.
    pub fn refresh(&mut self, force: bool) -> bool {
        if self.paused || !self.active {
            return false;
        }
        let now = now_ms();
        if !force && now.saturating_sub(self.last_refresh) < self.interval_ms {
            return false;
        }
        match platform::sample(self.counters, self.runner.as_ref()) {
            Ok((sample, counters)) => {
                self.counters = counters;
                self.record(sample);
                true
            }
            Err(why) => {
                self.record(Sample::empty(Some(why)));
                true
            }
        }
    }

    pub fn cpu_history(&self) -> Vec<f32> {
        self.samples.iter().rev().filter_map(|sample| sample.cpu).collect()
    }

    pub fn memory_history(&self) -> Vec<f32> {
        self.samples.iter().rev().filter_map(|sample| sample.memory.as_ref().map(Memory::percent)).collect()
    }

    pub fn alerts(&self) -> Vec<Alert> {
        let mut alerts = Vec::new();
        let Some(sample) = self.latest() else { return alerts };
        if let Some(error) = &sample.error {
            alerts.push(Alert { level: Level::Warning, text: format!("The last sample failed: {error}") });
        }
        if let Some(cpu) = sample.cpu {
            if cpu >= 92.0 {
                alerts.push(Alert { level: Level::Critical, text: format!("CPU is at {cpu:.0}%.") });
            } else if cpu >= 80.0 {
                alerts.push(Alert { level: Level::Warning, text: format!("CPU is busy at {cpu:.0}%.") });
            }
        }
        if let Some(memory) = &sample.memory {
            if memory.percent() >= 90.0 {
                alerts.push(Alert { level: Level::Critical, text: format!("Memory is at {:.0}%.", memory.percent()) });
            }
        }
        for disk in &sample.disks {
            if disk.total > 0 && disk.free as f32 / disk.total as f32 <= 0.08 {
                alerts.push(Alert { level: Level::Warning, text: format!("{} has {}.", disk.name, human_size(disk.free)) });
            }
        }
        for temp in &sample.temperatures {
            if temp.celsius >= 95.0 {
                alerts.push(Alert { level: Level::Critical, text: format!("{} is at {:.0} C.", temp.label, temp.celsius) });
            } else if temp.celsius >= 85.0 {
                alerts.push(Alert { level: Level::Warning, text: format!("{} is warm at {:.0} C.", temp.label, temp.celsius) });
            }
        }
        if let Some(battery) = &sample.battery {
            if battery.percent <= 10.0 && battery.status.eq_ignore_ascii_case("discharging") {
                alerts.push(Alert { level: Level::Warning, text: format!("{} is at {:.0}% and discharging.", battery.name, battery.percent) });
            }
        }
        if !sample.failed_units.is_empty() {
            alerts.push(Alert { level: Level::Warning, text: format!("{} failed systemd unit(s).", sample.failed_units.len()) });
        }
        alerts
    }

    pub fn verdict(&self) -> (&'static str, Level) {
        match self.alerts().iter().map(|alert| alert.level).max_by_key(|level| match level {
            Level::Critical => 2,
            Level::Warning => 1,
            Level::Good => 0,
        }) {
            Some(Level::Critical) => ("Needs attention", Level::Critical),
            Some(Level::Warning) => ("Watch a few values", Level::Warning),
            Some(Level::Good) => ("All readings are healthy", Level::Good),
            None => match self.latest() {
                Some(_) => ("All readings are healthy", Level::Good),
                None => ("No sample yet", Level::Good),
            },
        }
    }

    pub fn status(&self) -> String {
        match self.latest() {
            None => "No sample yet. Press Refresh.".into(),
            Some(sample) => {
                let cpu = sample.cpu.map(|value| format!("CPU {value:.0}%")).unwrap_or_else(|| "CPU unknown".into());
                let memory = sample.memory.as_ref().map(|memory| format!("memory {:.0}%", memory.percent())).unwrap_or_else(|| "memory unknown".into());
                format!("{cpu}, {memory}, {} process(es)", sample.processes.len())
            }
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.previous = None;
        self.counters = None;
    }
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut index = 0;
    while value >= 1024.0 && index < UNITS.len() - 1 {
        value /= 1024.0;
        index += 1;
    }
    if index == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[index])
    }
}

/// Parse `/proc/meminfo` style text into a memory reading.
pub fn parse_meminfo(text: &str) -> Option<Memory> {
    let mut total = None;
    let mut available = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("MemTotal:") => total = parts.next().and_then(|value| value.parse::<u64>().ok()).map(|kb| kb * 1024),
            Some("MemAvailable:") => available = parts.next().and_then(|value| value.parse::<u64>().ok()).map(|kb| kb * 1024),
            _ => {}
        }
    }
    match (total, available) {
        (Some(total), Some(available)) if total > 0 => Some(Memory { used: total.saturating_sub(available), total }),
        _ => None,
    }
}

/// CPU percent from two `/proc/stat` totals: (idle, total) before and after.
pub fn cpu_percent(previous: (u64, u64), current: (u64, u64)) -> Option<f32> {
    let idle = current.0.saturating_sub(previous.0);
    let total = current.1.saturating_sub(previous.1);
    if total == 0 {
        return None;
    }
    Some(((total.saturating_sub(idle)) as f32 / total as f32 * 100.0).clamp(0.0, 100.0))
}

pub fn parse_proc_stat(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|line| line.starts_with("cpu "))?;
    let fields: Vec<u64> = line.split_whitespace().skip(1).filter_map(|value| value.parse().ok()).collect();
    if fields.len() < 4 {
        return None;
    }
    let idle = fields[3] + fields.get(4).copied().unwrap_or(0);
    let total: u64 = fields.iter().sum();
    Some((idle, total))
}

/// `/proc/loadavg`: one, five and fifteen minute averages.
pub fn parse_loadavg(text: &str) -> Option<(f32, f32, f32)> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    if fields.len() < 3 {
        return None;
    }
    let one = fields[0].parse::<f32>().ok()?;
    let five = fields[1].parse::<f32>().ok()?;
    let fifteen = fields[2].parse::<f32>().ok()?;
    if one < 0.0 || five < 0.0 || fifteen < 0.0 {
        return None;
    }
    Some((one, five, fifteen))
}

/// `df -kP` output into disk rows. Lines that do not parse are skipped.
pub fn parse_df(text: &str) -> Vec<Disk> {
    let mut disks = Vec::new();
    for line in text.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 6 {
            if let (Ok(total), Ok(free)) = (parts[1].parse::<u64>(), parts[3].parse::<u64>()) {
                disks.push(Disk { name: parts[5].to_string(), total: total * 1024, free: free * 1024 });
            }
        }
    }
    disks
}

/// One hwmon temperature: the label and the millidegree input file.
pub fn parse_hwmon(name: &str, label: &str, input: &str) -> Option<Temperature> {
    let raw = input.trim().parse::<f32>().ok()?;
    let celsius = raw / 1000.0;
    if !(-50.0..=200.0).contains(&celsius) {
        return None;
    }
    let label = label.trim();
    let label = if label.is_empty() { name.trim() } else { label };
    if label.is_empty() {
        return None;
    }
    Some(Temperature { label: label.to_string(), celsius })
}

/// A battery from `/sys/class/power_supply`: capacity percent and status.
pub fn parse_power_supply(name: &str, capacity: &str, status: &str) -> Option<Battery> {
    let percent = capacity.trim().parse::<f32>().ok()?;
    if !(0.0..=100.0).contains(&percent) {
        return None;
    }
    let status = status.trim();
    Some(Battery {
        name: name.to_string(),
        percent,
        status: if status.is_empty() { "Unknown".into() } else { status.to_string() },
    })
}

/// The driver name from a `/sys/class/drm/card0/device/driver` symlink target.
pub fn parse_drm_driver(target: &str) -> Option<String> {
    let name = target.trim().trim_end_matches('/').rsplit('/').next()?.trim();
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    Some(name.to_string())
}

/// `systemctl --failed --no-legend --plain` output, bounded to 20 rows.
pub fn parse_failed_units(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(20)
        .map(str::to_string)
        .collect()
}

/// `journalctl -p err -b -n 20` output, bounded to 20 rows.
pub fn parse_journal_errors(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(20)
        .map(|line| line.chars().take(240).collect())
        .collect()
}

/// `smartctl -H` output: the overall health line only. A missing line stays
/// `None`; one reading is never turned into a verdict about the drive.
pub fn parse_smartctl(device: &str, text: &str) -> Option<SmartDisk> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| line.to_ascii_lowercase().contains("overall-health self-assessment test result:"))?;
    let result = line.rsplit(':').next().unwrap_or("").trim();
    let passed = if result.to_ascii_uppercase().starts_with("PASSED") {
        Some(true)
    } else if result.to_ascii_uppercase().starts_with("FAILED") {
        Some(false)
    } else {
        None
    };
    Some(SmartDisk { device: device.to_string(), passed, summary: line.chars().take(160).collect() })
}

/// `/sys/class/net/<name>/operstate`.
pub fn parse_operstate(name: &str, text: &str) -> Option<NetState> {
    let state = text.trim();
    if state.is_empty() {
        return None;
    }
    Some(NetState { name: name.to_string(), state: state.to_string() })
}

fn parse_duration_ms(text: &str) -> Option<u64> {
    let text = text.trim();
    let (number, unit) = if let Some(value) = text.strip_suffix("ms") {
        (value, "ms")
    } else if let Some(value) = text.strip_suffix('s') {
        (value, "s")
    } else if let Some(value) = text.strip_suffix("min") {
        (value, "min")
    } else {
        return None;
    };
    let value = number.trim().parse::<f64>().ok()?;
    if value < 0.0 {
        return None;
    }
    let ms = match unit {
        "ms" => value,
        "s" => value * 1000.0,
        "min" => value * 60_000.0,
        _ => return None,
    };
    Some(ms.round() as u64)
}

/// `systemd-analyze` startup line: firmware, loader, kernel, userspace, total.
pub fn parse_systemd_analyze(text: &str) -> Option<BootTime> {
    let line = text.lines().find(|line| line.trim_start().starts_with("Startup finished in"))?;
    let mut boot = BootTime { firmware_ms: None, loader_ms: None, kernel_ms: None, userspace_ms: None, total_ms: None };
    let body = line.trim().strip_prefix("Startup finished in")?;
    for part in body.split('=').next().unwrap_or("").split('+') {
        let part = part.trim();
        let Some(open) = part.find('(') else { continue };
        let Some(close) = part.rfind(')') else { continue };
        let duration = parse_duration_ms(&part[..open]);
        let label = part[open + 1..close].trim().to_ascii_lowercase();
        match label.as_str() {
            "firmware" => boot.firmware_ms = duration,
            "loader" => boot.loader_ms = duration,
            "kernel" => boot.kernel_ms = duration,
            "userspace" => boot.userspace_ms = duration,
            _ => {}
        }
    }
    if let Some(total) = body.split('=').nth(1) {
        boot.total_ms = parse_duration_ms(total);
    }
    if boot.firmware_ms.is_none() && boot.loader_ms.is_none() && boot.kernel_ms.is_none() && boot.userspace_ms.is_none() && boot.total_ms.is_none() {
        return None;
    }
    Some(boot)
}

/// Parse the Windows probe's line format. Kept pure so it can be tested.
pub fn parse_windows_probe(text: &str) -> Sample {
    let mut sample = Sample::empty(None);
    for line in text.lines() {
        let parts: Vec<&str> = line.trim().split('|').collect();
        match parts.as_slice() {
            ["cpu", value] => sample.cpu = value.parse::<f32>().ok().map(|value| value.clamp(0.0, 100.0)),
            ["mem", used, total] => {
                if let (Ok(used), Ok(total)) = (used.parse::<u64>(), total.parse::<u64>()) {
                    sample.memory = Some(Memory { used: used * 1024, total: total * 1024 });
                }
            }
            ["disk", name, total, free] => {
                if let (Ok(total), Ok(free)) = (total.parse::<u64>(), free.parse::<u64>()) {
                    sample.disks.push(Disk { name: (*name).to_string(), total, free });
                }
            }
            ["proc", pid, name, cpu, memory] => {
                if let (Ok(pid), Ok(memory)) = (pid.parse::<u32>(), memory.parse::<u64>()) {
                    sample.processes.push(Proc { pid, name: (*name).to_string(), cpu: None, memory, cpu_seconds: cpu.parse().ok() });
                }
            }
            _ => {}
        }
    }
    sample
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::process::{Command, Stdio};

    const SCRIPT: &str = r#"$cpu=(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
$os=Get-CimInstance Win32_OperatingSystem
"cpu|$cpu"
"mem|$($os.TotalVisibleMemorySize - $os.FreePhysicalMemory)|$($os.TotalVisibleMemorySize)"
Get-CimInstance Win32_LogicalDisk -Filter "DriveType=3" | ForEach-Object { "disk|$($_.DeviceID)|$($_.Size)|$($_.FreeSpace)" }
Get-Process | Sort-Object -Property WorkingSet64 -Descending | Select-Object -First 8 | ForEach-Object { "proc|$($_.Id)|$($_.ProcessName)|$($_.CPU)|$($_.WorkingSet64)" }"#;

    pub fn sample(_counters: Option<(u64, u64)>, _runner: &dyn Runner) -> Result<(Sample, Option<(u64, u64)>), String> {
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Could not ask Windows for a sample: {error}"))?;
        if !output.status.success() {
            return Err("Windows refused the system query.".into());
        }
        Ok((parse_windows_probe(&String::from_utf8_lossy(&output.stdout)), None))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::path::Path;

    fn read(path: &str) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }

    fn read_dir_names(path: &str) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(path)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    pub fn sample(counters: Option<(u64, u64)>, runner: &dyn Runner) -> Result<(Sample, Option<(u64, u64)>), String> {
        let stat = std::fs::read_to_string("/proc/stat").map_err(|error| format!("/proc/stat: {error}"))?;
        let now = parse_proc_stat(&stat).ok_or_else(|| "/proc/stat did not have a cpu line.".to_string())?;
        let memory = std::fs::read_to_string("/proc/meminfo").ok().and_then(|text| parse_meminfo(&text));
        let mut sample = Sample::empty(None);
        // The first read only records counters; the next one shows a percentage.
        sample.cpu = counters.and_then(|previous| cpu_percent(previous, now));
        sample.memory = memory;
        sample.load = read("/proc/loadavg").and_then(|text| parse_loadavg(&text));

        if let Ok(output) = runner.run("df", &["-kP"]) {
            if output.code == 0 {
                sample.disks = parse_df(&output.stdout);
            }
        }

        // GPU drivers from /sys/class/drm/card*/device/driver.
        for name in read_dir_names("/sys/class/drm") {
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let link = format!("/sys/class/drm/{name}/device/driver");
            if let Ok(target) = std::fs::read_link(&link) {
                if let Some(driver) = parse_drm_driver(&target.to_string_lossy()) {
                    sample.gpus.push(Gpu { card: name, driver });
                }
            }
        }

        // Temperatures from /sys/class/hwmon/hwmon*/temp*_input.
        for hwmon in read_dir_names("/sys/class/hwmon") {
            let base = format!("/sys/class/hwmon/{hwmon}");
            let chip = read(&format!("{base}/name")).unwrap_or_default();
            for file in read_dir_names(&base) {
                let Some(stem) = file.strip_suffix("_input") else { continue };
                if !stem.starts_with("temp") {
                    continue;
                }
                let input = read(&format!("{base}/{file}")).unwrap_or_default();
                let label = read(&format!("{base}/{stem}_label")).unwrap_or_default();
                if let Some(temp) = parse_hwmon(&chip, &label, &input) {
                    sample.temperatures.push(temp);
                }
            }
        }

        // Batteries from /sys/class/power_supply.
        for supply in read_dir_names("/sys/class/power_supply") {
            let base = format!("/sys/class/power_supply/{supply}");
            let kind = read(&format!("{base}/type")).unwrap_or_default();
            if !kind.trim().eq_ignore_ascii_case("battery") {
                continue;
            }
            let capacity = read(&format!("{base}/capacity")).unwrap_or_default();
            let status = read(&format!("{base}/status")).unwrap_or_default();
            if let Some(battery) = parse_power_supply(&supply, &capacity, &status) {
                sample.battery = Some(battery);
                break;
            }
        }

        // Network interfaces from /sys/class/net/*/operstate.
        for iface in read_dir_names("/sys/class/net") {
            if iface == "lo" {
                continue;
            }
            let state = read(&format!("/sys/class/net/{iface}/operstate")).unwrap_or_default();
            if let Some(net) = parse_operstate(&iface, &state) {
                sample.network.push(net);
            }
        }

        // Failed units, recent errors and boot time: read-only fixed argv.
        if let Ok(output) = runner.run("systemctl", &["--failed", "--no-legend", "--plain"]) {
            if output.code == 0 {
                sample.failed_units = parse_failed_units(&output.stdout);
            }
        }
        if let Ok(output) = runner.run("journalctl", &["-p", "err", "-b", "-n", "20", "--no-pager", "-o", "short-iso"]) {
            if output.code == 0 {
                sample.recent_errors = parse_journal_errors(&output.stdout);
            }
        }
        if let Ok(output) = runner.run("systemd-analyze", &[]) {
            if output.code == 0 {
                sample.boot = parse_systemd_analyze(&output.stdout);
            }
        }

        // SMART health, read-only, only for block devices that exist.
        let mut smart_checked = 0;
        for block in read_dir_names("/sys/block") {
            if smart_checked >= 4 {
                break;
            }
            if !(block.starts_with("sd") || block.starts_with("nvme") || block.starts_with("vd") || block.starts_with("hd")) {
                continue;
            }
            let device = format!("/dev/{block}");
            if !Path::new(&device).exists() {
                continue;
            }
            smart_checked += 1;
            if let Ok(output) = runner.run("smartctl", &["-H", &device]) {
                if output.code == 0 || output.code == 4 {
                    if let Some(disk) = parse_smartctl(&device, &output.stdout) {
                        sample.smart.push(disk);
                    }
                }
            }
        }

        Ok((sample, Some(now)))
    }
}

/// One real sample as `key=value` lines for the Linux guest probe. Two reads
/// 150 ms apart give a real CPU percentage from the `/proc/stat` counters.
pub fn probe_lines() -> Result<Vec<String>, String> {
    let (_, counters) = platform::sample(None, &RealRunner)?;
    if counters.is_some() {
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    let (sample, _) = platform::sample(counters, &RealRunner)?;
    let mut lines = Vec::new();
    lines.push(format!("cpu_percent={}", sample.cpu.map(|value| format!("{value:.1}")).unwrap_or_else(|| "unavailable".into())));
    if let Some(memory) = &sample.memory {
        lines.push(format!("memory_used_bytes={}", memory.used));
        lines.push(format!("memory_total_bytes={}", memory.total));
        lines.push(format!("memory_percent={:.1}", memory.percent()));
    } else {
        lines.push("memory_percent=unavailable".into());
    }
    if let Some((one, five, fifteen)) = sample.load {
        lines.push(format!("loadavg={one:.2},{five:.2},{fifteen:.2}"));
    } else {
        lines.push("loadavg=unavailable".into());
    }
    for disk in &sample.disks {
        lines.push(format!("disk={} used_percent={:.1}", disk.name, disk.used_percent()));
    }
    for gpu in &sample.gpus {
        lines.push(format!("gpu={} driver={}", gpu.card, gpu.driver));
    }
    for temp in &sample.temperatures {
        lines.push(format!("temperature={} celsius={:.1}", temp.label, temp.celsius));
    }
    if let Some(battery) = &sample.battery {
        lines.push(format!("battery={} percent={:.0} status={}", battery.name, battery.percent, battery.status));
    } else {
        lines.push("battery=not_present".into());
    }
    for net in &sample.network {
        lines.push(format!("network={} state={}", net.name, net.state));
    }
    for unit in &sample.failed_units {
        lines.push(format!("failed_unit={unit}"));
    }
    for error in &sample.recent_errors {
        lines.push(format!("recent_error={error}"));
    }
    if let Some(boot) = &sample.boot {
        lines.push(format!("boot_total_ms={}", boot.total_ms.map(|value| value.to_string()).unwrap_or_else(|| "unavailable".into())));
    } else {
        lines.push("boot_total_ms=unavailable".into());
    }
    for disk in &sample.smart {
        lines.push(format!("smart={} result={}", disk.device, match disk.passed { Some(true) => "PASSED", Some(false) => "FAILED", None => "UNKNOWN" }));
    }
    if sample.smart.is_empty() {
        lines.push("smart=unavailable".into());
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cpu: f32, mem: (u64, u64)) -> Sample {
        let mut sample = Sample::empty(None);
        sample.at_ms = 0;
        sample.cpu = Some(cpu);
        sample.memory = Some(Memory { used: mem.0, total: mem.1 });
        sample
    }

    #[test]
    fn meminfo_and_cpu_math_are_correct() {
        let memory = parse_meminfo("MemTotal: 16000000 kB\nMemAvailable: 4000000 kB\n").unwrap();
        assert_eq!(memory.total, 16_000_000 * 1024);
        assert!((memory.percent() - 75.0).abs() < 0.01);
        assert!(parse_meminfo("nothing").is_none());
        assert_eq!(cpu_percent((100, 200), (150, 300)), Some(50.0));
        assert_eq!(cpu_percent((1, 1), (1, 1)), None);
        let (idle, total) = parse_proc_stat("cpu  10 0 10 80 0 0 0\ncpu0 1 2 3").unwrap();
        assert_eq!(idle, 80);
        assert_eq!(total, 100);
    }

    #[test]
    fn windows_probe_text_becomes_a_sample() {
        let text = "cpu|37\nmem|8388608|16777216\ndisk|C:|500000|100000\nproc|42|aether|12.5|104857600\n";
        let sample = parse_windows_probe(text);
        assert_eq!(sample.cpu, Some(37.0));
        assert_eq!(sample.memory.unwrap().used, 8_388_608 * 1024);
        assert_eq!(sample.disks[0].name, "C:");
        assert!((sample.disks[0].used_percent() - 80.0).abs() < 0.01);
        assert_eq!(sample.processes[0].name, "aether");
        assert_eq!(sample.processes[0].cpu_seconds, Some(12.5));
        assert!(sample.processes[0].cpu.is_none());
    }

    #[test]
    fn history_is_bounded_and_alerts_follow_thresholds() {
        let mut health = Health::new();
        for value in 0..200 {
            health.ingest(sample(value as f32 % 100.0, (1, 2)));
        }
        assert_eq!(health.samples().len(), 180);
        health.clear();
        health.ingest(sample(95.0, (95, 100)));
        let alerts = health.alerts();
        assert_eq!(alerts.len(), 2);
        assert!(alerts.iter().any(|alert| alert.level == Level::Critical));
        assert_eq!(health.verdict().1, Level::Critical);
        health.clear();
        health.ingest(sample(12.0, (10, 100)));
        assert!(health.alerts().is_empty());
        assert_eq!(health.verdict().0, "All readings are healthy");
    }

    #[test]
    fn failed_samples_are_reported_not_hidden() {
        let mut health = Health::new();
        health.ingest(Sample::empty(Some("query refused".into())));
        assert_eq!(health.alerts()[0].level, Level::Warning);
        assert!(health.status().contains("unknown"));
        assert!(health.cpu_history().is_empty());
    }

    #[test]
    fn human_sizes_are_readable() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2.0 KB");
        assert_eq!(human_size(5 * 1024 * 1024 * 1024), "5.0 GB");
    }

    #[test]
    fn linux_parsers_read_the_fixtures() {
        let load = parse_loadavg("0.42 0.35 0.30 1/523 12345\n").unwrap();
        assert!((load.0 - 0.42).abs() < 0.001 && (load.2 - 0.30).abs() < 0.001);
        let temp = parse_hwmon("coretemp", "Package id 0", "45000\n").unwrap();
        assert_eq!(temp.label, "Package id 0");
        assert!((temp.celsius - 45.0).abs() < 0.01);
        assert!(parse_hwmon("coretemp", "", "not-a-number").is_none());
        let battery = parse_power_supply("BAT0", "82\n", "Discharging\n").unwrap();
        assert_eq!(battery.percent, 82.0);
        assert_eq!(battery.status, "Discharging");
        assert_eq!(parse_drm_driver("../../../bus/pci/drivers/i915\n").as_deref(), Some("i915"));
        assert_eq!(parse_operstate("eth0", "up\n").unwrap().state, "up");
        let boot = parse_systemd_analyze("Startup finished in 2.345s (firmware) + 1.234s (loader) + 3.456s (kernel) + 8.901s (userspace) = 15.936s\n").unwrap();
        assert_eq!(boot.firmware_ms, Some(2345));
        assert_eq!(boot.total_ms, Some(15936));
        let smart = parse_smartctl("/dev/sda", "SMART overall-health self-assessment test result: PASSED\n").unwrap();
        assert_eq!(smart.passed, Some(true));
        assert!(parse_smartctl("/dev/sda", "no health line").is_none());
        assert_eq!(parse_failed_units("a.service loaded failed failed A\n\n").len(), 1);
        assert_eq!(parse_journal_errors("one\ntwo\n").len(), 2);
        assert_eq!(parse_df("Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/sda2 40000000 12000000 28000000 30% /\n").len(), 1);
    }

    #[test]
    fn sampling_stops_when_the_surface_is_closed() {
        let mut health = Health::new();
        assert!(!health.is_active());
        assert!(!health.refresh(true), "a closed surface must not sample");
        assert!(health.samples().is_empty());
        health.set_active(true);
        assert!(health.is_active());
        health.set_active(false);
        assert!(!health.refresh(true));
    }
}

// ---------------------------------------------------------------------------
// `--test-health`: fixture-driven self-test, no real service is changed.
// ---------------------------------------------------------------------------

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

const FIX_STAT: &str = include_str!("../../tests/fixtures/linux/proc_stat.txt");
const FIX_MEMINFO: &str = include_str!("../../tests/fixtures/linux/proc_meminfo.txt");
const FIX_LOADAVG: &str = include_str!("../../tests/fixtures/linux/proc_loadavg.txt");
const FIX_DF: &str = include_str!("../../tests/fixtures/linux/df_kP.txt");
const FIX_HWMON_NAME: &str = include_str!("../../tests/fixtures/linux/hwmon_coretemp_name.txt");
const FIX_HWMON_LABEL: &str = include_str!("../../tests/fixtures/linux/hwmon_coretemp_temp1_label.txt");
const FIX_HWMON_INPUT: &str = include_str!("../../tests/fixtures/linux/hwmon_coretemp_temp1_input.txt");
const FIX_BATTERY_CAPACITY: &str = include_str!("../../tests/fixtures/linux/power_supply_BAT0_capacity.txt");
const FIX_BATTERY_STATUS: &str = include_str!("../../tests/fixtures/linux/power_supply_BAT0_status.txt");
const FIX_DRM_DRIVER: &str = include_str!("../../tests/fixtures/linux/drm_card0_driver.txt");
const FIX_NET_ETH0: &str = include_str!("../../tests/fixtures/linux/net_eth0_operstate.txt");
const FIX_SYSTEMCTL_FAILED: &str = include_str!("../../tests/fixtures/linux/systemctl_failed.txt");
const FIX_JOURNAL: &str = include_str!("../../tests/fixtures/linux/journalctl_err.txt");
const FIX_ANALYZE: &str = include_str!("../../tests/fixtures/linux/systemd_analyze.txt");
const FIX_SMART: &str = include_str!("../../tests/fixtures/linux/smartctl_health.txt");

pub fn self_test() -> i32 {
    println!("system health self-test");
    let mut checks = Checks { passed: 0, failed: 0 };

    // 1. CPU, memory and load from /proc fixtures.
    {
        let (idle, total) = parse_proc_stat(FIX_STAT).expect("cpu line");
        checks.check("proc/stat totals are read", total == 10120 && idle == 8600, format!("idle {idle} total {total}"));
        let memory = parse_meminfo(FIX_MEMINFO).expect("meminfo");
        checks.check("meminfo gives total and available", memory.total == 8_000_000 * 1024 && memory.used == 4_000_000 * 1024, format!("{:?}", memory));
        let load = parse_loadavg(FIX_LOADAVG).expect("loadavg");
        checks.check("loadavg gives three averages", (load.0 - 0.42).abs() < 0.001 && (load.1 - 0.35).abs() < 0.001 && (load.2 - 0.30).abs() < 0.001, format!("{load:?}"));
        checks.check("a broken loadavg is not guessed", parse_loadavg("not a load").is_none(), "guessed");
    }

    // 2. Disks from df.
    {
        let disks = parse_df(FIX_DF);
        checks.check("df rows are parsed", disks.len() == 3, disks.len());
        checks.check("df sizes are in bytes", disks[0].total == 40_000_000 * 1024 && disks[0].name == "/", format!("{:?}", disks[0]));
        checks.check("df used percent is computed", (disks[0].used_percent() - 30.0).abs() < 0.01, disks[0].used_percent());
        checks.check("a df header alone gives no disks", parse_df("Filesystem 1024-blocks Used Available Capacity Mounted on\n").is_empty(), "invented disk");
    }

    // 3. GPU driver, temperatures, battery and network from /sys fixtures.
    {
        let driver = parse_drm_driver(FIX_DRM_DRIVER).expect("driver");
        checks.check("the DRM driver name is read from the symlink", driver == "i915", driver);
        checks.check("a missing driver target is not invented", parse_drm_driver("").is_none(), "guessed");
        let temp = parse_hwmon(FIX_HWMON_NAME, FIX_HWMON_LABEL, FIX_HWMON_INPUT).expect("temperature");
        checks.check("a hwmon temperature is converted to Celsius", (temp.celsius - 45.0).abs() < 0.01 && temp.label == "Package id 0", format!("{temp:?}"));
        checks.check("an impossible temperature is rejected", parse_hwmon("x", "y", "999000").is_none(), "accepted 999 C");
        let battery = parse_power_supply("BAT0", FIX_BATTERY_CAPACITY, FIX_BATTERY_STATUS).expect("battery");
        checks.check("battery capacity and status are read", battery.percent == 82.0 && battery.status == "Discharging", format!("{battery:?}"));
        checks.check("a battery above 100% is rejected", parse_power_supply("BAT0", "150", "Full").is_none(), "accepted 150%");
        let net = parse_operstate("eth0", FIX_NET_ETH0).expect("net");
        checks.check("the interface state is read", net.name == "eth0" && net.state == "up", format!("{net:?}"));
    }

    // 4. Failed units, recent errors, boot time and SMART from fixtures.
    {
        let units = parse_failed_units(FIX_SYSTEMCTL_FAILED);
        checks.check("failed units are listed", units.len() == 1 && units[0].contains("bluetooth.service"), format!("{units:?}"));
        let errors = parse_journal_errors(FIX_JOURNAL);
        checks.check("recent errors are listed", errors.len() == 2 && errors[0].contains("i915"), format!("{errors:?}"));
        let many: String = (0..50).map(|index| format!("error {index}\n")).collect();
        checks.check("recent errors are bounded to 20", parse_journal_errors(&many).len() == 20, parse_journal_errors(&many).len());
        let boot = parse_systemd_analyze(FIX_ANALYZE).expect("boot");
        checks.check("boot stages are parsed", boot.firmware_ms == Some(2345) && boot.loader_ms == Some(1234) && boot.kernel_ms == Some(3456) && boot.userspace_ms == Some(8901) && boot.total_ms == Some(15936), format!("{boot:?}"));
        checks.check("a missing startup line is not invented", parse_systemd_analyze("graphical.target reached after 8.8s").is_none(), "guessed");
        let smart = parse_smartctl("/dev/sda", FIX_SMART).expect("smart");
        checks.check("SMART health is read as one line", smart.passed == Some(true) && smart.device == "/dev/sda", format!("{smart:?}"));
        checks.check("a missing SMART line stays unknown", parse_smartctl("/dev/sda", "no data").is_none(), "guessed");
    }

    // 5. A sample built from the fixtures carries every reader and alerts honestly.
    {
        let mut sample = Sample::empty(None);
        sample.cpu = Some(12.0);
        sample.memory = parse_meminfo(FIX_MEMINFO);
        sample.load = parse_loadavg(FIX_LOADAVG);
        sample.disks = parse_df(FIX_DF);
        sample.gpus.push(Gpu { card: "card0".into(), driver: "i915".into() });
        sample.temperatures.push(parse_hwmon(FIX_HWMON_NAME, FIX_HWMON_LABEL, FIX_HWMON_INPUT).unwrap());
        sample.battery = parse_power_supply("BAT0", FIX_BATTERY_CAPACITY, FIX_BATTERY_STATUS);
        sample.network.push(parse_operstate("eth0", FIX_NET_ETH0).unwrap());
        sample.failed_units = parse_failed_units(FIX_SYSTEMCTL_FAILED);
        sample.recent_errors = parse_journal_errors(FIX_JOURNAL);
        sample.boot = parse_systemd_analyze(FIX_ANALYZE);
        sample.smart.push(parse_smartctl("/dev/sda", FIX_SMART).unwrap());
        let mut health = Health::new();
        health.ingest(sample);
        let latest = health.latest().expect("sample");
        checks.check("every reader lands in one sample", latest.gpus.len() == 1 && latest.temperatures.len() == 1 && latest.battery.is_some() && latest.network.len() == 1 && latest.boot.is_some() && latest.smart.len() == 1, "missing reader");
        checks.check("a failed unit raises a warning", health.alerts().iter().any(|alert| alert.text.contains("failed systemd unit")), format!("{:?}", health.alerts()));
        checks.check("history is bounded to 180 samples", {
            for _ in 0..200 {
                health.ingest(Sample::empty(None));
            }
            health.samples().len() == 180
        }, health.samples().len());
    }

    // 6. Sampling only while the surface is open; no daemon.
    {
        let mut health = Health::new();
        checks.check("a new Health is inactive", !health.is_active(), "active");
        checks.check("a closed surface takes no sample", !health.refresh(true) && health.samples().is_empty(), "sampled");
        health.set_active(true);
        checks.check("an open surface samples once", health.refresh(true) && health.samples().len() == 1, "no sample");
        checks.check("the interval throttles the next sample", !health.refresh(false), "sampled too soon");
        health.set_active(false);
        checks.check("closing the surface stops sampling", !health.refresh(true), "sampled after close");
    }

    // 7. Missing files and tools stay empty, never invented.
    {
        let empty = Sample::empty(None);
        checks.check("an empty sample has no invented GPU", empty.gpus.is_empty(), "gpu");
        checks.check("an empty sample has no invented battery", empty.battery.is_none(), "battery");
        checks.check("an empty sample has no invented temperature", empty.temperatures.is_empty(), "temperature");
        checks.check("an empty sample has no invented boot time", empty.boot.is_none(), "boot");
        checks.check("an empty sample has no invented SMART result", empty.smart.is_empty(), "smart");
        checks.check("an empty sample has no invented failed unit", empty.failed_units.is_empty(), "unit");
    }

    println!("\nhealth self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}
