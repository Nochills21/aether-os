//! Aether SDK (mission 52).
//!
//! The public surface an extension can rely on is small and versioned:
//! a manifest, a set of registered actions and a set of event topics. An
//! extension cannot name an arbitrary Rust function; it declares actions that
//! map to primitives the shell already implements, so the same permission checks
//! apply to everyone.
//!
//! This module also prints the developer documentation from the live registry,
//! so the docs cannot drift away from what the build really offers.

use std::collections::BTreeSet;
use std::path::Path;

use crate::intel::{ArgKind, ArgSpec, ActionSpec, Intel, Permission};

pub const API_VERSION: u32 = 1;
pub const MIN_API: u32 = 1;
pub const MAX_API: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Primitive {
    OpenApp,
    CloseApp,
    Notify,
    SetTheme,
    SetFocus,
    SwitchDesktop,
    TerminalRun,
    Search,
}

impl Primitive {
    pub const ALL: [Primitive; 8] = [
        Primitive::OpenApp,
        Primitive::CloseApp,
        Primitive::Notify,
        Primitive::SetTheme,
        Primitive::SetFocus,
        Primitive::SwitchDesktop,
        Primitive::TerminalRun,
        Primitive::Search,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Primitive::OpenApp => "open",
            Primitive::CloseApp => "close",
            Primitive::Notify => "notify",
            Primitive::SetTheme => "theme",
            Primitive::SetFocus => "focus",
            Primitive::SwitchDesktop => "desktop",
            Primitive::TerminalRun => "run",
            Primitive::Search => "search",
        }
    }
    pub fn permission(self) -> Permission {
        match self {
            Primitive::OpenApp | Primitive::CloseApp | Primitive::SwitchDesktop => Permission::Windows,
            Primitive::Notify => Permission::Notifications,
            Primitive::SetTheme => Permission::Theme,
            Primitive::SetFocus => Permission::System,
            Primitive::TerminalRun => Permission::Terminal,
            Primitive::Search => Permission::Files,
        }
    }
    pub fn parse(key: &str) -> Option<Self> {
        Primitive::ALL.into_iter().find(|primitive| primitive.key() == key)
    }
    pub fn detail(self) -> &'static str {
        match self {
            Primitive::OpenApp => "Open a registered Aether application. Argument: app.",
            Primitive::CloseApp => "Close an open application. Argument: app.",
            Primitive::Notify => "Send a notification. Arguments: title, body.",
            Primitive::SetTheme => "Activate a theme recipe. Argument: recipe.",
            Primitive::SetFocus => "Activate a focus profile. Argument: profile.",
            Primitive::SwitchDesktop => "Switch desktop. Argument: index (0 based).",
            Primitive::TerminalRun => "Run a command in Aether Terminal. Argument: command.",
            Primitive::Search => "Open the palette with a query. Argument: query.",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api: u32,
    pub permissions: Vec<Permission>,
    pub actions: Vec<DeclaredAction>,
    pub events: Vec<String>,
    /// Optional one-line description shown in the extension list.
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredAction {
    pub name: String,
    pub label: String,
    pub primitive: Primitive,
}

impl Manifest {
    pub fn new(id: &str, name: &str, version: &str) -> Self {
        Self { id: id.into(), name: name.into(), version: version.into(), api: API_VERSION, permissions: Vec::new(), actions: Vec::new(), events: Vec::new(), detail: String::new() }
    }

    /// Add an action that maps to a shell primitive.
    pub fn action(mut self, name: &str, label: &str, primitive: Primitive) -> Self {
        self.actions.push(DeclaredAction { name: name.into(), label: label.into(), primitive });
        self
    }

    pub fn permission(mut self, permission: Permission) -> Self {
        self.permissions.push(permission);
        self
    }

    pub fn event(mut self, pattern: &str) -> Self {
        self.events.push(pattern.into());
        self
    }

    /// Full action id used in the registry.
    pub fn action_id(&self, name: &str) -> String {
        format!("ext.{}.{}", self.id, name)
    }

    pub fn action_specs(&self) -> Vec<ActionSpec> {
        self.actions
            .iter()
            .map(|action| {
                let mut spec = ActionSpec::new(&self.action_id(&action.name), &format!("{} ({})", action.label, self.name), "Extensions")
                    .detail(action.primitive.detail())
                    .needs(&[action.primitive.permission()])
                    .external();
                spec = match action.primitive {
                    Primitive::OpenApp | Primitive::CloseApp => spec.arg(ArgSpec::text("app")),
                    Primitive::Notify => spec.arg(ArgSpec::text("title")).arg(ArgSpec::optional("body", ArgKind::Text)),
                    Primitive::SetTheme => spec.arg(ArgSpec::text("recipe")),
                    Primitive::SetFocus => spec.arg(ArgSpec::text("profile")),
                    Primitive::SwitchDesktop => spec.arg(ArgSpec::text("index")),
                    Primitive::TerminalRun => spec.arg(ArgSpec::text("command")),
                    Primitive::Search => spec.arg(ArgSpec::text("query")),
                };
                spec
            })
            .collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.id.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '.' | '-')) || self.id.is_empty() {
            return Err("An extension id uses lower-case letters, digits, dots and dashes.".into());
        }
        if self.id.len() > 48 {
            return Err("Extension ids are limited to 48 characters.".into());
        }
        if self.name.trim().is_empty() {
            return Err("An extension needs a display name.".into());
        }
        if self.api < MIN_API || self.api > MAX_API {
            return Err(format!("This build speaks extension API {MIN_API} to {MAX_API}; the manifest asks for {}.", self.api));
        }
        let mut seen = BTreeSet::new();
        for action in &self.actions {
            if action.name.trim().is_empty() || !seen.insert(action.name.clone()) {
                return Err("Action names must be present and unique.".into());
            }
        }
        for pattern in &self.events {
            if pattern.trim().is_empty() || !pattern.contains('.') {
                return Err("Event patterns look like `theme.*`.".into());
            }
        }
        Ok(())
    }

    /// Refuse a manifest that asks for more than the shell grants.
    pub fn check_grants(&self, intel: &Intel) -> Result<(), String> {
        for permission in &self.permissions {
            if !intel.grants.has(*permission) {
                return Err(format!("{} needs the {} permission, which is not granted.", self.name, permission.label()));
            }
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("id={}\nname={}\nversion={}\napi={}\n", self.id, self.name, self.version, self.api));
        if !self.detail.is_empty() {
            out.push_str(&format!("detail={}\n", self.detail));
        }
        for permission in &self.permissions {
            out.push_str(&format!("permission={}\n", permission.key()));
        }
        for action in &self.actions {
            out.push_str(&format!("action={}|{}|{}\n", action.name, action.label, action.primitive.key()));
        }
        for event in &self.events {
            out.push_str(&format!("event={event}\n"));
        }
        out
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut manifest = Manifest::new("", "", "0.0.0");
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            match key.trim() {
                "id" => manifest.id = value.trim().into(),
                "name" => manifest.name = value.trim().into(),
                "version" => manifest.version = value.trim().into(),
                "api" => manifest.api = value.trim().parse().map_err(|_| "api must be a number.".to_string())?,
                "detail" => manifest.detail = value.trim().into(),
                "permission" => {
                    let permission = Permission::parse(value.trim()).ok_or_else(|| format!("\"{}\" is not a permission.", value.trim()))?;
                    manifest.permissions.push(permission);
                }
                "action" => {
                    let parts: Vec<&str> = value.split('|').collect();
                    if parts.len() != 3 {
                        return Err("An action line is action=name|Label|primitive.".into());
                    }
                    let primitive = Primitive::parse(parts[2].trim()).ok_or_else(|| format!("\"{}\" is not a primitive.", parts[2].trim()))?;
                    manifest.actions.push(DeclaredAction { name: parts[0].trim().into(), label: parts[1].trim().into(), primitive });
                }
                "event" => manifest.events.push(value.trim().into()),
                _ => {}
            }
        }
        manifest.validate()?;
        Ok(manifest)
    }
}

/// Where an extension file lives.
pub fn extension_file(dir: &Path, id: &str) -> std::path::PathBuf {
    dir.join(format!("{id}.aether"))
}

/// The public documentation, generated from the live state.
pub fn documentation(intel: &Intel) -> String {
    let mut out = String::new();
    out.push_str("# Aether SDK\n\n");
    out.push_str(&format!("API version {API_VERSION} (accepts {MIN_API}..{MAX_API}).\n\n"));
    out.push_str("## Manifest\n\nAn extension is one `.aether` text file:\n\n```\nid=example.notes\nname=Notes helper\nversion=1.0.0\napi=1\ndetail=Adds a quick note action.\npermission=notifications\naction=note|Write a note|notify\nevent=theme.*\n```\n\n");
    out.push_str("## Primitives\n\n");
    for primitive in Primitive::ALL {
        out.push_str(&format!("- `{}` ({}) — {}\n", primitive.key(), primitive.permission().key(), primitive.detail()));
    }
    out.push_str("\n## Permissions\n\n");
    for permission in Permission::ALL {
        out.push_str(&format!("- `{}` — {}\n", permission.key(), permission.detail()));
    }
    out.push_str("\n## Registered actions\n\n");
    out.push_str(&intel.catalogue());
    out.push_str("\n## Events\n\nPublish and subscribe with dot topics; `*` matches one part.\n\n");
    out.push_str("- `window.opened`, `window.closed`, `window.moved`\n- `desktop.switched`\n- `theme.changed`\n- `focus.activated`\n- `action.executed`, `action.failed`\n- `file.operation`\n- `notification.received`\n- `session.started`, `session.saved`\n");
    out.push_str("\n## Rules\n\nActions run through the Intelligence Layer, so permissions, argument checks and failure reports apply exactly as they do for built-in actions. An extension receives no file system, network or process handle beyond the primitives listed here.\n");
    out
}

/// A working manifest used by the tests and the documentation page.
pub fn example_manifest() -> Manifest {
    Manifest {
        detail: "Sends a note when a theme changes.".into(),
        ..Manifest::new("example.notes", "Notes helper", "1.0.0")
            .permission(Permission::Notifications)
            .action("note", "Send a note", Primitive::Notify)
            .event("theme.*")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifests_parse_render_and_validate() {
        let manifest = example_manifest();
        manifest.validate().unwrap();
        let text = manifest.render();
        let back = Manifest::parse(&text).unwrap();
        assert_eq!(back.id, "example.notes");
        assert_eq!(back.actions.len(), 1);
        assert_eq!(back.actions[0].primitive, Primitive::Notify);
        assert!(back.events.contains(&"theme.*".to_string()));
        assert!(back.permissions.contains(&Permission::Notifications));
    }

    #[test]
    fn bad_manifests_are_refused_with_reasons() {
        let mut manifest = example_manifest();
        manifest.id = "Bad Id".into();
        assert!(manifest.validate().unwrap_err().contains("lower-case"));
        let mut manifest = example_manifest();
        manifest.api = 99;
        assert!(manifest.validate().unwrap_err().contains("API"));
        assert!(Manifest::parse("id=x\nname=X\nversion=1\napi=1\naction=a|b|nope\n").is_err());
        assert!(Manifest::parse("id=x\nname=X\nversion=1\napi=1\npermission=everything\n").is_err());
        assert!(Manifest::parse("").is_err());
    }

    #[test]
    fn declared_actions_carry_permissions_and_arguments() {
        let manifest = example_manifest();
        let specs = manifest.action_specs();
        assert_eq!(specs[0].id, "ext.example.notes.note");
        assert_eq!(specs[0].permissions, vec![Permission::Notifications]);
        assert!(!specs[0].builtin);
        assert_eq!(specs[0].args[0].name, "title");
        assert!(specs[0].signature().contains("note"));
    }

    #[test]
    fn documentation_follows_the_live_registry() {
        let mut intel = Intel::new();
        intel.register(ActionSpec::new("app.open", "Open app", "apps").arg(ArgSpec::text("app"))).unwrap();
        let docs = documentation(&intel);
        assert!(docs.contains("API version 1"));
        assert!(docs.contains("app.open app:text"));
        assert!(docs.contains("window.opened"));
        assert!(docs.contains("Permissions"));
    }

    #[test]
    fn grants_are_checked_before_installation() {
        let manifest = example_manifest();
        let mut intel = Intel::new();
        intel.register(ActionSpec::new("app.open", "Open", "apps")).unwrap();
        assert!(manifest.check_grants(&intel).is_ok());
        intel.grants.revoke(Permission::Notifications);
        assert!(manifest.check_grants(&intel).unwrap_err().contains("Notifications"));
    }

    #[test]
    fn extension_files_use_a_stable_name() {
        let path = extension_file(Path::new("ext"), "a.b");
        assert_eq!(path.file_name().map(|name| name.to_string_lossy().to_string()), Some("a.b.aether".to_string()));
        assert!(path.parent().is_some_and(|parent| parent.ends_with("ext")));
    }
}
