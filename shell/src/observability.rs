//! Observability (mission 57).
//!
//! One place answers "how long has this run been up, how slow was the last
//! frame, how slow was the last call, how much memory does this process hold,
//! and what did it just do". The Hub panel, the `--observability-demo` run and
//! the `core.observability` action all print [`Report::lines`], so the health
//! and resource text has one source.
//!
//! Every number is measured: uptime from one `Instant` taken at startup, frame
//! time from real draws, command time from real action calls, memory from
//! `memory::sample` (the same reading the memory directive reports). When the
//! platform refuses the memory reading, the report says so and shows no byte
//! figure, because a made-up number is worse than a missing one.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Trace records kept. The oldest is dropped first.
pub const TRACE_CAP: usize = 256;
/// Frame samples kept: four seconds at 60 Hz.
pub const FRAME_CAP: usize = 240;
/// Command samples kept.
pub const COMMAND_CAP: usize = 64;
/// A trace line is cut at this many characters, so one long action cannot
/// grow the ring past its byte budget.
const TRACE_TEXT_MAX: usize = 160;

/// The sentence every surface shows while the module is off.
pub const OFF_LINE: &str = "The observability module is off; nothing is measured.";

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub id: String,
    pub micros: u64,
    pub ok: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub uptime_ms: u64,
    pub kind: &'static str,
    pub text: String,
}

pub struct Observability {
    started: Instant,
    frame_clock: Option<Instant>,
    frames: VecDeque<u64>,
    commands: VecDeque<Command>,
    trace: VecDeque<Trace>,
    memory: Option<u64>,
    memory_at: Option<Instant>,
    memory_error: Option<String>,
}

impl Default for Observability {
    fn default() -> Self {
        Self::new()
    }
}

impl Observability {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            frame_clock: None,
            frames: VecDeque::new(),
            commands: VecDeque::new(),
            trace: VecDeque::new(),
            memory: None,
            memory_at: None,
            memory_error: None,
        }
    }

    /// How long this shell has been running. The one uptime source.
    pub fn uptime(&self) -> Duration {
        self.started.elapsed()
    }

    /// Record one real frame: the time since the previous draw, measured here.
    /// Returns the sample it kept, or `None` for the first draw.
    pub fn tick_frame(&mut self) -> Option<u64> {
        let now = Instant::now();
        let previous = self.frame_clock.replace(now)?;
        let micros = now.duration_since(previous).as_micros() as u64;
        self.frames.push_back(micros);
        while self.frames.len() > FRAME_CAP {
            self.frames.pop_front();
        }
        Some(micros)
    }

    /// Record one action call with the time it really took and its outcome.
    pub fn note_command(&mut self, id: &str, micros: u64, ok: bool) {
        self.commands.push_back(Command { id: id.to_string(), micros, ok });
        while self.commands.len() > COMMAND_CAP {
            self.commands.pop_front();
        }
    }

    /// Append one trace record, stamped with the same uptime the report shows.
    pub fn trace(&mut self, kind: &'static str, text: impl Into<String>) {
        let mut text = text.into();
        if text.chars().count() > TRACE_TEXT_MAX {
            text = text.chars().take(TRACE_TEXT_MAX).collect::<String>() + "…";
        }
        self.trace.push_back(Trace { uptime_ms: self.uptime().as_millis() as u64, kind, text });
        while self.trace.len() > TRACE_CAP {
            self.trace.pop_front();
        }
    }

    /// Take a memory reading when the last one is at least a second old. The
    /// number is this process's resident set, read by `memory::sample`.
    pub fn sample_memory_if_due(&mut self) {
        if self.memory_at.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
            return;
        }
        match crate::memory::sample() {
            Some(sample) if sample.working_set > 0 => {
                self.memory = Some(sample.working_set);
                self.memory_error = None;
                self.memory_at = Some(Instant::now());
            }
            _ => {
                self.memory = None;
                self.memory_error = Some("the platform returned no reading".into());
                self.memory_at = Some(Instant::now());
            }
        }
    }

    /// Show the fallback text without a number. Used by the demo and the tests
    /// to prove the failure path reads honestly; it never writes a figure.
    pub fn fail_memory(&mut self, why: &str) {
        self.memory = None;
        self.memory_error = Some(why.to_string());
        self.memory_at = Some(Instant::now());
    }

    pub fn frames_len(&self) -> usize {
        self.frames.len()
    }

    pub fn commands_len(&self) -> usize {
        self.commands.len()
    }

    pub fn trace_len(&self) -> usize {
        self.trace.len()
    }

    pub fn clear(&mut self) {
        self.frames.clear();
        self.commands.clear();
        self.trace.clear();
        self.memory = None;
        self.memory_at = None;
        self.memory_error = None;
        self.frame_clock = None;
    }

    /// The report every surface prints.
    pub fn report(&self) -> Report {
        let mut sorted: Vec<u64> = self.frames.iter().copied().collect();
        sorted.sort_unstable();
        let slowest = self.commands.iter().max_by_key(|command| command.micros).map(|command| (command.id.clone(), command.micros));
        Report {
            uptime: self.uptime(),
            frames: self.frames.len(),
            p50: percentile(&sorted, 50),
            p95: percentile(&sorted, 95),
            worst: sorted.last().copied(),
            memory: self.memory,
            memory_error: self.memory_error.clone(),
            commands: self.commands.len(),
            refused: self.commands.iter().filter(|command| !command.ok).count(),
            slowest,
            trace_len: self.trace.len(),
            trace: self.trace.iter().rev().take(3).map(|entry| format!("{} {:<6} {}", uptime_text(Duration::from_millis(entry.uptime_ms)), entry.kind, entry.text)).collect(),
        }
    }
}

/// One line each: uptime, frames, memory, commands, then the newest traces.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub uptime: Duration,
    pub frames: usize,
    pub p50: Option<u64>,
    pub p95: Option<u64>,
    pub worst: Option<u64>,
    pub memory: Option<u64>,
    pub memory_error: Option<String>,
    pub commands: usize,
    pub refused: usize,
    pub slowest: Option<(String, u64)>,
    pub trace_len: usize,
    pub trace: Vec<String>,
}

impl Report {
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!("Uptime {} · {} frame(s) measured", uptime_text(self.uptime), self.frames)];
        lines.push(match (self.p50, self.p95, self.worst) {
            (Some(p50), Some(p95), Some(worst)) => format!("Frame time p50 {} · p95 {} · worst {}", micros_text(p50), micros_text(p95), micros_text(worst)),
            _ => "Frame time: no frame measured yet".into(),
        });
        lines.push(self.memory_line());
        lines.push(match &self.slowest {
            Some((id, micros)) => format!("Commands {} ({} refused) · slowest {id} {}", self.commands, self.refused, micros_text(*micros)),
            None => format!("Commands {} ({} refused) · none yet", self.commands, self.refused),
        });
        for entry in &self.trace {
            lines.push(entry.clone());
        }
        lines
    }

    /// The memory line alone. A failed probe names the failure and shows no
    /// figure, so a refusal cannot look like a reading.
    pub fn memory_line(&self) -> String {
        match (self.memory, &self.memory_error) {
            (Some(bytes), _) => format!("Memory {} resident ({})", crate::memory::mib(bytes), short_source()),
            (None, Some(why)) => format!("Memory unavailable: {why}; no number is shown"),
            (None, None) => "Memory: no reading taken yet".into(),
        }
    }
}

fn short_source() -> &'static str {
    if cfg!(windows) {
        "WorkingSetSize"
    } else {
        "/proc/self/statm"
    }
}

fn percentile(sorted: &[u64], percent: usize) -> Option<u64> {
    if sorted.is_empty() {
        return None;
    }
    let rank = (percent * sorted.len()).div_ceil(100).max(1);
    sorted.get(rank - 1).copied()
}

/// `7s`, `2m 05s`, `1h 03m`.
pub fn uptime_text(uptime: Duration) -> String {
    let seconds = uptime.as_secs();
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {:02}m", seconds / 3600, (seconds % 3600) / 60)
    }
}

/// `840 µs` below a millisecond, `12.4 ms` above it.
pub fn micros_text(micros: u64) -> String {
    if micros < 1_000 {
        format!("{micros} µs")
    } else {
        format!("{:.1} ms", micros as f64 / 1_000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_come_from_the_frames_it_saw() {
        let mut obs = Observability::new();
        obs.tick_frame();
        for _ in 0..100 {
            std::thread::sleep(Duration::from_micros(50));
            obs.tick_frame();
        }
        let report = obs.report();
        assert_eq!(report.frames, 100);
        let p50 = report.p50.unwrap();
        let p95 = report.p95.unwrap();
        assert!(p50 <= p95, "p50 {p50} p95 {p95}");
        assert!(report.worst.unwrap() >= p95);
    }

    #[test]
    fn rings_are_bounded_and_drop_the_oldest() {
        let mut obs = Observability::new();
        obs.tick_frame();
        for _ in 0..(FRAME_CAP + 60) {
            obs.tick_frame();
        }
        assert_eq!(obs.frames_len(), FRAME_CAP);
        for index in 0..(TRACE_CAP + 44) {
            obs.trace("probe", format!("line {index}"));
        }
        assert_eq!(obs.trace_len(), TRACE_CAP);
        assert!(obs.report().trace[0].ends_with(&format!("line {}", TRACE_CAP + 43)));
        for index in 0..(COMMAND_CAP + 36) {
            obs.note_command("notify", index as u64, true);
        }
        assert_eq!(obs.commands_len(), COMMAND_CAP);
    }

    #[test]
    fn a_failed_memory_reading_names_itself_and_shows_no_number() {
        let mut obs = Observability::new();
        obs.fail_memory("simulated: the platform probe refused");
        let line = obs.report().memory_line();
        assert!(line.contains("Memory unavailable: simulated"));
        assert!(!line.contains("MiB"), "{line}");
    }

    #[test]
    fn commands_report_their_count_their_refusals_and_the_slowest() {
        let mut obs = Observability::new();
        obs.note_command("hub.open", 120, true);
        obs.note_command("nope", 340, false);
        let report = obs.report();
        assert_eq!(report.commands, 2);
        assert_eq!(report.refused, 1);
        assert_eq!(report.slowest, Some(("nope".to_string(), 340)));
        assert!(report.lines()[3].contains("2 (1 refused)"));
        assert!(report.lines()[3].contains("slowest nope 340 µs"));
    }

    #[test]
    fn trace_text_is_cut_at_the_byte_budget() {
        let mut obs = Observability::new();
        obs.trace("action", "x".repeat(5_000));
        let entry = obs.report();
        assert_eq!(obs.trace_len(), 1);
        assert!(entry.trace[0].chars().count() < TRACE_TEXT_MAX + 40, "{}", entry.trace[0]);
    }

    #[test]
    fn time_text_is_readable() {
        assert_eq!(uptime_text(Duration::from_secs(7)), "7s");
        assert_eq!(uptime_text(Duration::from_secs(125)), "2m 05s");
        assert_eq!(uptime_text(Duration::from_secs(3_780)), "1h 03m");
        assert_eq!(micros_text(840), "840 µs");
        assert_eq!(micros_text(12_400), "12.4 ms");
    }
}
