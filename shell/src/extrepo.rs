//! Remote extension repository (mission 53).
//!
//! A repository is two signed files and one file per extension:
//!
//! * `index.toml` — a small line format: `repo=`, then one `extension=` line
//!   per package with `id|name|version|file|sha256`.
//! * `index.sig` — the Ed25519 signature of the exact `index.toml` bytes, hex.
//! * `<file>.aether` — the manifest, named by the index.
//!
//! The shell fetches them through `curl`, verifies the signature over the exact
//! index bytes against a pinned key, then checks each package's SHA-256 before
//! it installs anything. A bad signature, a changed index or a digest mismatch
//! is a refusal with a reason; nothing is written.
//!
//! The key is not shipped here: this build has no published repository. The Hub
//! takes a URL and the hex key that goes with it, and stores them in
//! `repository.conf`. Transport is `curl` because this build links no TLS
//! client; the URL is limited to http and https.

use std::path::Path;
use std::process::Command;

use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::extensions::Extensions;
use crate::sdk::Manifest;

/// Largest file the repository may serve, in bytes.
pub const MAX_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub file: String,
    pub sha256: String,
}

impl Entry {
    pub fn label(&self) -> String {
        format!("{} {} · {}", self.name, self.version, self.id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Index {
    pub repo: String,
    pub entries: Vec<Entry>,
}

impl Index {
    /// The line format the repository signs. `render` is canonical so a test
    /// or a publisher can sign exactly what the shell will read.
    pub fn render(&self) -> String {
        let mut out = String::from("# Aether extension repository\n");
        out.push_str(&format!("repo={}\n", self.repo));
        for entry in &self.entries {
            out.push_str(&format!(
                "extension={}|{}|{}|{}|{}\n",
                entry.id, entry.name, entry.version, entry.file, entry.sha256
            ));
        }
        out
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut repo = String::new();
        let mut entries = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            match key.trim() {
                "repo" => repo = value.trim().to_string(),
                "extension" => {
                    let parts: Vec<&str> = value.split('|').collect();
                    if parts.len() != 5 {
                        return Err("An index line is extension=id|Name|version|file|sha256.".into());
                    }
                    let entry = Entry {
                        id: parts[0].trim().into(),
                        name: parts[1].trim().into(),
                        version: parts[2].trim().into(),
                        file: parts[3].trim().into(),
                        sha256: parts[4].trim().into(),
                    };
                    if !entry.file.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_')) {
                        return Err(format!("{} names a file the repository may not serve.", entry.file));
                    }
                    if entry.sha256.len() != 64 || !entry.sha256.chars().all(|ch| ch.is_ascii_hexdigit()) {
                        return Err(format!("{} has no valid SHA-256 in the index.", entry.id));
                    }
                    entries.push(entry);
                }
                _ => {}
            }
        }
        if repo.trim().is_empty() {
            return Err("The index does not name its repository.".into());
        }
        Ok(Self { repo, entries })
    }
}

#[derive(Clone, Debug)]
pub struct Repository {
    pub url: String,
    /// Hex Ed25519 public key that signs this repository's index.
    pub key: String,
    pub index: Option<Index>,
    pub notice: Option<String>,
}

impl Default for Repository {
    fn default() -> Self {
        Self::new()
    }
}

impl Repository {
    pub fn new() -> Self {
        Self { url: String::new(), key: String::new(), index: None, notice: None }
    }

    /// Fetch and verify the index. The index is replaced only when the
    /// signature over the exact bytes verifies.
    pub fn fetch(&mut self) -> Result<usize, String> {
        // A failed refresh must not leave an old index looking current, so the
        // list is dropped before anything is fetched.
        self.index = None;
        let base = self.url.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            return Err("Set a repository URL first.".into());
        }
        if !(base.starts_with("https://") || base.starts_with("http://")) {
            return Err("A repository URL starts with https:// or http://.".into());
        }
        if self.key.trim().is_empty() {
            return Err("Paste the repository's hex public key first.".into());
        }
        let index_bytes = curl(&format!("{base}/index.toml"))?;
        let signature = curl(&format!("{base}/index.sig"))?;
        let signature = String::from_utf8(signature).map_err(|_| "The index signature is not text.".to_string())?;
        verify(&index_bytes, signature.trim(), self.key.trim())?;
        let text = String::from_utf8(index_bytes).map_err(|_| "The repository index is not UTF-8 text.".to_string())?;
        let index = Index::parse(&text)?;
        let count = index.entries.len();
        self.notice = Some(format!("{} extension(s) in {}.", count, index.repo));
        self.index = Some(index);
        Ok(count)
    }

    /// Download one package, check its digest against the verified index, parse
    /// the manifest and only then install it.
    pub fn install(&mut self, id: &str, extensions: &mut Extensions) -> Result<String, String> {
        let base = self.url.trim().trim_end_matches('/').to_string();
        let entry = self
            .index
            .as_ref()
            .ok_or("Fetch the repository before installing.")?
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
            .ok_or_else(|| format!("{id} is not in the fetched index."))?;
        let bytes = curl(&format!("{base}/{}", entry.file))?;
        let digest = hex::encode(Sha256::digest(&bytes));
        if !digest.eq_ignore_ascii_case(entry.sha256.trim()) {
            return Err(format!("{} does not match the index digest; nothing was installed.", entry.file));
        }
        let text = String::from_utf8(bytes).map_err(|_| "The extension file is not text.".to_string())?;
        let manifest = Manifest::parse(&text)?;
        if manifest.id != entry.id {
            return Err("The package id does not match the index; nothing was installed.".into());
        }
        extensions.install(manifest.clone())?;
        let message = format!("{} {} installed.", manifest.name, manifest.version);
        self.notice = Some(message.clone());
        Ok(message)
    }

    pub fn render(&self) -> String {
        format!("# Aether extension repository\nurl={}\nkey={}\n", self.url, self.key)
    }

    pub fn parse(text: &str) -> Self {
        let mut repository = Repository::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            match key.trim() {
                "url" => repository.url = value.trim().into(),
                "key" => repository.key = value.trim().into(),
                _ => {}
            }
        }
        repository
    }

    pub fn load(path: &Path) -> Self {
        Self::parse(&std::fs::read_to_string(path).unwrap_or_default())
    }

    pub fn save(&self, path: &Path) {
        let _ = std::fs::write(path, self.render());
    }

    pub fn status(&self) -> String {
        match &self.index {
            Some(index) => format!("{} · {} extension(s)", index.repo, index.entries.len()),
            None => "No repository fetched yet.".into(),
        }
    }
}

/// Fetch bytes through the system `curl`. This build links no TLS client, so
/// the documented bridge is used, and only http and https are allowed.
fn curl(url: &str) -> Result<Vec<u8>, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only http and https URLs are fetched.".into());
    }
    let limit = MAX_BYTES.to_string();
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "20",
            "--max-redirs",
            "5",
            "--proto",
            "=http,https",
            "--proto-redir",
            "=http,https",
            "--max-filesize",
            limit.as_str(),
            url,
        ])
        .output()
        .map_err(|error| format!("curl could not start: {error}"))?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if why.is_empty() { format!("The repository did not answer ({url}).") } else { format!("The repository did not answer: {why}") });
    }
    if output.stdout.len() > MAX_BYTES {
        return Err(format!("The repository sent more than {} KB.", MAX_BYTES / 1024));
    }
    Ok(output.stdout)
}

/// Verify a hex Ed25519 signature over the exact index bytes.
pub fn verify(index: &[u8], signature_hex: &str, key_hex: &str) -> Result<(), String> {
    let key_bytes = hex::decode(key_hex.trim()).map_err(|_| "The repository key is not hexadecimal.".to_string())?;
    let key: [u8; 32] = key_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "An Ed25519 public key is 32 bytes (64 hex characters).".to_string())?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| "The repository key is not a valid Ed25519 public key.".to_string())?;
    let signature_bytes = hex::decode(signature_hex.trim()).map_err(|_| "The index signature is not hexadecimal.".to_string())?;
    let signature: [u8; 64] = signature_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "An Ed25519 signature is 64 bytes (128 hex characters).".to_string())?;
    key.verify_strict(index, &Signature::from_bytes(&signature))
        .map_err(|_| "The index signature does not match the key; nothing was fetched.".to_string())
}

/// A tiny HTTP server for tests and self-checks. It serves one folder over
/// 127.0.0.1 and stops when the port is closed. Not used by the shell itself.
#[doc(hidden)]
pub mod testsupport {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::thread::JoinHandle;

    /// Returns the base URL and the handle. Drop the handle by joining it after
    /// the last request; the thread ends when the listener is dropped.
    pub fn serve(dir: &Path) -> Result<(String, JoinHandle<()>), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let port = listener.local_addr().map_err(|error| error.to_string())?.port();
        let root = dir.to_path_buf();
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut buffer = [0u8; 2048];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]).to_string();
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .trim_start_matches('/')
                    .to_string();
                let file = safe_path(&root, &path);
                match file.and_then(|path| std::fs::read(path).ok()) {
                    Some(body) => {
                        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                        let _ = stream.write_all(&body);
                    }
                    None => {
                        let _ = write!(stream, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            }
        });
        Ok((format!("http://127.0.0.1:{port}"), handle))
    }

    fn safe_path(root: &Path, name: &str) -> Option<PathBuf> {
        if name.is_empty() || name.contains("..") || name.contains('/') || name.contains('\\') {
            return None;
        }
        Some(root.join(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn signer() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn manifest_text() -> String {
        Manifest::new("aether.hello", "Hello", "1.0.0")
            .action("greet", "Say hello", crate::sdk::Primitive::Notify)
            .render()
    }

    fn digest(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    /// Build a signed repository in `dir`, written the way a publisher would.
    fn publish(dir: &Path) {
        let manifest = manifest_text();
        let index = Index {
            repo: "Aether Extensions".into(),
            entries: vec![Entry {
                id: "aether.hello".into(),
                name: "Hello".into(),
                version: "1.0.0".into(),
                file: "hello.aether".into(),
                sha256: digest(manifest.as_bytes()),
            }],
        };
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("index.toml"), index.render()).unwrap();
        std::fs::write(dir.join("hello.aether"), &manifest).unwrap();
        let signature = signer().sign(index.render().as_bytes());
        std::fs::write(dir.join("index.sig"), hex::encode(signature.to_bytes())).unwrap();
    }

    fn sandbox(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("aether-repo-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn index_round_trips_and_refuses_bad_lines() {
        let index = Index {
            repo: "Aether Extensions".into(),
            entries: vec![Entry {
                id: "aether.hello".into(),
                name: "Hello".into(),
                version: "1.0.0".into(),
                file: "hello.aether".into(),
                sha256: "a".repeat(64),
            }],
        };
        let back = Index::parse(&index.render()).unwrap();
        assert_eq!(back, index);
        assert!(Index::parse("extension=x|X|1|../../etc/passwd|").is_err());
        assert!(Index::parse("repo= R\n").unwrap().entries.is_empty());
        assert!(Index::parse("extension=x|X|1|a.aether|nope\n").is_err());
    }

    #[test]
    fn signature_covers_the_exact_index_bytes() {
        let key = signer();
        let bytes = b"repo=A\n";
        let signature = key.sign(bytes);
        let public = hex::encode(key.verifying_key().to_bytes());
        assert!(verify(bytes, &hex::encode(signature.to_bytes()), &public).is_ok());
        assert!(verify(b"repo=B\n", &hex::encode(signature.to_bytes()), &public).is_err());
        assert!(verify(bytes, "zz", &public).is_err());
        assert!(verify(bytes, &hex::encode(signature.to_bytes()), "00").is_err());
    }

    #[test]
    fn a_real_http_fetch_verifies_then_installs() {
        let repo_dir = sandbox("fetch");
        publish(&repo_dir);
        let (url, handle) = testsupport::serve(&repo_dir).expect("server");
        let mut repository = Repository::new();
        repository.url = url.clone();
        repository.key = hex::encode(signer().verifying_key().to_bytes());
        assert_eq!(repository.fetch().expect("fetch"), 1);
        assert_eq!(repository.index.as_ref().unwrap().repo, "Aether Extensions");

        let install_dir = sandbox("install");
        let mut extensions = Extensions::new(install_dir.clone());
        let message = repository.install("aether.hello", &mut extensions).expect("install");
        assert!(message.contains("Hello"));
        assert!(extensions.get("aether.hello").is_some());
        assert!(install_dir.join("aether.hello.aether").exists());

        drop(handle);
        let _ = std::fs::remove_dir_all(repo_dir);
        let _ = std::fs::remove_dir_all(install_dir);
    }

    #[test]
    fn a_tampered_index_or_package_is_refused() {
        let repo_dir = sandbox("tamper");
        publish(&repo_dir);
        let (url, handle) = testsupport::serve(&repo_dir).expect("server");
        let mut repository = Repository::new();
        repository.url = url.clone();
        repository.key = hex::encode(signer().verifying_key().to_bytes());

        let text = std::fs::read_to_string(repo_dir.join("index.toml")).unwrap();
        std::fs::write(repo_dir.join("index.toml"), text.replace("Hello", "Evil")).unwrap();
        assert!(repository.fetch().unwrap_err().contains("signature"));
        assert!(repository.index.is_none());

        drop(handle);
        let _ = std::fs::remove_dir_all(repo_dir);

        let repo_dir = sandbox("tamper2");
        publish(&repo_dir);
        let (url, handle) = testsupport::serve(&repo_dir).expect("server");
        repository.url = url;
        repository.fetch().unwrap();
        std::fs::write(repo_dir.join("hello.aether"), Manifest::new("aether.hello", "Swapped", "9.9.9").render()).unwrap();
        let install_dir = sandbox("tamper2-install");
        let mut extensions = Extensions::new(install_dir.clone());
        assert!(repository.install("aether.hello", &mut extensions).unwrap_err().contains("digest"));
        assert!(extensions.get("aether.hello").is_none());

        drop(handle);
        let _ = std::fs::remove_dir_all(repo_dir);
        let _ = std::fs::remove_dir_all(install_dir);
    }

    #[test]
    fn missing_url_or_key_is_a_stated_refusal() {
        let mut repository = Repository::new();
        assert!(repository.fetch().unwrap_err().contains("URL"));
        repository.url = "file:///tmp/repo".into();
        assert!(repository.fetch().unwrap_err().contains("https"));
        repository.url = "https://example.invalid/repo".into();
        assert!(repository.fetch().unwrap_err().contains("key"));
        assert!(repository.install("x", &mut Extensions::new(std::env::temp_dir())).unwrap_err().contains("Fetch"));
    }

    #[test]
    fn repository_settings_round_trip() {
        let mut repository = Repository::new();
        repository.url = "https://example.test/repo".into();
        repository.key = "ab".repeat(32);
        let path = sandbox("conf").join("repository.conf");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        repository.save(&path);
        let back = Repository::load(&path);
        assert_eq!(back.url, repository.url);
        assert_eq!(back.key, repository.key);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
