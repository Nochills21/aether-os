//! Update Center (mission 51).
//!
//! Aether itself is built from this repository, so the console reports the real
//! component versions it runs with. A folder a person chooses is the update
//! channel: `update-manifest.txt` lists the packages, `channel.sig` is an
//! Ed25519 signature over those exact bytes and `channel.key` names the key.
//! The key is trusted once, stored in `updates.txt`, and a channel with another
//! key is refused.
//!
//! The install has four steps, each one reported: check (read and compare),
//! fetch (verify the signature and every file hash, then copy into the staging
//! folder), stage (move staging to ready and write `pending.txt`) and apply
//! (replace the file in the install folder, keeping the old one as `.old`).
//! A bad signature, a missing file, a wrong hash or a file that cannot be
//! replaced stops at that step and leaves the current install in place. Nothing
//! is invented: with no channel the console says so.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub name: String,
    pub version: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Available {
    pub name: String,
    pub version: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub at_ms: u64,
    pub source: String,
    pub status: String,
    pub available: Vec<Available>,
}

/// One package in a signed channel.
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub note: String,
    pub file: String,
    pub sha256: String,
}

/// Files that passed signature and hash checks and sit in the staging folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Staged {
    pub version: String,
    pub file: String,
    pub bytes: u64,
    pub dir: PathBuf,
}

/// A verified update that is ready to be put in place.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub version: String,
    pub file: String,
    pub sha256: String,
    pub dir: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Updates {
    pub source: PathBuf,
    /// Staging, ready files and the trust record live here.
    pub store: PathBuf,
    /// The channel key a person accepted, in hex.
    pub trusted: Option<String>,
    pub last: Option<Check>,
    pub history: Vec<Check>,
    pub notice: Option<String>,
    /// The last update that was put in place.
    pub applied: Option<String>,
}

impl Updates {
    pub fn new(source: PathBuf) -> Self {
        let store = source.join("state");
        Self { source, store, trusted: None, last: None, history: Vec::new(), notice: None, applied: None }
    }

    /// Build a channel with its staging folder somewhere else.
    pub fn with_store(source: PathBuf, store: PathBuf) -> Self {
        let mut updates = Self::new(source);
        updates.store = store;
        updates
    }

    pub fn set_store(&mut self, store: PathBuf) {
        self.store = store;
    }

    /// The versions of the pieces that make up this build.
    pub fn components() -> Vec<Component> {
        vec![
            Component { name: "Aether shell".into(), version: env!("CARGO_PKG_VERSION").into(), detail: "The desktop, windows and panels.".into() },
            Component { name: "Design tokens".into(), version: "1.0.0".into(), detail: "Colours, type, spacing and motion.".into() },
            Component { name: "Intelligence Layer".into(), version: "1".into(), detail: "Action registry, event bus and permissions.".into() },
            Component { name: "Extension API".into(), version: format!("{}", crate::sdk::API_VERSION), detail: "Manifests and primitives for extensions.".into() },
            Component { name: "Platform".into(), version: std::env::consts::OS.into(), detail: format!("{} {}", std::env::consts::ARCH, std::env::consts::FAMILY).into() },
        ]
    }

    pub fn check(&mut self) -> Check {
        let at = now_ms();
        let source = self.source.display().to_string();
        let check = if !self.source.exists() {
            Check {
                at_ms: at,
                source,
                status: "No update source is configured. This build has no network updater.".into(),
                available: Vec::new(),
            }
        } else {
            match std::fs::read_to_string(self.source.join("update-manifest.txt")) {
                Ok(text) => {
                    let available = compare(&text, &Self::components());
                    let status = if available.is_empty() {
                        "The local source has no newer versions.".into()
                    } else {
                        format!("{} newer component(s) in the local source.", available.len())
                    };
                    Check { at_ms: at, source, status, available }
                }
                Err(_) => Check { at_ms: at, source, status: "The update folder has no update-manifest.txt.".into(), available: Vec::new() },
            }
        };
        self.history.insert(0, check.clone());
        self.history.truncate(20);
        self.last = Some(check.clone());
        if let Some(first) = check.available.first() {
            self.notice = Some(format!("{} {} is newer in the local source.", first.name, first.version));
        }
        check
    }

    pub fn status(&self) -> String {
        match &self.last {
            Some(check) => check.status.clone(),
            None => "Not checked yet.".into(),
        }
    }

    /// The channel manifest as packages, each with a file and a hash.
    pub fn packages(&self) -> Result<Vec<Package>, String> {
        let text = std::fs::read_to_string(self.source.join("update-manifest.txt"))
            .map_err(|_| "The update folder has no update-manifest.txt.".to_string())?;
        Ok(parse_packages(&text))
    }

    /// Accept the key this channel names. A person does this once.
    pub fn trust_channel(&mut self) -> Result<String, String> {
        let key = std::fs::read_to_string(self.source.join("channel.key"))
            .map_err(|_| "The update folder has no channel.key.".to_string())?;
        let key = key.trim().to_string();
        match hex::decode(&key) {
            Ok(bytes) if bytes.len() == 32 => {
                self.trusted = Some(key.clone());
                self.notice = Some(format!("Channel key {key} is trusted."));
                Ok(key)
            }
            _ => Err("The channel key is not a 64-character hex Ed25519 key.".into()),
        }
    }

    /// Check the signature over the exact manifest bytes.
    fn signed_manifest(&self) -> Result<String, String> {
        let key = self.trusted.clone().ok_or_else(|| "The channel key is not trusted yet.".to_string())?;
        let bytes = std::fs::read(self.source.join("update-manifest.txt"))
            .map_err(|_| "The update folder has no update-manifest.txt.".to_string())?;
        let signature = std::fs::read_to_string(self.source.join("channel.sig"))
            .map_err(|_| "The channel has no channel.sig.".to_string())?;
        verify(&bytes, signature.trim(), &key)?;
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }

    /// Verify the channel, check every hash, and copy the newer package into
    /// the staging folder. A refusal at any step removes what it copied.
    pub fn fetch(&mut self) -> Result<Staged, String> {
        let text = self.signed_manifest()?;
        let available = compare(&text, &Self::components());
        let packages = parse_packages(&text);
        let Some(pick) = packages.iter().find(|package| {
            available.iter().any(|item| item.name.eq_ignore_ascii_case(&package.name) && item.version == package.version)
        }) else {
            return Err("The signed channel lists no newer package.".into());
        };
        let dir = self.store.join("staging").join(&pick.version);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|error| format!("Could not make the staging folder: {error}"))?;
        let bytes = match std::fs::read(self.source.join(&pick.file)) {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(format!("{} could not be read: {error}. Nothing was staged.", pick.file));
            }
        };
        if hex::encode(Sha256::digest(&bytes)) != pick.sha256.to_lowercase() {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("{} does not match its SHA-256; nothing was staged.", pick.file));
        }
        if let Err(error) = std::fs::write(dir.join(&pick.file), &bytes) {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("{} could not be staged: {error}", pick.file));
        }
        let staged = Staged { version: pick.version.clone(), file: pick.file.clone(), bytes: bytes.len() as u64, dir };
        self.notice = Some(format!("{} {} verified and staged.", pick.name, pick.version));
        Ok(staged)
    }

    /// Move a staged file to the ready folder and write the pending record.
    pub fn promote(&mut self, staged: &Staged) -> Result<Pending, String> {
        let bytes = std::fs::read(staged.dir.join(&staged.file))
            .map_err(|_| "The staged file is gone; fetch again.".to_string())?;
        let sha256 = hex::encode(Sha256::digest(&bytes));
        let dir = self.store.join("ready").join(&staged.version);
        std::fs::create_dir_all(&dir).map_err(|error| format!("Could not make the ready folder: {error}"))?;
        std::fs::write(dir.join(&staged.file), &bytes).map_err(|error| format!("Could not write the ready file: {error}"))?;
        let pending = Pending { version: staged.version.clone(), file: staged.file.clone(), sha256, dir };
        std::fs::write(
            self.store.join("pending.txt"),
            format!("{}|{}|{}\n", pending.version, pending.file, pending.sha256),
        )
        .map_err(|error| format!("Could not record the pending update: {error}"))?;
        self.notice = Some(format!("{} is ready to install.", pending.version));
        Ok(pending)
    }

    /// The update that is ready but not in place yet.
    pub fn pending(&self) -> Option<Pending> {
        let text = std::fs::read_to_string(self.store.join("pending.txt")).ok()?;
        let parts: Vec<&str> = text.trim().split('|').collect();
        if parts.len() != 3 || !safe_component(parts[0]) || !safe_component(parts[1]) || !safe_sha256(parts[2]) {
            return None;
        }
        Some(Pending {
            version: parts[0].into(),
            file: parts[1].into(),
            sha256: parts[2].into(),
            dir: self.store.join("ready").join(parts[0]),
        })
    }

    /// Put the ready file in place in `install_dir`. The old file is kept as
    /// `.old`. If anything fails the old file goes back and the install stays
    /// usable.
    pub fn apply(&mut self, install_dir: &Path) -> Result<String, String> {
        let pending = self.pending().ok_or_else(|| "No update is ready to install.".to_string())?;
        let bytes = std::fs::read(pending.dir.join(&pending.file))
            .map_err(|_| "The ready file is gone; fetch again.".to_string())?;
        if hex::encode(Sha256::digest(&bytes)) != pending.sha256 {
            return Err("The ready file no longer matches its hash; nothing was replaced.".into());
        }
        std::fs::create_dir_all(install_dir).map_err(|error| format!("The install folder is not usable: {error}"))?;
        let target = install_dir.join(&pending.file);
        let new = install_dir.join(format!("{}.new", pending.file));
        let old = install_dir.join(format!("{}.old", pending.file));
        std::fs::write(&new, &bytes).map_err(|error| format!("The new file could not be written: {error}. Nothing was replaced."))?;
        if old.exists() {
            let _ = std::fs::remove_file(&old);
        }
        let had_old = target.exists();
        if had_old {
            if let Err(error) = std::fs::rename(&target, &old) {
                let _ = std::fs::remove_file(&new);
                return Err(format!("The current file could not be moved aside ({error}); it is unchanged. A running program cannot replace its own file."));
            }
        }
        if let Err(error) = std::fs::rename(&new, &target) {
            if had_old {
                let _ = std::fs::rename(&old, &target);
            }
            let _ = std::fs::remove_file(&new);
            return Err(format!("The new file could not be put in place ({error}); the old file was kept."));
        }
        let _ = std::fs::remove_dir_all(&pending.dir);
        let _ = std::fs::remove_file(self.store.join("pending.txt"));
        self.applied = Some(pending.version.clone());
        std::fs::write(
            self.store.join("applied.txt"),
            format!("{}|{}|{}\n", now_ms(), pending.version, pending.file),
        )
        .ok();
        self.notice = Some(format!("{} is in place in {}.", pending.version, install_dir.display()));
        Ok(pending.version)
    }

    /// How an update reaches the disk, in one sentence.
    pub fn install_note() -> &'static str {
        "An update is checked, verified and staged from your channel, then put in place with Apply. The old file is kept as .old. This build has no OS installer and cannot replace the program while it runs."
    }

    pub fn render(&self) -> String {
        let mut out = String::from("# Aether updates\n");
        if let Some(check) = &self.last {
            out.push_str(&format!("{}|{}|{}\n", check.at_ms, check.source.replace('|', "/"), check.status.replace('|', "/")));
        }
        if let Some(key) = &self.trusted {
            out.push_str(&format!("K|{key}\n"));
        }
        if let Some(version) = &self.applied {
            out.push_str(&format!("A|{version}\n"));
        }
        out
    }

    pub fn parse(path: PathBuf, text: &str) -> Self {
        let mut updates = Updates::new(path);
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() == 2 && parts[0] == "K" && !parts[1].is_empty() {
                updates.trusted = Some(parts[1].into());
                continue;
            }
            if parts.len() == 2 && parts[0] == "A" && !parts[1].is_empty() {
                updates.applied = Some(parts[1].into());
                continue;
            }
            if parts.len() == 3 {
                if let Ok(at) = parts[0].parse::<u64>() {
                    updates.last = Some(Check { at_ms: at, source: parts[1].into(), status: parts[2].into(), available: Vec::new() });
                }
            }
        }
        updates
    }
}

/// Read `name|version|note` lines and keep those that are newer than what runs.
pub fn compare(manifest: &str, running: &[Component]) -> Vec<Available> {
    let mut out = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() < 2 {
            continue;
        }
        let name = parts[0].trim();
        let version = parts[1].trim();
        let note = parts.get(2).map(|value| value.trim().to_string()).unwrap_or_default();
        let current = running.iter().find(|component| component.name.eq_ignore_ascii_case(name)).map(|component| component.version.as_str());
        if let Some(current) = current {
            if newer(version, current) {
                out.push(Available { name: name.into(), version: version.into(), note });
            }
        }
    }
    out
}

/// A version or file name that is safe to join under a folder. No separators,
/// no parent segments, no control characters.
fn safe_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value != "."
        && value != ".."
        && !value.contains("..")
        && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn safe_sha256(value: &str) -> bool {
    value.len() == 64 && value.chars().all(|c| c.is_ascii_hexdigit())
}

/// Parse `name|version|note|file|sha256` lines. A line without a file and a hash
/// is a version note, not an installable package.
pub fn parse_packages(manifest: &str) -> Vec<Package> {
    let mut out = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() < 5 {
            continue;
        }
        let (name, version, note, file, sha256) = (parts[0].trim(), parts[1].trim(), parts[2].trim(), parts[3].trim(), parts[4].trim());
        if name.is_empty() || !safe_component(version) || !safe_component(file) || !safe_sha256(sha256) {
            continue;
        }
        out.push(Package { name: name.into(), version: version.into(), note: note.into(), file: file.into(), sha256: sha256.to_lowercase() });
    }
    out
}

/// Verify a hex Ed25519 signature over the exact channel bytes.
pub fn verify(bytes: &[u8], signature_hex: &str, key_hex: &str) -> Result<(), String> {
    let key_bytes = hex::decode(key_hex.trim()).map_err(|_| "The channel key is not hexadecimal.".to_string())?;
    let key: [u8; 32] = key_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "An Ed25519 public key is 32 bytes (64 hex characters).".to_string())?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| "The channel key is not a valid Ed25519 public key.".to_string())?;
    let signature_bytes = hex::decode(signature_hex.trim()).map_err(|_| "The channel signature is not hexadecimal.".to_string())?;
    let signature: [u8; 64] = signature_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "An Ed25519 signature is 64 bytes (128 hex characters).".to_string())?;
    key.verify_strict(bytes, &Signature::from_bytes(&signature))
        .map_err(|_| "The channel signature does not match the trusted key; nothing was fetched.".to_string())
}

/// Numeric compare of dotted versions. Non-numeric parts compare as text.
pub fn newer(candidate: &str, current: &str) -> bool {
    let a: Vec<&str> = candidate.split('.').collect();
    let b: Vec<&str> = current.split('.').collect();
    for index in 0..a.len().max(b.len()) {
        let left = a.get(index).and_then(|value| value.parse::<u64>().ok());
        let right = b.get(index).and_then(|value| value.parse::<u64>().ok());
        match (left, right) {
            (Some(left), Some(right)) => {
                if left != right {
                    return left > right;
                }
            }
            _ => {
                let left = a.get(index).copied().unwrap_or("0");
                let right = b.get(index).copied().unwrap_or("0");
                if left != right {
                    return left > right;
                }
            }
        }
    }
    false
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

pub fn default_source(config: &Path) -> PathBuf {
    config.join("updates")
}

/// A publisher for tests and the `--update-demo` probe. It writes a channel the
/// way a release job would. The key is a QA key, not a vendor key, and this is
/// not a release path.
pub mod fixture {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const QA_KEY: [u8; 32] = [42u8; 32];

    pub fn key_hex() -> String {
        hex::encode(SigningKey::from_bytes(&QA_KEY).verifying_key().to_bytes())
    }

    /// Write each package file, the manifest line and the signature.
    pub fn publish(dir: &Path, entries: &[(&str, &str, &str, &str, &[u8])]) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        let mut manifest = String::new();
        for (name, version, note, file, bytes) in entries {
            std::fs::write(dir.join(file), bytes).map_err(|error| error.to_string())?;
            manifest.push_str(&format!("{name}|{version}|{note}|{file}|{}\n", hex::encode(Sha256::digest(bytes))));
        }
        std::fs::write(dir.join("update-manifest.txt"), &manifest).map_err(|error| error.to_string())?;
        let signature = SigningKey::from_bytes(&QA_KEY).sign(manifest.as_bytes());
        std::fs::write(dir.join("channel.sig"), hex::encode(signature.to_bytes())).map_err(|error| error.to_string())?;
        std::fs::write(dir.join("channel.key"), key_hex()).map_err(|error| error.to_string())?;
        Ok(())
    }
}

/// The `--update-demo` probe: build channels in a temp folder, then run the
/// real check, fetch, stage and apply steps against them. Every outcome is
/// printed, including the refusals.
pub fn demo(root: &Path) -> Result<(), String> {
    let install = root.join("install");
    std::fs::create_dir_all(&install).map_err(|error| error.to_string())?;
    std::fs::write(install.join("aether-shell.exe"), b"old build").map_err(|error| error.to_string())?;
    let store = root.join("store");

    // A signed channel whose payload was changed after it was signed.
    let bad_hash = root.join("bad-hash");
    fixture::publish(&bad_hash, &[("Aether shell", "99.0.0", "A newer build", "aether-shell.exe", b"new build")])?;
    std::fs::write(bad_hash.join("aether-shell.exe"), b"tampered payload").map_err(|error| error.to_string())?;

    // A channel whose manifest was changed after it was signed.
    let bad_signature = root.join("bad-signature");
    fixture::publish(&bad_signature, &[("Aether shell", "99.0.1", "A newer build", "aether-shell.exe", b"new build")])?;
    std::fs::write(
        bad_signature.join("update-manifest.txt"),
        format!("Aether shell|99.0.1|A newer build|aether-shell.exe|{}\n", hex::encode(Sha256::digest(b"other"))),
    )
    .map_err(|error| error.to_string())?;

    // A good channel from the same publisher.
    let good = root.join("good");
    fixture::publish(&good, &[("Aether shell", "99.0.2", "A newer build", "aether-shell.exe", b"new build 99.0.2")])?;

    let read_install = |dir: &Path| std::fs::read_to_string(dir.join("aether-shell.exe")).unwrap_or_else(|_| "<missing>".into());

    println!("update-demo: channel key {}", fixture::key_hex());

    // 1. Untrusted channel.
    let mut updates = Updates::with_store(good.clone(), store.join("untrusted"));
    updates.check();
    println!("update-demo: untrusted check says \"{}\"", updates.status());
    match updates.fetch() {
        Ok(_) => println!("update-demo: untrusted fetch UNEXPECTEDLY SUCCEEDED"),
        Err(why) => println!("update-demo: untrusted fetch refused: {why}"),
    }

    // 2. Signed channel, payload altered.
    let mut updates = Updates::with_store(bad_hash.clone(), store.join("bad-hash"));
    updates.trust_channel()?;
    updates.check();
    println!("update-demo: altered payload check says \"{}\"", updates.status());
    match updates.fetch() {
        Ok(_) => println!("update-demo: altered payload fetch UNEXPECTEDLY SUCCEEDED"),
        Err(why) => println!("update-demo: altered payload fetch refused: {why}"),
    }
    println!(
        "update-demo: staging for 99.0.0 after refusal: {}",
        if updates.store.join("staging").join("99.0.0").exists() { "present" } else { "absent" }
    );
    println!("update-demo: install after refusal says \"{}\"", read_install(&install));

    // 3. Manifest altered after signing.
    let mut updates = Updates::with_store(bad_signature, store.join("bad-signature"));
    updates.trust_channel()?;
    match updates.fetch() {
        Ok(_) => println!("update-demo: altered manifest fetch UNEXPECTEDLY SUCCEEDED"),
        Err(why) => println!("update-demo: altered manifest fetch refused: {why}"),
    }
    println!("update-demo: install after that refusal says \"{}\"", read_install(&install));

    // 4. The good channel: check, fetch, stage, apply.
    let mut updates = Updates::with_store(good, store.join("good"));
    updates.trust_channel()?;
    let check = updates.check();
    println!("update-demo: check says \"{}\" with {} newer component(s)", check.status, check.available.len());
    let staged = updates.fetch()?;
    println!("update-demo: fetch staged {} byte(s) for {} in {}", staged.bytes, staged.version, staged.dir.display());
    let pending = updates.promote(&staged)?;
    println!("update-demo: stage made {} ready as {}", pending.version, pending.file);
    let version = updates.apply(&install)?;
    println!("update-demo: apply put {} in place", version);
    println!("update-demo: install now says \"{}\"", read_install(&install));
    println!("update-demo: previous file kept as aether-shell.exe.old: {}", install.join("aether-shell.exe.old").exists());
    match updates.apply(&install) {
        Ok(_) => println!("update-demo: a second apply UNEXPECTEDLY SUCCEEDED"),
        Err(why) => println!("update-demo: a second apply refused: {why}"),
    }
    println!("update-demo: install after the second apply says \"{}\"", read_install(&install));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(newer("1.2.0", "1.1.9"));
        assert!(!newer("1.1.0", "1.1.0"));
        assert!(newer("2.0", "1.9.9"));
        assert!(newer("1.0.1", "1.0"));
        assert!(!newer("1.0.0", "1.0.0-beta"));
    }

    #[test]
    fn a_missing_source_is_reported_honestly() {
        let dir = std::env::temp_dir().join(format!("aether-updates-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut updates = Updates::new(dir);
        let check = updates.check();
        assert!(check.available.is_empty());
        assert!(check.status.contains("no network updater"));
        assert!(updates.history.len() == 1);
    }

    #[test]
    fn a_local_manifest_reports_only_newer_components() {
        let dir = std::env::temp_dir().join(format!("aether-updates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let current = env!("CARGO_PKG_VERSION");
        std::fs::write(
            dir.join("update-manifest.txt"),
            format!("Aether shell|99.0.0|A newer build\nDesign tokens|1.0.0|Same\n"),
        )
        .unwrap();
        let mut updates = Updates::new(dir.clone());
        let check = updates.check();
        assert_eq!(check.available.len(), 1);
        assert_eq!(check.available[0].name, "Aether shell");
        assert!(!check.available.iter().any(|item| item.name == "Design tokens"));
        assert!(updates.status().contains("newer"));
        assert!(Updates::install_note().contains("cannot replace the program while it runs"));
        let _ = current;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn components_and_round_trip() {
        let components = Updates::components();
        assert!(components.iter().any(|component| component.name == "Aether shell"));
        let dir = PathBuf::from("/updates");
        let mut updates = Updates::new(dir.clone());
        updates.check();
        let back = Updates::parse(dir, &updates.render());
        assert!(back.last.is_some());
        assert!(back.last.unwrap().status.contains("update"));
    }

    fn sandbox(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-update-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_trusted_signed_channel_is_staged_and_applied() {
        let dir = sandbox("good");
        let channel = dir.join("channel");
        fixture::publish(&channel, &[("Aether shell", "99.0.0", "New", "aether-shell.exe", b"new build")]).unwrap();
        let install = dir.join("install");
        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(install.join("aether-shell.exe"), b"old build").unwrap();
        let mut updates = Updates::with_store(channel, dir.join("store"));
        // No trust, no fetch.
        assert!(updates.fetch().unwrap_err().contains("not trusted"));
        assert_eq!(updates.trust_channel().unwrap(), fixture::key_hex());
        let check = updates.check();
        assert_eq!(check.available.len(), 1);
        let staged = updates.fetch().unwrap();
        assert_eq!(staged.bytes, 9);
        let pending = updates.promote(&staged).unwrap();
        assert_eq!(pending.version, "99.0.0");
        assert_eq!(updates.apply(&install).unwrap(), "99.0.0");
        assert_eq!(std::fs::read_to_string(install.join("aether-shell.exe")).unwrap(), "new build");
        assert_eq!(std::fs::read_to_string(install.join("aether-shell.exe.old")).unwrap(), "old build");
        assert!(updates.pending().is_none());
        // A second apply has nothing to do and does not touch the file.
        assert!(updates.apply(&install).unwrap_err().contains("No update"));
        assert_eq!(std::fs::read_to_string(install.join("aether-shell.exe")).unwrap(), "new build");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tampered_payload_is_refused_and_nothing_is_replaced() {
        let dir = sandbox("tampered");
        let channel = dir.join("channel");
        fixture::publish(&channel, &[("Aether shell", "99.0.0", "New", "aether-shell.exe", b"new build")]).unwrap();
        std::fs::write(channel.join("aether-shell.exe"), b"tampered").unwrap();
        let install = dir.join("install");
        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(install.join("aether-shell.exe"), b"old build").unwrap();
        let mut updates = Updates::with_store(channel, dir.join("store"));
        updates.trust_channel().unwrap();
        let why = updates.fetch().unwrap_err();
        assert!(why.contains("SHA-256"), "{why}");
        assert!(!dir.join("store").join("staging").join("99.0.0").exists());
        assert_eq!(std::fs::read_to_string(install.join("aether-shell.exe")).unwrap(), "old build");
        assert!(updates.pending().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_manifest_changed_after_signing_is_refused() {
        let dir = sandbox("signature");
        let channel = dir.join("channel");
        fixture::publish(&channel, &[("Aether shell", "99.0.0", "New", "aether-shell.exe", b"new build")]).unwrap();
        let mut text = std::fs::read_to_string(channel.join("update-manifest.txt")).unwrap();
        text = text.replace("99.0.0", "99.0.1");
        std::fs::write(channel.join("update-manifest.txt"), text).unwrap();
        let mut updates = Updates::with_store(channel, dir.join("store"));
        updates.trust_channel().unwrap();
        let why = updates.fetch().unwrap_err();
        assert!(why.contains("signature"), "{why}");
        assert!(updates.pending().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_trusted_key_and_applied_version_round_trip() {
        let mut updates = Updates::new(PathBuf::from("/channel"));
        updates.trusted = Some(fixture::key_hex());
        updates.applied = Some("99.0.0".into());
        let back = Updates::parse(PathBuf::from("/channel"), &updates.render());
        assert_eq!(back.trusted, updates.trusted);
        assert_eq!(back.applied.as_deref(), Some("99.0.0"));
    }

    #[test]
    fn packages_need_a_file_and_a_hash() {
        let digest = "a".repeat(64);
        let manifest = format!(
            "Aether shell|9.0.0|New|aether-shell.exe|{digest}\nDesign tokens|1.0.0|same\nBad|1.0|note|../escape|{digest}\nBad|../escape|note|ok.exe|{digest}\nBad|1.0|note|ok.exe|abc\n"
        );
        let packages = parse_packages(&manifest);
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].file, "aether-shell.exe");
        assert_eq!(packages[0].sha256, digest);

        // A pending record with a traversal component is ignored.
        let dir = sandbox("pending-traversal");
        let store = dir.join("state");
        std::fs::create_dir_all(store.join("ready")).unwrap();
        std::fs::write(store.join("pending.txt"), format!("../escape|payload.exe|{digest}\n")).unwrap();
        let updates = Updates::with_store(dir.clone(), store);
        assert!(updates.pending().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
