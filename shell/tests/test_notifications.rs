//! Notification centre: history, unread state, categories, actions, persistence.

use aether_shell::notifications::{Action, Category, Center, HISTORY_LIMIT};

#[test]
fn history_is_newest_first_and_unread_is_counted() {
    let mut center = Center::new();
    let first = center.push(Category::System, "Update ready", "Restart to finish", 1_000);
    center.push(Category::Security, "Port blocked", "Nothing changed", 1_010);
    assert_eq!(center.items.len(), 2);
    assert_eq!(center.items[0].category, Category::Security);
    assert_eq!(center.unread(), 2);
    assert!(center.mark_read(first));
    assert_eq!(center.unread(), 1);
    assert_eq!(center.unread_in(Category::System), 0);
    center.mark_all_read();
    assert_eq!(center.unread(), 0);
}

#[test]
fn actions_attach_to_a_live_notification_only() {
    let mut center = Center::new();
    let id = center.push(Category::Apps, "Installed", "Editor is ready", 2_000);
    assert!(center.with_actions(id, vec![Action::new("app:store", "Open Store")]));
    assert_eq!(center.find(id).unwrap().actions.len(), 1);
    assert!(!center.with_actions(id + 99, vec![]));
}

#[test]
fn dismiss_and_clear_remove_only_what_was_asked() {
    let mut center = Center::new();
    let a = center.push(Category::Ai, "Skill done", "3 files", 3_000);
    center.push(Category::Transfer, "File sent", "To phone", 3_010);
    assert!(center.dismiss(a));
    assert!(!center.dismiss(a));
    assert_eq!(center.items.len(), 1);
    assert_eq!(center.clear_category(Category::Transfer), 1);
    assert!(center.items.is_empty());
    center.push(Category::System, "Again", "Body", 3_020);
    center.clear();
    assert!(center.items.is_empty());
}

#[test]
fn history_is_bounded_and_ages_are_stable() {
    let mut center = Center::new();
    for index in 0..(HISTORY_LIMIT + 5) {
        center.push(Category::Apps, &format!("Item {index}"), "Body", index as i64);
    }
    assert_eq!(center.items.len(), HISTORY_LIMIT);
    assert!(center.notice.is_some());
    let item = center.items[0].clone();
    assert_eq!(item.age(item.at), "now");
    assert_eq!(item.age(item.at + 240), "4 min");
    assert_eq!(item.age(item.at + 7_200), "2 h");
}

#[test]
fn state_round_trips_with_the_do_not_disturb_flag() {
    let mut center = Center::new();
    center.push(Category::Ai, "Skill finished", "Summary written", 5_000);
    center.dnd = true;
    let back = Center::parse(&center.render());
    assert_eq!(back.items.len(), 1);
    assert!(back.dnd);
    assert!(!back.banner());
    assert!(back.next_id >= center.next_id);
    let broken = Center::parse("not json");
    assert!(broken.items.is_empty());
    assert!(broken.notice.is_some());
}
