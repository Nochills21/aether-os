//! Universal command palette and search ranking.

use aether_shell::palette::{index_files, Entry, Kind, Palette, MAX_RESULTS};

fn sample() -> Palette {
    let mut palette = Palette::new();
    palette.set_entries(vec![
        Entry::new("app:settings", "Settings", "Appearance, display, sound", Kind::App),
        Entry::new("app:files", "Files", "Browse the design folder", Kind::App),
        Entry::new("app:terminal", "Aether Terminal", "Run commands", Kind::App),
        Entry::new("cmd:theme", "Switch to the light theme", "Change the desktop theme", Kind::Command),
        Entry::new("ws:work", "Work", "Desktop with the browser and terminal", Kind::Workspace),
        Entry::new("file:readme", "README.md", "design/README.md", Kind::File),
    ]);
    palette
}

#[test]
fn prefix_beats_contains_and_kind_breaks_ties() {
    let mut palette = sample();
    palette.set_query("set");
    assert_eq!(palette.results()[0].title, "Settings");
    let mut again = sample();
    again.set_query("term");
    assert_eq!(again.results()[0].title, "Aether Terminal");
}

#[test]
fn every_token_must_match() {
    let mut palette = sample();
    palette.set_query("browse design");
    assert_eq!(palette.results().len(), 1);
    palette.set_query("design terminal");
    assert!(palette.results().is_empty());
    palette.set_query("SETTINGS");
    assert_eq!(palette.results()[0].id, "app:settings");
}

#[test]
fn results_are_capped_and_filters_narrow() {
    let mut palette = Palette::new();
    let entries: Vec<Entry> = (0..20).map(|index| Entry::new(&format!("app:{index}"), &format!("App {index}"), "Test app", Kind::App)).collect();
    palette.set_entries(entries);
    assert_eq!(palette.results().len(), MAX_RESULTS);
    palette.cycle_filter(true);
    palette.set_query("app");
    assert!(palette.results().iter().all(|entry| entry.kind == Kind::App));
}

#[test]
fn commit_remembers_recent_and_history() {
    let mut palette = sample();
    palette.show();
    palette.set_query("term");
    let entry = palette.commit("app:terminal").unwrap();
    assert_eq!(entry.title, "Aether Terminal");
    assert_eq!(palette.recent[0], "app:terminal");
    assert_eq!(palette.history[0], "term");
    assert!(!palette.open);
    assert!(palette.tops().iter().any(|(title, _)| title == "Aether Terminal"));
}

#[test]
fn state_round_trips() {
    let mut palette = sample();
    palette.remember("app:files");
    palette.remember_query("design");
    let back = Palette::parse_state(&palette.render_state());
    assert_eq!(back.recent[0], "app:files");
    assert_eq!(back.history[0], "design");
}

#[test]
fn the_file_index_is_bounded_and_skips_build_output() {
    let root = std::env::temp_dir().join(format!("aether-palette-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("target")).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    std::fs::write(root.join("target/skip.rs"), "skip").unwrap();
    std::fs::write(root.join(".hidden"), "skip").unwrap();
    let entries = index_files(&[root.clone()], 3, 20);
    assert!(entries.iter().any(|entry| entry.title == "main.rs"));
    assert!(!entries.iter().any(|entry| entry.title == "skip.rs"));
    assert!(!entries.iter().any(|entry| entry.title == ".hidden"));
    assert!(entries.len() <= 20);
    let _ = std::fs::remove_dir_all(&root);
}
