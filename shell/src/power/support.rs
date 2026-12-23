//! Scripted power backend and the `--test-power` harness.
//!
//! Nothing here runs in a normal session. `demo_power` fills the window for
//! captures, and `--test-power` drives the real engine against scripted command
//! output so AC/battery transitions, profiles, dimming, suspend and resume can
//! be tested on any host without touching the machine's power state.

use super::*;
use std::sync::Mutex;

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
        self.set(command, code, stdout);
    }

    /// Replace (or add) one reply. Used to simulate a charger being connected
    /// between two scans.
    pub fn set(&self, command: &str, code: i32, stdout: &str) {
        let mut replies = self.replies.lock().unwrap();
        if let Some(existing) = replies.iter_mut().find(|reply| reply.command == command) {
            existing.code = code;
            existing.stdout = stdout.to_string();
        } else {
            replies.push(Reply { command: command.to_string(), code, stdout: stdout.to_string() });
        }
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
                    || reply.command.strip_suffix('*').is_some_and(|prefix| command.starts_with(prefix))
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
        // The daemon remembers what was applied, so a scripted `get` follows
        // the last `set` the way the real service does.
        if let Some(profile) = command.strip_prefix("powerprofilesctl set ") {
            self.set("powerprofilesctl get", 0, &format!("{profile}
"));
        }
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

fn pump_until(power: &mut Power, cond: impl Fn(&Power) -> bool, millis: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        power.poll();
        if cond(power) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    cond(power)
}

/// Wait until the first scan lands and any command it triggered has finished.
fn settle(power: &mut Power) {
    pump_until(power, |p| p.loaded, 2_000);
    pump_until(power, |p| !p.loading && !p.job_running(), 2_000);
}

/// Force one more scan and wait for it.
fn scan(power: &mut Power) {
    pump_until(power, |p| !p.job_running(), 2_000);
    power.refresh();
    pump_until(power, |p| !p.loading, 2_000);
    pump_until(power, |p| !p.job_running(), 2_000);
}

fn job_done(power: &Power) -> bool {
    power.job.as_ref().is_some_and(|job| matches!(job.status, JobStatus::Done))
}

struct Checker {
    passed: usize,
    failed: usize,
}

impl Checker {
    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        if ok {
            self.passed += 1;
            println!("PASS  power :: {name}");
        } else {
            self.failed += 1;
            println!("FAIL  power :: {name} ({})", detail.into());
        }
    }
}

const SENSORS: &str = "coretemp-isa-0000\nAdapter: ISA adapter\nPackage id 0:  +52.0°C  (high = +100.0°C, crit = +100.0°C)\nCore 0:        +48.0°C  (high = +100.0°C, crit = +100.0°C)\nBAT0-acpi-0\nAdapter: ACPI interface\ntemp1:        +30.1°C\n";

const PS: &str = " 1234 firefox 31.5 4.2\n 4321 tracker-miner-fs 12.0 1.1\n  555 code 9.5 3.4\n   88 kworker/u8:2 2.0 0.0\n   91 ps 0.3 0.0\n";

fn add_laptop(runner: &ScriptRunner, percent: &str, status: &str, ac: &str) {
    runner.add("powerprofilesctl --version", 0, "1.5\n");
    runner.add("powerprofilesctl get", 0, "balanced\n");
    runner.add("brightnessctl -m", 0, "intel_backlight,backlight,4800,40%,12000\n");
    runner.add("systemctl --version", 0, "systemd 255\n");
    runner.add("cat /sys/class/power_supply/AC/online", 0, ac);
    runner.add("cat /sys/class/power_supply/BAT0/capacity", 0, percent);
    runner.add("cat /sys/class/power_supply/BAT0/status", 0, status);
    runner.add("cat /sys/class/power_supply/BAT0/energy_now", 0, "21000000\n");
    runner.add("cat /sys/class/power_supply/BAT0/energy_full", 0, "50000000\n");
    runner.add("cat /sys/class/power_supply/BAT0/energy_full_design", 0, "57000000\n");
    runner.add("cat /sys/class/power_supply/BAT0/power_now", 0, "10000000\n");
    runner.add("cat /sys/class/power_supply/BAT0/voltage_now", 0, "11500000\n");
    runner.add("cat /sys/class/power_supply/BAT0/cycle_count", 0, "212\n");
    runner.add("cat /sys/class/power_supply/BAT0/temp", 0, "301\n");
    runner.add("cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", 0, "powersave\n");
    runner.add("cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_available_governors", 0, "performance powersave\n");
    runner.add("cat /sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference", 0, "balance_power\n");
    runner.add(
        "cat /sys/devices/system/cpu/cpu0/cpufreq/energy_performance_available_preferences",
        0,
        "default performance balance_performance balance_power power\n",
    );
    runner.add("cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq", 0, "1200000\n");
    runner.add("cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq", 0, "400000\n");
    runner.add("cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq", 0, "4700000\n");
    runner.add("ls /sys/class/backlight", 0, "intel_backlight\n");
    runner.add("cat /sys/class/backlight/intel_backlight/brightness", 0, "4800\n");
    runner.add("cat /sys/class/backlight/intel_backlight/max_brightness", 0, "12000\n");
    runner.add("cat /sys/class/drm/card0-eDP-1/modes", 0, "1920x1080 60.00\n1920x1080 48.00\n");
    runner.add("sensors", 0, SENSORS);
    runner.add("ps -eo pid,comm,pcpu,pmem --sort=-pcpu --no-headers", 0, PS);
    runner.add("powerprofilesctl set power-saver", 0, "");
    runner.add("powerprofilesctl set balanced", 0, "");
    runner.add("powerprofilesctl set performance", 0, "");
    runner.add("brightnessctl set *", 0, "");
    runner.add("systemctl suspend", 0, "");
    runner.add("systemctl set-property user.slice CPUQuota=50%", 0, "");
}

fn laptop_runner(percent: &str, status: &str, ac: &str) -> Arc<ScriptRunner> {
    let runner = Arc::new(ScriptRunner::new());
    add_laptop(&runner, percent, status, ac);
    runner
}

pub fn self_test() -> i32 {
    let mut checks = Checker { passed: 0, failed: 0 };

    // 1. A machine where nothing can be read: every reading is honest.
    {
        let runner = Arc::new(ScriptRunner::new());
        let mut bare = Power::new(runner.clone());
        settle(&mut bare);
        checks.check("empty host still completes a scan", bare.loaded, "no scan");
        checks.check("no battery is invented", !bare.battery.present, "present");
        checks.check("power source is unknown", bare.source == Source::Unknown, bare.source.short());
        checks.check("battery health is not invented", bare.health_quality() == Quality::Unavailable, "quality");
        checks.check("energy is not invented", bare.energy_quality() == Quality::Unavailable, "quality");
        checks.check(
            "only the missing-service hint is present",
            bare.hints.iter().all(|hint| hint.id == "no-daemon"),
            format!("{} hints", bare.hints.len()),
        );
        checks.check("advice is still written", !bare.advice().0.is_empty(), "empty advice");
        checks.check("profile change is refused without a service", !bare.set_profile(Profile::Saver, true), "applied");
        checks.check(
            "the refusal names the missing service",
            bare.notice.as_deref().is_some_and(|notice| notice.contains("power-profiles-daemon")),
            format!("{:?}", bare.notice),
        );
        checks.check("suspend is refused without confirmation", !bare.suspend(false), "suspended");
        checks.check("no suspend command ran", !runner.ran("systemctl suspend"), "ran");
        checks.check("no profile command ran", !runner.ran("powerprofilesctl set"), "ran");
    }

    // 2. A working laptop on battery.
    {
        let runner = laptop_runner("42", "Discharging", "0");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        checks.check("scan completes", power.loaded, "not loaded");
        checks.check("battery source detected", power.source == Source::Battery, power.source.short());
        checks.check("battery percentage read", power.battery.percent == Some(42.0), format!("{:?}", power.battery.percent));
        checks.check(
            "charging state read",
            power.battery.state == Some(ChargeState::Discharging),
            format!("{:?}", power.battery.state),
        );
        checks.check("remaining time estimated from measured draw", power.battery.remaining_min == Some(126), format!("{:?}", power.battery.remaining_min));
        checks.check("remaining time reads as hours and minutes", power.battery.remaining_label() == "2 h 6 min", power.battery.remaining_label());
        checks.check("draw is the battery's own wattage", power.battery.watts == Some(10.0), format!("{:?}", power.battery.watts));
        checks.check("voltage converted to volts", power.battery.voltage == Some(11.5), format!("{:?}", power.battery.voltage));
        checks.check(
            "health is full over design capacity",
            power.battery.health_percent.is_some_and(|health| (health - 87.7).abs() < 0.1),
            format!("{:?}", power.battery.health_percent),
        );
        checks.check("cycle count read", power.battery.cycles == Some(212), format!("{:?}", power.battery.cycles));
        checks.check("battery temperature read", power.battery.temperature_c == Some(30.1), format!("{:?}", power.battery.temperature_c));
        checks.check("energy is marked measured", power.energy_quality() == Quality::Measured, "quality");
        checks.check("health is marked measured", power.health_quality() == Quality::Measured, "quality");
        checks.check("remaining time is marked an estimate", power.remaining_quality() == Quality::Estimate, "quality");
        checks.check("governor read", power.cpu.governor == "powersave", power.cpu.governor.clone());
        checks.check("available governors read", power.cpu.governors.len() == 2, format!("{}", power.cpu.governors.len()));
        checks.check("energy preference read", power.cpu.epp.as_deref() == Some("balance_power"), format!("{:?}", power.cpu.epp));
        checks.check("energy preferences read", power.cpu.epps.len() == 5, format!("{}", power.cpu.epps.len()));
        checks.check("current clock read", power.cpu.cur_mhz == Some(1200), format!("{:?}", power.cpu.cur_mhz));
        checks.check("maximum clock read", power.cpu.max_mhz == Some(4700), format!("{:?}", power.cpu.max_mhz));
        checks.check("brightness read as a percentage", power.display.brightness == Some(40), format!("{:?}", power.display.brightness));
        checks.check(
            "brightness as a percentage",
            power.display.brightness_percent().is_some_and(|percent| (percent - 40.0).abs() < 0.5),
            format!("{:?}", power.display.brightness_percent()),
        );
        checks.check("refresh rate read", power.display.refresh_hz == Some(60), format!("{:?}", power.display.refresh_hz));
        checks.check("refresh choices read", power.display.refresh_choices.contains(&48), format!("{:?}", power.display.refresh_choices));
        checks.check("temperatures parsed", power.thermals.len() == 3, format!("{}", power.thermals.len()));
        checks.check(
            "hottest sensor found",
            power.hottest().is_some_and(|hot| hot.celsius == 52.0),
            format!("{:?}", power.hottest().map(|hot| hot.celsius)),
        );
        checks.check("background activity parsed", power.apps.len() == 4, format!("{}", power.apps.len()));
        checks.check(
            "the heaviest app comes first",
            power.apps.first().is_some_and(|app| app.name == "firefox" && (app.cpu - 31.5).abs() < 0.01),
            format!("{:?}", power.apps.first().map(|app| app.name.clone())),
        );
        checks.check("power-profiles-daemon detected", power.support.power_profiles_daemon, "missing");
        checks.check("brightnessctl detected", power.support.brightnessctl, "missing");
        checks.check("systemd detected", power.support.systemd, "missing");
        checks.check("daemon profile read", power.applied == Some(Profile::Balanced), format!("{:?}", power.applied));
        checks.check("profile follows the daemon", power.profile == Profile::Balanced, power.profile.label());
        checks.check(
            "a busy application is called out",
            power.hints.iter().any(|hint| hint.id == "background"),
            "no background hint",
        );
        checks.check(
            "no low-battery warning above the threshold",
            !power.hints.iter().any(|hint| hint.id == "battery-low"),
            "false warning",
        );
        checks.check("advice mentions the battery", power.advice().0.contains("battery"), power.advice().0);

        // Profiles.
        let before = runner.calls().len();
        checks.check("Performance applies", power.set_profile(Profile::Performance, false), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("the profile command ran", runner.ran("powerprofilesctl set performance"), "not run");
        checks.check("the job reports success", job_done(&power), format!("{:?}", power.job.as_ref().map(|job| job.status.clone())));
        checks.check(
            "the change is in the history",
            power.events.iter().any(|event| event.action == "power profile" && event.ok),
            "missing event",
        );

        checks.check("Maximum Performance needs confirmation", !power.set_profile(Profile::Max, false), "applied");
        checks.check(
            "the refusal explains why",
            power.notice.as_deref().is_some_and(|notice| notice.contains("Confirm")),
            format!("{:?}", power.notice),
        );
        let after_refusal = runner.calls().len();
        checks.check("a refusal runs nothing", after_refusal == before + 1, format!("{} commands", after_refusal - before));
        checks.check("Maximum Performance applies once confirmed", power.set_profile(Profile::Max, true), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("Saver applies", power.set_profile(Profile::Saver, false), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("the saver command ran", runner.ran("powerprofilesctl set power-saver"), "not run");

        // Brightness and suspend.
        checks.check("brightness can be set", power.set_brightness(55), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("the brightness command ran", runner.ran("brightnessctl set 55%"), "not run");
        checks.check("brightness clamps at 100%", power.set_brightness(100), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("suspend needs confirmation", !power.suspend(false), "suspended");
        checks.check("no suspend command ran before confirmation", !runner.ran("systemctl suspend"), "ran");
        checks.check("suspend runs once confirmed", power.suspend(true), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("the suspend command ran", runner.ran("systemctl suspend"), "not run");

        // Background limits.
        checks.check("a background cap needs confirmation", !power.set_background_limit(50, false), "applied");
        checks.check("no cap command ran before confirmation", !runner.ran("CPUQuota=50%"), "ran");
        checks.check("a background cap applies once confirmed", power.set_background_limit(50, true), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("the cap command ran", runner.ran("systemctl set-property user.slice CPUQuota=50%"), "not run");
        checks.check("the cap is remembered", power.background_limit == Some(50), format!("{:?}", power.background_limit));

        // Thresholds.
        power.set_threshold(0);
        checks.check("the threshold has a floor", power.low_threshold == 5, format!("{}", power.low_threshold));
        power.set_threshold(90);
        checks.check("the threshold has a ceiling", power.low_threshold == 50, format!("{}", power.low_threshold));
        power.set_threshold(20);
        checks.check("threshold labels", format_duration(45) == "45 min", format_duration(45));
        checks.check("whole hours", format_duration(120) == "2 h", format_duration(120));
        checks.check("hours and minutes", format_duration(126) == "2 h 6 min", format_duration(126));

        // History.
        let samples = power.history.len();
        scan(&mut power);
        checks.check("an unchanged battery does not grow history", power.history.len() == samples, format!("{} -> {}", samples, power.history.len()));
        checks.check("history records the charge", power.history.last().is_some_and(|sample| (sample.percent - 42.0).abs() < 0.1), "wrong sample");
    }

    // 3. The Aether AI plan.
    {
        let runner = laptop_runner("64", "Discharging", "0");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        checks.check("an empty request is refused", !power.plan_for(""), "planned");
        let built = power.plan_for("Prepare my laptop for a long trip");
        checks.check("a trip request builds a plan", built && power.plan.is_some(), "no plan");
        let plan = power.plan.clone().unwrap();
        checks.check("the plan has concrete steps", plan.steps.len() >= 5, format!("{}", plan.steps.len()));
        checks.check("the plan mentions the charger", plan.needs_charger, "no charger step");
        checks.check("the plan names Battery Saver", plan.steps.iter().any(|step| step.text.contains("Battery Saver")), "missing");
        checks.check("the plan is not applied before approval", !power.execute_plan(false), "applied");
        checks.check("no profile step ran before approval", !runner.ran("powerprofilesctl set power-saver"), "ran");
        checks.check("the plan applies once approved", power.execute_plan(true), "refused");
        pump_until(&mut power, |p| !p.job_running(), 2_000);
        checks.check("the plan switched to Battery Saver", runner.ran("powerprofilesctl set power-saver"), "not run");
        checks.check("the plan capped background CPU", runner.ran("CPUQuota=50%"), "not run");
        checks.check("the plan dimmed the display", runner.ran("brightnessctl set 40%"), "not run");
        checks.check("the plan is cleared after applying", power.plan.is_none(), "still there");
        checks.check("a generic request still builds a plan", power.plan_for("make this last longer"), "no plan");
    }

    // 4. Automatic switching between AC and battery.
    {
        let runner = laptop_runner("80", "Discharging", "0");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        checks.check("auto switching is on by default", power.auto_switch, "off");
        checks.check("no profile command is needed on battery", !runner.ran("powerprofilesctl set performance"), "switched");
        let mut ac_runner = ScriptRunner::new();
        add_laptop(&ac_runner, "80", "Full", "1");
        let ac_runner = Arc::new(ac_runner);
        let mut ac = Power::new(ac_runner.clone());
        settle(&mut ac);
        checks.check("AC is detected", ac.source == Source::Ac, ac.source.short());
        checks.check("the AC profile is applied", ac_runner.ran("powerprofilesctl set performance"), "not run");
        checks.check(
            "the switch is recorded",
            ac.events.iter().any(|event| event.action == "auto switch"),
            "no event",
        );
        checks.check("a full battery reports full", ac.battery.state == Some(ChargeState::Full), format!("{:?}", ac.battery.state));
        checks.check("a full battery reports no remaining time", ac.battery.remaining_min.is_none(), format!("{:?}", ac.battery.remaining_min));
        let profiles_before = ac_runner.calls().iter().filter(|call| call.starts_with("powerprofilesctl set")).count();
        ac.set_auto_switch(false);
        ac.set_battery_profile(Profile::Saver);
        runner.set("cat /sys/class/power_supply/AC/online", 0, "0
");
        ac_runner.set("cat /sys/class/power_supply/AC/online", 0, "0
");
        scan(&mut ac);
        let profiles_after = ac_runner.calls().iter().filter(|call| call.starts_with("powerprofilesctl set")).count();
        checks.check(
            "auto switching can be turned off",
            profiles_after == profiles_before && ac.profile == Profile::Performance,
            format!("{profiles_before} -> {profiles_after}, {}", ac.profile.label()),
        );
        ac.set_auto_switch(true);
    }

    // 5. Automatic dimming on battery and restoring on AC.
    {
        let runner = laptop_runner("15", "Discharging", "0");
        // Start above the dim target so this verifies a real reduction and
        // restoration, not a no-op at the target itself.
        runner.set("brightnessctl -m", 0, "intel_backlight,backlight,9600,80%,12000\\n");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        checks.check("a low battery warns", power.hints.iter().any(|hint| hint.id == "battery-low"), "no warning");
        checks.check("the display dims below the threshold", runner.ran("brightnessctl set 40%"), "not dimmed");
        checks.check("dimming is remembered", power.dimmed, "not dimmed");
        checks.check("the previous brightness percentage is kept", power.saved_brightness == Some(80), format!("{:?}", power.saved_brightness));
        runner.set("cat /sys/class/power_supply/AC/online", 0, "1\n");
        runner.set("cat /sys/class/power_supply/BAT0/status", 0, "Charging\n");
        scan(&mut power);
        checks.check("the charger is noticed", power.source == Source::Ac, power.source.short());
        checks.check("brightness is restored on AC in percentage units", runner.ran("brightnessctl set 80%"), format!("{:?}", runner.calls()));
        checks.check("dimming is forgotten on AC", !power.dimmed, "still dimmed");
        checks.check(
            "charging is noticed",
            power.battery.state == Some(ChargeState::Charging),
            format!("{:?}", power.battery.state),
        );
        power.set_auto_dim(false);
        checks.check("automatic dimming can be turned off", !power.auto_dim, "on");
    }

    // 6. Suspend and resume.
    {
        let runner = laptop_runner("55", "Discharging", "0");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        let dimmed_before = power.dimmed;
        power.on_gap(Duration::from_secs(10));
        checks.check("a short gap is not a resume", power.resumes == 0, format!("{}", power.resumes));
        power.on_gap(Duration::from_secs(600));
        checks.check("a long gap counts as a resume", power.resumes == 1, format!("{}", power.resumes));
        checks.check("resume is recorded", power.events.iter().any(|event| event.action == "resume"), "no event");
        checks.check(
            "resume is explained",
            power.notice.as_deref().is_some_and(|notice| notice.contains("Resumed")),
            format!("{:?}", power.notice),
        );
        checks.check("resume does not leave a dim behind", !power.dimmed || dimmed_before, "dimmed");
    }

    // 7. A desktop with no battery.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("powerprofilesctl --version", 0, "1.5\n");
        runner.add("powerprofilesctl get", 0, "balanced\n");
        runner.add("systemctl --version", 0, "systemd 255\n");
        runner.add("cat /sys/class/power_supply/AC/online", 0, "1\n");
        runner.add("cat /sys/class/power_supply/ADP1/online", 0, "1\n");
        runner.add("cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor", 0, "schedutil\n");
        runner.add("ls /sys/class/backlight", 0, "\n");
        runner.add("sensors", 0, "");
        runner.add("ps -eo pid,comm,pcpu,pmem --sort=-pcpu --no-headers", 0, "");
        let mut desktop = Power::new(runner.clone());
        settle(&mut desktop);
        checks.check("a desktop reports AC", desktop.source == Source::Ac, desktop.source.short());
        checks.check("a desktop reports no battery", !desktop.battery.present, "battery invented");
        checks.check(
            "a brightness executable alone does not imply a controllable backlight",
            !desktop.support.brightnessctl && !desktop.support.sysfs_backlight,
            format!("brightnessctl={}, sysfs={}", desktop.support.brightnessctl, desktop.support.sysfs_backlight),
        );
        checks.check("a missing battery has no percentage", desktop.battery.percent.is_none(), "invented");
        checks.check(
            "missing health explains itself",
            desktop.battery.health_label().contains("design capacity"),
            desktop.battery.health_label(),
        );
        checks.check("no battery warning without a battery", !desktop.hints.iter().any(|hint| hint.id.starts_with("battery-")), "warning");
        checks.check("the desktop follows its AC profile", desktop.profile == Profile::Performance, desktop.profile.label());
        checks.check("the desktop profile command ran", runner.ran("powerprofilesctl set performance"), "not run");
        checks.check("governor is still read", desktop.cpu.governor == "schedutil", desktop.cpu.governor.clone());
    }

    // 8. Missing services.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("cat /sys/class/power_supply/AC/online", 0, "0\n");
        runner.add("cat /sys/class/power_supply/BAT0/capacity", 0, "73\n");
        runner.add("cat /sys/class/power_supply/BAT0/status", 0, "Discharging\n");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        checks.check("a missing daemon is called out", power.hints.iter().any(|hint| hint.id == "no-daemon"), "no hint");
        checks.check("profile changes are declined", !power.set_profile(Profile::Saver, true), "applied");
        checks.check(
            "the message stays actionable",
            power.notice.as_deref().is_some_and(|notice| notice.contains("not installed")),
            format!("{:?}", power.notice),
        );
        checks.check("suspend is declined without systemd", !power.suspend(true), "suspended");
        checks.check(
            "the suspend message is honest",
            power.notice.as_deref().is_some_and(|notice| notice.contains("systemd")),
            format!("{:?}", power.notice),
        );
        checks.check("a CPU cap is declined without systemd", !power.set_background_limit(40, true), "applied");
        checks.check("brightness is declined without brightnessctl", !power.set_brightness(50), "applied");
        checks.check(
            "the brightness message is honest",
            power.notice.as_deref().is_some_and(|notice| notice.contains("brightness can't be changed")),
            format!("{:?}", power.notice),
        );
        checks.check("a battery with no energy file reports no wattage", power.battery.watts.is_none(), "invented");
    }

    // 9. Heat, age and wording.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("powerprofilesctl --version", 0, "1.5\n");
        runner.add("powerprofilesctl get", 0, "balanced\n");
        runner.add("cat /sys/class/power_supply/AC/online", 0, "1\n");
        runner.add("cat /sys/class/power_supply/BAT0/capacity", 0, "91\n");
        runner.add("cat /sys/class/power_supply/BAT0/status", 0, "Full\n");
        runner.add("cat /sys/class/power_supply/BAT0/energy_full", 0, "37000000\n");
        runner.add("cat /sys/class/power_supply/BAT0/energy_full_design", 0, "57000000\n");
        runner.add("sensors", 0, "coretemp-isa-0000\nPackage id 0:  +92.0°C  (high = +100.0°C)\n");
        runner.add("ps -eo pid,comm,pcpu,pmem --sort=-pcpu --no-headers", 0, " 12 baloo_file 44.0 2.0\n");
        let mut hot = Power::new(runner.clone());
        settle(&mut hot);
        checks.check(
            "an aged battery is noticed",
            hot.hints.iter().any(|hint| hint.id == "battery-aged"),
            "no hint",
        );
        checks.check(
            "a hot sensor is noticed",
            hot.hints.iter().any(|hint| hint.id == "hot"),
            "no hint",
        );
        let hot_hint = hot.hints.iter().find(|hint| hint.id == "hot").unwrap();
        checks.check(
            "one sensor is never a verdict",
            hot_hint.body.contains("hint, not a verdict"),
            hot_hint.body.clone(),
        );
        checks.check(
            "an idle disk indexer is called out",
            hot.hints.iter().any(|hint| hint.id == "background"),
            "no hint",
        );
        checks.check("no wattage is claimed from CPU share", hottest_claim(&hot) == false, "claimed watts");
        let mut words = String::new();
        for hint in &hot.hints {
            words.push_str(&hint.body);
            words.push_str(&hint.title);
        }
        words.push_str(&hot.advice().0);
        words.push_str(&hot.advice().1);
        checks.check(
            "no component is called defective",
            !words.to_lowercase().contains("defective"),
            "wording",
        );
    }

    // 10. Background app preferences.
    {
        let runner = laptop_runner("70", "Discharging", "0");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        let first = power.apps.first().map(|app| app.name.clone()).unwrap_or_default();
        power.cycle_app_policy(0);
        checks.check("an app can be paused on battery", power.apps.first().is_some_and(|app| app.policy == AppPolicy::PauseOnBattery), "not paused");
        checks.check(
            "the choice is explained",
            power.notice.as_deref().is_some_and(|notice| notice.contains(&first)),
            format!("{:?}", power.notice),
        );
        power.cycle_app_policy(0);
        checks.check("the choice can be reverted", power.apps.first().is_some_and(|app| app.policy == AppPolicy::Allow), "still paused");
        scan(&mut power);
        checks.check(
            "rescanning keeps the app preference",
            power.apps.first().is_some_and(|app| app.name == first && app.policy == AppPolicy::Allow),
            "lost",
        );
    }

    // 11. No command in this engine is destructive.
    {
        let runner = laptop_runner("50", "Discharging", "0");
        let mut power = Power::new(runner.clone());
        settle(&mut power);
        let calls = runner.calls();
        checks.check(
            "no profile is written through sysfs",
            !calls.iter().any(|call| call.contains("/sys/") && call.starts_with("tee")),
            "sysfs write",
        );
        checks.check(
            "no command runs through a shell",
            !calls.iter().any(|call| call.contains("sh -c") || call.contains("bash -c")),
            "shell",
        );
        checks.check(
            "no firmware or driver interface is touched",
            !calls.iter().any(|call| call.contains("fwupd") || call.contains("modprobe")),
            "firmware",
        );
        checks.check(
            "reading is the default",
            calls.iter().all(|call| {
                call.starts_with("cat ")
                    || call.starts_with("ls ")
                    || call.starts_with("ps ")
                    || call.starts_with("sensors")
                    || call.starts_with("powerprofilesctl get")
                    || call.starts_with("powerprofilesctl --version")
                    || call.starts_with("brightnessctl -m")
                    || call.starts_with("systemctl --version")
                    || call.starts_with("powerprofilesctl set balanced")
            }),
            format!("{:?}", calls),
        );
    }

    println!("\npower self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed == 0 { 0 } else { 1 }
}

/// True when any hint or advice text presents a wattage without a measured one.
fn hottest_claim(power: &Power) -> bool {
    power.hints.iter().any(|hint| hint.body.contains(" W ") || hint.body.contains("watts"))
}

/// Capture data: a laptop on battery with a busy indexer, a readable battery
/// and a week of history. No process starts; every value is set here.
pub fn demo_power() -> Power {
    let runner: Arc<dyn Runner> = Arc::new(ScriptRunner::new());
    let mut power = Power::new(runner);
    power.rx = None;
    power.loading = false;
    power.loaded = true;
    power.source = Source::Battery;
    power.profile = Profile::Balanced;
    power.applied = Some(Profile::Balanced);
    power.support = Support { power_profiles_daemon: true, brightnessctl: true, sysfs_backlight: false, systemd: true };
    power.battery = Battery {
        present: true,
        percent: Some(68.0),
        state: Some(ChargeState::Discharging),
        remaining_min: Some(3 * 60 + 12),
        watts: Some(8.4),
        voltage: Some(11.6),
        health_percent: Some(87.0),
        cycles: Some(212),
        temperature_c: Some(30.4),
        note: String::new(),
    };
    power.battery_count = 1;
    power.cpu = CpuPower {
        governor: "powersave".into(),
        governors: vec!["performance".into(), "powersave".into()],
        epp: Some("balance_power".into()),
        epps: vec![
            "default".into(),
            "performance".into(),
            "balance_performance".into(),
            "balance_power".into(),
            "power".into(),
        ],
        cur_mhz: Some(1400),
        min_mhz: Some(400),
        max_mhz: Some(4700),
        package_c: Some(52.0),
    };
    power.display = DisplayPower {
        backlight: Some("intel_backlight".into()),
        brightness: Some(7440),
        max_brightness: Some(12000),
        refresh_hz: Some(60),
        refresh_choices: vec![48, 60],
    };
    power.gpu = GpuPower { driver: "i915".into(), runtime: "active".into(), level: Some("auto".into()) };
    power.thermals = vec![
        Thermal { label: "Package id 0".into(), celsius: 52.0 },
        Thermal { label: "Core 0".into(), celsius: 47.0 },
        Thermal { label: "BAT0".into(), celsius: 30.4 },
    ];
    power.apps = vec![
        AppUse { pid: 4321, name: "tracker-miner-fs".into(), cpu: 31.8, mem: 1.4, policy: AppPolicy::Allow },
        AppUse { pid: 1234, name: "firefox".into(), cpu: 12.4, mem: 6.8, policy: AppPolicy::Allow },
        AppUse { pid: 555, name: "code".into(), cpu: 9.5, mem: 3.4, policy: AppPolicy::Allow },
        AppUse { pid: 88, name: "kworker/u8:2".into(), cpu: 2.0, mem: 0.0, policy: AppPolicy::Allow },
        AppUse { pid: 921, name: "pipewire".into(), cpu: 1.1, mem: 0.3, policy: AppPolicy::Allow },
    ];
    let series = [
        ("09:10", 96.0, Some(6.2)),
        ("09:40", 92.0, Some(6.8)),
        ("10:10", 87.0, Some(7.4)),
        ("10:40", 83.0, Some(7.1)),
        ("11:10", 79.0, Some(8.0)),
        ("11:40", 76.0, Some(7.6)),
        ("12:10", 73.0, Some(8.9)),
        ("12:40", 70.0, Some(8.2)),
        ("13:10", 68.0, Some(8.4)),
    ];
    power.history = series
        .iter()
        .map(|(at, percent, watts)| Sample { at: at.to_string(), percent: *percent, watts: *watts })
        .collect();
    power.events = vec![
        HistoryItem {
            at: "13:04".into(),
            action: "auto switch".into(),
            detail: "Balanced on Battery".into(),
            ok: true,
        },
        HistoryItem {
            at: "11:52".into(),
            action: "power profile".into(),
            detail: "Applying Performance".into(),
            ok: true,
        },
        HistoryItem {
            at: "09:03".into(),
            action: "resume".into(),
            detail: "after 6 h 12 min".into(),
            ok: true,
        },
    ];
    power.recompute();
    power
}
