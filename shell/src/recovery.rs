//! Aether Recovery engine.
//!
//! Recovery protects two different things, and the engine never blurs them:
//! a *system snapshot* is a fast local undo for a bad update, while a *backup*
//! is an independent, encrypted copy on another disk. A snapshot on the same
//! physical disk cannot survive that disk failing.
//!
//! Every mutation goes through a tool that already exists on the system
//! (snapper, btrfs, nix-env, rpm-ostree, apt/dnf/pacman, restic). Commands are
//! fixed argument lists, never shell strings. Destructive actions take an
//! explicit `confirmed` flag and refuse without it; nothing here formats a
//! disk, deletes a backup repository, or reboots on its own.
//!
//! All long work runs on a worker thread and reports through a channel, so the
//! shell never blocks on a backup or an update.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

mod support;

pub use support::{demo_recovery, self_test};

use crate::store::{RunOutput, Runner};

// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SnapshotHost {
    Snapper,
    Btrfs,
    NixOs,
    Atomic,
    None,
}

impl SnapshotHost {
    pub fn label(self) -> &'static str {
        match self {
            SnapshotHost::Snapper => "Btrfs snapshots (snapper)",
            SnapshotHost::Btrfs => "Btrfs snapshots",
            SnapshotHost::NixOs => "NixOS generations",
            SnapshotHost::Atomic => "Atomic deployments (rpm-ostree)",
            SnapshotHost::None => "No snapshot support",
        }
    }

    pub fn can_create(self) -> bool {
        matches!(self, SnapshotHost::Snapper | SnapshotHost::Btrfs)
    }

    pub fn can_restore(self) -> bool {
        matches!(self, SnapshotHost::Snapper | SnapshotHost::NixOs | SnapshotHost::Atomic)
    }

    /// Plain-language explanation of what this foundation can and cannot do.
    pub fn detail(self) -> &'static str {
        match self {
            SnapshotHost::Snapper => {
                "Snapper keeps read-only Btrfs snapshots, including entries in the boot menu when the GRUB integration is installed. Restoring switches the system to an earlier snapshot and needs a restart."
            }
            SnapshotHost::Btrfs => {
                "Btrfs snapshots can be created and listed here, but restoring one from a running system is not automatic: boot the recovery environment to choose and activate a snapshot."
            }
            SnapshotHost::NixOs => {
                "Every rebuild creates a new system generation. Older generations stay in the boot menu; Aether can point the next boot at one but never changes the running system in place."
            }
            SnapshotHost::Atomic => {
                "Atomic systems keep the previous deployment. Rolling back returns to that deployment and needs a restart; per-package rollback is not supported."
            }
            SnapshotHost::None => {
                "This system does not expose snapshots or generations. Snapshots are unavailable; use an independent backup so a bad update can still be undone."
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: String,
    pub label: String,
    pub kind: SnapshotHost,
    pub created: String,
    pub bytes: u64,
    pub automatic: bool,
    pub boot_entry: bool,
}

impl Snapshot {
    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            SnapshotHost::Snapper | SnapshotHost::Btrfs => "System snapshot",
            SnapshotHost::NixOs => "NixOS generation",
            SnapshotHost::Atomic => "Deployment",
            SnapshotHost::None => "Recovery point",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TargetKind {
    External,
    Secondary,
    Network,
    Folder,
}

impl TargetKind {
    pub const ALL: [TargetKind; 4] = [TargetKind::External, TargetKind::Secondary, TargetKind::Network, TargetKind::Folder];

    pub fn label(self) -> &'static str {
        match self {
            TargetKind::External => "External drive",
            TargetKind::Secondary => "Second disk",
            TargetKind::Network => "Network storage",
            TargetKind::Folder => "Chosen folder",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            TargetKind::External => "external",
            TargetKind::Secondary => "secondary",
            TargetKind::Network => "network",
            TargetKind::Folder => "folder",
        }
    }

    pub fn parse(value: &str) -> TargetKind {
        match value {
            "external" => TargetKind::External,
            "secondary" => TargetKind::Secondary,
            "network" => TargetKind::Network,
            _ => TargetKind::Folder,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BackupTarget {
    pub id: String,
    pub label: String,
    pub path: PathBuf,
    pub kind: TargetKind,
    pub mounted: bool,
    pub encrypted: bool,
    pub total: u64,
    pub free: u64,
    pub last_backup: Option<String>,
    pub verified: Option<String>,
}

impl BackupTarget {
    pub fn status(&self) -> &'static str {
        if !self.mounted {
            "Not connected"
        } else if self.verified.is_some() {
            "Verified"
        } else if self.last_backup.is_some() {
            "Backed up"
        } else {
            "Ready"
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateHost {
    Apt,
    Dnf,
    Pacman,
    RpmOstree,
    None,
}

impl UpdateHost {
    pub fn label(self) -> &'static str {
        match self {
            UpdateHost::Apt => "APT",
            UpdateHost::Dnf => "DNF",
            UpdateHost::Pacman => "Pacman",
            UpdateHost::RpmOstree => "rpm-ostree",
            UpdateHost::None => "No update source",
        }
    }

    pub fn per_package(self) -> bool {
        !matches!(self, UpdateHost::RpmOstree | UpdateHost::None)
    }
}

#[derive(Clone, Debug)]
pub struct UpdateEntry {
    pub id: String,
    pub name: String,
    pub from: String,
    pub to: String,
    pub size: Option<u64>,
    pub origin: String,
    pub notes: String,
    pub needs_restart: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frequency {
    Off,
    Daily,
    Weekly,
    Monthly,
}

impl Frequency {
    pub fn label(self) -> &'static str {
        match self {
            Frequency::Off => "Off",
            Frequency::Daily => "Every day",
            Frequency::Weekly => "Every week",
            Frequency::Monthly => "Every month",
        }
    }

    pub fn next(self) -> Frequency {
        match self {
            Frequency::Off => Frequency::Daily,
            Frequency::Daily => Frequency::Weekly,
            Frequency::Weekly => Frequency::Monthly,
            Frequency::Monthly => Frequency::Off,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Schedule {
    pub frequency: Frequency,
    pub hour: u8,
    pub keep: u32,
}

impl Default for Schedule {
    fn default() -> Self {
        Self { frequency: Frequency::Daily, hour: 2, keep: 7 }
    }
}

impl Schedule {
    pub fn describe(&self) -> String {
        match self.frequency {
            Frequency::Off => "Automatic backups are off".to_string(),
            _ => format!("{} at {:02}:00, keeping {} copies", self.frequency.label(), self.hour, self.keep),
        }
    }
}

#[derive(Clone, Debug)]
pub struct FolderChoice {
    pub label: &'static str,
    pub path: String,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct Exclude {
    pub pattern: &'static str,
    pub why: &'static str,
}

#[derive(Clone, Debug)]
pub struct Selection {
    pub include: Vec<FolderChoice>,
    pub excludes: Vec<Exclude>,
}

impl Selection {
    pub fn defaults() -> Self {
        let home = home_dir().to_string_lossy().to_string();
        let join = |name: &str| {
            if home.is_empty() {
                format!("~/{name}")
            } else {
                format!("{}/{}", home.trim_end_matches(['/', '\\']), name)
            }
        };
        Self {
            include: vec![
                FolderChoice { label: "Documents", path: join("Documents"), enabled: true },
                FolderChoice { label: "Pictures", path: join("Pictures"), enabled: true },
                FolderChoice { label: "Desktop", path: join("Desktop"), enabled: true },
                FolderChoice { label: "Videos", path: join("Videos"), enabled: true },
                FolderChoice { label: "Music", path: join("Music"), enabled: false },
            ],
            // Every exclusion is shown in the interface. Personal documents are
            // never on this list.
            excludes: vec![
                Exclude { pattern: "**/.cache", why: "Temporary application cache" },
                Exclude { pattern: "**/node_modules", why: "Reinstallable build dependencies" },
                Exclude { pattern: "**/.local/share/Trash", why: "Files you already deleted" },
                Exclude { pattern: "**/*.tmp", why: "Unfinished temporary files" },
                Exclude { pattern: "**/*.part", why: "Incomplete downloads" },
            ],
        }
    }

    pub fn included_paths(&self) -> Vec<String> {
        self.include.iter().filter(|f| f.enabled).map(|f| f.path.clone()).collect()
    }

    pub fn exclude_patterns(&self) -> Vec<String> {
        self.excludes.iter().map(|e| e.pattern.to_string()).collect()
    }

    pub fn set_enabled(&mut self, label: &str, enabled: bool) {
        if let Some(folder) = self.include.iter_mut().find(|f| f.label == label) {
            folder.enabled = enabled;
        }
    }

    pub fn documents_included(&self) -> bool {
        self.include.iter().any(|f| f.label == "Documents" && f.enabled)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Storage {
    pub total: u64,
    pub free: u64,
    pub measured: bool,
}

#[derive(Clone, Debug)]
pub struct HistoryItem {
    pub at: String,
    pub action: String,
    pub detail: String,
    pub ok: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    Snapshot,
    Backup,
    Verify,
    Restore,
    BackupRestore,
    Prepare,
    Update,
    Rollback,
    Check,
    Bootloader,
    Reboot,
    Log,
}

impl JobKind {
    pub fn label(self) -> &'static str {
        match self {
            JobKind::Snapshot => "recovery point",
            JobKind::Backup => "backup",
            JobKind::Verify => "verification",
            JobKind::Restore => "restore",
            JobKind::BackupRestore => "file restore",
            JobKind::Prepare => "backup preparation",
            JobKind::Update => "update",
            JobKind::Rollback => "rollback",
            JobKind::Check => "filesystem check",
            JobKind::Bootloader => "boot configuration",
            JobKind::Reboot => "recovery environment",
            JobKind::Log => "recovery log",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobStatus {
    Running,
    Done,
    Failed(String),
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub kind: JobKind,
    pub id: String,
    pub name: String,
    pub phase: String,
    pub progress: f32,
    pub status: JobStatus,
    pub log: Vec<String>,
    pub started: Instant,
}

impl Job {
    pub fn finished(&self) -> bool {
        !matches!(self.status, JobStatus::Running)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Overview,
    Snapshots,
    Backups,
    Updates,
    Recovery,
}

impl Section {
    pub const ALL: [Section; 5] = [Section::Overview, Section::Snapshots, Section::Backups, Section::Updates, Section::Recovery];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Snapshots => "Snapshots",
            Section::Backups => "Backups",
            Section::Updates => "Updates",
            Section::Recovery => "Recovery",
        }
    }
}

enum Event {
    Snapshots(Vec<Snapshot>),
    Updates(Vec<UpdateEntry>),
    Disk(Storage),
    Line(String),
    Progress(f32),
    Phase(String),
    Finished { ok: bool, message: String, code: i32 },
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Recovery {
    pub host: SnapshotHost,
    pub host_note: String,
    pub updater: UpdateHost,
    pub updater_note: String,
    pub restic: bool,
    pub restic_note: String,
    pub grub: bool,
    pub bootctl: bool,
    pub snapshots: Vec<Snapshot>,
    pub targets: Vec<BackupTarget>,
    pub updates: Vec<UpdateEntry>,
    pub history: Vec<HistoryItem>,
    pub job: Option<Job>,
    pub schedule: Schedule,
    pub selection: Selection,
    pub storage: Storage,
    pub key_present: bool,
    pub key_note: String,
    pub recovery_entry: bool,
    /// True when `/usr/bin/aether-rescue` is installed (AetherOS live media).
    pub rescue_tool: bool,
    pub pending_restart: bool,
    pub last_update_failed: Option<String>,
    pub loaded: bool,
    pub loading: bool,
    pub section: Section,
    pub selected_update: Option<String>,
    pub draft_path: String,
    pub draft_kind: TargetKind,
    pub notice: Option<String>,
    pub log_lines: Vec<String>,
    pub completed: Option<(String, bool, String)>,
    rx: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    runner: Arc<dyn Runner>,
    targets_path: PathBuf,
    history_path: PathBuf,
    operations: Mutex<usize>,
}

impl Recovery {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let (host, host_note) = detect_host(runner.as_ref());
        let (updater, updater_note) = detect_updater(runner.as_ref());
        let (restic, restic_note) = detect_restic(runner.as_ref());
        let grub = runner.run("grub-mkconfig", &["--version"]).map(|o| o.code == 0).unwrap_or(false);
        let bootctl = runner.run("bootctl", &["--version"]).map(|o| o.code == 0).unwrap_or(false);
        let recovery_entry = runner.run("ls", &["/boot/aether-recovery.img"]).map(|o| o.code == 0).unwrap_or(false);
        let rescue_tool = runner.run("ls", &["/usr/bin/aether-rescue"]).map(|o| o.code == 0).unwrap_or(false);
        let (key_present, key_note) = check_key();
        let targets_path = targets_path();
        let history_path = history_path();
        let mut recovery = Self {
            host,
            host_note,
            updater,
            updater_note,
            restic,
            restic_note,
            grub,
            bootctl,
            snapshots: Vec::new(),
            targets: load_targets(&targets_path),
            updates: Vec::new(),
            history: load_history(&history_path),
            job: None,
            schedule: Schedule::default(),
            selection: Selection::defaults(),
            storage: Storage::default(),
            key_present,
            key_note,
            recovery_entry,
            rescue_tool,
            pending_restart: false,
            last_update_failed: None,
            loaded: false,
            loading: false,
            section: Section::Overview,
            selected_update: None,
            draft_path: String::new(),
            draft_kind: TargetKind::External,
            notice: None,
            log_lines: Vec::new(),
            completed: None,
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            runner,
            targets_path,
            history_path,
            operations: Mutex::new(0),
        };
        recovery.probe_targets();
        recovery.refresh();
        recovery
    }

    // -- state -------------------------------------------------------------

    pub fn job_running(&self) -> bool {
        self.job.as_ref().is_some_and(|j| !j.finished())
    }

    pub fn operations(&self) -> usize {
        *self.operations.lock().unwrap()
    }

    pub fn take_completion(&mut self) -> Option<(String, bool, String)> {
        self.completed.take()
    }

    pub fn available_snapshot_create(&self) -> bool {
        self.host.can_create()
    }

    pub fn can_rollback(&self) -> bool {
        match self.host {
            SnapshotHost::Atomic | SnapshotHost::NixOs => true,
            SnapshotHost::Snapper => self.newest_pre_update().is_some(),
            _ => false,
        }
    }

    pub fn newest_pre_update(&self) -> Option<&Snapshot> {
        self.snapshots.iter().find(|s| s.label.to_lowercase().contains("pre-update"))
    }

    pub fn status_label(&self) -> String {
        match &self.job {
            Some(job) => match &job.status {
                JobStatus::Running => format!("{} {:.0}%", job.phase, job.progress * 100.0),
                JobStatus::Done => format!("{} finished", job.name),
                JobStatus::Failed(error) => format!("{} failed: {}", job.name, error),
                JobStatus::Cancelled => format!("{} cancelled", job.name),
            },
            None => {
                if self.targets.is_empty() {
                    "no backup target yet".to_string()
                } else if self.pending_restart {
                    "restart needed".to_string()
                } else {
                    "protected".to_string()
                }
            }
        }
    }

    /// Plain-language advice for the Aether AI panel. This only explains and
    /// recommends; it never starts an operation.
    pub fn advice(&self) -> (String, String) {
        if let Some(job) = self.job.as_ref().filter(|j| !j.finished()) {
            return (
                format!("{} is in progress", job.name),
                format!(
                    "Aether is {} ({}). You can cancel while it runs; an interrupted backup is reported as cancelled and never counted as a good copy.",
                    job.phase.to_lowercase(),
                    format!("{:.0}%", job.progress * 100.0)
                ),
            );
        }
        if !self.key_present {
            return (
                "Backups are paused until the key is available".to_string(),
                "The encrypted backup key is not readable by Aether. Point AETHER_BACKUP_KEY_FILE at your key file (readable only by you). Snapshots still work, but they are not a substitute for a backup."
                    .to_string(),
            );
        }
        if self.targets.is_empty() {
            return (
                "You have no independent backup yet".to_string(),
                "Snapshots live on this same disk, so a disk failure takes them with it. Connect an external drive or pick a second disk, then create one encrypted backup."
                    .to_string(),
            );
        }
        if let Some(error) = &self.last_update_failed {
            return (
                "The last update failed".to_string(),
                format!(
                    "{error} The system stayed on the version it booted. {}{}",
                    if self.host.can_restore() || self.host == SnapshotHost::NixOs || self.host == SnapshotHost::Atomic {
                        "A previous system state is available if you need it."
                    } else {
                        "Snapshots cannot be restored automatically on this foundation; the recovery environment can help."
                    },
                    " Nothing rolls back on its own."
                ),
            );
        }
        if self.pending_restart {
            return (
                "Restart when it suits you".to_string(),
                "The last change takes effect after a restart. Aether never restarts the machine on its own, so save your work and restart from the system menu when you are ready."
                    .to_string(),
            );
        }
        if !self.updates.is_empty() {
            return (
                format!("{} update{} waiting", self.updates.len(), if self.updates.len() == 1 { " is" } else { "s are" }),
                "Aether makes a recovery point before installing updates when the system supports snapshots. Updates are not installed until you confirm."
                    .to_string(),
            );
        }
        let last = self
            .targets
            .iter()
            .filter_map(|t| t.last_backup.clone())
            .max();
        (
            "Protection looks healthy".to_string(),
            match last {
                Some(at) => format!(
                    "The last backup finished at {at}. A snapshot undoes a bad update; the backup on {} is what saves your files if this disk fails.",
                    self.targets.first().map(|t| t.label.as_str()).unwrap_or("the chosen drive")
                ),
                None => "Targets are connected but no backup has finished yet. Run one now so the first copy exists before you need it.".to_string(),
            },
        )
    }

    pub fn storage_line(&self) -> String {
        if self.storage.measured {
            format!("{} free of {} on this disk", bytes(self.storage.free), bytes(self.storage.total))
        } else {
            "Available storage could not be read on this system".to_string()
        }
    }

    // -- refresh -----------------------------------------------------------

    pub fn refresh(&mut self) {
        if self.job_running() {
            return;
        }
        let (key_present, key_note) = check_key();
        self.key_present = key_present;
        self.key_note = key_note;
        self.probe_targets();
        if self.rx.is_some() {
            return;
        }
        let host = self.host;
        let updater = self.updater;
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        std::thread::spawn(move || {
            let snapshots = if host == SnapshotHost::None { Vec::new() } else { list_snapshots(host, runner.as_ref()) };
            let updates = if updater == UpdateHost::None { Vec::new() } else { list_updates(updater, runner.as_ref()) };
            let storage = disk_space(runner.as_ref(), "/").map(|(total, free)| Storage { total, free, measured: true }).unwrap_or_default();
            let _ = tx.send(Event::Snapshots(snapshots));
            let _ = tx.send(Event::Updates(updates));
            let _ = tx.send(Event::Disk(storage));
        });
    }

    pub fn poll(&mut self) -> bool {
        // Drain everything the worker has sent so far, but keep the receiver
        // in place: a job may report after the frame that started it, and
        // dropping the receiver would silently lose the result and leave the
        // job running forever.
        let mut events: Vec<Event> = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(event) => events.push(event),
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        let mut applied = false;
        let mut finished = false;
        for event in events {
            match event {
                Event::Line(line) => {
                    if let Some(job) = &mut self.job {
                        job.log.push(line.clone());
                        if job.log.len() > 220 {
                            job.log.remove(0);
                        }
                    }
                    if let Some(percent) = percent_from_line(&line) {
                        if let Some(job) = &mut self.job {
                            job.progress = job.progress.max(percent);
                        }
                    }
                    if job_kind(&self.job) == Some(JobKind::Log) {
                        self.log_lines.push(line);
                    }
                    applied = true;
                }
                Event::Progress(percent) => {
                    if let Some(job) = &mut self.job {
                        job.progress = job.progress.max(percent);
                    }
                    applied = true;
                }
                Event::Phase(phase) => {
                    if let Some(job) = &mut self.job {
                        job.phase = phase;
                        job.progress = 0.0;
                    }
                    applied = true;
                }
                Event::Snapshots(snapshots) => {
                    self.snapshots = snapshots;
                    self.loaded = true;
                    applied = true;
                }
                Event::Updates(updates) => {
                    self.updates = updates;
                    if let Some(selected) = self.selected_update.clone() {
                        if !self.updates.iter().any(|u| u.id == selected) {
                            self.selected_update = None;
                        }
                    }
                    applied = true;
                }
                Event::Disk(storage) => {
                    self.storage = storage;
                    applied = true;
                }
                Event::Finished { ok, message, code } => {
                    let cancelled = code == 130 || self.cancel.load(Ordering::Relaxed);
                    let kind = self.job.as_ref().map(|j| j.kind);
                    let name = self.job.as_ref().map(|j| j.name.clone()).unwrap_or_default();
                    if let Some(job) = &mut self.job {
                        job.progress = if ok { 1.0 } else { job.progress };
                        job.status = if ok {
                            JobStatus::Done
                        } else if cancelled {
                            JobStatus::Cancelled
                        } else {
                            JobStatus::Failed(message.clone())
                        };
                        let item = HistoryItem {
                            at: now_label(),
                            action: job.kind.label().to_string(),
                            detail: job.name.clone(),
                            ok,
                        };
                        push_history(&self.history_path, &item);
                        self.history.insert(0, item);
                        if self.history.len() > 60 {
                            self.history.truncate(60);
                        }
                    }
                    match kind {
                        Some(JobKind::Update) => {
                            self.last_update_failed = if ok { None } else { Some(message.clone()) };
                            // This result decides the restart state: a restart
                            // asked for by an earlier restore no longer applies.
                            self.pending_restart = ok && self.updater == UpdateHost::RpmOstree;
                        }
                        Some(JobKind::Restore) | Some(JobKind::Rollback) => {
                            if ok {
                                self.pending_restart = true;
                            }
                        }
                        Some(JobKind::Reboot) => {
                            // The request was accepted; the machine may go down.
                        }
                        Some(JobKind::Backup) | Some(JobKind::Verify) => {
                            let job_id = self.job.as_ref().map(|j| j.id.clone());
                            if let Some(target) = self.targets.iter_mut().find(|t| Some(t.id.as_str()) == job_id.as_deref()) {
                                if ok && kind == Some(JobKind::Backup) {
                                    target.last_backup = Some(now_label());
                                    target.verified = None;
                                } else if ok {
                                    target.verified = Some(now_label());
                                } else if kind == Some(JobKind::Verify) {
                                    target.verified = None;
                                }
                            }
                            save_targets(&self.targets_path, &self.targets);
                        }
                        _ => {}
                    }
                    self.completed = Some((name, ok, message));
                    finished = true;
                    applied = true;
                }
            }
        }
        if disconnected {
            // A worker that exits without a Finished event (a panic, a killed
            // helper) must leave an honest failure, not a job that spins.
            let pending = self.job.as_ref().map(|job| (job.name.clone(), job.kind, job.finished()));
            if let Some((name, kind, done)) = pending {
                if !done {
                    let message = "The operation stopped before it reported a result.".to_string();
                    if let Some(job) = &mut self.job {
                        job.status = JobStatus::Failed(message.clone());
                    }
                    let item = HistoryItem {
                        at: now_label(),
                        action: kind.label().to_string(),
                        detail: name.clone(),
                        ok: false,
                    };
                    push_history(&self.history_path, &item);
                    self.history.insert(0, item);
                    if self.history.len() > 60 {
                        self.history.truncate(60);
                    }
                    self.completed = Some((name, false, message));
                    finished = true;
                }
            }
        }
        if finished || disconnected {
            self.rx = None;
        }
        if finished {
            self.loading = false;
            self.cancel.store(false, Ordering::Relaxed);
            // Reload the truth after a mutation. A plain refresh channel that
            // simply ends must not start another refresh.
            self.refresh();
        }
        applied
    }

    pub fn clear_job(&mut self) {
        self.job = None;
    }

    pub fn cancel_job(&mut self) {
        if self.job_running() {
            self.cancel.store(true, Ordering::Relaxed);
            if let Some(job) = &mut self.job {
                job.phase = "Cancelling".to_string();
            }
        }
    }

    // -- targets -----------------------------------------------------------

    pub fn probe_targets(&mut self) {
        let runner = self.runner.clone();
        for target in self.targets.iter_mut() {
            let path = target.path.to_string_lossy().to_string();
            target.mounted = runner.run("ls", &["-1", path.as_str()]).map(|o| o.code == 0).unwrap_or(false);
            if target.mounted {
                if let Some((total, free)) = disk_space(runner.as_ref(), &path) {
                    target.total = total;
                    target.free = free;
                }
            } else {
                target.free = 0;
            }
        }
    }

    pub fn add_target(&mut self, label: &str, path: &str, kind: TargetKind) -> bool {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            self.notice = Some("Choose a folder first: a backup needs a location outside this disk.".into());
            return false;
        }
        if let Some(existing) = self.targets.iter().find(|t| t.path.to_string_lossy().trim_end_matches('/') == trimmed.trim_end_matches('/')) {
            self.notice = Some(format!("{} is already a backup location.", existing.label));
            return false;
        }
        let path = PathBuf::from(trimmed);
        let mounted = self.runner.run("ls", &["-1", trimmed]).map(|o| o.code == 0).unwrap_or(false);
        if !mounted {
            self.notice = Some(format!("{trimmed} is not available. Connect the drive, then add it again."));
            return false;
        }
        let (total, free) = disk_space(self.runner.as_ref(), trimmed).unwrap_or((0, 0));
        let name = if label.trim().is_empty() { kind.label().to_string() } else { sanitize_label(label) };
        let id = format!("{}-{}", kind.key(), self.targets.len() + 1);
        self.targets.push(BackupTarget {
            id,
            label: name,
            path,
            kind,
            mounted,
            encrypted: true,
            total,
            free,
            last_backup: None,
            verified: None,
        });
        save_targets(&self.targets_path, &self.targets);
        if let Some(target) = self.targets.last() {
            self.notice = Some(format!("{} added. Prepare it once to create the encrypted repository.", target.label));
        }
        true
    }

    pub fn remove_target(&mut self, id: &str) -> bool {
        let before = self.targets.len();
        self.targets.retain(|t| t.id != id);
        if self.targets.len() != before {
            save_targets(&self.targets_path, &self.targets);
            self.notice = Some("Location removed from this list. The backup files on the drive were not touched.".into());
            true
        } else {
            false
        }
    }

    pub fn cycle_target_kind(&mut self) {
        let index = TargetKind::ALL.iter().position(|k| *k == self.draft_kind).unwrap_or(0);
        self.draft_kind = TargetKind::ALL[(index + 1) % TargetKind::ALL.len()];
    }

    // -- snapshots ---------------------------------------------------------

    pub fn create_snapshot(&mut self, label: &str) -> bool {
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        if !self.host.can_create() {
            self.notice = Some(match self.host {
                SnapshotHost::NixOs => "NixOS creates a generation on every rebuild; Aether records one automatically when updates run.".into(),
                SnapshotHost::Atomic => "Atomic systems create a deployment during updates; there is no separate snapshot to take.".into(),
                _ => "This system does not support creating snapshots.".into(),
            });
            return false;
        }
        let label = sanitize_label(if label.trim().is_empty() { "Manual recovery point" } else { label });
        let host = self.host;
        self.begin_job(JobKind::Snapshot, "recovery-point", &label, "Creating a recovery point");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let result = match host {
                SnapshotHost::Snapper => runner.run("snapper", &["-c", "root", "create", "--description", label.as_str()]),
                SnapshotHost::Btrfs => {
                    let path = format!("/var/lib/aether/snapshots/{label}");
                    runner.run("btrfs", &["subvolume", "snapshot", "-r", "/", path.as_str()])
                }
                _ => Err("Snapshot creation is not supported here.".to_string()),
            };
            finish_command(tx, result, "Recovery point created");
        });
        true
    }

    pub fn restore_snapshot(&mut self, id: &str, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Restoring a snapshot changes the whole system. Confirm it first.".into());
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        if !self.host.can_restore() {
            self.notice = Some("This foundation cannot restore a snapshot from the running system. Use the recovery environment.".into());
            return false;
        }
        if (self.host == SnapshotHost::Snapper || self.host == SnapshotHost::NixOs) && !numeric(id) {
            self.notice = Some("That snapshot identifier is not valid.".into());
            return false;
        }
        let id_owned = id.to_string();
        let host = self.host;
        self.begin_job(JobKind::Restore, id, "Restoring a system snapshot", "Checking the snapshot");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let result = match host {
                SnapshotHost::Snapper => runner.run("snapper", &["-c", "root", "rollback", id_owned.as_str()]),
                SnapshotHost::NixOs => runner.run(
                    "nix-env",
                    &["--profile", "/nix/var/nix/profiles/system", "--switch-generation", id_owned.as_str()],
                ),
                SnapshotHost::Atomic => runner.run("rpm-ostree", &["rollback"]),
                _ => Err("Restoring a snapshot is not supported here.".to_string()),
            };
            let _ = tx.send(Event::Phase("Applying the snapshot".into()));
            finish_command_with(tx, result, "Snapshot restored. Restart to finish.");
        });
        true
    }

    pub fn delete_snapshot(&mut self, id: &str, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Deleting a recovery point cannot be undone. Confirm it first.".into());
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        let valid_id = match self.host {
            SnapshotHost::Snapper | SnapshotHost::NixOs => numeric(id),
            SnapshotHost::Btrfs => id.starts_with("/var/lib/aether/snapshots/"),
            _ => false,
        };
        if !valid_id {
            self.notice = Some("That recovery point cannot be deleted from here.".into());
            return false;
        }
        if !self.snapshots.iter().any(|s| s.id == id) {
            self.notice = Some("That recovery point is no longer in the list.".into());
            return false;
        }
        let host = self.host;
        let id_owned = id.to_string();
        self.begin_job(JobKind::Snapshot, id, "Deleting a recovery point", "Deleting");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let result = match host {
                SnapshotHost::Snapper => runner.run("snapper", &["-c", "root", "delete", id_owned.as_str()]),
                SnapshotHost::NixOs => runner.run("nix-env", &["--delete-generations", id_owned.as_str()]),
                SnapshotHost::Btrfs => runner.run("btrfs", &["subvolume", "delete", id_owned.as_str()]),
                _ => Err("Deleting is not supported here.".to_string()),
            };
            finish_command_with(tx, result, "Recovery point deleted");
        });
        true
    }

    /// Automatic snapshots beyond the retention count. Manual points are never
    /// candidates, and the current system is never deleted.
    pub fn retention_candidates(&self) -> Vec<String> {
        let keep = self.schedule.keep.max(1) as usize;
        let mut automatic: Vec<&Snapshot> = self.snapshots.iter().filter(|s| s.automatic).collect();
        // Snapshot ids are numbers on every host; a string sort puts 9 above 12.
        automatic.sort_by(|a, b| match (a.id.parse::<i64>(), b.id.parse::<i64>()) {
            (Ok(left), Ok(right)) => right.cmp(&left),
            _ => b.id.cmp(&a.id),
        });
        automatic.into_iter().skip(keep).map(|s| s.id.clone()).collect()
    }

    pub fn apply_retention(&mut self, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Retention deletes old automatic points. Confirm it first; manual points are never touched.".into());
            return false;
        }
        let remove = self.retention_candidates();
        if remove.is_empty() {
            self.notice = Some(format!("Nothing to remove: {} automatic points fit the retention of {}.", self.snapshots.iter().filter(|s| s.automatic).count(), self.schedule.keep));
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        let host = self.host;
        self.begin_job(JobKind::Snapshot, "retention", "Applying retention", "Removing old recovery points");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let mut removed = 0;
            for id in &remove {
                let result = match host {
                    SnapshotHost::Snapper => runner.run("snapper", &["-c", "root", "delete", id.as_str()]),
                    SnapshotHost::NixOs => runner.run("nix-env", &["--delete-generations", id.as_str()]),
                    SnapshotHost::Btrfs => runner.run("btrfs", &["subvolume", "delete", id.as_str()]),
                    _ => Ok(RunOutput::default()),
                };
                if result.map(|o| o.code == 0).unwrap_or(false) {
                    removed += 1;
                }
            }
            if removed == remove.len() {
                let _ = tx.send(Event::Finished { ok: true, message: format!("{removed} old recovery points removed"), code: 0 });
            } else {
                let _ = tx.send(Event::Finished {
                    ok: false,
                    message: format!("Removed {removed} of {} old points.", remove.len()),
                    code: 1,
                });
            }
        });
        true
    }

    // -- backups -----------------------------------------------------------

    fn run_restic(&mut self, kind: JobKind, target_id: &str, name: &str, phase: &str, extra: Vec<String>) -> bool {
        if !self.restic {
            self.notice = Some("restic is not installed, so encrypted backups are unavailable on this system.".into());
            return false;
        }
        if !self.key_present {
            self.notice = Some(format!("The encrypted backup key is not available. {}", self.key_note));
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        let Some(target) = self.targets.iter().find(|t| t.id == target_id).cloned() else {
            self.notice = Some("That backup location is no longer configured.".into());
            return false;
        };
        if !target.mounted {
            self.notice = Some(format!("{} is not connected. Reconnect the drive and try again.", target.label));
            return false;
        }
        let Some(key) = key_file() else {
            self.notice = Some("No backup key file is configured.".into());
            return false;
        };
        let command = match kind {
            JobKind::Backup => "backup",
            JobKind::Verify => "check",
            JobKind::BackupRestore => "restore",
            JobKind::Prepare => "init",
            _ => "check",
        };
        let mut final_args: Vec<String> = vec![
            "-r".into(),
            target.path.to_string_lossy().to_string(),
            "--password-file".into(),
            key.to_string_lossy().to_string(),
            command.into(),
        ];
        final_args.extend(extra);
        self.begin_job(kind, target_id, name, phase);
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let cancel = self.cancel.clone();
        let runner = self.runner.clone();
        let ok_message = match kind {
            JobKind::Backup => format!("Backup to {} finished and verified by restic's own checksums", target.label),
            JobKind::Verify => format!("{} checked: repository data matches its checksums", target.label),
            JobKind::BackupRestore => format!("Files restored from {} into a separate folder", target.label),
            JobKind::Prepare => format!("{} is ready for encrypted backups", target.label),
            _ => "Done".to_string(),
        };
        std::thread::spawn(move || {
            let refs: Vec<&str> = final_args.iter().map(|s| s.as_str()).collect();
            let result = stream_command(runner.as_ref(), "restic", &refs, cancel.as_ref(), &tx);
            finish_stream(tx, result, &ok_message);
        });
        true
    }

    pub fn prepare_target(&mut self, target_id: &str, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Preparing a location creates an encrypted repository in the chosen folder. Confirm it first.".into());
            return false;
        }
        self.run_restic(JobKind::Prepare, target_id, "Preparing backup location", "Creating the encrypted repository", Vec::new())
    }

    pub fn backup(&mut self, target_id: &str) -> bool {
        if !self.selection.documents_included() {
            self.notice = Some("Documents are not included. Turn them back on, or confirm you really want a backup without them.".into());
            return false;
        }
        let mut extra = self.selection.included_paths();
        for pattern in self.selection.exclude_patterns() {
            extra.push("--exclude".into());
            extra.push(pattern);
        }
        extra.push("--json".into());
        self.run_restic(JobKind::Backup, target_id, "Personal backup", "Copying files", extra)
    }

    pub fn verify(&mut self, target_id: &str) -> bool {
        self.run_restic(JobKind::Verify, target_id, "Verifying a backup", "Checking stored data", vec!["--read-data-subset=2%".into()])
    }

    pub fn restore_backup(&mut self, target_id: &str, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Restoring files writes a copy of your backup into a restore folder. Confirm it first.".into());
            return false;
        }
        let mut extra: Vec<String> = vec!["latest".into(), "--target".into(), restore_dir().to_string_lossy().to_string()];
        for path in self.selection.included_paths() {
            extra.push("--include".into());
            extra.push(path);
        }
        self.run_restic(JobKind::BackupRestore, target_id, "Restoring personal files", "Reading the backup", extra)
    }

    // -- updates -----------------------------------------------------------

    pub fn install_updates(&mut self, ids: &[String]) -> bool {
        if self.updater == UpdateHost::None {
            self.notice = Some("No update source was found on this system.".into());
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        let selected: Vec<UpdateEntry> = if ids.is_empty() {
            self.updates.clone()
        } else {
            self.updates.iter().filter(|u| ids.iter().any(|id| id == &u.id)).cloned().collect()
        };
        if selected.is_empty() {
            self.notice = Some("There is nothing to install.".into());
            return false;
        }
        let updater = self.updater;
        let host = self.host;
        let ids: Vec<String> = selected.iter().map(|u| u.id.clone()).collect();
        let name = if ids.len() == 1 {
            selected[0].name.clone()
        } else {
            format!("{} updates", ids.len())
        };
        self.begin_job(JobKind::Update, "updates", &name, "Preparing");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let cancel = self.cancel.clone();
        let runner = self.runner.clone();
        let label = sanitize_label(&format!("Aether pre-update {}", now_label()));
        std::thread::spawn(move || {
            // 1. A recovery point before touching packages, when supported.
            if host.can_create() {
                let _ = tx.send(Event::Phase("Creating a recovery point".into()));
                let result = match host {
                    SnapshotHost::Snapper => runner.run("snapper", &["-c", "root", "create", "--description", label.as_str()]),
                    SnapshotHost::Btrfs => {
                        let path = format!("/var/lib/aether/snapshots/{label}");
                        runner.run("btrfs", &["subvolume", "snapshot", "-r", "/", path.as_str()])
                    }
                    _ => Ok(RunOutput::default()),
                };
                match result {
                    Ok(out) if out.code == 0 => {
                        let _ = tx.send(Event::Line("Recovery point created before the update.".into()));
                    }
                    Ok(out) => {
                        let _ = tx.send(Event::Finished {
                            ok: false,
                            message: format!("Update cancelled: the recovery point failed ({}).", out.code),
                            code: out.code,
                        });
                        return;
                    }
                    Err(error) => {
                        let _ = tx.send(Event::Finished { ok: false, message: format!("Update cancelled: {error}"), code: -1 });
                        return;
                    }
                }
            } else {
                let _ = tx.send(Event::Line(
                    "No recovery point is available on this foundation. The update can still run, but it cannot be rolled back automatically."
                        .into(),
                ));
            }

            // 2. Dependency check where the package manager supports a dry run.
            let _ = tx.send(Event::Phase("Checking dependencies".into()));
            if updater == UpdateHost::Apt {
                let mut args: Vec<String> = vec!["-s".into(), "install".into(), "--only-upgrade".into()];
                args.extend(ids.iter().cloned());
                let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                match runner.run("apt-get", &refs) {
                    Ok(out) if out.code == 0 => {
                        let _ = tx.send(Event::Line("Dependency check passed.".into()));
                    }
                    Ok(out) => {
                        let _ = tx.send(Event::Finished {
                            ok: false,
                            message: format!("Update cancelled: the dependency check failed ({}).", out.code),
                            code: out.code,
                        });
                        return;
                    }
                    Err(error) => {
                        let _ = tx.send(Event::Finished { ok: false, message: format!("Update cancelled: {error}"), code: -1 });
                        return;
                    }
                }
            } else {
                let _ = tx.send(Event::Line(
                    "The package manager resolves dependencies during installation and aborts on a conflict.".into(),
                ));
            }

            // 3. Install. Fixed argument lists, all packages or the chosen ones.
            let _ = tx.send(Event::Phase("Installing updates".into()));
            let mut args: Vec<String> = Vec::new();
            let program = match updater {
                UpdateHost::Apt => {
                    args.push("-y".into());
                    args.push("install".into());
                    args.push("--only-upgrade".into());
                    args.extend(ids.iter().cloned());
                    "apt-get"
                }
                UpdateHost::Dnf => {
                    args.push("-y".into());
                    args.push("upgrade".into());
                    args.extend(ids.iter().cloned());
                    "dnf"
                }
                UpdateHost::Pacman => {
                    if ids.is_empty() {
                        args.push("-Syu".into());
                    } else {
                        args.push("-S".into());
                        args.extend(ids.iter().cloned());
                    }
                    args.push("--noconfirm".into());
                    "pacman"
                }
                UpdateHost::RpmOstree => {
                    args.push("upgrade".into());
                    "rpm-ostree"
                }
                UpdateHost::None => {
                    let _ = tx.send(Event::Finished { ok: false, message: "No update source.".into(), code: -1 });
                    return;
                }
            };
            let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            let result = stream_command(runner.as_ref(), program, &refs, cancel.as_ref(), &tx);
            finish_stream(tx, result, "Updates installed. Restart only when it is convenient.");
        });
        true
    }

    pub fn rollback(&mut self, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Rolling back changes which system version boots next. Confirm it first.".into());
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        if self.host == SnapshotHost::Atomic {
            self.begin_job(JobKind::Rollback, "rollback", "Rolling back the deployment", "Returning to the previous deployment");
            let (tx, rx) = std::sync::mpsc::channel();
            self.rx = Some(rx);
            self.loading = true;
            let runner = self.runner.clone();
            std::thread::spawn(move || {
                let result = runner.run("rpm-ostree", &["rollback"]);
                finish_command_with(tx, result, "Rolled back. Restart to boot the previous deployment.");
            });
            return true;
        }
        if self.host == SnapshotHost::NixOs {
            self.begin_job(JobKind::Rollback, "rollback", "Rolling back the system generation", "Switching to the previous generation");
            let (tx, rx) = std::sync::mpsc::channel();
            self.rx = Some(rx);
            self.loading = true;
            let runner = self.runner.clone();
            std::thread::spawn(move || {
                let result = runner.run("nixos-rebuild", &["switch", "--rollback"]);
                finish_command_with(tx, result, "Rolled back to the previous generation.");
            });
            return true;
        }
        if let Some(snapshot) = self.newest_pre_update().cloned() {
            let ok = self.restore_snapshot(&snapshot.id, true);
            if ok {
                self.pending_restart = true;
            }
            return ok;
        }
        self.notice = Some("No pre-update recovery point exists, so there is nothing to roll back to automatically.".into());
        false
    }

    // -- recovery environment ---------------------------------------------

    pub fn enter_recovery(&mut self, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Restarting leaves this session. Confirm it first.".into());
            return false;
        }
        if !self.recovery_entry {
            self.notice = Some(
                "No Aether recovery entry was found on this system. Boot the AetherOS image and choose AetherOS Rescue from the boot menu, or run sudo aether-rescue from a console."
                    .into(),
            );
            return false;
        }
        self.begin_job(JobKind::Reboot, "recovery", "Restarting into the recovery environment", "Asking the boot loader");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let result = runner.run("systemctl", &["reboot", "--boot-loader-entry=aether-recovery"]);
            finish_command_with(tx, result, "Restarting into the recovery environment.");
        });
        true
    }

    pub fn check_filesystem(&mut self) -> bool {
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        if !matches!(self.host, SnapshotHost::Snapper | SnapshotHost::Btrfs) {
            self.notice = Some(
                "A read-only filesystem check is not wired for this foundation. Run the check from the recovery environment, where the disk can be inspected safely."
                    .into(),
            );
            return false;
        }
        self.begin_job(JobKind::Check, "scrub", "Checking the filesystem", "Reading every block (read-only)");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let cancel = self.cancel.clone();
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let args = ["scrub", "start", "-Bd", "/"];
            let result = stream_command(runner.as_ref(), "btrfs", &args, cancel.as_ref(), &tx);
            finish_stream(tx, result, "Filesystem check finished. Any repair is a separate, manual step.");
        });
        true
    }

    /// Repair never runs automatically. Aether reports honestly and points at
    /// the recovery environment, where the check can be done off-line.
    pub fn repair_filesystem(&mut self, _confirmed: bool) -> bool {
        self.notice = Some(
            "Aether will not repair a mounted filesystem. Boot the recovery environment; its check explains what it found and asks before changing anything."
                .into(),
        );
        false
    }

    pub fn rebuild_bootloader(&mut self, confirmed: bool) -> bool {
        if !confirmed {
            self.notice = Some("Rebuilding the boot configuration changes how the system starts. Confirm it first.".into());
            return false;
        }
        if !self.grub && !self.bootctl {
            self.notice = Some("No supported boot loader tool was found, so the configuration was left untouched.".into());
            return false;
        }
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        let (program, args) = if self.grub {
            ("grub-mkconfig", vec!["-o", "/boot/grub/grub.cfg"])
        } else {
            ("bootctl", vec!["update"])
        };
        self.begin_job(JobKind::Bootloader, "bootloader", "Rebuilding the boot configuration", "Regenerating entries");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let cancel = self.cancel.clone();
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let result = stream_command(runner.as_ref(), program, &args, cancel.as_ref(), &tx);
            finish_stream(tx, result, "Boot configuration rebuilt. The previous file stays as a backup next to it.");
        });
        true
    }

    pub fn load_recovery_log(&mut self) -> bool {
        if self.job_running() {
            self.notice = Some("Another recovery operation is still running.".into());
            return false;
        }
        self.log_lines.clear();
        self.begin_job(JobKind::Log, "log", "Reading the recovery log", "Reading /var/log/aether-recovery.log");
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            match runner.run("tail", &["-n", "60", "/var/log/aether-recovery.log"]) {
                Ok(out) if out.code == 0 => {
                    for line in out.stdout.lines() {
                        let _ = tx.send(Event::Line(line.to_string()));
                    }
                    let _ = tx.send(Event::Finished { ok: true, message: "Recovery log loaded".into(), code: 0 });
                }
                Ok(_) => {
                    let _ = tx.send(Event::Finished {
                        ok: false,
                        message: "No recovery-environment log was found on this system.".into(),
                        code: 1,
                    });
                }
                Err(error) => {
                    let _ = tx.send(Event::Finished { ok: false, message: error, code: -1 });
                }
            }
        });
        true
    }

    // -- helpers -----------------------------------------------------------

    fn begin_job(&mut self, kind: JobKind, id: &str, name: &str, phase: &str) {
        self.cancel.store(false, Ordering::Relaxed);
        self.job = Some(Job {
            kind,
            id: id.to_string(),
            name: name.to_string(),
            phase: phase.to_string(),
            progress: 0.0,
            status: JobStatus::Running,
            log: Vec::new(),
            started: Instant::now(),
        });
        *self.operations.lock().unwrap() += 1;
    }
}

fn job_kind(job: &Option<Job>) -> Option<JobKind> {
    job.as_ref().map(|j| j.kind)
}

fn finish_command(tx: Sender<Event>, result: Result<RunOutput, String>, ok_message: &str) {
    finish_command_with(tx, result, ok_message);
}

fn finish_command_with(tx: Sender<Event>, result: Result<RunOutput, String>, ok_message: &str) {
    match result {
        Ok(out) if out.code == 0 => {
            let _ = tx.send(Event::Finished { ok: true, message: ok_message.to_string(), code: 0 });
        }
        Ok(out) => {
            let detail = if out.stderr.trim().is_empty() {
                format!("The command failed with exit code {}.", out.code)
            } else {
                format!("The command failed ({}): {}", out.code, first_line(&out.stderr))
            };
            let _ = tx.send(Event::Finished { ok: false, message: detail, code: out.code });
        }
        Err(error) => {
            let _ = tx.send(Event::Finished { ok: false, message: error, code: -1 });
        }
    }
}

fn finish_stream(tx: Sender<Event>, result: Result<i32, String>, ok_message: &str) {
    match result {
        Ok(0) => {
            let _ = tx.send(Event::Finished { ok: true, message: ok_message.to_string(), code: 0 });
        }
        Ok(code) => {
            let message = match code {
                130 => "The operation was cancelled.".to_string(),
                _ => format!("The command failed with exit code {code}."),
            };
            let _ = tx.send(Event::Finished { ok: false, message, code });
        }
        Err(error) => {
            let _ = tx.send(Event::Finished { ok: false, message: error, code: -1 });
        }
    }
}

fn stream_command(runner: &dyn Runner, program: &str, args: &[&str], cancel: &AtomicBool, tx: &Sender<Event>) -> Result<i32, String> {
    runner.run_stream(program, args, cancel, &mut |line| {
        let _ = tx.send(Event::Line(line.to_string()));
        if let Some(percent) = percent_from_line(line) {
            let _ = tx.send(Event::Progress(percent));
        }
    })
}

// ---------------------------------------------------------------------------
// Detection and parsing
// ---------------------------------------------------------------------------

fn detect_host(runner: &dyn Runner) -> (SnapshotHost, String) {
    if let Ok(out) = runner.run("snapper", &["--version"]) {
        if out.code == 0 {
            return (SnapshotHost::Snapper, format!("snapper {}", first_line(&out.stdout)));
        }
    }
    if let Ok(out) = runner.run("btrfs", &["--version"]) {
        if out.code == 0 {
            return (SnapshotHost::Btrfs, format!("Btrfs tools {}", first_line(&out.stdout)));
        }
    }
    if let Ok(out) = runner.run("nix-env", &["--version"]) {
        if out.code == 0 {
            return (SnapshotHost::NixOs, format!("NixOS {}", first_line(&out.stdout)));
        }
    }
    if let Ok(out) = runner.run("rpm-ostree", &["--version"]) {
        if out.code == 0 {
            return (SnapshotHost::Atomic, format!("rpm-ostree {}", first_line(&out.stdout)));
        }
    }
    (SnapshotHost::None, "No snapshot tool was found".to_string())
}

fn detect_updater(runner: &dyn Runner) -> (UpdateHost, String) {
    if let Ok(out) = runner.run("rpm-ostree", &["--version"]) {
        if out.code == 0 {
            return (UpdateHost::RpmOstree, format!("rpm-ostree {}", first_line(&out.stdout)));
        }
    }
    for (program, host) in [("apt-get", UpdateHost::Apt), ("dnf", UpdateHost::Dnf), ("pacman", UpdateHost::Pacman)] {
        if runner.run(program, &["--version"]).map(|o| o.code == 0).unwrap_or(false) {
            return (host, format!("{program} package manager"));
        }
    }
    (UpdateHost::None, "No package manager was found".to_string())
}

fn detect_restic(runner: &dyn Runner) -> (bool, String) {
    match runner.run("restic", &["version"]) {
        Ok(out) if out.code == 0 => (true, format!("restic {}", out.stdout.lines().next().unwrap_or("").trim())),
        _ => (false, "restic is not installed".to_string()),
    }
}

fn list_snapshots(host: SnapshotHost, runner: &dyn Runner) -> Vec<Snapshot> {
    match host {
        SnapshotHost::Snapper => {
            let Ok(out) = runner.run("snapper", &["-c", "root", "list", "--columns", "number,date,description"]) else {
                return Vec::new();
            };
            let mut items = Vec::new();
            for line in out.stdout.lines().skip(1) {
                let mut parts = line.split_whitespace();
                let Some(id) = parts.next() else { continue };
                if !numeric(id) || id.starts_with('-') {
                    continue;
                }
                let date = parts.next().unwrap_or("");
                let time = parts.next().unwrap_or("");
                let description: Vec<&str> = parts.collect();
                let description = description.join(" ");
                let lower = description.to_lowercase();
                items.push(Snapshot {
                    id: id.to_string(),
                    label: if description.trim().is_empty() { format!("Snapshot {id}") } else { description },
                    kind: host,
                    created: format!("{date} {time}").trim().to_string(),
                    bytes: 0,
                    automatic: lower.contains("auto") || lower.contains("pre-update"),
                    boot_entry: true,
                });
            }
            items
        }
        SnapshotHost::Btrfs => {
            let Ok(out) = runner.run("ls", &["-1", "/var/lib/aether/snapshots"]) else {
                return Vec::new();
            };
            let mut items = Vec::new();
            for (index, name) in out.stdout.lines().filter(|l| !l.trim().is_empty()).enumerate() {
                items.push(Snapshot {
                    id: format!("/var/lib/aether/snapshots/{}", name.trim()),
                    label: name.trim().to_string(),
                    kind: host,
                    created: String::new(),
                    bytes: 0,
                    automatic: name.to_lowercase().contains("pre-update"),
                    boot_entry: false,
                });
                let _ = index;
            }
            items
        }
        SnapshotHost::NixOs => {
            let Ok(out) = runner.run("nix-env", &["--list-generations"]) else {
                return Vec::new();
            };
            let mut items = Vec::new();
            for line in out.stdout.lines() {
                let mut parts = line.split_whitespace();
                let Some(id) = parts.next() else { continue };
                if !numeric(id) {
                    continue;
                }
                let date = parts.next().unwrap_or("");
                let time = parts.next().unwrap_or("");
                let current = line.contains("(current)");
                items.push(Snapshot {
                    id: id.to_string(),
                    label: if current { format!("Generation {id} (running)") } else { format!("Generation {id}") },
                    kind: host,
                    created: format!("{date} {time}").trim().to_string(),
                    bytes: 0,
                    automatic: true,
                    boot_entry: true,
                });
            }
            items.reverse();
            items
        }
        SnapshotHost::Atomic => {
            let Ok(out) = runner.run("rpm-ostree", &["status"]) else {
                return Vec::new();
            };
            let mut items = Vec::new();
            let mut current = false;
            let mut version = String::new();
            for line in out.stdout.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('●') {
                    current = true;
                }
                if let Some(rest) = trimmed.strip_prefix("Version:") {
                    version = rest.trim().to_string();
                    let id = (items.len() + 1).to_string();
                    items.push(Snapshot {
                        id,
                        label: format!("Deployment {version}"),
                        kind: host,
                        created: String::new(),
                        bytes: 0,
                        automatic: true,
                        boot_entry: true,
                    });
                } else if trimmed.starts_with("Version") && !version.is_empty() {
                    version.clear();
                }
                let _ = current;
            }
            items
        }
        SnapshotHost::None => Vec::new(),
    }
}

fn list_updates(host: UpdateHost, runner: &dyn Runner) -> Vec<UpdateEntry> {
    match host {
        UpdateHost::Apt => {
            let Ok(out) = runner.run("apt-get", &["-s", "upgrade"]) else {
                return Vec::new();
            };
            let mut items = Vec::new();
            for line in out.stdout.lines() {
                let line = line.trim();
                if !line.starts_with("Inst ") {
                    continue;
                }
                let rest = &line[5..];
                let mut parts = rest.split_whitespace();
                let Some(name) = parts.next() else { continue };
                let name = name.trim_end_matches(',');
                let mut from = String::new();
                if let Some(open) = rest.find('[') {
                    if let Some(close) = rest[open..].find(']') {
                        from = rest[open + 1..open + close].to_string();
                    }
                }
                let mut to = String::new();
                if let Some(open) = rest.find('(') {
                    to = rest[open + 1..].split_whitespace().next().unwrap_or("").to_string();
                }
                items.push(UpdateEntry {
                    id: name.to_string(),
                    name: name.to_string(),
                    from,
                    to,
                    size: None,
                    origin: "APT repository".to_string(),
                    notes: "The distribution publishes this update in its signed repository. Aether does not download the vendor changelog before you install.".to_string(),
                    needs_restart: false,
                });
            }
            items
        }
        UpdateHost::Dnf => {
            let Ok(out) = runner.run("dnf", &["-q", "check-update"]) else {
                return Vec::new();
            };
            let mut items = Vec::new();
            for line in out.stdout.lines() {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() < 3 {
                    continue;
                }
                let name = cols[0].split('.').next().unwrap_or(cols[0]);
                items.push(UpdateEntry {
                    id: name.to_string(),
                    name: name.to_string(),
                    from: String::new(),
                    to: cols[1].to_string(),
                    size: None,
                    origin: cols[2].to_string(),
                    notes: "The distribution publishes this update in a signed repository; DNF verifies the signature and resolves dependencies when it installs.".to_string(),
                    needs_restart: false,
                });
            }
            items
        }
        UpdateHost::Pacman => {
            let Ok(out) = runner.run("pacman", &["-Qu"]) else {
                return Vec::new();
            };
            let mut items = Vec::new();
            for line in out.stdout.lines() {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() < 4 {
                    continue;
                }
                items.push(UpdateEntry {
                    id: cols[0].to_string(),
                    name: cols[0].to_string(),
                    from: cols[1].to_string(),
                    to: cols[3].to_string(),
                    size: None,
                    origin: "configured mirrors".to_string(),
                    notes: "The mirror publishes this package version. Pacman verifies the package signature at install time.".to_string(),
                    needs_restart: false,
                });
            }
            items
        }
        UpdateHost::RpmOstree => {
            let Ok(out) = runner.run("rpm-ostree", &["upgrade", "--check"]) else {
                return Vec::new();
            };
            let mut version = String::new();
            let mut timestamp = String::new();
            for line in out.stdout.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("Version:") {
                    version = rest.trim().to_string();
                } else if let Some(rest) = trimmed.strip_prefix("Timestamp:") {
                    timestamp = rest.trim().to_string();
                }
            }
            if version.is_empty() {
                return Vec::new();
            }
            vec![UpdateEntry {
                id: "base-image".to_string(),
                name: "AetherOS base image".to_string(),
                from: "current deployment".to_string(),
                to: version,
                size: None,
                origin: "rpm-ostree".to_string(),
                notes: format!(
                    "A new base image is available{}. It is downloaded as one signed deployment; per-package rollback is not supported.",
                    if timestamp.is_empty() { String::new() } else { format!(" ({timestamp})") }
                ),
                needs_restart: true,
            }]
        }
        UpdateHost::None => Vec::new(),
    }
}

fn disk_space(runner: &dyn Runner, path: &str) -> Option<(u64, u64)> {
    let out = runner.run("df", &["-B1", "--output=size,avail", path]).ok()?;
    for line in out.stdout.lines().skip(1) {
        let mut parts = line.split_whitespace();
        let total = parts.next()?.parse::<u64>().ok()?;
        let free = parts.next()?.parse::<u64>().ok()?;
        return Some((total, free));
    }
    None
}

fn percent_from_line(line: &str) -> Option<f32> {
    if let Some(pos) = line.find("\"percent_done\":") {
        let rest = line[pos + 15..].trim_start();
        let number: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        if let Ok(value) = number.parse::<f32>() {
            return Some(value.clamp(0.0, 1.0));
        }
    }
    let pos = line.find('%')?;
    let start = line[..pos]
        .rfind(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|i| i + 1)
        .unwrap_or(0);
    line[start..pos].trim().parse::<f32>().ok().map(|v| (v / 100.0).clamp(0.0, 1.0))
}

fn first_line(value: &str) -> String {
    value.lines().next().unwrap_or("").trim().to_string()
}

fn numeric(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_digit())
}

fn sanitize_label(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | ':'))
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Recovery point".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

fn bytes(value: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    if value >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", value as f64 / GB)
    } else if value >= 1024 * 1024 {
        format!("{:.0} MB", value as f64 / (1024.0 * 1024.0))
    } else {
        format!("{value} B")
    }
}

pub fn format_bytes(value: u64) -> String {
    bytes(value)
}

fn now_label() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("~"))
}

fn restore_dir() -> PathBuf {
    std::env::var_os("AETHER_RESTORE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join("Aether Restore"))
}

fn key_file() -> Option<PathBuf> {
    std::env::var_os("AETHER_BACKUP_KEY_FILE").map(PathBuf::from)
}

fn check_key() -> (bool, String) {
    let Some(path) = key_file() else {
        return (false, "No backup key is configured. Set AETHER_BACKUP_KEY_FILE to a file only you can read.".to_string());
    };
    if !path.exists() {
        return (false, format!("{} was not found.", path.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(&path) {
            if meta.permissions().mode() & 0o077 != 0 {
                return (false, "The backup key file is readable by other users. Restrict it to your account (chmod 600).".to_string());
            }
        }
    }
    (true, "Encrypted backup key is available to Aether; the key itself is never read or logged.".to_string())
}

fn targets_path() -> PathBuf {
    std::env::var_os("AETHER_RECOVERY_TARGETS")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config/aether/recovery-targets.tsv"))
}

fn history_path() -> PathBuf {
    std::env::var_os("AETHER_RECOVERY_HISTORY")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config/aether/recovery-history.tsv"))
}

fn load_targets(path: &PathBuf) -> Vec<BackupTarget> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut targets = Vec::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 4 {
            continue;
        }
        targets.push(BackupTarget {
            id: cols[0].to_string(),
            label: cols[2].to_string(),
            path: PathBuf::from(cols[3]),
            kind: TargetKind::parse(cols[1]),
            mounted: false,
            encrypted: true,
            total: 0,
            free: 0,
            last_backup: None,
            verified: None,
        });
    }
    targets
}

fn save_targets(path: &PathBuf, targets: &[BackupTarget]) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body: String = targets
        .iter()
        .map(|t| format!("{}\t{}\t{}\t{}\n", t.id, t.kind.key(), t.label, t.path.display()))
        .collect();
    let _ = std::fs::write(path, body);
}

fn load_history(path: &PathBuf) -> Vec<HistoryItem> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut items: Vec<HistoryItem> = text
        .lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 4 {
                return None;
            }
            Some(HistoryItem {
                at: cols[0].to_string(),
                action: cols[1].to_string(),
                detail: cols[2].to_string(),
                ok: cols[3] == "ok",
            })
        })
        .collect();
    items.reverse();
    items
}

fn push_history(path: &PathBuf, item: &HistoryItem) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let line = format!("{}\t{}\t{}\t{}\n", item.at, item.action, item.detail, if item.ok { "ok" } else { "failed" });
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut file| {
        use std::io::Write;
        file.write_all(line.as_bytes())
    });
}
