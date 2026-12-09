//! Scripted network backend and the `--test-network` harness.
//!
//! Nothing here runs in a normal session. `demo_network` fills the window for
//! captures and `--test-network` drives the real parsers and policy against
//! scripted command output, so Wi-Fi parsing, DNS approval, diagnostics and
//! offline behaviour can be tested on any host without touching a real link.

use super::*;
use std::sync::Mutex;

#[derive(Clone)]
struct Reply {
    command: String,
    code: i32,
    stdout: String,
    stderr: String,
}

pub struct ScriptRunner {
    replies: Mutex<Vec<Reply>>,
    calls: Mutex<Vec<String>>,
}

impl ScriptRunner {
    pub fn new() -> Self {
        Self { replies: Mutex::new(Vec::new()), calls: Mutex::new(Vec::new()) }
    }

    pub fn add(&self, command: &str, code: i32, stdout: &str) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: stdout.to_string(),
            stderr: String::new(),
        });
    }

    pub fn add_error(&self, command: &str, code: i32, stderr: &str) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: String::new(),
            stderr: stderr.to_string(),
        });
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn reply(&self, command: &str) -> Option<Reply> {
        self.replies
            .lock()
            .unwrap()
            .iter()
            .find(|reply| {
                reply.command == command
                    || reply
                        .command
                        .strip_suffix('*')
                        .is_some_and(|prefix| command.starts_with(prefix))
            })
            .cloned()
    }
}

fn key(program: &str, args: &[&str]) -> String {
    if args.is_empty() {
        program.to_string()
    } else {
        format!("{program} {}", args.join(" "))
    }
}

impl Runner for ScriptRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String> {
        let command = key(program, args);
        self.calls.lock().unwrap().push(command.clone());
        match self.reply(&command) {
            Some(reply) => Ok(RunOutput {
                code: reply.code,
                stdout: reply.stdout,
                stderr: reply.stderr,
            }),
            None => Ok(RunOutput {
                code: 1,
                stdout: String::new(),
                stderr: format!("{command}: not scripted"),
            }),
        }
    }

    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        _cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let output = self.run(program, args)?;
        for line in output.stdout.lines() {
            on_line(line);
        }
        Ok(output.code)
    }
}

struct Checks {
    passed: usize,
    failed: usize,
}

impl Checks {
    fn check(&mut self, label: &str, ok: bool, detail: impl std::fmt::Display) {
        if ok {
            self.passed += 1;
            println!("  ok   {label}");
        } else {
            self.failed += 1;
            println!("  FAIL {label} — {detail}");
        }
    }
}

fn fixture_runner() -> Arc<ScriptRunner> {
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
        "Aether Studio:802-11-wireless:yes\nHomeNet:802-11-wireless:yes\nCafe\\:Lumen:802-11-wireless:no\nWork WG:wireguard:yes\nTravel VPN:vpn:no\nWired Office:802-3-ethernet:yes\n",
    );
    runner.add(
        "nmcli -t -f IN-USE,SSID,BSSID,SIGNAL,SECURITY,CHAN,RATE device wifi list",
        0,
        "*:Aether Studio:AA\\:BB\\:CC\\:DD\\:EE\\:01:82:WPA3:44:866 Mbit/s\n :Cafe\\:Lumen:AA\\:BB\\:CC\\:DD\\:EE\\:02:61:WPA2:6:130 Mbit/s\n :Guest:AA\\:BB\\:CC\\:DD\\:EE\\:03:70: :11:54 Mbit/s\n :Neighbour 2.4:AA\\:BB\\:CC\\:DD\\:EE\\:04:33:WPA1 WPA2:1:72 Mbit/s\n",
    );
    runner.add(
        "nmcli -t -f GENERAL.HWADDR,GENERAL.DRIVER,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP4.DOMAIN,IP6.ADDRESS,MTU device show wlan0",
        0,
        "GENERAL.HWADDR:3C:9F:81:22:44:10\nGENERAL.DRIVER:iwlwifi\nIP4.ADDRESS:192.168.1.42/24\nIP4.GATEWAY:192.168.1.1\nIP4.DNS:1.1.1.1,1.0.0.1\nIP4.DOMAIN[1]:studio.lan\nIP6.ADDRESS:fd00::42/64\nMTU:1500\n",
    );
    runner.add(
        "nmcli -t -f GENERAL.HWADDR,GENERAL.DRIVER,IP4.ADDRESS,IP4.GATEWAY,IP4.DNS,IP4.DOMAIN,IP6.ADDRESS,MTU device show enp0s31f6",
        0,
        "GENERAL.HWADDR:54:BF:64:00:11:22\nGENERAL.DRIVER:e1000e\nMTU:1500\n",
    );
    runner.add(
        "nmcli -t -f IP4.GATEWAY device show wlan0",
        0,
        "IP4.GATEWAY:192.168.1.1\n",
    );
    runner.add("nmcli networking connectivity check", 0, "full\n");
    runner.add("wg --version", 0, "wireguard-tools v1.0.20210914\n");
    runner.add("openvpn --version", 0, "OpenVPN 2.6.8\n");
    runner.add("resolvectl --version", 0, "systemd 255 (255.4)\n");
    runner.add("rfkill --version", 0, "rfkill from util-linux 2.39.3\n");
    runner.add(
        "ping -c 4 -W 2 192.168.1.1",
        0,
        "PING 192.168.1.1 (192.168.1.1) 56(84) bytes of data.\n64 bytes from 192.168.1.1: icmp_seq=1 ttl=64 time=1.42 ms\n64 bytes from 192.168.1.1: icmp_seq=2 ttl=64 time=1.51 ms\n\n--- 192.168.1.1 ping statistics ---\n4 packets transmitted, 4 received, 0% packet loss, time 3004ms\nrtt min/avg/max/mdev = 1.402/1.468/1.512/0.031 ms\n",
    );
    runner.add(
        "ping -c 4 -W 2 1.1.1.1",
        0,
        "PING 1.1.1.1 (1.1.1.1) 56(84) bytes of data.\n64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=17.9 ms\n\n--- 1.1.1.1 ping statistics ---\n4 packets transmitted, 4 received, 0% packet loss, time 3011ms\nrtt min/avg/max/mdev = 17.1/18.4/19.7/0.8 ms\n",
    );
    runner.add("getent hosts example.com", 0, "93.184.215.14 example.com\n");
    runner
}

/// Capture data: a laptop on 5 GHz Wi-Fi with a working WireGuard tunnel, a
/// second saved network, a couple of nearby ones and a completed diagnostic run.
pub fn demo_network() -> Network {
    let mut network = Network::blank(Arc::new(ScriptRunner::new()));
    network.captured = true;
    network.loaded = true;
    network.loading = false;
    // A capture must never start a live read that would overwrite this data.
    network.last_refresh = std::time::Instant::now();
    network.last_tick = std::time::Instant::now();
    network.rx = None;
    network.section = Section::Overview;
    network.link = LinkState::Connected;
    network.primary = "wlan0".into();
    network.ssid = Some("Aether Studio".into());
    network.signal = Some(78);
    network.support = Support {
        network_manager: true,
        nmcli: true,
        wireguard: true,
        openvpn: true,
        bluetooth: true,
        resolvectl: true,
        curl: true,
    };
    network.interfaces = vec![
        Interface {
            name: "wlan0".into(),
            medium: Medium::Wifi,
            state: LinkState::Connected,
            connection: "Aether Studio".into(),
            mac: "3C:9F:81:22:44:10".into(),
            ipv4: "192.168.1.42/24".into(),
            ipv6: "fd00::42/64".into(),
            dns: vec!["1.1.1.1".into(), "1.0.0.1".into()],
            search: vec!["studio.lan".into()],
            gateway: "192.168.1.1".into(),
            link_speed_mbps: Some(866),
            rx_bytes: 214_748_364,
            tx_bytes: 18_942_112,
            driver: "iwlwifi".into(),
            mtu: Some(1500),
        },
        Interface {
            name: "enp0s31f6".into(),
            medium: Medium::Ethernet,
            state: LinkState::Disconnected,
            connection: String::new(),
            mac: "54:BF:64:00:11:22".into(),
            ipv4: String::new(),
            ipv6: String::new(),
            dns: Vec::new(),
            search: Vec::new(),
            gateway: String::new(),
            link_speed_mbps: Some(1000),
            rx_bytes: 0,
            tx_bytes: 0,
            driver: "e1000e".into(),
            mtu: Some(1500),
        },
        Interface {
            name: "wg0".into(),
            medium: Medium::Vpn,
            state: LinkState::Connected,
            connection: "Work WG".into(),
            mac: String::new(),
            ipv4: "10.7.0.2/32".into(),
            ipv6: String::new(),
            dns: vec!["10.7.0.1".into()],
            search: Vec::new(),
            gateway: String::new(),
            link_speed_mbps: None,
            rx_bytes: 91_223_004,
            tx_bytes: 12_004_551,
            driver: "wireguard".into(),
            mtu: Some(1420),
        },
    ];
    network.rx_bytes = 214_748_364;
    network.tx_bytes = 18_942_112;
    network.wifi = vec![
        WifiNetwork { ssid: "Aether Studio".into(), bssid: "AA:BB:CC:DD:EE:01".into(), signal: 78, security: Security::Wpa3, channel: 44, rate_mbps: Some(866), saved: true, active: true },
        WifiNetwork { ssid: "Cafe Lumen".into(), bssid: "AA:BB:CC:DD:EE:02".into(), signal: 61, security: Security::Wpa2, channel: 6, rate_mbps: Some(130), saved: true, active: false },
        WifiNetwork { ssid: "Guest".into(), bssid: "AA:BB:CC:DD:EE:03".into(), signal: 70, security: Security::Open, channel: 11, rate_mbps: Some(54), saved: false, active: false },
        WifiNetwork { ssid: "Neighbour 2.4".into(), bssid: "AA:BB:CC:DD:EE:04".into(), signal: 34, security: Security::Wpa2, channel: 1, rate_mbps: Some(72), saved: false, active: false },
        WifiNetwork { ssid: "Studio-IoT".into(), bssid: "AA:BB:CC:DD:EE:05".into(), signal: 52, security: Security::Wpa2, channel: 100, rate_mbps: Some(400), saved: false, active: false },
    ];
    network.saved = vec![
        SavedNetwork { name: "Aether Studio".into(), medium: Medium::Wifi, autoconnect: true, active: true, last_used: "active now".into() },
        SavedNetwork { name: "Cafe Lumen".into(), medium: Medium::Wifi, autoconnect: false, active: false, last_used: "3 days ago".into() },
        SavedNetwork { name: "HomeNet".into(), medium: Medium::Wifi, autoconnect: true, active: false, last_used: "last week".into() },
        SavedNetwork { name: "Phone Hotspot".into(), medium: Medium::Wifi, autoconnect: false, active: false, last_used: "yesterday".into() },
        SavedNetwork { name: "Wired Office".into(), medium: Medium::Ethernet, autoconnect: true, active: false, last_used: "Monday".into() },
        SavedNetwork { name: "Work WG".into(), medium: Medium::Vpn, autoconnect: true, active: true, last_used: "active now".into() },
        SavedNetwork { name: "Travel VPN".into(), medium: Medium::Vpn, autoconnect: false, active: false, last_used: "two weeks ago".into() },
    ];
    network.vpns = vec![
        Vpn {
            name: "Work WG".into(),
            kind: VpnKind::WireGuard,
            endpoint: "198.51.100.7:51820".into(),
            dns: vec!["10.7.0.1".into()],
            active: true,
            autoconnect: true,
            handshake: Some("42 s ago".into()),
            rx: 91_223_004,
            tx: 12_004_551,
        },
        Vpn {
            name: "Travel VPN".into(),
            kind: VpnKind::OpenVpn,
            endpoint: "vpn.example.net:1194/udp".into(),
            dns: vec!["10.8.0.1".into()],
            active: false,
            autoconnect: false,
            handshake: None,
            rx: 0,
            tx: 0,
        },
    ];
    network.dns = DnsSettings {
        mode: DnsMode::Custom,
        servers: vec!["1.1.1.1".into(), "1.0.0.1".into()],
        search: vec!["studio.lan".into()],
        encrypted: true,
        resolver: "systemd-resolved · DoT".into(),
    };
    network.proxy = ProxySettings { mode: Some(ProxyMode::Off), pac_url: String::new() };
    network.mac_randomization = true;
    network.measurement = Some(Measurement {
        at: "13:02".into(),
        ping_ms: Some(18.0),
        jitter_ms: Some(3.1),
        loss_percent: Some(0.0),
        down_mbps: Some(212.4),
        up_mbps: Some(38.2),
    });
    network.probes = Probes {
        gateway_ping: Some(Probe { ok: true, avg_ms: Some(1.5), loss_percent: Some(0.0), detail: "1 ms avg · 0% loss".into() }),
        internet_ping: Some(Probe { ok: true, avg_ms: Some(18.0), loss_percent: Some(0.0), detail: "18 ms avg · 0% loss".into() }),
        dns_query: Some(Probe { ok: true, avg_ms: None, loss_percent: Some(0.0), detail: "resolved in 12 ms".into() }),
        dns_name: "example.com".into(),
        tested_at: "13:04".into(),
    };
    network.diagnostics = network.evaluate();
    network.last_scan = "13:04".into();
    network.history = [
        ("12:02", 240.0, 42.0),
        ("12:22", 380.0, 61.0),
        ("12:42", 120.0, 18.0),
        ("13:02", 860.0, 104.0),
        ("13:22", 1480.0, 220.0),
        ("13:42", 640.0, 96.0),
        ("14:02", 2120.0, 310.0),
        ("14:22", 980.0, 150.0),
        ("14:42", 420.0, 54.0),
        ("15:02", 760.0, 88.0),
    ]
    .iter()
    .map(|(at, down, up)| Sample { at: at.to_string(), down_kbps: *down, up_kbps: *up })
    .collect();
    network.notice = None;
    network
}

/// `--test-network`: drive the real parsers and policy with scripted output.
pub fn self_test() -> i32 {
    println!("network self-test");
    let mut checks = Checks { passed: 0, failed: 0 };

    // 1. Escaped terse output: a colon in an SSID must not shift the fields.
    {
        let fields = split_terse(r"*:Cafe\:Lumen:AA\:BB\:CC\:DD\:EE\:01:82:WPA3:44:866 Mbit/s");
        checks.check("colons in an SSID survive parsing", fields.len() == 7 && fields[1] == "Cafe:Lumen", format!("{fields:?}"));
        checks.check("the BSSID keeps its colons", fields.get(2).map(String::as_str) == Some("AA:BB:CC:DD:EE:01"), format!("{fields:?}"));
    }

    // 2. Security classification, including open networks.
    {
        checks.check("WPA3 is recognised", Security::parse("WPA3") == Security::Wpa3, "wrong");
        checks.check("WPA1 WPA2 is treated as WPA2", Security::parse("WPA1 WPA2") == Security::Wpa2, "wrong");
        checks.check("an empty security field is open", Security::parse("") == Security::Open, "not open");
        checks.check("open networks are not secure", !Security::Open.secure(), "claims secure");
        checks.check("WEP is weak but secured", Security::Wep.secure(), "claims open");
        checks.check("802.1X is enterprise", Security::parse("WPA2 802.1X") == Security::Enterprise, "wrong");
    }

    // 3. Wi-Fi list ordering and the band from the channel.
    {
        let parsed = parse_wifi_list(
            "*:Aether Studio:AA\\:BB\\:CC\\:DD\\:EE\\:01:82:WPA3:44:866 Mbit/s\n :Guest:AA\\:BB\\:CC\\:DD\\:EE\\:03:70: :11:54 Mbit/s\n",
        );
        checks.check("the active network is first", parsed.first().is_some_and(|network| network.active), "not first");
        checks.check("channel 44 is 5 GHz", parsed.first().is_some_and(|network| network.band() == "5 GHz"), "wrong band");
        checks.check("an open network parses as open", parsed.iter().any(|network| network.ssid == "Guest" && network.security == Security::Open), "wrong");
    }

    // 4. Ping parsing: loss and average, and a total loss is a failure.
    {
        let ok = parse_ping(
            "4 packets transmitted, 4 received, 0% packet loss, time 3004ms\nrtt min/avg/max/mdev = 17.1/18.4/19.7/0.8 ms\n",
            true,
        )
        .expect("parse");
        checks.check("average latency is read", ok.avg_ms.is_some_and(|ms| (ms - 18.4).abs() < 0.01), format!("{ok:?}"));
        checks.check("zero loss is a pass", ok.ok, "failed");
        let lost = parse_ping("4 packets transmitted, 0 received, 100% packet loss, time 3010ms\n", false).expect("parse");
        checks.check("100% loss is a failure", !lost.ok && lost.loss_percent == Some(100.0), format!("{lost:?}"));
    }

    // 5. Live collection through the scripted NetworkManager.
    {
        let runner = fixture_runner();
        let mut network = Network::new(runner.clone());
        settle(&mut network);
        checks.check("the link is read as connected", network.link == LinkState::Connected, format!("{:?}", network.link));
        checks.check("the SSID is read", network.ssid.as_deref() == Some("Aether Studio"), format!("{:?}", network.ssid));
        checks.check("Wi-Fi networks are listed", network.wifi.len() >= 4, network.wifi.len());
        checks.check("saved profiles include the VPNs", network.saved.iter().any(|saved| saved.name == "Travel VPN"), "missing");
        checks.check("WireGuard and OpenVPN profiles are separated", network.vpns.iter().any(|vpn| vpn.kind == VpnKind::WireGuard) && network.vpns.iter().any(|vpn| vpn.kind == VpnKind::OpenVpn), "missing kind");
        checks.check("DNS servers are read from the device", network.dns.servers == ["1.1.1.1", "1.0.0.1"], format!("{:?}", network.dns.servers));
        checks.check("the interface address is set", network.active_interface().is_some_and(|interface| interface.ipv4.starts_with("192.168.1.42")), "no address");
        checks.check("link speed is not internet speed", network.internet_speed_label() == "not measured" && network.measurement.is_none(), network.internet_speed_label());
    }

    // 6. Changing DNS asks first and runs nothing until approved.
    {
        let runner = fixture_runner();
        let mut network = Network::new(runner.clone());
        settle(&mut network);
        let before = runner.calls().len();
        network.set_dns(vec!["9.9.9.9".into()]);
        checks.check("a DNS change becomes a pending approval", network.pending.as_ref().is_some_and(|pending| matches!(pending.change, Change::Dns(_))), "no pending");
        checks.check("nothing is changed before approval", runner.calls().len() == before, "ran a command");
        network.cancel_pending();
        checks.check("a pending change can be cancelled", network.pending.is_none(), "still pending");
        network.set_proxy(ProxyMode::Auto, "http://wpad/wpad.dat".into());
        checks.check("a proxy change also asks first", network.pending.is_some(), "no pending");
    }

    // 7. A Wi-Fi password never reaches argv, logs or notices.
    {
        let runner = fixture_runner();
        let mut network = Network::new(runner.clone());
        settle(&mut network);
        network.request_wifi("Cafe:Lumen", Security::Wpa2, "correct-horse-battery".into());
        checks.check("the key is not shown in the approval text", !format!("{:?}{:?}", network.pending.as_ref().map(|pending| &pending.title), network.pending.as_ref().map(|pending| &pending.body)).contains("correct-horse"), "leaked into UI text");
        network.approve();
        settle(&mut network);
        let calls = runner.calls();
        checks.check("the key is not an argument", !calls.iter().any(|call| call.contains("correct-horse")), format!("{calls:?}"));
        checks.check("the key goes through a passwd-file", calls.iter().any(|call| call.contains("passwd-file")), format!("{calls:?}"));
        checks.check("the connection is brought up", calls.iter().any(|call| call.starts_with("nmcli device wifi connect Cafe:Lumen")), format!("{calls:?}"));
        checks.check("no command runs through a shell", !calls.iter().any(|call| call.contains("sh -c") || call.contains("bash -c")), "shell");
        checks.check("the password is not in the notice", !network.notice.clone().unwrap_or_default().contains("correct-horse"), "leaked into notice");
    }

    // 8. Offline: no NetworkManager, no invented state, no commands.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add_error("nmcli --version", 127, "nmcli: not found");
        let mut network = Network::new(runner.clone());
        settle(&mut network);
        checks.check("a missing NetworkManager is reported", network.link == LinkState::Unavailable, format!("{:?}", network.link));
        checks.check("no networks are invented", network.wifi.is_empty() && network.saved.is_empty(), "listed networks");
        checks.check("the advice says why", network.advice().1.to_lowercase().contains("networkmanager"), network.advice().1);
        checks.check("only the version probe ran", runner.calls().iter().all(|call| call.starts_with("nmcli --version")), format!("{:?}", runner.calls()));
    }

    // 9. Diagnostics classification from probes and state.
    {
        let mut network = demo_network();
        let checks_all = network.evaluate();
        checks.check("a healthy link passes", checks_all.iter().filter(|check| check.status == DiagStatus::Pass).count() >= 4, format!("{:?}", checks_all.iter().map(|check| (check.id, check.status)).collect::<Vec<_>>()));
        network.probes.internet_ping = Some(Probe { ok: false, avg_ms: None, loss_percent: Some(100.0), detail: "100% loss".into() });
        network.probes.dns_query = Some(Probe { ok: false, avg_ms: None, loss_percent: None, detail: "NXDOMAIN".into() });
        let broken = network.evaluate();
        checks.check("a failed DNS probe is a DNS failure", broken.iter().any(|check| check.id == "dns" && check.status == DiagStatus::Fail), "not failed");
        checks.check("a failed internet probe is an internet failure", broken.iter().any(|check| check.id == "internet" && check.status == DiagStatus::Fail), "not failed");
        checks.check("the summary counts failures", network.diagnostic_summary().contains("failed"), network.diagnostic_summary());
        network.link = LinkState::Disconnected;
        let offline = network.evaluate();
        checks.check("an offline link fails the link check", offline.iter().any(|check| check.id == "link" && check.status == DiagStatus::Fail), "not failed");
        checks.check("dependent tests are skipped, not guessed", offline.iter().filter(|check| check.status == DiagStatus::Skip).count() >= 4, "guessed");
    }

    // 10. Asking Aether for a change still needs approval.
    {
        let mut network = demo_network();
        network.ask = "why is my connection slow?".into();
        network.ask();
        let answer = network.answer.clone().expect("an answer");
        checks.check("a slow-connection question is answered from measurements", !answer.body.is_empty() && !answer.evidence.is_empty(), "empty");
        network.ask = "set my DNS to 8.8.8.8".into();
        network.ask();
        checks.check("an AI-requested DNS change carries an approval", network.answer.as_ref().is_some_and(|answer| answer.change.is_some()), "no approval");
        checks.check("nothing is applied by asking", network.pending.is_none(), "applied");
        network.accept_answer_change();
        checks.check("accepting the answer queues the change", network.pending.is_some(), "not queued");
    }

    // 11. A VPN is described honestly.
    {
        let mut network = demo_network();
        let vpn = network.vpns.iter().find(|vpn| vpn.name == "Work WG").cloned().unwrap();
        checks.check("a handshake is required for health", vpn.healthy(), "unhealthy");
        network.vpns[0].handshake = Some("never".into());
        checks.check("an interface without a handshake is not healthy", !network.vpns[0].healthy(), "claims healthy");
        checks.check("the VPN advice never promises anonymity", !network.advice().1.to_lowercase().contains("anonymous"), network.advice().1);
    }

    println!("\nnetwork self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}

fn settle(network: &mut Network) {
    for _ in 0..200 {
        network.poll();
        if !network.loading && !network.diagnosing {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
