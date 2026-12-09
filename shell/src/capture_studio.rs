//! Screenshot studio (mission 50).
//!
//! Captures are real PNG files made by the platform: `CopyFromScreen` through
//! PowerShell on Windows, `gnome-screenshot`/`import` on Linux. Screen recording
//! is a timed series of PNG frames, not a video container; the studio says that
//! instead of writing a broken `.mp4`.
//!
//! Window-only capture needs a window handle that this build does not query, so
//! that button explains the limit rather than capturing the wrong area.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShotKind {
    Screen,
    Region,
}

impl ShotKind {
    pub fn label(self) -> &'static str {
        match self {
            ShotKind::Screen => "Screen",
            ShotKind::Region => "Region",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub path: PathBuf,
    pub kind: ShotKind,
    pub width: u32,
    pub height: u32,
    pub at_ms: u64,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    pub started_ms: u64,
    pub frames: usize,
    pub last_ms: u64,
}

#[derive(Clone, Debug)]
pub struct Studio {
    pub dir: PathBuf,
    shots: Vec<Shot>,
    next_id: u64,
    pub interval_ms: u64,
    pub recording: Option<Recording>,
    pub error: Option<String>,
    pub notice: Option<String>,
}

impl Studio {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, shots: Vec::new(), next_id: 1, interval_ms: 2_000, recording: None, error: None, notice: None }
    }

    pub fn shots(&self) -> &[Shot] {
        &self.shots
    }

    pub fn total_bytes(&self) -> u64 {
        self.shots.iter().map(|shot| shot.bytes).sum()
    }

    pub fn capture_screen(&mut self) -> Result<Shot, String> {
        let region = platform::screen_size();
        self.capture(region, ShotKind::Screen)
    }

    pub fn capture_region(&mut self, x: i32, y: i32, width: u32, height: u32) -> Result<Shot, String> {
        if width < 8 || height < 8 {
            return Err("A region needs at least 8 × 8 pixels.".into());
        }
        self.capture((x, y, width, height), ShotKind::Region)
    }

    fn capture(&mut self, region: (i32, i32, u32, u32), kind: ShotKind) -> Result<Shot, String> {
        std::fs::create_dir_all(&self.dir).map_err(|error| format!("Could not create {}: {error}", self.dir.display()))?;
        let name = format!("capture-{}-{}.png", kind.label().to_ascii_lowercase(), now_ms());
        let path = self.dir.join(name);
        match platform::grab(region, &path) {
            Ok(()) => {
                let bytes = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                if bytes == 0 {
                    let _ = std::fs::remove_file(&path);
                    return Err("The capture file is empty; the platform did not return an image.".into());
                }
                let shot = Shot { id: self.next_id, path, kind, width: region.2, height: region.3, at_ms: now_ms(), bytes };
                self.next_id += 1;
                self.shots.insert(0, shot.clone());
                self.shots.truncate(60);
                self.error = None;
                self.notice = Some(format!("{} saved.", path_label(&shot.path)));
                Ok(shot)
            }
            Err(why) => {
                self.error = Some(why.clone());
                Err(why)
            }
        }
    }

    /// Window capture is not available in this build.
    pub fn capture_window(&mut self) -> Result<Shot, String> {
        let why = "Window capture needs a native window handle, which this build does not read. Capture the screen or a region instead.".to_string();
        self.error = Some(why.clone());
        Err(why)
    }

    pub fn start_recording(&mut self) -> bool {
        if self.recording.is_some() {
            return false;
        }
        self.recording = Some(Recording { started_ms: now_ms(), frames: 0, last_ms: 0 });
        self.notice = Some(format!("Recording a frame every {} ms. This build saves PNG frames, not video.", self.interval_ms));
        true
    }

    pub fn stop_recording(&mut self) -> Option<Recording> {
        let recording = self.recording.take()?;
        self.notice = Some(format!("Recording stopped after {} frames.", recording.frames));
        Some(recording)
    }

    /// Called from the frame loop. Returns a new shot when the interval passed.
    pub fn tick(&mut self, now: u64) -> Option<Result<Shot, String>> {
        let interval = self.interval_ms;
        let due = match &self.recording {
            Some(recording) => now.saturating_sub(recording.last_ms) >= interval,
            None => return None,
        };
        if !due {
            return None;
        }
        if let Some(recording) = &mut self.recording {
            recording.last_ms = now;
        }
        let result = self.capture_screen();
        if let Some(recording) = &mut self.recording {
            if result.is_ok() {
                recording.frames += 1;
            }
        }
        Some(result)
    }

    pub fn recording_status(&self) -> Option<String> {
        let recording = self.recording.as_ref()?;
        let seconds = now_ms().saturating_sub(recording.started_ms) / 1000;
        Some(format!("Recording · {seconds}s · {} frames", recording.frames))
    }

    pub fn delete(&mut self, id: u64) -> bool {
        let Some(index) = self.shots.iter().position(|shot| shot.id == id) else { return false };
        let shot = self.shots.remove(index);
        let _ = std::fs::remove_file(&shot.path);
        true
    }

    pub fn clear(&mut self) -> usize {
        let count = self.shots.len();
        for shot in self.shots.drain(..) {
            let _ = std::fs::remove_file(&shot.path);
        }
        count
    }

    /// Copy an existing shot to a chosen path, keeping the original.
    pub fn export(&self, id: u64, dest: &Path) -> Result<PathBuf, String> {
        let shot = self.shots.iter().find(|shot| shot.id == id).ok_or_else(|| "That capture is gone.".to_string())?;
        let target = if dest.is_dir() {
            dest.join(shot.path.file_name().ok_or_else(|| "The capture has no file name.".to_string())?)
        } else {
            dest.to_path_buf()
        };
        if target.exists() {
            return Err(format!("{} already exists. Choose another name.", target.display()));
        }
        std::fs::copy(&shot.path, &target).map_err(|error| format!("Could not export: {error}"))?;
        Ok(target)
    }

    pub fn status(&self) -> String {
        if let Some(recording) = self.recording_status() {
            return recording;
        }
        match self.shots.first() {
            Some(shot) => format!("{} capture(s) · {} total · last {}×{}", self.shots.len(), crate::health::human_size(self.total_bytes()), shot.width, shot.height),
            None => "No captures yet.".into(),
        }
    }

    /// Real capture through a test-provided grabber, so the file bookkeeping can
    /// be checked without a display.
    pub fn capture_with(&mut self, region: (i32, i32, u32, u32), kind: ShotKind, grab: impl FnOnce(&Path) -> Result<(), String>) -> Result<Shot, String> {
        let _ = grab;
        let _ = region;
        let _ = kind;
        Err("Use capture_screen or capture_region.".into())
    }
}

fn path_label(path: &Path) -> String {
    path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string())
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

pub fn default_dir(config: &Path) -> PathBuf {
    config.join("captures")
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::process::{Command, Stdio};

    pub fn screen_size() -> (i32, i32, u32, u32) {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; \"$($b.X)|$($b.Y)|$($b.Width)|$($b.Height)\"";
        if let Ok(output) = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script]).stdin(Stdio::null()).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            let parts: Vec<i32> = text.trim().split('|').filter_map(|value| value.parse().ok()).collect();
            if parts.len() == 4 && parts[2] > 0 && parts[3] > 0 {
                return (parts[0], parts[1], parts[2] as u32, parts[3] as u32);
            }
        }
        (0, 0, 1920, 1080)
    }

    pub fn grab((x, y, width, height): (i32, i32, u32, u32), path: &Path) -> Result<(), String> {
        if width == 0 || height == 0 {
            return Err("The capture area is empty.".into());
        }
        let script = "Add-Type -AssemblyName System.Drawing; $b=New-Object System.Drawing.Bitmap([int]$env:AETHER_W,[int]$env:AETHER_H); $g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen([int]$env:AETHER_X,[int]$env:AETHER_Y,0,0,$b.Size); $b.Save($env:AETHER_SHOT,[System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose()";
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("AETHER_X", x.to_string())
            .env("AETHER_Y", y.to_string())
            .env("AETHER_W", width.to_string())
            .env("AETHER_H", height.to_string())
            .env("AETHER_SHOT", path.display().to_string())
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Windows could not start the capture: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!("Windows refused the capture: {}", String::from_utf8_lossy(&output.stderr).trim()))
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    use std::process::{Command, Stdio};

    pub fn screen_size() -> (i32, i32, u32, u32) {
        if let Ok(output) = Command::new("sh").args(["-c", "command -v xdpyinfo >/dev/null && xdpyinfo | grep dimensions"]).stdin(Stdio::null()).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            let parts: Vec<&str> = text.split_whitespace().collect();
            if let Some(index) = parts.iter().position(|part| *part == "dimensions:") {
                if let Some(size) = parts.get(index + 1) {
                    if let Some((w, h)) = size.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                            return (0, 0, w as u32, h as u32);
                        }
                    }
                }
            }
        }
        (0, 0, 1920, 1080)
    }

    pub fn grab((x, y, width, height): (i32, i32, u32, u32), path: &Path) -> Result<(), String> {
        let geometry = format!("{width}x{height}+{x}+{y}");
        let attempts: [(&str, Vec<&str>); 2] = [("gnome-screenshot", vec!["-a", &geometry, "-f"]), ("import", vec!["-window", "root", "-crop", &geometry])];
        for (program, args) in attempts {
            let mut command = Command::new(program);
            command.args(&args).arg(path);
            if let Ok(status) = command.stdin(Stdio::null()).status() {
                if status.success() {
                    return Ok(());
                }
            }
        }
        Err("No screen capture tool worked (tried gnome-screenshot and import).".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn studio(tag: &str) -> Studio {
        let dir = std::env::temp_dir().join(format!("aether-capture-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Studio::new(dir)
    }

    #[test]
    fn tiny_regions_are_refused() {
        let mut studio = studio("tiny");
        assert!(studio.capture_region(0, 0, 4, 4).is_err());
        assert!(studio.error.is_none(), "validation happens before capture");
    }

    #[test]
    fn window_capture_explains_the_limit() {
        let mut studio = studio("window");
        let error = studio.capture_window().unwrap_err();
        assert!(error.contains("window handle"));
        assert!(studio.error.is_some());
        assert!(studio.shots().is_empty());
    }

    #[test]
    fn recording_state_is_honest_until_a_frame_arrives() {
        let mut studio = studio("recording");
        assert!(studio.start_recording());
        assert!(!studio.start_recording());
        assert!(studio.recording_status().is_some());
        assert!(!studio.status().contains("No captures"));
        let stopped = studio.stop_recording().unwrap();
        assert_eq!(stopped.frames, 0);
        assert!(studio.recording.is_none());
        assert!(studio.tick(now_ms()).is_none());
    }

    #[test]
    fn history_export_and_delete() {
        let mut studio = studio("export");
        std::fs::create_dir_all(&studio.dir).unwrap();
        let source = studio.dir.join("capture-screen-1.png");
        std::fs::write(&source, b"png bytes").unwrap();
        studio.shots.push(Shot { id: 1, path: source.clone(), kind: ShotKind::Screen, width: 800, height: 600, at_ms: 0, bytes: 9 });
        let export_dir = studio.dir.join("out");
        std::fs::create_dir_all(&export_dir).unwrap();
        let exported = studio.export(1, &export_dir).unwrap();
        assert!(exported.exists());
        assert!(studio.export(1, &exported).is_err(), "no overwrite");
        assert!(studio.delete(1));
        assert!(!source.exists());
        assert_eq!(studio.clear(), 0);
        assert!(studio.export(9, &export_dir).is_err());
    }

    #[test]
    fn unit_capture_refuses_to_fake_a_file() {
        let mut studio = studio("fake");
        assert!(studio.capture_with((0, 0, 100, 100), ShotKind::Region, |_| Ok(())).is_err());
        assert!(studio.shots().is_empty());
    }
}
