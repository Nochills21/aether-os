//! Multiple displays (mission 39).
//!
//! Displays are read from the platform: `System.Windows.Forms.Screen` on
//! Windows, `xrandr` on Linux with an X server. Aether can place its own windows
//! and desktops per display and save an arrangement profile. It does not change
//! the operating system's resolution or rotation, because the platform offers no
//! supported call for that here; the surface says so instead of showing knobs
//! that do nothing.
//!
//! When the last scan returns fewer displays than before, the saved profile for
//! the missing one is kept and windows that lived there move to the primary.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub primary: String,
    pub scales: BTreeMap<String, f32>,
}

#[derive(Clone, Debug)]
pub struct Displays {
    items: Vec<Display>,
    profiles: Vec<Profile>,
    pub error: Option<String>,
    pub notice: Option<String>,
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
        Self { items: Vec::new(), profiles: Vec::new(), error: None, notice: None, last_scan_ms: 0, detected: false }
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

    pub fn scan(&mut self) -> usize {
        match platform::scan() {
            Ok(mut found) if !found.is_empty() => {
                if found.iter().all(|display| !display.primary) {
                    if let Some(first) = found.first_mut() {
                        first.primary = true;
                    }
                }
                self.apply_scales(&mut found);
                self.detected = true;
                self.error = None;
                self.notice = Some(if found.len() == 1 {
                    "One display found.".into()
                } else {
                    format!("{} displays found.", found.len())
                });
                self.items = found;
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

    /// The display that contains a screen point, in virtual-screen coordinates.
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

    /// Removed displays are reported so windows can be brought home.
    pub fn missing(&self, remembered: &[String]) -> Vec<String> {
        remembered.iter().filter(|id| self.items.iter().all(|display| &display.id != *id)).cloned().collect()
    }

    pub fn limitations() -> &'static str {
        "Aether reads the display layout and places its own windows and desktops. This build does not change the operating system's resolution, rotation or mirroring."
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether displays\n");
        for profile in &self.profiles {
            let scales: Vec<String> = profile.scales.iter().map(|(id, scale)| format!("{id}={scale:.2}")).collect();
            out.push_str(&format!("P|{}|{}|{}\n", profile.name.replace('|', "/"), profile.primary, scales.join(",")));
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
    use std::process::{Command, Stdio};

    pub fn scan() -> Result<Vec<Display>, String> {
        let script = "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Screen]::AllScreens | ForEach-Object { \"$($_.DeviceName)|$($_.Bounds.X)|$($_.Bounds.Y)|$($_.Bounds.Width)|$($_.Bounds.Height)|$(if ($_.Primary) {'yes'} else {'no'})\" }";
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Could not ask Windows for displays: {error}"))?;
        if !output.status.success() {
            return Err("Windows refused the display query.".into());
        }
        Ok(parse_screen_lines(&String::from_utf8_lossy(&output.stdout)))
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
        let text = String::from_utf8_lossy(&output.stdout);
        let mut out = Vec::new();
        for line in text.lines() {
            // `NAME connected primary 1920x1080+0+0 ...`
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 3 || parts[1] != "connected" {
                continue;
            }
            let primary = parts.iter().any(|part| *part == "primary");
            let geometry = parts.iter().find(|part| part.contains('+') && part.contains('x')).copied();
            if let Some(geometry) = geometry {
                if let Some((size, pos)) = geometry.split_once('+') {
                    let mut numbers = pos.split('+');
                    let x = numbers.next().and_then(|value| value.parse::<i32>().ok()).unwrap_or(0);
                    let y = numbers.next().and_then(|value| value.parse::<i32>().ok()).unwrap_or(0);
                    if let Some((w, h)) = size.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                            out.push(Display { id: crate::focus::slug(parts[0]), name: parts[0].into(), x, y, width: w, height: h, primary, scale: 1.0 });
                        }
                    }
                }
            }
        }
        Ok(out)
    }
}

pub fn default_path(config: &Path) -> PathBuf {
    config.join("displays.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
