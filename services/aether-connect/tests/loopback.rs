//! Two-process loopback test: a listener process on 127.0.0.1 and the CLI as
//! the second process. Covers discovery, mutual code pairing, connect,
//! capability state, send/fetch with digest verification, cancel + resume and
//! revoke. No phone or second machine is involved.

use std::fs;
use std::io::{BufRead, BufReader};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use aether_connect::discovery::{format_beacon, Advert};
use aether_connect::naming::sha256_bytes;

static COUNTER: AtomicU64 = AtomicU64::new(1);

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_aether-connect")
}

fn temp_dir(tag: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!(
        "aether-connect-loopback-{tag}-{}-{id}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn free_udp_port() -> u16 {
    let socket = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    socket.local_addr().unwrap().port()
}

struct Cleanup {
    paths: Vec<PathBuf>,
    child: Option<Child>,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        for path in &self.paths {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn run_client(home: &Path, udp_port: u16, args: &[&str]) -> std::process::Output {
    Command::new(binary())
        .args(args)
        .env("HOME", home)
        .env("AETHER_CONNECT_DISCOVERY_PORT", udp_port.to_string())
        .env("AETHER_CONNECT_DISCOVERY_MS", "120")
        .stdin(Stdio::null())
        .output()
        .expect("client command should start")
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).to_string()
}

fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn fail_detail(output: &std::process::Output) -> String {
    format!(
        "status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        stdout_of(output),
        stderr_of(output)
    )
}

fn device_dir(home: &Path) -> PathBuf {
    home.join(".config/aether/connect/devices")
}

fn received_dir(home: &Path) -> PathBuf {
    home.join(".local/share/aether/connect/received")
}

fn outbox_dir(home: &Path) -> PathBuf {
    home.join(".local/share/aether/connect/outbox")
}

fn wait_for_line(lines: &Arc<Mutex<Vec<String>>>, needle: &str, timeout: Duration) -> Option<String> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Ok(collected) = lines.lock() {
            if let Some(found) = collected.iter().find(|line| line.contains(needle)) {
                return Some(found.clone());
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}

fn sample_data(length: usize, seed: u8) -> Vec<u8> {
    (0..length)
        .map(|index| ((index as u32 * 31 + seed as u32) % 251) as u8)
        .collect()
}

#[test]
fn loopback_pair_connect_send_fetch_resume_cancel_revoke() {
    let peer_home = temp_dir("peer");
    let client_home = temp_dir("client");
    let source_home = temp_dir("source");
    let cleanup_paths = vec![peer_home.clone(), client_home.clone(), source_home.clone()];
    let udp_port = free_udp_port();

    let mut listener = Command::new(binary())
        .args([
            "listen",
            "--id",
            "peer",
            "--name",
            "Test Peer",
            "--kind",
            "laptop",
            "--os",
            "linux",
            "--port",
            "0",
            "--advertise",
            "127.0.0.1",
            "--idle-ms",
            "30000",
            "--slow-ms",
            "6",
        ])
        .env("HOME", &peer_home)
        .env("AETHER_CONNECT_DISCOVERY_PORT", udp_port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("listener should start");
    let mut reader = BufReader::new(listener.stdout.take().expect("listener stdout"));
    let mut first_line = String::new();
    reader.read_line(&mut first_line).expect("listener should print its port");
    assert!(first_line.starts_with("listening "), "unexpected first line: {first_line}");
    let port = first_line
        .split_whitespace()
        .find_map(|token| token.strip_prefix("port="))
        .and_then(|value| value.parse::<u16>().ok())
        .expect("listener line should carry port=");
    let lines = Arc::new(Mutex::new(Vec::new()));
    let collected = lines.clone();
    thread::spawn(move || {
        let mut line = String::new();
        while reader.read_line(&mut line).unwrap_or(0) > 0 {
            if let Ok(mut guard) = collected.lock() {
                guard.push(line.trim().to_string());
            }
            line.clear();
        }
    });
    let mut cleanup = Cleanup { paths: cleanup_paths, child: Some(listener) };

    // Version and discovery.
    let version = run_client(&client_home, udp_port, &["--version"]);
    assert!(version.status.success(), "{}", fail_detail(&version));
    assert!(stdout_of(&version).contains("aether-connect"));

    let devices = run_client(&client_home, udp_port, &["devices"]);
    assert!(devices.status.success(), "{}", fail_detail(&devices));
    let listing = stdout_of(&devices);
    let peer_line = listing
        .lines()
        .find(|line| line.contains("device id=peer "))
        .unwrap_or_else(|| panic!("peer was not discovered:\n{}", fail_detail(&devices)));
    assert!(peer_line.contains("name=Test%20Peer"), "{peer_line}");
    assert!(peer_line.contains("addr=127.0.0.1"), "{peer_line}");
    assert!(peer_line.contains(&format!("port={port}")), "{peer_line}");
    assert!(peer_line.contains("kind=laptop"), "{peer_line}");
    assert!(peer_line.contains("os=linux"), "{peer_line}");
    assert!(peer_line.contains("paired=0 connected=0"), "{peer_line}");
    assert!(peer_line.contains("key="), "{peer_line}");
    assert!(peer_line.contains(&format!("pk={}", peer_line.split("pk=").nth(1).unwrap().trim())), "{peer_line}");

    // Pair: the listener generates the code and shows it on its own terminal;
    // the client never receives it and must send the code the user reads there.
    let pair = run_client(&client_home, udp_port, &["pair", "--id", "peer"]);
    assert!(pair.status.success(), "{}", fail_detail(&pair));
    let pair_out = stdout_of(&pair);
    assert!(pair_out.contains("pairing=started"), "{pair_out}");
    assert!(!pair_out.contains("code="), "the code must not travel to the client: {pair_out}");
    let peer_code_line = wait_for_line(&lines, "pairing code for ", Duration::from_secs(3))
        .unwrap_or_else(|| panic!("listener did not print the pairing code: {:?}", lines.lock().unwrap()));
    let code = peer_code_line
        .rsplit_once(": ")
        .map(|(_, value)| value.trim().to_string())
        .unwrap_or_default();
    assert_eq!(code.len(), 6, "code was {code}");
    assert!(code.chars().all(|c| c.is_ascii_digit()), "code was {code}");
    let pending_file = client_home.join(".config/aether/connect/pending.json");
    assert!(pending_file.exists(), "pending pairing should be stored");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&pending_file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "pending pairing file must be mode 0600");
    }

    // A wrong code is refused and stores nothing.
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let bad_confirm = run_client(&client_home, udp_port, &["confirm", "--id", "peer", "--code", wrong]);
    assert!(!bad_confirm.status.success(), "wrong code should fail: {}", fail_detail(&bad_confirm));
    assert!(device_dir(&client_home).join("peer.json").exists() == false, "no device should be stored");
    assert!(pending_file.exists(), "pending pairing stays for another attempt");

    // The right code pairs and defaults to battery only; files need opt-in.
    let confirm = run_client(&client_home, udp_port, &["confirm", "--id", "peer", "--code", &code]);
    assert!(confirm.status.success(), "{}", fail_detail(&confirm));
    assert!(stdout_of(&confirm).contains("paired=1"));
    assert!(!pending_file.exists(), "pending code must be cleared after success");
    let device_file = device_dir(&client_home).join("peer.json");
    assert!(device_file.exists(), "paired device record should exist");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&device_file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "device record must be mode 0600");
    }
    let devices = run_client(&client_home, udp_port, &["devices"]);
    let listing = stdout_of(&devices);
    assert!(listing.contains("device id=peer ") && listing.contains("paired=1"), "{listing}");
    assert!(listing.contains("enabled=battery "), "defaults should be battery only:\n{listing}");
    assert!(!listing.contains("enabled=battery,files"), "files must not be enabled by default:\n{listing}");

    // Connect.
    let connect = run_client(&client_home, udp_port, &["connect", "--id", "peer"]);
    assert!(connect.status.success(), "{}", fail_detail(&connect));
    assert!(stdout_of(&connect).contains("connected"));
    let devices = run_client(&client_home, udp_port, &["devices"]);
    assert!(stdout_of(&devices).contains("paired=1 connected=1"), "{}", stdout_of(&devices));

    // Capability state is stored and enforced.
    let disable = run_client(&client_home, udp_port, &["capability", "--id", "peer", "--cap", "files", "--disable"]);
    assert!(disable.status.success(), "{}", fail_detail(&disable));
    let source_file = source_home.join("report.txt");
    let report = sample_data(64 * 1024, 3);
    fs::write(&source_file, &report).unwrap();
    let blocked = run_client(&client_home, udp_port, &["send", "--id", "peer", "--file", source_file.to_str().unwrap()]);
    assert!(!blocked.status.success(), "send must respect the files capability");
    let enable = run_client(&client_home, udp_port, &["capability", "--id", "peer", "--cap", "files", "--enable"]);
    assert!(enable.status.success(), "{}", fail_detail(&enable));
    // File transfer is off by default on both sides. Enable it explicitly on
    // the listening side as well, for the device it paired with.
    let peer_device_id = fs::read_dir(device_dir(&peer_home))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .find_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|value| value.to_str()) == Some("json") {
                path.file_stem().and_then(|value| value.to_str()).map(|value| value.to_string())
            } else {
                None
            }
        })
        .expect("listener should store the paired client");
    let enable_peer = Command::new(binary())
        .args(["capability", "--id", &peer_device_id, "--cap", "files", "--enable"])
        .env("HOME", &peer_home)
        .output()
        .expect("peer capability command should run");
    assert!(enable_peer.status.success(), "{}", fail_detail(&enable_peer));

    // Send a file: progress, digest verified, file intact and not executable.
    let payload = sample_data(1024 * 1024, 7);
    let send_file = source_home.join("review.bin");
    fs::write(&send_file, &payload).unwrap();
    let send = run_client(&client_home, udp_port, &["send", "--id", "peer", "--file", send_file.to_str().unwrap()]);
    assert!(send.status.success(), "{}", fail_detail(&send));
    let send_out = stdout_of(&send);
    assert!(send_out.lines().any(|line| line.starts_with("progress ")), "{send_out}");
    assert!(send_out.lines().any(|line| line == "done"), "{send_out}");
    let digest = sha256_bytes(&payload);
    assert!(send_out.contains(&format!("sha256 {digest} {digest}")), "{send_out}");
    let received = received_dir(&peer_home).join("review.bin");
    assert_eq!(fs::read(&received).unwrap(), payload);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&received).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0, "received file must not be executable");
    }

    // A paired sender must never replace an existing received file by reusing
    // its name; the old contents stay intact and the attempt fails visibly.
    let collision_dir = source_home.join("collision");
    fs::create_dir_all(&collision_dir).unwrap();
    let collision_file = collision_dir.join("review.bin");
    fs::write(&collision_file, b"replacement attempt").unwrap();
    let collision = run_client(
        &client_home,
        udp_port,
        &["send", "--id", "peer", "--file", collision_file.to_str().unwrap()],
    );
    assert!(!collision.status.success(), "same-name send must be refused: {}", stdout_of(&collision));
    assert!(stdout_of(&collision).contains("error destination already exists"));
    assert_eq!(fs::read(&received).unwrap(), payload, "existing download must remain unchanged");

    // Cancel a slow transfer, keep the partial file, then resume to verified.
    let big = sample_data(2 * 1024 * 1024, 11);
    let big_file = source_home.join("cancel.bin");
    fs::write(&big_file, &big).unwrap();
    let mut child = Command::new(binary())
        .args(["send", "--id", "peer", "--file", big_file.to_str().unwrap()])
        .env("HOME", &client_home)
        .env("AETHER_CONNECT_DISCOVERY_PORT", udp_port.to_string())
        .env("AETHER_CONNECT_DISCOVERY_MS", "120")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut child_out = BufReader::new(child.stdout.take().unwrap());
    let mut saw_progress = false;
    let mut line = String::new();
    while child_out.read_line(&mut line).unwrap_or(0) > 0 {
        if line.starts_with("progress ") {
            saw_progress = true;
            break;
        }
        line.clear();
    }
    assert!(saw_progress, "the slow transfer should report progress before cancel");
    let part = received_dir(&peer_home).join("cancel.bin.part");
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_secs(2) {
        if fs::metadata(&part).map(|meta| meta.len() > 0).unwrap_or(false) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    let _ = child.wait();
    thread::sleep(Duration::from_millis(150));
    let partial_len = fs::metadata(&part).unwrap().len();
    assert!(partial_len > 0, "partial file should be kept after cancel");
    assert!(partial_len < big.len() as u64, "transfer should have stopped early");
    assert!(!received_dir(&peer_home).join("cancel.bin").exists());
    let resume = run_client(&client_home, udp_port, &["send", "--id", "peer", "--file", big_file.to_str().unwrap(), "--resume"]);
    assert!(resume.status.success(), "{}", fail_detail(&resume));
    let resume_out = stdout_of(&resume);
    let first_progress = resume_out
        .lines()
        .find_map(|line| line.strip_prefix("progress "))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    assert!(first_progress >= partial_len, "resume should start at or after the partial size ({first_progress} vs {partial_len})");
    assert!(resume_out.lines().any(|line| line == "done"), "{resume_out}");
    assert_eq!(fs::read(received_dir(&peer_home).join("cancel.bin")).unwrap(), big);
    assert!(!part.exists(), "part file should be renamed after verification");

    // Fetch: the peer serves from its outbox. Traversal names are rejected.
    fs::create_dir_all(outbox_dir(&peer_home)).unwrap();
    let shared = sample_data(512 * 1024, 19);
    fs::write(outbox_dir(&peer_home).join("shared.bin"), &shared).unwrap();
    let traversal = run_client(&client_home, udp_port, &["fetch", "--id", "peer", "--name", "../secret"]);
    assert!(!traversal.status.success(), "path traversal must be rejected");
    assert!(stdout_of(&traversal).contains("error"), "{}", fail_detail(&traversal));
    let missing = run_client(&client_home, udp_port, &["fetch", "--id", "peer", "--name", "missing.bin"]);
    assert!(!missing.status.success(), "a missing file must fail");
    let fetch = run_client(&client_home, udp_port, &["fetch", "--id", "peer", "--name", "shared.bin"]);
    assert!(fetch.status.success(), "{}", fail_detail(&fetch));
    let fetch_out = stdout_of(&fetch);
    let shared_digest = sha256_bytes(&shared);
    assert!(fetch_out.contains(&format!("sha256 {shared_digest} {shared_digest}")), "{fetch_out}");
    assert!(fetch_out.lines().any(|line| line == "done"), "{fetch_out}");
    let fetched_shared = received_dir(&client_home).join("shared.bin");
    assert_eq!(fs::read(&fetched_shared).unwrap(), shared);

    // Fetching a filename that already exists locally must not replace it.
    let fetch_collision = run_client(&client_home, udp_port, &["fetch", "--id", "peer", "--name", "shared.bin"]);
    assert!(!fetch_collision.status.success(), "same-name fetch must be refused: {}", stdout_of(&fetch_collision));
    assert!(stdout_of(&fetch_collision).contains("error destination already exists"));
    assert_eq!(fs::read(&fetched_shared).unwrap(), shared, "existing local file must remain unchanged");

    // Cancel and resume a fetch as well.
    let fetch_data = sample_data(1024 * 1024, 23);
    fs::write(outbox_dir(&peer_home).join("bigfetch.bin"), &fetch_data).unwrap();
    let mut child = Command::new(binary())
        .args(["fetch", "--id", "peer", "--name", "bigfetch.bin"])
        .env("HOME", &client_home)
        .env("AETHER_CONNECT_DISCOVERY_PORT", udp_port.to_string())
        .env("AETHER_CONNECT_DISCOVERY_MS", "120")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut child_out = BufReader::new(child.stdout.take().unwrap());
    let mut saw_progress = false;
    let mut line = String::new();
    while child_out.read_line(&mut line).unwrap_or(0) > 0 {
        if line.starts_with("progress ") {
            saw_progress = true;
            break;
        }
        line.clear();
    }
    assert!(saw_progress, "the slow fetch should report progress before cancel");
    let fetch_part = received_dir(&client_home).join("bigfetch.bin.part");
    let wait_start = Instant::now();
    while wait_start.elapsed() < Duration::from_secs(2) {
        if fs::metadata(&fetch_part).map(|meta| meta.len() > 0).unwrap_or(false) {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    let _ = child.wait();
    thread::sleep(Duration::from_millis(150));
    let fetch_partial = fs::metadata(&fetch_part).unwrap().len();
    assert!(fetch_partial > 0 && fetch_partial < fetch_data.len() as u64);
    let fetch_resume = run_client(&client_home, udp_port, &["fetch", "--id", "peer", "--name", "bigfetch.bin", "--resume"]);
    assert!(fetch_resume.status.success(), "{}", fail_detail(&fetch_resume));
    assert!(stdout_of(&fetch_resume).lines().any(|line| line == "done"));
    assert_eq!(fs::read(received_dir(&client_home).join("bigfetch.bin")).unwrap(), fetch_data);

    // Revoke removes the key and capabilities on both sides.
    let revoke = run_client(&client_home, udp_port, &["revoke", "--id", "peer"]);
    assert!(revoke.status.success(), "{}", fail_detail(&revoke));
    assert!(stdout_of(&revoke).contains("revoked"));
    assert!(!device_file.exists(), "revoke must delete the stored device key");
    let devices = run_client(&client_home, udp_port, &["devices"]);
    assert!(stdout_of(&devices).contains("paired=0"), "revoked device should no longer be paired:\n{}", stdout_of(&devices));
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        let remaining = fs::read_dir(device_dir(&peer_home)).map(|entries| entries.count()).unwrap_or(0);
        if remaining == 0 {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let remaining = fs::read_dir(device_dir(&peer_home)).map(|entries| entries.count()).unwrap_or(0);
    assert_eq!(remaining, 0, "the peer should remove the revoked device too");
    let after_revoke = run_client(&client_home, udp_port, &["send", "--id", "peer", "--file", source_file.to_str().unwrap()]);
    assert!(!after_revoke.status.success(), "a revoked device cannot be used to send");
    let connect_after = run_client(&client_home, udp_port, &["connect", "--id", "peer"]);
    assert!(!connect_after.status.success(), "a revoked device cannot connect");

    if let Some(mut child) = cleanup.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[test]
fn devices_rejects_a_public_address_beacon() {
    let home = temp_dir("public");
    let cleanup = Cleanup { paths: vec![home.clone()], child: None };
    let udp_port = free_udp_port();
    let responder = UdpSocket::bind(("127.0.0.1", udp_port)).unwrap();
    responder.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
    let advert = Advert {
        id: "outside".into(),
        name: "Outside".into(),
        kind: "phone".into(),
        os: "android".into(),
        addr: "8.8.8.8".into(),
        port: 41338,
        public_key: "ab".repeat(32),
        fingerprint: "AA:BB".into(),
        transports: vec!["wifi".into()],
        battery: None,
        quality: 0,
    };
    let beacon = format_beacon(&advert);
    let thread = thread::spawn(move || {
        let mut buffer = [0u8; 1024];
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            match responder.recv_from(&mut buffer) {
                Ok((_length, source)) => {
                    let _ = responder.send_to(beacon.as_bytes(), source);
                }
                Err(_) => {}
            }
        }
    });
    let output = run_client(&home, udp_port, &["devices"]);
    let stdout = stdout_of(&output);
    let stderr = stderr_of(&output);
    assert!(output.status.success(), "{}", fail_detail(&output));
    assert!(!stdout.contains("device "), "an off-link beacon must not be listed:\n{stdout}");
    assert!(stderr.contains("off-link"), "the rejection should be reported on stderr:\n{stderr}");
    let _ = thread.join();
    drop(cleanup);
}
