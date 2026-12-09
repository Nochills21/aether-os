//! Activity timeline: recording, search, privacy controls and persistence.

use aether_shell::activity::{Kind, Timeline, ACTIVITY_LIMIT};

#[test]
fn a_repeated_action_inside_a_minute_is_one_row() {
    let mut timeline = Timeline::new();
    assert!(timeline.record(Kind::App, "app:files", "Opened Files", 1_000));
    assert!(!timeline.record(Kind::App, "app:files", "Opened Files", 1_030));
    assert!(timeline.record(Kind::App, "app:files", "Opened Files", 2_000));
    assert_eq!(timeline.events.len(), 2);
    assert_eq!(timeline.events[0].at, 2_000);
}

#[test]
fn search_matches_the_label_and_the_id() {
    let mut timeline = Timeline::new();
    timeline.record(Kind::File, "/home/me/report.pdf", "Opened report.pdf", 3_000);
    timeline.record(Kind::Search, "search:rust", "Searched for rust", 3_010);
    assert_eq!(timeline.search("report").len(), 1);
    assert_eq!(timeline.search("SEARCH").len(), 1);
    assert_eq!(timeline.search("").len(), 2);
    assert_eq!(timeline.search_kind("", Kind::File).len(), 1);
    assert!(timeline.search("nothing").is_empty());
}

#[test]
fn recent_returns_distinct_targets_newest_first() {
    let mut timeline = Timeline::new();
    timeline.record(Kind::File, "/a.txt", "Opened a.txt", 1_000);
    timeline.record(Kind::File, "/b.txt", "Opened b.txt", 2_000);
    timeline.record(Kind::File, "/a.txt", "Opened a.txt", 3_000);
    let recent = timeline.recent(Kind::File, 5);
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].id, "/a.txt");
}

#[test]
fn recording_pauses_without_losing_history() {
    let mut timeline = Timeline::new();
    timeline.record(Kind::Workspace, "desktop-1", "Switched to Desktop 1", 4_000);
    timeline.set_recording(false);
    assert!(!timeline.record(Kind::Command, "cmd:x", "Ran a command", 4_010));
    assert_eq!(timeline.events.len(), 1);
    assert!(!timeline.recording);
    timeline.clear();
    assert!(timeline.events.is_empty());
    assert!(timeline.notice.is_some());
}

#[test]
fn history_is_bounded_and_state_round_trips() {
    let mut timeline = Timeline::new();
    for index in 0..(ACTIVITY_LIMIT + 10) {
        timeline.record(Kind::App, &format!("app:{index}"), &format!("Opened app {index}"), index as i64 * 1_000);
    }
    assert_eq!(timeline.events.len(), ACTIVITY_LIMIT);
    timeline.clear_kind(Kind::App);
    assert!(timeline.events.is_empty());
    timeline.record(Kind::Session, "session:restore", "Session restored", 9_000);
    let back = Timeline::parse(&timeline.render());
    assert_eq!(back.events.len(), 1);
    assert!(back.recording);
    assert_eq!(back.events[0].kind, Kind::Session);
}
