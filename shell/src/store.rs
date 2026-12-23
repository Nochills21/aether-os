//! Aether Store package engine.
//!
//! The Store is a front end over package managers that already exist on the
//! system: Flatpak first, then the distribution's native manager (apt, dnf,
//! pacman). It never invents a package ecosystem and never runs an installer
//! from a downloaded file: every mutation goes through the package manager with
//! an application id that came from that manager's own catalog, and the user
//! confirms it first.
//!
//! All work runs on a worker thread and reports through a channel, so the shell
//! never blocks on a download. Every command is built from a fixed argument
//! list; nothing here is a shell string.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};



mod support;



pub use support::{demo_store, self_test};


// ---------------------------------------------------------------------------
// Model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Backend {
    Flatpak,
    Apt,
    Dnf,
    Pacman,
    None,
}

impl Backend {
    pub fn label(self) -> &'static str {
        match self {
            Backend::Flatpak => "Flatpak",
            Backend::Apt => "APT",
            Backend::Dnf => "DNF",
            Backend::Pacman => "Pacman",
            Backend::None => "No backend",
        }
    }

    pub fn sandbox(self) -> &'static str {
        match self {
            Backend::Flatpak => "Sandboxed (bubblewrap via Flatpak)",
            _ => "Not sandboxed (native package)",
        }
    }

    pub fn signature(self) -> &'static str {
        match self {
            Backend::Flatpak => "GPG-verified remote commit, checked by Flatpak at install",
            Backend::Apt => "GPG-signed repository, checked by apt",
            Backend::Dnf => "GPG-signed repository, checked by dnf",
            Backend::Pacman => "Package signature, checked by pacman",
            Backend::None => "No package source",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Category {
    Productivity,
    Education,
    Development,
    Graphics,
    Multimedia,
    Internet,
    Utilities,
    Gaming,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Productivity,
        Category::Education,
        Category::Development,
        Category::Graphics,
        Category::Multimedia,
        Category::Internet,
        Category::Utilities,
        Category::Gaming,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Category::Productivity => "Productivity",
            Category::Education => "Education",
            Category::Development => "Development",
            Category::Graphics => "Graphics",
            Category::Multimedia => "Multimedia",
            Category::Internet => "Internet",
            Category::Utilities => "Utilities",
            Category::Gaming => "Gaming",
        }
    }

    fn index(self) -> usize {
        Category::ALL.iter().position(|c| *c == self).unwrap_or(7)
    }
}

#[derive(Clone, Debug)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub branch: String,
    pub origin: String,
    pub size: Option<u64>,
    pub installed: bool,
    pub installed_version: Option<String>,
    pub category: Category,
    pub publisher: Option<String>,
    pub description: String,
}

impl Package {
    pub fn version_label(&self) -> String {
        let installed = self.installed_version.clone().unwrap_or_else(|| self.version.clone());
        if self.installed && !self.version.is_empty() && self.version != installed {
            format!("{installed} -> {}", self.version)
        } else if installed.is_empty() {
            "unknown".to_string()
        } else {
            installed
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Remote {
    pub name: String,
    pub url: String,
    pub options: String,
}

#[derive(Clone, Debug, Default)]
pub struct Detail {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub publisher: Option<String>,
    pub version: String,
    pub origin: String,
    pub runtime: Option<String>,
    pub sdk: Option<String>,
    pub installed_size: Option<String>,
    pub download_size: Option<String>,
    pub permissions: Vec<String>,
    pub filesystem: Vec<String>,
    pub network: bool,
    pub camera: bool,
    pub microphone: bool,
    pub sandbox: String,
    pub signature: String,
    pub trusted: bool,
    /// Repository that provides the candidate version (apt policy URL).
    pub repository: Option<String>,
    pub dependencies: Vec<String>,
    pub notes: Vec<String>,
    /// Where this detail came from: "flatpak info", "catalog copy", ...
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct HistoryItem {
    pub id: String,
    pub name: String,
    pub action: String,
    pub at: u64,
    pub ok: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Home,
    Installed,
    Updates,
    History,
    Repositories,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::Home,
        Section::Installed,
        Section::Updates,
        Section::History,
        Section::Repositories,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Section::Home => "Home",
            Section::Installed => "Installed",
            Section::Updates => "Updates",
            Section::History => "History",
            Section::Repositories => "Repositories",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    Install,
    Remove,
    Update,
    UpdateAll,
    RemoteAdd,
    RemoteRemove,
}

impl JobKind {
    pub fn action(self) -> &'static str {
        match self {
            JobKind::Install => "install",
            JobKind::Remove => "remove",
            JobKind::Update => "update",
            JobKind::UpdateAll => "update",
            JobKind::RemoteAdd => "repository add",
            JobKind::RemoteRemove => "repository remove",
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
    pub progress: f32,
    pub status: JobStatus,
    pub log: Vec<String>,
    pub started: Instant,
    pub cancellable: bool,
    /// True once the post-mutation refresh has been started for this job.
    pub refreshed: bool,
}

impl Job {
    pub fn finished(&self) -> bool {
        !matches!(self.status, JobStatus::Running)
    }
}

// ---------------------------------------------------------------------------
// Runner: the only place processes are started
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct RunOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub trait Runner: Send + Sync {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String>;
    /// Read-only capability check for a direct kernel interface. Scripted
    /// runners default to false so tests never inspect or mutate host devices.
    fn can_write_file(&self, _path: &Path) -> bool {
        false
    }
    /// Write through the runner boundary. The real runner is the only default
    /// implementation allowed to write to a system path.
    fn write_file(&self, _path: &Path, _contents: &str) -> Result<(), String> {
        Err("this runner does not allow direct file writes".into())
    }
    /// Stream merged stdout/stderr lines. Returns the exit code (130 when the
    /// cancel flag stopped it).
    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String>;
}

pub struct RealRunner;

impl Runner for RealRunner {
    fn can_write_file(&self, path: &Path) -> bool {
        std::fs::OpenOptions::new().write(true).open(path).is_ok()
    }

    fn write_file(&self, path: &Path, contents: &str) -> Result<(), String> {
        std::fs::write(path, contents).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String> {
        let output = Command::new(program)
            .args(args)
            .env("DEBIAN_FRONTEND", "noninteractive")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("{program}: {error}"))?;
        Ok(RunOutput {
            code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }

    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        let mut child = Command::new(program)
            .args(args)
            .env("DEBIAN_FRONTEND", "noninteractive")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("{program}: {error}"))?;
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        if let Some(stdout) = child.stdout.take() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    let _ = tx.send(line);
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    let _ = tx.send(line);
                }
            });
        }
        drop(tx);
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(130);
            }
            match rx.recv_timeout(Duration::from_millis(60)) {
                Ok(line) => on_line(&line),
                Err(RecvTimeoutError::Timeout) => {
                    if let Ok(Some(status)) = child.try_wait() {
                        while let Ok(line) = rx.try_recv() {
                            on_line(&line);
                        }
                        return Ok(status.code().unwrap_or(-1));
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let status = child.wait().map_err(|error| error.to_string())?;
                    return Ok(status.code().unwrap_or(-1));
                }
            }
        }
    }
}

/// Deterministic runner used by `--test-store`. It is compiled into the binary
/// so the state machine can be exercised without touching the host's packages.
pub struct ScriptRunner {
    scripted: Mutex<Vec<Scripted>>,
    calls: Mutex<Vec<String>>,
}

pub struct Scripted {
    pub contains: String,
    pub output: RunOutput,
    pub stream: Vec<String>,
    pub delay_ms: u64,
}

impl ScriptRunner {
    pub fn new() -> Self {
        Self { scripted: Mutex::new(Vec::new()), calls: Mutex::new(Vec::new()) }
    }

    /// Every program and argument list that was asked of this runner, in order.
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    pub fn add(&self, contains: &str, code: i32, stdout: &str) {
        self.scripted.lock().unwrap().push(Scripted {
            contains: contains.to_string(),
            output: RunOutput { code, stdout: stdout.to_string(), stderr: String::new() },
            stream: Vec::new(),
            delay_ms: 0,
        });
    }

    pub fn add_stream(&self, contains: &str, code: i32, lines: &[&str], delay_ms: u64) {
        self.scripted.lock().unwrap().push(Scripted {
            contains: contains.to_string(),
            output: RunOutput { code, stdout: String::new(), stderr: String::new() },
            stream: lines.iter().map(|l| l.to_string()).collect(),
            delay_ms,
        });
    }

    fn find(&self, program: &str, args: &[&str]) -> Option<(RunOutput, Vec<String>, u64)> {
        let haystack = format!("{program} {}", args.join(" "));
        let list = self.scripted.lock().unwrap();
        list.iter()
            .find(|entry| haystack.contains(&entry.contains))
            .map(|entry| (entry.output.clone(), entry.stream.clone(), entry.delay_ms))
    }
}

impl Runner for ScriptRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<RunOutput, String> {
        self.calls.lock().unwrap().push(format!("{program} {}", args.join(" ")).trim().to_string());
        match self.find(program, args) {
            Some((output, _, _)) => Ok(output),
            None => Err(format!("{program}: not scripted for {args:?}")),
        }
    }

    fn run_stream(
        &self,
        program: &str,
        args: &[&str],
        cancel: &AtomicBool,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<i32, String> {
        self.calls.lock().unwrap().push(format!("{program} {}", args.join(" ")).trim().to_string());
        let (output, stream, delay) = match self.find(program, args) {
            Some(entry) => entry,
            None => return Err(format!("{program}: not scripted for {args:?}")),
        };
        for line in &stream {
            if cancel.load(Ordering::Relaxed) {
                return Ok(130);
            }
            on_line(line);
            if delay > 0 {
                std::thread::sleep(Duration::from_millis(delay));
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(130);
        }
        Ok(output.code)
    }
}

// ---------------------------------------------------------------------------
// Events and the store itself
// ---------------------------------------------------------------------------

pub enum Event {
    Line(String),
    Progress(f32),
    Catalog { installed: Vec<Package>, updates: Vec<Package> },
    Remotes(Vec<Remote>),
    Search(Vec<Package>),
    Detail(Box<Detail>),
    Finished { ok: bool, message: String, code: i32 },
}

pub struct Store {
    pub backend: Backend,
    pub backend_note: String,
    pub catalog: Vec<Package>,
    pub installed: Vec<Package>,
    pub updates: Vec<Package>,
    pub remotes: Vec<Remote>,
    pub history: Vec<HistoryItem>,
    pub detail: Option<Detail>,
    pub job: Option<Job>,
    pub search: String,
    pub section: Section,
    pub category: Option<Category>,
    pub selected: Option<String>,
    pub only_sandboxed: bool,
    pub last_error: Option<String>,
    pub loaded: bool,
    pub loading: bool,
    pub search_pending: bool,
    /// Last query sent to the package manager's own search (APT only).
    pub remote_query: Option<String>,
    pub completed: Option<(String, bool, String)>,
    remote_ids: Vec<String>,
    rx: Option<Receiver<Event>>,
    cancel: Arc<AtomicBool>,
    runner: Arc<dyn Runner>,
    history_path: PathBuf,
    jobs: Mutex<usize>,
    textures: HashMap<String, Option<eframe::egui::TextureHandle>>,
}

impl Store {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let (backend, note) = detect_backend(runner.as_ref());
        let mut store = Self {
            backend,
            backend_note: note,
            catalog: featured_catalog(),
            installed: Vec::new(),
            updates: Vec::new(),
            remotes: Vec::new(),
            history: read_history(),
            detail: None,
            job: None,
            search: String::new(),
            section: Section::Home,
            category: None,
            selected: None,
            only_sandboxed: false,
            last_error: None,
            loaded: false,
            loading: false,
            search_pending: false,
            remote_query: None,
            completed: None,
            remote_ids: Vec::new(),
            rx: None,
            cancel: Arc::new(AtomicBool::new(false)),
            runner,
            history_path: default_history_path(),
            jobs: Mutex::new(0),
            textures: HashMap::new(),
        };
        store.refresh();
        store
    }

    pub fn available(&self) -> bool {
        self.backend != Backend::None
    }

    fn spawn(&mut self, task: impl FnOnce(Sender<Event>, Arc<dyn Runner>) + Send + 'static) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        let runner = self.runner.clone();
        std::thread::spawn(move || task(tx, runner));
    }

    pub fn refresh(&mut self) {
        if !self.available() {
            return;
        }
        if self.rx.is_some() && self.job.as_ref().is_some_and(|j| !j.finished()) {
            return;
        }
        let backend = self.backend;
        self.spawn(move |tx, runner| {
            let installed = list_installed(backend, runner.as_ref());
            let updates = list_updates(backend, runner.as_ref());
            let _ = tx.send(Event::Catalog { installed, updates });
            let _ = tx.send(Event::Remotes(list_remotes(backend, runner.as_ref())));
        });
    }

    /// Ask the package manager for packages that match a search term. APT is
    /// the only backend with a searchable remote index; other backends filter
    /// the local catalog only. Returns true when a query was started or cleared.
    pub fn request_search(&mut self, query: &str) -> bool {
        if self.backend != Backend::Apt {
            return false;
        }
        let trimmed = query.trim();
        if trimmed.is_empty() {
            if self.remote_query.is_some() || !self.remote_ids.is_empty() {
                self.drop_remote_results();
                self.remote_query = None;
                return true;
            }
            return false;
        }
        if !valid_search_query(trimmed) || self.remote_query.as_deref() == Some(trimmed) {
            return false;
        }
        if self.search_pending
            || self.rx.is_some()
            || self.job.as_ref().is_some_and(|job| !job.finished())
        {
            return false;
        }
        self.remote_query = Some(trimmed.to_string());
        self.search_pending = true;
        let term = trimmed.to_string();
        self.spawn(move |tx, runner| {
            let found = search_apt(runner.as_ref(), &term).unwrap_or_default();
            let _ = tx.send(Event::Search(found));
        });
        true
    }

    fn drop_remote_results(&mut self) {
        let old = std::mem::take(&mut self.remote_ids);
        self.catalog.retain(|p| !old.contains(&p.id) || p.installed);
    }

    pub fn poll(&mut self) -> bool {
        let Some(rx) = self.rx.take() else { return false };
        let mut applied = false;
        let mut finished = false;
        loop {
            match rx.try_recv() {
                Ok(Event::Line(line)) => {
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
                    applied = true;
                }
                Ok(Event::Progress(percent)) => {
                    if let Some(job) = &mut self.job {
                        job.progress = job.progress.max(percent);
                    }
                    applied = true;
                }
                Ok(Event::Catalog { installed, updates }) => {
                    self.installed = installed;
                    self.updates = updates;
                    self.merge_catalog();
                    self.loaded = true;
                    applied = true;
                }
                Ok(Event::Remotes(remotes)) => {
                    self.remotes = remotes;
                    applied = true;
                }
                Ok(Event::Search(found)) => {
                    self.drop_remote_results();
                    for mut package in found {
                        if self.catalog.iter().any(|p| p.id == package.id) {
                            continue;
                        }
                        if let Some(installed) = self.installed.iter().find(|p| p.id == package.id) {
                            package.installed = true;
                            package.installed_version = Some(
                                installed
                                    .installed_version
                                    .clone()
                                    .unwrap_or_else(|| installed.version.clone()),
                            );
                        }
                        self.remote_ids.push(package.id.clone());
                        self.catalog.push(package);
                    }
                    self.search_pending = false;
                    applied = true;
                }
                Ok(Event::Detail(detail)) => {
                    self.detail = Some(*detail);
                    applied = true;
                }
                Ok(Event::Finished { ok, message, code }) => {
                    let cancelled = code == 130 || self.cancel.load(Ordering::Relaxed);
                    if self.job.is_some() {
                        self.completed = self
                            .job
                            .as_ref()
                            .map(|job| (job.name.clone(), ok, job.kind.action().to_string()));
                    }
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
                            id: job.id.clone(),
                            name: job.name.clone(),
                            action: job.kind.action().to_string(),
                            at: now_secs(),
                            ok,
                        };
                        push_history(&self.history_path, &item);
                        self.history.insert(0, item);
                        if self.history.len() > 80 {
                            self.history.truncate(80);
                        }
                    }
                    if !ok {
                        self.last_error = Some(message);
                    }
                    finished = true;
                    applied = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    finished = true;
                    break;
                }
            }
        }
        if finished {
            self.loading = false;
            self.search_pending = false;
            self.cancel.store(false, Ordering::Relaxed);
            if let Some(job) = &mut self.job {
                if matches!(job.status, JobStatus::Running) {
                    job.status = JobStatus::Failed("worker stopped unexpectedly".into());
                }
            }
            // Refresh installed state after a mutation so cards tell the truth.
            // The flag keeps a completed refresh from starting another one.
            let need_refresh = self.job.as_ref().is_some_and(|job| {
                job.finished()
                    && !job.refreshed
                    && matches!(job.kind, JobKind::Install | JobKind::Remove | JobKind::Update | JobKind::UpdateAll)
            });
            if need_refresh {
                if let Some(job) = &mut self.job {
                    job.refreshed = true;
                }
                self.refresh();
            }
        } else {
            self.rx = Some(rx);
        }
        applied
    }

    fn merge_catalog(&mut self) {
        let installed_ids: HashMap<String, String> = self
            .installed
            .iter()
            .map(|p| (p.id.clone(), p.version.clone()))
            .collect();
        let update_ids: HashMap<String, String> = self.updates.iter().map(|p| (p.id.clone(), p.version.clone())).collect();
        for package in self.catalog.iter_mut() {
            if let Some(version) = installed_ids.get(&package.id) {
                package.installed = true;
                package.installed_version = Some(version.clone());
            } else {
                // A package removed since the last refresh must stop claiming
                // to be installed.
                package.installed = false;
                package.installed_version = None;
            }
            if let Some(version) = update_ids.get(&package.id) {
                package.version = version.clone();
            }
        }
        // Installed packages that are not in the editorial catalog join it, so
        // every installed application is visible and manageable.
        for package in &self.installed {
            if !self.catalog.iter().any(|p| p.id == package.id) {
                self.catalog.push(package.clone());
            }
        }
    }

    // -- package lookups ---------------------------------------------------

    pub fn package(&self, id: &str) -> Option<&Package> {
        self.catalog.iter().find(|p| p.id == id)
    }

    pub fn category_count(&self, category: Category) -> usize {
        self.catalog.iter().filter(|p| p.category == category).count()
    }

    pub fn filtered(&self) -> Vec<&Package> {
        let needle = self.search.trim().to_lowercase();
        let mut items: Vec<&Package> = self
            .catalog
            .iter()
            .filter(|_| !self.only_sandboxed || self.backend == Backend::Flatpak)
            .filter(|p| self.category.map_or(true, |c| p.category == c))
            .filter(|p| {
                needle.is_empty()
                    || p.name.to_lowercase().contains(&needle)
                    || p.id.to_lowercase().contains(&needle)
                    || p.summary.to_lowercase().contains(&needle)
            })
            .filter(|p| match self.section {
                Section::Installed => p.installed,
                Section::Updates => self.updates.iter().any(|u| u.id == p.id),
                _ => true,
            })
            .collect();
        items.sort_by(|a, b| {
            b.installed
                .cmp(&a.installed)
                .then_with(|| a.category.name().cmp(b.category.name()))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        items
    }

    pub fn has_update(&self, id: &str) -> bool {
        self.updates.iter().any(|u| u.id == id)
    }

    /// Catalog lookup for the assistant. Returns the best match; installing it
    /// still goes through the Store's confirmation dialog.
    pub fn suggest(&self, query: &str) -> Option<(String, String)> {
        let needle = query.to_lowercase();
        let mut best: Option<(&Package, usize)> = None;
        for package in &self.catalog {
            let mut score = 0usize;
            for word in needle.split_whitespace() {
                if word.len() < 3 {
                    continue;
                }
                if package.name.to_lowercase().contains(word) {
                    score += 3;
                }
                if package.summary.to_lowercase().contains(word) {
                    score += 1;
                }
                if package.id.to_lowercase().contains(word) {
                    score += 2;
                }
            }
            if score > 0 && best.map_or(true, |(_, best)| score > best) {
                best = Some((package, score));
            }
        }
        best.map(|(package, _)| (package.id.clone(), package.name.clone()))
    }

    // -- detail ------------------------------------------------------------

    pub fn open(&mut self, id: &str) {
        self.selected = Some(id.to_string());
        self.load_detail(id);
    }

    pub fn close_detail(&mut self) {
        self.selected = None;
        self.detail = None;
    }

    fn load_detail(&mut self, id: &str) {
        let Some(package) = self.package(id).cloned() else { return };
        // Immediate, honest metadata from the editorial catalog; backend data
        // replaces it when the package manager answers.
        let mut detail = Detail {
            id: package.id.clone(),
            name: package.name.clone(),
            summary: package.summary.clone(),
            description: package.description.clone(),
            publisher: package.publisher.clone(),
            version: package.version.clone(),
            origin: package.origin.clone(),
            sandbox: self.backend.sandbox().to_string(),
            signature: self.backend.signature().to_string(),
            trusted: self.available(),
            source: "catalog copy".to_string(),
            ..Detail::default()
        };
        if self.backend == Backend::Flatpak {
            detail.permissions = vec!["Reading permissions from Flatpak...".into()];
        } else if self.backend == Backend::Apt {
            detail.permissions = vec![
                "Native package: full user filesystem".into(),
                "No sandbox namespace".into(),
            ];
        }
        self.detail = Some(detail);
        if !self.available() {
            return;
        }
        let backend = self.backend;
        let id_owned = id.to_string();
        let known = self.package(id).cloned();
        self.spawn(move |tx, runner| {
            let mut detail = match backend {
                Backend::Flatpak => flatpak_detail(runner.as_ref(), &id_owned, known.as_ref()),
                Backend::Apt => apt_detail(runner.as_ref(), &id_owned, known.as_ref()),
                _ => Detail::default(),
            };
            detail.id = id_owned;
            let _ = tx.send(Event::Detail(Box::new(detail)));
            let _ = tx.send(Event::Finished { ok: true, message: "detail".into(), code: 0 });
        });
    }

    // -- mutations ---------------------------------------------------------

    fn start_job(&mut self, kind: JobKind, id: &str, name: &str) -> bool {
        if !self.available() {
            self.last_error = Some("No package backend is available on this system.".into());
            return false;
        }
        if self.job.as_ref().is_some_and(|job| !job.finished()) {
            self.last_error = Some("Another package operation is still running.".into());
            return false;
        }
        self.cancel.store(false, Ordering::Relaxed);
        self.job = Some(Job {
            kind,
            id: id.to_string(),
            name: name.to_string(),
            progress: 0.0,
            status: JobStatus::Running,
            log: Vec::new(),
            started: Instant::now(),
            cancellable: true,
            refreshed: false,
        });
        *self.jobs.lock().unwrap() += 1;
        true
    }

    pub fn install(&mut self, id: &str) -> bool {
        if !valid_package_id(id) {
            self.last_error = Some(format!("Invalid package id: {id}"));
            return false;
        }
        let Some(package) = self.package(id).cloned() else { return false };
        if package.installed {
            self.last_error = Some(format!("{} is already installed.", package.name));
            return false;
        }
        if !self.start_job(JobKind::Install, id, &package.name) {
            return false;
        }
        let backend = self.backend;
        let cancel = self.cancel.clone();
        let tx = self.begin_stream();
        let remote = if package.origin.is_empty() { "flathub".to_string() } else { package.origin.clone() };
        let id = id.to_string();
        self.run_stream_job(tx, cancel, move |runner, tx, cancel| match backend {
            Backend::Flatpak => {
                let args = ["install", "-y", "--noninteractive", remote.as_str(), id.as_str()];
                stream_command(runner, "flatpak", &args, cancel, tx)
            }
            Backend::Apt => stream_command_priv(runner, "apt-get", &["-y", "install", id.as_str()], cancel, tx),
            Backend::Dnf => stream_command_priv(runner, "dnf", &["-y", "install", id.as_str()], cancel, tx),
            Backend::Pacman => stream_command_priv(runner, "pacman", &["-S", "--noconfirm", id.as_str()], cancel, tx),
            Backend::None => Err("No package backend is available on this system.".into()),
        });
        true
    }

    pub fn remove(&mut self, id: &str) -> bool {
        if !valid_package_id(id) {
            self.last_error = Some(format!("Invalid package id: {id}"));
            return false;
        }
        let Some(package) = self.package(id).cloned() else { return false };
        if !self.start_job(JobKind::Remove, id, &package.name) {
            return false;
        }
        let backend = self.backend;
        let cancel = self.cancel.clone();
        let tx = self.begin_stream();
        let id = id.to_string();
        self.run_stream_job(tx, cancel, move |runner, tx, cancel| match backend {
            Backend::Flatpak => stream_command(runner, "flatpak", &["uninstall", "-y", id.as_str()], cancel, tx),
            Backend::Apt => stream_command_priv(runner, "apt-get", &["-y", "remove", id.as_str()], cancel, tx),
            Backend::Dnf => stream_command_priv(runner, "dnf", &["-y", "remove", id.as_str()], cancel, tx),
            Backend::Pacman => stream_command_priv(runner, "pacman", &["-R", "--noconfirm", id.as_str()], cancel, tx),
            Backend::None => Err("No package backend is available on this system.".into()),
        });
        true
    }

    pub fn update(&mut self, id: &str) -> bool {
        if !valid_package_id(id) {
            self.last_error = Some(format!("Invalid package id: {id}"));
            return false;
        }
        let name = self.package(id).map(|p| p.name.clone()).unwrap_or_else(|| id.to_string());
        if !self.start_job(JobKind::Update, id, &name) {
            return false;
        }
        let backend = self.backend;
        let cancel = self.cancel.clone();
        let tx = self.begin_stream();
        let id = id.to_string();
        self.run_stream_job(tx, cancel, move |runner, tx, cancel| match backend {
            Backend::Flatpak => stream_command(runner, "flatpak", &["update", "-y", id.as_str()], cancel, tx),
            Backend::Apt => stream_command_priv(runner, "apt-get", &["-y", "install", "--only-upgrade", id.as_str()], cancel, tx),
            Backend::Dnf => stream_command_priv(runner, "dnf", &["-y", "upgrade", id.as_str()], cancel, tx),
            Backend::Pacman => stream_command_priv(runner, "pacman", &["-S", "--noconfirm", id.as_str()], cancel, tx),
            Backend::None => Err("No package backend is available on this system.".into()),
        });
        true
    }

    pub fn update_all(&mut self) -> bool {
        if !self.start_job(JobKind::UpdateAll, "", "All updates") {
            return false;
        }
        let backend = self.backend;
        let cancel = self.cancel.clone();
        let tx = self.begin_stream();
        self.run_stream_job(tx, cancel, move |runner, tx, cancel| match backend {
            Backend::Flatpak => stream_command(runner, "flatpak", &["update", "-y"], cancel, tx),
            Backend::Apt => stream_command_priv(runner, "apt-get", &["-y", "upgrade"], cancel, tx),
            Backend::Dnf => stream_command_priv(runner, "dnf", &["-y", "upgrade"], cancel, tx),
            Backend::Pacman => stream_command_priv(runner, "pacman", &["-Syu", "--noconfirm"], cancel, tx),
            Backend::None => Err("No package backend is available on this system.".into()),
        });
        true
    }

    pub fn add_flathub(&mut self) -> bool {
        if self.backend != Backend::Flatpak || self.remotes.iter().any(|r| r.name == "flathub") {
            return false;
        }
        if !self.start_job(JobKind::RemoteAdd, "flathub", "Flathub") {
            return false;
        }
        let cancel = self.cancel.clone();
        let tx = self.begin_stream();
        self.run_stream_job(tx, cancel, move |runner, tx, cancel| {
            stream_command(
                runner,
                "flatpak",
                &[
                    "remote-add",
                    "--if-not-exists",
                    "flathub",
                    "https://flathub.org/repo/flathub.flatpakrepo",
                ],
                cancel,
                tx,
            )
        });
        true
    }

    pub fn remove_remote(&mut self, name: &str) -> bool {
        if !valid_remote_name(name) || name == "flathub-appstream" {
            return false;
        }
        if !self.start_job(JobKind::RemoteRemove, name, name) {
            return false;
        }
        let cancel = self.cancel.clone();
        let tx = self.begin_stream();
        let remote = name.to_string();
        self.run_stream_job(tx, cancel, move |runner, tx, cancel| {
            stream_command(runner, "flatpak", &["remote-delete", remote.as_str()], cancel, tx)
        });
        true
    }

    pub fn cancel_job(&mut self) {
        if self.job.as_ref().is_some_and(|j| !j.finished()) {
            self.cancel.store(true, Ordering::Relaxed);
            if let Some(job) = &mut self.job {
                job.status = JobStatus::Cancelled;
            }
        }
    }

    pub fn clear_job(&mut self) {
        if self.job.as_ref().is_some_and(|j| j.finished()) {
            self.job = None;
        }
    }

    fn begin_stream(&mut self) -> Sender<Event> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        tx
    }

    fn run_stream_job(
        &mut self,
        tx: Sender<Event>,
        cancel: Arc<AtomicBool>,
        task: impl FnOnce(&dyn Runner, &Sender<Event>, &AtomicBool) -> Result<i32, String> + Send + 'static,
    ) {
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            let mut last_error = String::new();
            let result = task(runner.as_ref(), &tx, &cancel);
            let (ok, code, message) = match result {
                Ok(code) => (
                    code == 0,
                    code,
                    if code == 0 {
                        String::new()
                    } else if code == 130 {
                        "Cancelled".to_string()
                    } else {
                        format!("Package manager exited with status {code}")
                    },
                ),
                Err(error) => (false, -1, error),
            };
            if !ok && message.is_empty() {
                last_error.push_str("Operation failed");
            }
            let _ = tx.send(Event::Finished { ok, message: if message.is_empty() { last_error } else { message }, code });
        });
    }

    /// Lazily load and cache a shipped screenshot for an application. `None`
    /// means no asset ships for it; the UI then draws an honest preview card.
    pub fn screenshot(&mut self, ctx: &eframe::egui::Context, id: &str) -> Option<eframe::egui::TextureHandle> {
        if let Some(entry) = self.textures.get(id) {
            return entry.clone();
        }
        let texture = load_screenshot(ctx, id);
        self.textures.insert(id.to_string(), texture.clone());
        texture
    }

    pub fn take_completion(&mut self) -> Option<(String, bool, String)> {
        self.completed.take()
    }

    pub fn operations(&self) -> usize {
        *self.jobs.lock().unwrap()
    }

    /// Short human label for the monitor and other panels: what the Aether
    /// Store is doing right now.
    pub fn status_label(&self) -> String {
        match &self.job {
            Some(job) => match job.status {
                JobStatus::Running => format!("{} running {:.0}%", job.name, job.progress * 100.0),
                JobStatus::Done => format!("{} done", job.name),
                JobStatus::Failed(ref error) => format!("{} failed: {}", job.name, error),
                JobStatus::Cancelled => format!("{} cancelled", job.name),
            },
            None => "idle".to_string(),
        }
    }
}

fn stream_command(
    runner: &dyn Runner,
    program: &str,
    args: &[&str],
    cancel: &AtomicBool,
    tx: &Sender<Event>,
) -> Result<i32, String> {
    let seen: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let total: Mutex<Option<u64>> = Mutex::new(None);
    let got: Mutex<u64> = Mutex::new(0);
    let code = runner.run_stream(program, args, cancel, &mut |line| {
        let _ = tx.send(Event::Line(line.to_string()));
        if let Some(percent) = percent_from_line(line) {
            let _ = tx.send(Event::Progress(percent));
        }
        if let Some(bytes) = apt_need_bytes(line) {
            *total.lock().unwrap() = Some(bytes);
        }
        if let Some(bytes) = apt_get_bytes(line) {
            let mut got = got.lock().unwrap();
            *got += bytes;
            if let Some(total) = *total.lock().unwrap() {
                if total > 0 {
                    let fraction = (*got as f32 / total as f32 * 0.9).clamp(0.0, 0.9);
                    let _ = tx.send(Event::Progress(fraction));
                }
            }
        }
        let mut seen = seen.lock().unwrap();
        seen.push(line.to_string());
        if seen.len() > 200 {
            seen.remove(0);
        }
    })?;
    if code == 0 || code == 130 {
        return Ok(code);
    }
    let lines = seen.lock().unwrap().clone();
    Err(classify_failure(code, &lines))
}

/// Run a package manager command that needs administrator rights. Root runs
/// the command directly; a normal user goes through `pkexec` (polkit prompt).
/// When neither is available the action is refused before any process starts.
fn stream_command_priv(
    runner: &dyn Runner,
    program: &str,
    args: &[&str],
    cancel: &AtomicBool,
    tx: &Sender<Event>,
) -> Result<i32, String> {
    match privilege_mode(runner) {
        Privilege::Root => stream_command(runner, program, args, cancel, tx),
        Privilege::Pkexec => {
            let mut full = Vec::with_capacity(args.len() + 2);
            full.push(program);
            full.extend_from_slice(args);
            stream_command(runner, "pkexec", &full, cancel, tx)
        }
        Privilege::None => Err(
            "Administrator authentication is not available (pkexec is missing).".to_string(),
        ),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Privilege {
    Root,
    Pkexec,
    None,
}

#[cfg(unix)]
fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(unix))]
fn is_root() -> bool {
    false
}

/// How this process can obtain root for a package mutation.
pub fn privilege_mode(runner: &dyn Runner) -> Privilege {
    if is_root() {
        return Privilege::Root;
    }
    if let Ok(output) = runner.run("pkexec", &["--version"]) {
        if output.code == 0 {
            return Privilege::Pkexec;
        }
    }
    Privilege::None
}

/// Package ids are passed as one argv element. Reject anything that is not a
/// plain package name so a value can never look like an option or a shell
/// fragment.
pub fn valid_package_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.starts_with('-')
        && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'))
}

pub fn valid_remote_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

pub fn valid_search_query(query: &str) -> bool {
    let trimmed = query.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 64
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '+' | '.' | '-' | '_'))
        && trimmed.split_whitespace().all(|word| !word.starts_with('-'))
}

/// Turn a failed package-manager run into a message a user can act on.
pub fn classify_failure(code: i32, lines: &[String]) -> String {
    let text = lines.join("\n").to_lowercase();
    let has = |needle: &str| text.contains(needle);
    if has("request dismissed") || has("not authorized") || has("error executing command as another user") {
        return "Authentication was cancelled or refused.".to_string();
    }
    if code == 126 {
        return "Authentication was cancelled or refused.".to_string();
    }
    if code == 127 && has("pkexec") {
        return "Authentication failed: pkexec could not run the package manager.".to_string();
    }
    if has("could not get lock")
        || has("unable to acquire the dpkg frontend lock")
        || has("is another process using it")
        || has("waiting for cache lock")
    {
        return "The package manager is busy. Wait for the other install or update to finish, then try again.".to_string();
    }
    if has("temporary failure resolving")
        || has("could not resolve")
        || has("failed to fetch")
        || has("network is unreachable")
        || has("unable to connect")
        || has("connection failed")
    {
        return "No network connection to the package repository. Check the network and try again.".to_string();
    }
    if has("unable to locate package") {
        return "Package not found in the configured repositories.".to_string();
    }
    if has("dpkg was interrupted") {
        return "A previous package operation was interrupted. Run 'dpkg --configure -a' first.".to_string();
    }
    if has("you don't have enough free space") || has("no space left on device") {
        return "Not enough free disk space for this package.".to_string();
    }
    if has("unmet dependencies") || has("has unmet dependencies") {
        return "The package has unmet dependencies that cannot be installed.".to_string();
    }
    let error_line = lines
        .iter()
        .rev()
        .map(|line| line.trim())
        .find(|line| line.starts_with("E: ") || line.starts_with("Error:"));
    match error_line {
        Some(line) => format!("Package manager failed: {line}"),
        None => format!("Package manager exited with status {code}"),
    }
}

/// Total download size from apt-get's "Need to get 1,234 kB of archives."
pub fn apt_need_bytes(line: &str) -> Option<u64> {
    let line = line.trim();
    let rest = line.strip_prefix("Need to get ")?;
    let mut parts = rest.split_whitespace();
    let number = parts.next()?;
    let unit = parts.next().unwrap_or("");
    parse_byte_amount(&format!("{number}{unit}"))
}

fn parse_byte_amount(value: &str) -> Option<u64> {
    let cleaned = value.replace(',', "");
    let digits_end = cleaned
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(cleaned.len());
    let number: f64 = cleaned[..digits_end].parse().ok()?;
    let unit = cleaned[digits_end..].trim();
    let factor = match unit {
        "B" | "" => 1.0,
        "kB" | "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((number * factor) as u64)
}

/// Downloaded bytes in an apt-get line: "Get:1 http://... hello 2.10 [56.8 kB]".
pub fn apt_get_bytes(line: &str) -> Option<u64> {
    let line = line.trim();
    if !line.starts_with("Get:") {
        return None;
    }
    let start = line.rfind('[')?;
    let end = line[start..].find(']')? + start;
    parse_byte_amount(line[start + 1..end].trim())
}

// ---------------------------------------------------------------------------
// Backend detection and commands
// ---------------------------------------------------------------------------

fn detect_backend(runner: &dyn Runner) -> (Backend, String) {
    for (program, backend) in [
        ("flatpak", Backend::Flatpak),
        ("apt-get", Backend::Apt),
        ("dnf", Backend::Dnf),
        ("pacman", Backend::Pacman),
    ] {
        if let Ok(output) = runner.run(program, &["--version"]) {
            if output.code == 0 {
                let first = output.stdout.lines().next().unwrap_or("").trim().to_string();
                return (backend, if first.is_empty() { backend.label().to_string() } else { first });
            }
        }
    }
    (
        Backend::None,
        "No package backend found (looked for flatpak, apt-get, dnf, pacman).".to_string(),
    )
}

fn list_installed(backend: Backend, runner: &dyn Runner) -> Vec<Package> {
    match backend {
        Backend::Flatpak => runner
            .run("flatpak", &["list", "--app", "--columns=application,name,version,branch,origin,size"])
            .map(|out| parse_flatpak_rows(&out.stdout, Category::Utilities))
            .unwrap_or_default(),
        Backend::Apt => runner
            .run("dpkg-query", &["-W", "-f=${Package}\\t${Version}\\t${Installed-Size}\\n"])
            .map(|out| {
                out.stdout
                    .lines()
                    .filter_map(|line| {
                        let mut parts = line.split('\t');
                        let id = parts.next()?.trim().to_string();
                        let version = parts.next().unwrap_or("").trim().to_string();
                        let kb: u64 = parts.next().unwrap_or("0").trim().parse().unwrap_or(0);
                        if id.is_empty() {
                            return None;
                        }
                        Some(Package {
                            name: id.clone(),
                            id,
                            summary: String::new(),
                            version: version.clone(),
                            branch: String::new(),
                            origin: "apt".into(),
                            size: Some(kb * 1024),
                            installed: true,
                            installed_version: Some(version),
                            category: Category::Utilities,
                            publisher: None,
                            description: String::new(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Backend::Dnf => runner
            .run("rpm", &["-qa", "--qf", "%{NAME}\\t%{VERSION}\\t%{SIZE}\\n"])
            .map(|out| {
                out.stdout
                    .lines()
                    .filter_map(|line| {
                        let mut parts = line.split('\t');
                        let id = parts.next()?.trim().to_string();
                        let version = parts.next().unwrap_or("").trim().to_string();
                        let size: u64 = parts.next().unwrap_or("0").trim().parse().unwrap_or(0);
                        if id.is_empty() {
                            return None;
                        }
                        Some(Package {
                            name: id.clone(),
                            id,
                            summary: String::new(),
                            version: version.clone(),
                            branch: String::new(),
                            origin: "dnf".into(),
                            size: Some(size),
                            installed: true,
                            installed_version: Some(version),
                            category: Category::Utilities,
                            publisher: None,
                            description: String::new(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Backend::Pacman => runner
            .run("pacman", &["-Q"])
            .map(|out| {
                out.stdout
                    .lines()
                    .filter_map(|line| {
                        let (id, version) = line.split_once(' ')?;
                        Some(Package {
                            name: id.to_string(),
                            id: id.to_string(),
                            summary: String::new(),
                            version: version.to_string(),
                            branch: String::new(),
                            origin: "pacman".into(),
                            size: None,
                            installed: true,
                            installed_version: Some(version.to_string()),
                            category: Category::Utilities,
                            publisher: None,
                            description: String::new(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Backend::None => Vec::new(),
    }
}

fn list_updates(backend: Backend, runner: &dyn Runner) -> Vec<Package> {
    match backend {
        Backend::Flatpak => runner
            .run(
                "flatpak",
                &["remote-ls", "--updates", "--app", "--columns=application,name,version,branch,origin,size"],
            )
            .map(|out| parse_flatpak_rows(&out.stdout, Category::Utilities))
            .unwrap_or_default(),
        Backend::Apt => runner
            .run("apt", &["list", "--upgradable"])
            .map(|out| {
                out.stdout
                    .lines()
                    .filter_map(|line| {
                        let (left, right) = line.split_once(' ')?;
                        let id = left.split('/').next()?.to_string();
                        let new_version = right.split_whitespace().next().unwrap_or("").to_string();
                        if id.is_empty() || id == "Listing..." {
                            return None;
                        }
                        Some(Package {
                            name: id.clone(),
                            id,
                            summary: String::new(),
                            version: new_version.clone(),
                            branch: String::new(),
                            origin: "apt".into(),
                            size: None,
                            installed: true,
                            installed_version: None,
                            category: Category::Utilities,
                            publisher: None,
                            description: String::new(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn list_remotes(backend: Backend, runner: &dyn Runner) -> Vec<Remote> {
    match backend {
        Backend::Flatpak => runner
            .run("flatpak", &["remotes", "--columns=name,url,options"])
            .map(|out| {
                out.stdout
                    .lines()
                    .filter_map(|line| {
                        let mut parts = line.split('\t');
                        let name = parts.next()?.trim().to_string();
                        if name.is_empty() {
                            return None;
                        }
                        Some(Remote {
                            name,
                            url: parts.next().unwrap_or("").trim().to_string(),
                            options: parts.next().unwrap_or("").trim().to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Backend::Apt => read_apt_sources(),
        _ => Vec::new(),
    }
}

fn read_apt_sources() -> Vec<Remote> {
    let mut remotes = Vec::new();
    for path in ["/etc/apt/sources.list"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with("deb ") {
                    let mut parts = line.split_whitespace();
                    let _ = parts.next();
                    let url = parts.next().unwrap_or("").to_string();
                    let suite = parts.next().unwrap_or("").to_string();
                    if !url.is_empty() {
                        remotes.push(Remote { name: suite, url, options: "apt".into() });
                    }
                }
            }
        }
    }
    remotes
}

fn flatpak_detail(runner: &dyn Runner, id: &str, known: Option<&Package>) -> Detail {
    let mut detail = Detail {
        id: id.to_string(),
        name: known.map(|p| p.name.clone()).unwrap_or_else(|| id.to_string()),
        summary: known.map(|p| p.summary.clone()).unwrap_or_default(),
        description: known.map(|p| p.description.clone()).unwrap_or_default(),
        publisher: known.and_then(|p| p.publisher.clone()),
        origin: known.map(|p| p.origin.clone()).unwrap_or_default(),
        sandbox: Backend::Flatpak.sandbox().to_string(),
        signature: Backend::Flatpak.signature().to_string(),
        trusted: true,
        source: "flatpak info".to_string(),
        ..Detail::default()
    };
    if let Ok(info) = runner.run("flatpak", &["info", id]) {
        if info.code == 0 {
            for line in info.stdout.lines() {
                let (key, value) = match line.split_once(':') {
                    Some(pair) => pair,
                    None => continue,
                };
                let value = value.trim().to_string();
                match key.trim() {
                    "Version" => detail.version = value,
                    "Origin" => detail.origin = value,
                    "Runtime" => detail.runtime = Some(value),
                    "Sdk" => detail.sdk = Some(value),
                    "Installed size" => detail.installed_size = Some(value),
                    "Subject" => {
                        if detail.summary.is_empty() {
                            detail.summary = value;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if let Ok(remote) = runner.run("flatpak", &["remote-info", &remote_name(&detail.origin), id]) {
        if remote.code == 0 {
            for line in remote.stdout.lines() {
                let (key, value) = match line.split_once(':') {
                    Some(pair) => pair,
                    None => continue,
                };
                let value = value.trim().to_string();
                match key.trim() {
                    "Download size" => detail.download_size = Some(value),
                    "Installed size" if detail.installed_size.is_none() => detail.installed_size = Some(value),
                    "Runtime" => detail.runtime = Some(value),
                    "Sdk" => detail.sdk = Some(value),
                    "Subject" if detail.summary.is_empty() => detail.summary = value,
                    _ => {}
                }
            }
        }
    }
    if let Ok(perms) = runner.run("flatpak", &["info", "--show-permissions", id]) {
        if perms.code == 0 {
            parse_permissions(&perms.stdout, &mut detail);
        }
    }
    if let Some(runtime) = &detail.runtime {
        detail.dependencies.push(runtime.clone());
    }
    if let Some(sdk) = &detail.sdk {
        detail.dependencies.push(sdk.clone());
    }
    detail
}

fn remote_name(origin: &str) -> String {
    if origin.is_empty() {
        "flathub".to_string()
    } else {
        origin.to_string()
    }
}

/// Parsed `apt-cache policy` fields: installed and candidate versions and the
/// repository that provides the candidate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AptPolicy {
    pub installed: Option<String>,
    pub candidate: Option<String>,
    pub repository: Option<String>,
    pub repository_url: Option<String>,
    pub priority: Option<String>,
}

pub fn parse_apt_policy(text: &str) -> AptPolicy {
    let mut policy = AptPolicy::default();
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(value) = line.strip_prefix("Installed:") {
            let value = value.trim();
            if !value.is_empty() && value != "(none)" {
                policy.installed = Some(value.to_string());
            }
            continue;
        }
        if let Some(value) = line.strip_prefix("Candidate:") {
            let value = value.trim();
            if !value.is_empty() && value != "(none)" {
                policy.candidate = Some(value.to_string());
            }
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(priority) = parts.next() else { continue };
        let Some(url) = parts.next() else { continue };
        if !priority.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file:/")) {
            continue;
        }
        let suite = parts.next().unwrap_or("");
        let host = url
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_start_matches("file://")
            .split('/')
            .next()
            .unwrap_or(url);
        policy.priority = Some(priority.to_string());
        policy.repository_url = Some(url.to_string());
        policy.repository = Some(if suite.is_empty() {
            host.to_string()
        } else {
            format!("{suite} ({host})")
        });
    }
    policy
}

/// Parsed `apt-cache show` fields. `Maintainer` is the archive's own metadata;
/// nothing here is invented when the field is absent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AptShow {
    pub version: Option<String>,
    pub maintainer: Option<String>,
    pub installed_size_kb: Option<u64>,
    pub summary: String,
    pub description: String,
    pub depends: Vec<String>,
}

pub fn parse_apt_show(text: &str) -> AptShow {
    let mut show = AptShow::default();
    let mut in_description = false;
    let mut long: Vec<String> = Vec::new();
    for raw in text.lines() {
        if in_description {
            if let Some(rest) = raw.strip_prefix(' ') {
                let value = rest.trim();
                if value == "." {
                    long.push(String::new());
                } else if !value.is_empty() {
                    long.push(value.to_string());
                }
                continue;
            }
            in_description = false;
        }
        let Some((key, value)) = raw.split_once(':') else { continue };
        let value = value.trim();
        match key.trim() {
            "Version" if show.version.is_none() => show.version = Some(value.to_string()),
            "Maintainer" if show.maintainer.is_none() => show.maintainer = Some(value.to_string()),
            "Installed-Size" => show.installed_size_kb = value.parse().ok(),
            "Depends" if show.depends.is_empty() => {
                show.depends = value
                    .split(',')
                    .map(|item| item.trim().to_string())
                    .filter(|item| !item.is_empty())
                    .collect();
            }
            // Debian trixie prints `Description-en:` (and other translations)
            // when the package carries translated descriptions.
            key if key == "Description" || key.starts_with("Description-") => {
                if show.summary.is_empty() {
                    show.summary = value.to_string();
                    in_description = true;
                }
            }
            _ => {}
        }
    }
    let long_text = long.join(" ");
    let long_text = long_text.trim();
    show.description = if long_text.is_empty() {
        show.summary.clone()
    } else {
        format!("{}: {}", show.summary, long_text)
    };
    show
}

/// `apt-cache search --names-only` rows: "name - summary".
pub fn parse_apt_search(text: &str) -> Vec<Package> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with("W:") || line.starts_with("E:") || line.starts_with("N:") {
                return None;
            }
            let (id, summary) = line.split_once(" - ")?;
            let id = id.trim();
            if !valid_package_id(id) {
                return None;
            }
            Some(Package {
                id: id.to_string(),
                name: id.to_string(),
                summary: summary.trim().to_string(),
                version: String::new(),
                branch: String::new(),
                origin: "apt".into(),
                size: None,
                installed: false,
                installed_version: None,
                category: category_of(id),
                publisher: None,
                description: String::new(),
            })
        })
        .take(120)
        .collect()
}

fn search_apt(runner: &dyn Runner, query: &str) -> Result<Vec<Package>, String> {
    if !valid_search_query(query) {
        return Err("Invalid search term.".into());
    }
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut args: Vec<&str> = vec!["search", "--names-only"];
    args.extend(words);
    let output = runner.run("apt-cache", &args)?;
    if output.code != 0 {
        return Ok(Vec::new());
    }
    Ok(parse_apt_search(&output.stdout))
}

fn apt_detail(runner: &dyn Runner, id: &str, known: Option<&Package>) -> Detail {
    let mut detail = Detail {
        id: id.to_string(),
        name: known.map(|p| p.name.clone()).unwrap_or_else(|| id.to_string()),
        summary: known.map(|p| p.summary.clone()).unwrap_or_default(),
        description: known.map(|p| p.description.clone()).unwrap_or_default(),
        origin: "apt".into(),
        sandbox: Backend::Apt.sandbox().to_string(),
        signature: "Not checked yet".into(),
        trusted: false,
        source: "apt-cache".to_string(),
        permissions: vec![
            "Native package: full user filesystem".into(),
            "No sandbox namespace".into(),
        ],
        ..Detail::default()
    };
    if let Ok(policy_out) = runner.run("apt-cache", &["policy", id]) {
        if policy_out.code == 0 {
            let policy = parse_apt_policy(&policy_out.stdout);
            if let Some(candidate) = policy.candidate.clone() {
                detail.version = candidate;
            } else if let Some(installed) = policy.installed.clone() {
                detail.version = installed;
            }
            if let Some(repo) = policy.repository.clone() {
                detail.origin = repo;
                detail.repository = policy.repository_url.clone();
                detail.signature = "Signed APT repository, checked by apt (GPG)".into();
                detail.trusted = true;
            } else if policy.installed.is_some() {
                detail.signature = "Installed package; no repository candidate".into();
                detail.trusted = false;
                detail.notes.push("No configured repository provides this package.".into());
            }
        }
    }
    if let Ok(show_out) = runner.run("apt-cache", &["show", id]) {
        if show_out.code == 0 {
            let show = parse_apt_show(&show_out.stdout);
            if let Some(maintainer) = show.maintainer {
                detail.publisher = Some(maintainer);
            }
            if let Some(kb) = show.installed_size_kb {
                detail.installed_size = Some(human_size(kb * 1024));
            }
            if detail.summary.is_empty() && !show.summary.is_empty() {
                detail.summary = show.summary.clone();
            }
            if detail.description.is_empty() && !show.description.is_empty() {
                detail.description = show.description.clone();
            }
            if detail.version.is_empty() {
                if let Some(version) = show.version {
                    detail.version = version;
                }
            }
            if detail.dependencies.is_empty() && !show.depends.is_empty() {
                detail.dependencies = show.depends;
            }
            detail.source = "apt-cache show/policy".into();
        }
    }
    if let Ok(depends) = runner.run("apt-cache", &["depends", id]) {
        if depends.code == 0 && detail.dependencies.is_empty() {
            for line in depends.stdout.lines() {
                if let Some(value) = line.trim().strip_prefix("Depends: ") {
                    detail.dependencies.push(value.to_string());
                }
            }
        }
    }
    detail
}

/// Parse `flatpak info --show-permissions` output into readable capabilities.
pub fn parse_permissions(text: &str, detail: &mut Detail) {
    let mut filesystems: Vec<String> = Vec::new();
    let mut shared: Vec<String> = Vec::new();
    let mut sockets: Vec<String> = Vec::new();
    let mut devices: Vec<String> = Vec::new();
    let mut session = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            session = line.to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let values: Vec<String> = value.split(';').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect();
        match key.trim() {
            "filesystems" => filesystems.extend(values),
            "shared" if session.contains("Context") => shared.extend(values),
            "sockets" => sockets.extend(values),
            "devices" => devices.extend(values),
            _ => {}
        }
    }
    detail.network = shared.iter().any(|v| v == "network");
    detail.camera = devices.iter().any(|v| v == "all" || v == "video");
    detail.microphone = devices.iter().any(|v| v == "all" || v == "audio");
    detail.filesystem = if filesystems.is_empty() {
        vec!["No filesystem access".into()]
    } else {
        filesystems
            .iter()
            .map(|v| match v.as_str() {
                "host" => "Full host filesystem".to_string(),
                "home" => "Home directory".to_string(),
                "host-os" => "Host system files (read only)".to_string(),
                "host-etc" => "Host configuration (read only)".to_string(),
                other => other.to_string(),
            })
            .collect()
    };
    detail.permissions.clear();
    detail
        .permissions
        .push(format!("Filesystem: {}", detail.filesystem.join(", ")));
    if detail.network {
        detail.permissions.push("Network access granted".into());
    } else {
        detail.permissions.push("No network access".into());
    }
    if detail.camera {
        detail.permissions.push("Camera access granted".into());
    }
    if detail.microphone {
        detail.permissions.push("Microphone access granted".into());
    }
    for shared in &shared {
        if shared != "network" {
            detail.permissions.push(format!("Shared {shared}"));
        }
    }
    for socket in &sockets {
        if socket != "!pulseaudio" && socket != "!fallback-x11" {
            detail.permissions.push(format!("Socket {socket}"));
        }
    }
    if devices.iter().any(|v| v == "all") {
        detail.permissions.push("All devices".into());
    }
    if filesystems.iter().any(|v| v == "host" || v == "home") {
        detail.notes.push("Broad filesystem access: review before installing.".into());
    }
}

/// `flatpak list`/`remote-ls` rows share one tab-separated shape.
pub fn parse_flatpak_rows(text: &str, default_category: Category) -> Vec<Package> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let id = parts.next()?.trim().to_string();
            if id.is_empty() || id == "Application" {
                return None;
            }
            let name = parts.next().unwrap_or("").trim().to_string();
            let version = parts.next().unwrap_or("").trim().to_string();
            let branch = parts.next().unwrap_or("").trim().to_string();
            let origin = parts.next().unwrap_or("").trim().to_string();
            let size = parts.next().unwrap_or("").trim().to_string();
            Some(Package {
                name: if name.is_empty() { id.clone() } else { name },
                id,
                summary: String::new(),
                version,
                branch,
                origin,
                size: parse_size(&size),
                installed: true,
                installed_version: None,
                category: default_category,
                publisher: None,
                description: String::new(),
            })
        })
        .collect()
}

fn parse_size(value: &str) -> Option<u64> {
    let value = value.trim();
    let (number, unit) = value.split_once(' ')?;
    let number: f64 = number.parse().ok()?;
    let factor = match unit {
        "kB" | "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => 1.0,
    };
    Some((number * factor) as u64)
}

pub fn percent_from_line(line: &str) -> Option<f32> {
    let bytes = line.as_bytes();
    let mut index = 0;
    while let Some(position) = line[index..].find('%') {
        let absolute = index + position;
        // Walk backwards over digits and optional decimal point.
        let mut start = absolute;
        while start > 0 && (bytes[start - 1] as char).is_ascii_digit() {
            start -= 1;
        }
        if start < absolute {
            if let Ok(value) = line[start..absolute].parse::<f32>() {
                return Some((value / 100.0).clamp(0.0, 1.0));
            }
        }
        index = absolute + 1;
        if index >= line.len() {
            break;
        }
    }
    None
}

pub fn human_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

// ---------------------------------------------------------------------------
// History persistence
// ---------------------------------------------------------------------------

pub fn default_history_path() -> PathBuf {
    if let Ok(path) = std::env::var("AETHER_STORE_HISTORY") {
        return PathBuf::from(path);
    }
    let base = std::env::var("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .or_else(|_| std::env::var("USERPROFILE").map(|home| PathBuf::from(home).join(".aether/state")))
        .unwrap_or_else(|_| PathBuf::from(".aether"));
    base.join("aether-store-history.tsv")
}

pub fn read_history() -> Vec<HistoryItem> {
    let path = default_history_path();
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let mut items: Vec<HistoryItem> = text
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let at = parts.next()?.parse().ok()?;
            let ok = parts.next()? == "1";
            let action = parts.next()?.to_string();
            let id = parts.next()?.to_string();
            let name = parts.next()?.replace("\\t", " ").replace("\\n", " ");
            Some(HistoryItem { id, name, action, at, ok })
        })
        .collect();
    items.sort_by(|a, b| b.at.cmp(&a.at));
    items.truncate(80);
    items
}

fn push_history(path: &PathBuf, item: &HistoryItem) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let line = format!(
        "{}\t{}\t{}\t{}\t{}\n",
        item.at,
        if item.ok { 1 } else { 0 },
        item.action.replace(['\t', '\n'], " "),
        item.id.replace(['\t', '\n'], " "),
        item.name.replace(['\t', '\n'], " ")
    );
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, line.as_bytes()));
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn time_ago(at: u64) -> String {
    let now = now_secs();
    if now < at {
        return "just now".into();
    }
    let seconds = now - at;
    if seconds < 60 {
        "just now".into()
    } else if seconds < 3600 {
        format!("{} min ago", seconds / 60)
    } else if seconds < 86400 {
        format!("{} h ago", seconds / 3600)
    } else {
        format!("{} days ago", seconds / 86400)
    }
}

// ---------------------------------------------------------------------------
// Editorial catalog: metadata only. Packages still come from the backend.
// ---------------------------------------------------------------------------

struct Featured {
    id: &'static str,
    name: &'static str,
    publisher: &'static str,
    category: Category,
    summary: &'static str,
    description: &'static str,
}

const FEATURED: [Featured; 14] = [
    Featured {
        id: "org.gnome.Builder",
        name: "Builder",
        publisher: "GNOME",
        category: Category::Development,
        summary: "An IDE for GNOME applications",
        description: "Builder is a focused IDE for GNOME: project templates, integrated debugging, a terminal and language support in one window. Install it to develop GTK and libadwaita applications on AetherOS.",
    },
    Featured {
        id: "org.gnome.TextEditor",
        name: "Text Editor",
        publisher: "GNOME",
        category: Category::Productivity,
        summary: "A simple, comfortable text editor",
        description: "A lightweight editor with syntax highlighting, search, spell checking and session restore. It opens large files without the weight of a full IDE.",
    },
    Featured {
        id: "org.libreoffice.LibreOffice",
        name: "LibreOffice",
        publisher: "The Document Foundation",
        category: Category::Productivity,
        summary: "Documents, spreadsheets and presentations",
        description: "The complete office suite: Writer, Calc, Impress, Draw and Math, with broad format support including Microsoft Office files. A single sandboxed Flatpak covers the whole suite.",
    },
    Featured {
        id: "org.gimp.GIMP",
        name: "GIMP",
        publisher: "GIMP Team",
        category: Category::Graphics,
        summary: "Image editing and composition",
        description: "GIMP is a raster image editor for photo retouching, composition and authoring. It supports layers, masks, colour management and a large plug-in ecosystem.",
    },
    Featured {
        id: "org.blender.Blender",
        name: "Blender",
        publisher: "Blender Foundation",
        category: Category::Graphics,
        summary: "3D modelling, animation and rendering",
        description: "Blender covers the full 3D pipeline: modelling, rigging, animation, simulation, rendering, compositing and video editing. The Flatpak ships the official build with GPU support detected at runtime.",
    },
    Featured {
        id: "org.kde.krita",
        name: "Krita",
        publisher: "KDE",
        category: Category::Graphics,
        summary: "Digital painting studio",
        description: "Krita is built for painters and illustrators: brush engines, stabilisers, wrap-around mode, animation timelines and a resource manager, all in a sandboxed package.",
    },
    Featured {
        id: "com.obsproject.Studio",
        name: "OBS Studio",
        publisher: "OBS Project",
        category: Category::Multimedia,
        summary: "Recording and live streaming",
        description: "OBS Studio records the screen and composites scenes for streaming. It needs screen capture and audio permissions, which the Store shows before installation.",
    },
    Featured {
        id: "org.kde.kdenlive",
        name: "Kdenlive",
        publisher: "KDE",
        category: Category::Multimedia,
        summary: "Non-linear video editor",
        description: "A multi-track video editor with proxy editing, keyframes, effects and a wide format range. Good for long projects on modest hardware.",
    },
    Featured {
        id: "io.github.celluloid_player.Celluloid",
        name: "Celluloid",
        publisher: "Celluloid contributors",
        category: Category::Multimedia,
        summary: "A simple media player",
        description: "A GTK media player built on mpv: hardware decoding, precise seeking and a minimal interface. Opens local files and network streams.",
    },
    Featured {
        id: "org.mozilla.firefox",
        name: "Firefox",
        publisher: "Mozilla",
        category: Category::Internet,
        summary: "An independent web browser",
        description: "Firefox with tracking protection, container tabs and full web standards support. The Flatpak runs in its own sandbox and updates with the rest of your applications.",
    },
    Featured {
        id: "org.gnome.Fractal",
        name: "Fractal",
        publisher: "GNOME",
        category: Category::Internet,
        summary: "Matrix messaging client",
        description: "A Matrix client for group chats and direct messages, with end-to-end encrypted rooms. It asks for network access only.",
    },
    Featured {
        id: "net.ankiweb.Anki",
        name: "Anki",
        publisher: "Anki",
        category: Category::Education,
        summary: "Spaced-repetition flashcards",
        description: "Anki schedules reviews so material is recalled at the right time. Decks sync through AnkiWeb or stay local; both work in the sandbox.",
    },
    Featured {
        id: "org.gnome.Calculator",
        name: "Calculator",
        publisher: "GNOME",
        category: Category::Utilities,
        summary: "Calculator with a programming mode",
        description: "A small calculator with financial, programming and conversion modes. It is a good first install to verify that the Store works end to end.",
    },
    Featured {
        id: "com.valvesoftware.Steam",
        name: "Steam",
        publisher: "Valve",
        category: Category::Gaming,
        summary: "Game library and store client",
        description: "Steam installs and launches games, including Proton titles. It needs broad filesystem access for game libraries, which the Store flags before installation.",
    },
];

fn featured_catalog() -> Vec<Package> {
    FEATURED
        .iter()
        .map(|featured| Package {
            id: featured.id.to_string(),
            name: featured.name.to_string(),
            summary: featured.summary.to_string(),
            version: String::new(),
            branch: String::new(),
            origin: "flathub".to_string(),
            size: None,
            installed: false,
            installed_version: None,
            category: featured.category,
            publisher: Some(featured.publisher.to_string()),
            description: featured.description.to_string(),
        })
        .collect()
}

pub fn category_of(id: &str) -> Category {
    FEATURED
        .iter()
        .find(|featured| featured.id == id)
        .map(|featured| featured.category)
        .unwrap_or_else(|| {
            let lower = id.to_lowercase();
            if lower.contains("game") || lower.contains("steam") {
                Category::Gaming
            } else if lower.contains("editor") || lower.contains("office") {
                Category::Productivity
            } else if lower.contains("code") || lower.contains("builder") || lower.contains("ide") {
                Category::Development
            } else if lower.contains("player") || lower.contains("music") || lower.contains("video") {
                Category::Multimedia
            } else {
                Category::Utilities
            }
        })
}

pub fn screenshot_path(id: &str) -> PathBuf {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    PathBuf::from("design/store").join(format!("{safe}.png"))
}

fn load_screenshot(ctx: &eframe::egui::Context, id: &str) -> Option<eframe::egui::TextureHandle> {
    let path = screenshot_path(id);
    let bytes = std::fs::read(path).ok()?;
    let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let color = eframe::egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    Some(ctx.load_texture(format!("store-shot-{id}"), color, eframe::egui::TextureOptions::LINEAR))
}

impl Store {
    pub fn format_size(&self, package: &Package) -> String {
        package.size.map(human_size).unwrap_or_else(|| "size on request".into())
    }
}

// Keep the read import used on all platforms for the screenshot loader.
#[allow(dead_code)]
fn _read_all(mut file: std::fs::File) -> Vec<u8> {
    let mut buffer = Vec::new();
    let _ = file.read_to_end(&mut buffer);
    buffer
}

/// `--store-probe [package]`: exercise the real package backend on a Linux
/// host: search, detail (origin, repository, signature, size), wrong-id
/// refusal, install a small package and remove it again. Returns 0 when every
/// check passes.
pub fn apt_probe(package: &str) -> i32 {
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut check = |name: &str, ok: bool, detail: String| {
        if ok {
            passed += 1;
            println!("PASS  store-probe: {name}");
        } else {
            failed += 1;
            println!("FAIL  store-probe: {name} ({detail})");
        }
    };
    let runner: Arc<dyn Runner> = Arc::new(RealRunner);
    let mut store = Store::new(runner);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !store.loaded && Instant::now() < deadline {
        store.poll();
        std::thread::sleep(Duration::from_millis(25));
    }
    check(
        "APT backend detected",
        store.backend == Backend::Apt,
        store.backend.label().to_string(),
    );
    check(
        "installed packages listed",
        !store.installed.is_empty(),
        format!("{}", store.installed.len()),
    );
    println!("backend_note={}", store.backend_note);

    // Search through apt-cache.
    store.request_search(package);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        store.poll();
        if store.remote_query.is_some() && !store.search_pending && !store.loading {
            break;
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let found = store.catalog.iter().any(|p| p.id == package);
    check(
        "apt-cache search finds the package",
        found,
        format!("{} in catalog={}", store.catalog.len(), found),
    );

    // Detail: origin repository and signature state from apt-cache policy/show.
    store.open(package);
    let deadline = Instant::now() + Duration::from_secs(20);
    while store.loading && Instant::now() < deadline {
        store.poll();
        std::thread::sleep(Duration::from_millis(25));
    }
    let detail = store.detail.clone().unwrap_or_default();
    println!(
        "detail package={} version={} origin={} repository={} signature={} installed_size={} publisher={}",
        detail.name,
        detail.version,
        detail.origin,
        detail.repository.clone().unwrap_or_else(|| "none".into()),
        detail.signature,
        detail.installed_size.clone().unwrap_or_else(|| "none".into()),
        detail.publisher.clone().unwrap_or_else(|| "none".into()),
    );
    check("detail version from apt-cache", !detail.version.is_empty(), detail.version.clone());
    check(
        "detail shows repository origin",
        detail.repository.is_some(),
        detail.origin.clone(),
    );
    check(
        "detail shows verified repository signature",
        detail.trusted && detail.signature.contains("Signed"),
        detail.signature.clone(),
    );
    check(
        "detail shows installed size",
        detail.installed_size.is_some(),
        "none".into(),
    );

    // Wrong ids are refused before any process starts.
    check(
        "wrong id --help refused",
        !store.install("--help"),
        "accepted".to_string(),
    );
    check(
        "wrong id with shell characters refused",
        !store.install("hello;rm"),
        "accepted".to_string(),
    );
    check(
        "refused ids start no job",
        store.job.is_none(),
        "job started".to_string(),
    );

    // Make sure the package starts not installed.
    if store.package(package).is_some_and(|p| p.installed) {
        let removed = store.remove(package);
        check("pre-clean remove accepted", removed, "refused".to_string());
        if removed {
            wait_for_job(&mut store, 180);
            store.clear_job();
            let deadline = Instant::now() + Duration::from_secs(30);
            while store.loading && Instant::now() < deadline {
                store.poll();
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }

    // Install the small package, then remove it again.
    let accepted = store.install(package);
    check("install accepted", accepted, store.last_error.clone().unwrap_or_default());
    if accepted {
        wait_for_job(&mut store, 180);
        let status = store.job.as_ref().map(|j| j.status.clone());
        let ok = matches!(status, Some(JobStatus::Done));
        check(
            "install finished",
            ok,
            store
                .job
                .as_ref()
                .map(|j| format!("{:?}", j.status))
                .unwrap_or_else(|| "no job".into()),
        );
        // Wait for the automatic refresh after the mutation.
        let deadline = Instant::now() + Duration::from_secs(30);
        while store.loading && Instant::now() < deadline {
            store.poll();
            std::thread::sleep(Duration::from_millis(25));
        }
        check(
            "package now listed as installed",
            store.package(package).is_some_and(|p| p.installed),
            "not installed in catalog".to_string(),
        );
        store.clear_job();
        if ok {
            let removed = store.remove(package);
            check("remove accepted", removed, "refused".to_string());
            if removed {
                wait_for_job(&mut store, 180);
                let removed_ok = store.job.as_ref().is_some_and(|j| j.status == JobStatus::Done);
                check("remove finished", removed_ok, "remove failed".to_string());
                let deadline = Instant::now() + Duration::from_secs(30);
                while store.loading && Instant::now() < deadline {
                    store.poll();
                    std::thread::sleep(Duration::from_millis(25));
                }
                check(
                    "package no longer installed",
                    store.package(package).is_some_and(|p| !p.installed),
                    "still installed".to_string(),
                );
            }
        }
    }
    println!("\nstore probe: {passed} passed, {failed} failed");
    if failed == 0 { 0 } else { 1 }
}

fn wait_for_job(store: &mut Store, seconds: u64) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        store.poll();
        let done = store.job.as_ref().is_some_and(|j| j.finished());
        if done || Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
