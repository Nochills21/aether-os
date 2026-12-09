//! Session persistence and restore (Mission 30).
//!
//! A snapshot records open windows, their desktop, frame and state, plus the
//! desktops themselves. The file is written with `clean: false` while the shell
//! runs and flipped to `true` on a normal exit, so an unclean file means the
//! last stop was not orderly. Restore then skips applications that no longer
//! exist and clamps frames that no longer fit the screen.

use crate::workspaces::{Desktop, Rect4};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct WindowState {
    pub id: String,
    pub open: bool,
    pub desktop: usize,
    pub frame: Rect4,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub minimized: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub at: i64,
    /// False means the shell did not exit in order the last time it ran.
    pub clean: bool,
    pub current: usize,
    #[serde(default)]
    pub desktops: Vec<Desktop>,
    #[serde(default)]
    pub windows: Vec<WindowState>,
}

#[derive(Clone, Debug)]
pub enum Loaded {
    Missing,
    Ready(Snapshot),
    Broken(String),
}

#[derive(Clone, Debug)]
pub struct Session {
    pub path: PathBuf,
    /// The user's switch. When it is off, nothing is restored and nothing is
    /// written beyond the clean marker on exit.
    pub restore: bool,
    pub last: Option<Snapshot>,
    pub after_unexpected_stop: bool,
    pub notice: Option<String>,
}

impl Session {
    pub fn start(path: PathBuf, restore: bool) -> Self {
        let mut session = Session { path, restore, last: None, after_unexpected_stop: false, notice: None };
        match Session::load(&session.path) {
            Loaded::Ready(snapshot) => {
                session.after_unexpected_stop = !snapshot.clean;
                session.last = Some(snapshot);
                if session.after_unexpected_stop {
                    session.notice = Some("The last session stopped unexpectedly. Windows were recovered from the snapshot.".into());
                }
            }
            Loaded::Broken(reason) => {
                session.notice = Some(format!("The saved session could not be read ({reason}); the desktop starts fresh."));
            }
            Loaded::Missing => {}
        }
        session
    }

    pub fn load(path: &Path) -> Loaded {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Loaded::Missing,
            Err(error) => return Loaded::Broken(error.to_string()),
        };
        match serde_json::from_str::<Snapshot>(&text) {
            Ok(snapshot) if snapshot.version == VERSION => Loaded::Ready(snapshot),
            Ok(snapshot) => Loaded::Broken(format!("version {} is newer than {VERSION}", snapshot.version)),
            Err(error) => Loaded::Broken(error.to_string()),
        }
    }

    pub fn write(&self, snapshot: &Snapshot) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temp = self.path.with_extension("tmp");
        let text = serde_json::to_string_pretty(snapshot).map_err(|error| error.to_string())?;
        std::fs::write(&temp, text).map_err(|error| error.to_string())?;
        std::fs::rename(&temp, &self.path).map_err(|error| error.to_string())
    }

    /// Called while the shell runs, at a slow cadence. The snapshot is marked
    /// unclean until `finish` runs.
    pub fn save(&mut self, mut snapshot: Snapshot) {
        if !self.restore {
            return;
        }
        snapshot.clean = false;
        snapshot.version = VERSION;
        if let Err(error) = self.write(&snapshot) {
            self.notice = Some(format!("The session could not be saved: {error}"));
        }
        self.last = Some(snapshot);
    }

    /// Called on a normal exit: same state, clean flag.
    pub fn finish(&mut self) {
        if !self.restore {
            return;
        }
        if let Some(mut snapshot) = self.last.clone() {
            snapshot.clean = true;
            snapshot.at = chrono::Local::now().timestamp();
            if let Err(error) = self.write(&snapshot) {
                self.notice = Some(format!("The session could not be closed cleanly: {error}"));
            }
        }
    }

    pub fn set_restore(&mut self, on: bool) {
        self.restore = on;
    }

    /// Validate a snapshot against the applications this build has and the
    /// current screen. Returns the usable state and one line per skipped or
    /// repaired window.
    pub fn validate(&self, available: &[&str], screen: (f32, f32)) -> Option<(Snapshot, Vec<String>)> {
        if !self.restore {
            return None;
        }
        let snapshot = self.last.clone()?;
        let mut notes = Vec::new();
        let desktop_count = snapshot.desktops.len().max(1);
        let mut windows: Vec<WindowState> = Vec::new();
        for mut window in snapshot.windows {
            if !available.contains(&window.id.as_str()) {
                notes.push(format!("{} is not available in this build and was not restored.", window.id));
                continue;
            }
            if windows.iter().any(|other| other.id == window.id) {
                continue;
            }
            if window.desktop >= desktop_count || window.desktop > 7 {
                notes.push(format!("{} moved to desktop 1 because its desktop no longer exists.", window.id));
                window.desktop = 0;
            }
            let clamped = window.frame.clamped(screen);
            if clamped != window.frame {
                notes.push(format!("{} was moved back onto the screen.", window.id));
                window.frame = clamped;
            }
            if !window.open {
                continue;
            }
            windows.push(window);
        }
        let mut current = snapshot.current.min(desktop_count.saturating_sub(1));
        if current != snapshot.current {
            current = 0;
            notes.push("The saved desktop index was out of range; desktop 1 is active.".into());
        }
        Some((Snapshot { current, windows, ..snapshot }, notes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(clean: bool) -> Snapshot {
        Snapshot {
            version: VERSION,
            at: 0,
            clean,
            current: 0,
            desktops: Vec::new(),
            windows: vec![WindowState {
                id: "files".into(),
                open: true,
                desktop: 0,
                frame: Rect4::new(-20.0, 10.0, 900.0, 600.0),
                maximized: false,
                minimized: false,
            }],
        }
    }

    #[test]
    fn an_unclean_file_marks_an_unexpected_stop() {
        let dir = std::env::temp_dir().join(format!("aether-session-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.json");
        let session = Session { path: path.clone(), restore: true, last: None, after_unexpected_stop: false, notice: None };
        session.write(&snapshot(false)).unwrap();
        let resumed = Session::start(path, true);
        assert!(resumed.after_unexpected_stop);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn restore_skips_unknown_apps_and_clamps_frames() {
        let session = Session { path: PathBuf::from("unused"), restore: true, last: Some(snapshot(true)), after_unexpected_stop: false, notice: None };
        let (state, notes) = session.validate(&["settings"], (1280.0, 800.0)).unwrap();
        assert!(state.windows.is_empty());
        assert!(notes.iter().any(|note| note.contains("not available")));

        let (state, notes) = session.validate(&["files"], (1280.0, 800.0)).unwrap();
        assert_eq!(state.windows.len(), 1);
        assert_eq!(state.windows[0].frame.x, 0.0);
        assert!(!notes.is_empty());
    }

    #[test]
    fn restore_can_be_disabled() {
        let session = Session { path: PathBuf::from("unused"), restore: false, last: Some(snapshot(true)), after_unexpected_stop: false, notice: None };
        assert!(session.validate(&["files"], (1280.0, 800.0)).is_none());
    }
}
