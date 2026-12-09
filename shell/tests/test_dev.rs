//! Integration tests for the optional Aether Dev engine.
//!
//! These run against scripted command output and temporary directories. They
//! prove detection, project reads, isolation flags, approval boundaries and AI
//! authorization without requiring a toolchain or a container runtime.

use aether_shell::dev::{
    collect_support, collect_tools, container_args, demo_dev, diagnose, discover_projects,
    install_plan, invocation, load_projects_from, quote, save_projects_to, Dev, Isolation, JobKind,
    PackageManager, ProjectKind, ScriptRunner, Support, Tool,
};
use std::sync::Arc;
use std::time::Duration;

fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("aether-dev-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn project_fixture(root: &std::path::Path, name: &str, manifest: &str) -> std::path::PathBuf {
    let path = root.join(name);
    std::fs::create_dir_all(path.join(".git")).unwrap();
    std::fs::write(path.join(manifest), "fixture\n").unwrap();
    path
}

#[test]
fn detects_tools_and_package_sources() {
    let runner = ScriptRunner::new();
    runner.add("pacman -V", 0, "Pacman v7.0.0");
    runner.add("pkexec --version", 0, "pkexec 126");
    runner.add("podman --version", 0, "podman version 5.3.2");
    runner.add("git --version", 0, "git version 2.47.1");
    runner.add("cargo --version", 0, "cargo 1.84.0");
    runner.add("sh -c true", 0, "");
    let support = collect_support(&runner);
    assert!(support.pacman && support.pkexec && support.podman && support.git);
    assert_eq!(support.manager(), PackageManager::Pacman);
    assert_eq!(support.container_runtime(), Some("podman"));
    let tools = collect_tools(&runner, &support);
    let rust = tools.iter().find(|tool| tool.tool == Tool::Rust).unwrap();
    assert!(rust.installed && rust.version.contains("1.84"));
    assert!(!tools.iter().find(|tool| tool.tool == Tool::Node).unwrap().installed);
}

#[test]
fn install_plans_use_supported_sources_and_no_shell() {
    let support = Support { pacman: true, pkexec: true, ..Support::default() };
    let plan = install_plan(Tool::Git, &support).unwrap();
    assert_eq!(plan.program, "pkexec");
    assert_eq!(plan.args[0], "pacman");
    assert!(plan.args.iter().any(|arg| arg == "git"));
    assert!(!plan.display().contains("&&"));
    assert!(!plan.display().contains(';'));
    let unknown = install_plan(Tool::Git, &Support::default());
    assert!(unknown.is_err());
}

#[test]
fn version_managers_are_preferred_when_present() {
    let support = Support { rustup: true, fnm: true, pacman: true, ..Support::default() };
    assert_eq!(install_plan(Tool::Rust, &support).unwrap().program, "rustup");
    assert_eq!(install_plan(Tool::Node, &support).unwrap().program, "fnm");
}

#[test]
fn discovers_git_projects_and_reads_branch_only() {
    let root = temp_root("discover");
    let alpha = project_fixture(&root, "alpha", "Cargo.toml");
    let _plain = root.join("not-a-project");
    std::fs::create_dir_all(&_plain).unwrap();
    let path = alpha.to_str().unwrap();
    let runner = ScriptRunner::new();
    runner.add(&format!("git -C {path} rev-parse --abbrev-ref HEAD"), 0, "main\n");
    runner.add(&format!("git -C {path} status --porcelain"), 0, " M src/lib.rs\n");
    runner.add(&format!("git -C {path} log -1 --format=%h %s"), 0, "abc1234 baseline\n");
    let projects = discover_projects(&runner, &[root.clone()], true);
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "alpha");
    assert_eq!(projects[0].branch, "main");
    assert_eq!(projects[0].dirty, 1);
    assert!(projects[0].last_commit.contains("abc1234"));
    assert!(projects[0].last_commit.len() > 0);
    let calls = runner.calls().join("\n");
    assert!(!calls.contains("commit "));
    assert!(!calls.contains("push"));
    assert!(!calls.contains("checkout"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn project_kinds_have_real_defaults() {
    assert_eq!(ProjectKind::Rust.default_build(), "cargo build");
    assert_eq!(ProjectKind::Node.default_test(), "npm test");
    assert_eq!(ProjectKind::Python.default_test(), "python3 -m pytest -q");
    assert_eq!(ProjectKind::CMake.default_build(), "cmake -S . -B build && cmake --build build");
}

#[test]
fn container_plan_cannot_escalate() {
    let project = std::path::PathBuf::from("/home/dev/alpha");
    let args = container_args("podman", &project, "rust:1", "cargo test").unwrap();
    assert!(args.contains(&"--userns=keep-id".to_string()));
    assert!(args.contains(&"--cap-drop=all".to_string()));
    assert!(args.contains(&"no-new-privileges".to_string()));
    assert!(!args.iter().any(|arg| arg == "--privileged"));
    assert!(!args.iter().any(|arg| arg.contains("--net=host") || arg == "--network=host"));
    assert!(!args.iter().any(|arg| arg.contains("--pid=host")));
    assert!(!args.iter().any(|arg| arg.contains("docker.sock")));
    assert_eq!(args.iter().filter(|arg| arg.contains(":/workspace")).count(), 1);
    assert!(container_args("podman", &project, "  ", "true").is_err());
    assert!(container_args("podman", &project, "rust:1", "").is_err());
}

#[test]
fn host_invocation_quotes_the_directory() {
    let root = temp_root("quote");
    let dir = root.join("a project's dir");
    std::fs::create_dir_all(&dir).unwrap();
    let project = aether_shell::dev::Project {
        path: dir.clone(),
        name: "q".into(),
        kind: ProjectKind::Rust,
        branch: "main".into(),
        dirty: 0,
        last_commit: String::new(),
        build: "cargo build".into(),
        test: String::new(),
        run: String::new(),
        service: String::new(),
        isolation: Isolation::Host,
        image: "rust:1".into(),
        ai_access: false,
    };
    let support = Support { shell: true, ..Support::default() };
    let (program, args) = invocation(&project, &support, "cargo build").unwrap();
    assert_eq!(program, "sh");
    assert_eq!(args[0], "-lc");
    assert!(args[1].contains("a project'\\''s dir"));
    assert!(args[1].ends_with("&& cargo build"));
    assert_eq!(quote("it's"), "'it'\\''s'");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn saved_configuration_round_trips_without_touching_the_project() {
    let root = temp_root("config");
    let path = project_fixture(&root, "alpha", "Cargo.toml");
    let manifest = std::fs::read_to_string(path.join("Cargo.toml")).unwrap();
    let project = aether_shell::dev::Project {
        path: path.clone(),
        name: "alpha".into(),
        kind: ProjectKind::Rust,
        branch: "main".into(),
        dirty: 0,
        last_commit: String::new(),
        build: "cargo build --release".into(),
        test: "cargo test".into(),
        run: String::new(),
        service: String::new(),
        isolation: Isolation::Container,
        image: "rust:1".into(),
        ai_access: true,
    };
    let config = root.join("dev.conf");
    save_projects_to(&config, &[project]).unwrap();
    let loaded = load_projects_from(&config);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].build, "cargo build --release");
    assert_eq!(loaded[0].isolation, "container");
    assert!(loaded[0].ai_access);
    assert_eq!(std::fs::read_to_string(path.join("Cargo.toml")).unwrap(), manifest);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn approval_comes_before_build_commands() {
    let root = temp_root("approval");
    let path = project_fixture(&root, "alpha", "Cargo.toml");
    let runner = Arc::new(ScriptRunner::new());
    runner.add("sh *", 0, "Finished dev profile\n");
    let support = Support { git: true, shell: true, ..Support::default() };
    let tools = collect_tools(runner.as_ref(), &support);
    runner.clear_calls();
    let project = aether_shell::dev::Project {
        path: path.clone(),
        name: "alpha".into(),
        kind: ProjectKind::Rust,
        branch: "main".into(),
        dirty: 0,
        last_commit: String::new(),
        build: "cargo build".into(),
        test: "cargo test".into(),
        run: String::new(),
        service: String::new(),
        isolation: Isolation::Host,
        image: "rust:1".into(),
        ai_access: false,
    };
    let mut dev = Dev::fixture(runner.clone(), vec![project], support, tools);
    dev.request_job(JobKind::Build);
    assert!(dev.pending.is_some());
    assert!(runner.calls().is_empty(), "requesting a build must run nothing");
    dev.approve();
    for _ in 0..100 {
        dev.poll();
        if dev.activity.first().is_some_and(|activity| activity.status != aether_shell::dev::ActivityStatus::Running) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dev.activity[0].status, aether_shell::dev::ActivityStatus::Passed);
    assert!(runner.calls().iter().any(|call| call.starts_with("sh -lc")));
    assert!(dev.activity[0].tail.iter().any(|line| line.contains("Finished")));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn approved_install_runs_the_exact_planned_command() {
    let runner = Arc::new(ScriptRunner::new());
    runner.add("pkexec pacman -S --needed --noconfirm git", 0, "installed git\n");
    let support = Support { pacman: true, pkexec: true, git: true, shell: true, ..Support::default() };
    let mut dev = Dev::fixture(runner.clone(), vec![demo_dev().projects[0].clone()], support, Vec::new());
    dev.project_mut(0).isolation = Isolation::Host;
    dev.request_install(Tool::Git);
    assert!(dev.pending.is_some(), "install must be pending");
    assert!(!runner.calls().iter().any(|call| call.contains("pacman")), "install ran before approval");
    dev.approve();
    for _ in 0..100 {
        dev.poll();
        if runner.calls().iter().any(|call| call == "pkexec pacman -S --needed --noconfirm git") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(runner.calls().iter().any(|call| call == "pkexec pacman -S --needed --noconfirm git"));
}

#[test]
fn job_without_a_command_is_refused() {
    let runner = Arc::new(ScriptRunner::new());
    let mut dev = demo_dev();
    dev.projects[0].build.clear();
    dev.request_job(JobKind::Build);
    assert!(dev.pending.is_none());
    let _ = runner;
}

#[test]
fn ai_requires_authorization_and_never_runs_commands() {
    let runner = Arc::new(ScriptRunner::new());
    let mut dev = demo_dev();
    // demo uses its own runner; construct a fixture to inspect calls.
    let support = Support { git: true, shell: true, ..Support::default() };
    let tools = collect_tools(runner.as_ref(), &support);
    runner.clear_calls();
    let mut project = dev.projects[0].clone();
    project.ai_access = false;
    let fixture = Dev::fixture(runner.clone(), vec![project], support, tools);
    let mut fixture = fixture;
    let answer = fixture.answer_for("explain this code");
    assert!(answer.contains("cannot read"));
    assert!(runner.calls().is_empty());
    fixture.project_mut(0).ai_access = true;
    let answer = fixture.answer_for("explain this code");
    assert!(answer.contains("aether-os"));
    assert!(answer.contains("not changed"));
    assert!(runner.calls().is_empty());
    let _ = &mut dev;
}

#[test]
fn diagnosis_is_tied_to_captured_output() {
    let d = diagnose("error[E0432]: unresolved import `crate::missing`");
    assert!(d.headline.to_lowercase().contains("resolve"));
    assert!(!d.evidence.is_empty());
    assert!(!d.fix.is_empty());
    let d = diagnose("ModuleNotFoundError: No module named 'requests'");
    assert!(d.headline.to_lowercase().contains("python"));
    let d = diagnose("bash: cargo: command not found");
    assert!(d.headline.to_lowercase().contains("command"));
    let d = diagnose("Finished dev profile");
    assert!(d.headline.to_lowercase().contains("no recognised"));
}

#[test]
fn terminal_tabs_splits_and_search_are_bounded() {
    let mut dev = demo_dev();
    dev.section = aether_shell::dev::Section::Terminal;
    let first = dev.terminal.active;
    dev.new_terminal_tab();
    assert_eq!(dev.terminal.tabs.len(), 3);
    assert_ne!(dev.terminal.active, first);
    assert!(dev.terminal.split.is_some());
    dev.terminal.toggle_split();
    assert!(dev.terminal.split.is_none());
    dev.terminal.toggle_split();
    assert!(dev.terminal.split.is_some());
    dev.terminal.search = "ready".into();
    assert!(dev.terminal.visible(first).iter().all(|line| line.text.to_lowercase().contains("ready")));
    for index in 0..(aether_shell::dev::MAX_LINES + 5) {
        if let Some(tab) = dev.terminal.tab_mut(dev.terminal.active) {
            tab.push(aether_shell::dev::LineKind::Output, format!("line {index}"));
        }
    }
    assert_eq!(dev.terminal.tab(dev.terminal.active).unwrap().lines.len(), aether_shell::dev::MAX_LINES);
}

#[test]
fn demo_state_is_complete_and_honest() {
    let dev = demo_dev();
    assert_eq!(dev.projects.len(), 2);
    assert!(dev.support.container_runtime().is_some());
    assert!(dev.checks.iter().any(|check| check.label == "Permission boundary"));
    assert!(dev.projects.iter().any(|project| project.isolation == Isolation::Container));
    assert!(dev.activity.iter().any(|activity| activity.kind == JobKind::Build));
    assert!(dev.terminal.split.is_some());
}

#[test]
fn no_temporary_rules_leak_into_the_engine() {
    // The inspection pass once used a capture filter; it must not be part of the
    // engine's public API or command construction.
    let project = std::path::PathBuf::from("/tmp/p");
    let args = container_args("podman", &project, "rust:1", "true").unwrap();
    assert!(!args.join(" ").contains("AETHER_CAPTURE"));
    assert!(!quote("x").contains("AETHER_CAPTURE"));
    let plan = install_plan(Tool::Git, &Support { pacman: true, ..Support::default() }).unwrap();
    assert!(!plan.display().contains("AETHER_CAPTURE"));
}
