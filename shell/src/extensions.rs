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
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::intel::{Grants, Intel, Subscription};
use crate::sdk::{extension_file, Manifest};

/// Read a manifest without following symlinks and enforce the SDK size limit
/// before it can consume unbounded memory during extension discovery.
fn read_manifest(path: &Path) -> std::io::Result<String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(0o400000); // O_NOFOLLOW
    }
    #[cfg(not(unix))]
    if std::fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "manifest symlinks are not followed"));
    }

    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "manifest is not a regular file"));
    }
    let limit = crate::sdk::tool::MAX_MANIFEST;
    if metadata.len() > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("manifest exceeds the {} KB limit", limit / 1024),
        ));
    }
    let mut text = String::new();
    file.take(limit + 1).read_to_string(&mut text)?;
    if text.len() as u64 > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("manifest exceeds the {} KB limit", limit / 1024),
        ));
    }
    Ok(text)
}

#[derive(Clone, Debug)]
pub struct Extension {
    pub manifest: Manifest,
    pub enabled: bool,
    pub error: Option<String>,
    pub grants: Grants,
    pub settings: BTreeMap<String, String>,
    pub subscriptions: Vec<u64>,
    pub path: PathBuf,
    /// The size of the file this extension was read from, in bytes.
    pub bytes: u64,
}

impl Extension {
    fn new(manifest: Manifest, path: PathBuf) -> Self {
        let mut grants = Grants::default();
        for permission in &manifest.permissions {
            grants.request(*permission);
        }
        Self { manifest, enabled: false, error: None, grants, settings: BTreeMap::new(), subscriptions: Vec::new(), path, bytes: 0 }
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
    /// True after a scan, so the folder is read once and not on every frame.
    loaded: bool,
    /// Bytes read by the scans so far, for the resource report.
    pub read_bytes: u64,
    pub scans: u32,
}

impl Extensions {
    pub fn new(dir: PathBuf) -> Self {
        Self { items: Vec::new(), dir, notice: None, loaded: false, read_bytes: 0, scans: 0 }
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Lazy entry point. Nothing is read until this runs, and with the module
    /// off it refuses before it touches the disk. A second call is a no-op.
    pub fn ensure(&mut self, module_on: bool) -> Result<usize, String> {
        if !module_on {
            let why = "The Extensions module is off. Turn it on in the Hub Modules section.".to_string();
            self.notice = Some(why.clone());
            return Err(why);
        }
        if self.loaded {
            return Ok(self.items.len());
        }
        Ok(self.discover())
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
        self.loaded = true;
        self.scans += 1;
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
            match read_manifest(&path) {
                Ok(text) => {
                    self.read_bytes += text.len() as u64;
                    let bytes = text.len() as u64;
                    match Manifest::parse(&text) {
                        Ok(manifest) => {
                            let mut extension = Extension::new(manifest, path);
                            extension.bytes = bytes;
                            fresh.push(extension);
                        }
                        Err(why) => {
                            let mut broken = Extension::new(Manifest::new("invalid.file", "Unreadable extension", "0"), path.clone());
                            broken.error = Some(why);
                            broken.bytes = bytes;
                            fresh.push(broken);
                        }
                    }
                }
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
        let text = manifest.render();
        // Do not follow a pre-existing symlink or replace a file when the
        // extension list has not yet been scanned. create_new is an atomic
        // no-clobber operation; the manifest is private user state.
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                format!("An extension file already exists for {}. Scan or remove the existing file before installing.", manifest.id)
            } else {
                format!("Could not create the extension manifest: {error}")
            }
        })?;
        if let Err(error) = file.write_all(text.as_bytes()) {
            drop(file);
            let _ = std::fs::remove_file(&path);
            return Err(format!("Could not write the extension manifest: {error}"));
        }
        drop(file);
        let mut extension = Extension::new(manifest, path);
        extension.bytes = text.len() as u64;
        self.items.push(extension);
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

/// `--extensions-demo`: build a folder with one good and one broken manifest,
/// then show that nothing is read until `ensure`, that the module gate refuses
/// before any read, and that a second call reads nothing.
pub fn demo(root: &Path) -> Result<(), String> {
    let dir = root.join("extensions");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let good = crate::sdk::example_manifest();
    let good_text = good.render();
    std::fs::write(extension_file(&dir, &good.id), &good_text).map_err(|error| error.to_string())?;
    std::fs::write(dir.join("broken.aether"), "id=broken.one\nname=Broken one\nversion=1.0.0\napi=1\naction=a|A|nope\n")
        .map_err(|error| error.to_string())?;
    std::fs::write(dir.join("notes.txt"), "not an extension").map_err(|error| error.to_string())?;

    let mut extensions = Extensions::new(dir.clone());
    println!("extensions: folder {}", dir.display());
    println!(
        "extensions: before any use: loaded {} · bytes read {} · scans {}",
        extensions.is_loaded(),
        extensions.read_bytes,
        extensions.scans
    );
    match extensions.ensure(false) {
        Ok(count) => println!("extensions: module off UNEXPECTEDLY LOADED {count} entry(ies)"),
        Err(why) => println!("extensions: module off refused: {why}"),
    }
    println!(
        "extensions: after the refusal: loaded {} · bytes read {} · scans {}",
        extensions.is_loaded(),
        extensions.read_bytes,
        extensions.scans
    );
    let count = extensions.ensure(true)?;
    println!(
        "extensions: first ensure: {count} entry(ies), {} byte(s) read, {} scan(s) of a {}-file folder (the .txt is ignored)",
        extensions.read_bytes,
        extensions.scans,
        3
    );
    for extension in extensions.items() {
        match &extension.error {
            Some(why) => println!("extensions: {} isolated with an error: {why}", extension.path.file_name().unwrap_or_default().to_string_lossy()),
            None => println!(
                "extensions: {} {} · {} byte(s) · {} action(s) · {} permission(s) · {}",
                extension.manifest.id,
                extension.manifest.version,
                extension.bytes,
                extension.manifest.actions.len(),
                extension.manifest.permissions.len(),
                if extension.enabled { "on" } else { "off, consent needed" }
            ),
        }
    }
    let again = extensions.ensure(true)?;
    println!(
        "extensions: second ensure: {again} entry(ies), {} byte(s) read, {} scan(s) (no new read)",
        extensions.read_bytes,
        extensions.scans
    );
    Ok(())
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
    fn nothing_is_read_until_ensure_and_the_module_gate_comes_first() {
        let dir = sandbox("lazy");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.aether"), crate::sdk::example_manifest().render()).unwrap();
        let mut extensions = Extensions::new(dir.clone());
        assert!(!extensions.is_loaded());
        assert_eq!(extensions.read_bytes, 0);
        // The module is off: refused, and the disk was not touched.
        assert!(extensions.ensure(false).unwrap_err().contains("module is off"));
        assert!(!extensions.is_loaded());
        assert_eq!(extensions.read_bytes, 0);
        assert_eq!(extensions.scans, 0);
        // On: one scan, one file.
        assert_eq!(extensions.ensure(true).unwrap(), 1);
        assert!(extensions.is_loaded());
        assert_eq!(extensions.scans, 1);
        let read = extensions.read_bytes;
        assert!(read > 0);
        assert!(extensions.items()[0].bytes > 0);
        // A second call reads nothing.
        assert_eq!(extensions.ensure(true).unwrap(), 1);
        assert_eq!(extensions.scans, 1);
        assert_eq!(extensions.read_bytes, read);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_dropped_file_keeps_the_rest_and_a_txt_is_ignored() {
        let dir = sandbox("isolate");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.aether"), crate::sdk::example_manifest().render()).unwrap();
        std::fs::write(dir.join("b.aether"), "id=b\nname=B\nversion=1\napi=1\naction=x|X|nope\n").unwrap();
        std::fs::write(dir.join("c.txt"), "ignored").unwrap();
        let mut extensions = Extensions::new(dir.clone());
        assert_eq!(extensions.ensure(true).unwrap(), 2);
        assert_eq!(extensions.items().iter().filter(|ext| ext.error.is_none()).count(), 1);
        let aether_bytes = std::fs::read(dir.join("a.aether")).unwrap().len() + std::fs::read(dir.join("b.aether")).unwrap().len();
        assert_eq!(extensions.read_bytes, aether_bytes as u64, "the .txt must not be read");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discovery_refuses_oversized_manifests_before_reading_them() {
        let dir = sandbox("oversized");
        std::fs::create_dir_all(&dir).unwrap();
        let oversized = "x".repeat(crate::sdk::tool::MAX_MANIFEST as usize + 1);
        std::fs::write(dir.join("large.aether"), oversized).unwrap();

        let mut extensions = Extensions::new(dir.clone());
        assert_eq!(extensions.discover(), 1);
        let item = &extensions.items()[0];
        assert!(item.error.as_deref().is_some_and(|error| error.contains("limit")));
        assert_eq!(extensions.read_bytes, 0, "oversized content must not be read into memory");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn discovery_does_not_follow_manifest_symlinks() {
        use std::os::unix::fs::symlink;
        let dir = sandbox("symlink");
        std::fs::create_dir_all(&dir).unwrap();
        let outside = dir.with_extension("external.aether");
        std::fs::write(&outside, manifest().render()).unwrap();
        symlink(&outside, dir.join("linked.aether")).unwrap();

        let mut extensions = Extensions::new(dir.clone());
        assert_eq!(extensions.discover(), 1);
        let item = &extensions.items()[0];
        assert!(item.error.is_some(), "symlink must be isolated as a broken entry");
        assert_eq!(extensions.read_bytes, 0, "symlink target content must not be read");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(outside);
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
    fn install_does_not_overwrite_an_existing_manifest_before_discovery() {
        let dir = sandbox("install-collision");
        std::fs::create_dir_all(&dir).unwrap();
        let path = crate::sdk::extension_file(&dir, "test.notes");
        std::fs::write(&path, "keep the existing extension").unwrap();

        // The in-memory registry has not scanned the folder, so get() cannot
        // protect this path by itself. The filesystem create_new must.
        let mut extensions = Extensions::new(dir.clone());
        let error = extensions.install(manifest()).unwrap_err();
        assert!(error.contains("already exists"), "{error}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "keep the existing extension");
        assert!(extensions.items().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn install_does_not_follow_a_preexisting_manifest_symlink() {
        use std::os::unix::fs::symlink;
        let dir = sandbox("install-symlink");
        std::fs::create_dir_all(&dir).unwrap();
        let outside = dir.with_extension("outside");
        std::fs::write(&outside, "keep external content").unwrap();
        let path = crate::sdk::extension_file(&dir, "test.notes");
        symlink(&outside, &path).unwrap();

        let mut extensions = Extensions::new(dir.clone());
        let error = extensions.install(manifest()).unwrap_err();
        assert!(error.contains("already exists"), "{error}");
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep external content");
        assert!(std::fs::symlink_metadata(&path).unwrap().file_type().is_symlink());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(outside);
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
