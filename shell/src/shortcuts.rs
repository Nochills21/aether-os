//! Global shortcut manager (Mission 26).
//!
//! One registry owns every keyboard chord the shell understands. It gives the
//! panel, the palette, the workspace switcher and the terminal one source of
//! truth, so a chord cannot fire two actions and a person can rebind without a
//! rebuild. Bindings are plain text, so a saved file is readable and a bad line
//! is skipped instead of taking the desktop down.

use std::path::Path;

/// Where a chord is allowed to fire. A global chord works on the whole
/// desktop; an application chord only works while that application has focus,
/// which is how Ctrl+C can mean "copy" in one app and "cancel" in another.
#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Scope {
    Global,
    App(App),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum App {
    Terminal,
    Files,
    Browser,
    Assistant,
}

impl App {
    pub fn key(self) -> &'static str {
        match self {
            App::Terminal => "terminal",
            App::Files => "files",
            App::Browser => "browser",
            App::Assistant => "assistant",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            App::Terminal => "Terminal",
            App::Files => "Files",
            App::Browser => "Zen-Lite",
            App::Assistant => "Aether AI",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "terminal" => App::Terminal,
            "files" => App::Files,
            "browser" | "zen-lite" => App::Browser,
            "assistant" | "aether" => App::Assistant,
            _ => return None,
        })
    }
}

impl Scope {
    pub fn text(self) -> String {
        match self {
            Scope::Global => "global".into(),
            Scope::App(app) => app.key().to_string(),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Scope::Global => "Desktop",
            Scope::App(app) => app.label(),
        }
    }
    /// Global chords and chords in the same application overlap.
    pub fn overlaps(self, other: Scope) -> bool {
        self == Scope::Global || other == Scope::Global || self == other
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Category {
    Desktop,
    Windows,
    Workspaces,
    System,
    Terminal,
    Assistant,
    Files,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Desktop,
        Category::Windows,
        Category::Workspaces,
        Category::System,
        Category::Terminal,
        Category::Assistant,
        Category::Files,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Category::Desktop => "Desktop",
            Category::Windows => "Windows",
            Category::Workspaces => "Workspaces",
            Category::System => "System",
            Category::Terminal => "Terminal",
            Category::Assistant => "Aether AI",
            Category::Files => "Files",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Category::Desktop => "desktop",
            Category::Windows => "windows",
            Category::Workspaces => "workspaces",
            Category::System => "system",
            Category::Terminal => "terminal",
            Category::Assistant => "assistant",
            Category::Files => "files",
        }
    }
}

/// A parsed chord. `primary` is Ctrl on this desktop and Cmd/Super elsewhere;
/// the shell treats all three names as one modifier so a saved file moves
/// between systems.
#[derive(Clone, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub struct Chord {
    pub primary: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

impl Chord {
    pub fn parse(value: &str) -> Result<Self, String> {
        let text = value.trim();
        if text.is_empty() {
            return Err("A shortcut needs at least one key.".into());
        }
        let parts: Vec<&str> = text.split('+').map(|part| part.trim()).collect();
        let mut chord = Chord { primary: false, alt: false, shift: false, key: String::new() };
        for (index, part) in parts.iter().enumerate() {
            if part.is_empty() {
                return Err(format!("\"{text}\" has an empty key."));
            }
            let lower = part.to_ascii_lowercase();
            let is_last = index + 1 == parts.len();
            match lower.as_str() {
                "ctrl" | "control" | "cmd" | "command" | "super" | "meta" | "win" => {
                    if is_last {
                        return Err(format!("\"{text}\" ends with a modifier and no key."));
                    }
                    chord.primary = true;
                }
                "alt" | "option" | "opt" => {
                    if is_last {
                        return Err(format!("\"{text}\" ends with a modifier and no key."));
                    }
                    chord.alt = true;
                }
                "shift" => {
                    if is_last {
                        return Err(format!("\"{text}\" ends with a modifier and no key."));
                    }
                    chord.shift = true;
                }
                _ => {
                    if chord.key.is_empty() {
                        chord.key = normalise_key(part)?;
                    } else {
                        return Err(format!("\"{text}\" has more than one key."));
                    }
                }
            }
        }
        if chord.key.is_empty() {
            return Err(format!("\"{text}\" has no key."));
        }
        Ok(chord)
    }

    pub fn text(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.primary {
            parts.push("Ctrl".into());
        }
        if self.alt {
            parts.push("Alt".into());
        }
        if self.shift {
            parts.push("Shift".into());
        }
        parts.push(display_key(&self.key));
        parts.join("+")
    }

    pub fn modifier(&self) -> bool {
        self.primary || self.alt || self.shift
    }
}

fn normalise_key(raw: &str) -> Result<String, String> {
    let lower = raw.trim().to_ascii_lowercase().replace(' ', "");
    let key = match lower.as_str() {
        "return" | "enter" => "enter",
        "esc" | "escape" => "escape",
        "space" | "spacebar" => "space",
        "tab" => "tab",
        "backspace" => "backspace",
        "delete" | "del" => "delete",
        "insert" => "insert",
        "home" => "home",
        "end" => "end",
        "pageup" | "pgup" => "pageup",
        "pagedown" | "pgdn" => "pagedown",
        "up" | "arrowup" => "up",
        "down" | "arrowdown" => "down",
        "left" | "arrowleft" => "left",
        "right" | "arrowright" => "right",
        "+" | "plus" => "plus",
        "-" | "minus" => "minus",
        other => {
            if other.chars().count() == 1 && other.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Ok(other.to_string());
            }
            // egui names its number keys `Num1`..`Num0`; accept that form too,
            // so a captured digit binds to the same key a person presses.
            for prefix in ["num", "digit"] {
                if let Some(rest) = other.strip_prefix(prefix) {
                    if rest.chars().count() == 1 && rest.chars().all(|c| c.is_ascii_digit()) {
                        return Ok(rest.to_string());
                    }
                }
            }
            let punctuation = match other {
                "period" => Some("."),
                "comma" => Some(","),
                "slash" => Some("/"),
                "semicolon" => Some(";"),
                "quote" => Some("'"),
                "backslash" => Some("\\"),
                "equals" => Some("="),
                "backtick" => Some("`"),
                "openbracket" => Some("["),
                "closebracket" => Some("]"),
                _ => None,
            };
            if let Some(mark) = punctuation {
                return Ok(mark.to_string());
            }
            if let Some(rest) = other.strip_prefix('f') {
                if let Ok(number) = rest.parse::<u8>() {
                    if (1..=24).contains(&number) {
                        return Ok(format!("f{number}"));
                    }
                }
            }
            return Err(format!("\"{raw}\" is not a key name this shell knows."));
        }
    };
    Ok(key.to_string())
}

fn display_key(key: &str) -> String {
    match key {
        "enter" => "Enter".into(),
        "escape" => "Esc".into(),
        "space" => "Space".into(),
        "tab" => "Tab".into(),
        "backspace" => "Backspace".into(),
        "delete" => "Delete".into(),
        "insert" => "Insert".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        "up" => "Up".into(),
        "down" => "Down".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "plus" => "Plus".into(),
        "minus" => "Minus".into(),
        other if other.len() == 1 => other.to_ascii_uppercase(),
        other => other.to_ascii_uppercase(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub action: &'static str,
    pub label: &'static str,
    pub category: Category,
    pub scope: Scope,
    pub default: &'static str,
    pub chord: String,
}

impl Binding {
    pub fn parsed(&self) -> Option<Chord> {
        Chord::parse(&self.chord).ok()
    }
    pub fn is_default(&self) -> bool {
        self.chord.eq_ignore_ascii_case(self.default)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SetError {
    Unknown,
    Invalid,
    Conflict,
    Same,
}

impl SetError {
    pub fn message(self) -> &'static str {
        match self {
            SetError::Unknown => "No shortcut is registered for that action.",
            SetError::Invalid => "That is not a shortcut this shell can read.",
            SetError::Conflict => "Another action already uses that shortcut.",
            SetError::Same => "That shortcut is already set.",
        }
    }
}

/// One row of the catalogue: action id, label, category, scope, default chord.
struct Spec {
    action: &'static str,
    label: &'static str,
    category: Category,
    scope: Scope,
    default: &'static str,
}

const SPECS: [Spec; 32] = [
    Spec { action: "palette", label: "Open the command palette", category: Category::Desktop, scope: Scope::Global, default: "Ctrl+K" },
    Spec { action: "launcher", label: "Open the app launcher", category: Category::Desktop, scope: Scope::Global, default: "Ctrl+Space" },
    Spec { action: "notifications", label: "Open notifications", category: Category::Desktop, scope: Scope::Global, default: "Ctrl+N" },
    Spec { action: "search", label: "Search files and apps", category: Category::Desktop, scope: Scope::Global, default: "Ctrl+F" },
    Spec { action: "activity", label: "Open the activity timeline", category: Category::Desktop, scope: Scope::Global, default: "Ctrl+Shift+A" },
    Spec { action: "groups", label: "Open window groups", category: Category::Desktop, scope: Scope::Global, default: "Ctrl+Shift+G" },
    Spec { action: "terminal", label: "Open Aether Terminal", category: Category::Terminal, scope: Scope::Global, default: "Ctrl+Alt+Enter" },
    Spec { action: "tiling", label: "Toggle tiling", category: Category::Windows, scope: Scope::Global, default: "Ctrl+Alt+T" },
    Spec { action: "snap-left", label: "Snap the window left", category: Category::Windows, scope: Scope::Global, default: "Ctrl+Alt+Shift+Left" },
    Spec { action: "snap-right", label: "Snap the window right", category: Category::Windows, scope: Scope::Global, default: "Ctrl+Alt+Shift+Right" },
    Spec { action: "maximize", label: "Maximize or restore the window", category: Category::Windows, scope: Scope::Global, default: "Ctrl+Alt+M" },
    Spec { action: "minimize", label: "Minimize the window", category: Category::Windows, scope: Scope::Global, default: "Ctrl+Alt+H" },
    Spec { action: "switcher", label: "Switch windows", category: Category::Windows, scope: Scope::Global, default: "Alt+Tab" },
    Spec { action: "close-window", label: "Close the focused window", category: Category::Windows, scope: Scope::Global, default: "Ctrl+Alt+Q" },
    Spec { action: "workspace-1", label: "Go to workspace 1", category: Category::Workspaces, scope: Scope::Global, default: "Ctrl+1" },
    Spec { action: "workspace-2", label: "Go to workspace 2", category: Category::Workspaces, scope: Scope::Global, default: "Ctrl+2" },
    Spec { action: "workspace-3", label: "Go to workspace 3", category: Category::Workspaces, scope: Scope::Global, default: "Ctrl+3" },
    Spec { action: "workspace-4", label: "Go to workspace 4", category: Category::Workspaces, scope: Scope::Global, default: "Ctrl+4" },
    Spec { action: "workspace-next", label: "Next workspace", category: Category::Workspaces, scope: Scope::Global, default: "Ctrl+Alt+Page Down" },
    Spec { action: "workspace-prev", label: "Previous workspace", category: Category::Workspaces, scope: Scope::Global, default: "Ctrl+Alt+Page Up" },
    Spec { action: "lock", label: "Lock the screen", category: Category::System, scope: Scope::Global, default: "Ctrl+Alt+L" },
    Spec { action: "clipboard", label: "Open clipboard history", category: Category::System, scope: Scope::Global, default: "Ctrl+Alt+V" },
    Spec { action: "volume-up", label: "Raise the volume", category: Category::System, scope: Scope::Global, default: "Ctrl+Alt+Up" },
    Spec { action: "volume-down", label: "Lower the volume", category: Category::System, scope: Scope::Global, default: "Ctrl+Alt+Down" },
    Spec { action: "brightness-up", label: "Raise the brightness", category: Category::System, scope: Scope::Global, default: "Ctrl+Alt+Right" },
    Spec { action: "brightness-down", label: "Lower the brightness", category: Category::System, scope: Scope::Global, default: "Ctrl+Alt+Left" },
    Spec { action: "terminal-clear", label: "Clear the terminal", category: Category::Terminal, scope: Scope::App(App::Terminal), default: "Ctrl+Shift+K" },
    Spec { action: "terminal-tab", label: "New terminal tab", category: Category::Terminal, scope: Scope::App(App::Terminal), default: "Ctrl+Shift+T" },
    Spec { action: "terminal-kill", label: "Stop the running command", category: Category::Terminal, scope: Scope::App(App::Terminal), default: "Ctrl+C" },
    Spec { action: "assistant", label: "Open Aether AI", category: Category::Assistant, scope: Scope::Global, default: "Ctrl+Alt+A" },
    Spec { action: "files-undo", label: "Undo the last file operation", category: Category::Files, scope: Scope::App(App::Files), default: "Ctrl+Z" },
    Spec { action: "files-redo", label: "Redo the last file operation", category: Category::Files, scope: Scope::App(App::Files), default: "Ctrl+Shift+Z" },
];

#[derive(Clone, Debug)]
pub struct Shortcuts {
    pub bindings: Vec<Binding>,
    /// Set when a saved file was skipped or clamped, so the settings surface can
    /// say so instead of silently changing behaviour.
    pub notice: Option<String>,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self::new()
    }
}

impl Shortcuts {
    pub fn new() -> Self {
        let bindings = SPECS
            .iter()
            .map(|spec| Binding {
                action: spec.action,
                label: spec.label,
                category: spec.category,
                scope: spec.scope,
                default: spec.default,
                chord: spec.default.to_string(),
            })
            .collect();
        Self { bindings, notice: None }
    }

    pub fn get(&self, action: &str) -> Option<&Binding> {
        self.bindings.iter().find(|binding| binding.action == action)
    }

    pub fn chord(&self, action: &str) -> Option<String> {
        self.get(action).map(|binding| binding.chord.clone())
    }

    /// The action that a chord would trigger for the focused application.
    /// Application chords never fire for another application, and a bare key
    /// (no modifier) never fires while a text field has focus.
    pub fn dispatch(&self, chord: &Chord, focused: Option<App>, text_focus: bool) -> Option<&'static str> {
        if text_focus && !chord.modifier() {
            return None;
        }
        self.bindings
            .iter()
            .find(|binding| {
                let scope_ok = match binding.scope {
                    Scope::Global => true,
                    Scope::App(app) => Some(app) == focused,
                };
                scope_ok && binding.parsed().as_ref() == Some(chord)
            })
            .map(|binding| binding.action)
    }

    /// The action that already owns this chord in an overlapping scope.
    pub fn conflict(&self, action: &str, chord: &str) -> Option<&'static str> {
        let binding = self.get(action)?;
        let wanted = Chord::parse(chord).ok()?;
        self.bindings
            .iter()
            .find(|other| other.action != action && other.scope.overlaps(binding.scope) && other.parsed() == Some(wanted.clone()))
            .map(|other| other.action)
    }

    pub fn set(&mut self, action: &str, chord: &str) -> Result<(), SetError> {
        let Some(binding) = self.get(action) else { return Err(SetError::Unknown) };
        let wanted = Chord::parse(chord).map_err(|_| SetError::Invalid)?;
        if binding.parsed() == Some(wanted.clone()) {
            return Err(SetError::Same);
        }
        if self.conflict(action, chord).is_some() {
            return Err(SetError::Conflict);
        }
        let canonical = wanted.text();
        if let Some(binding) = self.bindings.iter_mut().find(|binding| binding.action == action) {
            binding.chord = canonical;
        }
        self.notice = None;
        Ok(())
    }

    pub fn reset_action(&mut self, action: &str) -> bool {
        let defaults = Shortcuts::new();
        let Some(default) = defaults.get(action) else { return false };
        let default_chord = default.chord.clone();
        if let Some(binding) = self.bindings.iter_mut().find(|binding| binding.action == action) {
            binding.chord = default_chord;
            true
        } else {
            false
        }
    }

    pub fn reset_all(&mut self) {
        self.bindings = Shortcuts::new().bindings;
        self.notice = None;
    }

    pub fn changed(&self) -> usize {
        self.bindings.iter().filter(|binding| !binding.is_default()).count()
    }

    pub fn in_category(&self, category: Category) -> Vec<&Binding> {
        self.bindings.iter().filter(|binding| binding.category == category).collect()
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# AetherOS shortcuts. One line: scope|action|chord\n");
        for binding in &self.bindings {
            out.push_str(&format!("{}|{}|{}\n", binding.scope.text(), binding.action, binding.chord));
        }
        out
    }

    pub fn parse(text: &str) -> Self {
        let mut shortcuts = Shortcuts::new();
        let mut skipped = 0usize;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(3, '|');
            let (Some(scope), Some(action), Some(chord)) = (parts.next(), parts.next(), parts.next()) else {
                skipped += 1;
                continue;
            };
            let scope = if scope.trim().eq_ignore_ascii_case("global") {
                Scope::Global
            } else {
                match App::parse(scope) {
                    Some(app) => Scope::App(app),
                    None => {
                        skipped += 1;
                        continue;
                    }
                }
            };
            let Some(binding) = shortcuts.bindings.iter_mut().find(|binding| binding.action == action.trim()) else {
                skipped += 1;
                continue;
            };
            if binding.scope != scope {
                skipped += 1;
                continue;
            }
            match Chord::parse(chord) {
                Ok(parsed) => binding.chord = parsed.text(),
                Err(_) => skipped += 1,
            }
        }
        if skipped > 0 {
            shortcuts.notice = Some(format!("{skipped} saved shortcut(s) could not be read and were skipped."));
        }
        // A saved file could still hold a conflict if it was edited by hand.
        let mut seen: Vec<(Scope, String, &'static str)> = Vec::new();
        for binding in shortcuts.bindings.iter_mut() {
            if let Some(parsed) = binding.parsed() {
                if let Some((_, _, owner)) = seen
                    .iter()
                    .find(|(scope, chord, _)| scope.overlaps(binding.scope) && chord == &parsed.text())
                {
                    let fallback = SPECS.iter().find(|spec| spec.action == binding.action).map(|spec| spec.default).unwrap_or("");
                    binding.chord = fallback.to_string();
                    shortcuts.notice = Some(format!("A conflict with {owner} was reset to the default."));
                } else {
                    seen.push((binding.scope, parsed.text(), binding.action));
                }
            }
        }
        shortcuts
    }

    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Shortcuts::parse(&text),
            Err(_) => Shortcuts::new(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let temp = path.with_extension("tmp");
        std::fs::write(&temp, self.render()).map_err(|error| error.to_string())?;
        std::fs::rename(&temp, path).map_err(|error| error.to_string())
    }

    /// Human-readable list for the terminal `settings shortcuts` command.
    pub fn summary(&self) -> String {
        let mut out = String::new();
        for category in Category::ALL {
            out.push_str(category.label());
            out.push('\n');
            for binding in self.in_category(category) {
                out.push_str(&format!("  {:<28} {}\n", binding.label, binding.chord));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_do_not_conflict() {
        let shortcuts = Shortcuts::new();
        for binding in &shortcuts.bindings {
            assert!(binding.parsed().is_some(), "{} did not parse", binding.action);
            assert!(shortcuts.conflict(binding.action, &binding.chord).is_none(), "{} conflicts", binding.action);
        }
    }

    #[test]
    fn text_fields_keep_bare_keys() {
        let shortcuts = Shortcuts::new();
        let chord = Chord::parse("Ctrl+C").unwrap();
        assert_eq!(shortcuts.dispatch(&chord, Some(App::Terminal), true), Some("terminal-kill"));
        assert_eq!(shortcuts.dispatch(&chord, Some(App::Terminal), false), Some("terminal-kill"));
    }

    #[test]
    fn file_history_chords_are_scoped_to_files() {
        let shortcuts = Shortcuts::new();
        let undo = Chord::parse("Ctrl+Z").unwrap();
        let redo = Chord::parse("Ctrl+Shift+Z").unwrap();
        assert_eq!(shortcuts.dispatch(&undo, Some(App::Files), false), Some("files-undo"));
        assert_eq!(shortcuts.dispatch(&redo, Some(App::Files), false), Some("files-redo"));
        assert_eq!(shortcuts.dispatch(&undo, Some(App::Terminal), false), None);
        assert_eq!(shortcuts.dispatch(&redo, Some(App::Browser), false), None);
    }
}
