//! Aether Terminal: tokenizer, native commands, safety, history, tabs, process
//! streaming and exit codes.

use aether_shell::terminal::{tokenize, Appearance, ColorTheme, CursorStyle, Effect, Line, Outcome, Stream, Terminal, WorkspaceCmd, MAX_INPUT};
use std::time::{Duration, Instant};

fn terminal() -> Terminal {
    Terminal::new(std::env::temp_dir())
}

fn submit(terminal: &mut Terminal, input: &str) -> Outcome {
    terminal.active_mut().input = input.to_string();
    terminal.submit()
}

fn output(terminal: &Terminal) -> String {
    terminal.active().lines.iter().map(|line| line.text.clone()).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_tokenizer_keeps_quoted_names_whole_and_rejects_bad_input() {
    assert_eq!(tokenize("open \"My Files\"").unwrap(), vec!["open", "My Files"]);
    assert_eq!(tokenize("cd 'a b'").unwrap(), vec!["cd", "a b"]);
    assert_eq!(tokenize("cd ~/a\\ b").unwrap()[1], "~/a b");
    assert!(tokenize("open \"unclosed").is_err());
    assert!(tokenize("a\\").is_err());
    assert!(tokenize(&"x".repeat(MAX_INPUT + 1)).is_err());
    assert!(tokenize("echo \u{7}").is_err());
}

#[test]
fn native_commands_return_desktop_effects() {
    let mut terminal = terminal();
    assert_eq!(submit(&mut terminal, "theme light"), Outcome::Effect(Effect::Theme("light".into())));
    assert_eq!(submit(&mut terminal, "workspace switch 2"), Outcome::Effect(Effect::Workspace(WorkspaceCmd::Switch(2))));
    assert_eq!(submit(&mut terminal, "open settings"), Outcome::Effect(Effect::Open("settings".into())));
    assert_eq!(submit(&mut terminal, "search rust files"), Outcome::Effect(Effect::Search("rust files".into())));
    assert_eq!(submit(&mut terminal, "close files"), Outcome::Effect(Effect::Close("files".into())));
    assert!(matches!(submit(&mut terminal, "theme pink"), Outcome::Refused(_)));
    assert!(matches!(submit(&mut terminal, "workspace switch 12"), Outcome::Refused(_)));
    assert!(matches!(submit(&mut terminal, "open missing-app"), Outcome::Refused(_)));
    assert!(matches!(submit(&mut terminal, "search"), Outcome::Refused(_)));
}

#[test]
fn environment_dumps_and_destructive_commands_are_guarded() {
    let mut terminal = terminal();
    for command in ["env", "printenv", "set", "cat /proc/self/environ"] {
        assert!(matches!(submit(&mut terminal, command), Outcome::Refused(_)), "{command} was not refused");
    }
    match submit(&mut terminal, "rm -rf build") {
        Outcome::Run { confirm, command } => {
            assert!(confirm);
            assert_eq!(command, "rm -rf build");
        }
        other => panic!("unexpected {other:?}"),
    }
    terminal.cancel_confirm();
    assert!(terminal.confirm.is_none());
    assert!(output(&terminal).contains("Nothing ran"));
    assert!(matches!(submit(&mut terminal, "echo safe"), Outcome::Run { confirm: false, .. }));
    assert!(matches!(submit(&mut terminal, "ls ."), Outcome::Done));
}

#[test]
fn history_aliases_and_paths_stay_per_tab() {
    let mut terminal = terminal();
    submit(&mut terminal, "version");
    submit(&mut terminal, "pwd");
    terminal.history_up();
    assert_eq!(terminal.active().input, "pwd");
    terminal.history_up();
    assert_eq!(terminal.active().input, "version");
    terminal.history_down();
    assert_eq!(terminal.active().input, "pwd");
    assert!(matches!(submit(&mut terminal, "alias ll=ls"), Outcome::Done));
    assert_eq!(terminal.expand_alias("ll -l"), "ls -l");
    let start = terminal.active().cwd.clone();
    assert!(matches!(submit(&mut terminal, "cd .."), Outcome::Done));
    terminal.new_tab();
    assert_eq!(terminal.tabs.len(), 2);
    assert!(terminal.expand_alias("ll").eq("ll"), "aliases must not cross tabs");
    assert_eq!(terminal.active().cwd, start.join(".."));
    terminal.active = 0;
    assert!(matches!(submit(&mut terminal, "cd /definitely/not/here"), Outcome::Refused(_)));
    assert!(terminal.close_tab(0));
    assert!(!terminal.close_tab(0));
}

#[test]
fn completion_suggests_commands_and_files() {
    let mut terminal = terminal();
    let matches = terminal.complete("ver");
    assert!(matches.iter().any(|value| value == "version"));
    submit(&mut terminal, "alias ll=ls");
    assert!(terminal.complete("l").iter().any(|value| value == "ll"));
    terminal.active_mut().input = "hel".into();
    terminal.apply_completion("help");
    assert_eq!(terminal.active().input, "help ");
}

#[test]
fn appearance_is_bounded_and_round_trips() {
    let mut appearance = Appearance::default();
    assert!(appearance.set_font_size(40.0));
    assert_eq!(appearance.font_size, 22.0);
    assert!(!appearance.set_font_size(22.0));
    assert!(appearance.set_opacity(0.1));
    assert_eq!(appearance.opacity, 0.65);
    appearance.colors = ColorTheme::Copper;
    appearance.cursor = CursorStyle::Bar;
    let back = Appearance::parse(&appearance.render());
    assert_eq!(back.colors, ColorTheme::Copper);
    assert_eq!(back.cursor, CursorStyle::Bar);
    assert_eq!(back.font_size, 22.0);
    assert!(ColorTheme::parse("nonsense").is_none());
}

#[test]
fn a_real_process_streams_its_output_and_exit_code() {
    let mut terminal = terminal();
    let outcome = submit(&mut terminal, "echo aether-check");
    let Outcome::Run { command, confirm } = outcome else { panic!("echo did not reach the platform shell") };
    assert!(!confirm);
    terminal.run(&command).unwrap();
    let start = Instant::now();
    while terminal.busy() && start.elapsed() < Duration::from_secs(20) {
        terminal.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!terminal.busy());
    let text = output(&terminal);
    assert!(text.contains("aether-check"), "{text}");
    assert!(text.contains("[exit 0]"), "{text}");
    assert_eq!(terminal.active().last_exit, Some(0));
}

#[test]
fn a_running_process_can_be_stopped() {
    let mut terminal = terminal();
    #[cfg(windows)]
    let command = "ping -n 30 127.0.0.1";
    #[cfg(not(windows))]
    let command = "sleep 30";
    terminal.run(command).unwrap();
    std::thread::sleep(Duration::from_millis(120));
    assert!(terminal.busy());
    assert!(terminal.stop());
    let start = Instant::now();
    while terminal.busy() && start.elapsed() < Duration::from_secs(10) {
        terminal.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!terminal.busy());
    terminal.active_mut().push(Line { stream: Stream::Info, text: "done".into() });
    assert!(output(&terminal).contains("done"));
}

#[test]
fn a_tab_keeps_its_scrollback_bounded() {
    let mut terminal = terminal();
    for index in 0..2500 {
        terminal.active_mut().push(Line::out(&format!("line {index}")));
    }
    assert_eq!(terminal.active().lines.len(), 2000);
    terminal.active_mut().scroll_by(10);
    assert_eq!(terminal.active().scroll, 10);
    terminal.active_mut().scroll_by(-100);
    assert_eq!(terminal.active().scroll, 0);
}
