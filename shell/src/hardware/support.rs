//! Scripted hardware backend and the `--test-hardware` harness.
//!
//! Nothing here runs in a normal session. `demo_hardware` fills the window for
//! captures, and `--test-hardware` drives the real engine against scripted
//! command output so detection and diagnostics can be tested on any host.

use super::*;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone)]
struct Reply {
    command: String,
    code: i32,
    stdout: String,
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
        _cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let command = key(program, args);
        self.calls.lock().unwrap().push(command.clone());
        let Some(reply) = self.reply(&command) else {
            return Err(format!("no scripted stream for {command}"));
        };
        for line in reply.stdout.lines() {
            on_line(line);
        }
        Ok(reply.code)
    }
}

fn pump(hardware: &mut Hardware, millis: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        hardware.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn pump_until(hardware: &mut Hardware, cond: impl Fn(&Hardware) -> bool, millis: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        hardware.poll();
        if cond(hardware) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    cond(hardware)
}

fn job_done(hardware: &Hardware) -> bool {
    hardware.job.as_ref().is_some_and(|job| matches!(job.status, JobStatus::Done))
}

fn finish_diag(hardware: &mut Hardware, id: &str) {
    pump_until(
        hardware,
        |h| h.diagnostic(id).is_some_and(|d| d.state != DiagState::Running) && !h.job_running(),
        2_000,
    );
}

fn calls_since(runner: &ScriptRunner, before: usize) -> Vec<String> {
    runner.calls().into_iter().skip(before).collect()
}

struct Checker {
    passed: usize,
    failed: usize,
}

impl Checker {
    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        if ok {
            self.passed += 1;
            println!("PASS  hardware :: {name}");
        } else {
            self.failed += 1;
            println!("FAIL  hardware :: {name} ({})", detail.into());
        }
    }
}

const CPUINFO: &str = "processor\t: 0\nmodel name\t: 11th Gen Intel(R) Core(TM) i7-1165G7 @ 2.80GHz\nprocessor\t: 1\nmodel name\t: 11th Gen Intel(R) Core(TM) i7-1165G7 @ 2.80GHz\nprocessor\t: 2\nprocessor\t: 3\nprocessor\t: 4\nprocessor\t: 5\nprocessor\t: 6\nprocessor\t: 7\n";

const LSPCI: &str = "00:00.0 Host bridge [0600]: Intel Corporation 11th Gen Core Processor Host Bridge [8086:9a14]\n\tKernel driver in use: igen6_edac\n00:02.0 VGA compatible controller [0300]: Intel Corporation Iris Xe Graphics [8086:9a49]\n\tKernel driver in use: i915\n\tKernel modules: i915\n00:14.3 Network controller [0280]: Intel Corporation Wi-Fi 6E AX211 [8086:51f0]\n\tKernel modules: iwlwifi\n00:1f.3 Audio device [0403]: Intel Corporation Alder Lake PCH-P High Definition Audio [8086:51c8]\n\tKernel driver in use: snd_hda_intel\n01:00.0 3D controller [0302]: NVIDIA Corporation GA107M [GeForce RTX 3050 Mobile] [10de:25a2]\n\tKernel driver in use: nouveau\n";

pub fn self_test() -> i32 {
    let mut checks = Checker { passed: 0, failed: 0 };

    // 1. A machine where nothing can be read: every reading is honest.
    {
        let runner = Arc::new(ScriptRunner::new());
        let mut bare = Hardware::new(runner.clone());
        pump_until(&mut bare, |h| h.loaded, 2_000);
        checks.check("empty host still completes a scan", bare.loaded, "no scan");
        checks.check("no devices are invented", bare.devices.is_empty(), format!("{}", bare.devices.len()));
        checks.check("no temperatures are invented", bare.temperatures.is_empty(), format!("{}", bare.temperatures.len()));
        checks.check("no problems are invented", bare.problems.is_empty(), format!("{}", bare.problems.len()));
        let (headline, body) = bare.advice();
        checks.check("advice is written without data", !headline.is_empty() && !body.is_empty(), "empty");
        checks.check(
            "advice claims nothing about defects",
            !body.to_lowercase().contains("defective") && !body.to_lowercase().contains("broken"),
            body,
        );
        let before = runner.calls().len();
        checks.check("a diagnostic still starts", bare.diagnose("wifi"), "refused");
        pump_until(&mut bare, |h| h.diagnostic("wifi").is_some_and(|d| d.state != DiagState::Running), 2_000);
        checks.check(
            "missing tools report unavailable",
            bare.diagnostic("wifi").is_some_and(|d| d.state == DiagState::Unavailable),
            format!("{:?}", bare.diagnostic("wifi").map(|d| d.state)),
        );
        checks.check("the diagnostic ran no destructive command", calls_since(&runner, before).iter().all(|call| !call.contains("rm ")), "rm");
        checks.check("no package manager is detected", bare.package_manager == PackageManager::None, bare.package_manager.label());
        checks.check("install is refused without a manager", !bare.install_driver("wifi", true), "accepted");
    }

    // 2. A populated laptop.
    let runner = Arc::new(ScriptRunner::new());
    runner.add("uname -m", 0, "x86_64\n");
    runner.add("uname -r", 0, "6.9.4-aether\n");
    runner.add("cat /etc/os-release", 0, "NAME=AetherOS\nPRETTY_NAME=\"AetherOS 1.0 (Quiet)\"\n");
    runner.add("cat /sys/class/dmi/id/board_name", 0, "21CB\n");
    runner.add("cat /sys/class/dmi/id/sys_vendor", 0, "LENOVO\n");
    runner.add("cat /sys/class/dmi/id/bios_version", 0, "N3WET24W\n");
    runner.add("cat /proc/cpuinfo", 0, CPUINFO);
    runner.add("cat /proc/meminfo", 0, "MemTotal:       16384000 kB\nMemAvailable:    9830400 kB\n");
    runner.add("lspci -nnk", 0, LSPCI);
    runner.add("lsusb", 0, "Bus 001 Device 001: ID 1d6b:0002 Linux Foundation 2.0 root hub\nBus 001 Device 003: ID 046d:c52b Logitech, Inc. Unifying Receiver\nBus 001 Device 004: ID 0bda:5634 Realtek Semiconductor Corp. Integrated Camera\n");
    runner.add("lsblk -b -d -o NAME,MODEL,SIZE,ROTA,TRAN", 0, "NAME MODEL SIZE ROTA TRAN\nnvme0n1 Samsung SSD 980 1TB 1000204886016 0 nvme\nsda Generic Flash Disk 32010928128 1 usb\n");
    runner.add("nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device", 0, "wlp0s20f3:wifi:connected:Studio 5G\nenp0s31f6:ethernet:connected:Wired\ndocker0:bridge:connected (externally):docker0\n");
    runner.add("rfkill list bluetooth", 0, "0: hci0: Bluetooth\n\tSoft blocked: no\n\tHard blocked: no\n");
    runner.add("bluetoothctl show", 0, "Controller 00:11:22:33:44:55\n\tPowered: yes\n");
    runner.add("aplay -l", 0, "**** List of PLAYBACK Hardware Devices ****\ncard 0: PCH [HDA Intel PCH], device 0: ALC287 Analog [ALC287 Analog]\ncard 1: HDMI [HDA Intel HDMI], device 3: HDMI 0 [HDMI 0]\n");
    runner.add("arecord -l", 0, "**** List of CAPTURE Hardware Devices ****\ncard 0: PCH [HDA Intel PCH], device 0: ALC287 Analog [ALC287 Analog]\n");
    runner.add("pactl list short sinks", 0, "0\talsa_output.pci-0000_00_1f.3.analog-stereo\tPipeWire\ts32le 2ch 48000Hz\tRUNNING\n1\talsa_output.pci-0000_00_1f.3.hdmi-stereo\tPipeWire\ts32le 2ch 48000Hz\tSUSPENDED\n");
    runner.add("cat /proc/bus/input/devices", 0, "I: Bus=0011 Vendor=0001 Product=0001 Version=ab41\nN: Name=\"AT Translated Set 2 keyboard\"\nH: Handlers=sysrq kbd leds event0\n\nI: Bus=0018 Vendor=06cb Product=cd7e Version=0100\nN: Name=\"SYNA8004:00 06CB:CD7E Touchpad\"\nH: Handlers=mouse1 event5\n\nI: Bus=0003 Vendor=046d Product=c52b Version=0111\nN: Name=\"Logitech M720 Triathlon\"\nH: Handlers=mouse2 event8\n");
    runner.add("ip -brief link", 0, "lo               UNKNOWN        00:00:00:00:00:00 <LOOPBACK,UP,LOWER_UP>\nwlp0s20f3        UP             aa:bb:cc:dd:ee:ff <BROADCAST,MULTICAST,UP,LOWER_UP>\nenp0s31f6        UP             11:22:33:44:55:66 <BROADCAST,MULTICAST,UP,LOWER_UP>\n");
    runner.add("sensors", 0, "coretemp-isa-0000\nAdapter: ISA adapter\nPackage id 0:  +52.0°C  (high = +100.0°C, crit = +100.0°C)\nCore 0:        +50.0°C\n\nnouveau-pci-0100\nAdapter: PCI adapter\nedge:           +61.0°C\n\nnvme-pci-0400\nAdapter: PCI adapter\nComposite:      +38.9°C\n\nacpitz-acpi-0\nAdapter: ACPI interface\ntemp1:          +31.0°C\n");
    runner.add("cat /sys/class/power_supply/BAT0/capacity", 0, "84\n");
    runner.add("cat /sys/class/power_supply/BAT0/status", 0, "Discharging\n");
    runner.add("cat /sys/class/power_supply/BAT0/energy_full", 0, "45000000\n");
    runner.add("cat /sys/class/power_supply/BAT0/energy_full_design", 0, "52000000\n");
    runner.add("cat /sys/class/power_supply/BAT0/cycle_count", 0, "210\n");
    runner.add("ls /sys/class/drm", 0, "card0\ncard0-DP-1\ncard0-eDP-1\nrenderD128\nversion\n");
    runner.add("cat /sys/class/drm/card0-eDP-1/status", 0, "connected\n");
    runner.add("cat /sys/class/drm/card0-DP-1/status", 0, "disconnected\n");
    runner.add("df -B1 --output=size,avail /", 0, "1B-blocks Aval\n1000204886016 640131129344\n");
    runner.add("smartctl -H /dev/nvme0n1", 0, "SMART overall-health self-assessment test result: PASSED\n");
    runner.add("apt-get --version", 0, "apt 2.7.14\n");
    runner.add("apt-get -y install firmware-iwlwifi", 0, "Reading package lists...\nSetting up firmware-iwlwifi...\n");

    let mut hardware = Hardware::new(runner.clone());
    pump_until(&mut hardware, |h| h.loaded, 2_000);
    checks.check("scan completes", hardware.loaded, "not loaded");
    checks.check("kernel is read", hardware.system.kernel == "6.9.4-aether", hardware.system.kernel.clone());
    checks.check("architecture is read", hardware.system.architecture == "x86_64", hardware.system.architecture.clone());
    checks.check("distribution is read", hardware.system.distro.contains("AetherOS"), hardware.system.distro.clone());
    checks.check("motherboard is read", hardware.system.board.contains("21CB"), hardware.system.board.clone());
    checks.check("cpu device present", hardware.by_class(DeviceClass::Cpu).len() == 1, "no cpu");
    checks.check(
        "cpu model and cores",
        hardware.by_class(DeviceClass::Cpu).first().is_some_and(|cpu| cpu.name.contains("i7-1165G7") && cpu.detail.contains("8 logical")),
        format!("{:?}", hardware.by_class(DeviceClass::Cpu).first().map(|cpu| &cpu.detail)),
    );
    checks.check("cpu vendor is Intel", hardware.by_class(DeviceClass::Cpu).first().is_some_and(|cpu| cpu.vendor == "Intel"), "vendor");
    checks.check("memory is read", hardware.by_class(DeviceClass::Memory).first().is_some_and(|mem| mem.detail.contains("16.0 GB") || mem.detail.contains("15.6 GB")), format!("{:?}", hardware.by_class(DeviceClass::Memory).first().map(|m| &m.detail)));
    checks.check("two graphics devices", hardware.by_class(DeviceClass::Gpu).len() == 2, format!("{}", hardware.by_class(DeviceClass::Gpu).len()));
    checks.check(
        "intel graphics uses i915",
        hardware.by_class(DeviceClass::Gpu).iter().any(|gpu| gpu.name.contains("Iris") && gpu.driver == "i915" && !gpu.driver_state.is_issue()),
        "i915",
    );
    checks.check(
        "nvidia is listed with its open driver",
        hardware.by_class(DeviceClass::Gpu).iter().any(|gpu| gpu.vendor == "NVIDIA" && gpu.driver == "nouveau"),
        "nouveau",
    );
    checks.check(
        "nvidia tradeoffs are explained",
        hardware.by_class(DeviceClass::Gpu).iter().find(|gpu| gpu.vendor == "NVIDIA").map(|gpu| hardware.driver_note(&gpu.id)).is_some_and(|note| note.contains("CUDA") && note.contains("nouveau")),
        "no note",
    );
    checks.check(
        "wifi without a driver is an issue",
        hardware.by_class(DeviceClass::Wifi).iter().any(|wifi| wifi.driver_state == DriverState::Missing),
        "no missing wifi",
    );
    checks.check(
        "the wifi package comes from the distribution",
        hardware.by_class(DeviceClass::Wifi).iter().any(|wifi| wifi.package == Some("firmware-iwlwifi")),
        "no package",
    );
    checks.check(
        "working adapters stay untouched",
        hardware.by_class(DeviceClass::Wifi).iter().any(|wifi| wifi.driver_state == DriverState::Loaded && wifi.package.is_none()),
        "loaded wifi",
    );
    checks.check("both sound cards are listed", hardware.by_class(DeviceClass::Audio).len() == 2, format!("{}", hardware.by_class(DeviceClass::Audio).len()));
    checks.check("keyboard, touchpad and mouse are found", hardware.by_class(DeviceClass::Input).len() == 3, format!("{}", hardware.by_class(DeviceClass::Input).len()));
    checks.check(
        "touchpad is named as such",
        hardware.by_class(DeviceClass::Input).iter().any(|input| input.detail.starts_with("Touchpad")),
        "no touchpad",
    );
    checks.check("usb devices are listed", hardware.by_class(DeviceClass::Usb).len() == 3, format!("{}", hardware.by_class(DeviceClass::Usb).len()));
    checks.check("both disks are listed", hardware.by_class(DeviceClass::Storage).len() == 2, format!("{}", hardware.by_class(DeviceClass::Storage).len()));
    checks.check(
        "disk model and size are read",
        hardware.by_class(DeviceClass::Storage).iter().any(|disk| disk.name.contains("Samsung SSD 980") && disk.detail.contains("GB")),
        "model",
    );
    checks.check(
        "smart health is recorded",
        hardware.by_class(DeviceClass::Storage).iter().any(|disk| disk.health == Health::Good && disk.health_note.contains("PASSED")),
        "no smart",
    );
    checks.check("display connectors are read", hardware.by_class(DeviceClass::Display).len() == 2, format!("{}", hardware.by_class(DeviceClass::Display).len()));
    checks.check(
        "the connected panel is marked connected",
        hardware.by_class(DeviceClass::Display).iter().any(|display| display.id.contains("eDP-1") && display.health == Health::Good),
        "not connected",
    );
    checks.check("battery is listed", hardware.by_class(DeviceClass::Battery).len() == 1, "no battery");
    checks.check(
        "battery capacity is measured, not guessed",
        hardware.by_class(DeviceClass::Battery).first().is_some_and(|bat| bat.health_note.contains("87%") || bat.health_note.contains("86%")),
        format!("{:?}", hardware.by_class(DeviceClass::Battery).first().map(|b| &b.health_note)),
    );
    checks.check("temperatures are measured", hardware.measured_temperatures() >= 4, format!("{}", hardware.measured_temperatures()));
    checks.check(
        "cpu and gpu get their sensors",
        hardware.by_class(DeviceClass::Cpu).first().is_some_and(|cpu| cpu.temperature_c.is_some())
            && hardware.by_class(DeviceClass::Gpu).iter().any(|gpu| gpu.temperature_c.is_some()),
        "no device temperature",
    );
    checks.check(
        "the wifi problem is explained",
        hardware.problems.iter().any(|problem| problem.id.starts_with("driver-pci") && problem.body.contains("firmware")),
        format!("{}", hardware.problems.len()),
    );
    checks.check("advice mentions the driver", hardware.advice().0.to_lowercase().contains("driver"), hardware.advice().0);

    // 2b. Compatibility, the exported report and firmware approval (mission 58).
    let counts = hardware.compat_counts();
    checks.check("compatibility is derived from the real devices", counts.iter().sum::<usize>() == hardware.devices.len(), format!("{counts:?} for {}", hardware.devices.len()));
    checks.check("no device is claimed verified", counts[0] == 0, format!("{}", counts[0]));
    checks.check(
        "an upstream driver makes a device compatible",
        hardware.by_class(DeviceClass::Wifi).iter().any(|wifi| hardware.compat(wifi).is_some_and(|entry| entry.effective_level() == crate::hardware_compat::Level::Compatible)),
        "no compatible device",
    );
    checks.check(
        "the summary states the evidence rule",
        hardware.compat_summary().contains("0 verified") && hardware.compat_summary().contains("VERIFIED needs a recorded run"),
        hardware.compat_summary(),
    );
    let report_path = std::env::temp_dir().join("aether-hardware-report-selftest.txt");
    let lines = hardware.export_report(&report_path).unwrap_or(0);
    let text = std::fs::read_to_string(&report_path).unwrap_or_default();
    checks.check(
        "the diagnostic report exports every section",
        lines > 20 && text.contains("Compatibility") && text.contains("Diagnostics") && text.contains("No physical machine has been tested"),
        format!("{lines} lines"),
    );
    let _ = std::fs::remove_file(&report_path);
    checks.check("a firmware write without approval is refused", !hardware.firmware_update(false), "accepted");
    checks.check("no firmware command ran without approval", !runner.ran("fwupdmgr update"), "ran");
    checks.check("fwupd absence is stated, not guessed", hardware.firmware.tool.is_none() && hardware.firmware.note.contains("not installed"), hardware.firmware.note.clone());

    // 3. Diagnostics on the populated machine.
    checks.check("all diagnostics start", hardware.diagnose_all(), "refused");
    pump_until(&mut hardware, |h| h.diagnostics.iter().all(|diag| diag.state != DiagState::Running) && !h.job_running(), 3_000);
    let state = |h: &Hardware, id: &str| h.diagnostic(id).map(|diag| diag.state);
    checks.check("wifi diagnostic passes", state(&hardware, "wifi") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "wifi")));
    checks.check("bluetooth diagnostic passes", state(&hardware, "bluetooth") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "bluetooth")));
    checks.check("audio diagnostic passes", state(&hardware, "audio") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "audio")));
    checks.check("microphone diagnostic passes", state(&hardware, "microphone") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "microphone")));
    checks.check("speaker diagnostic passes", state(&hardware, "speakers") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "speakers")));
    checks.check("gpu diagnostic passes", state(&hardware, "gpu") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "gpu")));
    checks.check("display diagnostic passes", state(&hardware, "display") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "display")));
    checks.check("storage diagnostic passes", state(&hardware, "storage") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "storage")));
    checks.check("usb diagnostic passes", state(&hardware, "usb") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "usb")));
    checks.check("battery diagnostic passes", state(&hardware, "battery") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "battery")));
    checks.check("temperature diagnostic passes", state(&hardware, "temperature") == Some(DiagState::Pass), format!("{:?}", state(&hardware, "temperature")));
    checks.check("every diagnostic returned a reading", hardware.diagnostics_run() == 11, format!("{}", hardware.diagnostics_run()));
    checks.check("no diagnostic asks for attention on a healthy machine", hardware.diagnostics_attention() == 0, format!("{}", hardware.diagnostics_attention()));

    // 4. Driver installation rules.
    let wifi_id = hardware.by_class(DeviceClass::Wifi).iter().find(|wifi| wifi.driver_state.is_issue()).map(|wifi| wifi.id.clone()).unwrap_or_default();
    let working_id = hardware.by_class(DeviceClass::Gpu).first().map(|gpu| gpu.id.clone()).unwrap_or_default();
    let before = runner.calls().len();
    checks.check("install without confirmation is refused", !hardware.install_driver(&wifi_id, false), "accepted");
    checks.check("working drivers are not replaced", !hardware.install_driver(&working_id, true), "replaced");
    checks.check("unknown devices are refused", !hardware.install_driver("pci-nope", true), "accepted");
    checks.check("no package command ran for a refusal", calls_since(&runner, before).iter().all(|call| !call.contains("install")), "ran install");
    checks.check("install with confirmation starts", hardware.install_driver(&wifi_id, true), "refused");
    pump_until(&mut hardware, job_done, 2_000);
    checks.check("driver install finishes", job_done(&hardware), format!("{:?}", hardware.job.as_ref().map(|j| &j.status)));
    checks.check(
        "driver install uses the distribution manager",
        runner.ran("apt-get -y install firmware-iwlwifi"),
        "no command",
    );

    // 5. Throttling: a scan is not restarted on every frame.
    let refreshes = hardware.refreshes;
    hardware.tick();
    hardware.tick();
    checks.check("monitoring is throttled", hardware.refreshes == refreshes, format!("{} -> {}", refreshes, hardware.refreshes));
    hardware.clear_job();
    hardware.refresh();
    pump_until(&mut hardware, |h| h.loaded && !h.loading, 2_000);
    checks.check("a manual refresh still runs", hardware.refreshes > refreshes, format!("{}", hardware.refreshes));

    // 6. Failure paths: a hot sensor, a full disk, a failing drive, a blocked
    // radio and an aged battery, all on a machine with no package manager.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("uname -m", 0, "aarch64\n");
        runner.add("uname -r", 0, "6.8.0\n");
        runner.add("cat /proc/cpuinfo", 0, "processor\t: 0\nHardware\t: BCM2711\n");
        runner.add("cat /proc/meminfo", 0, "MemTotal:        8000000 kB\nMemAvailable:    2000000 kB\n");
        runner.add("lspci -nnk", 0, "00:01.0 VGA compatible controller [0300]: NVIDIA Corporation GA106 [10de:2504]\n\tKernel modules: nouveau\n");
        runner.add("lsblk -b -d -o NAME,MODEL,SIZE,ROTA,TRAN", 0, "NAME MODEL SIZE ROTA TRAN\nmmcblk0 SD Card 31914983424 0 mmc\n");
        runner.add("nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device", 0, "wlan0:wifi:disconnected:\n");
        runner.add("rfkill list bluetooth", 0, "0: hci0: Bluetooth\n\tSoft blocked: yes\n\tHard blocked: no\n");
        runner.add("aplay -l", 0, "");
        runner.add("sensors", 0, "coretemp-isa-0000\nPackage id 0:  +95.0°C\n");
        runner.add("cat /sys/class/power_supply/BAT0/capacity", 0, "42\n");
        runner.add("cat /sys/class/power_supply/BAT0/status", 0, "Discharging\n");
        runner.add("cat /sys/class/power_supply/BAT0/energy_full", 0, "18000000\n");
        runner.add("cat /sys/class/power_supply/BAT0/energy_full_design", 0, "30000000\n");
        runner.add("df -B1 --output=size,avail /", 0, "1B-blocks Aval\n100000000000 5000000000\n");
        runner.add("smartctl -H /dev/mmcblk0", 0, "SMART overall-health self-assessment test result: FAILED!\n");

        let mut bad = Hardware::new(runner.clone());
        pump_until(&mut bad, |h| h.loaded, 2_000);
        checks.check("a full disk is reported", bad.problems.iter().any(|problem| problem.id == "storage-full"), format!("{}", bad.problems.len()));
        checks.check("a hot sensor is reported", bad.problems.iter().any(|problem| problem.id == "hot"), "no hot problem");
        checks.check(
            "heat is a hint, not a verdict",
            bad.problems.iter().find(|problem| problem.id == "hot").is_some_and(|problem| problem.body.contains("hint")),
            "claims damage",
        );
        checks.check("an aged battery is reported", bad.problems.iter().any(|problem| problem.id == "battery-aged"), "no battery problem");
        checks.check(
            "battery ageing is not called a failure",
            bad.problems.iter().find(|problem| problem.id == "battery-aged").is_some_and(|problem| problem.body.contains("not a failure")),
            "claims failure",
        );
        checks.check("a blocked radio is reported", bad.problems.iter().any(|problem| problem.id == "bluetooth-blocked"), "no bluetooth problem");
        checks.check("a graphics card without a driver is reported", bad.by_class(DeviceClass::Gpu).iter().any(|gpu| gpu.driver_state == DriverState::Missing), "driver bound");
        checks.check(
            "nvidia gets its verified package",
            bad.by_class(DeviceClass::Gpu).iter().any(|gpu| gpu.package == Some("nvidia-driver")),
            "no package",
        );
        checks.check("no package manager means no install", !bad.install_driver(&bad.by_class(DeviceClass::Gpu)[0].id.clone(), true), "accepted");
        bad.diagnose("storage");
        finish_diag(&mut bad, "storage");
        checks.check("a failing drive is reported honestly", bad.diagnostic("storage").is_some_and(|d| d.state == DiagState::Attention), format!("{:?}", bad.diagnostic("storage").map(|d| d.state)));
        checks.check(
            "one SMART reading does not declare a dead drive",
            bad.diagnostic("storage").is_some_and(|d| d.detail.contains("failing") && !d.detail.to_lowercase().contains("dead")),
            "claims dead",
        );
        bad.diagnose("temperature");
        finish_diag(&mut bad, "temperature");
        checks.check(
            "the temperature diagnostic is cautious",
            bad.diagnostic("temperature").is_some_and(|d| d.suggestion.contains("hint")),
            "not cautious",
        );
        checks.check(
            "no reading is called defective",
            bad.diagnostics.iter().all(|diag| !diag.detail.to_lowercase().contains("defective") && !diag.summary.to_lowercase().contains("defective")),
            "defective wording",
        );
        checks.check(
            "diagnostics that cannot measure say so",
            {
                let mut unavailable = 0;
                for id in ["usb", "display", "speakers", "microphone"] {
                    bad.diagnose(id);
                    finish_diag(&mut bad, id);
                    if bad.diagnostic(id).is_some_and(|d| d.state == DiagState::Unavailable) {
                        unavailable += 1;
                    }
                }
                unavailable >= 3
            },
            "no unavailable state",
        );
    }

    // 7. Nothing in the whole run formatted a disk, deleted a file or changed
    // a repository.
    let all_calls = runner.calls();
    checks.check(
        "no destructive command in the whole run",
        all_calls.iter().all(|call| {
            let lower = call.to_lowercase();
            !lower.contains("mkfs") && !lower.contains("wipefs") && !lower.contains("shred") && !lower.contains("rm -")
                && !lower.contains("pacman -r") && !lower.contains("dd if=")
        }),
        "destructive command",
    );

    firmware_end_to_end(&mut checks);

    println!("\nhardware self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}

/// Find the stub binary cargo built next to the shell: `fwupdmgr-stub`. The
/// release and debug layouts put it one level above `deps`.
fn find_stub() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let name = if cfg!(windows) { "fwupdmgr-stub.exe" } else { "fwupdmgr-stub" };
    let mut candidates = vec![dir.join(name)];
    if let Some(parent) = dir.parent() {
        candidates.push(parent.join(name));
        if let Some(grand) = parent.parent() {
            candidates.push(grand.join(name));
        }
    }
    candidates.into_iter().find(|path| path.exists())
}

/// Prove firmware management end to end against a fake `fwupdmgr` executable.
/// The stub runs as a real child process, so this exercises RealRunner, the
/// PATH lookup, the job machinery and the history, not a scripted reply. The
/// temporary folder and the PATH change exist only inside this function.
fn firmware_end_to_end(checks: &mut Checker) {
    let root = std::env::temp_dir().join(format!("aether-fwupd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    if std::fs::create_dir_all(&root).is_err() {
        checks.check("the firmware test can make a temporary folder", false, root.display().to_string());
        return;
    }
    let empty = root.join("empty");
    let _ = std::fs::create_dir_all(&empty);
    let exe_name = if cfg!(windows) { "fwupdmgr.exe" } else { "fwupdmgr" };
    let copied = find_stub().and_then(|stub| {
        let target = root.join(exe_name);
        std::fs::copy(stub, &target).ok().map(|_| target)
    });
    let Some(stub_path) = copied else {
        checks.check("the firmware stub executable is built", false, "no fwupdmgr-stub next to the shell binary");
        let _ = std::fs::remove_dir_all(&root);
        return;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&stub_path, std::fs::Permissions::from_mode(0o755));
    }
    checks.check("the firmware stub is a real executable", stub_path.exists(), stub_path.display().to_string());

    let log = root.join("calls.log");
    let path_sep = if cfg!(windows) { ';' } else { ':' };
    let old_path = std::env::var("PATH").unwrap_or_default();
    let old_log = std::env::var("AETHER_FWUPD_LOG").ok();
    let old_mode = std::env::var("AETHER_FWUPD_MODE").ok();
    std::env::set_var("AETHER_FWUPD_LOG", &log);

    // 1. No fwupdmgr on PATH: the absence is stated and a check is refused.
    std::env::set_var("PATH", &empty);
    std::env::remove_var("AETHER_FWUPD_MODE");
    let mut absent = Hardware::new(Arc::new(crate::store::RealRunner));
    pump_until(&mut absent, |h| h.loaded, 5_000);
    checks.check("fwupd absent is stated, not guessed", absent.firmware.tool.is_none() && absent.firmware.note.contains("not installed"), absent.firmware.note.clone());
    checks.check(
        "a check without fwupd is refused with a reason",
        !absent.firmware_check() && absent.notice.as_deref().is_some_and(|note| note.contains("unavailable")),
        format!("{:?}", absent.notice),
    );

    // 2. The stub on PATH: fwupd is detected, and a check lists offers.
    std::env::set_var("PATH", format!("{}{}{}", root.display(), path_sep, old_path));
    std::env::set_var("AETHER_FWUPD_MODE", "ok");
    let mut hardware = Hardware::new(Arc::new(crate::store::RealRunner));
    pump_until(&mut hardware, |h| h.loaded, 5_000);
    checks.check("fwupd is detected through PATH", hardware.firmware.tool.as_deref() == Some("fwupd 1.9.99 (stub)"), format!("{:?}", hardware.firmware.tool));
    hardware.clear_job();
    checks.check("a read-only check starts", hardware.firmware_check(), "refused");
    let checked = pump_until(&mut hardware, job_done, 5_000);
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    checks.check("the check runs get-updates only", checked && calls.contains("get-updates") && !calls.contains("update "), calls.clone());
    checks.check(
        "the offered update is shown",
        hardware.job.as_ref().is_some_and(|job| job.log.iter().any(|line| line.contains("UEFI dbx"))),
        "no offered update in the job log",
    );

    // 3. A write without approval never invokes fwupd.
    hardware.clear_job();
    checks.check("a write without approval is refused", !hardware.firmware_update(false), "accepted");
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    checks.check("no update command ran without approval", !calls.lines().any(|line| line.starts_with("update")), calls.clone());
    checks.check(
        "the refusal says why",
        hardware.notice.as_deref().is_some_and(|note| note.contains("Confirm it first")),
        format!("{:?}", hardware.notice),
    );

    // 4. An approved write runs, and its result is reported.
    checks.check("an approved write starts", hardware.firmware_update(true), "refused");
    let written = pump_until(&mut hardware, job_done, 5_000);
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    checks.check(
        "the approved write invoked fwupd with the fixed arguments",
        written && calls.lines().any(|line| line == "update --no-reboot-check -y"),
        calls.clone(),
    );
    checks.check(
        "the write result is shown",
        hardware.job.as_ref().is_some_and(|job| job.log.iter().any(|line| line.contains("Successfully installed"))),
        "no result line",
    );

    // 5. A stub that fails must surface a failure, never a green line.
    hardware.clear_job();
    std::env::set_var("AETHER_FWUPD_MODE", "fail");
    checks.check("a failing write starts", hardware.firmware_update(true), "refused");
    let failed = pump_until(&mut hardware, |h| h.job.as_ref().is_some_and(|job| matches!(job.status, JobStatus::Failed(_))), 5_000);
    let history_failed = hardware.history.first().is_some_and(|item| !item.ok);
    checks.check("a failing stub is surfaced, not hidden", failed && history_failed, format!("job failed {failed}, history not ok {history_failed}"));
    checks.check("no untrusted source is ever used", !calls.to_lowercase().contains("http"), calls.clone());

    // 6. Nothing leaks: the folder goes, PATH and the stub variables return.
    std::env::set_var("PATH", &old_path);
    match old_log {
        Some(value) => std::env::set_var("AETHER_FWUPD_LOG", value),
        None => std::env::remove_var("AETHER_FWUPD_LOG"),
    }
    match old_mode {
        Some(value) => std::env::set_var("AETHER_FWUPD_MODE", value),
        None => std::env::remove_var("AETHER_FWUPD_MODE"),
    }
    let _ = std::fs::remove_dir_all(&root);
    checks.check("the stub folder is removed and PATH restored", !root.exists() && std::env::var("PATH").unwrap_or_default() == old_path, root.display().to_string());
}

/// Capture data: a working laptop with one blocked radio and an aged battery.
/// No process starts; every value is set here.
pub fn demo_hardware() -> Hardware {
    let runner: Arc<dyn Runner> = Arc::new(ScriptRunner::new());
    let mut hardware = Hardware::new(runner);
    hardware.rx = None;
    hardware.loading = false;
    hardware.loaded = true;
    hardware.package_manager = PackageManager::Apt;
    hardware.system = SystemInfo {
        kernel: "6.9.4-aether".into(),
        architecture: "x86_64".into(),
        distro: "AetherOS 1.0 (Quiet)".into(),
        board: "LENOVO 21CB".into(),
        bios: "N3WET24W".into(),
    };
    hardware.dispose_demo();
    hardware
}

impl Hardware {
    fn dispose_demo(&mut self) {
        self.devices.clear();
        self.temperatures.clear();
        self.problems.clear();
        let mut add = |device: Device| self.devices.push(device);

        let mut cpu = Device::new("cpu", DeviceClass::Cpu, "11th Gen Intel Core i7-1165G7 @ 2.80GHz");
        cpu.vendor = "Intel".into();
        cpu.driver = "x86_64 kernel scheduler".into();
        cpu.driver_state = DriverState::BuiltIn;
        cpu.detail = "8 logical cores · x86_64".into();
        cpu.health = Health::Good;
        cpu.health_note = "Reports itself normally".into();
        cpu.temperature_c = Some(52.0);
        add(cpu);

        let mut gpu = Device::new("pci-00:02.0", DeviceClass::Gpu, "Intel Iris Xe Graphics");
        gpu.vendor = "Intel".into();
        gpu.driver = "i915".into();
        gpu.driver_state = DriverState::Loaded;
        gpu.detail = "VGA compatible controller · 00:02.0".into();
        gpu.health = Health::Good;
        gpu.health_note = "Bound to the open kernel driver".into();
        gpu.temperature_c = Some(47.0);
        add(gpu);

        let mut nvidia = Device::new("pci-01:00.0", DeviceClass::Gpu, "NVIDIA GA107M [GeForce RTX 3050 Mobile]");
        nvidia.vendor = "NVIDIA".into();
        nvidia.driver = "nouveau".into();
        nvidia.driver_state = DriverState::Loaded;
        nvidia.detail = "3D controller · 01:00.0".into();
        nvidia.health = Health::Good;
        nvidia.health_note = "Open driver; the proprietary driver is optional".into();
        nvidia.temperature_c = Some(44.0);
        add(nvidia);

        let mut memory = Device::new("memory", DeviceClass::Memory, "System memory");
        memory.driver = "kernel memory manager".into();
        memory.driver_state = DriverState::BuiltIn;
        memory.detail = "16.0 GB installed, 9.4 GB available".into();
        memory.health = Health::Good;
        memory.health_note = "Read from /proc/meminfo".into();
        memory.usage = Some("41% in use".into());
        add(memory);

        let mut disk = Device::new("nvme0n1", DeviceClass::Storage, "Samsung SSD 980 1TB");
        disk.driver = "solid state".into();
        disk.driver_state = DriverState::BuiltIn;
        disk.detail = "1000.2 GB SSD · 322.0 GB free on the root filesystem".into();
        disk.health = Health::Good;
        disk.health_note = "SMART reports PASSED".into();
        disk.temperature_c = Some(38.9);
        add(disk);

        let mut board = Device::new("board", DeviceClass::Motherboard, "LENOVO 21CB");
        board.driver = "chipset".into();
        board.driver_state = DriverState::BuiltIn;
        board.detail = "BIOS N3WET24W · ThinkPad T14".into();
        board.health = Health::Unknown;
        add(board);

        let mut display = Device::new("display-card0-eDP-1", DeviceClass::Display, "card0-eDP-1");
        display.driver = "drm".into();
        display.driver_state = DriverState::BuiltIn;
        display.detail = "connected".into();
        display.health = Health::Good;
        display.health_note = "Connected according to the kernel".into();
        add(display);

        let mut wifi = Device::new("wifi-wlp0s20f3", DeviceClass::Wifi, "Wi-Fi adapter wlp0s20f3");
        wifi.driver = "iwlwifi".into();
        wifi.driver_state = DriverState::Loaded;
        wifi.detail = "Connected to Studio 5G".into();
        wifi.health = Health::Good;
        wifi.health_note = "State reported by NetworkManager".into();
        add(wifi);

        let mut bt = Device::new("bluetooth", DeviceClass::Bluetooth, "Bluetooth radio");
        bt.driver = "bluetooth".into();
        bt.driver_state = DriverState::Missing;
        bt.detail = "Switched off by a radio switch".into();
        bt.health = Health::Good;
        bt.health_note = "Reported by rfkill".into();
        add(bt);

        let mut audio = Device::new("audio-1", DeviceClass::Audio, "PCH [HDA Intel PCH]");
        audio.driver = "snd_hda_intel".into();
        audio.driver_state = DriverState::BuiltIn;
        audio.detail = "Sound card reported by ALSA".into();
        audio.health = Health::Good;
        add(audio);

        let mut keyboard = Device::new("input-keyboard-1", DeviceClass::Input, "AT Translated Set 2 keyboard");
        keyboard.driver = "hid".into();
        keyboard.driver_state = DriverState::BuiltIn;
        keyboard.detail = "Keyboard · event0".into();
        keyboard.health = Health::Good;
        add(keyboard);

        let mut touchpad = Device::new("input-touchpad-2", DeviceClass::Input, "SYNA8004:00 06CB:CD7E Touchpad");
        touchpad.driver = "hid".into();
        touchpad.driver_state = DriverState::BuiltIn;
        touchpad.detail = "Touchpad · event5".into();
        touchpad.health = Health::Good;
        add(touchpad);

        let mut usb = Device::new("usb-046d:c52b", DeviceClass::Usb, "Logitech Unifying Receiver");
        usb.vendor = "Logitech".into();
        usb.driver = "usbhid".into();
        usb.driver_state = DriverState::BuiltIn;
        usb.detail = "USB 046d:c52b".into();
        usb.health = Health::Good;
        add(usb);

        let mut battery = Device::new("battery", DeviceClass::Battery, "Battery");
        battery.driver = "acpi".into();
        battery.driver_state = DriverState::BuiltIn;
        battery.detail = "Discharging · 84% charge · 210 cycles".into();
        battery.usage = Some("84% charge".into());
        battery.health = Health::Warning;
        battery.health_note = "71% of design capacity".into();
        add(battery);

        let mut wired = Device::new("net-enp0s31f6", DeviceClass::Network, "Network interface enp0s31f6");
        wired.driver = "kernel network stack".into();
        wired.driver_state = DriverState::BuiltIn;
        wired.detail = "UP · wired".into();
        wired.health = Health::Good;
        add(wired);

        self.temperatures = vec![
            Temperature { label: "Package id 0".into(), celsius: 52.0, source: "lm-sensors".into() },
            Temperature { label: "edge".into(), celsius: 47.0, source: "lm-sensors".into() },
            Temperature { label: "Composite".into(), celsius: 38.9, source: "lm-sensors".into() },
            Temperature { label: "acpitz temp1".into(), celsius: 31.0, source: "lm-sensors".into() },
        ];
        self.problems = vec![
            Problem {
                id: "bluetooth-blocked".into(),
                title: "Bluetooth is switched off".into(),
                body: "Bluetooth radio is present but blocked by a radio switch or software. Turn it back on in the panel; nothing needs reinstalling.".into(),
                severity: Severity::Info,
                device: Some("bluetooth".into()),
                package: None,
                confirmed_only: false,
            },
            Problem {
                id: "battery-aged".into(),
                title: "The battery has aged".into(),
                body: "The battery reports 71% of its design capacity. It may not last as long as it did; this is a measured estimate, not a failure.".into(),
                severity: Severity::Info,
                device: Some("battery".into()),
                package: None,
                confirmed_only: false,
            },
        ];
        self.diagnostics = DIAGNOSTICS.iter().map(|(id, name)| Diagnostic::idle(id, name)).collect();
        for diag in self.diagnostics.iter_mut() {
            match diag.id {
                "wifi" => {
                    diag.state = DiagState::Pass;
                    diag.summary = "Connected".into();
                    diag.detail = "wlp0s20f3 is connected to Studio 5G.".into();
                    diag.measured = true;
                }
                "gpu" => {
                    diag.state = DiagState::Pass;
                    diag.summary = "Driver bound".into();
                    diag.detail = "2 graphics devices using i915, nouveau.".into();
                    diag.measured = true;
                }
                "storage" => {
                    diag.state = DiagState::Pass;
                    diag.summary = "SMART passed".into();
                    diag.detail = "Samsung SSD 980 1TB reports PASSED.".into();
                    diag.measured = true;
                }
                "temperature" => {
                    diag.state = DiagState::Pass;
                    diag.summary = "Temperatures normal".into();
                    diag.detail = "Highest of 4 sensors: Package id 0 at 52 °C.".into();
                    diag.measured = true;
                }
                _ => {}
            }
        }
        self.history = vec![
            HistoryItem { at: "now".into(), action: "hardware scan".into(), detail: "15 devices".into(), ok: true },
        ];
    }
}


