//! Streamed file send and fetch with progress, resume, cancel and digest
//! verification. Received files are written with normal permissions and are
//! never executed.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::naming::{constant_time_eq, digest_matches, is_safe_name, percent_encode};
use crate::state::Paths;
use crate::transport::{Message, Session};

pub const CHUNK: usize = 16 * 1024;
pub const PROGRESS_EVERY: u64 = 64 * 1024;
pub const MAX_FILE_SIZE: u64 = 16 * 1024 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum TransferOutcome {
    Verified { local: String, remote: String },
    Mismatch { local: String, remote: String },
    Cancelled,
    Error(String),
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

pub fn sha256_file(path: &Path) -> io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        total += read as u64;
    }
    Ok((hex::encode(hasher.finalize()), total))
}

fn sha256_of_path(path: &Path) -> io::Result<String> {
    Ok(sha256_file(path)?.0)
}

/// Open the `.part` file for writing without following a symlink, so a
/// pre-planted link in the receive folder cannot redirect the write.
fn open_receive_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.create(true).write(true).read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(0o400000); // O_NOFOLLOW
    }
    options.open(path)
}

/// Publish a verified partial file without ever replacing an existing path.
/// A hard link in the same receive directory is atomic and fails with
/// AlreadyExists if another file (including a symlink) appeared meanwhile.
fn finalize_received_file(part: &Path, destination: &Path) -> io::Result<()> {
    fs::hard_link(part, destination)?;
    // The destination is already atomically published. A cleanup failure may
    // leave a harmless duplicate .part file, but must not report the transfer
    // as failed after the verified destination is available.
    let _ = fs::remove_file(part);
    Ok(())
}

fn destination_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Receiver side of `send`.
pub fn serve_send(
    session: &mut Session,
    paths: &Paths,
    name: &str,
    size: u64,
    resume: bool,
    slow_ms: u64,
) -> io::Result<()> {
    if !is_safe_name(name) {
        session.send_text("ERROR invalid file name")?;
        return Ok(());
    }
    if size > MAX_FILE_SIZE {
        session.send_text("ERROR file is too large")?;
        return Ok(());
    }
    paths.ensure_data()?;
    let part = paths.received.join(format!("{name}.part"));
    let final_path = paths.received.join(name);
    if destination_exists(&final_path)? {
        session.send_text("ERROR destination already exists")?;
        return Ok(());
    }
    let existing = if resume && part.exists() {
        fs::metadata(&part).map(|meta| meta.len()).unwrap_or(0)
    } else {
        0
    };
    let offset = if existing > 0 && existing <= size { existing } else { 0 };
    let mut file = open_receive_file(&part)?;
    if offset == 0 {
        file.set_len(0)?;
    } else {
        file.set_len(offset)?;
    }
    file.seek(SeekFrom::Start(offset))?;
    session.send_text(&format!("READY {offset} {size}"))?;
    let mut received = offset;
    loop {
        match session.recv()? {
            Message::Data(bytes) => {
                if received.saturating_add(bytes.len() as u64) > size {
                    let _ = file.flush();
                    let _ = session.send_text("ERROR received more data than declared");
                    return Ok(());
                }
                file.write_all(&bytes)?;
                received += bytes.len() as u64;
                if slow_ms > 0 {
                    std::thread::sleep(Duration::from_millis(slow_ms));
                }
            }
            Message::Text(line) => {
                let line = line.trim().to_string();
                if let Some(client_digest) = line.strip_prefix("EOF ") {
                    file.flush()?;
                    drop(file);
                    let server_digest = sha256_of_path(&part)?;
                    let matched = received == size && digest_matches(client_digest, &server_digest);
                    if matched {
                        if let Err(error) = finalize_received_file(&part, &final_path) {
                            let _ = fs::remove_file(&part);
                            if error.kind() == io::ErrorKind::AlreadyExists {
                                session.send_text("ERROR destination already exists")?;
                                return Ok(());
                            }
                            return Err(error);
                        }
                        session.send_text(&format!("SHA256 {server_digest} match=1"))?;
                    } else {
                        let _ = fs::remove_file(&part);
                        session.send_text(&format!("SHA256 {server_digest} match=0"))?;
                    }
                    return Ok(());
                }
                if let Some(rest) = line.strip_prefix("ERROR ") {
                    let _ = session.send_text(&format!("ERROR {rest}"));
                    return Ok(());
                }
                let _ = session.send_text("ERROR unexpected message");
                return Ok(());
            }
        }
    }
}

/// Sender side of `fetch`.
pub fn serve_fetch(
    session: &mut Session,
    paths: &Paths,
    name: &str,
    resume: bool,
    have: u64,
    slow_ms: u64,
) -> io::Result<()> {
    if !is_safe_name(name) {
        session.send_text("ERROR invalid file name")?;
        return Ok(());
    }
    paths.ensure_data()?;
    let outbox = paths.outbox.canonicalize().unwrap_or_else(|_| paths.outbox.clone());
    let candidate = paths.outbox.join(name);
    let Ok(canonical) = candidate.canonicalize() else {
        session.send_text("ERROR file not found")?;
        return Ok(());
    };
    if !canonical.starts_with(&outbox) {
        session.send_text("ERROR file is outside the outbox")?;
        return Ok(());
    }
    let Ok(metadata) = fs::metadata(&canonical) else {
        session.send_text("ERROR file not found")?;
        return Ok(());
    };
    if !metadata.is_file() {
        session.send_text("ERROR file not found")?;
        return Ok(());
    }
    let total = metadata.len();
    if total > MAX_FILE_SIZE {
        session.send_text("ERROR file is too large")?;
        return Ok(());
    }
    let (digest, _) = sha256_file(&canonical)?;
    let offset = if resume && have > 0 && have <= total { have } else { 0 };
    session.send_text(&format!("READY {offset} {total} {digest}"))?;
    let mut file = File::open(&canonical)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut buffer = [0u8; CHUNK];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        session.send_data(&buffer[..read])?;
        if slow_ms > 0 {
            std::thread::sleep(Duration::from_millis(slow_ms));
        }
    }
    session.send_text(&format!("SHA256 {digest}"))?;
    Ok(())
}

/// Client side of `send`. `progress` is called with `(done, total)`.
pub fn client_send(
    session: &mut Session,
    device_id: &str,
    file_path: &Path,
    resume: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<TransferOutcome> {
    let name = file_path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| invalid("file has no usable name"))?
        .to_string();
    if !is_safe_name(&name) {
        return Err(invalid("file name is not safe to send"));
    }
    let metadata = fs::metadata(file_path)?;
    if !metadata.is_file() {
        return Err(invalid("not a regular file"));
    }
    let total = metadata.len();
    if total > MAX_FILE_SIZE {
        return Err(invalid("file is too large"));
    }
    let (local_digest, _) = sha256_file(file_path)?;
    session.send_text(&format!(
        "SEND id={device_id} name={} size={total} resume={}",
        percent_encode(&name),
        if resume { 1 } else { 0 }
    ))?;
    let reply = session.recv_text()?;
    if let Some(rest) = reply.strip_prefix("ERROR ") {
        return Ok(TransferOutcome::Error(rest.to_string()));
    }
    if !reply.starts_with("READY ") {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected reply to send"));
    }
    let offset = reply
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing resume offset"))?;
    if offset > total {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "resume offset is past the file end"));
    }
    let mut file = File::open(file_path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut done = offset;
    let mut last_progress: Option<u64> = None;
    if done > 0 {
        progress(done, total);
        last_progress = Some(done);
    }
    let mut buffer = [0u8; CHUNK];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Ok(TransferOutcome::Cancelled);
        }
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        session.send_data(&buffer[..read])?;
        done += read as u64;
        if done == total || last_progress.is_none_or(|last| done - last >= PROGRESS_EVERY) {
            progress(done, total);
            last_progress = Some(done);
        }
    }
    if done != total {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "file changed size during transfer"));
    }
    if cancel.load(Ordering::SeqCst) {
        return Ok(TransferOutcome::Cancelled);
    }
    if last_progress != Some(total) {
        progress(total, total);
    }
    session.send_text(&format!("EOF {local_digest}"))?;
    let final_reply = session.recv_text()?;
    if let Some(rest) = final_reply.strip_prefix("ERROR ") {
        return Ok(TransferOutcome::Error(rest.to_string()));
    }
    let Some(rest) = final_reply.strip_prefix("SHA256 ") else {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected digest reply"));
    };
    let mut parts = rest.split_whitespace();
    let remote = parts.next().unwrap_or_default().to_ascii_lowercase();
    let matched = parts.next().unwrap_or_default() == "match=1";
    if matched && digest_matches(&local_digest, &remote) {
        Ok(TransferOutcome::Verified { local: local_digest, remote })
    } else {
        Ok(TransferOutcome::Mismatch { local: local_digest, remote })
    }
}

/// Client side of `fetch`: receives into `received/<name>` via a `.part` file.
pub fn client_fetch(
    session: &mut Session,
    paths: &Paths,
    device_id: &str,
    name: &str,
    resume: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<TransferOutcome> {
    if !is_safe_name(name) {
        return Ok(TransferOutcome::Error("invalid file name".into()));
    }
    paths.ensure_data()?;
    let part = paths.received.join(format!("{name}.part"));
    let final_path = paths.received.join(name);
    if destination_exists(&final_path)? {
        return Ok(TransferOutcome::Error("destination already exists".into()));
    }
    let have = if resume && part.exists() {
        fs::metadata(&part).map(|meta| meta.len()).unwrap_or(0)
    } else {
        0
    };
    session.send_text(&format!(
        "FETCH id={device_id} name={} resume={} have={have}",
        percent_encode(name),
        if resume { 1 } else { 0 }
    ))?;
    let reply = session.recv_text()?;
    if let Some(rest) = reply.strip_prefix("ERROR ") {
        return Ok(TransferOutcome::Error(rest.to_string()));
    }
    if !reply.starts_with("READY ") {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected reply to fetch"));
    }
    let mut parts = reply.split_whitespace();
    let _ = parts.next();
    let offset = parts
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing fetch offset"))?;
    let total = parts
        .next()
        .and_then(|value| value.parse::<u64>().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing fetch size"))?;
    let remote = parts.next().unwrap_or_default().to_ascii_lowercase();
    if total > MAX_FILE_SIZE {
        return Ok(TransferOutcome::Error("file is too large".into()));
    }
    if offset > total {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "resume offset is past the file end"));
    }
    let mut file = open_receive_file(&part)?;
    if offset == 0 {
        file.set_len(0)?;
    } else {
        file.set_len(offset)?;
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut received = offset;
    let mut last_progress: Option<u64> = None;
    if received > 0 {
        progress(received, total);
        last_progress = Some(received);
    }
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Ok(TransferOutcome::Cancelled);
        }
        match session.recv()? {
            Message::Data(bytes) => {
                if received.saturating_add(bytes.len() as u64) > total {
                    let _ = file.flush();
                    drop(file);
                    let _ = fs::remove_file(&part);
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "received more data than declared"));
                }
                file.write_all(&bytes)?;
                received += bytes.len() as u64;
                if received == total || last_progress.is_none_or(|last| received - last >= PROGRESS_EVERY) {
                    progress(received, total);
                    last_progress = Some(received);
                }
            }
            Message::Text(line) => {
                if let Some(rest) = line.strip_prefix("ERROR ") {
                    let _ = file.flush();
                    return Ok(TransferOutcome::Error(rest.to_string()));
                }
                if let Some(server_digest) = line.strip_prefix("SHA256 ") {
                    let server_digest = server_digest.trim().to_ascii_lowercase();
                    if last_progress != Some(total) {
                        progress(total, total);
                    }
                    file.flush()?;
                    drop(file);
                    let local = sha256_of_path(&part)?;
                    if received == total
                        && constant_time_eq(&server_digest, &remote)
                        && digest_matches(&local, &server_digest)
                    {
                        if let Err(error) = finalize_received_file(&part, &final_path) {
                            let _ = fs::remove_file(&part);
                            if error.kind() == io::ErrorKind::AlreadyExists {
                                return Ok(TransferOutcome::Error("destination already exists".into()));
                            }
                            return Err(error);
                        }
                        return Ok(TransferOutcome::Verified { local, remote: server_digest });
                    }
                    let _ = fs::remove_file(&part);
                    return Ok(TransferOutcome::Mismatch { local, remote: server_digest });
                }
                return Err(io::Error::new(io::ErrorKind::InvalidData, "unexpected fetch message"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::naming::parse_kv;
    use crate::state::Identity;
    use crate::transport;
    use std::net::TcpListener;
    use std::sync::Arc;

    struct TempHome(std::path::PathBuf);

    impl TempHome {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "aether-connect-transfer-{tag}-{}",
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

    #[test]
    fn verified_receive_never_replaces_an_existing_destination() {
        let home = TempHome::new("no-overwrite");
        let part = home.0.join("report.txt.part");
        let destination = home.0.join("report.txt");
        fs::write(&part, b"new received content").unwrap();
        fs::write(&destination, b"keep the user's original").unwrap();

        let error = finalize_received_file(&part, &destination).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&destination).unwrap(), b"keep the user's original");
        assert_eq!(fs::read(&part).unwrap(), b"new received content");
    }

    #[test]
    fn verified_receive_publishes_only_after_no_clobber_link_succeeds() {
        let home = TempHome::new("no-overwrite-success");
        let part = home.0.join("report.txt.part");
        let destination = home.0.join("report.txt");
        fs::write(&part, b"verified content").unwrap();

        finalize_received_file(&part, &destination).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"verified content");
        assert!(!part.exists());
    }

    #[test]
    fn cancel_keeps_the_partial_file_and_resume_finishes_verified() {
        let server_home = TempHome::new("server-cancel");
        let client_home = TempHome::new("client-cancel");
        let server_paths = Paths::from_home(&server_home.0);
        let server_identity = Identity::load_or_create(&server_paths).unwrap();
        let server_private = server_identity.private_bytes().unwrap();
        let server_public = server_identity.public_bytes().unwrap();
        let client_identity = Identity::load_or_create(&Paths::from_home(&client_home.0)).unwrap();
        let client_private = client_identity.private_bytes().unwrap();

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let source_dir = TempHome::new("source-cancel");
        let source = source_dir.0.join("big.bin");
        let data: Vec<u8> = (0..(512 * 1024)).map(|index| (index % 251) as u8).collect();
        fs::write(&source, &data).unwrap();

        let server_paths_thread = server_paths.clone();
        let server = std::thread::spawn(move || {
            for attempt in 0..2 {
                let (stream, _) = listener.accept().unwrap();
                let mut session = transport::Session::accept(stream, &server_private).unwrap();
                let command = session.recv_text().unwrap();
                let fields = parse_kv(command.strip_prefix("SEND ").unwrap_or(""));
                let name = fields.get("name").and_then(|value| crate::naming::percent_decode(value)).unwrap();
                let size = fields.get("size").and_then(|value| value.parse::<u64>().ok()).unwrap();
                let resume = fields.get("resume").map(|value| value == "1").unwrap_or(false);
                let slow = if attempt == 0 { 4 } else { 0 };
                let _ = serve_send(&mut session, &server_paths_thread, &name, size, resume, slow);
            }
        });

        let stream = transport::tcp_connect("127.0.0.1", address.port()).unwrap();
        let mut session = transport::Session::connect(stream, &client_private, &server_public).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_hook = cancel.clone();
        let outcome = client_send(&mut session, "peer", &source, false, &cancel, &mut |done, _total| {
            if done >= PROGRESS_EVERY {
                cancel_hook.store(true, Ordering::SeqCst);
            }
        })
        .unwrap();
        assert_eq!(outcome, TransferOutcome::Cancelled);
        drop(session);
        // Let the receiver finish reading the bytes already in flight.
        std::thread::sleep(Duration::from_millis(250));
        let part = server_paths.received.join("big.bin.part");
        let partial = fs::metadata(&part).unwrap().len();
        assert!(partial > 0, "partial file should be kept for resume");
        assert!(partial < data.len() as u64, "transfer should have stopped early");
        assert!(!server_paths.received.join("big.bin").exists());

        let stream = transport::tcp_connect("127.0.0.1", address.port()).unwrap();
        let mut session = transport::Session::connect(stream, &client_private, &server_public).unwrap();
        let never = AtomicBool::new(false);
        let mut progress_calls = Vec::new();
        let outcome = client_send(&mut session, "peer", &source, true, &never, &mut |done, total| {
            progress_calls.push((done, total));
        })
        .unwrap();
        assert!(matches!(outcome, TransferOutcome::Verified { .. }), "outcome was {outcome:?}");
        assert_eq!(progress_calls.first().map(|pair| pair.0), Some(partial), "resume should start at the partial size");
        server.join().unwrap();
        assert_eq!(fs::read(server_paths.received.join("big.bin")).unwrap(), data);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(server_paths.received.join("big.bin")).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0, "received file must not be executable");
        }
    }

    #[test]
    fn client_fetch_refuses_a_peer_declared_size_above_the_cap() {
        let server_home = TempHome::new("oversize-server");
        let client_home = TempHome::new("oversize-client");
        let server_paths = Paths::from_home(&server_home.0);
        let server_identity = Identity::load_or_create(&server_paths).unwrap();
        let server_private = server_identity.private_bytes().unwrap();
        let server_public = server_identity.public_bytes().unwrap();
        let client_paths = Paths::from_home(&client_home.0);
        let client_identity = Identity::load_or_create(&client_paths).unwrap();
        let client_private = client_identity.private_bytes().unwrap();

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut session = transport::Session::accept(stream, &server_private).unwrap();
            let command = session.recv_text().unwrap();
            assert!(command.starts_with("FETCH "), "unexpected command: {command}");
            session
                .send_text(&format!("READY 0 {} {}", u64::MAX, "0".repeat(64)))
                .unwrap();
        });

        let stream = transport::tcp_connect("127.0.0.1", address.port()).unwrap();
        let mut session = transport::Session::connect(stream, &client_private, &server_public).unwrap();
        let cancel = AtomicBool::new(false);
        let outcome = client_fetch(&mut session, &client_paths, "peer", "huge.bin", false, &cancel, &mut |_, _| {}).unwrap();
        assert!(matches!(&outcome, TransferOutcome::Error(message) if message.contains("too large")), "outcome was {outcome:?}");
        server.join().unwrap();
        assert!(!client_paths.received.join("huge.bin.part").exists());
    }

    #[cfg(unix)]
    #[test]
    fn receive_file_refuses_a_symlink_at_the_part_path() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("aether-connect-symlink-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let target = base.join("target.txt");
        fs::write(&target, b"keep").unwrap();
        let part = base.join("incoming.bin.part");
        symlink(&target, &part).unwrap();
        assert!(open_receive_file(&part).is_err(), "a symlink at the .part path must be refused");
        assert_eq!(fs::read(&target).unwrap(), b"keep");
        let _ = fs::remove_dir_all(&base);
    }
}
