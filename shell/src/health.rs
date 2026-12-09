//! System Health Center (mission 42).
//!
//! Every number here comes from the operating system at the moment of the
//! sample: Windows through one CIM/process query, Linux through `/proc` and
//! `df`. When a value is not readable it stays `None` and the surface says why.
//! Nothing is invented and no synthetic graph is drawn.

use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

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
pub struct Sample {
    pub at_ms: u64,
    pub cpu: Option<f32>,
    pub memory: Option<Memory>,
    pub disks: Vec<Disk>,
    pub processes: Vec<Proc>,
    pub error: Option<String>,
}

impl Sample {
    pub fn empty(error: Option<String>) -> Self {
        Self { at_ms: now_ms(), cpu: None, memory: None, disks: Vec::new(), processes: Vec::new(), error }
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

#[derive(Clone, Debug)]
pub struct Health {
    samples: VecDeque<Sample>,
    pub interval_ms: u64,
    pub paused: bool,
    last_refresh: u64,
    previous: Option<Sample>,
    /// Linux CPU counters from the previous read, so the next read can show a
    /// percentage. Windows returns None because it reports the percentage.
    counters: Option<(u64, u64)>,
}

impl Default for Health {
    fn default() -> Self {
        Self::new()
    }
}

impl Health {
    pub fn new() -> Self {
        Self { samples: VecDeque::new(), interval_ms: 2_000, paused: false, last_refresh: 0, previous: None, counters: None }
    }

    pub fn samples(&self) -> &VecDeque<Sample> {
        &self.samples
    }

    pub fn latest(&self) -> Option<&Sample> {
        self.samples.front()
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

    /// Take a fresh sample, at most once per interval unless forced.
    pub fn refresh(&mut self, force: bool) -> bool {
        if self.paused {
            return false;
        }
        let now = now_ms();
        if !force && now.saturating_sub(self.last_refresh) < self.interval_ms {
            return false;
        }
        match platform::sample(self.counters) {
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

    pub fn sample(_counters: Option<(u64, u64)>) -> Result<(Sample, Option<(u64, u64)>), String> {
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
    use std::process::{Command, Stdio};

    pub fn sample(counters: Option<(u64, u64)>) -> Result<(Sample, Option<(u64, u64)>), String> {
        let stat = std::fs::read_to_string("/proc/stat").map_err(|error| format!("/proc/stat: {error}"))?;
        let now = parse_proc_stat(&stat).ok_or_else(|| "/proc/stat did not have a cpu line.".to_string())?;
        let memory = std::fs::read_to_string("/proc/meminfo").ok().and_then(|text| parse_meminfo(&text));
        let mut sample = Sample::empty(None);
        // The first read only records counters; the next one shows a percentage.
        sample.cpu = counters.and_then(|previous| cpu_percent(previous, now));
        sample.memory = memory;
        if let Ok(output) = Command::new("df").args(["-kP"]).stdin(Stdio::null()).output() {
            for line in String::from_utf8_lossy(&output.stdout).lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 6 {
                    if let (Ok(total), Ok(free)) = (parts[1].parse::<u64>(), parts[3].parse::<u64>()) {
                        sample.disks.push(Disk { name: parts[5].to_string(), total: total * 1024, free: free * 1024 });
                    }
                }
            }
        }
        Ok((sample, Some(now)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cpu: f32, mem: (u64, u64)) -> Sample {
        Sample { at_ms: 0, cpu: Some(cpu), memory: Some(Memory { used: mem.0, total: mem.1 }), disks: vec![], processes: vec![], error: None }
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
}
