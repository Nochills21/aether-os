//! Private state: identity key, paired devices and pending pairing code.
//!
//! Everything lives under `~/.config/aether/connect/` with directory mode 0700
//! and file mode 0600. The outbox and received files live under
//! `~/.local/share/aether/connect/`.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use snow::Builder;

use crate::naming::{canonical_enabled, is_valid_id};
use crate::transport::noise_params;

pub const MAX_PAIRING_ATTEMPTS: u8 = 5;

#[derive(Clone, Debug)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    pub devices: PathBuf,
    pub outbox: PathBuf,
    pub received: PathBuf,
}

impl Paths {
    pub fn from_home(home: &Path) -> Self {
        let config = home.join(".config").join("aether").join("connect");
        let data = home.join(".local").join("share").join("aether").join("connect");
        Self {
            devices: config.join("devices"),
            outbox: data.join("outbox"),
            received: data.join("received"),
            config,
            data,
        }
    }

    pub fn current() -> Self {
        Self::from_home(&home_dir())
    }

    pub fn identity_file(&self) -> PathBuf {
        self.config.join("identity.key")
    }

    pub fn pending_file(&self) -> PathBuf {
        self.config.join("pending.json")
    }

    pub fn device_file(&self, id: &str) -> PathBuf {
        self.devices.join(format!("{id}.json"))
    }

    pub fn ensure_config(&self) -> io::Result<()> {
        create_private_dir(&self.config)?;
        create_private_dir(&self.devices)
    }

    pub fn ensure_data(&self) -> io::Result<()> {
        create_private_dir(&self.data)?;
        create_private_dir(&self.outbox)?;
        create_private_dir(&self.received)
    }
}

pub fn home_dir() -> PathBuf {
    for name in ["HOME", "USERPROFILE"] {
        if let Ok(value) = std::env::var(name) {
            if !value.trim().is_empty() {
                return PathBuf::from(value);
            }
        }
    }
    PathBuf::from(".")
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        // Open the directory itself without following a final symlink, then
        // chmod the opened inode rather than resolving the pathname again.
        let directory = OpenOptions::new()
            .read(true)
            .custom_flags(0o200000 | 0o400000) // O_DIRECTORY | O_NOFOLLOW
            .open(path)?;
        if !directory.metadata()?.is_dir() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "private state path is not a directory"));
        }
        directory.set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.file_type().is_dir() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "private state path must be a real directory"));
        }
    }
    Ok(())
}

const MAX_IDENTITY_BYTES: u64 = 1024;
const MAX_DEVICE_RECORD_BYTES: u64 = 64 * 1024;
const MAX_PENDING_BYTES: u64 = 16 * 1024;

/// Read private JSON/state without following a final symlink or allocating
/// from an attacker-controlled file length. On Unix, repair permissions on
/// the opened inode rather than chmodding the pathname.
fn read_private_file(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(0o400000); // O_NOFOLLOW
    }
    let mut file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "private state path is not a regular file"));
    }
    if file.metadata()?.len() > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("private state file exceeds {limit} bytes")));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("private state file exceeds {limit} bytes")));
    }
    Ok(bytes)
}

/// Write a file atomically with mode 0600 on Unix.
pub fn write_private(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        create_private_dir(parent)?;
    }
    let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("aether");
    // Use an unpredictable sibling path and O_EXCL semantics. A predictable
    // temp name opened with truncate could follow a pre-created symlink.
    let (temporary, mut file) = {
        let mut created = None;
        for _ in 0..8 {
            let mut random = [0u8; 16];
            getrandom::getrandom(&mut random)
                .map_err(|error| io::Error::new(io::ErrorKind::Other, error.to_string()))?;
            let candidate = path.with_file_name(format!(
                ".{name}.{}.{}.tmp",
                std::process::id(),
                hex::encode(random)
            ));
            let mut options = OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
                options.custom_flags(0o400000); // O_NOFOLLOW
            }
            match options.open(&candidate) {
                Ok(file) => {
                    created = Some((candidate, file));
                    break;
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        created.ok_or_else(|| io::Error::new(io::ErrorKind::AlreadyExists, "could not allocate a unique private temporary file"))?
    };
    file.write_all(data)?;
    file.flush()?;
    drop(file);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600))?;
    }
    if let Err(error) = fs::rename(&temporary, path) {
        // Never delete the old state file merely because replacement failed.
        // Preserve the previous identity/record and discard only our temp.
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Identity {
    pub private_key: String,
    pub public_key: String,
}

impl Identity {
    pub fn load_or_create(paths: &Paths) -> io::Result<Self> {
        // Re-assert private directory permissions on every invocation, not
        // only when generating a new identity.
        paths.ensure_config()?;
        let file = paths.identity_file();
        match read_private_file(&file, MAX_IDENTITY_BYTES) {
            Ok(bytes) => {
                let identity: Identity = serde_json::from_slice(&bytes)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("identity.key: {error}")))?;
                identity.private_bytes()?;
                identity.public_bytes()?;
                return Ok(identity);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let keypair = Builder::new(noise_params())
            .generate_keypair()
            .map_err(|error| io::Error::new(io::ErrorKind::Other, format!("key generation failed: {error}")))?;
        let identity = Self {
            private_key: hex::encode(keypair.private),
            public_key: hex::encode(keypair.public),
        };
        let json = serde_json::to_vec_pretty(&identity)
            .map_err(|error| io::Error::new(io::ErrorKind::Other, error.to_string()))?;
        write_private(&file, &json)?;
        Ok(identity)
    }

    pub fn private_bytes(&self) -> io::Result<[u8; 32]> {
        decode_key(&self.private_key)
    }

    pub fn public_bytes(&self) -> io::Result<[u8; 32]> {
        decode_key(&self.public_key)
    }
}

fn decode_key(text: &str) -> io::Result<[u8; 32]> {
    let bytes = hex::decode(text)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("key is not hex: {error}")))?;
    if bytes.len() != 32 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "key is not 32 bytes"));
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes);
    Ok(key)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub os: String,
    pub addr: String,
    pub port: u16,
    pub public_key: String,
    pub fingerprint: String,
    pub quality: u8,
    pub transports: Vec<String>,
    pub paired: bool,
    pub connected: bool,
    pub enabled: Vec<String>,
    pub battery: Option<u8>,
}

impl DeviceRecord {
    pub fn cap_enabled(&self, capability: &str) -> bool {
        self.enabled.iter().any(|item| item == capability)
    }

    pub fn set_cap(&mut self, capability: &str, enabled: bool) {
        let mut current = self.enabled.clone();
        current.retain(|item| item != capability);
        if enabled {
            current.push(capability.to_string());
        }
        self.enabled = canonical_enabled(&current);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PendingPair {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub os: String,
    pub addr: String,
    pub port: u16,
    pub public_key: String,
    pub fingerprint: String,
    pub code: String,
    pub attempts: u8,
}

pub fn load_device(paths: &Paths, id: &str) -> io::Result<Option<DeviceRecord>> {
    if !is_valid_id(id) {
        return Ok(None);
    }
    let file = paths.device_file(id);
    let bytes = match read_private_file(&file, MAX_DEVICE_RECORD_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut record: DeviceRecord = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("device record: {error}")))?;
    if record.id != id {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "device record id does not match its file name"));
    }
    let public_key = decode_key(&record.public_key)?;
    record.fingerprint = crate::naming::fingerprint(&public_key);
    record.enabled = canonical_enabled(&record.enabled);
    Ok(Some(record))
}

pub fn save_device(paths: &Paths, device: &DeviceRecord) -> io::Result<()> {
    if !is_valid_id(&device.id) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid device id"));
    }
    let mut record = device.clone();
    record.enabled = canonical_enabled(&record.enabled);
    paths.ensure_config()?;
    let json = serde_json::to_vec_pretty(&record)
        .map_err(|error| io::Error::new(io::ErrorKind::Other, error.to_string()))?;
    write_private(&paths.device_file(&record.id), &json)
}

pub fn remove_device(paths: &Paths, id: &str) -> io::Result<()> {
    if !is_valid_id(id) {
        return Ok(());
    }
    match fs::remove_file(paths.device_file(id)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn load_devices(paths: &Paths) -> io::Result<Vec<DeviceRecord>> {
    paths.ensure_config()?;
    let mut devices = Vec::new();
    for entry in fs::read_dir(&paths.devices)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        let Some(expected_id) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if !is_valid_id(expected_id) {
            continue;
        }
        let Ok(bytes) = read_private_file(&path, MAX_DEVICE_RECORD_BYTES) else {
            continue;
        };
        if let Ok(mut record) = serde_json::from_slice::<DeviceRecord>(&bytes) {
            if record.id != expected_id {
                continue;
            }
            let Ok(public_key) = decode_key(&record.public_key) else {
                continue;
            };
            record.fingerprint = crate::naming::fingerprint(&public_key);
            record.enabled = canonical_enabled(&record.enabled);
            devices.push(record);
        }
    }
    devices.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(devices)
}

pub fn load_pending(paths: &Paths) -> io::Result<Option<PendingPair>> {
    let file = paths.pending_file();
    let bytes = match read_private_file(&file, MAX_PENDING_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let pending: PendingPair = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("pending.json: {error}")))?;
    if !is_valid_id(&pending.id) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "pending pairing record has an invalid device id"));
    }
    decode_key(&pending.public_key)?;
    Ok(Some(pending))
}

pub fn save_pending(paths: &Paths, pending: &PendingPair) -> io::Result<()> {
    paths.ensure_config()?;
    let json = serde_json::to_vec_pretty(pending)
        .map_err(|error| io::Error::new(io::ErrorKind::Other, error.to_string()))?;
    write_private(&paths.pending_file(), &json)
}

pub fn clear_pending(paths: &Paths) -> io::Result<()> {
    match fs::remove_file(paths.pending_file()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Count a wrong confirmation code. Returns the remaining attempts, or `None`
/// when the pending code was cleared after the limit.
pub fn record_failed_confirm(paths: &Paths) -> io::Result<Option<u8>> {
    let Some(mut pending) = load_pending(paths)? else {
        return Ok(None);
    };
    pending.attempts = pending.attempts.saturating_add(1);
    if pending.attempts >= MAX_PAIRING_ATTEMPTS {
        clear_pending(paths)?;
        Ok(None)
    } else {
        save_pending(paths, &pending)?;
        Ok(Some(MAX_PAIRING_ATTEMPTS - pending.attempts))
    }
}

/// Best-effort local IPv4 address for discovery beacons.
pub fn local_ipv4() -> String {
    if let Ok(socket) = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
        if socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).is_ok() {
            if let Ok(address) = socket.local_addr() {
                let ip = address.ip();
                if !ip.is_unspecified() {
                    return ip.to_string();
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

pub fn discovery_port() -> u16 {
    std::env::var("AETHER_CONNECT_DISCOVERY_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(crate::discovery::DEFAULT_DISCOVERY_PORT)
}

pub fn discovery_timeout_ms(default_ms: u64) -> Duration {
    let millis = std::env::var("AETHER_CONNECT_DISCOVERY_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default_ms)
        .min(5_000);
    Duration::from_millis(millis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::naming::default_enabled;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    struct TempHome(PathBuf);

    impl TempHome {
        fn new(tag: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "aether-connect-test-{tag}-{}-{id}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_device(id: &str) -> DeviceRecord {
        DeviceRecord {
            id: id.to_string(),
            name: "Pixel 8".into(),
            kind: "phone".into(),
            os: "android".into(),
            addr: "192.168.1.23".into(),
            port: 41338,
            public_key: "aa".repeat(32),
            fingerprint: "AA:BB".into(),
            quality: 86,
            transports: vec!["wifi".into()],
            paired: true,
            connected: false,
            enabled: default_enabled(),
            battery: Some(64),
        }
    }

    #[test]
    fn paths_match_the_documented_layout() {
        let home = Path::new("/home/tester");
        let paths = Paths::from_home(home);
        assert_eq!(paths.config, home.join(".config/aether/connect"));
        assert_eq!(paths.devices, home.join(".config/aether/connect/devices"));
        assert_eq!(paths.outbox, home.join(".local/share/aether/connect/outbox"));
        assert_eq!(paths.received, home.join(".local/share/aether/connect/received"));
    }

    #[test]
    fn identity_is_created_private_and_reloaded() {
        let home = TempHome::new("identity");
        let paths = Paths::from_home(&home.0);
        let first = Identity::load_or_create(&paths).unwrap();
        assert_eq!(first.private_bytes().unwrap().len(), 32);
        assert_eq!(first.public_bytes().unwrap().len(), 32);
        let second = Identity::load_or_create(&paths).unwrap();
        assert_eq!(first.public_key, second.public_key);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(paths.identity_file()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
            let dir_mode = fs::metadata(&paths.config).unwrap().permissions().mode() & 0o777;
            assert_eq!(dir_mode, 0o700);
        }
    }

    #[cfg(unix)]
    #[test]
    fn private_writer_does_not_follow_a_precreated_temporary_symlink() {
        use std::os::unix::fs::symlink;
        let home = TempHome::new("writer-symlink");
        let target = home.0.join("identity.key");
        let outside = home.0.join("protected.txt");
        let predictable_temp = home.0.join(".identity.key.tmp");
        fs::write(&outside, b"keep this file").unwrap();
        symlink(&outside, &predictable_temp).unwrap();

        write_private(&target, b"new private state").unwrap();

        assert_eq!(fs::read(&outside).unwrap(), b"keep this file");
        assert_eq!(fs::read(&target).unwrap(), b"new private state");
        assert!(fs::symlink_metadata(&predictable_temp).unwrap().file_type().is_symlink());
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn loading_an_existing_identity_repairs_its_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let home = TempHome::new("identity-permissions");
        let paths = Paths::from_home(&home.0);
        let identity = Identity::load_or_create(&paths).unwrap();
        fs::set_permissions(paths.identity_file(), fs::Permissions::from_mode(0o644)).unwrap();

        let loaded = Identity::load_or_create(&paths).unwrap();
        assert_eq!(loaded.public_key, identity.public_key);
        assert_eq!(fs::metadata(paths.identity_file()).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(&paths.config).unwrap().permissions().mode() & 0o777, 0o700);
    }

    #[cfg(unix)]
    #[test]
    fn loading_an_identity_rejects_a_symlink_without_reading_its_target() {
        use std::os::unix::fs::symlink;
        let home = TempHome::new("identity-symlink");
        let paths = Paths::from_home(&home.0);
        paths.ensure_config().unwrap();
        let outside = home.0.join("outside.key");
        fs::write(&outside, b"not an identity").unwrap();
        symlink(&outside, paths.identity_file()).unwrap();

        let error = Identity::load_or_create(&paths).unwrap_err();
        assert!(
            error.kind() == io::ErrorKind::PermissionDenied
                || error.kind() == io::ErrorKind::FilesystemLoop,
            "{error}"
        );
        assert_eq!(fs::read(&outside).unwrap(), b"not an identity");
        assert!(fs::symlink_metadata(paths.identity_file()).unwrap().file_type().is_symlink());
    }

    #[cfg(unix)]
    #[test]
    fn private_directory_helper_refuses_symlink_targets_without_chmodding_them() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let home = TempHome::new("private-dir-symlink");
        let external = home.0.join("external");
        fs::create_dir(&external).unwrap();
        fs::set_permissions(&external, fs::Permissions::from_mode(0o755)).unwrap();
        let linked = home.0.join("received");
        symlink(&external, &linked).unwrap();

        let error = create_private_dir(&linked).unwrap_err();
        assert!(error.kind() == io::ErrorKind::FilesystemLoop || error.kind() == io::ErrorKind::NotADirectory || error.kind() == io::ErrorKind::InvalidInput, "{error}");
        assert_eq!(fs::metadata(&external).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(fs::symlink_metadata(&linked).unwrap().file_type().is_symlink());
    }

    #[test]
    fn devices_default_to_battery_only_and_revoke_removes_the_record() {
        let home = TempHome::new("devices");
        let paths = Paths::from_home(&home.0);
        let mut device = sample_device("phone");
        assert!(!device.cap_enabled("files"));
        assert!(device.cap_enabled("battery"));
        assert!(!device.cap_enabled("clipboard"));
        device.set_cap("clipboard", true);
        device.set_cap("files", false);
        assert_eq!(device.enabled, vec!["clipboard".to_string(), "battery".to_string()]);
        save_device(&paths, &device).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(paths.device_file("phone")).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let loaded = load_device(&paths, "phone").unwrap().unwrap();
        assert_eq!(loaded.enabled, vec!["clipboard".to_string(), "battery".to_string()]);
        assert_eq!(load_devices(&paths).unwrap().len(), 1);
        remove_device(&paths, "phone").unwrap();
        assert!(load_device(&paths, "phone").unwrap().is_none());
        assert!(load_devices(&paths).unwrap().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn device_and_pending_loaders_reject_symlink_files() {
        use std::os::unix::fs::symlink;
        let home = TempHome::new("state-file-symlink");
        let paths = Paths::from_home(&home.0);
        paths.ensure_config().unwrap();

        let outside_device = home.0.join("outside-device.json");
        fs::write(&outside_device, serde_json::to_vec(&sample_device("phone")).unwrap()).unwrap();
        symlink(&outside_device, paths.device_file("phone")).unwrap();
        assert!(load_device(&paths, "phone").is_err());
        assert!(load_devices(&paths).unwrap().is_empty());
        assert!(fs::read(&outside_device).unwrap().len() > 0);

        let pending = PendingPair {
            id: "tab".into(),
            name: "Kitchen tablet".into(),
            kind: "tablet".into(),
            os: "android".into(),
            addr: "192.168.1.44".into(),
            port: 41338,
            public_key: "bb".repeat(32),
            fingerprint: "CC:DD".into(),
            code: "482913".into(),
            attempts: 0,
        };
        let outside_pending = home.0.join("outside-pending.json");
        fs::write(&outside_pending, serde_json::to_vec(&pending).unwrap()).unwrap();
        symlink(&outside_pending, paths.pending_file()).unwrap();
        assert!(load_pending(&paths).is_err());
    }

    #[test]
    fn device_and_pending_loaders_reject_oversized_state() {
        let home = TempHome::new("state-file-size");
        let paths = Paths::from_home(&home.0);
        paths.ensure_config().unwrap();
        fs::write(paths.device_file("large"), "x".repeat(MAX_DEVICE_RECORD_BYTES as usize + 1)).unwrap();
        assert_eq!(load_device(&paths, "large").unwrap_err().kind(), io::ErrorKind::InvalidData);

        fs::write(paths.pending_file(), "x".repeat(MAX_PENDING_BYTES as usize + 1)).unwrap();
        assert_eq!(load_pending(&paths).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[cfg(unix)]
    #[test]
    fn failed_private_state_replace_does_not_delete_the_previous_file() {
        let home = TempHome::new("write-preserve");
        let target = home.0.join("state.json");
        fs::write(&target, "old state").unwrap();
        // Make the destination a directory: rename must fail and the old
        // directory must remain. The temporary file is discarded.
        fs::remove_file(&target).unwrap();
        fs::create_dir(&target).unwrap();
        assert!(write_private(&target, b"new state").is_err());
        assert!(target.is_dir());
    }

    #[test]
    fn pending_code_is_cleared_after_five_wrong_attempts() {
        let home = TempHome::new("pending");
        let paths = Paths::from_home(&home.0);
        let pending = PendingPair {
            id: "tab".into(),
            name: "Kitchen tablet".into(),
            kind: "tablet".into(),
            os: "android".into(),
            addr: "192.168.1.44".into(),
            port: 41338,
            public_key: "bb".repeat(32),
            fingerprint: "CC:DD".into(),
            code: "482913".into(),
            attempts: 0,
        };
        save_pending(&paths, &pending).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(paths.pending_file()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        for remaining in (1..MAX_PAIRING_ATTEMPTS).rev() {
            assert_eq!(record_failed_confirm(&paths).unwrap(), Some(remaining));
            assert!(load_pending(&paths).unwrap().is_some());
        }
        assert_eq!(record_failed_confirm(&paths).unwrap(), None);
        assert!(load_pending(&paths).unwrap().is_none());
    }
}
