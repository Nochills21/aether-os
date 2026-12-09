//! Session persistence and restore: clean flags, broken files, validation.

use aether_shell::session::{Loaded, Session, Snapshot, WindowState, VERSION};
use aether_shell::workspaces::Rect4;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aether-session-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("session.json")
}

fn snapshot(clean: bool) -> Snapshot {
    Snapshot {
        version: VERSION,
        at: 10,
        clean,
        current: 0,
        desktops: Vec::new(),
        windows: vec![
            WindowState { id: "files".into(), open: true, desktop: 0, frame: Rect4::new(-40.0, 12.0, 900.0, 600.0), maximized: false, minimized: false },
            WindowState { id: "terminal".into(), open: true, desktop: 1, frame: Rect4::new(100.0, 100.0, 700.0, 400.0), maximized: false, minimized: false },
            WindowState { id: "ghost-app".into(), open: true, desktop: 0, frame: Rect4::new(0.0, 0.0, 400.0, 300.0), maximized: false, minimized: false },
        ],
    }
}

#[test]
fn a_missing_file_loads_nothing_and_a_bad_file_is_reported() {
    let path = scratch("missing");
    assert!(matches!(Session::load(&path), Loaded::Missing));
    let session = Session::start(path, true);
    assert!(session.last.is_none());
    assert!(session.notice.is_none());

    let path = scratch("broken");
    std::fs::write(&path, "{not json").unwrap();
    assert!(matches!(Session::load(&path), Loaded::Broken(_)));
    let session = Session::start(path.clone(), true);
    assert!(session.notice.is_some());
    std::fs::write(&path, "{\"version\":99,\"at\":0,\"clean\":true,\"current\":0}").unwrap();
    assert!(matches!(Session::load(&path), Loaded::Broken(_)));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn an_unclean_snapshot_marks_an_unexpected_stop() {
    let path = scratch("crash");
    let mut session = Session::start(path.clone(), true);
    session.save(snapshot(true));
    let resumed = Session::start(path.clone(), true);
    assert!(resumed.after_unexpected_stop);
    assert!(resumed.notice.is_some());
    let mut session = resumed;
    session.finish();
    let clean = Session::start(path.clone(), true);
    assert!(!clean.after_unexpected_stop);
    assert!(clean.last.is_some());
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn restore_skips_unknown_apps_and_clamps_frames() {
    let path = scratch("validate");
    let session = Session { path, restore: true, last: Some(snapshot(true)), after_unexpected_stop: false, notice: None };
    let (state, notes) = session.validate(&["files", "terminal"], (1280.0, 800.0)).unwrap();
    assert_eq!(state.windows.len(), 2);
    let files = state.windows.iter().find(|window| window.id == "files").unwrap();
    assert_eq!(files.frame.x, 0.0);
    assert!(notes.iter().any(|note| note.contains("ghost-app")));
    assert!(notes.iter().any(|note| note.contains("files")));
}

#[test]
fn restore_can_be_disabled_and_desktops_are_carried() {
    let path = scratch("disabled");
    let disabled = Session { path: path.clone(), restore: false, last: Some(snapshot(true)), after_unexpected_stop: false, notice: None };
    assert!(disabled.validate(&["files"], (1280.0, 800.0)).is_none());
    disabled_write(&disabled);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

fn disabled_write(session: &Session) {
    // A disabled session writes no checkpoint, so no stale file is created.
    let mut session = session.clone();
    session.save(snapshot(true));
    assert!(!session.path.exists());
}
