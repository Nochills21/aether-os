//! Listener mode: one or more short-lived sessions, plus a UDP beacon
//! responder for the time the listener runs. No permanent daemon.

use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::discovery::{udp_responder, Advert};
use crate::naming::{
    constant_time_eq, default_enabled, fingerprint, is_valid_id, new_pairing_code, parse_kv,
    percent_decode,
};
use crate::state::{self, DeviceRecord, Identity, Paths};
use crate::transfer;

#[derive(Clone, Debug)]
pub struct ListenConfig {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub os: String,
    pub port: u16,
    pub advertise: String,
    pub discovery_port: u16,
    pub idle_ms: u64,
    pub once: bool,
    pub slow_ms: u64,
    pub quiet: bool,
}

/// A pairing code stays valid for two minutes, and only 32 pairings may wait
/// at once, so a stall can neither grow the map nor keep a code alive forever.
const PENDING_TTL: Duration = Duration::from_secs(120);
const MAX_PENDING: usize = 32;
/// Slow down each wrong code so an attacker cannot brute-force a handshake.
const WRONG_CODE_DELAY: Duration = Duration::from_millis(250);

struct PendingEntry {
    code: String,
    attempts: u8,
    id: String,
    name: String,
    kind: String,
    os: String,
    created: Instant,
}

fn prune_pending(pending: &mut HashMap<String, PendingEntry>, now: Instant) {
    pending.retain(|_, entry| now.saturating_duration_since(entry.created) < PENDING_TTL);
}

pub fn run_listener(paths: &Paths, config: &ListenConfig) -> io::Result<i32> {
    paths.ensure_config()?;
    paths.ensure_data()?;
    let identity = Identity::load_or_create(paths)?;
    let local_public = identity.public_bytes()?;
    let listener = TcpListener::bind(("0.0.0.0", config.port))?;
    listener.set_nonblocking(true)?;
    let local_port = listener.local_addr()?.port();
    let advert = Advert {
        id: config.id.clone(),
        name: config.name.clone(),
        kind: config.kind.clone(),
        os: config.os.clone(),
        addr: config.advertise.clone(),
        port: local_port,
        public_key: hex::encode(local_public),
        fingerprint: fingerprint(&local_public),
        transports: vec!["lan".into()],
        battery: None,
        quality: 0,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let udp_handle = match UdpSocket::bind(("0.0.0.0", config.discovery_port)) {
        Ok(socket) => {
            let socket_advert = advert.clone();
            let stop_flag = stop.clone();
            Some(std::thread::spawn(move || {
                if let Err(error) = udp_responder(socket, socket_advert, stop_flag) {
                    eprintln!("aether-connect: discovery responder: {error}");
                }
            }))
        }
        Err(error) => {
            if !config.quiet {
                eprintln!("aether-connect: discovery beacon unavailable: {error}");
            }
            None
        }
    };
    if !config.quiet {
        println!(
            "listening port={local_port} id={} addr={}",
            config.id, config.advertise
        );
    }
    let mut pending: HashMap<String, PendingEntry> = HashMap::new();
    let mut last_activity = Instant::now();
    let result = loop {
        if config.idle_ms > 0 && last_activity.elapsed() >= Duration::from_millis(config.idle_ms) {
            break Ok(0);
        }
        match listener.accept() {
            Ok((stream, peer)) => {
                if !crate::is_on_link(&peer.ip().to_string()) {
                    if !config.quiet {
                        eprintln!("aether-connect: rejected off-link peer {peer}");
                    }
                    continue;
                }
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_nodelay(true);
                let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                if let Err(error) = handle_session(stream, peer, paths, &identity, &mut pending, config) {
                    if !config.quiet {
                        eprintln!("aether-connect: session ended: {error}");
                    }
                }
                if config.once {
                    break Ok(0);
                }
                last_activity = Instant::now();
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => break Err(error),
        }
    };
    stop.store(true, Ordering::SeqCst);
    if let Some(handle) = udp_handle {
        let _ = handle.join();
    }
    result
}

fn handle_session(
    stream: TcpStream,
    peer: SocketAddr,
    paths: &Paths,
    identity: &Identity,
    pending: &mut HashMap<String, PendingEntry>,
    config: &ListenConfig,
) -> io::Result<()> {
    let local_private = identity.private_bytes()?;
    let mut session = crate::transport::Session::accept(stream, &local_private)?;
    let client_public = session.remote_static;
    let client_key = hex::encode(client_public);
    let client_fingerprint = fingerprint(&client_public);
    let first = session.recv_text()?;
    let trimmed = first.trim();
    let (verb, rest) = trimmed.split_once(' ').unwrap_or((trimmed, ""));
    let fields = parse_kv(rest);
    match verb {
        "PAIR" => {
            let id = fields.get("id").cloned().unwrap_or_default();
            if !is_valid_id(&id) {
                session.send_text("ERROR invalid device id")?;
                return Ok(());
            }
            let name = fields
                .get("name")
                .and_then(|value| percent_decode(value))
                .unwrap_or_else(|| id.clone());
            let kind = fields.get("kind").cloned().unwrap_or_else(|| "laptop".into());
            let os = fields.get("os").cloned().unwrap_or_else(|| "linux".into());
            let now = Instant::now();
            prune_pending(pending, now);
            if !pending.contains_key(&client_key) && pending.len() >= MAX_PENDING {
                session.send_text("ERROR too many pairings in progress")?;
                return Ok(());
            }
            // The code is random and stays on this device's terminal. It is
            // never sent to the peer; the peer's user must read it and type it
            // back, which proves a person on this device approved the pairing.
            let code = new_pairing_code()?;
            pending.insert(
                client_key.clone(),
                PendingEntry {
                    code: code.clone(),
                    attempts: 0,
                    id: id.clone(),
                    name,
                    kind,
                    os,
                    created: now,
                },
            );
            if !config.quiet {
                println!("pairing started id={id}");
                println!("pairing code for {id}: {code}");
            }
            session.send_text("pairing=started")?;
        }
        "CONFIRM" => {
            let code = fields.get("code").cloned().unwrap_or_default();
            let Some(entry) = pending.get(&client_key) else {
                session.send_text("ERROR no pairing in progress")?;
                return Ok(());
            };
            if entry.created.elapsed() >= PENDING_TTL {
                pending.remove(&client_key);
                session.send_text("ERROR pairing expired; start again")?;
                return Ok(());
            }
            if !constant_time_eq(&entry.code, &code) {
                let attempts = entry.attempts.saturating_add(1);
                if attempts >= state::MAX_PAIRING_ATTEMPTS {
                    pending.remove(&client_key);
                    session.send_text("ERROR pairing code cleared after too many attempts")?;
                } else {
                    if let Some(entry) = pending.get_mut(&client_key) {
                        entry.attempts = attempts;
                    }
                    session.send_text(&format!(
                        "ERROR code did not match ({} attempts left)",
                        state::MAX_PAIRING_ATTEMPTS - attempts
                    ))?;
                }
                std::thread::sleep(WRONG_CODE_DELAY);
                return Ok(());
            }
            let entry = pending.remove(&client_key).expect("pending entry exists");
            let record = DeviceRecord {
                id: entry.id.clone(),
                name: entry.name,
                kind: entry.kind,
                os: entry.os,
                addr: peer.ip().to_string(),
                port: 0,
                public_key: client_key.clone(),
                fingerprint: client_fingerprint.clone(),
                quality: 80,
                transports: vec!["lan".into()],
                paired: true,
                connected: false,
                enabled: default_enabled(),
                battery: None,
            };
            state::save_device(paths, &record)?;
            if !config.quiet {
                println!("paired id={}", record.id);
            }
            session.send_text("paired=1")?;
        }
        "CONNECT" | "DISCONNECT" | "REVOKE" | "SEND" | "FETCH" => {
            let id = fields.get("id").cloned().unwrap_or_default();
            let Some(mut record) = state::load_device(paths, &id)? else {
                session.send_text("ERROR device is not paired")?;
                return Ok(());
            };
            if !record.paired
                || !constant_time_eq(&record.public_key.to_ascii_lowercase(), &client_key)
            {
                session.send_text("ERROR device key does not match")?;
                return Ok(());
            }
            match verb {
                "CONNECT" => {
                    record.connected = true;
                    state::save_device(paths, &record)?;
                    if !config.quiet {
                        println!("connected id={id}");
                    }
                    session.send_text("connected")?;
                }
                "DISCONNECT" => {
                    record.connected = false;
                    state::save_device(paths, &record)?;
                    if !config.quiet {
                        println!("disconnected id={id}");
                    }
                    session.send_text("disconnected")?;
                }
                "REVOKE" => {
                    state::remove_device(paths, &id)?;
                    if !config.quiet {
                        println!("revoked id={id}");
                    }
                    session.send_text("revoked")?;
                }
                "SEND" => {
                    if !record.connected {
                        session.send_text("ERROR device is not connected")?;
                        return Ok(());
                    }
                    if !record.cap_enabled("files") {
                        session.send_text("ERROR file transfer is not enabled")?;
                        return Ok(());
                    }
                    let name = fields
                        .get("name")
                        .and_then(|value| percent_decode(value))
                        .unwrap_or_default();
                    let size = fields.get("size").and_then(|value| value.parse::<u64>().ok()).unwrap_or(0);
                    let resume = fields.get("resume").map(|value| value == "1").unwrap_or(false);
                    transfer::serve_send(&mut session, paths, &name, size, resume, config.slow_ms)?;
                }
                "FETCH" => {
                    if !record.connected {
                        session.send_text("ERROR device is not connected")?;
                        return Ok(());
                    }
                    if !record.cap_enabled("files") {
                        session.send_text("ERROR file transfer is not enabled")?;
                        return Ok(());
                    }
                    let name = fields
                        .get("name")
                        .and_then(|value| percent_decode(value))
                        .unwrap_or_default();
                    let resume = fields.get("resume").map(|value| value == "1").unwrap_or(false);
                    let have = fields.get("have").and_then(|value| value.parse::<u64>().ok()).unwrap_or(0);
                    transfer::serve_fetch(&mut session, paths, &name, resume, have, config.slow_ms)?;
                }
                _ => {}
            }
        }
        _ => {
            session.send_text("ERROR unknown command")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(created: Instant) -> PendingEntry {
        PendingEntry {
            code: "123456".into(),
            attempts: 0,
            id: "peer".into(),
            name: "Peer".into(),
            kind: "laptop".into(),
            os: "linux".into(),
            created,
        }
    }

    #[test]
    fn expired_pairing_entries_are_pruned() {
        let now = Instant::now();
        let mut pending = HashMap::new();
        pending.insert("fresh".to_string(), entry(now));
        pending.insert("stale".to_string(), entry(now - PENDING_TTL - Duration::from_secs(1)));
        prune_pending(&mut pending, now);
        assert!(pending.contains_key("fresh"));
        assert!(!pending.contains_key("stale"));
    }

    #[test]
    fn pending_constants_are_bounded() {
        assert!(MAX_PENDING > 0 && MAX_PENDING <= 64);
        assert!(PENDING_TTL <= Duration::from_secs(300));
        assert!(!WRONG_CODE_DELAY.is_zero());
    }
}
