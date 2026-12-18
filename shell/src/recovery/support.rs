//! Scripted backends and the `--test-recovery` harness.
//!
//! Nothing here is used by a normal session. The capture path asks for
//! `demo_recovery`, and `--test-recovery` drives the real state machine against
//! a scripted runner so backup, update and restore paths can be tested on any
//! host without a Btrfs filesystem, a network drive or a package manager.

use super::*;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone)]
struct Reply {
    command: String,
    code: i32,
    stdout: String,
    stream: Option<(Vec<String>, u64)>,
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
            stream: None,
        });
    }

    pub fn add_stream(&self, command: &str, code: i32, lines: &[&str], delay_ms: u64) {
        self.replies.lock().unwrap().push(Reply {
            command: command.to_string(),
            code,
            stdout: String::new(),
            stream: Some((lines.iter().map(|l| l.to_string()).collect(), delay_ms)),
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
        cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let command = key(program, args);
        self.calls.lock().unwrap().push(command.clone());
        let Some(reply) = self.reply(&command) else {
            return Err(format!("no scripted stream for {command}"));
        };
        match reply.stream {
            Some((lines, delay)) => {
                for line in lines {
                    if cancel.load(Ordering::Relaxed) {
                        return Ok(130);
                    }
                    on_line(&line);
                    if delay > 0 {
                        std::thread::sleep(Duration::from_millis(delay));
                    }
                }
                Ok(reply.code)
            }
            None => {
                for line in reply.stdout.lines() {
                    if cancel.load(Ordering::Relaxed) {
                        return Ok(130);
                    }
                    on_line(line);
                }
                Ok(reply.code)
            }
        }
    }
}

/// Deadline for a scripted job to finish. The worker sleeps in the scripted
/// replies and the host may be loaded, so a fixed 2 s wall clock failed the
/// whole self-test under I/O pressure. This is a fail cap, not a target: a job
/// that never finishes still fails, because `pump_until` returns the condition
/// when the deadline is reached.
const WAIT_MS: u64 = 20_000;

fn pump(recovery: &mut Recovery, millis: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        recovery.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn pump_until(recovery: &mut Recovery, cond: impl Fn(&Recovery) -> bool, millis: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(millis) {
        recovery.poll();
        if cond(recovery) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    cond(recovery)
}

fn job_finished(recovery: &Recovery) -> bool {
    recovery.job.as_ref().is_some_and(|job| job.finished())
}

fn job_done(recovery: &Recovery) -> bool {
    recovery.job.as_ref().is_some_and(|job| job.status == JobStatus::Done)
}

/// Calls recorded after `before`. A finished job reloads the truth on a worker,
/// so counting every call would race with that read-only refresh; what matters
/// is that a refused or read-only action issued no command of its own.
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
            println!("PASS  recovery :: {name}");
        } else {
            self.failed += 1;
            println!("FAIL  recovery :: {name} ({})", detail.into());
        }
    }
}

/// `--test-recovery`: exercises the real state machine against scripted tools.
/// Returns a process exit code.
pub fn self_test() -> i32 {
    // Unique per run, not per process: a recycled PID or a second gate run must
    // never share this directory. Cleanup still happens at the end.
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = std::env::temp_dir().join(format!("aether-recovery-test-{}-{unique}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::create_dir_all(&base);
    let key_path = base.join("backup.key");
    let _ = std::fs::write(&key_path, "test-only key material\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&key_path, std::fs::Permissions::from_mode(0o600));
    }
    std::env::set_var("AETHER_BACKUP_KEY_FILE", &key_path);
    std::env::set_var("AETHER_RECOVERY_TARGETS", base.join("targets.tsv"));
    std::env::set_var("AETHER_RECOVERY_HISTORY", base.join("history.tsv"));
    std::env::set_var("AETHER_RESTORE_DIR", base.join("restore"));
    std::env::set_var("HOME", base.join("home"));

    let mut checks = Checker { passed: 0, failed: 0 };

    // 1. A host with no recovery tools at all.
    {
        let runner = Arc::new(ScriptRunner::new());
        let mut bare = Recovery::new(runner.clone());
        checks.check("no snapshot host detected", bare.host == SnapshotHost::None, bare.host.label());
        checks.check("no update source detected", bare.updater == UpdateHost::None, bare.updater.label());
        checks.check("restic absence reported", !bare.restic, "reported restic");
        checks.check("snapshot creation refused", !bare.create_snapshot("Manual"), "created a snapshot");
        checks.check("restore refused without a host", !bare.restore_snapshot("1", true), "restored");
        checks.check("filesystem check refused honestly", !bare.check_filesystem(), "started a check");
        checks.check("repair never automatic", !bare.repair_filesystem(true), "repaired");
        checks.check("rescue tool absent on bare host", !bare.rescue_tool, "reported rescue tool");
        checks.check(
            "no destructive command was run",
            !runner.ran("mkfs") && !runner.ran("wipefs") && !runner.ran("rm "),
            "destructive call",
        );
    }

    // 2. A Btrfs + snapper + APT host with one configured backup drive.
    let runner = Arc::new(ScriptRunner::new());
    runner.add("snapper --version", 0, "snapper 0.10.4\n");
    runner.add("grub-mkconfig --version", 0, "grub-mkconfig (GRUB) 2.12\n");
    runner.add("apt-get --version", 0, "apt 2.7.14\n");
    runner.add("restic version", 0, "restic 0.17.0\n");
    runner.add("ls /boot/aether-recovery.img", 0, "/boot/aether-recovery.img\n");
    runner.add("ls /usr/bin/aether-rescue", 0, "/usr/bin/aether-rescue\n");
    runner.add("ls -1 /mnt/backup", 0, "lost+found\nhosts\n");
    runner.add("df -B1 --output=size,avail /mnt/backup", 0, "1B-blocks Avail\n2000000000000 1500000000000\n");
    runner.add("df -B1 --output=size,avail /", 0, "1B-blocks Avail\n100000000000 42000000000\n");
    runner.add(
        "snapper -c root list --columns number,date,description",
        0,
        "Nr  Date                 Description\n\
         12 2026-12-01 10:00:00 pre-update linux\n\
         11 2026-11-24 09:30:00 Manual before driver\n\
         9  2026-11-10 08:00:00 auto daily\n",
    );
    runner.add(
        "apt-get -s upgrade",
        0,
        "Inst pkg-a [1.0] (1.1 Debian:stable [amd64])\n\
         Inst pkg-b [2.0] (2.1 Debian:security [amd64])\n",
    );
    runner.add("snapper -c root create --description Before update", 0, "created snapshot 13\n");
    runner.add("snapper -c root create --description Aether pre-update *", 0, "created snapshot 14\n");
    runner.add("snapper -c root rollback 12", 0, "rollback prepared\n");
    runner.add("snapper -c root delete 9", 0, "deleted\n");
    let key = key_path.to_string_lossy().to_string();
    runner.add(&format!("restic -r /mnt/backup --password-file {key} init"), 0, "created restic repository\n");
    runner.add_stream(
        &format!("restic -r /mnt/backup --password-file {key} backup*"),
        0,
        &[
            "{\"message_type\":\"status\",\"percent_done\":0.12}",
            "{\"message_type\":\"status\",\"percent_done\":0.58}",
            "{\"message_type\":\"status\",\"percent_done\":1.0}",
            "{\"message_type\":\"summary\",\"files_new\":42}",
        ],
        10,
    );
    runner.add_stream(
        &format!("restic -r /mnt/backup --password-file {key} check --read-data-subset=2%"),
        0,
        &["checking repository", "no errors were found"],
        5,
    );
    runner.add_stream(
        &format!("restic -r /mnt/backup --password-file {key} restore latest*"),
        0,
        &["restoring Documents", "restoring Pictures", "restore complete"],
        5,
    );
    runner.add("apt-get -s install --only-upgrade pkg-a pkg-b", 0, "0 upgraded, 0 newly installed.\n");
    runner.add_stream(
        "apt-get -y install --only-upgrade pkg-a pkg-b",
        0,
        &["Reading package lists...", "Unpacking pkg-a (1.1)", "Setting up pkg-a (1.1)", "42%"],
        10,
    );
    runner.add_stream("systemctl reboot --boot-loader-entry=aether-recovery", 0, &["reboot scheduled"], 5);
    runner.add_stream("btrfs scrub start -Bd /", 0, &["scrub started", "scrub finished, no errors"], 5);
    runner.add_stream("grub-mkconfig -o /boot/grub/grub.cfg", 0, &["Generating grub configuration file", "done"], 5);
    runner.add("tail -n 60 /var/log/aether-recovery.log", 1, "");

    let mut recovery = Recovery::new(runner.clone());
    checks.check("snapper detected", recovery.host == SnapshotHost::Snapper, recovery.host.label());
    checks.check("grub detected", recovery.grub, "no grub");
    checks.check("APT detected", recovery.updater == UpdateHost::Apt, recovery.updater.label());
    checks.check("restic detected", recovery.restic, "no restic");
    checks.check("encrypted key available", recovery.key_present, recovery.key_note.clone());
    checks.check("recovery environment entry found", recovery.recovery_entry, "entry not found");
    checks.check("rescue tool found", recovery.rescue_tool, "rescue tool not found");
    pump_until(&mut recovery, |r| r.loaded && !r.updates.is_empty(), WAIT_MS);
    checks.check("snapshots listed", recovery.snapshots.len() == 3, format!("{}", recovery.snapshots.len()));
    checks.check(
        "pre-update point marked automatic",
        recovery.snapshots.first().is_some_and(|s| s.automatic && s.label.contains("pre-update")),
        "not automatic",
    );
    checks.check(
        "manual point stays manual",
        recovery.snapshots.iter().any(|s| s.id == "11" && !s.automatic),
        "manual flagged automatic",
    );
    checks.check("available storage measured", recovery.storage.measured && recovery.storage.free > 0, recovery.storage_line());
    checks.check("storage reads in GB", recovery.storage_line().contains("GB"), recovery.storage_line());
    checks.check("updates listed", recovery.updates.len() == 2, format!("{}", recovery.updates.len()));
    checks.check(
        "update versions parsed",
        recovery.updates.iter().any(|u| u.id == "pkg-a" && u.from == "1.0" && u.to == "1.1"),
        format!("{:?}", recovery.updates.iter().map(|u| (&u.id, &u.from, &u.to)).collect::<Vec<_>>()),
    );
    checks.check("update notes are honest", recovery.updates.iter().all(|u| u.notes.contains("changelog") || u.notes.contains("signature")), "no note");

    // 3. Targets.
    checks.check("external drive added", recovery.add_target("Backup drive", "/mnt/backup", TargetKind::External), recovery.notice.clone().unwrap_or_default());
    checks.check("target is mounted", recovery.targets.first().is_some_and(|t| t.mounted), "not mounted");
    checks.check("target free space read", recovery.targets.first().is_some_and(|t| t.free > 0), "no free space");
    checks.check("duplicate location refused", !recovery.add_target("Again", "/mnt/backup", TargetKind::External), "accepted duplicate");
    checks.check("missing location refused", !recovery.add_target("Nowhere", "/mnt/missing", TargetKind::Folder), "accepted missing");
    let target_id = recovery.targets.first().map(|t| t.id.clone()).unwrap_or_default();
    let calls_before_remove = runner.calls().len();
    let removed = recovery.targets.first().map(|t| t.id.clone()).unwrap_or_default();
    checks.check("target id known", !target_id.is_empty(), "no target");
    // Keep the target for backups; removing is tested on a copy of the list below.

    // 4. Snapshots.
    checks.check("snapshot creation accepted", recovery.create_snapshot("Before update"), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("snapshot creation finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    checks.check("snapshot command used snapper", runner.ran("snapper -c root create --description Before update"), "no command");
    checks.check(
        "snapshot recorded in history",
        recovery.history.first().is_some_and(|h| h.ok && h.action == "recovery point"),
        recovery.history.first().map(|h| h.action.clone()).unwrap_or_default(),
    );
    recovery.clear_job();

    checks.check("restore without confirmation refused", !recovery.restore_snapshot("12", false), "restored");
    checks.check("refused restore ran nothing", !runner.ran("snapper -c root rollback 12"), "rollback ran");
    checks.check("restore accepted with confirmation", recovery.restore_snapshot("12", true), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("restore finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    checks.check("restore asks for a restart", recovery.pending_restart, "no restart pending");
    recovery.clear_job();

    checks.check("delete without confirmation refused", !recovery.delete_snapshot("9", false), "deleted");
    recovery.schedule.keep = 1;
    checks.check(
        "retention keeps manual points out",
        !recovery.retention_candidates().contains(&"11".to_string()),
        format!("{:?}", recovery.retention_candidates()),
    );
    checks.check(
        "retention lists old automatic point",
        recovery.retention_candidates().contains(&"9".to_string()),
        format!("{:?}", recovery.retention_candidates()),
    );
    checks.check("retention without confirmation refused", !recovery.apply_retention(false), "applied");
    checks.check("retention accepted with confirmation", recovery.apply_retention(true), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("retention finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    recovery.clear_job();

    // 5. Backups.
    checks.check("prepare without confirmation refused", !recovery.prepare_target(&target_id, false), "prepared");
    checks.check("prepare accepted", recovery.prepare_target(&target_id, true), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("encrypted repository prepared", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    recovery.clear_job();
    checks.check("backup starts", recovery.backup(&target_id), recovery.notice.clone().unwrap_or_default());
    let saw_progress = pump_until(&mut recovery, |r| r.job.as_ref().is_some_and(|j| j.progress > 0.0), WAIT_MS);
    checks.check("backup progress reported", saw_progress, "no progress");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("backup finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    checks.check(
        "backup recorded on the target",
        recovery.targets.first().is_some_and(|t| t.last_backup.is_some()),
        "no timestamp",
    );
    checks.check("backup used encryption", runner.ran("--password-file"), "no key argument");
    checks.check("backup excluded caches only", runner.calls().iter().any(|c| c.contains("--exclude **/.cache")), "no exclusions");
    checks.check(
        "documents were included",
        runner.calls().iter().any(|c| c.contains("Documents")),
        "documents missing",
    );
    recovery.clear_job();

    checks.check("verify starts", recovery.verify(&target_id), recovery.notice.clone().unwrap_or_default());
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("verify succeeded", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    checks.check(
        "target marked verified",
        recovery.targets.first().is_some_and(|t| t.verified.is_some()),
        "not verified",
    );
    recovery.clear_job();

    checks.check("file restore without confirmation refused", !recovery.restore_backup(&target_id, false), "restored");
    checks.check("file restore accepted", recovery.restore_backup(&target_id, true), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("file restore finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    checks.check("restore wrote to a separate folder", runner.ran("restore latest --target"), "no restore command");
    recovery.clear_job();

    // 6. Updates: recovery point, dependency check, install, rollback.
    let update_ids: Vec<String> = recovery.updates.iter().map(|u| u.id.clone()).collect();
    let calls_before_update = runner.calls().len();
    checks.check("updates start", recovery.install_updates(&update_ids), recovery.notice.clone().unwrap_or_default());
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("updates finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    let update_calls: Vec<String> = runner.calls().into_iter().skip(calls_before_update).collect();
    checks.check(
        "pre-update recovery point created",
        update_calls.iter().any(|c| c.contains("create --description Aether pre-update")),
        "no recovery point",
    );
    checks.check(
        "dependency check ran before install",
        update_calls.iter().position(|c| c.contains("-s install --only-upgrade")).unwrap_or(usize::MAX)
            < update_calls.iter().position(|c| c.contains("-y install --only-upgrade")).unwrap_or(0),
        "dependency check missing",
    );
    checks.check("update history recorded", recovery.history.first().is_some_and(|h| h.action == "update" && h.ok), recovery.history.first().map(|h| h.action.clone()).unwrap_or_default());
    checks.check("no forced restart", !runner.ran("systemctl reboot"), "rebooted");
    checks.check("APT update needs no restart", !recovery.pending_restart, "restart pending");
    recovery.clear_job();

    checks.check("rollback available from the pre-update point", recovery.can_rollback(), "no rollback");
    checks.check("rollback without confirmation refused", !recovery.rollback(false), "rolled back");
    checks.check("rollback accepted", recovery.rollback(true), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("rollback finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    recovery.clear_job();

    // 7. Recovery environment, checks and logs.
    checks.check("recovery restart without confirmation refused", !recovery.enter_recovery(false), "restarted");
    checks.check("recovery restart accepted", recovery.enter_recovery(true), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("recovery environment requested", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    checks.check("boot entry command used", runner.ran("systemctl reboot --boot-loader-entry=aether-recovery"), "no reboot command");
    recovery.clear_job();

    checks.check("filesystem check starts", recovery.check_filesystem(), recovery.notice.clone().unwrap_or_default());
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("filesystem check finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    recovery.clear_job();
    let calls_before_repair = runner.calls().len();
    checks.check("repair refuses to touch a mounted filesystem", !recovery.repair_filesystem(true), "repaired");
    let repair_calls = calls_since(&runner, calls_before_repair);
    checks.check(
        "refused repair ran no repair command",
        repair_calls.iter().all(|c| !c.contains("repair") && !c.contains("fsck")),
        format!("{repair_calls:?}"),
    );

    checks.check("boot rebuild without confirmation refused", !recovery.rebuild_bootloader(false), "rebuilt");
    checks.check("boot rebuild accepted", recovery.rebuild_bootloader(true), "refused");
    pump_until(&mut recovery, job_finished, WAIT_MS);
    checks.check("boot rebuild finished", job_done(&recovery), format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())));
    recovery.clear_job();

    // Reading a missing log is still a job: it must start, then report the
    // absence honestly instead of pretending a log was read.
    checks.check("missing recovery log reported", recovery.load_recovery_log(), recovery.notice.clone().unwrap_or_default());
    pump_until(&mut recovery, job_finished, 1_000);
    checks.check(
        "missing log has an honest message",
        recovery.job.as_ref().is_some_and(|j| matches!(&j.status, JobStatus::Failed(m) if m.contains("No recovery-environment log"))),
        format!("{:?}", recovery.job.as_ref().map(|j| j.status.clone())),
    );
    recovery.clear_job();

    // 8. Advice never acts. A worker from an earlier step can still log a
    // call, so wait until the call log stops moving before the baseline.
    let mut quiet = runner.calls().len();
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let now = runner.calls().len();
        if now == quiet {
            break;
        }
        quiet = now;
    }
    let status_before = recovery.operations();
    let calls_before_advice = runner.calls().len();
    let (headline, body) = recovery.advice();
    checks.check("advice explains status", !headline.is_empty() && !body.is_empty(), "empty advice");
    checks.check("advice is not destructive", !body.to_lowercase().contains("format"), body);
    let advice_calls = calls_since(&runner, calls_before_advice);
    checks.check(
        "advice ran no operation",
        recovery.operations() == status_before
            && advice_calls.iter().all(|c| !c.contains("restic") && !c.contains("snapper") && !c.contains("reboot")),
        format!("{advice_calls:?}"),
    );

    // 9. Selection honesty.
    checks.check("documents included by default", recovery.selection.documents_included(), "documents off");
    checks.check(
        "no exclusion targets documents",
        recovery.selection.excludes.iter().all(|e| !e.pattern.to_lowercase().contains("documents")),
        "documents excluded",
    );
    recovery.selection.set_enabled("Documents", false);
    checks.check("backup refuses without documents", !recovery.backup(&target_id), "backed up anyway");
    recovery.selection.set_enabled("Documents", true);

    // 10. Target removal does not delete backup files.
    let calls_before_target_removal = runner.calls().len();
    checks.check("target removed from the list", recovery.remove_target(&removed), "not removed");
    let removal_calls = calls_since(&runner, calls_before_target_removal);
    checks.check(
        "target removal ran no backup or delete",
        removal_calls.iter().all(|c| !c.contains("delete") && !c.contains("restic") && !c.contains("rollback")),
        format!("{removal_calls:?}"),
    );
    let _ = calls_before_remove;

    // 11. A failed update is reported, and nothing rolls back on its own.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("snapper --version", 0, "snapper 0.10.4\n");
        runner.add("apt-get --version", 0, "apt 2.7.14\n");
        runner.add("restic version", 0, "restic 0.17.0\n");
        runner.add("snapper -c root list --columns number,date,description", 0, "Nr Date Description\n12 2026-12-01 10:00:00 pre-update linux\n");
        runner.add("apt-get -s upgrade", 0, "Inst pkg-fail [1.0] (1.1 Debian:stable [amd64])\n");
        runner.add("snapper -c root create --description Aether pre-update *", 0, "created\n");
        runner.add("apt-get -s install --only-upgrade pkg-fail", 0, "resolved\n");
        runner.add_stream("apt-get -y install --only-upgrade pkg-fail", 1, &["Unpacking pkg-fail", "E: Sub-process /usr/bin/dpkg returned an error code (1)"], 5);
        runner.add("snapper -c root rollback 12", 0, "prepared\n");
        let mut failed = Recovery::new(runner.clone());
        pump_until(&mut failed, |r| r.loaded && !r.updates.is_empty(), WAIT_MS);
        checks.check("failed host lists the update", !failed.updates.is_empty(), "no update");
        checks.check("failed update starts", failed.install_updates(&[]), "refused");
        pump_until(&mut failed, job_finished, WAIT_MS);
        checks.check(
            "failed update reported",
            failed.job.as_ref().is_some_and(|j| matches!(j.status, JobStatus::Failed(_))),
            format!("{:?}", failed.job.as_ref().map(|j| j.status.clone())),
        );
        checks.check("failure kept on record", failed.last_update_failed.is_some(), "not recorded");
        checks.check("failed update in history", failed.history.first().is_some_and(|h| !h.ok), "not in history");
        checks.check("failure did not restart", !runner.ran("systemctl reboot"), "rebooted");
        checks.check("failure suggests the recovery point", failed.can_rollback(), "no rollback");
        checks.check("rollback after failure works", failed.rollback(true), "refused");
        pump_until(&mut failed, job_finished, WAIT_MS);
        checks.check("failure rollback finished", job_done(&failed), format!("{:?}", failed.job.as_ref().map(|j| j.status.clone())));
    }

    // 12. Interrupted backup.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("snapper --version", 0, "snapper 0.10.4\n");
        runner.add("apt-get --version", 0, "apt 2.7.14\n");
        runner.add("restic version", 0, "restic 0.17.0\n");
        runner.add("snapper -c root list --columns number,date,description", 0, "Nr Date Description\n");
        runner.add("apt-get -s upgrade", 0, "");
        runner.add("df -B1 --output=size,avail /", 0, "1B-blocks Avail\n1000 500\n");
        runner.add("ls -1 /mnt/slow", 0, "repo\n");
        runner.add("df -B1 --output=size,avail /mnt/slow", 0, "1B-blocks Avail\n9000 8000\n");
        runner.add("snapper -c root create --description *", 0, "created\n");
        let key = key_path.to_string_lossy().to_string();
        runner.add_stream(
            &format!("restic -r /mnt/slow --password-file {key} backup*"),
            0,
            &[
                "{\"percent_done\":0.05}",
                "{\"percent_done\":0.10}",
                "{\"percent_done\":0.15}",
                "{\"percent_done\":0.20}",
                "{\"percent_done\":0.25}",
                "{\"percent_done\":0.30}",
                "{\"percent_done\":0.35}",
                "{\"percent_done\":0.40}",
            ],
            120,
        );
        let mut slow = Recovery::new(runner.clone());
        pump_until(&mut slow, |r| r.loaded, 1_000);
        slow.add_target("Slow drive", "/mnt/slow", TargetKind::External);
        let id = slow.targets.iter().find(|t| t.label == "Slow drive").map(|t| t.id.clone()).unwrap_or_default();
        checks.check("slow backup starts", slow.backup(&id), slow.notice.clone().unwrap_or_default());
        pump(&mut slow, 60);
        slow.cancel_job();
        pump_until(&mut slow, job_finished, 3_000);
        checks.check(
            "interrupted backup is cancelled",
            slow.job.as_ref().is_some_and(|j| matches!(j.status, JobStatus::Cancelled | JobStatus::Failed(_))),
            format!("{:?}", slow.job.as_ref().map(|j| j.status.clone())),
        );
        checks.check(
            "cancelled backup is not counted as good",
            slow.history.first().is_some_and(|h| !h.ok),
            "recorded success",
        );
        checks.check(
            "cancelled backup left no timestamp",
            slow.targets.iter().find(|t| t.label == "Slow drive").is_some_and(|t| t.last_backup.is_none()),
            "timestamp set",
        );
    }

    // 13. Missing drive and missing key.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("snapper --version", 0, "snapper 0.10.4\n");
        runner.add("apt-get --version", 0, "apt 2.7.14\n");
        runner.add("restic version", 0, "restic 0.17.0\n");
        runner.add("snapper -c root list --columns number,date,description", 0, "Nr Date Description\n");
        runner.add("apt-get -s upgrade", 0, "");
        runner.add("df -B1 --output=size,avail /", 0, "1B-blocks Avail\n1000 500\n");
        let mut missing = Recovery::new(runner.clone());
        pump_until(&mut missing, |r| r.loaded, 1_000);
        missing.targets.push(BackupTarget {
            id: "external-missing".into(),
            label: "Removed drive".into(),
            path: PathBuf::from("/mnt/gone"),
            kind: TargetKind::External,
            mounted: false,
            encrypted: true,
            total: 0,
            free: 0,
            last_backup: None,
            verified: None,
        });
        checks.check(
            "missing drive reported",
            !missing.targets.iter().find(|t| t.id == "external-missing").is_some_and(|t| t.mounted),
            "reported mounted",
        );
        checks.check("backup to missing drive refused", !missing.backup("external-missing"), "accepted");
        checks.check(
            "missing drive message names the drive",
            missing.notice.as_deref().is_some_and(|n| n.contains("not connected") || n.contains("not available")),
            missing.notice.clone().unwrap_or_default(),
        );
        std::env::set_var("AETHER_BACKUP_KEY_FILE", base.join("absent.key"));
        missing.refresh();
        checks.check("missing key reported", !missing.key_present, "key reported present");
        checks.check("backup without key refused", !missing.backup("external-missing"), "accepted");
        std::env::set_var("AETHER_BACKUP_KEY_FILE", &key_path);
    }

    // 14. Verify failure on a corrupted repository.
    {
        let runner = Arc::new(ScriptRunner::new());
        runner.add("snapper --version", 0, "snapper 0.10.4\n");
        runner.add("apt-get --version", 0, "apt 2.7.14\n");
        runner.add("restic version", 0, "restic 0.17.0\n");
        runner.add("snapper -c root list --columns number,date,description", 0, "Nr Date Description\n");
        runner.add("apt-get -s upgrade", 0, "");
        runner.add("df -B1 --output=size,avail /", 0, "1B-blocks Avail\n1000 500\n");
        runner.add("ls -1 /mnt/corrupt", 0, "repo\n");
        runner.add("df -B1 --output=size,avail /mnt/corrupt", 0, "1B-blocks Avail\n9000 8000\n");
        let key = key_path.to_string_lossy().to_string();
        runner.add_stream(
            &format!("restic -r /mnt/corrupt --password-file {key} check --read-data-subset=2%"),
            1,
            &["checking repository", "Load(<data/ab12>): invalid data returned"],
            5,
        );
        let mut corrupt = Recovery::new(runner.clone());
        pump_until(&mut corrupt, |r| r.loaded, 1_000);
        corrupt.add_target("Corrupt drive", "/mnt/corrupt", TargetKind::External);
        let id = corrupt.targets.iter().find(|t| t.label == "Corrupt drive").map(|t| t.id.clone()).unwrap_or_default();
        checks.check("corrupt verify starts", corrupt.verify(&id), corrupt.notice.clone().unwrap_or_default());
        pump_until(&mut corrupt, job_finished, WAIT_MS);
        checks.check(
            "corrupt backup verification fails",
            corrupt.job.as_ref().is_some_and(|j| matches!(j.status, JobStatus::Failed(_))),
            format!("{:?}", corrupt.job.as_ref().map(|j| j.status.clone())),
        );
        checks.check(
            "failed verification is not marked verified",
            corrupt.targets.iter().find(|t| t.label == "Corrupt drive").is_some_and(|t| t.verified.is_none()),
            "marked verified",
        );
        checks.check("verify failure in history", corrupt.history.first().is_some_and(|h| !h.ok), "not in history");
    }

    // 15. Nothing anywhere in this run formatted a disk or deleted a backup.
    let all_calls = runner.calls();
    checks.check(
        "no destructive command in the whole run",
        all_calls.iter().all(|c| {
            let lower = c.to_lowercase();
            !lower.contains("mkfs") && !lower.contains("wipefs") && !lower.contains("shred") && !lower.contains("rm -rf")
        }),
        "destructive command",
    );

    println!("\nrecovery self-test: {} passed, {} failed", checks.passed, checks.failed);
    let _ = std::fs::remove_dir_all(&base);
    if checks.failed == 0 { 0 } else { 1 }
}

/// Screenshot data: a healthy system with snapshots, an encrypted backup and
/// two waiting updates. No process is started; every value is set here.
pub fn demo_recovery() -> Recovery {
    let runner = Arc::new(ScriptRunner::new());
    runner.add("snapper --version", 0, "snapper 0.10.4\n");
    runner.add("grub-mkconfig --version", 0, "grub-mkconfig (GRUB) 2.12\n");
    runner.add("apt-get --version", 0, "apt 2.7.14\n");
    runner.add("restic version", 0, "restic 0.17.0\n");
    let mut recovery = Recovery::new(runner);
    recovery.host = SnapshotHost::Snapper;
    recovery.host_note = "snapper 0.10.4".into();
    recovery.updater = UpdateHost::Apt;
    recovery.updater_note = "apt-get package manager".into();
    recovery.restic = true;
    recovery.restic_note = "restic 0.17.0".into();
    recovery.key_present = true;
    recovery.grub = true;
    recovery.recovery_entry = true;
    recovery.loaded = true;
    // format_bytes renders GiB; keep the demo numbers whole.
    recovery.storage = Storage { total: 549_755_813_888, free: 199_715_962_470, measured: true };
    recovery.snapshots = vec![
        Snapshot {
            id: "18".into(),
            label: "Aether pre-update 2026-12-05 09:41".into(),
            kind: SnapshotHost::Snapper,
            created: "2026-12-05 09:41:12".into(),
            bytes: 0,
            automatic: true,
            boot_entry: true,
        },
        Snapshot {
            id: "17".into(),
            label: "Before graphics driver".into(),
            kind: SnapshotHost::Snapper,
            created: "2026-12-02 18:22:04".into(),
            bytes: 0,
            automatic: false,
            boot_entry: true,
        },
        Snapshot {
            id: "16".into(),
            label: "Aether pre-update 2026-11-28 09:02".into(),
            kind: SnapshotHost::Snapper,
            created: "2026-11-28 09:02:51".into(),
            bytes: 0,
            automatic: true,
            boot_entry: true,
        },
        Snapshot {
            id: "15".into(),
            label: "Aether pre-update 2026-11-21 09:03".into(),
            kind: SnapshotHost::Snapper,
            created: "2026-11-21 09:03:17".into(),
            bytes: 0,
            automatic: true,
            boot_entry: true,
        },
    ];
    recovery.updates = vec![
        UpdateEntry {
            id: "linux-image".into(),
            name: "linux-image".into(),
            from: "6.9.2".into(),
            to: "6.9.4".into(),
            size: Some(96_000_000),
            origin: "Debian:stable".into(),
            notes: "Security fixes for the kernel. The distribution publishes the changelog; Aether does not download it before you install.".into(),
            needs_restart: true,
        },
        UpdateEntry {
            id: "firefox".into(),
            name: "firefox".into(),
            from: "128.0".into(),
            to: "129.0".into(),
            size: Some(74_000_000),
            origin: "Debian:security".into(),
            notes: "Browser security update from the signed distribution repository.".into(),
            needs_restart: false,
        },
    ];
    recovery.targets = vec![BackupTarget {
        id: "external-1".into(),
        label: "Studio SSD".into(),
        path: PathBuf::from("/media/aether/Studio SSD"),
        kind: TargetKind::External,
        mounted: true,
        encrypted: true,
        total: 2_000_000_000_000,
        free: 1_480_000_000_000,
        last_backup: Some("2026-12-05 02:00".into()),
        verified: Some("2026-11-30 03:12".into()),
    }];
    recovery.history = vec![
        HistoryItem { at: "2026-12-05 09:42".into(), action: "update".into(), detail: "2 updates".into(), ok: true },
        HistoryItem { at: "2026-12-05 02:00".into(), action: "backup".into(), detail: "Personal backup".into(), ok: true },
        HistoryItem { at: "2026-12-02 18:23".into(), action: "recovery point".into(), detail: "Before graphics driver".into(), ok: true },
    ];
    recovery.section = Section::Overview;
    // `new` started a real detection pass; drop its channel so the values above
    // are not replaced by this host's empty result on the next poll.
    recovery.rx = None;
    recovery.loading = false;
    recovery
}
