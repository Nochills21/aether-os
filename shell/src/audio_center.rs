//! Audio center (mission 55).
//!
//! Devices come from the platform: `Win32_SoundDevice` on Windows, `pactl` on
//! Linux with PipeWire or PulseAudio. The shell already owns the master volume
//! and the mute state; this engine lists devices and keeps a chosen default.
//!
//! Per-application volume needs an audio session API that this build does not
//! call. The surface says so; it does not draw sliders that move nothing.

use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Output,
    Input,
    Unknown,
}

impl Direction {
    pub fn label(self) -> &'static str {
        match self {
            Direction::Output => "Output",
            Direction::Input => "Input",
            Direction::Unknown => "Device",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub direction: Direction,
    pub state: String,
}

#[derive(Clone, Debug)]
pub struct AudioCenter {
    devices: Vec<Device>,
    pub selected_output: Option<String>,
    pub selected_input: Option<String>,
    pub master: f32,
    pub muted: bool,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub last_scan_ms: u64,
}

impl Default for AudioCenter {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioCenter {
    pub fn new() -> Self {
        Self { devices: Vec::new(), selected_output: None, selected_input: None, master: 0.6, muted: false, error: None, notice: None, last_scan_ms: 0 }
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn outputs(&self) -> Vec<&Device> {
        self.devices.iter().filter(|device| device.direction != Direction::Input).collect()
    }

    pub fn inputs(&self) -> Vec<&Device> {
        self.devices.iter().filter(|device| device.direction == Direction::Input).collect()
    }

    pub fn scan(&mut self) -> usize {
        match platform::scan() {
            Ok(devices) if !devices.is_empty() => {
                self.error = None;
                self.notice = Some(format!("{} audio device(s) found.", devices.len()));
                self.devices = devices;
                if self.selected_output.as_ref().map(|id| self.devices.iter().all(|device| &device.id != id)).unwrap_or(true) {
                    self.selected_output = self.outputs().first().map(|device| device.id.clone());
                }
                if self.selected_input.as_ref().map(|id| self.devices.iter().all(|device| &device.id != id)).unwrap_or(true) {
                    self.selected_input = self.inputs().first().map(|device| device.id.clone());
                }
            }
            Ok(_) => {
                self.error = Some("The platform reported no audio devices.".into());
                self.notice = None;
            }
            Err(why) => {
                self.error = Some(why);
                self.notice = None;
            }
        }
        self.last_scan_ms = now_ms();
        self.devices.len()
    }

    pub fn select_output(&mut self, id: &str) -> bool {
        if self.outputs().iter().any(|device| device.id == id) {
            self.selected_output = Some(id.into());
            self.notice = Some("Output device selected. The operating system applies the switch.".into());
            true
        } else {
            false
        }
    }

    pub fn select_input(&mut self, id: &str) -> bool {
        if self.inputs().iter().any(|device| device.id == id) {
            self.selected_input = Some(id.into());
            self.notice = Some("Input device selected.".into());
            true
        } else {
            false
        }
    }

    pub fn set_master(&mut self, value: f32) {
        self.master = value.clamp(0.0, 1.0);
        if self.master > 0.0 {
            self.muted = false;
        }
    }

    pub fn nudge(&mut self, delta: f32) {
        self.set_master(self.master + delta);
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    pub fn level_percent(&self) -> u32 {
        (self.master * 100.0).round() as u32
    }

    pub fn status(&self) -> String {
        let output = self
            .selected_output
            .as_ref()
            .and_then(|id| self.devices.iter().find(|device| &device.id == id))
            .map(|device| device.name.clone())
            .unwrap_or_else(|| match self.error {
                Some(_) => "no device".into(),
                None => "not scanned".into(),
            });
        format!("{} · {}%{}", output, self.level_percent(), if self.muted { " · muted" } else { "" })
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether audio\n");
        out.push_str(&format!("level|{:.2}\nmuted|{}\n", self.master, self.muted));
        if let Some(output) = &self.selected_output {
            out.push_str(&format!("output|{output}\n"));
        }
        if let Some(input) = &self.selected_input {
            out.push_str(&format!("input|{input}\n"));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut audio = AudioCenter::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('|') else { continue };
            match key {
                "level" => audio.master = value.parse::<f32>().unwrap_or(0.6).clamp(0.0, 1.0),
                "muted" => audio.muted = value == "true",
                "output" => audio.selected_output = Some(value.into()),
                "input" => audio.selected_input = Some(value.into()),
                _ => {}
            }
        }
        audio
    }

    pub fn limitations() -> [&'static str; 2] {
        [
            "Master volume and mute are applied by Aether to its own sound.",
            "Per-application volume needs a session API this build does not call.",
        ]
    }
}

/// Parse `name|output|state` probe lines.
pub fn parse_devices(text: &str) -> Vec<Device> {
    let mut seen: BTreeMap<String, Device> = BTreeMap::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.trim().split('|').collect();
        if parts.len() < 2 {
            continue;
        }
        let name = parts[0].trim();
        if name.is_empty() {
            continue;
        }
        let direction = match parts[1].trim().to_ascii_lowercase().as_str() {
            "output" | "sink" => Direction::Output,
            "input" | "source" => Direction::Input,
            _ => Direction::Unknown,
        };
        let state = parts.get(2).map(|value| value.trim().to_string()).filter(|value| !value.is_empty()).unwrap_or_else(|| "Ready".into());
        let id = crate::focus::slug(name);
        seen.entry(id.clone()).or_insert(Device { id, name: name.into(), direction, state });
    }
    seen.into_values().collect()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::process::{Command, Stdio};

    pub fn scan() -> Result<Vec<Device>, String> {
        let script = "Get-CimInstance Win32_SoundDevice | ForEach-Object { \"$($_.Name)||$($_.Status)\" }";
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Could not ask Windows for audio devices: {error}"))?;
        if !output.status.success() {
            return Err("Windows refused the audio device query.".into());
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut devices = parse_devices(&text);
        // CIM does not say which way a device points; a name with "speaker",
        // "headphone" or "output" is treated as an output, everything else as
        // unknown rather than guessed.
        for device in devices.iter_mut() {
            let lower = device.name.to_ascii_lowercase();
            if ["speaker", "headphone", "headset", "output", "hdmi"].iter().any(|word| lower.contains(word)) {
                device.direction = Direction::Output;
            } else if ["microphone", "mic ", "input", "line in"].iter().any(|word| lower.contains(word)) {
                device.direction = Direction::Input;
            }
        }
        Ok(std::mem::take(&mut devices))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::process::{Command, Stdio};

    pub fn scan() -> Result<Vec<Device>, String> {
        let mut devices = Vec::new();
        for (direction, args) in [(Direction::Output, ["list", "short", "sinks"]), (Direction::Input, ["list", "short", "sources"])] {
            let output = Command::new("pactl").args(args).stdin(Stdio::null()).output();
            let Ok(output) = output else { continue };
            if !output.status.success() {
                continue;
            }
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() < 2 {
                    continue;
                }
                let name = parts[1].trim();
                if name.is_empty() {
                    continue;
                }
                devices.push(Device { id: crate::focus::slug(name), name: name.into(), direction, state: "Ready".into() });
            }
        }
        if devices.is_empty() {
            return Err("pactl is not available in this session.".into());
        }
        Ok(devices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_lines_become_devices_without_duplicates() {
        let devices = parse_devices("Speakers|output|OK\nSpeakers|output|OK\nMicrophone|input|OK\nLine 1||\n");
        assert_eq!(devices.len(), 3);
        assert!(devices.iter().any(|device| device.direction == Direction::Output));
        assert!(devices.iter().any(|device| device.direction == Direction::Input));
        assert!(devices.iter().any(|device| device.direction == Direction::Unknown));
    }

    #[test]
    fn volume_is_clamped_and_mute_follows() {
        let mut audio = AudioCenter::new();
        audio.set_master(2.0);
        assert_eq!(audio.master, 1.0);
        audio.set_master(-1.0);
        assert_eq!(audio.master, 0.0);
        audio.set_master(0.4);
        assert_eq!(audio.level_percent(), 40);
        assert!(audio.toggle_mute());
        audio.set_master(0.5);
        assert!(!audio.muted);
        audio.nudge(0.1);
        assert!((audio.master - 0.6).abs() < 0.001);
    }

    #[test]
    fn selection_only_accepts_known_devices() {
        let mut audio = AudioCenter::new();
        audio.devices = parse_devices("Speakers|output|OK\nMicrophone|input|OK\n");
        assert!(audio.select_output("speakers"));
        assert!(audio.select_input("microphone"));
        assert!(!audio.select_output("microphone"));
        assert!(!audio.select_input("nope"));
        assert_eq!(audio.outputs().len(), 1);
        assert_eq!(audio.inputs().len(), 1);
        assert!(audio.status().contains("Speakers"));
    }

    #[test]
    fn state_round_trips_and_limits_are_stated() {
        let mut audio = AudioCenter::new();
        audio.devices = parse_devices("Speakers|output|OK\n");
        audio.select_output("speakers");
        audio.set_master(0.33);
        let back = AudioCenter::parse(&audio.render());
        assert_eq!(back.selected_output.as_deref(), Some("speakers"));
        assert!((back.master - 0.33).abs() < 0.001);
        assert!(AudioCenter::limitations()[1].contains("Per-application"));
    }
}
