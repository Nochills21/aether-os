//! Actions, pairing and detection for Aether Connect.
//!
//! The parent module owns the state and the line protocol; this module turns
//! user intent into one short command per action, keeps the security rules
//! (consent, on-link discovery, credential filtering) and parses the service's
//! device listing.

use super::*;
use crate::store::RunOutput;

impl Connect {
    fn run_quick(&mut self, program: &str, args: &[&str]) -> Option<RunOutput> {
        self.runner.run(program, args).ok()
    }

    fn need_service(&mut self) -> bool {
        if !self.service {
            self.notice = Some("The Aether Connect service is not installed, so no device can be reached.".into());
            return false;
        }
        true
    }

    pub fn begin_pair(&mut self, id: &str) -> bool {
        if !self.need_service() {
            return false;
        }
        let Some(device) = self.device(id).cloned() else {
            self.notice = Some("That device is no longer nearby.".into());
            return false;
        };
        let output = self.run_quick("aether-connect", &["pair", "--id", &device.id]);
        let code = output
            .as_ref()
            .filter(|output| output.code == 0)
            .and_then(|output| {
                output
                    .stdout
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("code="))
                    .map(|code| code.trim().to_string())
            });
        let Some(code) = code.filter(|code| code.len() >= 4) else {
            self.notice = Some("The pairing handshake did not return a code; nothing was trusted.".into());
            return false;
        };
        self.pairing = Some(Pairing { device_id: device.id.clone(), device_name: device.name.clone(), code, attempts: 0 });
        if let Some(device) = self.device_mut(&device.id) {
            device.state = LinkState::Pairing;
        }
        self.notice = Some(format!(
            "Compare the code with {}. Nothing is trusted until both sides match.",
            device.name
        ));
        true
    }

    /// Mutual authentication: the same short code must be confirmed on both
    /// sides, and the person here must consent before the key is stored.
    pub fn confirm_pair(&mut self, code: &str, consent: bool) -> bool {
        let Some(pairing) = self.pairing.clone() else {
            self.notice = Some("There is no pairing in progress.".into());
            return false;
        };
        if !consent {
            self.notice = Some("Pairing stores a key for this device. Confirm it first.".into());
            return false;
        }
        if code.trim() != pairing.code {
            if let Some(pairing) = &mut self.pairing {
                pairing.attempts = pairing.attempts.saturating_add(1);
            }
            self.notice = Some("That code does not match the one on the other device. Nothing was paired.".into());
            return false;
        }
        if !self.need_service() {
            return false;
        }
        let output = self.run_quick("aether-connect", &["confirm", "--id", &pairing.device_id, "--code", pairing.code.as_str()]);
        let ok = output.is_some_and(|output| output.code == 0);
        if !ok {
            self.notice = Some("The device did not accept the pairing code.".into());
            return false;
        }
        if let Some(device) = self.device_mut(&pairing.device_id) {
            device.state = LinkState::Paired;
            for cap in &mut device.caps {
                cap.enabled = cap.available && matches!(cap.capability, Capability::Files | Capability::Battery);
            }
        }
        let fingerprint = self.device(&pairing.device_id).map(|device| device.fingerprint.clone()).unwrap_or_default();
        self.events.insert(0, EventItem {
            at: now_label(),
            action: "paired".into(),
            detail: format!("{} · fingerprint {}", pairing.device_name, fingerprint),
            ok: true,
        });
        self.events.truncate(40);
        self.pairing = None;
        self.code_input.clear();
        self.notice = Some(format!("{} is paired. Each capability can be turned on separately.", pairing.device_name));
        self.recompute();
        true
    }

    pub fn cancel_pair(&mut self) {
        if let Some(pairing) = self.pairing.take() {
            if let Some(device) = self.device_mut(&pairing.device_id) {
                if device.state == LinkState::Pairing {
                    device.state = LinkState::Available;
                }
            }
        }
        self.code_input.clear();
    }

    pub fn pair_from_qr(&mut self, text: &str, consent: bool) -> bool {
        let Some((id, name, address, key)) = parse_qr(text) else {
            self.notice = Some("That is not an Aether pairing code.".into());
            return false;
        };
        if !is_on_link(&address) {
            self.notice = Some("That address is not on this local network, so Aether will not pair with it.".into());
            self.rejections += 1;
            self.recompute();
            return false;
        }
        if !consent {
            self.notice = Some("Scanning a code starts a pairing request. Approve it first.".into());
            return false;
        }
        let mut caps = Vec::new();
        for capability in Capability::ALL {
            caps.push(Cap { capability, enabled: false, available: true, note: String::new() });
        }
        if let Some(device) = self.device_mut(&id) {
            device.address = address.clone();
            if !key.is_empty() {
                device.fingerprint = key.clone();
            }
        } else {
            self.devices.push(Device {
                id: id.clone(),
                name,
                kind: DeviceKind::Unknown,
                os: Os::Unknown,
                address,
                fingerprint: key,
                quality: 60,
                transports: vec![Transport::Qr],
                state: LinkState::Available,
                caps,
                battery: None,
            });
        }
        self.qr.clear();
        self.begin_pair(&id)
    }

    pub fn revoke(&mut self, id: &str, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Revoking removes this device's key and every capability. Confirm it first.".into());
            return false;
        }
        let Some(device) = self.device(id).cloned() else {
            return false;
        };
        let _ = self.run_quick("aether-connect", &["revoke", "--id", id]);
        if let Some(device) = self.device_mut(id) {
            device.state = LinkState::Unreachable;
            for cap in &mut device.caps {
                cap.enabled = false;
            }
        }
        self.events.insert(0, EventItem {
            at: now_label(),
            action: "revoked".into(),
            detail: device.name.clone(),
            ok: true,
        });
        self.events.truncate(40);
        self.notice = Some(format!("{} can no longer connect. Its key was removed here.", device.name));
        self.recompute();
        true
    }

    pub fn connect_device(&mut self, id: &str) -> bool {
        if !self.need_service() {
            return false;
        }
        let Some(device) = self.device(id).cloned() else {
            return false;
        };
        if !device.is_paired() {
            self.notice = Some("Pair this device before connecting.".into());
            return false;
        }
        let output = self.run_quick("aether-connect", &["connect", "--id", id]);
        if output.is_none_or(|output| output.code != 0) {
            self.notice = Some("The device could not be reached on this network.".into());
            return false;
        }
        if let Some(device) = self.device_mut(id) {
            device.state = LinkState::Connected;
        }
        self.events.insert(0, EventItem {
            at: now_label(),
            action: "connected".into(),
            detail: device.name,
            ok: true,
        });
        self.events.truncate(40);
        self.recompute();
        true
    }

    pub fn disconnect_device(&mut self, id: &str) {
        let _ = self.run_quick("aether-connect", &["disconnect", "--id", id]);
        if let Some(device) = self.device_mut(id) {
            if device.state == LinkState::Connected {
                device.state = LinkState::Paired;
            }
        }
        self.recompute();
    }

    pub fn set_capability(&mut self, id: &str, capability: Capability, enabled: bool) -> bool {
        let Some(device) = self.device(id) else {
            return false;
        };
        if device.os.restricted(capability) {
            self.notice = Some(format!(
                "{}: {}",
                device.os.label(),
                device.os.restriction_note(capability)
            ));
            return false;
        }
        if !device.is_paired() {
            self.notice = Some("Pair this device first.".into());
            return false;
        }
        if !self.need_service() {
            return false;
        }
        let flag = if enabled { "--enable" } else { "--disable" };
        let output = self.run_quick("aether-connect", &["capability", "--id", id, "--cap", capability_name(capability), flag]);
        if output.is_none_or(|output| output.code != 0) {
            self.notice = Some("The device refused that capability.".into());
            return false;
        }
        if let Some(device) = self.device_mut(id) {
            if let Some(cap) = device.caps.iter_mut().find(|cap| cap.capability == capability) {
                cap.enabled = enabled;
            }
        }
        self.recompute();
        true
    }

    // -- transfers ---------------------------------------------------------

    pub fn send(&mut self, id: &str, paths: &[String], confirmed: bool) -> bool {
        let Some(device) = self.device(id).cloned() else {
            return false;
        };
        if !device.is_connected() {
            self.notice = Some("Connect this device before sending files.".into());
            return false;
        }
        if !device.cap_enabled(Capability::Files) {
            self.notice = Some("File transfer is switched off for this device.".into());
            return false;
        }
        if paths.is_empty() {
            self.notice = Some("There is no file to send.".into());
            return false;
        }
        if !self.need_service() {
            return false;
        }
        let sensitive = paths.iter().any(|path| sensitive_path(path));
        if sensitive && !confirmed {
            self.notice = Some("This looks like a key, wallet or password store. Confirm that it should leave this machine.".into());
            return false;
        }
        self.enqueue(&device, paths, Direction::Send);
        true
    }

    pub fn receive(&mut self, id: &str, name: &str) -> bool {
        let Some(device) = self.device(id).cloned() else {
            return false;
        };
        if !device.is_connected() || !device.cap_enabled(Capability::Files) {
            self.notice = Some("Connect the device and enable file transfer first.".into());
            return false;
        }
        if !self.need_service() {
            return false;
        }
        self.enqueue(&device, &[name.to_string()], Direction::Receive);
        true
    }

    fn enqueue(&mut self, device: &Device, paths: &[String], direction: Direction) {
        for path in paths {
            let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
            let id = self.next_id;
            self.next_id += 1;
            self.transfers.push(Transfer {
                id,
                device_id: device.id.clone(),
                device_name: device.name.clone(),
                name,
                path: path.clone(),
                direction,
                bytes: 0,
                total: 0,
                state: TransferState::Queued,
                integrity: Integrity::Pending,
                resumed: 0,
                resume: false,
                note: String::new(),
            });
        }
        self.start_next();
    }

    pub fn pause_transfer(&mut self, id: u64) {
        if self.active != Some(id) {
            return;
        }
        self.pausing = true;
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(transfer) = self.transfers.iter_mut().find(|transfer| transfer.id == id) {
            transfer.note = "Paused; resume picks up where it stopped".into();
        }
    }

    pub fn cancel_transfer(&mut self, id: u64) {
        if self.active == Some(id) {
            self.pausing = false;
            self.cancel.store(true, Ordering::Relaxed);
        } else if let Some(transfer) = self.transfers.iter_mut().find(|transfer| transfer.id == id) {
            if transfer.state == TransferState::Queued {
                transfer.state = TransferState::Cancelled;
                transfer.note = "Cancelled before it started".into();
            }
        }
        self.recompute();
    }

    pub fn resume_transfer(&mut self, id: u64) -> bool {
        let Some(transfer) = self.transfers.iter_mut().find(|transfer| transfer.id == id) else {
            return false;
        };
        if !transfer.resumable() {
            self.notice = Some("That transfer cannot be resumed; start it again.".into());
            return false;
        }
        transfer.resume = true;
        transfer.state = TransferState::Queued;
        transfer.resumed += 1;
        transfer.note = "Resuming from the last completed byte".into();
        self.start_next();
        true
    }

    // -- Aether AI ---------------------------------------------------------

    pub fn plan_for(&mut self, request: &str) -> bool {
        let text = request.trim();
        if text.is_empty() {
            self.notice = Some("Name a device and a file, for example \"send the review to my phone\".".into());
            return false;
        }
        let lower = text.to_lowercase();
        let chosen = self
            .devices
            .iter()
            .find(|device| device.is_paired() && lower.contains(&device.name.to_lowercase()))
            .or_else(|| {
                if lower.contains("phone") {
                    self.devices.iter().find(|device| device.kind == DeviceKind::Phone && device.is_paired())
                } else if lower.contains("tablet") || lower.contains("ipad") {
                    self.devices.iter().find(|device| device.kind == DeviceKind::Tablet && device.is_paired())
                } else if lower.contains("laptop") || lower.contains("computer") {
                    self.devices.iter().find(|device| device.kind == DeviceKind::Laptop && device.is_paired())
                } else {
                    None
                }
            });
        let Some(device) = chosen.cloned() else {
            self.notice = Some("No paired device matches that request.".into());
            return false;
        };
        let words: Vec<String> = lower
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| word.len() >= 4)
            .map(|word| word.to_string())
            .collect();
        let files: Vec<String> = self
            .outbox
            .iter()
            .filter(|path| {
                let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
                words.iter().any(|word| name.contains(word.as_str()))
            })
            .cloned()
            .collect();
        let sensitive = files.iter().any(|path| sensitive_path(path));
        let body = if files.is_empty() {
            format!("{} is paired. Choose which file in Transfers; nothing is sent without approval.", device.name)
        } else {
            format!(
                "Send {} file(s) from the outbox to {}. Aether asks before anything leaves this machine.",
                files.len(),
                device.name
            )
        };
        self.plan = Some(Plan {
            request: text.to_string(),
            device_id: device.id.clone(),
            device_name: device.name.clone(),
            files,
            sensitive,
            body,
        });
        true
    }

    pub fn execute_plan(&mut self, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Aether asks before sending anything to another device. Approve the transfer first.".into());
            return false;
        }
        let Some(plan) = self.plan.clone() else {
            self.notice = Some("There is no plan to run.".into());
            return false;
        };
        if plan.files.is_empty() {
            self.notice = Some("This plan has no file yet; choose one in Transfers.".into());
            return false;
        }
        if self.send(&plan.device_id, &plan.files, true) {
            self.plan = None;
            true
        } else {
            false
        }
    }

    // -- hints -------------------------------------------------------------

    pub(crate) fn recompute(&mut self) {
        let mut hints = Vec::new();
        if !self.service {
            hints.push(Hint {
                id: "no-service".into(),
                title: "Aether Connect is not installed".into(),
                body: "The discovery and transfer service is missing, so no device can be reached. Nothing is faked in its place.".into(),
                severity: Severity::Attention,
            });
        }
        if let Some(device) = self.devices.iter().find(|device| device.state == LinkState::Available) {
            hints.push(Hint {
                id: "unpaired".into(),
                title: format!("{} is nearby and not paired", device.name),
                body: format!(
                    "{} advertises {}. Pairing needs the same code on both screens.",
                    device.os.label(),
                    if device.transports.is_empty() { "no transport".to_string() } else { device.transport_labels() }
                ),
                severity: Severity::Info,
            });
        }
        if let Some(device) = self.devices.iter().find(|device| device.os == Os::Ios) {
            hints.push(Hint {
                id: "ios".into(),
                title: "iOS limits what a desktop can sync".into(),
                body: format!("{} can share files and battery status while its app is open. Clipboard, notifications and media controls stay restricted by iOS; Aether does not claim otherwise.", device.name),
                severity: Severity::Info,
            });
        }
        if self.rejections > 0 {
            hints.push(Hint {
                id: "off-link".into(),
                title: "A device off this network was ignored".into(),
                body: format!(
                    "{} advertisement(s) came from outside the local link and were dropped. Discovery never leaves this network.",
                    self.rejections
                ),
                severity: Severity::Attention,
            });
        }
        if let Some(transfer) = self.transfers.iter().find(|transfer| transfer.integrity == Integrity::Failed) {
            hints.push(Hint {
                id: "integrity".into(),
                title: "A file did not arrive intact".into(),
                body: format!("{} was not kept: the receiver's digest differs. Send it again.", transfer.name),
                severity: Severity::Urgent,
            });
        }
        hints.truncate(5);
        self.hints = hints;
    }
}

fn capability_name(capability: Capability) -> &'static str {
    match capability {
        Capability::Clipboard => "clipboard",
        Capability::Notifications => "notifications",
        Capability::Battery => "battery",
        Capability::Files => "files",
        Capability::Links => "links",
        Capability::Media => "media",
        Capability::MediaControls => "controls",
        Capability::Messages => "messages",
    }
}

fn parse_qr(text: &str) -> Option<(String, String, String, String)> {
    let text = text.trim();
    let rest = text.strip_prefix("aether://pair?").or_else(|| text.strip_prefix("aether:pair?"))?;
    let mut id = None;
    let mut name = None;
    let mut address = None;
    let mut key = None;
    for pair in rest.split('&') {
        let (key_name, value) = pair.split_once('=')?;
        let value = value.replace("%20", " ");
        match key_name {
            "id" => id = Some(value),
            "name" => name = Some(value),
            "addr" => address = Some(value),
            "key" => key = Some(value),
            _ => {}
        }
    }
    Some((id?, name?, address?, key.unwrap_or_default()))
}

// ---------------------------------------------------------------------------
// Detection
// ---------------------------------------------------------------------------

fn out(runner: &dyn Runner, program: &str, args: &[&str]) -> Option<RunOutput> {
    runner.run(program, args).ok().filter(|output| output.code == 0)
}

pub(crate) fn collect(runner: &dyn Runner) -> Discovery {
    let mut discovery = Discovery::default();
    if out(runner, "aether-connect", &["--version"]).is_none() {
        return discovery;
    }
    discovery.service = true;
    let listing = out(runner, "aether-connect", &["devices"]).map(|output| output.stdout).unwrap_or_default();
    for line in listing.lines() {
        let Some((device, address)) = parse_device(line) else { continue };
        if !is_on_link(&address) {
            discovery.rejected += 1;
            continue;
        }
        discovery.devices.push(device);
    }
    let outbox = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(|home| format!("{home}/.local/share/aether/connect/outbox"))
        .unwrap_or_else(|_| "/tmp/aether-connect-outbox".into());
    if let Some(output) = out(runner, "ls", &["-1", &outbox]) {
        discovery.outbox = output
            .stdout
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| !line.is_empty())
            .map(|name| format!("{outbox}/{name}"))
            .collect();
    }
    discovery
}

fn parse_device(line: &str) -> Option<(Device, String)> {
    if !line.trim_start().starts_with("device ") {
        return None;
    }
    let mut fields = std::collections::HashMap::new();
    for token in line.trim().split_whitespace().skip(1) {
        if let Some((key, value)) = token.split_once('=') {
            fields.insert(key, value);
        }
    }
    let id = fields.get("id")?.to_string();
    let name = fields.get("name").map(|value| value.replace("%20", " ")).unwrap_or_else(|| id.clone());
    let address = fields.get("addr").copied().unwrap_or("lan").to_string();
    let os = Os::parse(fields.get("os").copied().unwrap_or(""));
    let transports: Vec<Transport> = fields
        .get("trans")
        .map(|value| value.split(',').filter_map(Transport::parse).collect())
        .unwrap_or_default();
    let enabled: Vec<Capability> = fields
        .get("enabled")
        .map(|value| value.split(',').filter_map(Capability::parse).collect())
        .unwrap_or_default();
    let caps: Vec<Capability> = fields
        .get("caps")
        .map(|value| value.split(',').filter_map(Capability::parse).collect())
        .unwrap_or_default();
    let mut capabilities = Vec::new();
    for capability in Capability::ALL {
        if !caps.is_empty() && !caps.contains(&capability) {
            continue;
        }
        let restricted = os.restricted(capability);
        capabilities.push(Cap {
            capability,
            enabled: !restricted && enabled.contains(&capability),
            available: !restricted,
            note: if restricted { os.restriction_note(capability).to_string() } else { String::new() },
        });
    }
    let state = match (fields.get("paired").copied(), fields.get("connected").copied()) {
        (_, Some("1")) => LinkState::Connected,
        (Some("1"), _) => LinkState::Paired,
        _ => LinkState::Available,
    };
    let device = Device {
        id: id.clone(),
        name,
        kind: DeviceKind::parse(fields.get("kind").copied().unwrap_or("")),
        os,
        address: address.clone(),
        fingerprint: fields.get("key").copied().unwrap_or("").to_string(),
        quality: fields.get("quality").and_then(|value| value.parse().ok()).unwrap_or(0),
        transports,
        state,
        caps: capabilities,
        battery: fields.get("battery").and_then(|value| value.parse().ok()),
    };
    Some((device, address))
}

/// Only addresses on the local link may hold a session. Discovery is never
/// exposed to a public network by accident.
pub fn is_on_link(address: &str) -> bool {
    let address = address.trim();
    if address.is_empty() {
        return false;
    }
    let lower = address.to_lowercase();
    if lower.starts_with("bluetooth:") || lower.ends_with(".local") || lower.starts_with("qr:") {
        return true;
    }
    if lower.starts_with("fe80") || lower.starts_with("fd") || lower == "::1" {
        return true;
    }
    let host = address.split(':').next().unwrap_or(address);
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        return ip.is_private() || ip.is_link_local() || ip.is_loopback();
    }
    host.ends_with(".lan") || host.starts_with("aether-")
}

/// True when a string looks like a password, token or private key. Clipboard
/// and message sync drop these instead of copying them across devices.
pub fn contains_credential(text: &str) -> bool {
    let lower = text.to_lowercase();
    const MARKERS: [&str; 10] = [
        "begin private key",
        "begin rsa private key",
        "begin openssh private key",
        "password=",
        "password:",
        "passwd=",
        "api_key",
        "apikey",
        "authorization: bearer",
        "cookie:",
    ];
    if MARKERS.iter().any(|marker| lower.contains(marker)) {
        return true;
    }
    lower.starts_with("sk-") || lower.contains("secret_key") || lower.contains("session_token")
}

/// Files a person would call sensitive: keys, wallets, password stores.
pub fn sensitive_path(path: &str) -> bool {
    let lower = path.to_lowercase();
    let extension = lower.rsplit('.').next().unwrap_or_default();
    matches!(extension, "key" | "pem" | "p12" | "pfx" | "kdbx" | "ovpn" | "gpg" | "seed")
        || lower.contains("password")
        || lower.contains("wallet")
        || lower.ends_with(".env")
        || lower.contains("id_rsa")
}
