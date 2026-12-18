//! Batch B4: Focus profiles apply shortcuts and an optional local user timer.

use aether_shell::focus::*;

#[test]
fn profile_shortcuts_round_trip() {
    let mut focus = Focus::new();
    focus.profile_mut("deep-work").unwrap().shortcuts = Some("minimal".into());
    let effects = focus.activate("deep-work").unwrap();
    assert_eq!(effects.shortcuts.as_deref(), Some("minimal"));
    let back = Focus::parse(&focus.render());
    assert_eq!(back.profile("deep-work").unwrap().shortcuts.as_deref(), Some("minimal"));
    assert_eq!(back.active_id(), Some("deep-work"));
}

#[test]
fn schedule_is_off_by_default_and_validated() {
    let mut focus = Focus::new();
    assert!(!focus.schedule().enabled);
    assert!(focus.timer_units().is_none());
    assert!(focus.set_schedule(true, "25:00", "07:00", "deep-work").is_err());
    assert!(focus.set_schedule(true, "22:00", "22:00", "deep-work").is_err());
    assert!(focus.set_schedule(true, "22:00", "07:00", "missing").is_err());
    focus.set_schedule(true, "22:00", "07:00", "deep-work").unwrap();
    let (service, timer) = focus.timer_units().expect("timer units");
    assert!(service.contains("--focus-schedule-tick"));
    assert!(timer.contains("OnCalendar=*-*-* 22:00:00"));
    assert!(timer.contains("OnCalendar=*-*-* 07:00:00"));
}

#[test]
fn timer_files_exist_only_while_enabled() {
    let mut focus = Focus::new();
    let dir = std::env::temp_dir().join(format!("aether-focus-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(focus.write_timer(&dir).unwrap().is_empty());
    assert!(!dir.join("aether-focus.timer").exists());
    focus.set_schedule(true, "22:00", "07:00", "deep-work").unwrap();
    let written = focus.write_timer(&dir).unwrap();
    assert_eq!(written.len(), 2);
    assert!(dir.join("aether-focus.service").exists());
    assert!(dir.join("aether-focus.timer").exists());
    focus.set_schedule(false, "22:00", "07:00", "deep-work").unwrap();
    assert!(focus.write_timer(&dir).unwrap().is_empty());
    assert!(!dir.join("aether-focus.timer").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn schedule_window_handles_midnight() {
    assert!(in_window("22:00", "07:00", "23:30"));
    assert!(in_window("22:00", "07:00", "06:59"));
    assert!(!in_window("22:00", "07:00", "12:00"));
    assert!(in_window("09:00", "17:00", "12:00"));
    assert!(!in_window("09:00", "17:00", "18:00"));
    assert!(!in_window("bad", "17:00", "12:00"));
}

#[test]
fn schedule_survives_a_round_trip() {
    let mut focus = Focus::new();
    focus.set_schedule(true, "21:30", "06:30", "study").unwrap();
    let back = Focus::parse(&focus.render());
    assert!(back.schedule().enabled);
    assert_eq!(back.schedule().start, "21:30");
    assert_eq!(back.schedule().end, "06:30");
    assert_eq!(back.schedule().profile, "study");
}
