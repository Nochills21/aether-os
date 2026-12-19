//! Audio center (mission 55).
//!
//! Devices come from the platform: `Win32_SoundDevice` on Windows, `pactl` on
//! Linux with PipeWire or PulseAudio. The master volume and the mute state are
//! the real system ones: they are read from the default output endpoint and
//! written back to it, on Windows through Core Audio (`IAudioEndpointVolume`)
//! and on Linux through `pactl`. Nothing is stored that the system does not
//! confirm.
//!
//! Per-application volume needs a session API that this build does not call.
//! The surface says so; it does not draw sliders that move nothing.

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

/// Test seam for the input harness: while set, `read` and `apply` act on
/// this stored level instead of the machine's mixer, so running the tests
/// neither changes the developer's volume nor depends on a sound server.
/// Nothing outside `interaction.rs` sets it.
static SIMULATED: std::sync::Mutex<Option<SystemLevel>> = std::sync::Mutex::new(None);

pub fn simulate(level: Option<SystemLevel>) {
    *SIMULATED.lock().unwrap_or_else(|e| e.into_inner()) = level;
}

fn simulated() -> Option<SystemLevel> {
    *SIMULATED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The real system level and the mute state, as the system reports them.
pub fn read() -> Result<SystemLevel, String> {
    match simulated() {
        Some(level) => Ok(level),
        None => platform::read(),
    }
}

/// Set the master level on the default output and return what it read back.
pub fn set_level(level: f32) -> Result<SystemLevel, String> {
    apply(level, read()?.muted)
}

/// Set the mute state on the default output and return what it read back.
pub fn set_muted(muted: bool) -> Result<SystemLevel, String> {
    apply(read()?.level, muted)
}

/// Set both at once, then read back.
pub fn apply(level: f32, muted: bool) -> Result<SystemLevel, String> {
    if simulated().is_some() {
        let level = SystemLevel { level: level.clamp(0.0, 1.0), muted };
        simulate(Some(level));
        return Ok(level);
    }
    platform::apply(level, muted)
}

/// `--audio-demo`: read the real level, set it, mute, then put the exact
/// previous values back.
pub fn demo() -> Result<(), String> {
    let before = read()?;
    let show = |system: SystemLevel| format!("{}%{}", (system.level * 100.0).round() as u32, if system.muted { ", muted" } else { "" });
    println!("audio: system before: {}", show(before));
    let set = set_level(0.37)?;
    println!("audio: set 37% -> read back {}", show(set));
    let muted = set_muted(true)?;
    println!("audio: mute -> read back {}", show(muted));
    let restored = apply(before.level, before.muted)?;
    println!("audio: restored -> read back {}", show(restored));
    if (restored.level - before.level).abs() > 0.02 || restored.muted != before.muted {
        return Err(format!("the system volume did not come back to {} (it is {})", show(before), show(restored)));
    }
    Ok(())
}

/// The real system level and mute state, as the output endpoint reports them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemLevel {
    pub level: f32,
    pub muted: bool,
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
        // The level and the mute are the system's, not a stored guess.
        match platform::read() {
            Ok(system) => {
                self.master = system.level;
                self.muted = system.muted;
            }
            // Devices without a readable output level: say so instead of
            // showing the last stored level as if it were the system's.
            Err(why) => {
                if self.error.is_none() {
                    self.error = Some(format!("The output level could not be read: {why}"));
                }
            }
        }
        self.devices.len()
    }

    /// Write the level and the mute to the default output, then keep what the
    /// system read back, so the surface never shows a value the system refused.
    pub fn apply(&mut self) -> Result<SystemLevel, String> {
        let system = platform::apply(self.master, self.muted)?;
        self.master = system.level;
        self.muted = system.muted;
        self.notice = Some(format!(
            "System output set to {}%{}",
            (system.level * 100.0).round() as u32,
            if system.muted { ", muted" } else { "" }
        ));
        Ok(system)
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
            "Master volume and mute are applied to the default system output.",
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
    use std::ffi::c_void;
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

    /// Core Audio ids: the default endpoint enumerator and its volume part.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_ENUMERATOR: Guid =
        Guid { data1: 0xBCDE0395, data2: 0xE52F, data3: 0x467C, data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E] };
    const IID_ENUMERATOR: Guid =
        Guid { data1: 0xA95664D2, data2: 0x9614, data3: 0x4F35, data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6] };
    const IID_VOLUME: Guid =
        Guid { data1: 0x5CDF2C82, data2: 0x841E, data3: 0x4546, data4: [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A] };

    /// Call one method of a COM object; the vtable pointer is its first field.
    unsafe fn method<F: Copy>(object: *mut c_void, index: usize) -> F {
        let vtable = *(object as *const *const usize);
        std::mem::transmute_copy(&*vtable.add(index))
    }

    unsafe fn release(object: *mut c_void) {
        if !object.is_null() {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 = method(object, 2);
            release(object);
        }
    }

    /// Run `f` with the volume part of the default render endpoint.
    unsafe fn with_endpoint<T>(f: impl FnOnce(*mut c_void) -> T) -> Result<T, String> {
        use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
        let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        if hr < 0 {
            return Err(format!("COM did not start (0x{hr:08X})."));
        }
        let mut enumerator: *mut c_void = std::ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_ENUMERATOR as *const Guid as *const windows_sys::core::GUID,
            std::ptr::null_mut(),
            CLSCTX_ALL,
            &IID_ENUMERATOR as *const Guid as *const windows_sys::core::GUID,
            &mut enumerator,
        );
        if hr < 0 || enumerator.is_null() {
            CoUninitialize();
            return Err(format!("The audio device list could not be opened (0x{hr:08X})."));
        }
        let get_default: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> i32 = method(enumerator, 4);
        let mut device: *mut c_void = std::ptr::null_mut();
        // eRender = 0, eMultimedia = 1.
        let hr = get_default(enumerator, 0, 1, &mut device);
        release(enumerator);
        if hr < 0 || device.is_null() {
            CoUninitialize();
            return Err("Windows reported no default audio output.".into());
        }
        let activate: unsafe extern "system" fn(*mut c_void, *const Guid, u32, *const c_void, *mut *mut c_void) -> i32 = method(device, 3);
        let mut volume: *mut c_void = std::ptr::null_mut();
        let hr = activate(device, &IID_VOLUME, CLSCTX_ALL, std::ptr::null(), &mut volume);
        release(device);
        if hr < 0 || volume.is_null() {
            CoUninitialize();
            return Err(format!("The output volume could not be opened (0x{hr:08X})."));
        }
        let out = f(volume);
        release(volume);
        CoUninitialize();
        Ok(out)
    }

    pub fn read() -> Result<SystemLevel, String> {
        unsafe {
            let reading = with_endpoint(|volume| {
                let get_level: unsafe extern "system" fn(*mut c_void, *mut f32) -> i32 = method(volume, 9);
                let get_mute: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32 = method(volume, 15);
                let mut level = 0.0f32;
                let mut muted = 0i32;
                let a = get_level(volume, &mut level);
                let b = get_mute(volume, &mut muted);
                if a < 0 || b < 0 {
                    None
                } else {
                    Some(SystemLevel { level: level.clamp(0.0, 1.0), muted: muted != 0 })
                }
            })?;
            reading.ok_or_else(|| "Windows did not report the master volume.".to_string())
        }
    }

    pub fn apply(level: f32, muted: bool) -> Result<SystemLevel, String> {
        unsafe {
            let (a, b) = with_endpoint(|volume| {
                let set_level: unsafe extern "system" fn(*mut c_void, f32, *const c_void) -> i32 = method(volume, 7);
                let set_mute: unsafe extern "system" fn(*mut c_void, i32, *const c_void) -> i32 = method(volume, 14);
                (set_level(volume, level.clamp(0.0, 1.0), std::ptr::null()), set_mute(volume, i32::from(muted), std::ptr::null()))
            })?;
            if a < 0 || b < 0 {
                return Err(format!("Windows refused the volume change (0x{a:08X}, 0x{b:08X})."));
            }
        }
        // Read back, so a refusal cannot look like a success.
        read()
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

    fn pactl(args: &[&str]) -> Result<String, String> {
        let output = Command::new("pactl").args(args).stdin(Stdio::null()).output().map_err(|error| format!("pactl is not available: {error}"))?;
        if !output.status.success() {
            return Err(format!("pactl {args:?} failed."));
        }
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn read() -> Result<SystemLevel, String> {
        let volume = pactl(&["get-sink-volume", "@DEFAULT_SINK@"])?;
        let level = volume
            .split_whitespace()
            .find_map(|word| word.strip_suffix('%'))
            .and_then(|number| number.parse::<f32>().ok())
            .map(|percent| (percent / 100.0).clamp(0.0, 1.0))
            .ok_or_else(|| "pactl did not report a volume.".to_string())?;
        let mute = pactl(&["get-sink-mute", "@DEFAULT_SINK@"])?;
        Ok(SystemLevel { level, muted: mute.to_ascii_lowercase().contains("yes") })
    }

    pub fn apply(level: f32, muted: bool) -> Result<SystemLevel, String> {
        let percent = format!("{}%", (level.clamp(0.0, 1.0) * 100.0).round() as u32);
        pactl(&["set-sink-volume", "@DEFAULT_SINK@", &percent])?;
        pactl(&["set-sink-mute", "@DEFAULT_SINK@", if muted { "1" } else { "0" }])?;
        read()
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
