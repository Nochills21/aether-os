//! Aether Dev engine.
//!
//! Development is optional: nothing here runs until the window is opened, and
//! toolchains, containers and indexers are not loaded with the desktop. The
//! engine reads the tools the machine already has (`git`, compilers, runtimes,
//! container runtimes), discovers Git projects under a small set of folders, and
//! offers the actions a developer expects: open, build, test, run a service and
//! work in a project-scoped terminal.
//!
//! Boundaries are deliberate:
//!
//! * Git is read with `rev-parse`, `status` and `log` only. Aether never commits,
//!   checks out, resets or pushes.
//! * Build, test and service commands are shell strings the user can see, and
//!   they run only after an approval card. Aether AI never runs them.
//! * Container runs use the workspace as the only bind mount, drop all
//!   capabilities, set `no-new-privileges`, keep the user namespace, and never
//!   pass `--privileged`, `--pid=host`, `--net=host` or the Docker socket.
//! * AI reads a project only when its owner ticks "Allow Aether to read this
//!   project". It never edits a file, stages a change or pushes.
//!
//! The terminal is a native command surface: output is rendered by the same GPU
//! painter as the rest of the shell and commands run through a streaming
//! runner. It is not a PTY, so full-screen interactive programs (vim, top,
//! ssh sessions) belong in the system terminal, which this window can open at
//! the project directory.

use crate::store::{RunOutput, Runner};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod support;

#[allow(unused_imports)]
pub use support::{demo_dev, self_test, ScriptRunner};

/// How often the optional window re-reads tools and repositories.
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(45);
/// A terminal keeps the last lines, not an unbounded log.
pub const MAX_LINES: usize = 600;
/// Build output kept for the AI and the activity card.
pub const MAX_TAIL: usize = 120;
/// Projects discovered under the default roots.
pub const MAX_PROJECTS: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Overview,
    Projects,
    Toolchains,
    Environments,
    Terminal,
    Assistant,
}

impl Section {
    pub const ALL: [Section; 6] = [
        Section::Overview,
        Section::Projects,
        Section::Toolchains,
        Section::Environments,
        Section::Terminal,
        Section::Assistant,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Overview => "Overview",
            Section::Projects => "Projects",
            Section::Toolchains => "Toolchains",
            Section::Environments => "Environments",
            Section::Terminal => "Terminal",
            Section::Assistant => "Aether AI",
        }
    }

    pub fn intro(self) -> &'static str {
        match self {
            Section::Overview => "Projects, toolchains and activity on this machine, loaded only while this window is open.",
            Section::Projects => "Repositories found on disk, their Git state, and the commands that build and test them.",
            Section::Toolchains => "Optional compilers, runtimes and tools. Installed from the distribution's own sources.",
            Section::Environments => "Host or rootless container per project, with only the project mounted.",
            Section::Terminal => "Project-scoped command surface with tabs, splits, search and profiles.",
            Section::Assistant => "Aether explains, diagnoses and suggests. It never edits, runs or pushes on its own.",
        }
    }
}

// ---------------------------------------------------------------------------
// Toolchains
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tool {
    Git,
    BuildTools,
    Python,
    Rust,
    Node,
    Debugger,
    Containers,
    Ssh,
    Libraries,
}

impl Tool {
    pub const ALL: [Tool; 9] = [
        Tool::Git,
        Tool::BuildTools,
        Tool::Python,
        Tool::Rust,
        Tool::Node,
        Tool::Debugger,
        Tool::Containers,
        Tool::Ssh,
        Tool::Libraries,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Git => "Git",
            Tool::BuildTools => "Compilers & build tools",
            Tool::Python => "Python",
            Tool::Rust => "Rust",
            Tool::Node => "Node.js",
            Tool::Debugger => "Debuggers",
            Tool::Containers => "Containers",
            Tool::Ssh => "SSH client",
            Tool::Libraries => "Development libraries",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Tool::Git => "Version control and repository discovery.",
            Tool::BuildTools => "C/C++ compilers, make and CMake.",
            Tool::Python => "Python 3, pip and virtual environments.",
            Tool::Rust => "rustc, Cargo and rust-analyzer.",
            Tool::Node => "Node.js and npm.",
            Tool::Debugger => "gdb and lldb, for native processes.",
            Tool::Containers => "Rootless Podman for isolated environments.",
            Tool::Ssh => "OpenSSH client for remote work.",
            Tool::Libraries => "pkg-config and common C library headers.",
        }
    }

    /// The command whose success means this tool is usable.
    pub fn probe(self) -> (&'static str, &'static str) {
        match self {
            Tool::Git => ("git", "--version"),
            Tool::BuildTools => ("gcc", "--version"),
            Tool::Python => ("python3", "--version"),
            Tool::Rust => ("cargo", "--version"),
            Tool::Node => ("node", "--version"),
            Tool::Debugger => ("gdb", "--version"),
            Tool::Containers => ("podman", "--version"),
            Tool::Ssh => ("ssh", "-V"),
            Tool::Libraries => ("pkg-config", "--version"),
        }
    }

    pub fn packages(self, manager: PackageManager) -> &'static [&'static str] {
        match (self, manager) {
            (Tool::Git, _) => &["git"],
            (Tool::BuildTools, PackageManager::Pacman) => &["base-devel", "cmake"],
            (Tool::BuildTools, PackageManager::Apt) => &["build-essential", "cmake"],
            (Tool::BuildTools, PackageManager::Dnf) => &["@development-tools", "cmake"],
            (Tool::BuildTools, PackageManager::Zypper) => &["patterns-devel-base-devel_basis", "cmake"],
            (Tool::BuildTools, PackageManager::Unknown) => &[],
            (Tool::Python, PackageManager::Pacman) => &["python", "python-pip"],
            (Tool::Python, _) => &["python3", "python3-pip", "python3-venv"],
            (Tool::Rust, PackageManager::Pacman) => &["rust", "rust-analyzer"],
            (Tool::Rust, _) => &["rustc", "cargo", "rust-analyzer"],
            (Tool::Node, PackageManager::Pacman) => &["nodejs", "npm"],
            (Tool::Node, _) => &["nodejs", "npm"],
            (Tool::Debugger, PackageManager::Pacman) => &["gdb", "lldb"],
            (Tool::Debugger, _) => &["gdb", "lldb"],
            (Tool::Containers, PackageManager::Pacman) => &["podman", "buildah", "podman-compose"],
            (Tool::Containers, _) => &["podman"],
            (Tool::Ssh, PackageManager::Pacman) => &["openssh"],
            (Tool::Ssh, PackageManager::Apt) => &["openssh-client"],
            (Tool::Ssh, _) => &["openssh-clients"],
            (Tool::Libraries, PackageManager::Pacman) => &["pkgconf", "openssl", "zlib"],
            (Tool::Libraries, PackageManager::Apt) => &["pkg-config", "libssl-dev", "zlib1g-dev"],
            (Tool::Libraries, PackageManager::Dnf) => &["pkgconf-pkg-config", "openssl-devel", "zlib-devel"],
            (Tool::Libraries, PackageManager::Zypper) => &["pkg-config", "libopenssl-devel", "zlib-devel"],
            (Tool::Libraries, PackageManager::Unknown) => &[],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PackageManager {
    Pacman,
    Apt,
    Dnf,
    Zypper,
    #[default]
    Unknown,
}

impl PackageManager {
    pub fn label(self) -> &'static str {
        match self {
            PackageManager::Pacman => "pacman",
            PackageManager::Apt => "APT",
            PackageManager::Dnf => "DNF",
            PackageManager::Zypper => "Zypper",
            PackageManager::Unknown => "no package manager",
        }
    }

    pub fn program(self) -> &'static str {
        match self {
            PackageManager::Pacman => "pacman",
            PackageManager::Apt => "apt-get",
            PackageManager::Dnf => "dnf",
            PackageManager::Zypper => "zypper",
            PackageManager::Unknown => "",
        }
    }

    pub fn install_args(self) -> &'static [&'static str] {
        match self {
            PackageManager::Pacman => &["-S", "--needed", "--noconfirm"],
            PackageManager::Apt => &["install", "-y"],
            PackageManager::Dnf => &["install", "-y"],
            PackageManager::Zypper => &["--non-interactive", "install"],
            PackageManager::Unknown => &[],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Support {
    pub pacman: bool,
    pub apt: bool,
    pub dnf: bool,
    pub zypper: bool,
    pub pkexec: bool,
    pub podman: bool,
    pub docker: bool,
    pub toolbox: bool,
    pub distrobox: bool,
    pub git: bool,
    pub rustup: bool,
    pub fnm: bool,
    pub shell: bool,
    pub xdg_open: bool,
}

impl Support {
    pub fn manager(&self) -> PackageManager {
        if self.pacman {
            PackageManager::Pacman
        } else if self.apt {
            PackageManager::Apt
        } else if self.dnf {
            PackageManager::Dnf
        } else if self.zypper {
            PackageManager::Zypper
        } else {
            PackageManager::Unknown
        }
    }

    pub fn container_runtime(&self) -> Option<&'static str> {
        if self.podman {
            Some("podman")
        } else if self.docker {
            Some("docker")
        } else {
            None
        }
    }

    pub fn container_label(&self) -> &'static str {
        if let Some(runtime) = self.container_runtime() {
            if runtime == "podman" {
                "Podman (rootless)"
            } else {
                "Docker daemon"
            }
        } else if self.toolbox {
            "toolbox (no image runtime)"
        } else if self.distrobox {
            "distrobox (no image runtime)"
        } else {
            "no container runtime"
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toolchain {
    pub tool: Tool,
    pub installed: bool,
    pub version: String,
}

#[derive(Clone, Debug)]
pub struct InstallPlan {
    pub tool: Tool,
    pub title: String,
    pub program: String,
    pub args: Vec<String>,
    pub detail: String,
}

impl InstallPlan {
    pub fn display(&self) -> String {
        if self.args.is_empty() {
            self.program.clone()
        } else {
            format!("{} {}", self.program, self.args.join(" "))
        }
    }
}

fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
        .chars()
        .take(90)
        .collect()
}

fn exists(runner: &dyn Runner, program: &str, args: &[&str]) -> bool {
    runner.run(program, args).map(|out| out.code == 0).unwrap_or(false)
}

/// Read the tools this machine already has. Read-only; nothing is installed.
pub fn collect_support(runner: &dyn Runner) -> Support {
    Support {
        pacman: exists(runner, "pacman", &["-V"]),
        apt: exists(runner, "apt-get", &["--version"]),
        dnf: exists(runner, "dnf", &["--version"]),
        zypper: exists(runner, "zypper", &["--version"]),
        pkexec: exists(runner, "pkexec", &["--version"]),
        podman: exists(runner, "podman", &["--version"]),
        docker: exists(runner, "docker", &["--version"]),
        toolbox: exists(runner, "toolbox", &["--version"]),
        distrobox: exists(runner, "distrobox", &["--version"]),
        git: exists(runner, "git", &["--version"]),
        rustup: exists(runner, "rustup", &["--version"]),
        fnm: exists(runner, "fnm", &["--version"]),
        shell: exists(runner, "sh", &["-c", "true"]),
        xdg_open: exists(runner, "xdg-open", &["--version"]),
    }
}

pub fn collect_tools(runner: &dyn Runner, support: &Support) -> Vec<Toolchain> {
    Tool::ALL
        .iter()
        .map(|tool| {
            let (program, arg) = tool.probe();
            let found = if *tool == Tool::Containers {
                support.container_runtime().is_some()
            } else {
                runner.run(program, &[arg]).map(|out| out.code == 0).unwrap_or(false)
            };
            let version = if found {
                let out = runner.run(program, &[arg]).ok();
                out.map(|out| {
                    let merged = if out.stdout.trim().is_empty() { out.stderr } else { out.stdout };
                    first_line(&merged)
                })
                .unwrap_or_default()
            } else {
                String::new()
            };
            Toolchain { tool: *tool, installed: found, version }
        })
        .collect()
}

/// Build an install plan from supported, distribution-owned sources. Rust and
/// Node prefer an existing version manager; everything else uses the package
/// manager. Escalation goes through `pkexec`, which asks the desktop for
/// authentication; Aether never stores or bypasses credentials.
pub fn install_plan(tool: Tool, support: &Support) -> Result<InstallPlan, String> {
    if tool == Tool::Rust && support.rustup {
        return Ok(InstallPlan {
            tool,
            title: "Install Rust with rustup".into(),
            program: "rustup".into(),
            args: vec!["toolchain".into(), "install".into(), "stable".into(), "--profile".into(), "minimal".into()],
            detail: "Installs the stable toolchain into your home directory with rustup.".into(),
        });
    }
    if tool == Tool::Node && support.fnm {
        return Ok(InstallPlan {
            tool,
            title: "Install Node.js with fnm".into(),
            program: "fnm".into(),
            args: vec!["install".into(), "--lts".into()],
            detail: "Installs the current LTS Node.js into your fnm directory.".into(),
        });
    }
    let manager = support.manager();
    if manager == PackageManager::Unknown {
        return Err("No supported package manager (pacman, apt, dnf, zypper) was found.".into());
    }
    let packages = tool.packages(manager);
    if packages.is_empty() {
        return Err(format!("{} has no package mapping for {}.", tool.label(), manager.label()));
    }
    let (program, args) = if support.pkexec {
        let mut args = vec![manager.program().to_string()];
        args.extend(manager.install_args().iter().map(|arg| arg.to_string()));
        args.extend(packages.iter().map(|package| package.to_string()));
        ("pkexec".to_string(), args)
    } else {
        let mut args: Vec<String> = manager.install_args().iter().map(|arg| arg.to_string()).collect();
        args.extend(packages.iter().map(|package| package.to_string()));
        (manager.program().to_string(), args)
    };
    let detail = if support.pkexec {
        format!(
            "{} will install {} from the signed repositories. The desktop asks for authentication; Aether never handles your password.",
            manager.label(),
            packages.join(", ")
        )
    } else {
        format!(
            "{} will install {}. No pkexec helper was found, so this only succeeds if the session may use the package manager directly.",
            manager.label(),
            packages.join(", ")
        )
    };
    Ok(InstallPlan {
        tool,
        title: format!("Install {}?", tool.label()),
        program,
        args,
        detail,
    })
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ProjectKind {
    Rust,
    Node,
    Python,
    Go,
    CMake,
    Make,
    #[default]
    Generic,
}

impl ProjectKind {
    pub fn label(self) -> &'static str {
        match self {
            ProjectKind::Rust => "Rust",
            ProjectKind::Node => "Node.js",
            ProjectKind::Python => "Python",
            ProjectKind::Go => "Go",
            ProjectKind::CMake => "CMake",
            ProjectKind::Make => "Make",
            ProjectKind::Generic => "Generic",
        }
    }

    pub fn detect(path: &Path) -> Self {
        if path.join("Cargo.toml").exists() {
            ProjectKind::Rust
        } else if path.join("package.json").exists() {
            ProjectKind::Node
        } else if path.join("pyproject.toml").exists()
            || path.join("setup.py").exists()
            || path.join("requirements.txt").exists()
        {
            ProjectKind::Python
        } else if path.join("go.mod").exists() {
            ProjectKind::Go
        } else if path.join("CMakeLists.txt").exists() {
            ProjectKind::CMake
        } else if path.join("Makefile").exists() {
            ProjectKind::Make
        } else {
            ProjectKind::Generic
        }
    }

    pub fn default_build(self) -> &'static str {
        match self {
            ProjectKind::Rust => "cargo build",
            ProjectKind::Node => "npm run build",
            ProjectKind::Python => "python3 -m compileall -q .",
            ProjectKind::Go => "go build ./...",
            ProjectKind::CMake => "cmake -S . -B build && cmake --build build",
            ProjectKind::Make => "make",
            ProjectKind::Generic => "",
        }
    }

    pub fn default_test(self) -> &'static str {
        match self {
            ProjectKind::Rust => "cargo test",
            ProjectKind::Node => "npm test",
            ProjectKind::Python => "python3 -m pytest -q",
            ProjectKind::Go => "go test ./...",
            ProjectKind::CMake => "ctest --test-dir build --output-on-failure",
            ProjectKind::Make => "make test",
            ProjectKind::Generic => "",
        }
    }

    pub fn default_run(self) -> &'static str {
        match self {
            ProjectKind::Rust => "cargo run",
            ProjectKind::Node => "npm start",
            ProjectKind::Python => "",
            ProjectKind::Go => "go run .",
            ProjectKind::CMake => "",
            ProjectKind::Make => "",
            ProjectKind::Generic => "",
        }
    }

    pub fn default_service(self) -> &'static str {
        match self {
            ProjectKind::Node => "npm run dev",
            ProjectKind::Python => "",
            _ => "",
        }
    }

    pub fn default_image(self) -> &'static str {
        match self {
            ProjectKind::Rust => "rust:1",
            ProjectKind::Node => "node:22",
            ProjectKind::Python => "python:3.12",
            ProjectKind::Go => "golang:1",
            ProjectKind::CMake | ProjectKind::Make => "debian:stable",
            ProjectKind::Generic => "debian:stable",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Isolation {
    #[default]
    Host,
    Container,
}

impl Isolation {
    pub fn label(self) -> &'static str {
        match self {
            Isolation::Host => "Host",
            Isolation::Container => "Container",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    pub path: PathBuf,
    pub name: String,
    pub kind: ProjectKind,
    pub branch: String,
    pub dirty: usize,
    pub last_commit: String,
    pub build: String,
    pub test: String,
    pub run: String,
    pub service: String,
    pub isolation: Isolation,
    pub image: String,
    pub ai_access: bool,
}

impl Project {
    fn read(path: PathBuf, runner: &dyn Runner, git: bool) -> Self {
        let kind = ProjectKind::detect(&path);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        let mut project = Self {
            path,
            name,
            kind,
            branch: String::new(),
            dirty: 0,
            last_commit: String::new(),
            build: kind.default_build().into(),
            test: kind.default_test().into(),
            run: kind.default_run().into(),
            service: kind.default_service().into(),
            isolation: Isolation::Host,
            image: kind.default_image().into(),
            ai_access: false,
        };
        if git {
            project.read_git(runner);
        }
        project
    }

    fn read_git(&mut self, runner: &dyn Runner) {
        let Some(path) = self.path.to_str() else { return };
        if let Ok(out) = runner.run("git", &["-C", path, "rev-parse", "--abbrev-ref", "HEAD"]) {
            if out.code == 0 {
                self.branch = first_line(&out.stdout);
            }
        }
        if let Ok(out) = runner.run("git", &["-C", path, "status", "--porcelain"]) {
            if out.code == 0 {
                self.dirty = out.stdout.lines().filter(|line| !line.trim().is_empty()).count();
            }
        }
        if let Ok(out) = runner.run("git", &["-C", path, "log", "-1", "--format=%h %s"]) {
            if out.code == 0 {
                self.last_commit = first_line(&out.stdout);
            }
        }
    }

    pub fn branch_label(&self) -> String {
        if self.branch.is_empty() {
            "no Git branch".into()
        } else if self.dirty > 0 {
            format!("{} · {} changed", self.branch, self.dirty)
        } else {
            format!("{} · clean", self.branch)
        }
    }

    pub fn command(&self, kind: JobKind) -> &str {
        match kind {
            JobKind::Build => &self.build,
            JobKind::Test => &self.test,
            JobKind::Service => &self.service,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SavedProject {
    pub path: String,
    pub build: String,
    pub test: String,
    pub run: String,
    pub service: String,
    pub isolation: String,
    pub image: String,
    pub ai_access: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SavedDev {
    pub projects: Vec<SavedProject>,
}

impl SavedProject {
    fn from(project: &Project) -> Self {
        Self {
            path: project.path.display().to_string(),
            build: project.build.clone(),
            test: project.test.clone(),
            run: project.run.clone(),
            service: project.service.clone(),
            isolation: match project.isolation {
                Isolation::Host => "host".into(),
                Isolation::Container => "container".into(),
            },
            image: project.image.clone(),
            ai_access: project.ai_access,
        }
    }

    fn apply(&self, project: &mut Project) {
        if !self.build.is_empty() || project.build.is_empty() {
            project.build = self.build.clone();
        }
        if !self.test.is_empty() || project.test.is_empty() {
            project.test = self.test.clone();
        }
        if !self.run.is_empty() || project.run.is_empty() {
            project.run = self.run.clone();
        }
        if !self.service.is_empty() || project.service.is_empty() {
            project.service = self.service.clone();
        }
        project.isolation = if self.isolation == "container" { Isolation::Container } else { Isolation::Host };
        if !self.image.trim().is_empty() {
            project.image = self.image.clone();
        }
        project.ai_access = self.ai_access;
    }
}

pub fn save_projects_to(path: &Path, projects: &[Project]) -> Result<(), String> {
    let saved = SavedDev { projects: projects.iter().map(SavedProject::from).collect() };
    let json = serde_json::to_string_pretty(&saved).map_err(|error| error.to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(path, json).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn load_projects_from(path: &Path) -> Vec<SavedProject> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<SavedDev>(&text).ok())
        .map(|saved| saved.projects)
        .unwrap_or_default()
}

fn default_roots() -> Vec<PathBuf> {
    if let Ok(value) = std::env::var("AETHER_DEV_ROOTS") {
        let roots: Vec<PathBuf> = value
            .split(';')
            .map(str::trim)
            .filter(|root| !root.is_empty())
            .map(PathBuf::from)
            .collect();
        if !roots.is_empty() {
            return roots;
        }
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut roots = Vec::new();
    if let Some(home) = home {
        for name in ["Projects", "Code", "src", "dev", "Developer"] {
            let path = home.join(name);
            if path.is_dir() {
                roots.push(path);
            }
        }
    }
    roots
}

/// Find Git work trees under the roots. Nothing is executed during the walk;
/// only the presence of `.git` marks a project.
pub fn discover_projects(runner: &dyn Runner, roots: &[PathBuf], git: bool) -> Vec<Project> {
    let mut found = Vec::new();
    for root in roots {
        scan(root, 0, &mut found);
        if found.len() >= MAX_PROJECTS {
            break;
        }
    }
    found.truncate(MAX_PROJECTS);
    found
        .into_iter()
        .map(|path| Project::read(path, runner, git))
        .collect()
}

fn scan(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    if depth > 3 || found.len() >= MAX_PROJECTS {
        return;
    }
    if dir.join(".git").exists() {
        found.push(dir.to_path_buf());
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut children: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            !name.starts_with('.')
                && !matches!(name.as_str(), "node_modules" | "target" | "build" | "dist" | "vendor" | "Pods")
        })
        .collect();
    children.sort();
    for child in children {
        scan(&child, depth + 1, found);
    }
}

// ---------------------------------------------------------------------------
// Isolation
// ---------------------------------------------------------------------------

/// The complete container invocation. The workspace is the only host path
/// mounted, all capabilities are dropped, and host namespaces are never shared.
pub fn container_args(runtime: &str, project: &Path, image: &str, command: &str) -> Result<Vec<String>, String> {
    let _ = runtime;
    let image = image.trim();
    if image.is_empty() || image.contains(char::is_whitespace) {
        return Err("Choose a container image without spaces.".into());
    }
    if command.trim().is_empty() {
        return Err("There is no command to run in the container.".into());
    }
    let workspace = project
        .to_str()
        .ok_or("The project path is not valid UTF-8, so it cannot be mounted.")?;
    Ok(vec![
        "run".into(),
        "--rm".into(),
        "--userns=keep-id".into(),
        "--security-opt".into(),
        "no-new-privileges".into(),
        "--cap-drop=all".into(),
        "-v".into(),
        format!("{workspace}:/workspace:Z"),
        "-w".into(),
        "/workspace".into(),
        image.into(),
        "sh".into(),
        "-lc".into(),
        command.into(),
    ])
}

pub fn invocation(project: &Project, support: &Support, command: &str) -> Result<(String, Vec<String>), String> {
    if command.trim().is_empty() {
        return Err("This project has no command configured for that action.".into());
    }
    match project.isolation {
        Isolation::Host => {
            let cwd = project.path.to_str().ok_or("The project path is not valid UTF-8.")?;
            let shell = "sh";
            let _ = support;
            Ok((
                shell.into(),
                vec!["-lc".into(), format!("cd {} && {}", quote(cwd), command)],
            ))
        }
        Isolation::Container => {
            let runtime = support
                .container_runtime()
                .ok_or("No Podman or Docker runtime is available; switch this project to the host.")?;
            Ok((runtime.into(), container_args(runtime, &project.path, &project.image, command)?))
        }
    }
}

pub fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

// ---------------------------------------------------------------------------
// Terminal
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineKind {
    Command,
    Output,
    Error,
    Notice,
}

#[derive(Clone, Debug)]
pub struct TermLine {
    pub kind: LineKind,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Profile {
    #[default]
    Shell,
    Bash,
    Zsh,
    Posix,
}

impl Profile {
    pub const ALL: [Profile; 4] = [Profile::Shell, Profile::Bash, Profile::Zsh, Profile::Posix];

    pub fn label(self) -> &'static str {
        match self {
            Profile::Shell => "Login shell",
            Profile::Bash => "Bash",
            Profile::Zsh => "Zsh",
            Profile::Posix => "POSIX sh",
        }
    }

    pub fn program(self) -> &'static str {
        match self {
            Profile::Shell => "sh",
            Profile::Bash => "bash",
            Profile::Zsh => "zsh",
            Profile::Posix => "sh",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontSize {
    Small,
    Medium,
    Large,
}

impl FontSize {
    pub const ALL: [FontSize; 3] = [FontSize::Small, FontSize::Medium, FontSize::Large];

    pub fn label(self) -> &'static str {
        match self {
            FontSize::Small => "Small",
            FontSize::Medium => "Medium",
            FontSize::Large => "Large",
        }
    }

    pub fn points(self) -> f32 {
        match self {
            FontSize::Small => 11.0,
            FontSize::Medium => 12.5,
            FontSize::Large => 14.5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub id: u64,
    pub title: String,
    pub cwd: PathBuf,
    pub lines: Vec<TermLine>,
    pub input: String,
    pub history: Vec<String>,
    pub history_at: Option<usize>,
    pub running: bool,
    pub last_exit: Option<i32>,
}

impl Tab {
    fn new(id: u64, cwd: PathBuf, title: String) -> Self {
        Self {
            id,
            title,
            cwd,
            lines: vec![TermLine {
                kind: LineKind::Notice,
                text: "Aether Dev command surface. Commands run in this project; full-screen programs belong in the system terminal.".into(),
            }],
            input: String::new(),
            history: Vec::new(),
            history_at: None,
            running: false,
            last_exit: None,
        }
    }

    pub fn push(&mut self, kind: LineKind, text: impl Into<String>) {
        self.lines.push(TermLine { kind, text: text.into() });
        if self.lines.len() > MAX_LINES {
            let drain = self.lines.len() - MAX_LINES;
            self.lines.drain(0..drain);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Terminal {
    pub tabs: Vec<Tab>,
    pub active: u64,
    pub split: Option<u64>,
    pub search: String,
    pub profile: Profile,
    pub font: FontSize,
    next_id: u64,
}

impl Terminal {
    pub fn new(cwd: PathBuf) -> Self {
        let mut terminal = Self {
            tabs: Vec::new(),
            active: 1,
            split: None,
            search: String::new(),
            profile: Profile::Shell,
            font: FontSize::Medium,
            next_id: 2,
        };
        terminal.tabs.push(Tab::new(1, cwd, "shell".into()));
        terminal
    }

    pub fn tab(&self, id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn tab_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub fn new_tab(&mut self, cwd: PathBuf, title: impl Into<String>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab::new(id, cwd, title.into()));
        self.active = id;
        id
    }

    pub fn close(&mut self, id: u64) {
        if self.tabs.len() <= 1 {
            return;
        }
        let index = self.tabs.iter().position(|tab| tab.id == id);
        if let Some(index) = index {
            self.tabs.remove(index);
            if self.split == Some(id) {
                self.split = None;
            }
            if self.active == id {
                self.active = self.tabs[index.saturating_sub(1)].id;
            }
        }
    }

    pub fn toggle_split(&mut self) {
        if self.split.is_some() {
            self.split = None;
            return;
        }
        if let Some(other) = self.tabs.iter().find(|tab| tab.id != self.active) {
            self.split = Some(other.id);
        } else {
            let cwd = self.tab(self.active).map(|tab| tab.cwd.clone()).unwrap_or_default();
            let id = self.new_tab(cwd, "split");
            self.split = Some(id);
        }
    }

    pub fn next(&mut self) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == self.active) {
            let next = (index + 1) % self.tabs.len();
            self.active = self.tabs[next].id;
        }
    }

    pub fn visible(&self, id: u64) -> Vec<&TermLine> {
        let needle = self.search.trim().to_lowercase();
        self.tab(id)
            .map(|tab| {
                tab.lines
                    .iter()
                    .filter(|line| needle.is_empty() || line.text.to_lowercase().contains(&needle))
                    .collect()
            })
            .unwrap_or_default()
    }
}

// ---------------------------------------------------------------------------
// Activity
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum JobKind {
    Build,
    Test,
    Service,
}

impl JobKind {
    pub fn label(self) -> &'static str {
        match self {
            JobKind::Build => "Build",
            JobKind::Test => "Test",
            JobKind::Service => "Service",
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            JobKind::Build => "Building",
            JobKind::Test => "Testing",
            JobKind::Service => "Starting",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActivityStatus {
    Running,
    Passed,
    Failed,
    Stopped,
}

#[derive(Clone, Debug)]
pub struct Activity {
    pub id: u64,
    pub project: String,
    pub kind: JobKind,
    pub command: String,
    pub status: ActivityStatus,
    pub seconds: u64,
    pub tail: Vec<String>,
}

impl Activity {
    pub fn status_label(&self) -> &'static str {
        match self.status {
            ActivityStatus::Running => "running",
            ActivityStatus::Passed => "passed",
            ActivityStatus::Failed => "failed",
            ActivityStatus::Stopped => "stopped",
        }
    }
}

struct ServiceRun {
    activity: u64,
    child: Child,
    started: Instant,
}

// ---------------------------------------------------------------------------
// Pending actions
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub enum PendingAction {
    Install(Tool),
    Job(usize, JobKind),
}

#[derive(Clone, Debug)]
pub struct Pending {
    pub title: String,
    pub body: String,
    pub detail: String,
    pub action: PendingAction,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CheckStatus {
    Pass,
    Warn,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub label: String,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Clone, Debug)]
pub struct Diagnosis {
    pub headline: String,
    pub evidence: Vec<String>,
    pub fix: Vec<String>,
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

enum Event {
    Snapshot(Box<Snapshot>),
}

struct Snapshot {
    support: Support,
    tools: Vec<Toolchain>,
    projects: Vec<Project>,
}

enum TerminalEvent {
    Line(String),
    Done(Result<i32, String>),
}

enum JobEvent {
    Line(String),
    Done(Result<i32, String>),
}

pub struct Dev {
    pub section: Section,
    pub support: Support,
    pub manager: PackageManager,
    pub tools: Vec<Toolchain>,
    pub projects: Vec<Project>,
    pub selected: Option<usize>,
    pub terminal: Terminal,
    pub activity: Vec<Activity>,
    pub pending: Option<Pending>,
    pub notice: Option<String>,
    pub ai_prompt: String,
    pub ai_answer: Option<String>,
    pub diagnosis: Option<Diagnosis>,
    pub checks: Vec<Check>,
    pub last_change: String,
    pub loaded: bool,
    pub loading: bool,
    pub demo: bool,
    saved: Vec<SavedProject>,
    runner: Arc<dyn Runner>,
    config_path: PathBuf,
    rx: Option<Receiver<Event>>,
    terminal_rx: Option<Receiver<TerminalEvent>>,
    terminal_tab: Option<u64>,
    terminal_cancel: Arc<AtomicBool>,
    job_rx: Option<Receiver<JobEvent>>,
    job_target: Option<(u64, usize, JobKind)>,
    job_started: Option<Instant>,
    job_cancel: Arc<AtomicBool>,
    install_rx: Option<Receiver<Result<RunOutput, String>>>,
    install_tool: Option<Tool>,
    job_tail: Vec<String>,
    services: Vec<ServiceRun>,
    last_refresh: Instant,
    last_tick: Instant,
    next_activity: u64,
}

impl Dev {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        let config_path = config_path();
        let saved = load_projects_from(&config_path);
        Self::blank(runner, config_path, saved)
    }

    /// The first read happens when the window is opened, not at login.
    pub fn begin(&mut self) {
        if !self.loaded && !self.loading && !self.demo {
            self.refresh();
        }
    }

    fn blank(runner: Arc<dyn Runner>, config_path: PathBuf, saved: Vec<SavedProject>) -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self {
            section: Section::Overview,
            support: Support::default(),
            manager: PackageManager::Unknown,
            tools: Vec::new(),
            projects: Vec::new(),
            selected: None,
            terminal: Terminal::new(cwd),
            activity: Vec::new(),
            pending: None,
            notice: None,
            ai_prompt: String::new(),
            ai_answer: None,
            diagnosis: None,
            checks: Vec::new(),
            last_change: String::new(),
            loaded: false,
            demo: false,
            saved,
            runner,
            config_path,
            rx: None,
            terminal_rx: None,
            terminal_tab: None,
            terminal_cancel: Arc::new(AtomicBool::new(false)),
            job_rx: None,
            job_target: None,
            job_started: None,
            job_cancel: Arc::new(AtomicBool::new(false)),
            install_rx: None,
            install_tool: None,
            job_tail: Vec::new(),
            services: Vec::new(),
            loading: false,
            last_refresh: Instant::now() - REFRESH_INTERVAL,
            last_tick: Instant::now(),
            next_activity: 1,
        }
    }

    /// Capture/self-test constructor: populated fixture, no background reads.
    pub fn fixture(runner: Arc<dyn Runner>, projects: Vec<Project>, support: Support, tools: Vec<Toolchain>) -> Self {
        let mut dev = Self::blank(runner, std::env::temp_dir().join("aether-dev-fixture.json"), Vec::new());
        dev.support = support.clone();
        dev.manager = support.manager();
        dev.tools = tools;
        dev.terminal = Terminal::new(projects.first().map(|project| project.path.clone()).unwrap_or_default());
        dev.projects = projects;
        dev.selected = if dev.projects.is_empty() { None } else { Some(0) };
        dev.loaded = true;
        dev.demo = true;
        dev.refresh_checks();
        dev
    }

    pub fn selected_project(&self) -> Option<&Project> {
        self.selected.and_then(|index| self.projects.get(index))
    }

    pub fn selected_mut(&mut self) -> Option<&mut Project> {
        self.selected.and_then(|index| self.projects.get_mut(index))
    }

    pub fn project_mut(&mut self, index: usize) -> &mut Project {
        &mut self.projects[index]
    }

    pub fn select(&mut self, index: usize) {
        if index < self.projects.len() {
            self.selected = Some(index);
            let cwd = self.projects[index].path.clone();
            let name = self.projects[index].name.clone();
            if let Some(tab) = self.terminal.tab_mut(self.terminal.active) {
                tab.cwd = cwd.clone();
                tab.title = name.clone();
            }
            self.terminal.new_tab(cwd, name);
            self.diagnosis = None;
            self.ai_answer = None;
        }
    }

    pub fn select_project_path(&mut self, path: &Path) {
        if let Some(index) = self.projects.iter().position(|project| project.path == path) {
            self.selected = Some(index);
        }
    }

    pub fn refresh(&mut self) {
        if self.loading || self.demo {
            return;
        }
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.loading = true;
        self.last_refresh = Instant::now();
        std::thread::spawn(move || {
            let support = collect_support(runner.as_ref());
            let tools = collect_tools(runner.as_ref(), &support);
            let roots = default_roots();
            let projects = discover_projects(runner.as_ref(), &roots, support.git);
            let _ = tx.send(Event::Snapshot(Box::new(Snapshot { support, tools, projects })));
        });
    }

    pub fn tick(&mut self) {
        self.poll_services();
        if self.last_tick.elapsed().as_secs() >= 60 {
            self.last_tick = Instant::now();
            self.poll_services();
        }
        if !self.demo && self.section != Section::Terminal && self.last_refresh.elapsed() >= REFRESH_INTERVAL {
            self.refresh();
        }
    }

    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = self.rx.take() {
            let mut finished = false;
            loop {
                match rx.try_recv() {
                    Ok(Event::Snapshot(snapshot)) => {
                        self.apply(*snapshot);
                        changed = true;
                    }
                    Err(TryRecvError::Empty) => {
                        self.rx = Some(rx);
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
            if finished {
                self.loading = false;
            }
        }
        changed |= self.poll_terminal();
        changed |= self.poll_job();
        changed |= self.poll_install();
        changed |= self.poll_services();
        changed
    }

    fn apply(&mut self, snapshot: Snapshot) {
        self.loading = false;
        self.loaded = true;
        self.support = snapshot.support;
        self.manager = self.support.manager();
        self.tools = snapshot.tools;
        let previous = self.selected.and_then(|index| self.projects.get(index)).map(|project| project.path.clone());
        let mut projects = snapshot.projects;
        for project in projects.iter_mut() {
            if let Some(saved) = self.saved.iter().find(|saved| saved.path == project.path.display().to_string()) {
                saved.apply(project);
            }
        }
        self.projects = projects;
        self.selected = previous
            .and_then(|path| self.projects.iter().position(|project| project.path == path))
            .or(if self.projects.is_empty() { None } else { Some(0) });
        if let Some(project) = self.selected_project() {
            let cwd = project.path.clone();
            let name = project.name.clone();
            if let Some(tab) = self.terminal.tab(self.terminal.active) {
                if tab.cwd == PathBuf::from(".") {
                    let id = self.terminal.active;
                    if let Some(tab) = self.terminal.tab_mut(id) {
                        tab.cwd = cwd;
                        tab.title = name;
                    }
                }
            }
        }
        self.sync_terminal_cwd();
        self.refresh_checks();
    }

    fn sync_terminal_cwd(&mut self) {
        if let Some(project) = self.selected_project() {
            let cwd = project.path.clone();
            if let Some(tab) = self.terminal.tab_mut(self.terminal.active) {
                tab.cwd = cwd;
            }
        }
    }

    pub fn refresh_checks(&mut self) {
        let mut checks = Vec::new();
        checks.push(Check {
            label: "Git".into(),
            status: if self.support.git { CheckStatus::Pass } else { CheckStatus::Warn },
            detail: if self.support.git { "git is available for branch and status reads.".into() } else { "git is not installed, so project Git state is not read.".into() },
        });
        checks.push(Check {
            label: "Projects".into(),
            status: if self.projects.is_empty() { CheckStatus::Warn } else { CheckStatus::Pass },
            detail: if self.projects.is_empty() {
                "No Git work tree was found under the project roots.".into()
            } else {
                format!("{} Git work tree{} discovered.", self.projects.len(), if self.projects.len() == 1 { "" } else { "s" })
            },
        });
        checks.push(Check {
            label: "Toolchains".into(),
            status: if self.tools.iter().any(|tool| tool.installed) { CheckStatus::Pass } else { CheckStatus::Warn },
            detail: format!("{} of {} tool groups found.", self.tools.iter().filter(|tool| tool.installed).count(), self.tools.len().max(Tool::ALL.len())),
        });
        checks.push(Check {
            label: "Isolation".into(),
            status: if self.support.container_runtime().is_some() { CheckStatus::Pass } else { CheckStatus::Warn },
            detail: if self.support.container_runtime().is_some() {
                format!("{} is available; container runs mount only the project.", self.support.container_label())
            } else {
                "No container runtime. Projects run on the host, and the window says so.".into()
            },
        });
        checks.push(Check {
            label: "Permission boundary".into(),
            status: CheckStatus::Pass,
            detail: "Builds, tests, services and installs require approval. Git is read-only; AI never runs or writes.".into(),
        });
        self.checks = checks;
    }

    // -- installs ----------------------------------------------------------

    pub fn request_install(&mut self, tool: Tool) {
        match install_plan(tool, &self.support) {
            Ok(plan) => {
                self.pending = Some(Pending {
                    title: plan.title.clone(),
                    body: plan.detail.clone(),
                    detail: plan.display(),
                    action: PendingAction::Install(tool),
                });
            }
            Err(error) => self.notice = Some(error),
        }
    }

    // -- projects ----------------------------------------------------------

    pub fn open_project(&mut self, index: usize) {
        let Some(project) = self.projects.get(index) else { return };
        let path = project.path.clone();
        if self.support.xdg_open {
            match self.runner.run("xdg-open", &[path.to_str().unwrap_or(".")]) {
                Ok(out) if out.code == 0 => self.last_change = format!("Opened {} in the file manager.", project.name),
                Ok(out) => self.notice = Some(format!("The file manager refused to open {}. {}", project.name, first_line(&out.stderr))),
                Err(error) => self.notice = Some(error),
            }
        } else {
            self.notice = Some(format!("No xdg-open helper is available. The project is at {}.", path.display()));
        }
    }

    pub fn save_config(&mut self) {
        match save_projects_to(&self.config_path, &self.projects) {
            Ok(()) => {
                self.saved = self.projects.iter().map(SavedProject::from).collect();
                self.last_change = "Project configuration saved under your config directory.".into();
            }
            Err(error) => self.notice = Some(format!("Could not save the project configuration: {error}")),
        }
    }

    pub fn set_project_command(&mut self, field: &str, value: String) {
        let Some(project) = self.selected_mut() else { return };
        match field {
            "build" => project.build = value,
            "test" => project.test = value,
            "run" => project.run = value,
            "service" => project.service = value,
            _ => return,
        }
    }

    pub fn set_isolation(&mut self, isolation: Isolation) {
        let runtime = self.support.container_runtime();
        let Some(project) = self.selected_mut() else { return };
        project.isolation = isolation;
        if isolation == Isolation::Container {
            if let Some(runtime) = runtime {
                self.last_change = format!("{} will run in {} with only this project mounted.", project.name, runtime);
            } else {
                self.last_change = "Container isolation selected, but no runtime is available; runs will refuse, not fall back silently.".into();
            }
        } else {
            self.last_change = format!("{} runs on the host.", project.name);
        }
        self.save_config();
        self.refresh_checks();
    }

    pub fn set_image(&mut self, image: &str) {
        if let Some(project) = self.selected_mut() {
            project.image = image.to_string();
        }
        self.save_config();
    }

    pub fn toggle_ai_access(&mut self) {
        if let Some(project) = self.selected_mut() {
            project.ai_access = !project.ai_access;
            self.ai_answer = None;
        }
        self.save_config();
    }

    // -- jobs --------------------------------------------------------------

    pub fn request_job(&mut self, kind: JobKind) {
        let Some(index) = self.selected else {
            self.notice = Some("Select a project first.".into());
            return;
        };
        let Some(project) = self.projects.get(index) else { return };
        let command = project.command(kind).to_string();
        if command.trim().is_empty() {
            self.notice = Some(format!("{} has no {} command configured.", project.name, kind.label().to_lowercase()));
            return;
        }
        let isolation = match project.isolation {
            Isolation::Host => "on the host".to_string(),
            Isolation::Container => match self.support.container_runtime() {
                Some(runtime) => format!("in {} with only this project mounted", runtime),
                None => {
                    self.notice = Some("This project is set to a container, but no runtime exists. Switch it to the host or install Podman.".into());
                    return;
                }
            },
        };
        self.pending = Some(Pending {
            title: format!("{} {}?", kind.verb(), project.name),
            body: format!("{} runs {} in {}.", project.name, kind.label().to_lowercase(), isolation),
            detail: command,
            action: PendingAction::Job(index, kind),
        });
    }

    pub fn approve(&mut self) {
        let Some(pending) = self.pending.take() else { return };
        match pending.action {
            PendingAction::Install(tool) => self.start_install(tool),
            PendingAction::Job(index, JobKind::Service) => self.start_service(index, JobKind::Service),
            PendingAction::Job(index, kind) => self.start_job(index, kind),
        }
    }

    pub fn cancel_pending(&mut self) {
        self.pending = None;
        self.notice = Some("Nothing ran.".into());
    }

    fn start_install(&mut self, tool: Tool) {
        let plan = match install_plan(tool, &self.support) {
            Ok(plan) => plan,
            Err(error) => {
                self.notice = Some(error);
                return;
            }
        };
        let runner = self.runner.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.install_rx = Some(rx);
        self.install_tool = Some(tool);
        self.notice = Some(format!("Installing {}…", tool.label()));
        std::thread::spawn(move || {
            let args: Vec<&str> = plan.args.iter().map(String::as_str).collect();
            let _ = tx.send(runner.run(&plan.program, &args));
        });
    }

    fn poll_install(&mut self) -> bool {
        let Some(rx) = self.install_rx.take() else { return false };
        match rx.try_recv() {
            Ok(result) => {
                let tool = self.install_tool.take().unwrap_or(Tool::Git);
                match result {
                    Ok(out) if out.code == 0 => {
                        self.notice = Some(format!("{} installed. Re-reading toolchains.", tool.label()));
                        self.last_change = format!("{} installed from the distribution source.", tool.label());
                        self.loading = false;
                        self.refresh();
                    }
                    Ok(out) => {
                        self.notice = Some(format!(
                            "{} was not installed. {}",
                            tool.label(),
                            first_line(if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr })
                        ));
                    }
                    Err(error) => self.notice = Some(format!("{} was not installed: {error}", tool.label())),
                }
                true
            }
            Err(TryRecvError::Empty) => {
                self.install_rx = Some(rx);
                false
            }
            Err(TryRecvError::Disconnected) => {
                self.install_tool = None;
                self.notice = Some("The installer stopped before reporting a result.".into());
                true
            }
        }
    }

    fn start_job(&mut self, index: usize, kind: JobKind) {
        let Some(project) = self.projects.get(index) else { return };
        let command = project.command(kind).to_string();
        let (program, args) = match invocation(project, &self.support, &command) {
            Ok(invocation) => invocation,
            Err(error) => {
                self.notice = Some(error);
                return;
            }
        };
        let id = self.next_activity;
        self.next_activity += 1;
        self.activity.insert(
            0,
            Activity {
                id,
                project: project.name.clone(),
                kind,
                command: command.clone(),
                status: ActivityStatus::Running,
                seconds: 0,
                tail: Vec::new(),
            },
        );
        self.job_tail.clear();
        self.job_started = Some(Instant::now());
        self.job_target = Some((id, index, kind));
        let runner = self.runner.clone();
        let cancel = self.job_cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.job_rx = Some(rx);
        self.notice = Some(format!("{} {}…", kind.verb(), project.name));
        self.last_change = format!("{} {} started.", kind.label(), project.name);
        std::thread::spawn(move || {
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let result = runner.run_stream(&program, &refs, &cancel, &mut |line| {
                let _ = tx.send(JobEvent::Line(line.to_string()));
            });
            let _ = tx.send(JobEvent::Done(result));
        });
    }

    fn poll_job(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = self.job_rx.take() {
            let mut done = None;
            loop {
                match rx.try_recv() {
                    Ok(JobEvent::Line(line)) => {
                        self.job_tail.push(line.clone());
                        if self.job_tail.len() > MAX_TAIL {
                            self.job_tail.remove(0);
                        }
                        if let Some((id, _, _)) = self.job_target {
                            if let Some(activity) = self.activity.iter_mut().find(|activity| activity.id == id) {
                                activity.tail.push(line);
                                if activity.tail.len() > MAX_TAIL {
                                    activity.tail.remove(0);
                                }
                            }
                        }
                        changed = true;
                    }
                    Ok(JobEvent::Done(result)) => {
                        done = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => {
                        self.job_rx = Some(rx);
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        done = Some(Err("The command stopped before reporting an exit code.".into()));
                        break;
                    }
                }
            }
            if let Some(result) = done {
                self.finish_job(result);
                changed = true;
            }
        }
        changed
    }

    fn finish_job(&mut self, result: Result<i32, String>) {
        let Some((id, _, kind)) = self.job_target.take() else { return };
        let (status, code, error) = match result {
            Ok(0) => (ActivityStatus::Passed, 0, String::new()),
            Ok(code) if code == 130 => (ActivityStatus::Stopped, code, String::new()),
            Ok(code) => (ActivityStatus::Failed, code, String::new()),
            Err(error) => (ActivityStatus::Failed, -1, error),
        };
        let elapsed = self.job_started.take().map(|started| started.elapsed().as_secs()).unwrap_or(0);
        if let Some(activity) = self.activity.iter_mut().find(|activity| activity.id == id) {
            activity.status = status;
            activity.seconds = elapsed;
            let label = match status {
                ActivityStatus::Passed => "passed".to_string(),
                ActivityStatus::Stopped => "stopped".to_string(),
                _ => format!("failed (exit {code})"),
            };
            self.notice = Some(format!("{} {} {}.", activity.kind.label(), activity.project, label));
            self.last_change = format!("{} {} {}.", activity.kind.label(), activity.project, label);
        }
        if kind != JobKind::Service {
            if status == ActivityStatus::Failed {
                self.diagnosis = Some(diagnose(&self.job_tail.join("\n")));
            }
        }
        if !error.is_empty() {
            self.notice = Some(format!("{} {}", self.notice.clone().unwrap_or_default(), error).trim().to_string());
        }
    }

    pub fn stop_job(&mut self) {
        self.job_cancel.store(true, Ordering::Relaxed);
        self.notice = Some("Stopping the running command…".into());
    }

    // -- services ----------------------------------------------------------

    pub fn running_services(&self) -> Vec<(String, JobKind, u64)> {
        self.activity
            .iter()
            .filter(|activity| activity.kind == JobKind::Service && activity.status == ActivityStatus::Running)
            .map(|activity| (activity.project.clone(), activity.kind, activity.id))
            .collect()
    }

    pub fn stop_service(&mut self, activity: u64) {
        if let Some(index) = self.services.iter().position(|service| service.activity == activity) {
            let mut service = self.services.remove(index);
            let _ = service.child.kill();
            let _ = service.child.wait();
        }
        if let Some(entry) = self.activity.iter_mut().find(|entry| entry.id == activity) {
            entry.status = ActivityStatus::Stopped;
        }
        self.notice = Some("Service stopped.".into());
    }

    fn start_service(&mut self, index: usize, kind: JobKind) {
        let Some(project) = self.projects.get(index) else { return };
        let command = project.command(kind).to_string();
        if command.trim().is_empty() {
            self.notice = Some("This project has no service command.".into());
            return;
        }
        let (program, args) = match invocation(project, &self.support, &command) {
            Ok(invocation) => invocation,
            Err(error) => {
                self.notice = Some(error);
                return;
            }
        };
        let mut command_line = Command::new(&program);
        command_line.args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        match command_line.spawn() {
            Ok(child) => {
                let id = self.next_activity;
                self.next_activity += 1;
                self.activity.insert(
                    0,
                    Activity {
                        id,
                        project: project.name.clone(),
                        kind,
                        command,
                        status: ActivityStatus::Running,
                        seconds: 0,
                        tail: Vec::new(),
                    },
                );
                self.services.push(ServiceRun { activity: id, child, started: Instant::now() });
                self.notice = Some(format!("{} service started for {}.", kind.label(), project.name));
                self.last_change = format!("Service started for {}.", project.name);
            }
            Err(error) => self.notice = Some(format!("The service did not start: {error}")),
        }
    }

    fn poll_services(&mut self) -> bool {
        let mut changed = false;
        let mut finished = Vec::new();
        for service in self.services.iter_mut() {
            match service.child.try_wait() {
                Ok(Some(status)) => finished.push((service.activity, status.code(), service.started.elapsed())),
                Ok(None) => {}
                Err(_) => finished.push((service.activity, None, service.started.elapsed())),
            }
        }
        for (id, code, elapsed) in finished {
            self.services.retain(|service| service.activity != id);
            if let Some(activity) = self.activity.iter_mut().find(|activity| activity.id == id) {
                activity.seconds = elapsed.as_secs();
                activity.status = if code == Some(0) { ActivityStatus::Passed } else { ActivityStatus::Failed };
                self.notice = Some(format!("{} service exited.", activity.project));
            }
            changed = true;
        }
        changed
    }

    // -- terminal ----------------------------------------------------------

    pub fn new_terminal_tab(&mut self) {
        let cwd = self.selected_project().map(|project| project.path.clone()).unwrap_or_default();
        let title = self.selected_project().map(|project| project.name.clone()).unwrap_or_else(|| "shell".into());
        self.terminal.new_tab(cwd, title);
    }

    pub fn run_terminal(&mut self, tab_id: u64) {
        let Some(tab) = self.terminal.tab(tab_id) else { return };
        if tab.running || self.terminal_rx.is_some() {
            self.notice = Some("A command is already running in the terminal.".into());
            return;
        }
        let command = tab.input.trim().to_string();
        if command.is_empty() {
            return;
        }
        let cwd = tab.cwd.clone();
        let profile = self.terminal.profile;
        let runner = self.runner.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.terminal_cancel = cancel.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(tab) = self.terminal.tab_mut(tab_id) {
            tab.push(LineKind::Command, format!("$ {command}"));
            tab.history.push(command.clone());
            if tab.history.len() > 50 {
                tab.history.remove(0);
            }
            tab.history_at = None;
            tab.input.clear();
            tab.running = true;
        }
        self.terminal_tab = Some(tab_id);
        self.terminal_rx = Some(rx);
        let wrapped = format!("cd {} && {}", quote(cwd.to_str().unwrap_or(".")), command);
        std::thread::spawn(move || {
            let program = profile.program();
            let result = runner.run_stream(program, &["-lc", &wrapped], &cancel, &mut |line| {
                let _ = tx.send(TerminalEvent::Line(line.to_string()));
            });
            let _ = tx.send(TerminalEvent::Done(result));
        });
    }

    pub fn stop_terminal(&mut self) {
        self.terminal_cancel.store(true, Ordering::Relaxed);
    }

    fn poll_terminal(&mut self) -> bool {
        let mut changed = false;
        if let Some(rx) = self.terminal_rx.take() {
            let Some(tab_id) = self.terminal_tab else {
                self.terminal_tab = None;
                return false;
            };
            let mut done = None;
            loop {
                match rx.try_recv() {
                    Ok(TerminalEvent::Line(line)) => {
                        if let Some(tab) = self.terminal.tab_mut(tab_id) {
                            tab.push(LineKind::Output, line);
                        }
                        changed = true;
                    }
                    Ok(TerminalEvent::Done(result)) => {
                        done = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => {
                        self.terminal_rx = Some(rx);
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        done = Some(Ok(-1));
                        break;
                    }
                }
            }
            if let Some(result) = done {
                if let Some(tab) = self.terminal.tab_mut(tab_id) {
                    tab.running = false;
                    match result {
                        Ok(code) => {
                            tab.last_exit = Some(code);
                            tab.push(
                                if code == 0 { LineKind::Notice } else { LineKind::Error },
                                format!("process exited with code {code}"),
                            );
                        }
                        Err(error) => tab.push(LineKind::Error, error),
                    }
                }
                self.terminal_tab = None;
                self.terminal_rx = None;
                changed = true;
            }
        }
        changed
    }

    pub fn terminal_history(&mut self, up: bool) {
        let Some(tab) = self.terminal.tab_mut(self.terminal.active) else { return };
        if tab.history.is_empty() {
            return;
        }
        let index = match (tab.history_at, up) {
            (Some(index), true) => index.saturating_sub(1),
            (Some(index), false) => (index + 1).min(tab.history.len() - 1),
            (None, true) => tab.history.len() - 1,
            (None, false) => return,
        };
        tab.history_at = Some(index);
        tab.input = tab.history[index].clone();
    }

    // -- AI ----------------------------------------------------------------

    pub fn ask(&mut self) {
        let prompt = self.ai_prompt.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        self.ai_answer = Some(self.answer_for(&prompt));
        self.ai_prompt.clear();
    }

    pub fn ask_preset(&mut self, prompt: &str) {
        self.ai_prompt = prompt.to_string();
        self.ask();
    }

    pub fn answer_for(&self, prompt: &str) -> String {
        let prompt_lower = prompt.to_lowercase();
        let Some(project) = self.selected_project() else {
            return "Select a project first. Aether does not scan outside the projects you open.".into();
        };
        if !project.ai_access {
            return format!(
                "Aether cannot read {}. Tick “Allow Aether to read this project” in Projects; only then can it inspect manifests, file names and build output.",
                project.name
            );
        }
        if prompt_lower.contains("fail") || prompt_lower.contains("error") || prompt_lower.contains("why") {
            if self.job_tail.is_empty() {
                if let Some(diagnosis) = &self.diagnosis {
                    return diagnosis_text(diagnosis);
                }
                return "There is no captured build output yet. Run a build or test, then ask again.".into();
            }
            diagnosis_text(&diagnose(&self.job_tail.join("\n")))
        } else if prompt_lower.contains("test") {
            format!(
                "{0} tests with `{1}`. Aether can run it only after you approve the command, then it reads the output. It never changes test files.",
                project.name, if project.test.is_empty() { "no configured command" } else { &project.test }
            )
        } else if prompt_lower.contains("run") || prompt_lower.contains("start") {
            format!(
                "{0} starts with `{1}`. A service stays in the background until you stop it, and only runs after approval.",
                project.name,
                if project.service.is_empty() { project.run.as_str() } else { project.service.as_str() }
            )
        } else if prompt_lower.contains("container") || prompt_lower.contains("isolat") {
            match project.isolation {
                Isolation::Host => format!(
                    "{} runs on the host. Switch it to Container in Environments to mount only its directory in a rootless runtime.",
                    project.name
                ),
                Isolation::Container => format!(
                    "{} runs in {}. Only {} is mounted, at /workspace; all capabilities are dropped and host namespaces are not shared.",
                    project.name,
                    project.image,
                    project.path.display()
                ),
            }
        } else {
            explain_project(project)
        }
    }

    pub fn run_diagnosis(&mut self) {
        if self.job_tail.is_empty() {
            self.diagnosis = None;
            self.notice = Some("There is no captured build output to diagnose yet.".into());
        } else {
            self.diagnosis = Some(diagnose(&self.job_tail.join("\n")));
        }
    }
}

/// A small, explainable diagnosis. It never claims a certainty it cannot show:
/// every suggestion is tied to a line in the captured output.
pub fn diagnose(output: &str) -> Diagnosis {
    let lower = output.to_lowercase();
    let mut evidence = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let marker = trimmed.to_lowercase();
        if marker.contains("error")
            || marker.contains("not found")
            || marker.contains("cannot find")
            || marker.contains("no such file")
            || marker.contains("undefined reference")
            || marker.contains("permission denied")
            || marker.contains("module not found")
        {
            evidence.push(trimmed.chars().take(140).collect::<String>());
            if evidence.len() >= 4 {
                break;
            }
        }
    }
    let (headline, fix) = if lower.contains("e0432") || lower.contains("unresolved import") || lower.contains("could not find `") {
        (
            "Rust could not resolve an import or crate.",
            vec![
                "Check the path and the crate name in Cargo.toml.".into(),
                "Run `cargo update` only if the dependency exists but is not resolved.".into(),
                "Aether will not edit the source; make the change in your editor.".into(),
            ],
        )
    } else if lower.contains("module not found") || lower.contains("cannot find module") {
        (
            "Node.js cannot find a module.",
            vec![
                "Run the project's package install step (for example `npm install`).".into(),
                "Check that the import path matches the file name and casing.".into(),
            ],
        )
    } else if lower.contains("modulenotfounderror") || lower.contains("no module named") {
        (
            "Python cannot import a module.",
            vec![
                "Activate the project's virtual environment before building.".into(),
                "Install the missing package into that environment, not system Python.".into(),
            ],
        )
    } else if lower.contains("command not found") || lower.contains("not recognized as an internal") {
        (
            "A required command is not installed or not on PATH.",
            vec![
                "Install the missing toolchain from the Toolchains section.".into(),
                "Reopen the terminal after installation so PATH is refreshed.".into(),
            ],
        )
    } else if lower.contains("permission denied") || lower.contains("eacces") {
        (
            "A file or directory permission blocked the command.",
            vec![
                "Check ownership of the project and its build directory.".into(),
                "Do not use elevated privileges for a user project; fix ownership instead.".into(),
            ],
        )
    } else if lower.contains("no space left") {
        (
            "The device ran out of space.",
            vec!["Clear build artefacts or free space before retrying.".into()],
        )
    } else if lower.contains("undefined reference") || lower.contains("linker command failed") {
        (
            "The linker could not resolve a symbol.",
            vec![
                "Check that the library is installed and passed to the link step.".into(),
                "Check the development-library package in Toolchains.".into(),
            ],
        )
    } else if lower.contains("error") {
        (
            "The build reported errors; the first one is the one to fix.",
            vec![
                "Read the first error, not the last line of the log.".into(),
                "Fix that cause, then rebuild; cascading errors often disappear.".into(),
            ],
        )
    } else {
        (
            "No recognised error pattern was found in the captured output.",
            vec!["Open the full build output in Projects and inspect the exit code.".into()],
        )
    };
    Diagnosis { headline: headline.into(), evidence, fix }
}

fn diagnosis_text(diagnosis: &Diagnosis) -> String {
    let mut text = diagnosis.headline.clone();
    if !diagnosis.evidence.is_empty() {
        text.push_str("\n\nEvidence:\n");
        for line in diagnosis.evidence.iter().take(4) {
            text.push_str(&format!("· {line}\n"));
        }
    }
    if !diagnosis.fix.is_empty() {
        text.push_str("\nSuggested next steps (nothing is applied):\n");
        for line in diagnosis.fix.iter().take(4) {
            text.push_str(&format!("· {line}\n"));
        }
    }
    text
}

/// Explain a project from its manifest, README and file names — read-only.
pub fn explain_project(project: &Project) -> String {
    let mut text = format!(
        "{} is a {} project at {}.\nGit: {}.\n",
        project.name,
        project.kind.label(),
        project.path.display(),
        project.branch_label()
    );
    if !project.last_commit.is_empty() {
        text.push_str(&format!("Last commit: {}.\n", project.last_commit));
    }
    let manifest = match project.kind {
        ProjectKind::Rust => Some("Cargo.toml"),
        ProjectKind::Node => Some("package.json"),
        ProjectKind::Python => Some("pyproject.toml"),
        ProjectKind::Go => Some("go.mod"),
        _ => None,
    };
    if let Some(name) = manifest {
        let path = project.path.join(name);
        if let Ok(body) = std::fs::read_to_string(&path) {
            let summary: Vec<String> = body
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .take(8)
                .map(|line| line.chars().take(100).collect())
                .collect();
            if !summary.is_empty() {
                text.push_str(&format!("\n{name} starts with:\n"));
                for line in summary {
                    text.push_str(&format!("· {line}\n"));
                }
            }
        }
    }
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    count_sources(&project.path, 0, &mut counts, 200);
    if !counts.is_empty() {
        let list: Vec<String> = counts.iter().map(|(ext, count)| format!("{count} .{ext}")).collect();
        text.push_str(&format!("\nSource files (first 200): {}.\n", list.join(", ")));
    }
    if let Ok(readme) = std::fs::read_to_string(project.path.join("README.md")) {
        if let Some(line) = readme.lines().map(str::trim).find(|line| !line.is_empty() && !line.starts_with('#')) {
            text.push_str(&format!("README: {}.\n", line.chars().take(180).collect::<String>()));
        }
    }
    text.push_str(&format!(
        "\nBuild: `{}`\nTest: `{}`\nIsolation: {}.\nAether has not changed any file.",
        if project.build.is_empty() { "not configured" } else { &project.build },
        if project.test.is_empty() { "not configured" } else { &project.test },
        project.isolation.label()
    ));
    text
}

fn count_sources(dir: &Path, depth: usize, counts: &mut BTreeMap<&'static str, usize>, limit: usize) {
    if depth > 3 || counts.values().sum::<usize>() >= limit {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            if name.starts_with('.') || matches!(name.as_str(), "target" | "node_modules" | "build" | "dist" | ".git") {
                continue;
            }
            count_sources(&path, depth + 1, counts, limit);
        } else if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
            let key = match ext {
                "rs" => "rs",
                "ts" => "ts",
                "tsx" => "tsx",
                "js" => "js",
                "jsx" => "jsx",
                "py" => "py",
                "go" => "go",
                "c" => "c",
                "h" => "h",
                "cpp" => "cpp",
                "cc" => "cc",
                "toml" => "toml",
                "json" => "json",
                "md" => "md",
                _ => continue,
            };
            *counts.entry(key).or_insert(0) += 1;
        }
    }
}

pub fn config_path() -> PathBuf {
    if let Ok(path) = std::env::var("AETHER_DEV_CONFIG") {
        return PathBuf::from(path);
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("aether").join("dev.conf");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("aether").join("dev.conf");
    }
    std::env::temp_dir().join("aether-dev.conf")
}
