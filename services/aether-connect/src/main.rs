//! `aether-connect` command line service for AetherOS.
//!
//! Short-lived commands (discovery, pairing, capability state, transfers) with
//! one listener mode for the other side of a session. No permanent daemon.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use aether_connect::discovery;
use aether_connect::naming::{
    constant_time_eq, default_enabled, fingerprint, is_safe_name, is_valid_id, normalize_cap,
    pairing_code, pairing_code_valid, percent_encode,
};
use aether_connect::server::{self, ListenConfig};
use aether_connect::state::{self, DeviceRecord, Identity, Paths, PendingPair};
use aether_connect::transfer::{client_fetch, client_send, TransferOutcome};
use aether_connect::transport::{self, Session};

static CANCELLED: AtomicBool = AtomicBool::new(false);

const USAGE: &str = "aether-connect 1.0
Local-link discovery, pairing and file transfer for AetherOS.

USAGE:
  aether-connect --version
  aether-connect devices
  aether-connect pair --id <id>
  aether-connect confirm --id <id> --code <code>
  aether-connect connect --id <id>
  aether-connect disconnect --id <id>
  aether-connect revoke --id <id>
  aether-connect capability --id <id> --cap <name> --enable|--disable
  aether-connect send --id <id> --file <path> [--resume]
  aether-connect fetch --id <id> --name <name> [--resume]
  aether-connect listen [--port N] [--advertise ADDR] [--id ID] [--name NAME]
                        [--kind KIND] [--os OS] [--idle-ms N] [--once]
                        [--slow-ms N] [--quiet]

State lives in ~/.config/aether/connect (mode 0700, files 0600). The outbox is
~/.local/share/aether/connect/outbox. Discovery stays on the local link.
Environment: AETHER_CONNECT_DISCOVERY_MS, AETHER_CONNECT_DISCOVERY_PORT.";

fn main() {
    let code = match run() {
        Ok(code) => code,
        Err(message) => {
            println!("error {message}");
            1
        }
    };
    std::process::exit(code);
}

fn run() -> Result<i32, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("{USAGE}");
        return Ok(1);
    };
    match command.as_str() {
        "--version" | "-V" => {
            println!("aether-connect 1.0");
            Ok(0)
        }
        "--help" | "-h" | "help" => {
            println!("{USAGE}");
            Ok(0)
        }
        "devices" => {
            let _ = parse_args(&args[1..], &[], &[])?;
            cmd_devices()
        }
        "pair" => {
            let (values, _) = parse_args(&args[1..], &["--id"], &[])?;
            cmd_pair(require(&values, "--id")?)
        }
        "confirm" => {
            let (values, _) = parse_args(&args[1..], &["--id", "--code"], &[])?;
            cmd_confirm(require(&values, "--id")?, require(&values, "--code")?)
        }
        "connect" => {
            let (values, _) = parse_args(&args[1..], &["--id"], &[])?;
            cmd_connect(require(&values, "--id")?)
        }
        "disconnect" => {
            let (values, _) = parse_args(&args[1..], &["--id"], &[])?;
            cmd_disconnect(require(&values, "--id")?)
        }
        "revoke" => {
            let (values, _) = parse_args(&args[1..], &["--id"], &[])?;
            cmd_revoke(require(&values, "--id")?)
        }
        "capability" => {
            let (values, switches) = parse_args(&args[1..], &["--id", "--cap"], &["--enable", "--disable"])?;
            let enable = match (switches.iter().any(|flag| flag == "--enable"), switches.iter().any(|flag| flag == "--disable")) {
                (true, false) => true,
                (false, true) => false,
                _ => return Err("capability needs exactly one of --enable or --disable".into()),
            };
            cmd_capability(require(&values, "--id")?, require(&values, "--cap")?, enable)
        }
        "send" => {
            let (values, switches) = parse_args(&args[1..], &["--id", "--file"], &["--resume"])?;
            cmd_send(
                require(&values, "--id")?,
                require(&values, "--file")?,
                switches.iter().any(|flag| flag == "--resume"),
            )
        }
        "fetch" => {
            let (values, switches) = parse_args(&args[1..], &["--id", "--name"], &["--resume"])?;
            cmd_fetch(
                require(&values, "--id")?,
                require(&values, "--name")?,
                switches.iter().any(|flag| flag == "--resume"),
            )
        }
        "listen" => cmd_listen(&args[1..]),
        other => Err(format!("unknown command: {other}")),
    }
}

fn parse_args(
    args: &[String],
    value_names: &[&str],
    switch_names: &[&str],
) -> Result<(BTreeMap<String, String>, Vec<String>), String> {
    let mut values = BTreeMap::new();
    let mut switches = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let argument = &args[index];
        if value_names.contains(&argument.as_str()) {
            index += 1;
            let value = args
                .get(index)
                .ok_or_else(|| format!("{argument} needs a value"))?;
            if values.insert(argument.clone(), value.clone()).is_some() {
                return Err(format!("{argument} was given twice"));
            }
        } else if switch_names.contains(&argument.as_str()) {
            if switches.iter().any(|item| item == argument) {
                return Err(format!("{argument} was given twice"));
            }
            switches.push(argument.clone());
        } else {
            return Err(format!("unknown argument: {argument}"));
        }
        index += 1;
    }
    Ok((values, switches))
}

fn require<'a>(values: &'a BTreeMap<String, String>, name: &str) -> Result<&'a str, String> {
    values
        .get(name)
        .map(|value| value.as_str())
        .ok_or_else(|| format!("missing {name} <value>"))
}

fn install_cancel_handler() {
    let _ = ctrlc::set_handler(|| {
        CANCELLED.store(true, Ordering::SeqCst);
    });
}

fn host_name() -> String {
    for key in ["HOSTNAME", "COMPUTERNAME"] {
        if let Ok(value) = env::var(key) {
            let value = value.trim().to_string();
            if !value.is_empty() {
                return value;
            }
        }
    }
    "Aether Device".into()
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            out.push(character.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

fn own_id(own_fingerprint: &str) -> String {
    let compact: String = own_fingerprint
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    format!("aether-{}", &compact[..compact.len().min(8)])
}

fn own_device_id(identity: &Identity) -> Result<String, String> {
    let public = identity.public_bytes().map_err(|error| error.to_string())?;
    Ok(own_id(&fingerprint(&public)))
}

fn decode_public_key(text: &str) -> Result<[u8; 32], String> {
    let bytes = hex::decode(text.trim()).map_err(|_| "device key is not valid hex".to_string())?;
    if bytes.len() != 32 {
        return Err("device key is not 32 bytes".into());
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&bytes);
    Ok(key)
}

fn cmd_devices() -> Result<i32, String> {
    let paths = Paths::current();
    let mut stored = state::load_devices(&paths).map_err(|error| error.to_string())?;
    let result = discovery::discover(state::discovery_timeout_ms(500), state::discovery_port());
    let (updated, skipped) = discovery::merge_devices(&mut stored, &result.adverts);
    for id in updated {
        if let Some(device) = stored.iter().find(|device| device.id == id) {
            let _ = state::save_device(&paths, device);
        }
    }
    if result.rejected > 0 {
        eprintln!("rejected {} off-link advertisement(s)", result.rejected);
    }
    if skipped > 0 {
        eprintln!(
            "ignored {} advertisement(s) with a changed key for a paired device",
            skipped
        );
    }
    for device in &stored {
        println!("{}", discovery::format_device_line(device));
    }
    Ok(0)
}

fn cmd_pair(id: &str) -> Result<i32, String> {
    if !is_valid_id(id) {
        return Err("invalid device id".into());
    }
    let paths = Paths::current();
    if let Some(existing) = state::load_device(&paths, id).map_err(|error| error.to_string())? {
        if existing.paired {
            return Err("device is already paired; revoke it first".into());
        }
    }
    let identity = Identity::load_or_create(&paths).map_err(|error| error.to_string())?;
    let result = discovery::discover(state::discovery_timeout_ms(800), state::discovery_port());
    let Some(advert) = result.adverts.iter().find(|advert| advert.id == id) else {
        return Err("device is not nearby on the local network".into());
    };
    if !aether_connect::is_on_link(&advert.addr) {
        return Err("device address is not on the local network".into());
    }
    let remote_public = decode_public_key(&advert.public_key)?;
    let private = identity.private_bytes().map_err(|error| error.to_string())?;
    let stream = transport::tcp_connect(&advert.addr, advert.port)
        .map_err(|error| format!("device is not reachable: {error}"))?;
    let mut session = Session::connect(stream, &private, &remote_public)
        .map_err(|error| format!("pairing handshake failed: {error}"))?;
    let own_public = identity.public_bytes().map_err(|error| error.to_string())?;
    let own_fingerprint = fingerprint(&own_public);
    let own = own_id(&own_fingerprint);
    let name = host_name();
    let local_code = pairing_code(&session.handshake_hash, &own_public, &remote_public);
    session
        .send_text(&format!(
            "PAIR id={own} name={} kind=laptop os=linux fp={own_fingerprint}",
            percent_encode(&name)
        ))
        .map_err(|error| error.to_string())?;
    let reply = session.recv_text().map_err(|error| error.to_string())?;
    if let Some(rest) = reply.trim().strip_prefix("ERROR ") {
        return Err(rest.to_string());
    }
    let Some(peer_code) = reply.trim().strip_prefix("code=") else {
        return Err("device did not return a pairing code".into());
    };
    if !constant_time_eq(peer_code, &local_code) {
        return Err("pairing code did not match the other device".into());
    }
    let pending = PendingPair {
        id: advert.id.clone(),
        name: advert.name.clone(),
        kind: advert.kind.clone(),
        os: advert.os.clone(),
        addr: advert.addr.clone(),
        port: advert.port,
        public_key: advert.public_key.clone(),
        fingerprint: advert.fingerprint.clone(),
        code: local_code.clone(),
        attempts: 0,
    };
    state::save_pending(&paths, &pending).map_err(|error| error.to_string())?;
    println!("code={local_code}");
    Ok(0)
}

fn cmd_confirm(id: &str, code: &str) -> Result<i32, String> {
    if !pairing_code_valid(code) {
        return Err("code must be six digits".into());
    }
    let paths = Paths::current();
    let Some(pending) = state::load_pending(&paths).map_err(|error| error.to_string())? else {
        return Err("no pairing in progress".into());
    };
    if pending.id != id {
        return Err("no pairing in progress for that device".into());
    }
    if !constant_time_eq(code, &pending.code) {
        let remaining = state::record_failed_confirm(&paths).map_err(|error| error.to_string())?;
        return Err(match remaining {
            None => "pairing code cleared after too many attempts".into(),
            Some(left) => format!("code did not match ({left} attempts left)"),
        });
    }
    let identity = Identity::load_or_create(&paths).map_err(|error| error.to_string())?;
    let remote_public = decode_public_key(&pending.public_key)?;
    let private = identity.private_bytes().map_err(|error| error.to_string())?;
    let mut addr = pending.addr.clone();
    let mut port = pending.port;
    let mut quality = 80u8;
    let mut transports = vec!["lan".to_string()];
    let mut battery = None;
    let found = discovery::discover(state::discovery_timeout_ms(400), state::discovery_port());
    if let Some(advert) = found.adverts.iter().find(|advert| {
        advert.id == pending.id
            && constant_time_eq(
                &advert.public_key.to_ascii_lowercase(),
                &pending.public_key.to_ascii_lowercase(),
            )
    }) {
        addr = advert.addr.clone();
        port = advert.port;
        quality = advert.quality;
        transports = advert.transports.clone();
        battery = advert.battery;
    }
    if !aether_connect::is_on_link(&addr) {
        return Err("device address is not on the local network".into());
    }
    let stream = transport::tcp_connect(&addr, port)
        .map_err(|error| format!("device is not reachable: {error}"))?;
    let mut session = Session::connect(stream, &private, &remote_public)
        .map_err(|error| format!("pairing handshake failed: {error}"))?;
    let own = own_device_id(&identity)?;
    session
        .send_text(&format!("CONFIRM id={own} code={code}"))
        .map_err(|error| error.to_string())?;
    let reply = session.recv_text().map_err(|error| error.to_string())?;
    if reply.trim() != "paired=1" {
        if let Some(rest) = reply.trim().strip_prefix("ERROR ") {
            return Err(rest.to_string());
        }
        return Err("device did not accept the pairing code".into());
    }
    let record = DeviceRecord {
        id: pending.id.clone(),
        name: pending.name.clone(),
        kind: pending.kind.clone(),
        os: pending.os.clone(),
        addr,
        port,
        public_key: pending.public_key.clone(),
        fingerprint: pending.fingerprint.clone(),
        quality,
        transports,
        paired: true,
        connected: false,
        enabled: default_enabled(),
        battery,
    };
    state::save_device(&paths, &record).map_err(|error| error.to_string())?;
    state::clear_pending(&paths).map_err(|error| error.to_string())?;
    println!("paired=1");
    Ok(0)
}

fn open_paired_session(
    paths: &Paths,
    identity: &Identity,
    device: &mut DeviceRecord,
) -> Result<Session, String> {
    let private = identity.private_bytes().map_err(|error| error.to_string())?;
    let public = decode_public_key(&device.public_key)?;
    if device.port != 0 && aether_connect::is_on_link(&device.addr) {
        if let Ok(stream) = transport::tcp_connect(&device.addr, device.port) {
            if let Ok(session) = Session::connect(stream, &private, &public) {
                return Ok(session);
            }
        }
    }
    let result = discovery::discover(state::discovery_timeout_ms(500), state::discovery_port());
    if let Some(advert) = result.adverts.iter().find(|advert| {
        advert.id == device.id
            && constant_time_eq(
                &advert.public_key.to_ascii_lowercase(),
                &device.public_key.to_ascii_lowercase(),
            )
    }) {
        device.addr = advert.addr.clone();
        device.port = advert.port;
        device.quality = advert.quality;
        device.transports = advert.transports.clone();
        if advert.battery.is_some() {
            device.battery = advert.battery;
        }
        let _ = state::save_device(paths, device);
        if aether_connect::is_on_link(&device.addr) {
            let stream = transport::tcp_connect(&device.addr, device.port)
                .map_err(|error| format!("device is not reachable: {error}"))?;
            return Session::connect(stream, &private, &public)
                .map_err(|error| format!("handshake failed: {error}"));
        }
    }
    Err("device is unreachable on the local network".into())
}

fn cmd_connect(id: &str) -> Result<i32, String> {
    let paths = Paths::current();
    let identity = Identity::load_or_create(&paths).map_err(|error| error.to_string())?;
    let Some(mut device) = state::load_device(&paths, id).map_err(|error| error.to_string())? else {
        return Err("device is not paired".into());
    };
    if !device.paired {
        return Err("device is not paired".into());
    }
    let mut session = open_paired_session(&paths, &identity, &mut device)?;
    let own = own_device_id(&identity)?;
    session
        .send_text(&format!("CONNECT id={own}"))
        .map_err(|error| error.to_string())?;
    let reply = session.recv_text().map_err(|error| error.to_string())?;
    if reply.trim() != "connected" {
        if let Some(rest) = reply.trim().strip_prefix("ERROR ") {
            return Err(rest.to_string());
        }
        return Err("device refused the connection".into());
    }
    device.connected = true;
    state::save_device(&paths, &device).map_err(|error| error.to_string())?;
    println!("connected");
    Ok(0)
}

fn cmd_disconnect(id: &str) -> Result<i32, String> {
    let paths = Paths::current();
    let identity = Identity::load_or_create(&paths).map_err(|error| error.to_string())?;
    let Some(mut device) = state::load_device(&paths, id).map_err(|error| error.to_string())? else {
        return Err("device is not paired".into());
    };
    if device.paired {
        if let Ok(mut session) = open_paired_session(&paths, &identity, &mut device) {
            if let Ok(own) = own_device_id(&identity) {
                let _ = session.send_text(&format!("DISCONNECT id={own}"));
                let _ = session.recv_text();
            }
        }
    }
    device.connected = false;
    state::save_device(&paths, &device).map_err(|error| error.to_string())?;
    println!("disconnected");
    Ok(0)
}

fn cmd_revoke(id: &str) -> Result<i32, String> {
    let paths = Paths::current();
    if let Some(mut device) = state::load_device(&paths, id).map_err(|error| error.to_string())? {
        if device.paired {
            if let Ok(identity) = Identity::load_or_create(&paths) {
                if let Ok(mut session) = open_paired_session(&paths, &identity, &mut device) {
                    if let Ok(own) = own_device_id(&identity) {
                        let _ = session.send_text(&format!("REVOKE id={own}"));
                        let _ = session.recv_text();
                    }
                }
            }
        }
        state::remove_device(&paths, id).map_err(|error| error.to_string())?;
    }
    if let Some(pending) = state::load_pending(&paths).map_err(|error| error.to_string())? {
        if pending.id == id {
            state::clear_pending(&paths).map_err(|error| error.to_string())?;
        }
    }
    println!("revoked");
    Ok(0)
}

fn cmd_capability(id: &str, capability: &str, enable: bool) -> Result<i32, String> {
    let Some(capability) = normalize_cap(capability) else {
        return Err("unknown capability".into());
    };
    let paths = Paths::current();
    let Some(mut device) = state::load_device(&paths, id).map_err(|error| error.to_string())? else {
        return Err("device is not paired".into());
    };
    if !device.paired {
        return Err("device is not paired".into());
    }
    device.set_cap(capability, enable);
    state::save_device(&paths, &device).map_err(|error| error.to_string())?;
    println!("ok");
    Ok(0)
}

fn print_outcome(outcome: io::Result<TransferOutcome>) -> i32 {
    match outcome {
        Ok(TransferOutcome::Verified { local, remote }) => {
            println!("sha256 {local} {remote}");
            println!("done");
            0
        }
        Ok(TransferOutcome::Mismatch { local, remote }) => {
            println!("sha256 {local} {remote}");
            println!("error digest mismatch");
            1
        }
        Ok(TransferOutcome::Cancelled) => aether_connect::EXIT_CANCELLED,
        Ok(TransferOutcome::Error(message)) => {
            println!("error {message}");
            1
        }
        Err(error) => {
            println!("error {error}");
            1
        }
    }
}

fn cmd_send(id: &str, file: &str, resume: bool) -> Result<i32, String> {
    let paths = Paths::current();
    let identity = Identity::load_or_create(&paths).map_err(|error| error.to_string())?;
    let Some(mut device) = state::load_device(&paths, id).map_err(|error| error.to_string())? else {
        return Err("device is not paired".into());
    };
    if !device.paired {
        return Err("device is not paired".into());
    }
    if !device.connected {
        return Err("device is not connected".into());
    }
    if !device.cap_enabled("files") {
        return Err("file transfer is not enabled for this device".into());
    }
    let path = Path::new(file);
    let metadata = fs::metadata(path).map_err(|error| format!("file cannot be read: {error}"))?;
    if !metadata.is_file() {
        return Err("not a regular file".into());
    }
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "file has no usable name".to_string())?
        .to_string();
    if !is_safe_name(&name) {
        return Err("file name is not safe to send".into());
    }
    install_cancel_handler();
    let mut session = open_paired_session(&paths, &identity, &mut device)?;
    let own = own_device_id(&identity)?;
    let outcome = client_send(&mut session, &own, path, resume, &CANCELLED, &mut |done, total| {
        println!("progress {done} {total}");
    });
    Ok(print_outcome(outcome))
}

fn cmd_fetch(id: &str, name: &str, resume: bool) -> Result<i32, String> {
    if !is_safe_name(name) {
        return Err("invalid file name".into());
    }
    let paths = Paths::current();
    let identity = Identity::load_or_create(&paths).map_err(|error| error.to_string())?;
    let Some(mut device) = state::load_device(&paths, id).map_err(|error| error.to_string())? else {
        return Err("device is not paired".into());
    };
    if !device.paired {
        return Err("device is not paired".into());
    }
    if !device.connected {
        return Err("device is not connected".into());
    }
    if !device.cap_enabled("files") {
        return Err("file transfer is not enabled for this device".into());
    }
    install_cancel_handler();
    let mut session = open_paired_session(&paths, &identity, &mut device)?;
    let own = own_device_id(&identity)?;
    let outcome = client_fetch(&mut session, &paths, &own, name, resume, &CANCELLED, &mut |done, total| {
        println!("progress {done} {total}");
    });
    Ok(print_outcome(outcome))
}

fn cmd_listen(args: &[String]) -> Result<i32, String> {
    let (values, switches) = parse_args(
        args,
        &["--port", "--advertise", "--id", "--name", "--kind", "--os", "--idle-ms", "--slow-ms"],
        &["--once", "--quiet"],
    )?;
    let mut config = ListenConfig {
        id: String::new(),
        name: host_name(),
        kind: "laptop".into(),
        os: "linux".into(),
        port: 41338,
        advertise: state::local_ipv4(),
        discovery_port: state::discovery_port(),
        idle_ms: 0,
        once: switches.iter().any(|flag| flag == "--once"),
        slow_ms: 0,
        quiet: switches.iter().any(|flag| flag == "--quiet"),
    };
    if let Some(value) = values.get("--port") {
        config.port = value.parse().map_err(|_| "--port must be a number".to_string())?;
    }
    if let Some(value) = values.get("--advertise") {
        config.advertise = value.clone();
    }
    if let Some(value) = values.get("--id") {
        config.id = value.clone();
    }
    if let Some(value) = values.get("--name") {
        config.name = value.clone();
    }
    if let Some(value) = values.get("--kind") {
        config.kind = value.clone();
    }
    if let Some(value) = values.get("--os") {
        config.os = value.clone();
    }
    if let Some(value) = values.get("--idle-ms") {
        config.idle_ms = value.parse().map_err(|_| "--idle-ms must be a number".to_string())?;
    }
    if let Some(value) = values.get("--slow-ms") {
        config.slow_ms = value.parse().map_err(|_| "--slow-ms must be a number".to_string())?;
    }
    if config.id.is_empty() {
        config.id = slug(&host_name());
        if !is_valid_id(&config.id) {
            config.id = "aether-host".into();
        }
    }
    if !is_valid_id(&config.id) {
        return Err("device id must use letters, digits, '-', '_' or '.'".into());
    }
    if !aether_connect::is_on_link(&config.advertise) {
        return Err("advertise address must be on the local link".into());
    }
    let paths = Paths::current();
    server::run_listener(&paths, &config).map_err(|error| error.to_string())
}
