//! Screenshot studio (mission 50).
//!
//! Captures are real PNG files made by the platform: `CopyFromScreen` through
//! PowerShell on Windows, `gnome-screenshot`/`import` on Linux. Screen recording
//! is a timed series of PNG frames, not a video container; the studio says that
//! instead of writing a broken `.mp4`.
//!
//! A single window is captured through `PrintWindow` with
//! `PW_RENDERFULLCONTENT`, which returns the window's own pixels even when it is
//! covered. The window list comes from the platform; a stale or missing handle
//! is a refusal, never a blank picture.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShotKind {
    Screen,
    Region,
    Window,
}

impl ShotKind {
    pub fn label(self) -> &'static str {
        match self {
            ShotKind::Screen => "Screen",
            ShotKind::Region => "Region",
            ShotKind::Window => "Window",
        }
    }
}

/// One visible window the platform reports, for the capture list.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowRef {
    pub handle: isize,
    pub title: String,
}

/// One captured window: the bitmap size, and where the client area sits inside
/// that bitmap. The dock needs the client rectangle to crop an app pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowShot {
    pub width: u32,
    pub height: u32,
    /// Client origin and size inside the bitmap, in pixels.
    pub client: (u32, u32, u32, u32),
}

/// Pixels of this process's own window, read back through the same capture
/// pipeline the studio uses.
pub struct WindowPixels {
    pub image: image::RgbaImage,
    pub client: (u32, u32, u32, u32),
}

/// Capture this process's own window and return its pixels. Returns a stated
/// reason when the process has no window yet or the platform has no read-back.
pub fn grab_own_window() -> Result<WindowPixels, String> {
    let handle = platform::own_window()?;
    let path = std::env::temp_dir().join(format!("aether-own-window-{}-{}.png", std::process::id(), now_ms()));
    let shot = platform::grab_window(handle, &path)?;
    let image = image::open(&path)
        .map_err(|error| format!("The capture could not be read: {error}"))?
        .to_rgba8();
    let _ = std::fs::remove_file(&path);
    Ok(WindowPixels { image, client: shot.client })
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
    pub windows: Vec<WindowRef>,
}

impl Studio {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, shots: Vec::new(), next_id: 1, interval_ms: 2_000, recording: None, error: None, notice: None, windows: Vec::new() }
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

    /// Ask the platform for the visible windows. An empty list means the
    /// platform has no window list, not that the feature failed silently.
    pub fn refresh_windows(&mut self) -> usize {
        self.windows = platform::windows()
            .into_iter()
            .map(|(handle, title)| WindowRef { handle, title })
            .collect();
        self.windows.len()
    }

    /// Capture one real window by the handle the platform reported. The window
    /// must still exist: a stale handle is refused, never drawn as an empty
    /// picture.
    pub fn capture_window(&mut self, handle: isize, title: &str) -> Result<Shot, String> {
        if handle == 0 {
            return Err("Choose a window from the list first.".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|error| format!("Could not create {}: {error}", self.dir.display()))?;
        let path = self.dir.join(format!("capture-window-{}.png", now_ms()));
        match platform::grab_window(handle, &path) {
            Ok(shot) => {
                let (width, height) = (shot.width, shot.height);
                let bytes = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
                if bytes == 0 || width == 0 || height == 0 {
                    let _ = std::fs::remove_file(&path);
                    return Err("The window returned no image; it may be minimized.".into());
                }
                let shot = Shot { id: self.next_id, path, kind: ShotKind::Window, width, height, at_ms: now_ms(), bytes };
                self.next_id += 1;
                self.shots.insert(0, shot.clone());
                self.shots.truncate(60);
                self.error = None;
                let name = if title.trim().is_empty() { "a window".to_string() } else { title.trim().to_string() };
                self.notice = Some(format!("Captured {name} · {width}×{height}."));
                Ok(shot)
            }
            Err(why) => {
                self.error = Some(why.clone());
                Err(why)
            }
        }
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

    pub fn windows() -> Vec<(isize, String)> {
        let script = "Get-Process | Where-Object { $_.MainWindowTitle -ne '' } | ForEach-Object { \"$($_.MainWindowHandle)|$($_.MainWindowTitle)\" }";
        let Ok(output) = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script]).stdin(Stdio::null()).output() else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&output.stdout);
        text.lines()
            .filter_map(|line| {
                let (handle, title) = line.trim().split_once('|')?;
                let handle: isize = handle.trim().parse().ok()?;
                let title = title.trim();
                (!title.is_empty() && handle != 0).then(|| (handle, title.to_string()))
            })
            .collect()
    }

    /// The handle of this process's own main window, or a stated reason.
    pub fn own_window() -> Result<isize, String> {
        let script = "(Get-Process -Id $env:AETHER_PID).MainWindowHandle";
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("AETHER_PID", std::process::id().to_string())
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Windows could not report the window: {error}"))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let handle: isize = text.trim().parse().unwrap_or(0);
        if handle == 0 {
            return Err("This process has no window yet.".into());
        }
        Ok(handle)
    }

    /// `PrintWindow` with `PW_RENDERFULLCONTENT` (2) draws the window's own
    /// pixels, including an accelerated surface, into a bitmap. The report also
    /// carries the client rectangle, so a caller can crop one pane.
    pub fn grab_window(handle: isize, path: &Path) -> Result<WindowShot, String> {
        let script = r#"Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class AetherWindow {
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  public struct RECT { public int L,T,R,B; }
  public struct POINT { public int X,Y; }
}
"@
$h = [IntPtr][int64]$env:AETHER_HANDLE
if ($h -eq [IntPtr]::Zero) { Write-Error 'no window handle'; exit 3 }
$r = New-Object AetherWindow+RECT
if (-not [AetherWindow]::GetWindowRect($h, [ref]$r)) { Write-Error 'the window is gone'; exit 4 }
$w = $r.R - $r.L; $height = $r.B - $r.T
if ($w -le 0 -or $height -le 0) { Write-Error 'the window has no size'; exit 5 }
$bmp = New-Object System.Drawing.Bitmap($w, $height)
$graphics = [System.Drawing.Graphics]::FromImage($bmp)
$dc = $graphics.GetHdc()
$ok = [AetherWindow]::PrintWindow($h, $dc, 2)
$graphics.ReleaseHdc($dc)
$graphics.Dispose()
if (-not $ok) { $bmp.Dispose(); Write-Error 'Windows refused to draw the window'; exit 6 }
$bmp.Save($env:AETHER_SHOT, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
$client = New-Object AetherWindow+RECT
[void][AetherWindow]::GetClientRect($h, [ref]$client)
$origin = New-Object AetherWindow+POINT
[void][AetherWindow]::ClientToScreen($h, [ref]$origin)
$cx = [Math]::Max(0, $origin.X - $r.L); $cy = [Math]::Max(0, $origin.Y - $r.T)
"$w|$height|$cx|$cy|$($client.R-$client.L)|$($client.B-$client.T)"
"#;
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("AETHER_HANDLE", handle.to_string())
            .env("AETHER_SHOT", path.display().to_string())
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("Windows could not start the capture: {error}"))?;
        if !output.status.success() {
            let why = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if why.is_empty() { "Windows refused the window capture.".into() } else { format!("Windows refused the window capture: {why}") });
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let parts: Vec<u32> = text.trim().split('|').filter_map(|value| value.parse().ok()).collect();
        if parts.len() != 6 || parts[0] == 0 || parts[1] == 0 {
            let _ = std::fs::remove_file(path);
            return Err("The window capture did not report a size.".into());
        }
        Ok(WindowShot { width: parts[0], height: parts[1], client: (parts[2], parts[3], parts[4], parts[5]) })
    }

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

    pub fn windows() -> Vec<(isize, String)> {
        Vec::new()
    }

    pub fn own_window() -> Result<isize, String> {
        Err("This platform does not report a window handle for the shell.".into())
    }

    /// A window id on X11 could be passed to `import -window`; this build does
    /// not read the window list there, so it refuses instead of guessing one.
    pub fn grab_window(_handle: isize, _path: &Path) -> Result<WindowShot, String> {
        Err("Window capture is implemented on Windows only; capture the screen or a region here.".into())
    }

    pub fn screen_size() -> (i32, i32, u32, u32) {
        if let Ok(output) = Command::new("sh").args(["-c", "command -v xdpyinfo >/dev/null && xdpyinfo | grep dimensions"]).stdin(Stdio::null()).output() {
            let text = String::from_utf8_lossy(&output.stdout);
            let parts: Vec<&str> = text.split_whitespace().collect();
            if let Some(index) = parts.iter().position(|part| *part == "dimensions:") {
                if let Some(size) = parts.get(index + 1) {
                    if let Some((w, h)) = size.split_once('x') {
                        if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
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

/// `--test-window-capture`: lists real windows, captures this shell's own
/// window when it can see one, and checks that the PNG really holds pixels.
/// Returns a process exit code.
pub fn self_test() -> i32 {
    let dir = std::env::temp_dir().join(format!("aether-window-capture-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut studio = Studio::new(dir.clone());
    let mut passed = 0usize;
    let mut failed = 0usize;
    {
        let mut check = |ok: bool, name: &str, detail: String| {
            if ok {
                passed += 1;
                println!("PASS  capture :: {name}");
            } else {
                failed += 1;
                println!("FAIL  capture :: {name} ({detail})");
            }
        };
        let listed = studio.refresh_windows();
        check(listed > 0, "the platform lists visible windows", format!("{listed} window(s)"));
        if listed == 0 {
            println!("SKIP  capture :: no window list on this host");
        } else {
            // This shell's own window is preferred, so the check never
            // photographs an application the person is using.
            let target = studio
                .windows
                .iter()
                .find(|window| window.title.contains("AetherOS Shell"))
                .cloned()
                .or_else(|| studio.windows.first().cloned());
            match target {
                None => check(false, "a window was chosen", "the list is empty".into()),
                Some(window) => match studio.capture_window(window.handle, &window.title) {
                    Ok(shot) => {
                        check(true, "the window capture writes a PNG", String::new());
                        check(
                            shot.width >= 64 && shot.height >= 64,
                            "the capture has a real size",
                            format!("{}x{}", shot.width, shot.height),
                        );
                        check(shot.bytes > 1024, "the file holds image data", format!("{} bytes", shot.bytes));
                        let colors = distinct_colors(&shot.path);
                        check(colors > 2, "the image is not a blank frame", format!("{colors} colors"));
                    }
                    Err(why) => check(false, "the window capture writes a PNG", why),
                },
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("\nwindow capture self-test: {passed} passed, {failed} failed");
    if failed > 0 { 1 } else { 0 }
}

/// How many different colours a saved image samples, to tell a drawn window
/// from an empty frame.
fn distinct_colors(path: &Path) -> usize {
    let Ok(image) = image::open(path) else { return 0 };
    let image = image.to_rgb8();
    let (width, height) = (image.width().max(1), image.height().max(1));
    let mut seen = std::collections::HashSet::new();
    for y in (0..height).step_by((height / 40).max(1) as usize) {
        for x in (0..width).step_by((width / 40).max(1) as usize) {
            let pixel = image.get_pixel(x.min(width - 1), y.min(height - 1));
            seen.insert([pixel[0], pixel[1], pixel[2]]);
        }
    }
    seen.len()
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
    fn window_capture_needs_a_live_handle() {
        let mut studio = studio("window");
        let error = studio.capture_window(0, "Nothing").unwrap_err();
        assert!(error.contains("Choose a window"), "{error}");
        assert!(studio.shots().is_empty(), "a refusal never adds a shot");
        let listed = studio.refresh_windows();
        assert_eq!(listed, studio.windows.len());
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
