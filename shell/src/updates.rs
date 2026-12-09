//! Update Center (mission 51).
//!
//! Aether itself is built from this repository, so the console reports the real
//! component versions it runs with. It can also read a local update manifest
//! (`update-manifest.txt`) from a folder a person chooses; that is the only
//! update channel this build knows. With no manifest it says so. It never
//! invents an update, a download or a percentage.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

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

#[derive(Clone, Debug)]
pub struct Updates {
    pub source: PathBuf,
    pub last: Option<Check>,
    pub history: Vec<Check>,
    pub notice: Option<String>,
}

impl Updates {
    pub fn new(source: PathBuf) -> Self {
        Self { source, last: None, history: Vec::new(), notice: None }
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

    /// Installation is not performed here: the Store owns real package work and
    /// this build has no self-updater. The button reports that plainly.
    pub fn install_note() -> &'static str {
        "Aether is installed from its source tree. Update it with the build you use, or update packages in the Store. This build does not replace its own files."
    }

    pub fn render(&self) -> String {
        match &self.last {
            None => "# Aether updates\n# no check yet\n".into(),
            Some(check) => format!("# Aether updates\n{}|{}|{}\n", check.at_ms, check.source.replace('|', "/"), check.status.replace('|', "/")),
        }
    }

    pub fn parse(path: PathBuf, text: &str) -> Self {
        let mut updates = Updates::new(path);
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('|').collect();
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
        assert!(Updates::install_note().contains("does not replace its own files"));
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
}
