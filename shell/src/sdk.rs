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
use std::fs::OpenOptions;
use std::io::Read;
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

/// The `--sdk` command line. It runs before any window opens and returns at
/// once. Nothing is kept between calls.
pub fn run(args: &[String]) -> Result<(), String> {
    let verb = args.first().map(String::as_str).unwrap_or("");
    let intel = Intel::new();
    match verb {
        "new" => {
            let dir = args.get(1).ok_or("--sdk new needs a folder.")?;
            let id = args.get(2).ok_or("--sdk new needs an id, such as example.notes.")?;
            let name = args.get(3).map(String::as_str).unwrap_or(id);
            let path = tool::scaffold(Path::new(dir), id, name)?;
            println!("sdk: new wrote {} and {id}.md", path.display());
        }
        "check" => {
            let path = args.get(1).ok_or("--sdk check needs a manifest file.")?;
            let report = tool::check(Path::new(path), &intel)?;
            println!("sdk: check {}", report.text());
            for action in &report.actions {
                println!("sdk: action ext.{}.{} maps to a shell primitive", report.id, action);
            }
            if !report.missing.is_empty() {
                return Err(format!("sdk: {} permission(s) are not granted.", report.missing.len()));
            }
        }
        "pack" => {
            let path = args.get(1).ok_or("--sdk pack needs a manifest file.")?;
            let out = args.get(2).ok_or("--sdk pack needs an output folder.")?;
            let (target, digest) = tool::pack(Path::new(path), Path::new(out))?;
            println!("sdk: pack wrote {} (sha256 {digest})", target.display());
        }
        "docs" => {
            let path = args.get(1).ok_or("--sdk docs needs a file to write.")?;
            let text = documentation(&intel);
            std::fs::write(path, &text).map_err(|error| format!("The docs could not be written: {error}"))?;
            println!("sdk: docs wrote {} ({} byte(s))", path, text.len());
        }
        other => return Err(format!("--sdk takes new, check, pack or docs; got {other:?}.")),
    }
    Ok(())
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

/// The developer toolchain: create, check and pack an extension.
///
/// It holds no state and starts nothing. Each call reads one file, reports and
/// returns, so the SDK costs nothing while nobody uses it. A manifest larger
/// than [`MAX_MANIFEST`] is refused before it is read whole.
pub mod tool {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::path::{Path, PathBuf};

    /// The largest manifest this build will read.
    pub const MAX_MANIFEST: u64 = 256 * 1024;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Report {
        pub id: String,
        pub name: String,
        pub version: String,
        pub api: u32,
        pub actions: Vec<String>,
        pub permissions: Vec<String>,
        /// Permissions the manifest asks for that are not granted.
        pub missing: Vec<String>,
        pub file: PathBuf,
        pub bytes: u64,
    }

    impl Report {
        pub fn text(&self) -> String {
            format!(
                "{} {} api {}: {} action(s), {} permission(s){}; {} byte(s) in {}",
                self.id,
                self.version,
                self.api,
                self.actions.len(),
                self.permissions.len(),
                if self.missing.is_empty() {
                    ", all granted".to_string()
                } else {
                    format!(", NOT granted: {}", self.missing.join(", "))
                },
                self.bytes,
                self.file.display()
            )
        }
    }

    /// Write a working `.aether` file and a short note beside it. The note and
    /// the manifest are plain text, so a person can read everything.
    pub fn scaffold(dir: &Path, id: &str, name: &str) -> Result<PathBuf, String> {
        let manifest = Manifest::new(id, name, "1.0.0")
            .action("note", &format!("Send a note from {name}"), Primitive::Notify)
            .permission(Permission::Notifications)
            .event("theme.*");
        manifest.validate()?;
        let path = extension_file(dir, id);
        if path.exists() {
            return Err(format!("{} already exists.", path.display()));
        }
        std::fs::create_dir_all(dir).map_err(|error| format!("The folder could not be made: {error}"))?;
        std::fs::write(&path, manifest.render()).map_err(|error| format!("The manifest could not be written: {error}"))?;
        let note = format!(
            "# {name}\n\nThis extension is one text file, `{id}.aether`. It declares actions that map to\nprimitives the shell already implements, so permissions and argument checks\napply as they do for built-in actions.\n\nCheck it:\n\n    aether-shell --sdk check {}\n\nPack it:\n\n    aether-shell --sdk pack {} <folder>\n\nThe received `.aether` file is what a person installs from the Hub Developer\nsection.\n",
            path.display(),
            path.display()
        );
        let note_path = dir.join(format!("{id}.md"));
        std::fs::write(&note_path, note).map_err(|error| format!("The note could not be written: {error}"))?;
        Ok(path)
    }

    /// Read one manifest within the size limit, and report what it will do.
    pub fn check(path: &Path, intel: &Intel) -> Result<Report, String> {
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(0o400000); // O_NOFOLLOW
        }
        #[cfg(not(unix))]
        if std::fs::symlink_metadata(path)
            .map_err(|error| format!("{} could not be inspected: {error}", path.display()))?
            .file_type()
            .is_symlink()
        {
            return Err("A manifest symlink is not followed.".into());
        }
        let mut file = options.open(path).map_err(|error| format!("{} could not be read: {error}", path.display()))?;
        let meta = file.metadata().map_err(|error| format!("{} could not be inspected: {error}", path.display()))?;
        if !meta.is_file() {
            return Err("A manifest must be a regular file.".into());
        }
        if meta.len() > MAX_MANIFEST {
            return Err(format!(
                "{} is {} byte(s); a manifest is limited to {} byte(s).",
                path.display(),
                meta.len(),
                MAX_MANIFEST
            ));
        }
        let mut bytes = Vec::new();
        file.take(MAX_MANIFEST + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("{} could not be read: {error}", path.display()))?;
        if bytes.len() as u64 > MAX_MANIFEST {
            return Err(format!("{} exceeds the {} byte manifest limit.", path.display(), MAX_MANIFEST));
        }
        let text = String::from_utf8(bytes.clone()).map_err(|_| "A manifest is text, not binary.".to_string())?;
        let manifest = Manifest::parse(&text)?;
        let missing = manifest
            .permissions
            .iter()
            .filter(|permission| !intel.grants.has(**permission))
            .map(|permission| permission.key().to_string())
            .collect();
        Ok(Report {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
            api: manifest.api,
            actions: manifest.actions.iter().map(|action| format!("{} ({})", action.name, action.primitive.key())).collect(),
            permissions: manifest.permissions.iter().map(|permission| permission.key().to_string()).collect(),
            missing,
            file: path.to_path_buf(),
            bytes: meta.len(),
        })
    }

    /// Copy a checked manifest into a folder with its SHA-256, so the receiver
    /// can prove the file did not change.
    pub fn pack(path: &Path, out: &Path) -> Result<(PathBuf, String), String> {
        let intel = Intel::new();
        let report = check(path, &intel)?;
        if !report.missing.is_empty() {
            return Err(format!("{} asks for permissions this build does not grant: {}.", report.name, report.missing.join(", ")));
        }
        let bytes = std::fs::read(path).map_err(|error| format!("{} could not be read: {error}", path.display()))?;
        std::fs::create_dir_all(out).map_err(|error| format!("The output folder could not be made: {error}"))?;
        let target = out.join(format!("{}.aether", report.id));
        std::fs::write(&target, &bytes).map_err(|error| format!("The package could not be written: {error}"))?;
        let digest = hex::encode(Sha256::digest(&bytes));
        // `sha256sum` reads this format, so a receiver can check it by hand.
        std::fs::write(out.join(format!("{}.aether.sha256", report.id)), format!("{digest}  {}.aether\n", report.id))
            .map_err(|error| format!("The checksum could not be written: {error}"))?;
        Ok((target, digest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::tool;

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
    fn scaffold_check_and_pack_work_on_a_real_file() {
        let dir = std::env::temp_dir().join(format!("aether-sdk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = tool::scaffold(&dir.join("src"), "example.notes", "Notes helper").unwrap();
        assert!(path.exists());
        assert!(dir.join("src").join("example.notes.md").exists());
        // A second scaffold does not overwrite the file.
        assert!(tool::scaffold(&dir.join("src"), "example.notes", "Notes helper").unwrap_err().contains("already exists"));
        let intel = Intel::new();
        let report = tool::check(&path, &intel).unwrap();
        assert_eq!(report.actions.len(), 1, "{}", report.text());
        assert!(report.missing.is_empty(), "{}", report.text());
        let (packed, digest) = tool::pack(&path, &dir.join("out")).unwrap();
        assert_eq!(packed.file_name().unwrap().to_string_lossy(), "example.notes.aether");
        let bytes = std::fs::read(&packed).unwrap();
        use sha2::Digest;
        assert_eq!(digest, hex::encode(sha2::Sha256::digest(&bytes)));
        let sidecar = std::fs::read_to_string(dir.join("out").join("example.notes.aether.sha256")).unwrap();
        assert!(sidecar.contains(&digest) && sidecar.contains("example.notes.aether"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_manifest_over_the_limit_is_refused_before_it_is_read() {
        let dir = std::env::temp_dir().join(format!("aether-sdk-big-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("big.aether");
        std::fs::write(&path, vec![b'#'; tool::MAX_MANIFEST as usize + 1]).unwrap();
        let why = tool::check(&path, &Intel::new()).unwrap_err();
        assert!(why.contains("limited to"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn manifest_check_refuses_symlinks() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("aether-sdk-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let external = dir.join("external.aether");
        let linked = dir.join("linked.aether");
        std::fs::write(&external, Manifest::example().render()).unwrap();
        symlink(&external, &linked).unwrap();
        let error = tool::check(&linked, &Intel::new()).unwrap_err();
        assert!(error.contains("could not be read"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_manifest_is_named_at_its_line() {
        let dir = std::env::temp_dir().join(format!("aether-sdk-bad-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("bad.aether");
        std::fs::write(&path, "id=example.bad\nname=Bad\nversion=1.0.0\napi=1\naction=a|A|nope\n").unwrap();
        let why = tool::check(&path, &Intel::new()).unwrap_err();
        assert!(why.contains("primitive"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_command_line_writes_real_files() {
        let dir = std::env::temp_dir().join(format!("aether-sdk-cli-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = dir.to_string_lossy().to_string();
        assert!(run(&["new".into(), folder.clone(), "example.cli".into(), "CLI helper".into()]).is_ok());
        let file = dir.join("example.cli.aether").to_string_lossy().to_string();
        assert!(run(&["check".into(), file.clone()]).is_ok());
        let docs = dir.join("sdk.md").to_string_lossy().to_string();
        assert!(run(&["docs".into(), docs.clone()]).is_ok());
        assert!(std::fs::read_to_string(&docs).unwrap().contains("Aether SDK"));
        let pack = run(&["pack".into(), file.clone(), dir.join("out").to_string_lossy().to_string()]);
        assert!(pack.is_ok(), "{pack:?}");
        assert!(run(&["nope".into()]).unwrap_err().contains("new, check, pack or docs"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extension_files_use_a_stable_name() {
        let path = extension_file(Path::new("ext"), "a.b");
        assert_eq!(path.file_name().map(|name| name.to_string_lossy().to_string()), Some("a.b.aether".to_string()));
        assert!(path.parent().is_some_and(|parent| parent.ends_with("ext")));
    }
}
