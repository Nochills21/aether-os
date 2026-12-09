//! Aether Terminal (Mission 34).
//!
//! A real command line inside the shell. Native Aether commands act on the
//! desktop through typed effects; anything else runs as a process through the
//! platform shell, with streamed stdout and stderr, a real exit code and a safe
//! stop. Every command is validated before it runs, and destructive commands
//! need a confirmation.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub const MAX_LINES: usize = 2000;
pub const MAX_INPUT: usize = 4096;
pub const MAX_OUTPUT_LINE: usize = 2000;
pub const LIST_LIMIT: usize = 200;
pub const LONG_RUNNING: Duration = Duration::from_secs(600);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stream {
    Out,
    Err,
    Info,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub stream: Stream,
    pub text: String,
}

impl Line {
    pub fn info(text: &str) -> Self {
        Self { stream: Stream::Info, text: text.to_string() }
    }
    pub fn out(text: &str) -> Self {
        Self { stream: Stream::Out, text: text.to_string() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CursorStyle {
    Block,
    Bar,
    Underline,
}

impl CursorStyle {
    pub const ALL: [CursorStyle; 3] = [CursorStyle::Block, CursorStyle::Bar, CursorStyle::Underline];
    pub fn label(self) -> &'static str {
        match self {
            CursorStyle::Block => "Block",
            CursorStyle::Bar => "Bar",
            CursorStyle::Underline => "Underline",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            CursorStyle::Block => "block",
            CursorStyle::Bar => "bar",
            CursorStyle::Underline => "underline",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.key() == value.trim().to_ascii_lowercase())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorTheme {
    Graphite,
    Paper,
    Copper,
    Mono,
}

impl ColorTheme {
    pub const ALL: [ColorTheme; 4] = [ColorTheme::Graphite, ColorTheme::Paper, ColorTheme::Copper, ColorTheme::Mono];
    pub fn label(self) -> &'static str {
        match self {
            ColorTheme::Graphite => "Graphite",
            ColorTheme::Paper => "Paper",
            ColorTheme::Copper => "Copper",
            ColorTheme::Mono => "Mono",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            ColorTheme::Graphite => "graphite",
            ColorTheme::Paper => "paper",
            ColorTheme::Copper => "copper",
            ColorTheme::Mono => "mono",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|theme| theme.key() == value.trim().to_ascii_lowercase())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Appearance {
    pub font_size: f32,
    pub cursor: CursorStyle,
    pub colors: ColorTheme,
    pub opacity: f32,
}

impl Default for Appearance {
    fn default() -> Self {
        Self { font_size: 13.0, cursor: CursorStyle::Block, colors: ColorTheme::Graphite, opacity: 1.0 }
    }
}

impl Appearance {
    pub fn set_font_size(&mut self, size: f32) -> bool {
        let next = size.clamp(10.0, 22.0);
        if (next - self.font_size).abs() < 0.01 {
            return false;
        }
        self.font_size = next;
        true
    }
    pub fn set_opacity(&mut self, value: f32) -> bool {
        let next = value.clamp(0.65, 1.0);
        if (next - self.opacity).abs() < 0.01 {
            return false;
        }
        self.opacity = next;
        true
    }
    pub fn render(&self) -> String {
        format!(
            "font-size = {}\ncursor = {}\ncolors = {}\nopacity = {}\n",
            self.font_size,
            self.cursor.key(),
            self.colors.key(),
            self.opacity
        )
    }
    pub fn parse(text: &str) -> Self {
        let mut appearance = Appearance::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "font-size" => {
                    if let Ok(size) = value.parse::<f32>() {
                        appearance.set_font_size(size);
                    }
                }
                "cursor" => {
                    if let Some(cursor) = CursorStyle::parse(value) {
                        appearance.cursor = cursor;
                    }
                }
                "colors" => {
                    if let Some(colors) = ColorTheme::parse(value) {
                        appearance.colors = colors;
                    }
                }
                "opacity" => {
                    if let Ok(value) = value.parse::<f32>() {
                        appearance.set_opacity(value);
                    }
                }
                _ => {}
            }
        }
        appearance
    }
}

/// A desktop action the shell applies. The terminal never reaches into the
/// shell's state directly, so a command cannot corrupt an unrelated surface.
#[derive(Clone, PartialEq, Debug)]
pub enum Effect {
    Open(String),
    Close(String),
    Theme(String),
    Settings(String),
    Workspace(WorkspaceCmd),
    Search(String),
    Clear,
}

#[derive(Clone, PartialEq, Debug)]
pub enum WorkspaceCmd {
    List,
    New(String),
    Rename(usize, String),
    Delete(usize),
    Switch(usize),
    Next,
    Prev,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    /// The terminal handled it and printed its own output.
    Done,
    Effect(Effect),
    /// Run this through the platform shell. `confirm` is true when the command
    /// can destroy data and needs a dialog first.
    Run { command: String, confirm: bool },
    /// Refused with a reason. Nothing ran.
    Refused(String),
}

pub struct Running {
    pub command: String,
    child: Child,
    rx: Receiver<Message>,
    pub started: Instant,
    pub killed: bool,
    pub warned: bool,
}

enum Message {
    Chunk(Stream, String),
    Exit(i32),
}

impl Running {
    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }
}

pub struct Tab {
    pub id: u64,
    pub title: String,
    pub cwd: PathBuf,
    pub lines: Vec<Line>,
    pub input: String,
    pub history: Vec<String>,
    /// Position while walking history with Up and Down; None means "editing".
    pub history_cursor: Option<usize>,
    pub aliases: BTreeMap<String, String>,
    pub running: Option<Running>,
    pub last_exit: Option<i32>,
    /// Lines scrolled up from the newest line.
    pub scroll: usize,
}

impl Tab {
    pub fn new(id: u64, cwd: PathBuf) -> Self {
        let mut tab = Self {
            id,
            title: "aether".into(),
            cwd,
            lines: Vec::new(),
            input: String::new(),
            history: Vec::new(),
            history_cursor: None,
            aliases: BTreeMap::new(),
            running: None,
            last_exit: None,
            scroll: 0,
        };
        tab.push(Line::info("Aether Terminal. Type `help` for commands."));
        tab
    }

    pub fn push(&mut self, line: Line) {
        self.lines.push(line);
        if self.lines.len() > MAX_LINES {
            let drop = self.lines.len() - MAX_LINES;
            self.lines.drain(0..drop);
        }
        self.scroll = 0;
    }

    fn push_text(&mut self, stream: Stream, text: &str) {
        for part in text.split('\n') {
            let part = part.trim_end_matches('\r');
            if part.chars().count() > MAX_OUTPUT_LINE {
                let clipped: String = part.chars().take(MAX_OUTPUT_LINE).collect();
                self.push(Line { stream, text: format!("{clipped} [line clipped]") });
            } else if !part.is_empty() {
                self.push(Line { stream, text: part.to_string() });
            }
        }
    }

    pub fn prompt(&self) -> String {
        let short = short_path(&self.cwd);
        format!("{short} >")
    }

    pub fn scroll_by(&mut self, lines: i32) {
        let max = self.lines.len().saturating_sub(1);
        let next = self.scroll as i32 + lines;
        self.scroll = next.clamp(0, max as i32) as usize;
    }
}

fn short_path(path: &Path) -> String {
    let text = path.display().to_string();
    let home = home_dir();
    if let Some(home) = home {
        if let Ok(rest) = path.strip_prefix(&home) {
            if rest.as_os_str().is_empty() {
                return "~".into();
            }
            return format!("~/{}", rest.display());
        }
    }
    if text.chars().count() > 40 {
        let tail: String = text.chars().skip(text.chars().count() - 37).collect();
        return format!("...{tail}");
    }
    text
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

pub struct Terminal {
    pub tabs: Vec<Tab>,
    pub active: usize,
    next_id: u64,
    pub appearance: Appearance,
    /// Command waiting for a confirmation dialog.
    pub confirm: Option<String>,
    /// Set when the surface opens, so the input line takes the keyboard once.
    pub focus_requested: bool,
    pub notice: Option<String>,
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new(std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
    }
}

impl Terminal {
    pub fn new(cwd: PathBuf) -> Self {
        let mut terminal = Self { tabs: Vec::new(), active: 0, next_id: 2, appearance: Appearance::default(), confirm: None, focus_requested: true, notice: None };
        terminal.tabs.push(Tab::new(1, cwd));
        terminal
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active.min(self.tabs.len() - 1)]
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        let index = self.active.min(self.tabs.len() - 1);
        &mut self.tabs[index]
    }

    pub fn new_tab(&mut self) -> usize {
        let cwd = self.active().cwd.clone();
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab::new(id, cwd));
        self.active = self.tabs.len() - 1;
        self.active
    }

    pub fn close_tab(&mut self, index: usize) -> bool {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return false;
        }
        if let Some(running) = self.tabs[index].running.as_mut() {
            let _ = running.child.kill();
        }
        self.tabs.remove(index);
        self.active = self.active.min(self.tabs.len() - 1);
        true
    }

    pub fn next_tab(&mut self) {
        self.active = (self.active + 1) % self.tabs.len();
    }

    pub fn stop(&mut self) -> bool {
        let tab = self.active_mut();
        match tab.running.as_mut() {
            Some(running) => {
                running.killed = true;
                let ok = running.child.kill().is_ok();
                tab.push(Line::info("Stop requested. The process tree is ended by the system."));
                ok
            }
            None => false,
        }
    }

    /// Drain streamed output and exit codes. Called every frame while the
    /// terminal is open.
    pub fn poll(&mut self) {
        for tab in self.tabs.iter_mut() {
            let Some(mut running) = tab.running.take() else { continue };
            let mut done: Option<i32> = None;
            loop {
                match running.rx.try_recv() {
                    Ok(Message::Chunk(stream, text)) => {
                        for part in text.lines() {
                            if part.chars().count() > MAX_OUTPUT_LINE {
                                let clipped: String = part.chars().take(MAX_OUTPUT_LINE).collect();
                                tab.lines.push(Line { stream, text: format!("{clipped} [line clipped]") });
                            } else {
                                tab.lines.push(Line { stream, text: part.trim_end_matches('\r').to_string() });
                            }
                        }
                        if tab.lines.len() > MAX_LINES {
                            let drop = tab.lines.len() - MAX_LINES;
                            tab.lines.drain(0..drop);
                        }
                        tab.scroll = 0;
                    }
                    Ok(Message::Exit(code)) => done = Some(code),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            }
            if done.is_none() {
                match running.child.try_wait() {
                    Ok(Some(status)) => done = Some(status.code().unwrap_or(-1)),
                    Ok(None) => {}
                    Err(error) => {
                        tab.push(Line { stream: Stream::Err, text: format!("wait failed: {error}") });
                        done = Some(-1);
                    }
                }
            }
            if done.is_none() && running.elapsed() > LONG_RUNNING && !running.warned {
                running.warned = true;
                tab.push(Line::info("This command has run for 10 minutes. Use Ctrl+C or `kill` to stop it."));
            }
            match done {
                Some(code) => {
                    let elapsed = running.elapsed();
                    tab.last_exit = Some(code);
                    if running.killed {
                        tab.push(Line::info(&format!("{}: stopped after {:.1}s", running.command, elapsed.as_secs_f32())));
                    } else {
                        let stream = if code == 0 { Stream::Info } else { Stream::Err };
                        tab.push(Line { stream, text: format!("[exit {code}] in {:.1}s", elapsed.as_secs_f32()) });
                    }
                }
                None => tab.running = Some(running),
            }
        }
    }

    /// True while any tab has a live process, so the shell keeps repainting.
    pub fn busy(&self) -> bool {
        self.tabs.iter().any(|tab| tab.running.is_some())
    }

    pub fn submit(&mut self) -> Outcome {
        let raw = self.active().input.trim().to_string();
        let tab = self.active_mut();
        tab.history_cursor = None;
        if raw.is_empty() {
            return Outcome::Done;
        }
        tab.input.clear();
        tab.history.retain(|value| value != &raw);
        tab.history.insert(0, raw.clone());
        tab.history.truncate(100);
        if raw.chars().count() > MAX_INPUT {
            let message = format!("The line is longer than {MAX_INPUT} characters.");
            tab.push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        }
        let line = format!("{} {}", tab.prompt(), raw);
        tab.push(Line::info(&line));
        if tab.running.is_some() {
            let message = "A command is already running in this tab. Stop it first or open a new tab.";
            tab.push(Line { stream: Stream::Err, text: message.into() });
            return Outcome::Refused(message.into());
        }
        let hinted = self.expand_alias(&raw);
        self.dispatch(&hinted)
    }

    pub fn expand_alias(&self, input: &str) -> String {
        let Ok(tokens) = tokenize(input) else { return input.to_string() };
        let Some(first) = tokens.first() else { return input.to_string() };
        let Some(target) = self.active().aliases.get(first) else { return input.to_string() };
        let rest = tokens[1..].join(" ");
        if rest.is_empty() {
            target.clone()
        } else {
            format!("{target} {rest}")
        }
    }

    fn dispatch(&mut self, input: &str) -> Outcome {
        let tokens = match tokenize(input) {
            Ok(tokens) if !tokens.is_empty() => tokens,
            Ok(_) => return Outcome::Done,
            Err(error) => {
                self.active_mut().push(Line { stream: Stream::Err, text: error.clone() });
                return Outcome::Refused(error);
            }
        };
        let name = tokens[0].as_str();
        match name {
            "help" => {
                self.help(tokens.get(1).map(String::as_str));
                Outcome::Done
            }
            "clear" => {
                self.active_mut().lines.clear();
                Outcome::Effect(Effect::Clear)
            }
            "open" => self.command_open(&tokens),
            "close" => self.command_close(&tokens),
            "theme" => {
                let value = tokens.get(1).map(|value| value.as_str()).unwrap_or("").to_string();
                if !value.is_empty() && !matches!(value.as_str(), "dark" | "light" | "toggle" | "next") {
                    let message = "theme takes dark, light, toggle or next.".to_string();
                    self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                    return Outcome::Refused(message);
                }
                self.reply("Theme changed.");
                Outcome::Effect(Effect::Theme(value))
            }
            "settings" => {
                let section = tokens.get(1).cloned().unwrap_or_default();
                self.reply(if section.is_empty() { "Opening Settings." } else { "Opening Settings." });
                Outcome::Effect(Effect::Settings(section))
            }
            "workspace" | "desktop" => self.command_workspace(&tokens),
            "search" => {
                let query = tokens[1..].join(" ");
                if query.trim().is_empty() {
                    let message = "usage: search <text>".to_string();
                    self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                    return Outcome::Refused(message);
                }
                self.reply(&format!("Searching for {query}."));
                Outcome::Effect(Effect::Search(query))
            }
            "history" => {
                if tokens.get(1).map(String::as_str) == Some("clear") {
                    self.active_mut().history.clear();
                    self.reply("Command history cleared for this tab.");
                } else {
                    let entries: Vec<String> = self.active().history.iter().take(60).enumerate().map(|(index, entry)| format!("{:>3}  {entry}", index + 1)).collect();
                    if entries.is_empty() {
                        self.reply("No commands yet.");
                    } else {
                        for entry in entries {
                            self.active_mut().push(Line::out(&entry));
                        }
                    }
                }
                Outcome::Done
            }
            "version" => {
                let text = format!(
                    "AetherOS shell {} — terminal {}\nHost: {} {}\nRust target: {}",
                    env!("CARGO_PKG_VERSION"),
                    "1.0",
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    std::env::consts::ARCH
                );
                for line in text.lines() {
                    self.active_mut().push(Line::out(line));
                }
                Outcome::Done
            }
            "pwd" => {
                let path = self.active().cwd.display().to_string();
                self.active_mut().push(Line::out(&path));
                Outcome::Done
            }
            "cd" => self.command_cd(&tokens),
            "ls" | "dir" => self.command_ls(&tokens),
            "alias" => self.command_alias(&tokens),
            "unalias" => {
                let Some(name) = tokens.get(1) else {
                    let message = "usage: unalias <name>".to_string();
                    self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                    return Outcome::Refused(message);
                };
                let removed = self.active_mut().aliases.remove(name).is_some();
                self.reply(if removed { "Alias removed." } else { "No such alias." });
                Outcome::Done
            }
            "tabs" => {
                let listing: Vec<String> = self.tabs.iter().enumerate().map(|(index, tab)| format!("{}{}  {}", if index == self.active { "*" } else { " " }, tab.id, short_path(&tab.cwd))).collect();
                for line in listing {
                    self.active_mut().push(Line::out(&line));
                }
                Outcome::Done
            }
            "new" => {
                self.new_tab();
                let index = self.active + 1;
                self.reply(&format!("Tab {index} opened."));
                Outcome::Done
            }
            "kill" | "stop" => {
                if !self.stop() {
                    self.reply("Nothing is running in this tab.");
                }
                Outcome::Done
            }
            _ => self.command_platform(input),
        }
    }

    fn command_open(&mut self, tokens: &[String]) -> Outcome {
        let Some(app) = tokens.get(1) else {
            let message = "usage: open <app|path>".to_string();
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        };
        if app.contains('\0') || app.chars().any(|c| c.is_control()) {
            let message = "That application name is not valid.".to_string();
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        }
        let target = app.trim().to_ascii_lowercase();
        let known = ["files", "settings", "monitor", "assistant", "store", "recovery", "hardware", "power", "connect", "network", "display", "dev", "gaming", "browser", "spaces", "skills", "organization", "builder", "terminal", "activity"];
        if !known.contains(&target.as_str()) {
            // A path opens in Files, which is the only surface that browses the disk.
            let path = match self.resolve(app) {
                Ok(path) => path,
                Err(error) => {
                    let message = format!("{error}. Known apps: {}", known.join(", "));
                    self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                    return Outcome::Refused(message);
                }
            };
            if !path.exists() {
                let message = format!("{app} is not an application this shell knows, and no such path exists.");
                self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                return Outcome::Refused(message);
            }
            self.reply(&format!("Opening {} in Files.", path.display()));
            return Outcome::Effect(Effect::Open(format!("files:{}", path.display())));
        }
        self.reply(&format!("Opening {target}."));
        Outcome::Effect(Effect::Open(target))
    }

    fn command_close(&mut self, tokens: &[String]) -> Outcome {
        let Some(app) = tokens.get(1) else {
            let message = "usage: close <app>".to_string();
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        };
        self.reply(&format!("Closing {}.", app.to_ascii_lowercase()));
        Outcome::Effect(Effect::Close(app.to_ascii_lowercase()))
    }

    fn command_workspace(&mut self, tokens: &[String]) -> Outcome {
        let action = tokens.get(1).map(|value| value.to_ascii_lowercase()).unwrap_or_default();
        let parse_index = |terminal: &mut Self, raw: Option<&String>| -> Result<usize, Outcome> {
            let Some(raw) = raw else {
                let message = "usage: workspace <list|new|rename|delete|switch|next|prev>".to_string();
                terminal.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                return Err(Outcome::Refused(message));
            };
            match raw.parse::<usize>() {
                Ok(value) if value >= 1 && value <= 8 => Ok(value),
                _ => {
                    let message = "A desktop number runs from 1 to 8.".to_string();
                    terminal.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                    Err(Outcome::Refused(message))
                }
            }
        };
        let effect = match action.as_str() {
            "" | "list" => WorkspaceCmd::List,
            "next" => WorkspaceCmd::Next,
            "prev" | "previous" => WorkspaceCmd::Prev,
            "switch" | "go" => match parse_index(self, tokens.get(2)) {
                Ok(index) => WorkspaceCmd::Switch(index),
                Err(outcome) => return outcome,
            },
            "new" => {
                let name = tokens[2..].join(" ");
                if name.trim().is_empty() {
                    let message = "usage: workspace new <name>".to_string();
                    self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                    return Outcome::Refused(message);
                }
                WorkspaceCmd::New(name)
            }
            "delete" => match parse_index(self, tokens.get(2)) {
                Ok(index) => WorkspaceCmd::Delete(index),
                Err(outcome) => return outcome,
            },
            "rename" => {
                let index = match parse_index(self, tokens.get(2)) {
                    Ok(index) => index,
                    Err(outcome) => return outcome,
                };
                let name = tokens[3..].join(" ");
                if name.trim().is_empty() {
                    let message = "usage: workspace rename <number> <name>".to_string();
                    self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                    return Outcome::Refused(message);
                }
                WorkspaceCmd::Rename(index, name)
            }
            other => {
                let message = format!("workspace does not take \"{other}\". Use list, new, rename, delete, switch, next or prev.");
                self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                return Outcome::Refused(message);
            }
        };
        self.reply("Workspace request sent.");
        Outcome::Effect(Effect::Workspace(effect))
    }

    fn command_cd(&mut self, tokens: &[String]) -> Outcome {
        let target = tokens.get(1).map(|value| value.as_str()).unwrap_or("~");
        let path = match self.resolve(target) {
            Ok(path) => path,
            Err(error) => {
                self.active_mut().push(Line { stream: Stream::Err, text: error.clone() });
                return Outcome::Refused(error);
            }
        };
        if !path.is_dir() {
            let message = format!("{} is not a folder.", path.display());
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        }
        let tab = self.active_mut();
        tab.cwd = path.clone();
        tab.title = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| "aether".into());
        self.reply(&format!("Now in {}.", short_path(&path)));
        Outcome::Done
    }

    fn command_ls(&mut self, tokens: &[String]) -> Outcome {
        let target = tokens.get(1).map(|value| value.as_str()).unwrap_or(".");
        let path = match self.resolve(target) {
            Ok(path) => path,
            Err(error) => {
                self.active_mut().push(Line { stream: Stream::Err, text: error.clone() });
                return Outcome::Refused(error);
            }
        };
        let entries = match std::fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(error) => {
                let message = format!("{}: {error}", path.display());
                self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
                return Outcome::Refused(message);
            }
        };
        let mut rows: Vec<(String, bool, u64)> = entries
            .flatten()
            .map(|entry| {
                let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
                let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
                (entry.file_name().to_string_lossy().to_string(), is_dir, size)
            })
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        let hidden = rows.iter().filter(|row| row.0.starts_with('.')).count();
        rows.retain(|row| !row.0.starts_with('.'));
        let total = rows.len();
        rows.truncate(LIST_LIMIT);
        if rows.is_empty() {
            self.reply("This folder is empty.");
            return Outcome::Done;
        }
        let mut out = String::new();
        for (name, is_dir, size) in &rows {
            let prefix = if *is_dir { "d" } else { "-" };
            let display = if *is_dir { format!("{name}/") } else { name.clone() };
            out.push_str(&format!("{prefix} {:>10}  {display}\n", human_size(*size)));
        }
        let mut footer = format!("{total} entries");
        if total > LIST_LIMIT {
            footer.push_str(&format!(" (showing {LIST_LIMIT})"));
        }
        if hidden > 0 {
            footer.push_str(&format!(" · {hidden} hidden"));
        }
        let tab = self.active_mut();
        tab.push_text(Stream::Out, &out);
        tab.push(Line::info(&footer));
        Outcome::Done
    }

    fn command_alias(&mut self, tokens: &[String]) -> Outcome {
        if tokens.len() == 1 {
            let entries: Vec<String> = self.active().aliases.iter().map(|(name, value)| format!("{name}={value}")).collect();
            if entries.is_empty() {
                self.reply("No aliases. Add one with: alias ll=ls");
            } else {
                for entry in entries {
                    self.active_mut().push(Line::out(&entry));
                }
            }
            return Outcome::Done;
        }
        let spec = tokens[1..].join(" ");
        let Some((name, value)) = spec.split_once('=') else {
            let message = "usage: alias name=command (no spaces around =)".to_string();
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        };
        let name = name.trim();
        let value = value.trim();
        if name.is_empty() || value.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            let message = "An alias name uses letters, digits, - or _.".to_string();
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        }
        if NATIVES.iter().any(|native| native.name == name) {
            let message = format!("\"{name}\" is a built-in command and cannot be replaced.");
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        }
        self.active_mut().aliases.insert(name.to_string(), value.to_string());
        self.reply(&format!("Alias {name} saved for this tab."));
        Outcome::Done
    }

    fn command_platform(&mut self, input: &str) -> Outcome {
        let lowered = input.trim().to_ascii_lowercase();
        if leaks_environment(&lowered) {
            let message = "Refused: this command would print the whole environment, which can contain secrets. Use `version` for the shell's own details.".to_string();
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        }
        if input.chars().any(|c| c == '\0' || (c.is_control() && c != '\t')) {
            let message = "Refused: the command holds a control character.".to_string();
            self.active_mut().push(Line { stream: Stream::Err, text: message.clone() });
            return Outcome::Refused(message);
        }
        let confirm = needs_confirm(&lowered);
        if confirm {
            self.confirm = Some(input.to_string());
            self.reply("This command can destroy data. Confirm it in the dialog to run it.");
        }
        Outcome::Run { command: input.to_string(), confirm }
    }

    /// Start a process. The caller runs this only after any confirmation.
    pub fn run(&mut self, command: &str) -> Result<(), String> {
        if self.active().running.is_some() {
            return Err("A command is already running in this tab.".into());
        }
        let cwd = self.active().cwd.clone();
        let cwd = if cwd.is_dir() { cwd } else { home_dir().unwrap_or_else(|| PathBuf::from(".")) };
        let mut process = platform_command(command);
        process.current_dir(&cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = process.spawn().map_err(|error| format!("could not start the command: {error}"))?;
        let (tx, rx) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            let tx = tx.clone();
            std::thread::spawn(move || stream_reader(stdout, tx, Stream::Out));
        }
        if let Some(stderr) = child.stderr.take() {
            let tx = tx.clone();
            std::thread::spawn(move || stream_reader(stderr, tx, Stream::Err));
        }
        self.confirm = None;
        let tab = self.active_mut();
        tab.push(Line { stream: Stream::Info, text: format!("$ {command}") });
        tab.running = Some(Running { command: command.to_string(), child, rx, started: Instant::now(), killed: false, warned: false });
        Ok(())
    }

    pub fn cancel_confirm(&mut self) {
        self.confirm = None;
        self.reply("Command cancelled. Nothing ran.");
    }

    pub fn help(&mut self, topic: Option<&str>) {
        if let Some(topic) = topic {
            if let Some(native) = NATIVES.iter().find(|native| native.name == topic) {
                let text = format!("{}\nusage: {}\n{}", native.name, native.usage, native.help);
                for line in text.lines() {
                    self.active_mut().push(Line::out(line));
                }
            } else {
                self.reply(&format!("No built-in command named {topic}."));
            }
            return;
        }
        let mut text = String::from("Aether Terminal commands\n\n");
        for category in ["Shell", "Desktop", "Workspace", "Files"] {
            text.push_str(&format!("{category}\n"));
            for native in NATIVES.iter().filter(|native| native.category == category) {
                text.push_str(&format!("  {:<28} {}\n", native.usage, native.help));
            }
            text.push('\n');
        }
        text.push_str("Any other line runs as a command through the system shell. Ctrl+C stops a running command.\n");
        let tab = self.active_mut();
        tab.push_text(Stream::Info, &text);
    }

    fn reply(&mut self, text: &str) {
        self.active_mut().push(Line::info(text));
    }

    pub fn resolve(&self, raw: &str) -> Result<PathBuf, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err("A path is required.".into());
        }
        if raw.len() > 4096 || raw.chars().any(|c| c == '\0' || c.is_control()) {
            return Err("That path is not valid.".into());
        }
        if raw == "~" {
            return home_dir().ok_or_else(|| "No home folder is set for this session.".to_string());
        }
        if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
            let home = home_dir().ok_or_else(|| "No home folder is set for this session.".to_string())?;
            return Ok(home.join(rest));
        }
        let path = Path::new(raw);
        if path.is_absolute() {
            Ok(path.to_path_buf())
        } else {
            Ok(self.active().cwd.join(path))
        }
    }

    /// Command completion over built-ins, aliases, files in the working folder
    /// and earlier commands. Only the last token completes.
    pub fn complete(&self, input: &str) -> Vec<String> {
        let tokens = tokenize(input).unwrap_or_default();
        let last = tokens.last().cloned().unwrap_or_default();
        let prefix = if input.ends_with(' ') { String::new() } else { last.clone() };
        let mut out: Vec<String> = Vec::new();
        if tokens.len() <= 1 && !input.ends_with(' ') {
            for native in NATIVES.iter() {
                if native.name.starts_with(&prefix) {
                    out.push(native.name.to_string());
                }
            }
            for alias in self.active().aliases.keys() {
                if alias.starts_with(&prefix) {
                    out.push(alias.clone());
                }
            }
        } else {
            let path = self.active().cwd.join(&prefix);
            let (dir, stem) = if prefix.ends_with('/') || prefix.ends_with('\\') {
                (path.clone(), String::new())
            } else {
                (path.parent().map(Path::to_path_buf).unwrap_or_else(|| self.active().cwd.clone()), path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default())
            };
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with(&stem) && !name.starts_with('.') {
                        out.push(name);
                    }
                }
            }
        }
        for entry in self.active().history.iter() {
            if entry.starts_with(&prefix) && !out.iter().any(|value| value == entry) {
                out.push(entry.clone());
            }
        }
        out.sort();
        out.truncate(8);
        out
    }

    /// Replace the last token with a completion and add a trailing space.
    pub fn apply_completion(&mut self, value: &str) {
        let input = self.active().input.clone();
        let head = if let Some(space) = input.trim_end().rfind(|c: char| c == ' ' || c == '\t') {
            &input[..=space]
        } else {
            ""
        };
        let tab = self.active_mut();
        tab.input = format!("{head}{value}");
        if !value.contains('/') && !value.contains('\\') {
            tab.input.push(' ');
        }
        tab.history_cursor = None;
    }

    pub fn history_up(&mut self) {
        let tab = self.active_mut();
        if tab.history.is_empty() {
            return;
        }
        let next = match tab.history_cursor {
            None => 0,
            Some(index) => (index + 1).min(tab.history.len() - 1),
        };
        tab.history_cursor = Some(next);
        tab.input = tab.history[next].clone();
    }

    pub fn history_down(&mut self) {
        let tab = self.active_mut();
        match tab.history_cursor {
            None => {}
            Some(0) => {
                tab.history_cursor = None;
                tab.input.clear();
            }
            Some(index) => {
                let next = index - 1;
                tab.history_cursor = Some(next);
                tab.input = tab.history[next].clone();
            }
        }
    }
}

fn stream_reader(mut reader: impl Read + Send, tx: mpsc::Sender<Message>, stream: Stream) {
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                let text = String::from_utf8_lossy(&buffer[..count]).to_string();
                if tx.send(Message::Chunk(stream, text)).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

fn platform_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut process = Command::new("cmd");
        process.arg("/C").arg(command);
        process
    }
    #[cfg(not(windows))]
    {
        let mut process = Command::new("/bin/sh");
        process.arg("-c").arg(command);
        process
    }
}

/// Split a line into tokens with single or double quotes. No globbing, no
/// variable expansion, no command substitution: the tokenizer never interprets
/// anything except the quotes, so a name that looks like code stays a name.
pub fn tokenize(line: &str) -> Result<Vec<String>, String> {
    if line.chars().count() > MAX_INPUT {
        return Err(format!("The line is longer than {MAX_INPUT} characters."));
    }
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut started = false;
    for c in line.chars() {
        if escaped {
            current.push(c);
            escaped = false;
            started = true;
            continue;
        }
        match c {
            '\\' if quote != Some('\'') => {
                escaped = true;
                started = true;
            }
            '\'' | '"' => {
                if quote == Some(c) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(c);
                } else {
                    current.push(c);
                }
                started = true;
            }
            c if c.is_whitespace() && quote.is_none() => {
                if started {
                    tokens.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c if c.is_control() => return Err("The line holds a control character.".into()),
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if quote.is_some() {
        return Err("A quote is not closed.".into());
    }
    if escaped {
        return Err("The line ends with a lone backslash.".into());
    }
    if started {
        tokens.push(current);
    }
    Ok(tokens)
}

/// Commands that can remove data. They need a dialog before they run.
pub fn needs_confirm(command: &str) -> bool {
    let lowered = command.to_ascii_lowercase();
    let patterns = [
        "rm -rf", "rm -fr", "rm -r", "rmdir /s", "rd /s", "del /f", "del /q", "format ", "mkfs", "dd if=", "dd of=", "shred ", "wipefs", ":(){", "chmod -r 777 /", "truncate -s 0", "diskpart", "bcdedit", "> /dev/sd",
    ];
    patterns.iter().any(|pattern| lowered.contains(pattern))
}

/// A command that would dump the environment is refused, because environment
/// variables regularly hold tokens and passwords.
fn leaks_environment(lowered: &str) -> bool {
    let trimmed = lowered.trim();
    matches!(trimmed, "env" | "printenv" | "set" | "export" | "declare -x" | "cat /proc/self/environ" | "cat /proc/1/environ")
        || trimmed.starts_with("printenv ")
        || trimmed.starts_with("env ")
        || trimmed.contains("/proc/self/environ")
        || trimmed.contains("/proc/1/environ")
}

fn human_size(bytes: u64) -> String {
    match bytes {
        0..=999 => format!("{bytes} B"),
        1_000..=999_999 => format!("{:.1} kB", bytes as f64 / 1_000.0),
        1_000_000..=999_999_999 => format!("{:.1} MB", bytes as f64 / 1_000_000.0),
        _ => format!("{:.1} GB", bytes as f64 / 1_000_000_000.0),
    }
}

pub struct Native {
    pub name: &'static str,
    pub usage: &'static str,
    pub help: &'static str,
    pub category: &'static str,
}

pub const NATIVES: [Native; 18] = [
    Native { name: "help", usage: "help [command]", help: "List the built-in commands, or explain one.", category: "Shell" },
    Native { name: "clear", usage: "clear", help: "Clear this tab's scrollback.", category: "Shell" },
    Native { name: "history", usage: "history [clear]", help: "Show or clear this tab's command history.", category: "Shell" },
    Native { name: "alias", usage: "alias [name=command]", help: "List aliases, or save one for this tab.", category: "Shell" },
    Native { name: "unalias", usage: "unalias <name>", help: "Remove one alias from this tab.", category: "Shell" },
    Native { name: "version", usage: "version", help: "Show the AetherOS version and host target.", category: "Shell" },
    Native { name: "open", usage: "open <app|path>", help: "Open a shell application, or a path in Files.", category: "Desktop" },
    Native { name: "close", usage: "close <app>", help: "Close a shell application window.", category: "Desktop" },
    Native { name: "theme", usage: "theme [dark|light|toggle|next]", help: "Inspect or change the desktop theme.", category: "Desktop" },
    Native { name: "settings", usage: "settings [section]", help: "Open Settings, optionally on a section.", category: "Desktop" },
    Native { name: "search", usage: "search <text>", help: "Search applications, settings, files and commands.", category: "Desktop" },
    Native { name: "workspace", usage: "workspace <list|new|rename|delete|switch|next|prev>", help: "Manage virtual desktops. `desktop` is an alias.", category: "Workspace" },
    Native { name: "tabs", usage: "tabs", help: "List the open terminal tabs.", category: "Shell" },
    Native { name: "new", usage: "new", help: "Open a new terminal tab in the same folder.", category: "Shell" },
    Native { name: "kill", usage: "kill", help: "Stop the command running in this tab.", category: "Shell" },
    Native { name: "ls", usage: "ls [path]", help: "List a folder. `dir` is an alias.", category: "Files" },
    Native { name: "pwd", usage: "pwd", help: "Print the working folder.", category: "Files" },
    Native { name: "cd", usage: "cd [path]", help: "Change the working folder. `cd` alone goes home.", category: "Files" },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizer_keeps_quoted_names_whole() {
        assert_eq!(tokenize("open \"My Files\"").unwrap(), vec!["open", "My Files"]);
        assert_eq!(tokenize("cd 'a b'").unwrap(), vec!["cd", "a b"]);
        assert!(tokenize("open \"unclosed").is_err());
        assert!(tokenize("cd ~/a\\ b").unwrap()[1] == "~/a b");
    }

    #[test]
    fn destructive_commands_need_confirmation() {
        assert!(needs_confirm("rm -rf build"));
        assert!(needs_confirm("dd if=x of=/dev/sda"));
        assert!(!needs_confirm("ls -l"));
        assert!(!needs_confirm("cargo build"));
    }

    #[test]
    fn environment_dumps_are_refused() {
        let mut terminal = Terminal::new(std::env::temp_dir());
        terminal.active_mut().input = "env".into();
        let outcome = terminal.submit();
        assert!(matches!(outcome, Outcome::Refused(_)));
    }

    #[test]
    fn native_commands_reach_the_desktop() {
        let mut terminal = Terminal::new(std::env::temp_dir());
        terminal.active_mut().input = "theme light".into();
        assert_eq!(terminal.submit(), Outcome::Effect(Effect::Theme("light".into())));
        terminal.active_mut().input = "workspace switch 2".into();
        assert_eq!(terminal.submit(), Outcome::Effect(Effect::Workspace(WorkspaceCmd::Switch(2))));
        terminal.active_mut().input = "workspace switch 9".into();
        assert!(matches!(terminal.submit(), Outcome::Refused(_)));
    }

    #[test]
    fn history_walks_both_ways() {
        let mut terminal = Terminal::new(std::env::temp_dir());
        terminal.active_mut().input = "help".into();
        terminal.submit();
        terminal.active_mut().input = "pwd".into();
        terminal.submit();
        terminal.history_up();
        assert_eq!(terminal.active().input, "pwd");
        terminal.history_up();
        assert_eq!(terminal.active().input, "help");
        terminal.history_down();
        assert_eq!(terminal.active().input, "pwd");
    }

    #[test]
    fn aliases_expand_for_this_tab_only() {
        let mut terminal = Terminal::new(std::env::temp_dir());
        terminal.active_mut().input = "alias ll=ls".into();
        terminal.submit();
        assert_eq!(terminal.expand_alias("ll -l"), "ls -l");
        terminal.new_tab();
        assert_eq!(terminal.expand_alias("ll -l"), "ll -l");
    }

    #[test]
    fn process_output_streams_and_exits() {
        let mut terminal = Terminal::new(std::env::temp_dir());
        terminal.active_mut().input = "echo aether-check".into();
        let outcome = terminal.submit();
        if let Outcome::Run { command, .. } = outcome {
            terminal.run(&command).unwrap();
            let start = Instant::now();
            while terminal.busy() && start.elapsed() < Duration::from_secs(20) {
                terminal.poll();
                std::thread::sleep(Duration::from_millis(20));
            }
            let lines: String = terminal.active().lines.iter().map(|line| line.text.clone()).collect::<Vec<_>>().join("\n");
            assert!(lines.contains("aether-check"), "{lines}");
            assert!(terminal.active().lines.iter().any(|line| line.text.starts_with("[exit 0]")), "{lines}");
        } else {
            panic!("echo was not sent to the platform shell");
        }
    }
}
