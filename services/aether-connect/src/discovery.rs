//! Local-link discovery: UDP broadcast beacon plus mDNS through avahi-browse.
//! Discovery only runs for the duration of the `devices` command.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::link::is_on_link;
use crate::naming::{fingerprint, is_valid_id, parse_kv, percent_decode, percent_encode, CAPABILITIES};
use crate::state::DeviceRecord;

pub const DEFAULT_DISCOVERY_PORT: u16 = 41337;
pub const QUERY: &str = "AETHER-CONNECT-DISCOVER 1";
pub const BEACON_PREFIX: &str = "AETHER-CONNECT-BEACON 1";
const MDNS_SERVICE: &str = "_aether-connect._tcp";

#[derive(Clone, Debug, PartialEq)]
pub struct Advert {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub os: String,
    pub addr: String,
    pub port: u16,
    pub public_key: String,
    pub fingerprint: String,
    pub transports: Vec<String>,
    pub battery: Option<u8>,
    pub quality: u8,
}

pub struct DiscoveryResult {
    pub adverts: Vec<Advert>,
    pub rejected: usize,
}

pub fn format_beacon(advert: &Advert) -> String {
    let mut line = format!(
        "{BEACON_PREFIX} id={} name={} kind={} os={} addr={} port={} pk={} fp={} trans={}",
        advert.id,
        percent_encode(&advert.name),
        advert.kind,
        advert.os,
        advert.addr,
        advert.port,
        advert.public_key,
        advert.fingerprint,
        advert.transports.join(",")
    );
    if let Some(battery) = advert.battery {
        line.push_str(&format!(" battery={battery}"));
    }
    line
}

pub fn parse_beacon(line: &str) -> Option<Advert> {
    let rest = line.trim().strip_prefix(BEACON_PREFIX)?.trim();
    let fields = parse_kv(rest);
    let id = fields.get("id")?.clone();
    if !is_valid_id(&id) {
        return None;
    }
    let name = fields
        .get("name")
        .and_then(|value| percent_decode(value))
        .unwrap_or_else(|| id.clone());
    let kind = fields.get("kind").cloned().unwrap_or_else(|| "laptop".into());
    let os = fields.get("os").cloned().unwrap_or_else(|| "linux".into());
    let addr = fields.get("addr")?.clone();
    let port: u16 = fields.get("port")?.parse().ok()?;
    if port == 0 {
        return None;
    }
    let public_key = fields.get("pk")?.to_ascii_lowercase();
    let key_bytes = hex::decode(&public_key).ok()?;
    if key_bytes.len() != 32 {
        return None;
    }
    let expected_fingerprint = fingerprint(&key_bytes);
    if fields
        .get("fp")
        .is_some_and(|advertised| !advertised.eq_ignore_ascii_case(&expected_fingerprint))
    {
        return None;
    }
    let fingerprint = expected_fingerprint;
    let transports: Vec<String> = fields
        .get("trans")
        .map(|value| {
            value
                .split(',')
                .filter(|item| !item.is_empty())
                .map(|item| item.to_string())
                .collect()
        })
        .filter(|items: &Vec<String>| !items.is_empty())
        .unwrap_or_else(|| vec!["lan".into()]);
    let battery = fields
        .get("battery")
        .and_then(|value| value.parse::<u8>().ok())
        .filter(|value| *value <= 100);
    Some(Advert {
        id,
        name,
        kind,
        os,
        addr,
        port,
        public_key,
        fingerprint,
        transports,
        battery,
        quality: 0,
    })
}

pub fn quality_from_latency(elapsed: Duration) -> u8 {
    let millis = elapsed.as_millis();
    if millis <= 5 {
        92
    } else if millis <= 20 {
        80
    } else if millis <= 60 {
        66
    } else if millis <= 150 {
        50
    } else {
        35
    }
}

pub fn format_device_line(record: &DeviceRecord) -> String {
    let caps = CAPABILITIES.join(",");
    let enabled = crate::naming::canonical_enabled(&record.enabled).join(",");
    let transports = if record.transports.is_empty() {
        "lan".to_string()
    } else {
        record.transports.join(",")
    };
    let mut line = format!(
        "device id={} name={} kind={} os={} addr={} quality={} trans={} key={} paired={} connected={}",
        record.id,
        percent_encode(&record.name),
        record.kind,
        record.os,
        record.addr,
        record.quality,
        transports,
        record.fingerprint,
        if record.paired { 1 } else { 0 },
        if record.connected { 1 } else { 0 }
    );
    if let Some(battery) = record.battery {
        line.push_str(&format!(" battery={battery}"));
    }
    line.push_str(&format!(
        " caps={caps} enabled={enabled} port={} pk={}",
        record.port, record.public_key
    ));
    line
}

pub fn advert_record(advert: &Advert) -> DeviceRecord {
    DeviceRecord {
        id: advert.id.clone(),
        name: advert.name.clone(),
        kind: advert.kind.clone(),
        os: advert.os.clone(),
        addr: advert.addr.clone(),
        port: advert.port,
        public_key: advert.public_key.clone(),
        fingerprint: advert.fingerprint.clone(),
        quality: advert.quality,
        transports: advert.transports.clone(),
        paired: false,
        connected: false,
        enabled: Vec::new(),
        battery: advert.battery,
    }
}

/// Off-link advertisements are never returned as device lines.
pub fn advert_line(advert: &Advert) -> Option<String> {
    if !is_on_link(&advert.addr) {
        return None;
    }
    Some(format_device_line(&advert_record(advert)))
}

/// Merge discovery results into stored records. An advertisement that reuses a
/// paired device id with a different key is ignored, never trusted.
/// Returns `(updated ids to save, skipped key mismatches)`.
pub fn merge_devices(stored: &mut Vec<DeviceRecord>, adverts: &[Advert]) -> (Vec<String>, usize) {
    let mut updated: Vec<String> = Vec::new();
    let mut skipped = 0usize;
    for advert in adverts {
        if let Some(record) = stored.iter_mut().find(|record| record.id == advert.id) {
            if record.paired
                && !crate::naming::constant_time_eq(
                    &record.public_key.to_ascii_lowercase(),
                    &advert.public_key.to_ascii_lowercase(),
                )
            {
                skipped += 1;
                continue;
            }
            record.addr = advert.addr.clone();
            record.port = advert.port;
            record.quality = advert.quality;
            record.transports = advert.transports.clone();
            if advert.battery.is_some() {
                record.battery = advert.battery;
            }
            if !updated.iter().any(|id| id == &record.id) {
                updated.push(record.id.clone());
            }
        } else {
            stored.push(advert_record(advert));
        }
    }
    stored.sort_by(|left, right| left.id.cmp(&right.id));
    (updated, skipped)
}

pub fn parse_avahi(text: &str) -> Vec<Advert> {
    let mut adverts = Vec::new();
    for line in text.lines() {
        if !line.starts_with('=') {
            continue;
        }
        let fields: Vec<&str> = line.split(';').collect();
        if fields.len() < 10 {
            continue;
        }
        if fields[4].trim() != MDNS_SERVICE {
            continue;
        }
        let service_name = fields[3].trim().to_string();
        let host_name = fields[6].trim().trim_end_matches(".local");
        let addr = fields[7].trim();
        let addr = addr.split('%').next().unwrap_or(addr).to_string();
        if addr.is_empty() {
            continue;
        }
        let Ok(port) = fields[8].trim().parse::<u16>() else {
            continue;
        };
        if port == 0 {
            continue;
        }
        let raw_txt = fields[9].trim().trim_matches('"');
        let mut txt_fields = std::collections::BTreeMap::new();
        for token in raw_txt.split_whitespace() {
            if let Some((key, value)) = token.split_once('=') {
                txt_fields.insert(key.to_string(), value.replace("\\032", " "));
            }
        }
        let id = txt_fields
            .get("id")
            .cloned()
            .filter(|value| is_valid_id(value))
            .or_else(|| {
                let slug: String = host_name
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c.to_ascii_lowercase() } else { '-' })
                    .collect();
                if is_valid_id(&slug) { Some(slug) } else { None }
            });
        let Some(id) = id else { continue };
        let public_key = txt_fields
            .get("pk")
            .map(|value| value.to_ascii_lowercase())
            .unwrap_or_default();
        let Ok(key_bytes) = hex::decode(&public_key) else { continue };
        if key_bytes.len() != 32 {
            continue;
        }
        let name = txt_fields
            .get("name")
            .and_then(|value| percent_decode(value))
            .unwrap_or(service_name);
        let kind = txt_fields.get("kind").cloned().unwrap_or_else(|| "laptop".into());
        let os = txt_fields.get("os").cloned().unwrap_or_else(|| "linux".into());
        let transports: Vec<String> = txt_fields
            .get("trans")
            .map(|value| value.split(',').filter(|v| !v.is_empty()).map(|v| v.to_string()).collect())
            .filter(|items: &Vec<String>| !items.is_empty())
            .unwrap_or_else(|| vec!["wifi".into()]);
        let expected_fingerprint = fingerprint(&key_bytes);
        if txt_fields
            .get("fp")
            .is_some_and(|advertised| !advertised.eq_ignore_ascii_case(&expected_fingerprint))
        {
            continue;
        }
        let fingerprint = expected_fingerprint;
        adverts.push(Advert {
            id,
            name,
            kind,
            os,
            addr,
            port,
            public_key,
            fingerprint,
            transports,
            battery: None,
            quality: 0,
        });
    }
    adverts
}

fn run_avahi_browse(timeout: Duration) -> Option<String> {
    let mut child = Command::new("avahi-browse")
        .args(["-rtp", MDNS_SERVICE])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
    let output = child.wait_with_output().ok()?;
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

/// A discovery packet is only trusted when its source address is on-link too,
/// so an off-link sender cannot inject a beacon with a private address in it.
fn beacon_source_is_on_link(source: IpAddr) -> bool {
    is_on_link(&source.to_string())
}

/// Send one UDP query, collect beacons for the timeout, then try mDNS. Every
/// advertisement is checked against the local-link guard.
pub fn discover(timeout: Duration, discovery_port: u16) -> DiscoveryResult {
    let mut adverts: Vec<Advert> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut rejected = 0usize;
    if timeout.is_zero() {
        return DiscoveryResult { adverts, rejected };
    }
    let started = Instant::now();
    if let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) {
        let _ = socket.set_broadcast(true);
        let _ = socket.send_to(QUERY.as_bytes(), (Ipv4Addr::BROADCAST, discovery_port));
        let _ = socket.send_to(QUERY.as_bytes(), (Ipv4Addr::LOCALHOST, discovery_port));
        let mut buffer = [0u8; 4096];
        loop {
            let elapsed = started.elapsed();
            if elapsed >= timeout {
                break;
            }
            let remaining = timeout - elapsed;
            let _ = socket.set_read_timeout(Some(remaining.min(Duration::from_millis(25))));
            match socket.recv_from(&mut buffer) {
                Ok((length, source)) => {
                    if !beacon_source_is_on_link(source.ip()) {
                        rejected += 1;
                        continue;
                    }
                    let text = String::from_utf8_lossy(&buffer[..length]);
                    for line in text.lines() {
                        let Some(mut advert) = parse_beacon(line) else { continue };
                        if !is_on_link(&advert.addr) {
                            rejected += 1;
                            continue;
                        }
                        if !seen.insert(advert.id.clone()) {
                            continue;
                        }
                        advert.quality = quality_from_latency(started.elapsed());
                        adverts.push(advert);
                    }
                }
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock
                        || error.kind() == io::ErrorKind::TimedOut => {}
                Err(_) => break,
            }
        }
        let avahi_started = Instant::now();
        if let Some(text) = run_avahi_browse(timeout.min(Duration::from_millis(1200))) {
            for mut advert in parse_avahi(&text) {
                if !is_on_link(&advert.addr) {
                    rejected += 1;
                    continue;
                }
                if !seen.insert(advert.id.clone()) {
                    continue;
                }
                advert.quality = quality_from_latency(avahi_started.elapsed());
                adverts.push(advert);
            }
        }
    }
    DiscoveryResult { adverts, rejected }
}

/// Reply with this device's beacon while a listener is active.
pub fn udp_responder(socket: UdpSocket, advert: Advert, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> io::Result<()> {
    socket.set_read_timeout(Some(Duration::from_millis(100)))?;
    let reply = format_beacon(&advert);
    let mut buffer = [0u8; 1024];
    while !stop.load(std::sync::atomic::Ordering::SeqCst) {
        match socket.recv_from(&mut buffer) {
            Ok((length, source)) => {
                let text = String::from_utf8_lossy(&buffer[..length]);
                if text.trim_start().starts_with("AETHER-CONNECT-DISCOVER") {
                    let _ = socket.send_to(reply.as_bytes(), source);
                }
            }
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock
                    || error.kind() == io::ErrorKind::TimedOut => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn _assert_socket_addr(_: SocketAddr) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_advert() -> Advert {
        Advert {
            id: "peer".into(),
            name: "Test Peer 2".into(),
            kind: "laptop".into(),
            os: "linux".into(),
            addr: "192.168.1.50".into(),
            port: 41338,
            public_key: "ab".repeat(32),
            fingerprint: fingerprint(&hex::decode("ab".repeat(32)).unwrap()),
            transports: vec!["lan".into()],
            battery: Some(80),
            quality: 80,
        }
    }

    #[test]
    fn beacon_round_trips_and_rejects_bad_keys() {
        let advert = sample_advert();
        let line = format_beacon(&advert);
        let parsed = parse_beacon(&line).expect("beacon should parse");
        assert_eq!(parsed.id, "peer");
        assert_eq!(parsed.name, "Test Peer 2");
        assert_eq!(parsed.port, 41338);
        assert_eq!(parsed.public_key, "ab".repeat(32));
        assert_eq!(parsed.battery, Some(80));
        assert!(parse_beacon("AETHER-CONNECT-BEACON 1 id=peer addr=192.168.1.2 port=1 pk=short").is_none());
        assert!(parse_beacon("something else").is_none());
        assert!(parse_beacon(&format_beacon(&advert)).is_some());
        let mut forged = advert.clone();
        forged.fingerprint = "AA:BB:CC:DD".into();
        assert!(parse_beacon(&format_beacon(&forged)).is_none(), "a fingerprint that does not match the advertised key must be refused");
    }

    #[test]
    fn device_line_matches_the_shell_protocol() {
        let advert = sample_advert();
        let line = advert_line(&advert).unwrap();
        assert!(line.starts_with(&format!(
            "device id=peer name=Test%20Peer%202 kind=laptop os=linux addr=192.168.1.50 quality=80 trans=lan key={} paired=0 connected=0",
            advert.fingerprint
        )));
        assert!(line.contains("battery=80"));
        assert!(line.contains("caps=clipboard,notifications,battery,files,links,media,controls,messages"));
        assert!(line.contains("enabled= "));
        assert!(line.contains("port=41338"));
        assert!(line.contains(&format!("pk={}", "ab".repeat(32))));
    }

    #[test]
    fn public_addresses_are_never_device_lines() {
        let mut advert = sample_advert();
        advert.addr = "8.8.8.8".into();
        assert!(advert_line(&advert).is_none());
    }

    #[test]
    fn avahi_output_is_parsed_and_filtered() {
        let text = concat!(
            "+;eth0;IPv4;Studio;_aether-connect._tcp;local;studio.local;192.168.1.8;41338;\"id=studio name=Studio\\032PC kind=laptop os=linux pk=",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            " trans=wifi\"\n",
            "=;eth0;IPv4;Studio;_aether-connect._tcp;local;studio.local;192.168.1.8;41338;\"id=studio name=Studio\\032PC kind=laptop os=linux pk=",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            " trans=wifi\"\n",
            "=;eth0;IPv4;Outside;_aether-connect._tcp;local;outside.local;203.0.113.9;41339;\"id=outside name=Outside pk=",
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\"\n",
            "=;eth0;IPv4;Impostor;_aether-connect._tcp;local;impostor.local;192.168.1.99;41340;\"id=impostor name=Impostor pk=",
            "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc fp=00:00:00\"\n"
        );
        let adverts = parse_avahi(text);
        assert_eq!(adverts.len(), 2);
        assert_eq!(adverts[0].id, "studio");
        assert_eq!(adverts[0].name, "Studio PC");
        assert_eq!(adverts[0].addr, "192.168.1.8");
        assert_eq!(adverts[0].transports, vec!["wifi".to_string()]);
        assert!(!is_on_link(&adverts[1].addr));
    }

    #[test]
    fn merge_updates_endpoints_but_ignores_a_changed_key_for_a_paired_id() {
        let mut stored = vec![DeviceRecord {
            id: "peer".into(),
            name: "Paired Peer".into(),
            kind: "laptop".into(),
            os: "linux".into(),
            addr: "192.168.1.2".into(),
            port: 41338,
            public_key: "ab".repeat(32),
            fingerprint: "AA:BB:CC".into(),
            quality: 60,
            transports: vec!["lan".into()],
            paired: true,
            connected: false,
            enabled: vec!["files".into()],
            battery: None,
        }];
        let mut advert = sample_advert();
        advert.addr = "192.168.1.9".into();
        advert.port = 50000;
        advert.quality = 90;
        let (updated, skipped) = merge_devices(&mut stored, &[advert.clone()]);
        assert_eq!(updated, vec!["peer".to_string()]);
        assert_eq!(skipped, 0);
        assert_eq!(stored[0].addr, "192.168.1.9");
        assert_eq!(stored[0].port, 50000);
        assert_eq!(stored[0].quality, 90);
        assert_eq!(stored[0].name, "Paired Peer");

        let mut impostor = advert;
        impostor.public_key = "cd".repeat(32);
        impostor.addr = "10.0.0.66".into();
        let (updated, skipped) = merge_devices(&mut stored, &[impostor]);
        assert!(updated.is_empty());
        assert_eq!(skipped, 1);
        assert_eq!(stored[0].addr, "192.168.1.9");
    }

    #[test]
    fn quality_is_measured_from_latency() {
        assert!(quality_from_latency(Duration::from_millis(1)) > quality_from_latency(Duration::from_millis(100)));
    }

    #[test]
    fn only_on_link_sources_are_trusted_for_beacons() {
        for source in [
            "127.0.0.1".parse::<IpAddr>().unwrap(),
            "192.168.1.20".parse::<IpAddr>().unwrap(),
            "10.1.2.3".parse::<IpAddr>().unwrap(),
            "fe80::1".parse::<IpAddr>().unwrap(),
        ] {
            assert!(beacon_source_is_on_link(source), "{source} should be accepted");
        }
        for source in [
            "8.8.8.8".parse::<IpAddr>().unwrap(),
            "203.0.113.9".parse::<IpAddr>().unwrap(),
            "2001:db8::1".parse::<IpAddr>().unwrap(),
        ] {
            assert!(!beacon_source_is_on_link(source), "{source} should be rejected");
        }
    }
}
