//! Extension system (mission 53).
//!
//! Extensions are `.aether` manifests in one folder. Enabling one registers its
//! declared actions with the Intelligence Layer and subscribes its event
//! patterns. An extension never gets a handle to files, processes or the network
//! directly: its actions map to shell primitives and its permissions start
//! pending, so a person must allow them.
//!
//! A broken extension is isolated: it keeps an error string and the rest of the
//! shell keeps working.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::intel::{Grants, Intel, Subscription};
use crate::sdk::{extension_file, Manifest};

#[derive(Clone, Debug)]
pub struct Extension {
    pub manifest: Manifest,
    pub enabled: bool,
    pub error: Option<String>,
    pub grants: Grants,
    pub settings: BTreeMap<String, String>,
    pub subscriptions: Vec<u64>,
    pub path: PathBuf,
}

impl Extension {
    fn new(manifest: Manifest, path: PathBuf) -> Self {
        let mut grants = Grants::default();
        for permission in &manifest.permissions {
            grants.request(*permission);
        }
        Self { manifest, enabled: false, error: None, grants, settings: BTreeMap::new(), subscriptions: Vec::new(), path }
    }

    pub fn action_ids(&self) -> Vec<String> {
        self.manifest.actions.iter().map(|action| self.manifest.action_id(&action.name)).collect()
    }

    pub fn pending(&self) -> Vec<String> {
        self.grants.awaiting().into_iter().map(|permission| permission.label().to_string()).collect()
    }
}

#[derive(Clone, Debug)]
pub struct Extensions {
    items: Vec<Extension>,
    pub dir: PathBuf,
    pub notice: Option<String>,
}

impl Extensions {
    pub fn new(dir: PathBuf) -> Self {
        Self { items: Vec::new(), dir, notice: None }
    }

    pub fn items(&self) -> &[Extension] {
        &self.items
    }

    pub fn get(&self, id: &str) -> Option<&Extension> {
        self.items.iter().find(|extension| extension.manifest.id == id)
    }

    fn get_mut(&mut self, id: &str) -> Option<&mut Extension> {
        self.items.iter_mut().find(|extension| extension.manifest.id == id)
    }

    /// Read every manifest in the folder. Unreadable or invalid files become
    /// entries with an error; they do not stop the scan.
    pub fn discover(&mut self) -> usize {
        let _ = std::fs::create_dir_all(&self.dir);
        let Ok(read) = std::fs::read_dir(&self.dir) else {
            self.notice = Some(format!("The extension folder {} is not readable.", self.dir.display()));
            return 0;
        };
        let mut fresh = Vec::new();
        for item in read.flatten() {
            let path = item.path();
            if path.extension().and_then(|value| value.to_str()) != Some("aether") {
                continue;
            }
            match std::fs::read_to_string(&path) {
                Ok(text) => match Manifest::parse(&text) {
                    Ok(manifest) => fresh.push(Extension::new(manifest, path)),
                    Err(why) => {
                        let mut broken = Extension::new(Manifest::new("invalid.file", "Unreadable extension", "0"), path.clone());
                        broken.error = Some(why);
                        fresh.push(broken);
                    }
                },
                Err(why) => {
                    let mut broken = Extension::new(Manifest::new("invalid.file", "Unreadable extension", "0"), path.clone());
                    broken.error = Some(format!("Could not read the file: {why}"));
                    fresh.push(broken);
                }
            }
        }
        fresh.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
        self.items = fresh;
        self.notice = Some(format!("{} extension(s) found.", self.items.len()));
        self.items.len()
    }

    pub fn install(&mut self, manifest: Manifest) -> Result<(), String> {
        manifest.validate()?;
        if self.get(&manifest.id).is_some() {
            return Err(format!("{} is already installed.", manifest.name));
        }
        std::fs::create_dir_all(&self.dir).map_err(|error| error.to_string())?;
        let path = extension_file(&self.dir, &manifest.id);
        std::fs::write(&path, manifest.render()).map_err(|error| format!("Could not write the manifest: {error}"))?;
        self.items.push(Extension::new(manifest, path));
        Ok(())
    }

    /// Turn an extension on: register actions and listeners. A failure rolls the
    /// registration back so the registry never holds half an extension.
    pub fn enable(&mut self, id: &str, intel: &mut Intel) -> Result<usize, String> {
        let Some(extension) = self.get(id).cloned() else { return Err("That extension is gone.".into()) };
        if let Some(error) = &extension.error {
            return Err(format!("{} cannot start: {error}", extension.manifest.name));
        }
        if extension.pending().len() > 0 {
            return Err(format!("{} still needs permission: {}.", extension.manifest.name, extension.pending().join(", ")));
        }
        let mut registered = Vec::new();
        for spec in extension.manifest.action_specs() {
            match intel.register(spec.clone()) {
                Ok(()) => registered.push(spec.id),
                Err(why) => {
                    for id in &registered {
                        intel.unregister(id);
                    }
                    return Err(why);
                }
            }
        }
        let mut subs = Vec::new();
        for pattern in &extension.manifest.events {
            match intel.bus.subscribe(pattern, &extension.manifest.id) {
                Ok(sub) => subs.push(sub),
                Err(why) => {
                    for id in &registered {
                        intel.unregister(id);
                    }
                    for sub in &subs {
                        intel.bus.unsubscribe(*sub);
                    }
                    return Err(why);
                }
            }
        }
        if let Some(entry) = self.get_mut(id) {
            entry.enabled = true;
            entry.subscriptions = subs.clone();
        }
        self.notice = Some(format!("{} started with {} action(s).", extension.manifest.name, registered.len()));
        Ok(registered.len())
    }

    pub fn disable(&mut self, id: &str, intel: &mut Intel) -> bool {
        let Some(extension) = self.get(id).cloned() else { return false };
        for action in extension.action_ids() {
            intel.unregister(&action);
        }
        for sub in extension.subscriptions {
            intel.bus.unsubscribe(sub);
        }
        if let Some(entry) = self.get_mut(id) {
            entry.enabled = false;
            entry.subscriptions.clear();
        }
        self.notice = Some(format!("{} stopped.", extension.manifest.name));
        true
    }

    pub fn grant(&mut self, id: &str, permission: crate::intel::Permission, allow: bool) -> bool {
        match self.get_mut(id) {
            Some(extension) => {
                extension.grants.resolve(permission, allow);
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: &str, intel: &mut Intel) -> bool {
        if self.get(id).map(|extension| extension.enabled).unwrap_or(false) {
            self.disable(id, intel);
        }
        if let Some(extension) = self.get(id).cloned() {
            let _ = std::fs::remove_file(&extension.path);
        }
        let before = self.items.len();
        self.items.retain(|extension| extension.manifest.id != id);
        before != self.items.len()
    }

    pub fn set_setting(&mut self, id: &str, key: &str, value: &str) -> bool {
        match self.get_mut(id) {
            Some(extension) => {
                extension.settings.insert(key.into(), value.into());
                true
            }
            None => false,
        }
    }

    /// Listeners an extension currently has, for the developer console.
    pub fn listeners(&self) -> Vec<(String, Subscription)> {
        let mut out = Vec::new();
        for extension in &self.items {
            for sub in &extension.subscriptions {
                out.push((
                    extension.manifest.name.clone(),
                    Subscription { id: *sub, pattern: String::new(), label: extension.manifest.id.clone(), delivered: 0 },
                ));
            }
        }
        out
    }

    pub fn enabled_count(&self) -> usize {
        self.items.iter().filter(|extension| extension.enabled).count()
    }

    pub fn status(&self) -> String {
        format!("{} found, {} running", self.items.len(), self.enabled_count())
    }

    pub fn example() -> Manifest {
        crate::sdk::example_manifest()
    }
}

/// Where extensions live for a state directory.
pub fn default_dir(config: &Path) -> PathBuf {
    config.join("extensions")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intel::Permission;

    fn intel() -> Intel {
        let mut intel = Intel::new();
        intel.register(crate::intel::ActionSpec::new("app.open", "Open", "apps")).unwrap();
        intel
    }

    fn manifest() -> Manifest {
        crate::sdk::Manifest::new("test.notes", "Notes helper", "1.0.0")
            .action("note", "Send a note", crate::sdk::Primitive::Notify)
            .permission(Permission::Notifications)
            .event("theme.*")
    }

    fn sandbox(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-ext-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn discovery_isolates_broken_files() {
        let dir = sandbox("discover");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("good.aether"), manifest().render()).unwrap();
        std::fs::write(dir.join("bad.aether"), "id=Bad Id\nname=X\n").unwrap();
        std::fs::write(dir.join("ignore.txt"), "x").unwrap();
        let mut extensions = Extensions::new(dir.clone());
        assert_eq!(extensions.discover(), 2);
        assert!(extensions.items().iter().any(|extension| extension.error.is_some()));
        assert!(extensions.get("test.notes").is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn enable_requires_consent_then_registers_and_subscribes() {
        let dir = sandbox("enable");
        let mut extensions = Extensions::new(dir.clone());
        let mut intel = intel();
        extensions.install(manifest()).unwrap();
        assert!(extensions.enable("test.notes", &mut intel).unwrap_err().contains("permission"));
        assert!(extensions.grant("test.notes", Permission::Notifications, true));
        let count = extensions.enable("test.notes", &mut intel).unwrap();
        assert_eq!(count, 1);
        assert!(intel.action("ext.test.notes.note").is_some());
        assert_eq!(intel.bus.subscriptions().len(), 1);
        assert!(extensions.disable("test.notes", &mut intel));
        assert!(intel.action("ext.test.notes.note").is_none());
        assert!(intel.bus.subscriptions().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn broken_extensions_never_register() {
        let dir = sandbox("broken");
        let mut extensions = Extensions::new(dir.clone());
        let mut intel = intel();
        extensions.install(manifest()).unwrap();
        extensions.grant("test.notes", Permission::Notifications, true);
        if let Some(extension) = extensions.items.iter_mut().find(|extension| extension.manifest.id == "test.notes") {
            extension.error = Some("bad manifest".into());
        }
        assert!(extensions.enable("test.notes", &mut intel).is_err());
        assert!(intel.action("ext.test.notes.note").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn remove_deletes_the_file_and_stops_it() {
        let dir = sandbox("remove");
        let mut extensions = Extensions::new(dir.clone());
        let mut intel = intel();
        extensions.install(manifest()).unwrap();
        extensions.grant("test.notes", Permission::Notifications, true);
        extensions.enable("test.notes", &mut intel).unwrap();
        assert!(extensions.remove("test.notes", &mut intel));
        assert!(extensions.get("test.notes").is_none());
        assert!(intel.action("ext.test.notes.note").is_none());
        assert!(!std::fs::read_dir(&dir).unwrap().any(|item| item.map(|item| item.path().exists()).unwrap_or(false)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_and_status_are_visible() {
        let dir = sandbox("settings");
        let mut extensions = Extensions::new(dir.clone());
        extensions.install(manifest()).unwrap();
        assert!(extensions.set_setting("test.notes", "tone", "calm"));
        assert!(!extensions.set_setting("missing", "a", "b"));
        assert_eq!(extensions.status(), "1 found, 0 running");
        let _ = std::fs::remove_dir_all(dir);
    }
}
