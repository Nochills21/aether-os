//! Scripted Aether Connect backend and the `--test-connect` harness.
//!
//! Nothing here runs in a normal session. `demo_connect` fills the window for
//! captures, and `--test-connect` drives the real engine against a scripted
//! service so pairing, transfers, cancellation, resume and revocation can be
//! tested on any host without a network or another device.

use super::*;
use std::sync::Mutex;

#[derive(Clone)]
struct Reply {
    command: String,
    code: i32,
    stdout: String,
    delay_ms: u64,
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
        self.add_stream(command, code, stdout, 0);
    }

    pub fn add_stream(&self, command: &str, code: i32, stdout: &str, delay_ms: u64) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: stdout.to_string(),
            delay_ms,
        });
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    pub fn ran(&self, needle: &str) -> bool {
        self.calls().iter().any(|call| call.contains(needle))
    }

    fn reply(&self, command: &str) -> Option<Reply> {
        self.replies
            .lock()
            .unwrap()
            .iter()
            .find(|reply| {
                if reply.command == command {
                    return true;
                }
                match reply.command.split_once('*') {
                    Some((prefix, suffix)) => command.starts_with(prefix) && command.ends_with(suffix),
                    None => false,
                }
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
                stderr: if reply.code == 0 { String::new() } else { format!("scripted failure: {command}") },
            }),
            None => Ok(RunOutput {
                code: 127,
                stdout: String::new(),
                stderr: format!("no scripted reply for {command}"),
            }),
        }
    }

    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let command = key(program, args);
        self.calls.lock().unwrap().push(command.clone());
        let Some(reply) = self.reply(&command) else {
            return Err(format!("no scripted stream for {command}"));
        };
        let slow = command.contains("long.bin") || command.contains("slow.bin");
        for line in reply.stdout.lines() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(130);
            }
            if reply.delay_ms > 0 || slow {
                std::thread::sleep(Duration::from_millis(reply.delay_ms));
            }
            on_line(line);
        }
        Ok(reply.code)
    }
}

fn pump_until(connect: &mut Connect, cond: impl Fn(&Connect) -> bool, millis: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        connect.poll();
        if cond(connect) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    cond(connect)
}

fn settle(connect: &mut Connect) {
    pump_until(connect, |c| c.loaded, 2_000);
    pump_until(connect, |c| !c.loading && !c.job_running(), 2_000);
}

fn wait_idle(connect: &mut Connect) {
    pump_until(connect, |c| !c.job_running() && !c.transfers.iter().any(|t| t.state == TransferState::Queued), 3_000);
}

struct Checker {
    passed: usize,
    failed: usize,
}

impl Checker {
    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        if ok {
            self.passed += 1;
            println!("PASS  connect :: {name}");
        } else {
            self.failed += 1;
            println!("FAIL  connect :: {name} ({})", detail.into());
        }
    }
}

const DEVICES: &str = "device id=phone name=Pixel%208 kind=phone os=android addr=192.168.1.23 quality=86 trans=wifi,bt key=AA:11:22 paired=1 connected=1 battery=64 caps=clipboard,notifications,battery,files,links,media,controls,messages enabled=clipboard,notifications,battery,files,links\n\
device id=studio name=Studio kind=laptop os=linux addr=10.0.0.8 quality=92 trans=lan,wifi key=BB:22:33 paired=1 connected=1 battery=88 caps=clipboard,notifications,battery,files,links,media,controls,messages enabled=battery,files\n\
device id=ipad name=iPad%20Air kind=tablet os=ios addr=fe80::20c quality=64 trans=wifi key=CC:33:44 paired=1 connected=0 battery=51 caps=clipboard,notifications,battery,files,links,media,controls,messages enabled=files,battery,clipboard\n\
device id=tab name=Kitchen%20tablet kind=tablet os=android addr=192.168.1.44 quality=41 trans=wifi key=DD:44:55 paired=0 caps=battery,files,links enabled=\n\
device id=evil name=Outside kind=phone os=android addr=8.8.8.8 quality=99 trans=wifi key=EE:99 paired=0\n";

const OUTBOX: &str = "review.pdf\nfamily-photo.jpg\ntrip-notes.txt\n";

fn service_runner() -> Arc<ScriptRunner> {
    let runner = Arc::new(ScriptRunner::new());
    runner.add("aether-connect --version", 0, "aether-connect 1.0\n");
    runner.add("aether-connect devices", 0, DEVICES);
    runner.add("ls -1 *", 0, OUTBOX);
    runner.add("aether-connect pair --id tab", 0, "pairing=started\n");
    runner.add("aether-connect pair --id phone", 0, "pairing=started\n");
    runner.add("aether-connect pair --id ipad", 0, "code=550011\n");
    runner.add("aether-connect pair --id tab2", 0, "code=303030\n");
    runner.add("aether-connect confirm --id tab --code 000000", 1, "error the device did not accept the pairing code\n");
    runner.add("aether-connect confirm --id tab --code 482913", 0, "paired=1\n");
    runner.add("aether-connect confirm --id tab2 --code 303030", 0, "paired=1\n");
    runner.add("aether-connect confirm --id phone --code 771204", 0, "paired=1\n");
    runner.add("aether-connect revoke --id tab", 0, "revoked\n");
    runner.add("aether-connect revoke --id phone", 0, "revoked\n");
    runner.add("aether-connect connect --id studio", 0, "connected\n");
    runner.add("aether-connect disconnect --id phone", 0, "disconnected\n");
    runner.add("aether-connect capability *", 0, "ok\n");
    runner.add(
        "aether-connect send --id phone --file *review.pdf",
        0,
        "progress 1048576 2097152\nprogress 2097152 2097152\nsha256 9f2c 9f2c\ndone\n",
    );
    runner.add_stream(
        "aether-connect send --id phone --file *family-photo.jpg",
        0,
        "progress 65536 4194304\nprogress 1048576 4194304\nprogress 4194304 4194304\nsha256 11aa 11aa\ndone\n",
        60,
    );
    runner.add(
        "aether-connect send --id phone --file *trip-notes.txt",
        0,
        "progress 400 400\nsha256 77bb 77bb\ndone\n",
    );
    runner.add(
        "aether-connect send --id phone --file *no-digest.txt",
        0,
        "progress 100 100\ndone\n",
    );
    runner.add(
        "aether-connect send --id phone --file *broken.pdf",
        0,
        "progress 100 100\nsha256 aaaa bbbb\ndone\n",
    );
    runner.add(
        "aether-connect send --id phone --file *vault-seed.key",
        0,
        "progress 64 64\nsha256 cccc cccc\ndone\n",
    );
    runner.add(
        "aether-connect send --id phone --file *lost.doc --resume",
        0,
        "progress 300 300\nsha256 dddd dddd\ndone\n",
    );
    runner.add(
        "aether-connect send --id phone --file *lost.doc",
        1,
        "progress 300 600\nerror connection lost\n",
    );
    runner.add_stream(
        "aether-connect send --id phone --file *long.bin",
        0,
        "progress 1024 10485760\nprogress 2048 10485760\nprogress 3072 10485760\nprogress 4096 10485760\nprogress 8192 10485760\n",
        150,
    );
    runner.add(
        "aether-connect send --id phone --file *slow.bin --resume",
        0,
        "progress 4096 1048576
progress 1048576 1048576
sha256 eeee eeee
done
",
    );
    runner.add_stream(
        "aether-connect send --id phone --file *slow.bin",
        0,
        "progress 1024 1048576\nprogress 2048 1048576\nprogress 3072 1048576\nprogress 4096 1048576\nprogress 8192 1048576\n",
        150,
    );
    runner
}

fn bind_runner(connect: &mut Connect, runner: Arc<ScriptRunner>) {
    connect.rx = None;
    connect.runner = runner;
}

pub fn self_test() -> i32 {
    let mut checks = Checker { passed: 0, failed: 0 };

    // 1. No service: nothing is invented.
    {
        let runner = Arc::new(ScriptRunner::new());
        let mut bare = Connect::new(runner.clone());
        settle(&mut bare);
        checks.check("empty host completes a scan", bare.loaded, "no scan");
        checks.check("no devices are invented", bare.devices.is_empty(), format!("{}", bare.devices.len()));
        checks.check("the service is reported missing", !bare.service, "service");
        checks.check("the missing service is explained", bare.hints.iter().any(|hint| hint.id == "no-service"), "no hint");
        checks.check("pairing is refused", !bare.begin_pair("phone"), "paired");
        checks.check(
            "the refusal names the service",
            bare.notice.as_deref().is_some_and(|notice| notice.contains("not installed")),
            format!("{:?}", bare.notice),
        );
        checks.check("sending is refused", !bare.send("phone", &["/tmp/review.pdf".into()], true), "sent");
        checks.check("revoking requires confirmation", !bare.revoke("phone", false), "revoked");
    }

    // 2. Discovery, identity, capabilities and the local-link guard.
    {
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        checks.check("the service is detected", connect.service, "missing");
        checks.check("four on-link devices are listed", connect.devices.len() == 4, format!("{}", connect.devices.len()));
        checks.check("an off-link device is dropped", connect.rejections == 1, format!("{}", connect.rejections));
        checks.check(
            "the dropped device is explained",
            connect.hints.iter().any(|hint| hint.id == "off-link"),
            "no hint",
        );
        let phone = connect.device("phone").unwrap();
        checks.check("identity is read", phone.name == "Pixel 8", phone.name.clone());
        checks.check("kind is read", phone.kind == DeviceKind::Phone, phone.kind.label());
        checks.check("the system is read", phone.os == Os::Android, phone.os.label());
        checks.check("connection state is read", phone.is_connected(), phone.state.label());
        checks.check("quality is read", phone.quality == 86, format!("{}", phone.quality));
        checks.check("quality is labelled", phone.quality_label() == "Excellent", phone.quality_label());
        checks.check("transports are read", phone.transport_labels() == "Wi-Fi · Bluetooth", phone.transport_labels());
        checks.check("the key fingerprint is shown", phone.fingerprint == "AA:11:22", phone.fingerprint.clone());
        checks.check("battery is read", phone.battery == Some(64), format!("{:?}", phone.battery));
        checks.check("capabilities are read", phone.caps.len() == 8, format!("{}", phone.caps.len()));
        checks.check("files are enabled on the phone", phone.cap_enabled(Capability::Files), "off");
        checks.check("media controls are off on the phone", !phone.cap_enabled(Capability::MediaControls), "on");
        checks.check("the iOS device is recognised", connect.device("ipad").is_some_and(|device| device.os == Os::Ios), "missing");
        let ipad = connect.device("ipad").unwrap();
        checks.check("iOS clipboard is marked restricted", ipad.cap(Capability::Clipboard).is_some_and(|cap| !cap.available), "available");
        checks.check(
            "the iOS restriction is explained",
            ipad.cap(Capability::Clipboard).is_some_and(|cap| cap.note.contains("iOS")),
            "no note",
        );
        checks.check("iOS files stay available", ipad.cap_enabled(Capability::Files), "off");
        checks.check("the iOS limit is called out", connect.hints.iter().any(|hint| hint.id == "ios"), "no hint");
        checks.check(
            "an unpaired device is called out",
            connect.hints.iter().any(|hint| hint.id == "unpaired"),
            "no hint",
        );
        checks.check("outbox files are listed", connect.outbox.len() == 3, format!("{}", connect.outbox.len()));
        checks.check("paired count", connect.paired() == 3, format!("{}", connect.paired()));
        checks.check("connected count", connect.connected() == 2, format!("{}", connect.connected()));
        let refreshes = connect.refreshes;
        connect.tick();
        checks.check("scanning is throttled", connect.refreshes == refreshes, format!("{}", connect.refreshes));

        // A second scan does not undo a capability the person chose.
        connect.set_capability("phone", Capability::Links, false);
        connect.refresh();
        pump_until(&mut connect, |c| !c.loading, 2_000);
        checks.check(
            "a local capability choice survives a rescan",
            connect.device("phone").is_some_and(|device| !device.cap_enabled(Capability::Links)),
            "reverted",
        );
    }

    // 3. Pairing, mutual authentication and revocation.
    {
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        checks.check("pairing starts", connect.begin_pair("tab"), "refused");
        checks.check("pairing waits for the code shown on the other device", connect.pairing.as_ref().is_some_and(|pairing| pairing.code.is_empty()), format!("{:?}", connect.pairing));
        checks.check(
            "the code is explained",
            connect.notice.as_deref().is_some_and(|notice| notice.contains("shown on")),
            format!("{:?}", connect.notice),
        );
        checks.check("a wrong code is refused", !connect.confirm_pair("000000", true), "paired");
        checks.check("the attempt is counted", connect.pairing.as_ref().is_some_and(|pairing| pairing.attempts == 1), "not counted");
        checks.check("consent is required", !connect.confirm_pair("482913", false), "paired");
        checks.check("the right code pairs", connect.confirm_pair("482913", true), "refused");
        checks.check("the command ran", runner.ran("aether-connect confirm --id tab --code 482913"), "missing");
        checks.check(
            "the device is paired",
            connect.device("tab").is_some_and(|device| device.state == LinkState::Paired),
            "not paired",
        );
        checks.check(
            "pairing starts with only safe capabilities",
            connect.device("tab").is_some_and(|device| device.cap_enabled(Capability::Battery) && !device.cap_enabled(Capability::Files) && !device.cap_enabled(Capability::Messages)),
            "unsafe defaults",
        );
        checks.check("pairing is recorded", connect.events.iter().any(|event| event.action == "paired" && event.ok), "no event");
        checks.check("no pairing is left in progress", connect.pairing.is_none(), "still pairing");
        checks.check("revoking needs confirmation", !connect.revoke("tab", false), "revoked");
        checks.check("revoking works once confirmed", connect.revoke("tab", true), "refused");
        checks.check("the revoke command ran", runner.ran("aether-connect revoke --id tab"), "missing");
        checks.check(
            "a revoked device keeps no capability",
            connect.device("tab").is_some_and(|device| device.enabled_caps() == 0),
            "caps remain",
        );
        checks.check(
            "a revoked device is offline",
            connect.device("tab").is_some_and(|device| device.state == LinkState::Unreachable),
            "still online",
        );
    }

    // 4. Connecting and independent capabilities.
    {
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        checks.check("connecting works for a paired device", connect.connect_device("studio"), "refused");
        checks.check("the connect command ran", runner.ran("aether-connect connect --id studio"), "missing");
        checks.check(
            "an unpaired device cannot connect",
            !connect.connect_device("tab"),
            "connected",
        );
        checks.check("file transfer can be switched off", connect.set_capability("phone", Capability::Files, false), "refused");
        checks.check(
            "the off switch ran",
            runner.ran("aether-connect capability --id phone --cap files --disable"),
            "missing",
        );
        checks.check(
            "the other device is unaffected",
            connect.device("studio").is_some_and(|device| device.cap_enabled(Capability::Files)),
            "changed",
        );
        checks.check(
            "sending respects the off switch",
            !connect.send("phone", &["/outbox/review.pdf".into()], true),
            "sent",
        );
        checks.check("file transfer can be switched back on", connect.set_capability("phone", Capability::Files, true), "refused");
        checks.check(
            "iOS restrictions are enforced",
            !connect.set_capability("ipad", Capability::Clipboard, true),
            "enabled",
        );
        checks.check(
            "the iOS refusal explains itself",
            connect.notice.as_deref().is_some_and(|notice| notice.contains("iOS")),
            format!("{:?}", connect.notice),
        );
        checks.check(
            "a disabled capability cannot be enabled by a stale command",
            !connect.set_capability("tab", Capability::Files, true),
            "enabled on an unpaired device",
        );
    }

    // 5. Transfers: progress, integrity, cancellation, pause, resume.
    {
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        checks.check(
            "sending to an unconnected device is refused",
            !connect.send("ipad", &["/outbox/review.pdf".into()], true),
            "sent",
        );
        checks.check(
            "a normal send is accepted",
            connect.send("phone", &["/outbox/review.pdf".into()], true),
            "refused",
        );
        wait_idle(&mut connect);
        checks.check("the send command ran", runner.ran("aether-connect send --id phone --file"), "missing");
        let transfer = connect.transfers.first().cloned().unwrap();
        checks.check("the transfer completes", transfer.state == TransferState::Done, format!("{:?}", transfer.state));
        checks.check("progress is read", transfer.bytes == 2097152, format!("{}", transfer.bytes));
        checks.check("the digest matches", transfer.integrity == Integrity::Verified, format!("{:?}", transfer.integrity));
        checks.check("one file is verified", connect.verified() == 1, format!("{}", connect.verified()));
        checks.check(
            "the transfer is recorded",
            connect.events.iter().any(|event| event.action == "transfer" && event.ok),
            "no event",
        );

        // A transfer without a digest is complete but not verified.
        connect.send("phone", &["/outbox/no-digest.txt".into()], true);
        wait_idle(&mut connect);
        let pending = connect.transfers.last().cloned().unwrap();
        checks.check("a missing digest is not called verified", pending.integrity == Integrity::Pending, format!("{:?}", pending.integrity));
        checks.check("a missing digest is explained", pending.note.contains("not verified"), pending.note.clone());
        checks.check(
            "the completion is honest",
            connect.take_completion().is_some_and(|(_, ok, _)| !ok),
            "claimed success",
        );

        // A digest mismatch fails the file.
        connect.send("phone", &["/outbox/broken.pdf".into()], true);
        wait_idle(&mut connect);
        let broken = connect.transfers.last().cloned().unwrap();
        checks.check("a digest mismatch is detected", broken.integrity == Integrity::Failed, format!("{:?}", broken.integrity));
        checks.check("a mismatch fails the transfer", matches!(broken.state, TransferState::Failed(_)), format!("{:?}", broken.state));
        checks.check(
            "the mismatch is called out",
            connect.hints.iter().any(|hint| hint.id == "integrity"),
            "no hint",
        );

        // Sensitive files need an explicit confirmation.
        checks.check(
            "a key file needs confirmation",
            !connect.send("phone", &["/outbox/vault-seed.key".into()], false),
            "sent",
        );
        checks.check(
            "the sensitive refusal explains itself",
            connect.notice.as_deref().is_some_and(|notice| notice.contains("key")),
            format!("{:?}", connect.notice),
        );
        checks.check(
            "a confirmed key file is sent",
            connect.send("phone", &["/outbox/vault-seed.key".into()], true),
            "refused",
        );
        wait_idle(&mut connect);

        // Cancel a slow stream.
        connect.send("phone", &["/outbox/long.bin".into()], true);
        pump_until(&mut connect, |c| c.job_running(), 1_000);
        let long_id = connect.transfers.last().map(|transfer| transfer.id).unwrap();
        connect.cancel_transfer(long_id);
        wait_idle(&mut connect);
        let cancelled = connect.transfers.iter().find(|transfer| transfer.id == long_id).cloned().unwrap();
        checks.check("a running transfer can be cancelled", cancelled.state == TransferState::Cancelled, format!("{:?}", cancelled.state));
        checks.check("a cancelled file is not verified", cancelled.integrity != Integrity::Verified, format!("{:?}", cancelled.integrity));

        // Pause and resume a slow stream.
        connect.send("phone", &["/outbox/slow.bin".into()], true);
        pump_until(&mut connect, |c| c.job_running(), 1_000);
        let slow_id = connect.transfers.last().map(|transfer| transfer.id).unwrap();
        pump_until(&mut connect, |c| c.transfers.iter().any(|transfer| transfer.id == slow_id && transfer.bytes > 0), 1_000);
        connect.pause_transfer(slow_id);
        wait_idle(&mut connect);
        let paused = connect.transfers.iter().find(|transfer| transfer.id == slow_id).cloned().unwrap();
        checks.check("a running transfer can be paused", paused.state == TransferState::Paused, format!("{:?}", paused.state));
        checks.check("a paused transfer can resume", connect.resume_transfer(slow_id), "refused");
        wait_idle(&mut connect);
        let resumed = connect.transfers.iter().find(|transfer| transfer.id == slow_id).cloned().unwrap();
        checks.check("the resume is counted", resumed.resumed == 1, format!("{}", resumed.resumed));
        checks.check(
            "the resumed command is used",
            runner.ran("--resume"),
            "missing",
        );

        // A dropped transfer resumes from the last byte.
        connect.send("phone", &["/outbox/lost.doc".into()], true);
        wait_idle(&mut connect);
        let lost = connect.transfers.last().cloned().unwrap();
        checks.check("a broken stream fails", matches!(lost.state, TransferState::Failed(_)), format!("{:?}", lost.state));
        checks.check("a failed transfer keeps its progress", lost.bytes == 300, format!("{}", lost.bytes));
        checks.check("a failed transfer can resume", lost.resumable(), "not resumable");
        connect.resume_transfer(lost.id);
        wait_idle(&mut connect);
        let recovered = connect.transfers.iter().find(|transfer| transfer.id == lost.id).cloned().unwrap();
        checks.check("the resumed transfer completes", recovered.state == TransferState::Done, format!("{:?}", recovered.state));
        checks.check("the resumed transfer is verified", recovered.integrity == Integrity::Verified, format!("{:?}", recovered.integrity));

        // Queueing several files.
        let before = connect.transfers.len();
        let batch = vec!["/outbox/review.pdf".into(), "/outbox/trip-notes.txt".into()];
        connect.send("phone", &batch, true);
        checks.check("multiple files are accepted", connect.transfers.len() == before + 2, format!("{}", connect.transfers.len() - before));
        checks.check(
            "the second file waits its turn",
            connect.transfers.iter().skip(before).any(|transfer| transfer.state == TransferState::Queued)
                || connect.transfers.iter().skip(before + 1).any(|transfer| transfer.state == TransferState::Queued),
            "no queue",
        );
        wait_idle(&mut connect);
        checks.check(
            "the queue drains",
            connect.transfers.iter().skip(before).all(|transfer| transfer.state == TransferState::Done),
            "stuck",
        );
        checks.check("every verified file is counted", connect.verified() >= 5, format!("{}", connect.verified()));
    }

    // 6. QR pairing and the local-link rule.
    {
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        let good = "aether://pair?id=tab2&name=New%20tablet&addr=192.168.1.60&key=FF:12";
        checks.check("QR pairing needs consent", !connect.pair_from_qr(good, false), "paired");
        checks.check("QR pairing starts with consent", connect.pair_from_qr(good, true), "refused");
        checks.check(
            "the QR device is added",
            connect.device("tab2").is_some_and(|device| device.name == "New tablet"),
            "missing",
        );
        checks.check("the QR device gets a pairing code", connect.pairing.is_some(), "no code");
        let bad = "aether://pair?id=outside&name=Outside&addr=203.0.113.9&key=00";
        checks.check("a public QR address is refused", !connect.pair_from_qr(bad, true), "paired");
        checks.check(
            "the refusal explains the network",
            connect.notice.as_deref().is_some_and(|notice| notice.contains("local network")),
            format!("{:?}", connect.notice),
        );
        checks.check("a malformed code is refused", !connect.pair_from_qr("hello", true), "paired");
        checks.check("local addresses are accepted", is_on_link("192.168.0.5") && is_on_link("10.1.2.3") && is_on_link("fe80::1") && is_on_link("studio.local"), "rejected");
        checks.check("public addresses are rejected", !is_on_link("8.8.8.8") && !is_on_link("203.0.113.9"), "accepted");
    }

    // 7. Aether AI plans.
    {
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        checks.check("an empty request is refused", !connect.plan_for(""), "planned");
        checks.check("a request finds the phone", connect.plan_for("send the review to my phone"), "no plan");
        let plan = connect.plan.clone().unwrap();
        checks.check("the device is located", plan.device_id == "phone", plan.device_id.clone());
        checks.check("the file is located", plan.files.iter().any(|file| file.contains("review.pdf")), format!("{:?}", plan.files));
        checks.check("the plan is not sensitive", !plan.sensitive, "sensitive");
        checks.check("the plan needs approval", !connect.execute_plan(false), "ran");
        checks.check("nothing was sent before approval", connect.transfers.is_empty(), format!("{}", connect.transfers.len()));
        checks.check("the plan runs once approved", connect.execute_plan(true), "refused");
        wait_idle(&mut connect);
        checks.check("the planned file was sent", connect.transfers.iter().any(|transfer| transfer.name == "review.pdf"), "missing");
        checks.check("the plan is cleared", connect.plan.is_none(), "still planned");
        checks.check("an unknown device is refused", !connect.plan_for("send this to my fridge"), "planned");
        checks.check(
            "unknown devices are explained",
            connect.notice.as_deref().is_some_and(|notice| notice.contains("No paired device")),
            format!("{:?}", connect.notice),
        );
    }

    // 8. Credential filtering and wording.
    {
        checks.check("a private key is recognised", contains_credential("-----BEGIN PRIVATE KEY-----\nMIIB"), "missed");
        checks.check("a password is recognised", contains_credential("password=hunter2"), "missed");
        checks.check("a bearer token is recognised", contains_credential("Authorization: Bearer abc"), "missed");
        checks.check("a cookie is recognised", contains_credential("Cookie: session=abc"), "missed");
        checks.check("ordinary text passes", !contains_credential("see you at six"), "blocked");
        checks.check("a key file is sensitive", sensitive_path("/home/me/.ssh/id_rsa"), "missed");
        checks.check("a wallet is sensitive", sensitive_path("/home/me/wallet.dat"), "missed");
        checks.check("a photo is not sensitive", !sensitive_path("/home/me/family-photo.jpg"), "flagged");
        checks.check("a .env file is sensitive", sensitive_path("/home/me/project/.env"), "missed");
        checks.check(
            "no capability is a credential channel",
            !Capability::ALL.iter().any(|capability| capability.label().to_lowercase().contains("password")),
            "credential capability",
        );
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        let words = connect
            .hints
            .iter()
            .map(|hint| format!("{} {}", hint.title, hint.body))
            .collect::<Vec<_>>()
            .join(" ");
        checks.check("no device is called trusted without pairing", !words.to_lowercase().contains("trusted automatically"), "wording");
    }

    // 9. Nothing runs destructively.
    {
        let runner = service_runner();
        let mut connect = Connect::new(runner.clone());
        settle(&mut connect);
        connect.begin_pair("tab");
        connect.confirm_pair("482913", true);
        connect.send("phone", &["/outbox/review.pdf".into()], true);
        wait_idle(&mut connect);
        let calls = runner.calls();
        checks.check(
            "no command runs through a shell",
            !calls.iter().any(|call| call.contains("sh -c") || call.contains("bash -c")),
            "shell",
        );
        checks.check(
            "only the connect service is spoken to",
            calls.iter().all(|call| call.starts_with("aether-connect") || call.starts_with("ls ")),
            format!("{:?}", calls),
        );
        checks.check(
            "received files are never executed",
            !calls.iter().any(|call| call.contains("chmod +x") || call.contains("sh /")),
            "executed",
        );
    }

    println!("\nconnect self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}

fn caps(enabled: &[Capability], os: Os) -> Vec<Cap> {
    Capability::ALL
        .iter()
        .map(|capability| Cap {
            capability: *capability,
            enabled: !os.restricted(*capability) && enabled.contains(capability),
            available: !os.restricted(*capability),
            note: if os.restricted(*capability) { os.restriction_note(*capability).to_string() } else { String::new() },
        })
        .collect()
}

/// Capture data: a phone, a laptop, an iPad with its platform limits, and one
/// unpaired tablet, with transfers in flight. No process starts.
pub fn demo_connect() -> Connect {
    use Capability::*;
    let runner: Arc<dyn Runner> = Arc::new(ScriptRunner::new());
    let mut connect = Connect::new(runner);
    bind_runner(&mut connect, Arc::new(ScriptRunner::new()));
    connect.rx = None;
    connect.loading = false;
    connect.loaded = true;
    connect.service = true;
    connect.devices = vec![
        Device {
            id: "phone".into(),
            name: "Pixel 8".into(),
            kind: DeviceKind::Phone,
            os: Os::Android,
            address: "192.168.1.23".into(),
            fingerprint: "AA:11:22".into(),
            quality: 86,
            transports: vec![Transport::Wifi, Transport::Bluetooth],
            state: LinkState::Connected,
            caps: caps(&[Clipboard, Notifications, Battery, Files, Links, Media], Os::Android),
            battery: Some(64),
        },
        Device {
            id: "studio".into(),
            name: "Studio".into(),
            kind: DeviceKind::Laptop,
            os: Os::Linux,
            address: "10.0.0.8".into(),
            fingerprint: "BB:22:33".into(),
            quality: 92,
            transports: vec![Transport::Lan, Transport::Wifi],
            state: LinkState::Connected,
            caps: caps(&[Battery, Files, Links], Os::Linux),
            battery: Some(88),
        },
        Device {
            id: "ipad".into(),
            name: "iPad Air".into(),
            kind: DeviceKind::Tablet,
            os: Os::Ios,
            address: "fe80::20c".into(),
            fingerprint: "CC:33:44".into(),
            quality: 64,
            transports: vec![Transport::Wifi],
            state: LinkState::Paired,
            caps: caps(&[Files, Battery, Clipboard], Os::Ios),
            battery: Some(51),
        },
        Device {
            id: "tab".into(),
            name: "Kitchen tablet".into(),
            kind: DeviceKind::Tablet,
            os: Os::Android,
            address: "192.168.1.44".into(),
            fingerprint: "DD:44:55".into(),
            quality: 41,
            transports: vec![Transport::Wifi],
            state: LinkState::Available,
            caps: caps(&[Battery, Files, Links], Os::Android),
            battery: None,
        },
    ];
    connect.outbox = vec![
        "/home/zaid/.local/share/aether/connect/outbox/review.pdf".into(),
        "/home/zaid/.local/share/aether/connect/outbox/family-photo.jpg".into(),
        "/home/zaid/.local/share/aether/connect/outbox/trip-notes.txt".into(),
    ];
    connect.transfers = vec![
        Transfer {
            id: 3,
            device_id: "phone".into(),
            device_name: "Pixel 8".into(),
            name: "family-photo.jpg".into(),
            path: String::new(),
            direction: Direction::Send,
            bytes: 2_600_000,
            total: 4_194_304,
            state: TransferState::Running,
            integrity: Integrity::Pending,
            resumed: 0,
            resume: false,
            note: String::new(),
        },
        Transfer {
            id: 2,
            device_id: "studio".into(),
            device_name: "Studio".into(),
            name: "trip-notes.txt".into(),
            path: String::new(),
            direction: Direction::Receive,
            bytes: 12_400,
            total: 12_400,
            state: TransferState::Done,
            integrity: Integrity::Verified,
            resumed: 0,
            resume: false,
            note: "Digest matched at the receiver".into(),
        },
        Transfer {
            id: 1,
            device_id: "phone".into(),
            device_name: "Pixel 8".into(),
            name: "review.pdf".into(),
            path: String::new(),
            direction: Direction::Send,
            bytes: 2_097_152,
            total: 2_097_152,
            state: TransferState::Done,
            integrity: Integrity::Verified,
            resumed: 0,
            resume: false,
            note: "Digest matched at the receiver".into(),
        },
    ];
    connect.events = vec![
        EventItem {
            at: "17:12".into(),
            action: "transfer".into(),
            detail: "review.pdf to Pixel 8 · verified".into(),
            ok: true,
        },
        EventItem {
            at: "17:06".into(),
            action: "paired".into(),
            detail: "iPad Air · fingerprint CC:33:44".into(),
            ok: true,
        },
        EventItem {
            at: "16:58".into(),
            action: "connected".into(),
            detail: "Studio".into(),
            ok: true,
        },
    ];
    connect.recompute();
    connect
}
