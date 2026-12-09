//! Aether Network Center: parsing, approval policy, secret handling and
//! diagnostics. These tests drive the real engine with scripted `nmcli`, `ping`
//! and `getent` output, so they run on any host without a network.

use aether_shell::network::{
    demo_network, parse_connections, parse_ping, parse_wifi_list, split_terse, DiagStatus, LinkState,
    Change, Network, ProxyMode, Security,
};
use aether_shell::network::ScriptRunner;
use aether_shell::store::Runner;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

fn settle(network: &mut Network) {
    for _ in 0..400 {
        network.poll();
        if !network.loading && !network.diagnosing && !network.measuring {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the network engine did not settle");
}

fn runner() -> Arc<ScriptRunner> {
    let runner = Arc::new(ScriptRunner::new());
    runner.add("nmcli --version", 0, "nmcli tool, version 1.46.0\n");
    runner.add(
        "nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device status",
        0,
        "wlan0:wifi:connected:Aether Studio\nenp0s31f6:ethernet:unavailable:\nlo:loopback:connected (externally):lo\n",
    );
    runner.add(
        "nmcli -t -f NAME,TYPE,DEVICE connection show --active",
        0,
        "Aether Studio:802-11-wireless:wlan0\nWork WG:wireguard:wg0\n",
    );
    runner.add(
        "nmcli -t -f NAME,TYPE,AUTOCONNECT connection show",
        0,
        "Aether Studio:802-11-wireless:yes\nCafe\\:Lumen:802-11-wireless:no\nWork WG:wireguard:yes\nTravel VPN:vpn:no\n",
    );
    runner.add(
        "nmcli -t -f IN-USE,SSID,BSSID,SIGNAL,SECURITY,CHAN,RATE device wifi list",
        0,
        "*:Aether Studio:AA\\:BB\\:CC\\:DD\\:EE\\:01:82:WPA3:44:866 Mbit/s\n :Cafe\\:Lumen:AA\\:BB\\:CC\\:DD\\:EE\\:02:61:WPA2:6:130 Mbit/s\n :Guest:AA\\:BB\\:CC\\:DD\\:EE\\:03:70: :11:54 Mbit/s\n",
    );
    runner.add(
        "nmcli -t -f GENERAL.HWADDR,GENERAL.DRIVER,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP4.DOMAIN,IP6.ADDRESS,MTU device show wlan0",
        0,
        "GENERAL.HWADDR:3C:9F:81:22:44:10\nGENERAL.DRIVER:iwlwifi\nIP4.ADDRESS:192.168.1.42/24\nIP4.GATEWAY:192.168.1.1\nIP4.DNS:1.1.1.1,1.0.0.1\nIP4.DOMAIN[1]:studio.lan\nMTU:1500\n",
    );
    runner.add(
        "nmcli -t -f GENERAL.HWADDR,GENERAL.DRIVER,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP4.DOMAIN,IP6.ADDRESS,MTU device show enp0s31f6",
        0,
        "GENERAL.HWADDR:54:BF:64:00:11:22\nGENERAL.DRIVER:e1000e\nMTU:1500\n",
    );
    runner.add("nmcli -t -f NAME,DEVICE connection show --active", 0, "Aether Studio:wlan0\nWork WG:wg0\n");
    runner.add(
        "nmcli -t -f proxy.method,proxy.pac-url connection show Aether Studio",
        0,
        "proxy.method:auto\nproxy.pac-url:http://wpad/wpad.dat\n",
    );
    runner.add(
        "nmcli -t -f 802-11-wireless.cloned-mac-address connection show Aether Studio",
        0,
        "802-11-wireless.cloned-mac-address:random\n",
    );
    runner.add("resolvectl status", 0, "       Protocols: +LLMNR +mDNS +DNSOverTLS DNSSEC=no/unsupported\n");
    runner.add("nmcli connection modify Aether Studio ipv4.dns 9.9.9.9 ipv6.dns 9.9.9.9", 0, "");
    runner.add("nmcli connection up Aether Studio", 0, "");
    runner.add("nmcli networking connectivity check", 0, "full\n");
    runner.add("wg --version", 0, "wireguard-tools v1.0.20210914\n");
    runner.add("openvpn --version", 0, "OpenVPN 2.6.8\n");
    runner.add("resolvectl --version", 0, "systemd 255\n");
    runner.add("rfkill --version", 0, "rfkill 2.39\n");
    runner.add(
        "ping -c 4 -W 2 192.168.1.1",
        0,
        "4 packets transmitted, 4 received, 0% packet loss, time 3004ms\nrtt min/avg/max/mdev = 1.4/1.5/1.6/0.03 ms\n",
    );
    runner.add(
        "ping -c 4 -W 2 1.1.1.1",
        0,
        "4 packets transmitted, 4 received, 0% packet loss, time 3011ms\nrtt min/avg/max/mdev = 17.1/18.4/19.7/0.8 ms\n",
    );
    runner.add("getent hosts example.com", 0, "93.184.215.14 example.com\n");
    runner
}

#[test]
fn terse_output_keeps_escaped_colons() {
    let fields = split_terse(r"*:Cafe\:Lumen:AA\:BB\:CC\:DD\:EE\:01:82:WPA3:44:866 Mbit/s");
    assert_eq!(fields.len(), 7);
    assert_eq!(fields[1], "Cafe:Lumen");
    assert_eq!(fields[2], "AA:BB:CC:DD:EE:01");
}

#[test]
fn security_and_band_are_classified() {
    assert_eq!(Security::parse("WPA3"), Security::Wpa3);
    assert_eq!(Security::parse("WPA1 WPA2"), Security::Wpa2);
    assert_eq!(Security::parse("WPA2 802.1X"), Security::Enterprise);
    assert_eq!(Security::parse(""), Security::Open);
    assert!(!Security::Open.secure());
    assert!(Security::Wep.secure());

    let networks = parse_wifi_list(
        "*:Aether Studio:AA\\:BB\\:CC\\:DD\\:EE\\:01:82:WPA3:44:866 Mbit/s\n :Guest:AA\\:BB\\:CC\\:DD\\:EE\\:03:70: :11:54 Mbit/s\n",
    );
    assert!(networks.first().is_some_and(|network| network.active));
    assert_eq!(networks[0].band(), "5 GHz");
    assert!(networks.iter().any(|network| network.ssid == "Guest" && network.security == Security::Open));
}

#[test]
fn saved_profiles_mark_the_active_one() {
    let mut active = BTreeMap::new();
    active.insert("Aether Studio".to_string(), ("802-11-wireless".to_string(), "wlan0".to_string()));
    let saved = parse_connections("Aether Studio:802-11-wireless:yes\nTravel VPN:vpn:no\n", &active);
    assert!(saved.iter().any(|profile| profile.name == "Aether Studio" && profile.active && profile.autoconnect));
    assert!(saved.iter().any(|profile| profile.name == "Travel VPN" && !profile.active));
    assert_eq!(saved[0].name, "Aether Studio", "the active profile sorts first");
}

#[test]
fn ping_parsing_reports_loss_and_latency() {
    let ok = parse_ping("4 packets transmitted, 4 received, 0% packet loss, time 3004ms\nrtt min/avg/max/mdev = 17.1/18.4/19.7/0.8 ms\n", true).expect("parse");
    assert!(ok.ok);
    assert!((ok.avg_ms.unwrap() - 18.4).abs() < 0.01);
    let lost = parse_ping("4 packets transmitted, 0 received, 100% packet loss, time 3010ms\n", false).expect("parse");
    assert!(!lost.ok);
    assert_eq!(lost.loss_percent, Some(100.0));
}

#[test]
fn the_engine_reads_a_live_connection() {
    let runner = runner();
    let mut network = Network::new(runner.clone());
    settle(&mut network);
    assert_eq!(network.link, LinkState::Connected);
    assert_eq!(network.ssid.as_deref(), Some("Aether Studio"));
    assert!(network.wifi.len() >= 3);
    assert!(network.vpns.iter().any(|vpn| vpn.name == "Work WG"));
    assert_eq!(network.dns.servers, ["1.1.1.1", "1.0.0.1"]);
    assert_eq!(network.dns.search, ["studio.lan"]);
    assert!(network.dns.encrypted, "DoT is reported by resolvectl");
    assert_eq!(network.proxy.mode(), ProxyMode::Auto);
    assert_eq!(network.proxy.pac_url, "http://wpad/wpad.dat");
    assert!(network.mac_randomization, "the profile's cloned MAC is read back");
    assert!(network.active_interface().is_some_and(|interface| interface.ipv4.starts_with("192.168.1.42")));
    // The negotiated rate is never presented as an internet speed.
    assert_eq!(network.internet_speed_label(), "not measured");
    assert_eq!(network.link_speed_label(), "866 Mbit/s link");
}

#[test]
fn dns_and_proxy_changes_wait_for_approval() {
    let runner = runner();
    let mut network = Network::new(runner.clone());
    settle(&mut network);
    let before = runner.calls().len();
    network.set_dns(vec!["9.9.9.9".into()]);
    assert!(network.pending.as_ref().is_some_and(|pending| matches!(pending.change, Change::Dns(_))));
    assert_eq!(runner.calls().len(), before, "nothing runs before approval");
    network.cancel_pending();
    assert!(network.pending.is_none());
    network.set_proxy(ProxyMode::Auto, "http://wpad/wpad.dat".into());
    assert!(network.pending.is_some());
}

#[test]
fn changes_target_the_profile_not_the_device() {
    let runner = runner();
    let mut network = Network::new(runner.clone());
    settle(&mut network);
    network.set_dns(vec!["9.9.9.9".into()]);
    network.approve();
    settle(&mut network);
    let calls = runner.calls();
    assert!(
        calls.iter().any(|call| call == "nmcli connection modify Aether Studio ipv4.dns 9.9.9.9 ipv6.dns 9.9.9.9"),
        "connection modify did not target the profile: {calls:?}"
    );
    assert!(calls.iter().any(|call| call == "nmcli connection up Aether Studio"), "{calls:?}");
}

#[test]
fn a_wifi_key_never_becomes_an_argument() {
    let runner = runner();
    let mut network = Network::new(runner.clone());
    settle(&mut network);
    network.request_wifi("Cafe:Lumen", Security::Wpa2, "correct-horse-battery".into());
    let pending = network.pending.clone().expect("pending");
    assert!(!pending.title.contains("correct-horse"));
    assert!(!pending.body.contains("correct-horse"));
    network.approve();
    settle(&mut network);
    let calls = runner.calls();
    assert!(!calls.iter().any(|call| call.contains("correct-horse")), "the key reached argv: {calls:?}");
    assert!(calls.iter().any(|call| call.contains("passwd-file")), "no passwd-file: {calls:?}");
    assert!(calls.iter().any(|call| call.starts_with("nmcli device wifi connect Cafe:Lumen")), "{calls:?}");
    assert!(!calls.iter().any(|call| call.contains("sh -c") || call.contains("bash -c")));
    assert!(!network.notice.clone().unwrap_or_default().contains("correct-horse"));
}

#[test]
fn a_missing_network_manager_is_reported_without_inventing_state() {
    let runner = Arc::new(ScriptRunner::new());
    runner.add_error("nmcli --version", 127, "nmcli: not found");
    let mut network = Network::new(runner.clone());
    settle(&mut network);
    assert_eq!(network.link, LinkState::Unavailable);
    assert!(network.wifi.is_empty());
    assert!(network.saved.is_empty());
    assert!(network.advice().1.to_lowercase().contains("networkmanager"));
    assert!(runner.calls().iter().all(|call| call.starts_with("nmcli --version")), "{:?}", runner.calls());
    // Asking for a change still asks first; nothing is executed without it.
    let before = runner.calls().len();
    network.set_dns(vec!["1.1.1.1".into()]);
    assert!(network.pending.is_some());
    assert_eq!(runner.calls().len(), before);
    // Approving without the service refuses; it does not try and fail.
    network.approve();
    assert_eq!(runner.calls().len(), before, "a command ran without NetworkManager");
    assert!(network.notice.clone().unwrap_or_default().to_lowercase().contains("networkmanager"));
}

#[test]
fn diagnostics_name_the_layer_that_failed() {
    let mut network = demo_network();
    assert!(network.diagnostics.iter().any(|check| check.id == "gateway" && check.status == DiagStatus::Pass));
    network.probes.internet_ping = Some(aether_shell::network::Probe { ok: false, avg_ms: None, loss_percent: Some(100.0), detail: "100% loss".into() });
    network.probes.dns_query = Some(aether_shell::network::Probe { ok: false, avg_ms: None, loss_percent: None, detail: "no answer".into() });
    let checks = network.evaluate();
    assert!(checks.iter().any(|check| check.id == "dns" && check.status == DiagStatus::Fail));
    assert!(checks.iter().any(|check| check.id == "internet" && check.status == DiagStatus::Fail));
    assert!(checks.iter().any(|check| check.id == "gateway" && check.status == DiagStatus::Pass), "a working gateway must not be blamed for an uplink failure");
    assert!(network.diagnostic_summary().contains("failed"));

    network.link = LinkState::Disconnected;
    let offline = network.evaluate();
    assert!(offline.iter().any(|check| check.id == "link" && check.status == DiagStatus::Fail));
    assert!(offline.iter().filter(|check| check.status == DiagStatus::Skip).count() >= 4, "dependent checks must be skipped, not guessed");
}

#[test]
fn a_vpn_without_a_handshake_is_not_called_healthy() {
    let mut network = demo_network();
    assert!(network.vpns[0].healthy());
    network.vpns[0].handshake = Some("never".into());
    assert!(!network.vpns[0].healthy());
    assert!(!network.advice().1.to_lowercase().contains("anonymous"), "the VPN advice must not promise anonymity: {}", network.advice().1);
}

#[test]
fn an_ai_request_to_change_config_still_requires_approval() {
    let mut network = demo_network();
    network.ask = "why is my connection slow?".into();
    network.ask();
    let answer = network.answer.clone().expect("an answer");
    assert!(!answer.evidence.is_empty());
    network.ask = "set my DNS to 8.8.8.8".into();
    network.ask();
    assert!(network.answer.as_ref().is_some_and(|answer| answer.change.is_some()));
    assert!(network.pending.is_none(), "asking must not apply anything");
    network.accept_answer_change();
    assert!(network.pending.is_some(), "the change becomes an approval card");
}
