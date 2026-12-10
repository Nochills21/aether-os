//! Multiple displays (mission 39).
//!
//! Displays are read from the platform: `EnumDisplayMonitors` and
//! `GetMonitorInfoW` on Windows, `xrandr` on Linux with an X server. The shell
//! places its own window on the display it calls home, and moves that window
//! back when a display is removed, when it no longer fits, or when the person
//! asks for another screen. A change in the display list is picked up on a
//! worker, so a display that is added, removed or resized is handled without a
//! restart.
//!
//! It does not change the operating system's resolution or rotation: this build
//! has no supported call for that here, and the surface says so. When a display
//! that held the window is gone, the window stays on whichever display the
//! system put it on, and that display becomes home.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    /// Shell-level scale, stored per display id.
    pub scale: f32,
}

impl Display {
    pub fn label(&self) -> String {
        let mut text = format!("{} · {}×{}", self.name, self.width, self.height);
        if self.primary {
            text.push_str(" · primary");
        }
        text
    }

    /// Rectangle in points, the unit egui uses for a window position.
    pub fn rect(&self, ppp: f32) -> (f32, f32, f32, f32) {
        let ppp = if ppp > 0.0 { ppp } else { 1.0 };
        (self.x as f32 / ppp, self.y as f32 / ppp, self.width as f32 / ppp, self.height as f32 / ppp)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub primary: String,
    pub scales: BTreeMap<String, f32>,
}

/// A window position and size, in points, that fits inside a display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// What a fresh scan found that the old list did not have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// `(name, old size, new size)`
    pub resized: Vec<(String, (u32, u32), (u32, u32))>,
    pub moved: Vec<String>,
}

impl Change {
    pub fn any(&self) -> bool {
        !self.added.is_empty() || !self.removed.is_empty() || !self.resized.is_empty() || !self.moved.is_empty()
    }

    /// One or two short sentences a person can read.
    pub fn summary(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        for name in &self.added {
            parts.push(format!("Display {name} is new."));
        }
        for name in &self.removed {
            parts.push(format!("Display {name} is gone."));
        }
        for (name, old, new) in &self.resized {
            parts.push(format!("{name} changed from {}×{} to {}×{}.", old.0, old.1, new.0, new.1));
        }
        for name in &self.moved {
            parts.push(format!("{name} is in a new place."));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

#[derive(Clone, Debug)]
pub struct Displays {
    items: Vec<Display>,
    profiles: Vec<Profile>,
    /// The display the shell window belongs on.
    pub home: Option<String>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub last_change: Change,
    pub last_scan_ms: u64,
    pub detected: bool,
}

impl Default for Displays {
    fn default() -> Self {
        Self::new()
    }
}

impl Displays {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            profiles: Vec::new(),
            home: None,
            error: None,
            notice: None,
            last_change: Change::default(),
            last_scan_ms: 0,
            detected: false,
        }
    }

    pub fn items(&self) -> &[Display] {
        &self.items
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn primary(&self) -> Option<&Display> {
        self.items.iter().find(|display| display.primary).or_else(|| self.items.first())
    }

    pub fn home_display(&self) -> Option<&Display> {
        self.home
            .as_ref()
            .and_then(|id| self.items.iter().find(|display| &display.id == id))
            .or_else(|| self.primary())
    }

    /// Read the platform once. A refusal is stated, never faked.
    pub fn scan(&mut self) -> usize {
        match platform::scan() {
            Ok(found) if !found.is_empty() => {
                self.absorb(found);
            }
            Ok(_) => {
                self.detected = false;
                self.error = Some("The platform reported no displays.".into());
            }
            Err(why) => {
                self.detected = false;
                self.error = Some(why);
            }
        }
        self.last_scan_ms = now_ms();
        self.items.len()
    }

    /// Replace the list with a fresh one and report what changed. The caller
    /// decides what to do with the window; this keeps the list and home valid.
    pub fn absorb(&mut self, mut found: Vec<Display>) -> Change {
        if found.iter().all(|display| !display.primary) {
            if let Some(first) = found.first_mut() {
                first.primary = true;
            }
        }
        self.apply_scales(&mut found);
        let mut change = Change::default();
        for display in &found {
            match self.items.iter().find(|old| old.id == display.id) {
                None => change.added.push(display.name.clone()),
                Some(old) => {
                    if old.width != display.width || old.height != display.height {
                        change.resized.push((display.name.clone(), (old.width, old.height), (display.width, display.height)));
                    }
                    if old.x != display.x || old.y != display.y {
                        change.moved.push(display.name.clone());
                    }
                }
            }
        }
        for old in &self.items {
            if found.iter().all(|display| display.id != old.id) {
                change.removed.push(old.name.clone());
            }
        }
        if self.home.as_ref().is_some_and(|home| found.iter().all(|display| &display.id != home)) {
            self.home = None;
        }
        self.items = found;
        if self.home.is_none() {
            self.home = self.primary().map(|display| display.id.clone());
        }
        self.detected = true;
        self.error = None;
        self.last_change = change.clone();
        self.notice = Some(match change.summary() {
            Some(summary) => summary,
            None if self.items.len() == 1 => "One display found.".into(),
            None => format!("{} displays found.", self.items.len()),
        });
        change
    }

    fn apply_scales(&self, items: &mut [Display]) {
        for display in items {
            display.scale = self
                .profiles
                .iter()
                .find(|profile| profile.primary == display.id || profile.scales.contains_key(&display.id))
                .and_then(|profile| profile.scales.get(&display.id).copied())
                .unwrap_or(1.0);
        }
    }

    pub fn set_scale(&mut self, id: &str, scale: f32) -> bool {
        let scale = scale.clamp(0.75, 2.0);
        match self.items.iter_mut().find(|display| display.id == id) {
            Some(display) => {
                display.scale = scale;
                true
            }
            None => false,
        }
    }

    /// Make `id` the display the shell window belongs on.
    pub fn set_home(&mut self, id: &str) -> bool {
        if self.items.iter().any(|display| display.id == id) {
            self.home = Some(id.to_string());
            true
        } else {
            false
        }
    }

    /// The display a screen point falls on, in physical pixels. Used to notice
    /// that the person moved the window to another screen.
    pub fn adopt(&mut self, x: f32, y: f32) -> bool {
        let Some(display) = self.at(x, y) else { return false };
        if self.home.as_deref() == Some(display.id.as_str()) {
            return false;
        }
        self.home = Some(display.id.clone());
        true
    }

    pub fn save_profile(&mut self, name: &str) -> Result<usize, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("A display profile needs a name.".into());
        }
        if self.items.is_empty() {
            return Err("Scan for displays first.".into());
        }
        let primary = self.primary().map(|display| display.id.clone()).unwrap_or_default();
        let scales: BTreeMap<String, f32> = self.items.iter().map(|display| (display.id.clone(), display.scale)).collect();
        self.profiles.retain(|profile| profile.name != name);
        self.profiles.push(Profile { name: name.into(), primary, scales });
        Ok(self.profiles.len())
    }

    pub fn apply_profile(&mut self, name: &str) -> Result<usize, String> {
        let profile = self.profiles.iter().find(|profile| profile.name == name).cloned().ok_or_else(|| format!("No profile called \"{name}\"."))?;
        let mut applied = 0;
        for display in self.items.iter_mut() {
            if let Some(scale) = profile.scales.get(&display.id) {
                display.scale = *scale;
                applied += 1;
            }
            display.primary = display.id == profile.primary;
        }
        if !self.items.iter().any(|display| display.primary) {
            if let Some(first) = self.items.first_mut() {
                first.primary = true;
            }
        }
        self.notice = Some(format!("{name} applied to {applied} display(s)."));
        Ok(applied)
    }

    /// The display that contains a screen point, in virtual-screen pixels.
    pub fn at(&self, x: f32, y: f32) -> Option<&Display> {
        self.items.iter().find(|display| {
            x >= display.x as f32 && y >= display.y as f32 && x < (display.x + display.width as i32) as f32 && y < (display.y + display.height as i32) as f32
        })
    }

    /// Clamp a window rectangle into the work area of its display.
    pub fn place(&self, rect: (f32, f32, f32, f32)) -> Option<(f32, f32, f32, f32)> {
        let display = self.at(rect.0 + rect.2 / 2.0, rect.1 + 20.0)?;
        let left = display.x as f32;
        let top = display.y as f32;
        let width = rect.2.min(display.width as f32);
        let height = rect.3.min(display.height as f32);
        let x = rect.0.clamp(left, left + display.width as f32 - width);
        let y = rect.1.clamp(top, top + display.height as f32 - height);
        Some((x, y, width, height))
    }

    /// Where a window of `want` size sits on display `id`, in points. It is
    /// centred on the display and never larger than the display.
    pub fn placement_for(&self, id: &str, want: (f32, f32), ppp: f32) -> Option<Placement> {
        let display = self.items.iter().find(|display| display.id == id)?;
        let (dx, dy, dw, dh) = display.rect(ppp);
        let width = want.0.max(320.0).min(dw);
        let height = want.1.max(200.0).min(dh);
        Some(Placement { x: dx + (dw - width) / 2.0, y: dy + (dh - height) / 2.0, width, height })
    }

    /// The same, on the home display.
    pub fn placement(&self, want: (f32, f32), ppp: f32) -> Option<Placement> {
        let id = self.home_display()?.id.clone();
        self.placement_for(&id, want, ppp)
    }

    /// At start-up the saved home display wins over where the system put the
    /// window. Returns a placement only when the window is elsewhere or too big.
    pub fn boot(&mut self, window: (f32, f32, f32, f32), ppp: f32) -> Option<Placement> {
        let ppp = if ppp > 0.0 { ppp } else { 1.0 };
        let (x, y, w, h) = window;
        let home = self.home_display()?.id.clone();
        if let Some(display) = self.at((x + w / 2.0) * ppp, (y + h / 2.0) * ppp) {
            if display.id == home && w <= display.width as f32 / ppp + 0.5 && h <= display.height as f32 / ppp + 0.5 {
                return None;
            }
        }
        self.placement_for(&home, (w, h), ppp)
    }

    /// Decide what to do with the shell window after a scan or a display change.
    /// `window` is the window rectangle in points, when the platform reports one.
    ///
    /// Nothing is returned when the window is on a display it fits; the display
    /// it is on becomes home. A window off every display, or one larger than its
    /// display after a resolution change, is moved to fit.
    pub fn reconcile(&mut self, window: Option<(f32, f32, f32, f32)>, ppp: f32) -> Option<Placement> {
        let (x, y, w, h) = window?;
        let ppp = if ppp > 0.0 { ppp } else { 1.0 };
        let centre = ((x + w / 2.0) * ppp, (y + h / 2.0) * ppp);
        if let Some(display) = self.at(centre.0, centre.1) {
            let id = display.id.clone();
            let (dw, dh) = (display.width as f32 / ppp, display.height as f32 / ppp);
            if self.home.as_deref() != Some(id.as_str()) {
                self.home = Some(id.clone());
            }
            if w <= dw + 0.5 && h <= dh + 0.5 {
                return None;
            }
            return self.placement_for(&id, (w.min(dw), h.min(dh)), ppp);
        }
        let home = self.home_display().map(|display| display.id.clone())?;
        self.placement_for(&home, (w, h), ppp)
    }

    /// Removed displays are reported so windows can be brought home.
    pub fn missing(&self, remembered: &[String]) -> Vec<String> {
        remembered.iter().filter(|id| self.items.iter().all(|display| &display.id != *id)).cloned().collect()
    }

    pub fn limitations() -> &'static str {
        "Aether reads the display layout and places its own window and desktops. This build does not change the operating system's resolution, rotation or mirroring."
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether displays\n");
        for profile in &self.profiles {
            let scales: Vec<String> = profile.scales.iter().map(|(id, scale)| format!("{id}={scale:.2}")).collect();
            out.push_str(&format!("P|{}|{}|{}\n", profile.name.replace('|', "/"), profile.primary, scales.join(",")));
        }
        if let Some(home) = &self.home {
            out.push_str(&format!("H|{home}\n"));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut displays = Displays::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() == 2 && parts[0] == "H" && !parts[1].is_empty() {
                displays.home = Some(parts[1].into());
                continue;
            }
            if parts.len() != 4 || parts[0] != "P" {
                continue;
            }
            let mut scales = BTreeMap::new();
            for pair in parts[3].split(',').filter(|pair| !pair.is_empty()) {
                if let Some((id, value)) = pair.split_once('=') {
                    if let Ok(scale) = value.parse::<f32>() {
                        scales.insert(id.into(), scale.clamp(0.75, 2.0));
                    }
                }
            }
            displays.profiles.push(Profile { name: parts[1].into(), primary: parts[2].into(), scales });
        }
        displays
    }
}

/// Watches the display list on a worker thread. A scan is asked for every few
/// seconds and the shell applies the result in the frame that receives it, so a
/// display that is added, removed or resized never blocks a frame.
pub struct Watch {
    receiver: Option<Receiver<Result<Vec<Display>, String>>>,
    at: Option<Instant>,
    pub period: Duration,
}

impl Default for Watch {
    fn default() -> Self {
        Self::new()
    }
}

impl Watch {
    pub fn new() -> Self {
        Self { receiver: None, at: None, period: Duration::from_secs(2) }
    }

    pub fn due(&self) -> bool {
        self.receiver.is_none() && self.at.map_or(true, |at| at.elapsed() >= self.period)
    }

    pub fn request(&mut self) {
        if self.receiver.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.receiver = Some(rx);
        self.at = Some(Instant::now());
        let spawned = std::thread::Builder::new().name("aether-display-watch".into()).spawn(move || {
            let _ = tx.send(platform::scan());
        });
        if spawned.is_err() {
            self.receiver = None;
        }
    }

    pub fn poll(&mut self) -> Option<Result<Vec<Display>, String>> {
        let receiver = self.receiver.as_ref()?;
        match receiver.try_recv() {
            Ok(result) => {
                self.receiver = None;
                Some(result)
            }
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                None
            }
            Err(TryRecvError::Empty) => None,
        }
    }
}

/// Parse the probe's `name|x|y|w|h|primary` lines.
pub fn parse_screen_lines(text: &str) -> Vec<Display> {
    let mut out = Vec::new();
    for line in text.lines() {
        let parts: Vec<&str> = line.trim().split('|').collect();
        if parts.len() != 6 {
            continue;
        }
        let (Ok(x), Ok(y), Ok(w), Ok(h)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>(), parts[3].parse::<u32>(), parts[4].parse::<u32>()) else { continue };
        if w == 0 || h == 0 {
            continue;
        }
        let name = parts[0].trim();
        out.push(Display {
            id: crate::focus::slug(name),
            name: name.to_string(),
            x,
            y,
            width: w,
            height: h,
            primary: parts[5] == "yes",
            scale: 1.0,
        });
    }
    out
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::{LPARAM, RECT, TRUE};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;

    struct Collect(Vec<Display>);

    /// The display list in physical pixels. This process declares per-monitor
    /// DPI awareness (winit does it at start-up), so these are real pixels, not
    /// the scaled copy a DPI-unaware helper would see.
    pub fn scan() -> Result<Vec<Display>, String> {
        let mut collect = Collect(Vec::new());
        let ok = unsafe {
            EnumDisplayMonitors(
                0,
                std::ptr::null(),
                Some(each),
                &mut collect as *mut Collect as LPARAM,
            )
        };
        if ok == 0 {
            return Err("Windows refused the display query.".into());
        }
        Ok(collect.0)
    }

    unsafe extern "system" fn each(monitor: HMONITOR, _dc: HDC, _clip: *mut RECT, data: LPARAM) -> i32 {
        let collect = &mut *(data as *mut Collect);
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) == 0 {
            return TRUE;
        }
        let length = info.szDevice.iter().position(|unit| *unit == 0).unwrap_or(info.szDevice.len());
        let name = OsString::from_wide(&info.szDevice[..length]).to_string_lossy().to_string();
        let rect = info.monitorInfo.rcMonitor;
        let width = (rect.right - rect.left).max(0) as u32;
        let height = (rect.bottom - rect.top).max(0) as u32;
        if width == 0 || height == 0 {
            return TRUE;
        }
        collect.0.push(Display {
            id: crate::focus::slug(&name),
            name,
            x: rect.left,
            y: rect.top,
            width,
            height,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            scale: 1.0,
        });
        TRUE
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::process::{Command, Stdio};

    pub fn scan() -> Result<Vec<Display>, String> {
        let output = Command::new("xrandr")
            .args(["--query"])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Could not run xrandr: {error}"))?;
        if !output.status.success() {
            return Err("xrandr is not available in this session.".into());
        }
        Ok(parse_xrandr(&String::from_utf8_lossy(&output.stdout)))
    }

    /// Parse `NAME connected primary 1920x1080+0+0 ...` lines.
    pub fn parse_xrandr(text: &str) -> Vec<Display> {
        let mut out = Vec::new();
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 3 || parts[1] != "connected" {
                continue;
            }
            let primary = parts.iter().any(|part| *part == "primary");
            let geometry = parts.iter().find(|part| part.contains('+') && part.contains('x')).copied();
            let Some(geometry) = geometry else { continue };
            let Some((size, pos)) = geometry.split_once('+') else { continue };
            let mut numbers = pos.split('+');
            let x = numbers.next().and_then(|value| value.parse::<i32>().ok()).unwrap_or(0);
            let y = numbers.next().and_then(|value| value.parse::<i32>().ok()).unwrap_or(0);
            let Some((w, h)) = size.split_once('x') else { continue };
            let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) else { continue };
            out.push(Display { id: crate::focus::slug(parts[0]), name: parts[0].into(), x, y, width: w, height: h, primary, scale: 1.0 });
        }
        out
    }
}

pub fn default_path(config: &Path) -> PathBuf {
    config.join("displays.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Vec<Display> {
        parse_screen_lines("Left|0|0|1920|1080|yes\nRight|1920|0|1280|1024|no\n")
    }

    #[test]
    fn probe_lines_are_parsed_and_slugs_are_stable() {
        let text = "\\\\.\\DISPLAY1|0|0|1920|1080|yes\n\\\\.\\DISPLAY2|1920|0|1280|1024|no\nbroken\n";
        let displays = parse_screen_lines(text);
        assert_eq!(displays.len(), 2);
        assert!(displays[0].primary);
        assert_eq!(displays[1].x, 1920);
        assert_eq!(displays[0].id, "display1");
        assert!(displays[0].label().contains("primary"));
    }

    #[test]
    fn windows_are_placed_and_clamped_on_their_display() {
        let mut displays = Displays::new();
        displays.items = parse_screen_lines("Left|0|0|1920|1080|yes\nRight|1920|0|1280|1024|no\n");
        let placed = displays.place((1900.0, 0.0, 800.0, 600.0)).unwrap();
        assert_eq!(placed.0, 1920.0);
        let too_wide = displays.place((1920.0, 100.0, 1200.0, 5000.0)).unwrap();
        assert!(too_wide.2 <= 1280.0);
        assert!(too_wide.3 <= 1024.0);
        assert!(displays.at(2500.0, 100.0).is_some());
        assert!(displays.at(9000.0, 100.0).is_none());
    }

    #[test]
    fn scales_and_profiles_round_trip() {
        let mut displays = Displays::new();
        displays.items = parse_screen_lines("Left|0|0|1920|1080|yes\n");
        assert!(displays.set_scale("left", 1.25));
        assert!(!displays.set_scale("missing", 1.0));
        assert!(displays.set_scale("left", 9.0));
        assert_eq!(displays.items[0].scale, 2.0);
        displays.save_profile("Desk").unwrap();
        assert!(displays.save_profile("").is_err());
        let text = displays.render();
        let back = Displays::parse(&text);
        assert_eq!(back.profiles().len(), 1);
        assert!(back.profiles()[0].scales.contains_key("left"));
        let mut displays = back;
        displays.items = parse_screen_lines("Left|0|0|1920|1080|yes\n");
        assert_eq!(displays.apply_profile("Desk").unwrap(), 1);
        assert!(displays.apply_profile("missing").is_err());
    }

    #[test]
    fn a_missing_display_is_reported() {
        let mut displays = Displays::new();
        displays.items = parse_screen_lines("Left|0|0|1920|1080|yes\n");
        assert_eq!(displays.missing(&["left".into(), "right".into()]), vec!["right".to_string()]);
        assert!(Displays::limitations().contains("does not change"));
    }

    #[test]
    fn a_second_display_is_found_and_home_is_kept() {
        let mut displays = Displays::new();
        let change = displays.absorb(two());
        assert_eq!(displays.items().len(), 2);
        assert_eq!(change.added.len(), 2);
        assert!(displays.notice.as_deref().is_some_and(|text| text.contains("is new")));
        assert_eq!(displays.home.as_deref(), Some("left"));
        assert!(displays.set_home("right"));
        assert!(!displays.set_home("missing"));
        let text = displays.render();
        assert!(text.contains("H|right"));
        assert_eq!(Displays::parse(&text).home.as_deref(), Some("right"));
    }

    #[test]
    fn a_placement_centres_a_window_on_the_chosen_display() {
        let mut displays = Displays::new();
        displays.absorb(two());
        let here = displays.placement((1280.0, 700.0), 1.0).unwrap();
        assert_eq!(here, Placement { x: 320.0, y: 190.0, width: 1280.0, height: 700.0 });
        displays.set_home("right");
        let right = displays.placement((1280.0, 700.0), 1.0).unwrap();
        assert_eq!(right.x, 1920.0);
        assert_eq!(right.y, 162.0);
        let big = displays.placement((4000.0, 3000.0), 1.0).unwrap();
        assert_eq!((big.width, big.height), (1280.0, 1024.0));
        // At 2x the same display starts at 960 points and is 640 points wide.
        let scaled = displays.placement((1280.0, 700.0), 2.0).unwrap();
        assert_eq!(scaled.x, 960.0);
        assert_eq!(scaled.width, 640.0);
    }

    #[test]
    fn a_removed_display_moves_the_window_home() {
        let mut displays = Displays::new();
        displays.absorb(two());
        displays.set_home("right");
        let change = displays.absorb(parse_screen_lines("Left|0|0|1920|1080|yes\n"));
        assert_eq!(change.removed, vec!["Right".to_string()]);
        assert_eq!(displays.home.as_deref(), Some("left"));
        assert!(displays.notice.as_deref().is_some_and(|text| text.contains("is gone")));
        // A window that sat on the gone display is now off every display.
        let placed = displays.reconcile(Some((2000.0, 100.0, 1280.0, 700.0)), 1.0).unwrap();
        assert_eq!((placed.x, placed.y), (320.0, 190.0));
    }

    #[test]
    fn a_resized_display_shrinks_the_window() {
        let mut displays = Displays::new();
        displays.absorb(two());
        let small = displays.absorb(parse_screen_lines("Left|0|0|1024|600|yes\nRight|1024|0|1280|1024|no\n"));
        assert_eq!(small.resized.len(), 1);
        assert!(small.summary().is_some_and(|text| text.contains("1024×600")));
        let placed = displays.reconcile(Some((0.0, 0.0, 1920.0, 1080.0)), 1.0).unwrap();
        assert_eq!((placed.width, placed.height), (1024.0, 600.0));
        assert_eq!((placed.x, placed.y), (0.0, 0.0));
        // A window that still fits is left where it is.
        assert!(displays.reconcile(Some((100.0, 100.0, 800.0, 500.0)), 1.0).is_none());
    }

    #[test]
    fn boot_puts_the_saved_display_first() {
        let mut displays = Displays::new();
        displays.absorb(two());
        displays.set_home("right");
        // A window that the system put on the primary moves to the saved home.
        let placed = displays.boot((100.0, 100.0, 1280.0, 700.0), 1.0).unwrap();
        assert_eq!((placed.x, placed.y), (1920.0, 162.0));
        // A window already on its home display is left alone.
        assert!(displays.boot((2000.0, 100.0, 1280.0, 700.0), 1.0).is_none());
        // A window too big for the home display is shrunk to fit.
        let shrunk = displays.boot((2000.0, 0.0, 5000.0, 4000.0), 1.0).unwrap();
        assert_eq!((shrunk.width, shrunk.height), (1280.0, 1024.0));
    }

    #[test]
    fn the_window_on_a_secondary_display_becomes_home() {
        let mut displays = Displays::new();
        displays.absorb(two());
        assert!(displays.adopt(2500.0, 200.0));
        assert_eq!(displays.home.as_deref(), Some("right"));
        assert!(!displays.adopt(2500.0, 200.0));
        assert!(!displays.adopt(9000.0, 200.0));
        assert_eq!(displays.home.as_deref(), Some("right"));
        // One display only still works: the window is left alone and kept home.
        let mut displays = Displays::new();
        displays.absorb(parse_screen_lines("Only|0|0|1920|1080|yes\n"));
        assert_eq!(displays.home.as_deref(), Some("only"));
        assert!(displays.reconcile(Some((100.0, 100.0, 1280.0, 700.0)), 1.0).is_none());
    }

    #[cfg(not(windows))]
    #[test]
    fn xrandr_lines_are_read() {
        let text = "Screen 0: minimum 8 x 8, current 3200 x 1080, maximum 32767 x 32767\nDP-1 connected primary 1920x1080+0+0 (normal) 527mm x 296mm\nHDMI-1 connected 1280x1024+1920+0 left (normal)\nHDMI-2 disconnected\n";
        let displays = platform::parse_xrandr(text);
        assert_eq!(displays.len(), 2);
        assert!(displays[0].primary);
        assert_eq!(displays[1].x, 1920);
    }
}
