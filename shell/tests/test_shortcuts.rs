//! Shortcut manager: defaults, conflicts, scopes, text fields, persistence.

use aether_shell::shortcuts::{App, Category, Chord, Scope, SetError, Shortcuts};

#[test]
fn every_default_chord_parses_and_is_unique() {
    let shortcuts = Shortcuts::new();
    assert!(shortcuts.bindings.len() >= 20);
    for binding in &shortcuts.bindings {
        assert!(binding.parsed().is_some(), "{} does not parse", binding.action);
        assert!(shortcuts.conflict(binding.action, &binding.chord).is_none(), "{} conflicts", binding.action);
    }
}

#[test]
fn a_conflict_is_refused_and_the_old_chord_stays() {
    let mut shortcuts = Shortcuts::new();
    assert_eq!(shortcuts.set("palette", "Ctrl+N"), Err(SetError::Conflict));
    assert_eq!(shortcuts.chord("palette").as_deref(), Some("Ctrl+K"));
    assert_eq!(shortcuts.set("palette", "not-a-chord"), Err(SetError::Invalid));
    assert_eq!(shortcuts.set("missing-action", "Ctrl+J"), Err(SetError::Unknown));
}

#[test]
fn an_app_chord_only_fires_in_that_app() {
    let shortcuts = Shortcuts::new();
    let kill = Chord::parse("Ctrl+C").unwrap();
    assert_eq!(shortcuts.dispatch(&kill, Some(App::Terminal), false), Some("terminal-kill"));
    assert_eq!(shortcuts.dispatch(&kill, Some(App::Files), false), None);
    assert_eq!(shortcuts.dispatch(&kill, None, false), None);
}

#[test]
fn a_text_field_keeps_bare_keys() {
    let mut shortcuts = Shortcuts::new();
    assert_eq!(shortcuts.set("terminal-tab", "F2").unwrap(), ());
    let chord = Chord::parse("F2").unwrap();
    assert_eq!(shortcuts.dispatch(&chord, Some(App::Terminal), true), None);
    assert_eq!(shortcuts.dispatch(&chord, Some(App::Terminal), false), Some("terminal-tab"));
}

#[test]
fn reset_and_round_trip_keep_the_registry_sound() {
    let mut shortcuts = Shortcuts::new();
    shortcuts.set("lock", "Ctrl+Alt+K").unwrap();
    assert_eq!(shortcuts.changed(), 1);
    let text = shortcuts.render();
    let mut back = Shortcuts::parse(&text);
    assert_eq!(back.chord("lock").as_deref(), Some("Ctrl+Alt+K"));
    assert!(back.reset_action("lock"));
    assert_eq!(back.changed(), 0);
    back.set("lock", "Ctrl+Alt+J").unwrap();
    back.reset_all();
    assert_eq!(back.changed(), 0);
    assert_eq!(back.get("lock").unwrap().scope, Scope::Global);
    assert!(!back.in_category(Category::Windows).is_empty());
}

#[test]
fn a_broken_saved_row_is_skipped_not_fatal() {
    let parsed = Shortcuts::parse("global|palette|Ctrl+P\nglobal|no-such|Ctrl+Q\nnonsense\nglobal|lock|NotAKey\n");
    assert_eq!(parsed.chord("palette").as_deref(), Some("Ctrl+P"));
    assert!(parsed.notice.is_some());
    assert!(parsed.chord("lock").is_some());
}
