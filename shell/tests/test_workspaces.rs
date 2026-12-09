//! Virtual desktops: create, rename, delete, move and persist.

use aether_shell::workspaces::{Rect4, Workspaces, MAX_DESKTOPS};

fn frame() -> Rect4 {
    Rect4::new(40.0, 60.0, 640.0, 420.0)
}

#[test]
fn a_new_set_has_four_desktops_and_no_windows() {
    let set = Workspaces::new();
    assert_eq!(set.len(), 4);
    assert_eq!(set.current, 0);
    assert!(set.active().windows.is_empty());
}

#[test]
fn names_are_checked_and_duplicates_are_suffixed() {
    let mut set = Workspaces::new();
    assert!(set.create("").is_err());
    assert!(set.rename(0, "  ").is_err());
    assert!(set.rename(0, "Desktop 2").is_err());
    let index = set.create("Desktop 2").unwrap();
    assert_eq!(set.desktops[index].name, "Desktop 2 2");
    set.rename(index, "Build").unwrap();
    assert_eq!(set.desktops[index].name, "Build");
    assert!(set.create("x".repeat(40).as_str()).is_err());
}

#[test]
fn the_last_desktop_cannot_be_removed() {
    let mut set = Workspaces::new();
    while set.len() > 1 {
        set.delete(0).unwrap();
    }
    assert!(set.delete(0).is_err());
    assert_eq!(set.len(), 1);
}

#[test]
fn deleting_moves_windows_and_keeps_the_current_index_valid() {
    let mut set = Workspaces::new();
    let build = set.create("Build").unwrap();
    set.switch(build);
    set.observe(build, "terminal", frame(), false);
    let target = set.delete(build).unwrap();
    assert_eq!(target, set.current);
    assert!(set.desktops[target].windows.iter().any(|window| window.id == "terminal"));
    assert!(set.current < set.len());
}

#[test]
fn windows_move_between_desktops_and_keep_their_frame() {
    let mut set = Workspaces::new();
    set.observe(0, "files", frame(), false);
    assert!(set.move_window("files", 2));
    assert!(!set.move_window("files", 2));
    assert!(!set.move_window("unknown", 1));
    assert!(set.desktops[0].windows.is_empty());
    assert_eq!(set.window_frame(2, "files").unwrap().0, frame());
    assert!(set.switch(2));
    assert!(!set.switch(2));
    let overview = set.overview();
    assert_eq!(overview.len(), set.len());
    assert!(overview[2].2);
}

#[test]
fn a_set_round_trips_and_rejects_oversized_sets() {
    let mut set = Workspaces::new();
    let index = set.create("Build").unwrap();
    set.observe(index, "terminal", frame(), true);
    set.switch(index);
    let text = set.render();
    let back = Workspaces::parse(&text);
    assert_eq!(back.len(), set.len());
    assert_eq!(back.current, index);
    let (stored, maximized) = back.window_frame(index, "terminal").unwrap();
    assert!(maximized);
    assert_eq!(stored, frame());
    while set.len() < MAX_DESKTOPS {
        set.create("extra").unwrap();
    }
    assert!(set.create("too many").is_err());
    let truncated = Workspaces::parse("current|99\n");
    assert_eq!(truncated.current, 0);
}
