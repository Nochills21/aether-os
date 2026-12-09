//! Smart organization: collections, pinning, desktop binding and suggestions.

use aether_shell::groups::{Groups, MAX_GROUPS, MAX_MEMBERS};

#[test]
fn collections_are_named_checked_and_bounded() {
    let mut groups = Groups::new();
    assert!(groups.create("").is_err());
    assert!(groups.create("   ").is_err());
    assert!(groups.create(&"x".repeat(40)).is_err());
    groups.create("Build").unwrap();
    assert!(groups.create("build").is_err());
    while groups.collections.len() < MAX_GROUPS {
        groups.create(&format!("Extra {}", groups.collections.len())).unwrap();
    }
    assert!(groups.create("One too many").is_err());
}

#[test]
fn members_are_unique_and_removable() {
    let mut groups = Groups::new();
    let index = groups.create("Build").unwrap();
    groups.add(index, "terminal").unwrap();
    groups.add(index, "terminal").unwrap();
    assert_eq!(groups.collections[index].count(), 1);
    for number in 0..MAX_MEMBERS {
        let _ = groups.add(index, &format!("app{number}"));
    }
    assert_eq!(groups.collections[index].count(), MAX_MEMBERS);
    assert!(groups.remove(index, "terminal"));
    assert!(!groups.remove(index, "terminal"));
    assert!(!groups.contains(index, "terminal"));
    assert!(groups.add(99, "files").is_err());
    assert!(!groups.remove(99, "files"));
}

#[test]
fn pinning_and_desktop_binding_are_kept() {
    let mut groups = Groups::new();
    let index = groups.create("Writing").unwrap();
    assert!(groups.toggle_pin(index));
    assert_eq!(groups.pinned().len(), 1);
    assert!(groups.set_desktop(index, Some(2)));
    assert_eq!(groups.collections[index].desktop, Some(2));
    assert_eq!(groups.desktop_of("nothing"), None);
    groups.add(index, "files").unwrap();
    assert_eq!(groups.desktop_of("files"), Some(2));
    assert!(!groups.set_desktop(99, Some(1)));
}

#[test]
fn suggestions_need_open_ungrouped_windows() {
    let mut groups = Groups::new();
    assert!(groups.suggest(&["files"]).is_empty());
    assert!(groups.suggest(&["files", "assistant"]).iter().any(|(name, _)| name == "Writing"));
    let (index, name) = groups.organize(&["files", "assistant", "browser"]).unwrap();
    assert_eq!(name, "Writing");
    assert_eq!(groups.collections[index].count(), 3);
    // The same windows are now grouped, so they are not offered again.
    let again = groups.suggest(&["files", "assistant", "browser"]);
    assert!(again.iter().all(|(name, _)| name != "Writing"));
}

#[test]
fn purge_drops_missing_apps_and_keeps_pinned_empty_collections() {
    let mut groups = Groups::new();
    let index = groups.create("Mixed").unwrap();
    groups.add(index, "files").unwrap();
    groups.add(index, "gone").unwrap();
    let empty = groups.create("Empty").unwrap();
    groups.toggle_pin(empty);
    assert_eq!(groups.purge(&["files", "terminal"]), 1);
    assert_eq!(groups.collections.len(), 2);
    groups.toggle_pin(empty);
    groups.purge(&["files"]);
    assert_eq!(groups.collections.len(), 1);
}

#[test]
fn state_round_trips() {
    let mut groups = Groups::new();
    let index = groups.create("Writing").unwrap();
    groups.add(index, "files").unwrap();
    groups.add(index, "assistant").unwrap();
    groups.toggle_pin(index);
    groups.set_desktop(index, Some(1));
    let back = Groups::parse(&groups.render());
    assert_eq!(back.collections.len(), 1);
    assert_eq!(back.collections[0].members.len(), 2);
    assert!(back.collections[0].pinned);
    assert_eq!(back.collections[0].desktop, Some(1));
    assert!(back.next_id > 1);
    let broken = Groups::parse("nope");
    assert!(broken.collections.is_empty());
    assert!(broken.notice.is_some());
}

#[test]
fn summary_names_each_window() {
    let mut groups = Groups::new();
    let index = groups.create("Work").unwrap();
    groups.add(index, "files").unwrap();
    groups.add(index, "terminal").unwrap();
    let summary = groups.summary(index);
    assert!(summary.contains("Files") && summary.contains("Terminal"), "{summary}");
    assert_eq!(groups.summary(9), "");
}
