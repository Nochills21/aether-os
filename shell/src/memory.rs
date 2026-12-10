//! Real memory numbers for Aether (project-wide directive).
//!
//! Aether is one Rust program: an egui window, its own paint code and, at rest,
//! no helper process. The numbers here come from the operating system for this
//! process and for its children, and every one of them is measured, never
//! estimated. The metric is named wherever a number is printed.

/// Idle core desktop target.
pub const IDLE_TARGET: u64 = 384 * MIB;
/// Idle core desktop budget.
pub const IDLE_BUDGET: u64 = 512 * MIB;
/// Normal desktop multitasking budget.
pub const MULTITASK_BUDGET: u64 = 768 * MIB;
/// Absolute ceiling for all Aether-owned processes.
pub const CEILING: u64 = 1024 * MIB;
const MIB: u64 = 1024 * 1024;

/// One reading of this process.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    /// Resident bytes: what the process holds in physical memory.
    pub working_set: u64,
    /// Private bytes: committed memory that no other process shares.
    pub private: u64,
    /// The largest working set this process has had.
    pub peak: u64,
}

/// The name of the metric pair a reading uses.
pub fn metric() -> &'static str {
    if cfg!(windows) {
        "GetProcessMemoryInfo WorkingSetSize (resident) and PrivateUsage (private bytes)"
    } else {
        "Linux /proc/self/statm resident pages; private bytes are not reported"
    }
}

/// One reading of a child process.
#[derive(Clone, Debug, PartialEq)]
pub struct Child {
    pub pid: u32,
    pub working_set: u64,
    pub private: u64,
}

/// The reading for this process.
pub fn sample() -> Option<Sample> {
    imp::sample()
}

/// The children of this process, with their own memory.
pub fn children() -> Vec<Child> {
    imp::children()
}

/// A bounded record of readings, so a long run cannot grow without limit.
#[derive(Clone, Debug, Default)]
pub struct Meter {
    pub samples: Vec<Sample>,
    pub peak: u64,
    /// True when the platform refused a reading.
    pub missing: bool,
}

impl Meter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Take one reading. Keeps the last 240 (four minutes at one a second).
    pub fn take(&mut self) -> Option<Sample> {
        let Some(sample) = sample() else {
            self.missing = true;
            return None;
        };
        self.peak = self.peak.max(sample.working_set);
        self.samples.push(sample);
        if self.samples.len() > 240 {
            self.samples.remove(0);
        }
        Some(sample)
    }

    pub fn latest(&self) -> Option<Sample> {
        self.samples.last().copied()
    }

    /// The label for a budget check on a measured number.
    pub fn verdict(&self, bytes: u64, budget: u64) -> &'static str {
        if bytes <= budget {
            "within budget"
        } else {
            "OVER budget"
        }
    }
}

/// Format bytes as MiB with one decimal.
pub fn mib(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / MIB as f64)
}

/// The change from `before` to `now`, with its sign, for a leak check.
pub fn signed(now: u64, before: u64) -> String {
    let delta = now as i64 - before as i64;
    format!("{}{}", if delta >= 0 { "+" } else { "-" }, mib(delta.unsigned_abs()))
}

#[cfg(windows)]
mod imp {
    use super::{Child, Sample};

    pub fn sample() -> Option<Sample> {
        use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;

        unsafe {
            let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) == 0 {
                return None;
            }
            Some(Sample {
                working_set: counters.WorkingSetSize as u64,
                // The page-file usage is the private part of the working set.
                private: counters.PagefileUsage as u64,
                peak: counters.PeakWorkingSetSize as u64,
            })
        }
    }

    /// Children through Toolhelp: a snapshot of every process, then the ones
    /// whose parent is this process. A child that has gone is skipped.
    pub fn children() -> Vec<Child> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
        };
        use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::{GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

        let mut out = Vec::new();
        unsafe {
            let me = GetCurrentProcessId();
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == 0 {
                return out;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snapshot, &mut entry);
            while ok != 0 {
                if entry.th32ParentProcessID == me {
                    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                    if handle != 0 {
                        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
                        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
                        if GetProcessMemoryInfo(handle, &mut counters, counters.cb) != 0 {
                            out.push(Child {
                                pid: entry.th32ProcessID,
                                working_set: counters.WorkingSetSize as u64,
                                private: counters.PagefileUsage as u64,
                            });
                        }
                        CloseHandle(handle);
                    }
                }
                ok = Process32NextW(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
        }
        out
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Child, Sample};

    pub fn sample() -> Option<Sample> {
        let text = std::fs::read_to_string("/proc/self/statm").ok()?;
        let resident: u64 = text.split_whitespace().nth(1)?.parse().ok()?;
        let bytes = resident * 4096;
        Some(Sample { working_set: bytes, private: 0, peak: bytes })
    }

    pub fn children() -> Vec<Child> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_moves_and_is_bounded() {
        let mut meter = Meter::new();
        if meter.take().is_none() {
            assert!(meter.missing);
            return;
        }
        assert!(meter.latest().is_some());
        assert!(meter.peak >= meter.latest().unwrap().working_set);
        for _ in 0..300 {
            meter.take();
        }
        assert!(meter.samples.len() <= 240, "the meter kept {} readings", meter.samples.len());
    }

    #[test]
    fn budgets_are_ordered_and_match_the_directive() {
        assert!(IDLE_TARGET < IDLE_BUDGET && IDLE_BUDGET < MULTITASK_BUDGET && MULTITASK_BUDGET < CEILING);
        assert_eq!(IDLE_TARGET / MIB, 384);
        assert_eq!(IDLE_BUDGET / MIB, 512);
        assert_eq!(MULTITASK_BUDGET / MIB, 768);
        assert_eq!(CEILING / MIB, 1024);
    }

    #[test]
    fn the_metric_is_named() {
        assert!(metric().contains("WorkingSet") || metric().contains("statm"));
    }
}
