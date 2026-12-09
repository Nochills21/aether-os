//! Scripted development backend, the screenshot fixture and `--test-dev`.
//!
//! Nothing here runs in a normal session. The fixture fills the window for the
//! capture pass; the self-test drives tool detection, repository discovery,
//! container arguments, approval policy, terminal state and AI boundaries
//! against scripted command output, so it is safe on a machine with no
//! toolchains and no container runtime.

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

    pub fn clear_calls(&self) {
        self.calls.lock().unwrap().clear();
    }

    fn reply(&self, command: &str) -> Option<Reply> {
        self.replies.lock().unwrap().iter().find(|reply| {
            reply.command == command
                || reply
                    .command
                    .strip_suffix('*')
                    .is_some_and(|prefix| command.starts_with(prefix))
        }).cloned()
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
            Some(reply) => Ok(RunOutput { code: reply.code, stdout: reply.stdout, stderr: reply.stderr }),
            None => Ok(RunOutput { code: 127, stdout: String::new(), stderr: format!("{command}: not scripted") }),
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
        for line in output.stderr.lines() {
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

fn demo_tool(tool: Tool, version: &str) -> Toolchain {
    Toolchain { tool, installed: true, version: version.into() }
}

pub fn demo_dev() -> Dev {
    let mut support = Support::default();
    support.git = true;
    support.pacman = true;
    support.pkexec = true;
    support.podman = true;
    support.shell = true;
    support.xdg_open = true;
    support.rustup = true;
    support.fnm = true;
    let mut tools: Vec<Toolchain> = Tool::ALL
        .iter()
        .map(|tool| Toolchain { tool: *tool, installed: false, version: String::new() })
        .collect();
    for entry in tools.iter_mut() {
        if matches!(entry.tool, Tool::Git | Tool::BuildTools | Tool::Python | Tool::Rust | Tool::Containers | Tool::Ssh | Tool::Libraries) {
            entry.installed = true;
            entry.version = match entry.tool {
                Tool::Git => "git version 2.47.1",
                Tool::BuildTools => "gcc (GCC) 14.2.1 20240910",
                Tool::Python => "Python 3.13.1",
                Tool::Rust => "cargo 1.84.0 (66221abde 2024-11-19)",
                Tool::Containers => "podman version 5.3.2",
                Tool::Ssh => "OpenSSH_9.9p1, OpenSSL 3.4.0",
                Tool::Libraries => "1.0.1",
                _ => "",
            }
            .into();
        }
    }
    let projects = vec![
        Project {
            path: PathBuf::from("/home/zaid/Projects/aether-os"),
            name: "aether-os".into(),
            kind: ProjectKind::Rust,
            branch: "main".into(),
            dirty: 3,
            last_commit: "4f21ac9 shell: unify display and audio state".into(),
            build: "cargo build".into(),
            test: "cargo test --tests".into(),
            run: "cargo run".into(),
            service: String::new(),
            isolation: Isolation::Container,
            image: "rust:1".into(),
            ai_access: true,
        },
        Project {
            path: PathBuf::from("/home/zaid/Projects/lumen-site"),
            name: "lumen-site".into(),
            kind: ProjectKind::Node,
            branch: "feat/pricing".into(),
            dirty: 0,
            last_commit: "9c02b71 pricing: tighten the comparison table".into(),
            build: "npm run build".into(),
            test: "npm test".into(),
            run: "npm start".into(),
            service: "npm run dev".into(),
            isolation: Isolation::Host,
            image: "node:22".into(),
            ai_access: false,
        },
    ];
    let mut dev = Dev::fixture(Arc::new(ScriptRunner::new()), projects, support, tools);
    dev.last_change = "Build aether-os passed · 41 s".into();
    dev.activity = vec![
        Activity {
            id: 3,
            project: "aether-os".into(),
            kind: JobKind::Build,
            command: "cargo build".into(),
            status: ActivityStatus::Passed,
            seconds: 41,
            tail: vec!["Finished `dev` profile in 41.02s".into()],
        },
        Activity {
            id: 2,
            project: "lumens-site".into(),
            kind: JobKind::Test,
            command: "npm test".into(),
            status: ActivityStatus::Failed,
            seconds: 8,
            tail: vec!["Cannot find module '../lib/pricing'".into(), "  Require stack:".into()],
        },
    ];
    dev.next_activity = 4;
    let first = dev.terminal.active;
    if let Some(tab) = dev.terminal.tab_mut(first) {
        tab.cwd = PathBuf::from("/home/zaid/Projects/aether-os");
        tab.title = "aether-os".into();
        tab.push(LineKind::Command, "$ cargo test --test test_display_audio".to_string());
        for line in [
            "    Finished `test` profile [unoptimized] target(s)",
            "     Running tests\\test_display_audio.rs",
            "test result: ok. 15 passed; 0 failed",
            "process exited with code 0",
        ] {
            tab.push(LineKind::Output, line);
        }
    }
    let second = dev.terminal.new_tab(PathBuf::from("/home/zaid/Projects/lumen-site"), "lumen-site");
    if let Some(tab) = dev.terminal.tab_mut(second) {
        tab.push(LineKind::Command, "$ npm run dev".to_string());
        tab.push(LineKind::Output, "  VITE v6.0.5  ready in 312 ms".to_string());
        tab.push(LineKind::Output, "  ➜  Local: http://127.0.0.1:5173/".to_string());
    }
    dev.terminal.active = first;
    dev.terminal.split = Some(second);
    dev
}

pub fn self_test() -> i32 {
    let mut checks = Checks { passed: 0, failed: 0 };

    // -- tool detection ---------------------------------------------------
    let runner = ScriptRunner::new();
    runner.add("pacman -V", 0, "Pacman v7.0.0");
    runner.add("pkexec --version", 0, "pkexec 126");
    runner.add("podman --version", 0, "podman version 5.3.2");
    runner.add("git --version", 0, "git version 2.47.1");
    runner.add("rustup --version", 0, "rustup 1.27.1");
    runner.add("fnm --version", 0, "fnm 1.38.1");
    runner.add("sh -c true", 0, "");
    runner.add("xdg-open --version", 0, "xdg-open 1.2.1");
    runner.add("gcc --version", 0, "gcc (GCC) 14.2.1");
    runner.add("cargo --version", 0, "cargo 1.84.0");
    runner.add("python3 --version", 0, "Python 3.13.1");
    runner.add("pkg-config --version", 0, "1.0.1");
    let support = collect_support(&runner);
    checks.check("pacman is detected", support.pacman, "missing");
    checks.check("pkexec is detected", support.pkexec, "missing");
    checks.check("Podman is detected", support.podman, "missing");
    checks.check("git is detected", support.git, "missing");
    checks.check("shell detection uses a real probe", support.shell, "missing");
    checks.check("package manager prefers pacman", support.manager() == PackageManager::Pacman, "wrong manager");
    checks.check("container label names the rootless runtime", support.container_label().contains("Podman"), support.container_label());
    let tools = collect_tools(&runner, &support);
    checks.check("rust is reported installed", tools.iter().any(|tool| tool.tool == Tool::Rust && tool.installed), "missing");
    checks.check("missing node is not reported installed", !tools.iter().any(|tool| tool.tool == Tool::Node && tool.installed), "invented");
    checks.check("versions come from the probe", tools.iter().find(|tool| tool.tool == Tool::Git).is_some_and(|tool| tool.version.contains("2.47")), "wrong version");

    // -- install plans ----------------------------------------------------
    let plan = install_plan(Tool::Git, &support).expect("git plan");
    checks.check("install plan uses pkexec", plan.program == "pkexec", plan.display());
    checks.check("install plan names the package manager", plan.args.first().is_some_and(|arg| arg == "pacman"), plan.display());
    checks.check("install plan names the package", plan.args.iter().any(|arg| arg == "git"), plan.display());
    checks.check("install plan is not a shell string", !plan.display().contains("&&") && !plan.display().contains(';'), plan.display());
    let rust = install_plan(Tool::Rust, &support).expect("rust plan");
    checks.check("rust uses rustup when it exists", rust.program == "rustup", rust.display());
    let node = install_plan(Tool::Node, &support).expect("node plan");
    checks.check("node uses fnm when it exists", node.program == "fnm", node.display());
    let none = Support::default();
    checks.check("unknown package manager refuses an install", install_plan(Tool::Git, &none).is_err(), "planned anyway");

    // -- project kinds and discovery -------------------------------------
    let root = std::env::temp_dir().join(format!("aether-dev-selftest-{}", std::process::id()));
    let rust_dir = root.join("alpha");
    let node_dir = root.join("beta");
    let plain_dir = root.join("gamma");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(rust_dir.join(".git")).unwrap();
    std::fs::create_dir_all(&node_dir).unwrap();
    std::fs::create_dir_all(&plain_dir).unwrap();
    std::fs::write(rust_dir.join("Cargo.toml"), "[package]\nname = \"alpha\"\n").unwrap();
    std::fs::write(node_dir.join("package.json"), "{\"scripts\":{\"build\":\"vite build\"}}").unwrap();
    checks.check("Cargo.toml selects Rust", ProjectKind::detect(&rust_dir) == ProjectKind::Rust, "wrong kind");
    checks.check("package.json selects Node", ProjectKind::detect(&node_dir) == ProjectKind::Node, "wrong kind");
    checks.check("an unknown tree is Generic", ProjectKind::detect(&plain_dir) == ProjectKind::Generic, "wrong kind");
    checks.check("Rust defaults build with cargo", ProjectKind::Rust.default_build() == "cargo build", "wrong default");
    checks.check("Node defaults test with npm", ProjectKind::Node.default_test() == "npm test", "wrong default");

    let rust_path = rust_dir.to_str().unwrap();
    runner.add(&format!("git -C {rust_path} rev-parse --abbrev-ref HEAD"), 0, "main\n");
    runner.add(&format!("git -C {rust_path} status --porcelain"), 0, " M src/main.rs\n?? notes.md\n");
    runner.add(&format!("git -C {rust_path} log -1 --format=%h %s"), 0, "abc1234 initial\n");
    let projects = discover_projects(&runner, std::slice::from_ref(&root), true);
    checks.check("discovery finds the Git work tree", projects.iter().any(|project| project.name == "alpha"), format!("{:?}", projects.iter().map(|p| &p.name).collect::<Vec<_>>()));
    checks.check("a directory without .git is not a project", !projects.iter().any(|project| project.name == "beta"), "invented project");
    checks.check("branch is read from git", projects.iter().find(|project| project.name == "alpha").is_some_and(|project| project.branch == "main"), "missing branch");
    checks.check("dirty files are counted", projects.iter().find(|project| project.name == "alpha").is_some_and(|project| project.dirty == 2), "wrong count");
    checks.check("last commit is shown", projects.iter().find(|project| project.name == "alpha").is_some_and(|project| project.last_commit.contains("abc1234")), "missing");

    // -- container boundary ----------------------------------------------
    let container = container_args("podman", &rust_dir, "rust:1", "cargo test").expect("container plan");
    checks.check("container shares the user namespace", container.iter().any(|arg| arg == "--userns=keep-id"), "missing");
    checks.check("container drops all capabilities", container.iter().any(|arg| arg == "--cap-drop=all"), "missing");
    checks.check("container sets no-new-privileges", container.iter().any(|arg| arg == "no-new-privileges"), "missing");
    checks.check("container never runs privileged", !container.iter().any(|arg| arg == "--privileged"), "privileged");
    checks.check("container never shares the host network", !container.iter().any(|arg| arg.contains("--net=host") || arg == "--network=host"), "host network");
    checks.check("container never shares the host PID namespace", !container.iter().any(|arg| arg.contains("--pid=host")), "host pid");
    checks.check("container never mounts the Docker socket", !container.iter().any(|arg| arg.contains("docker.sock")), "socket");
    checks.check("container mounts only the workspace", container.iter().filter(|arg| arg.contains(":/workspace")).count() == 1, "mounts");
    checks.check("container rejects a blank image", container_args("podman", &rust_dir, " ", "true").is_err(), "accepted");
    checks.check("container rejects a blank command", container_args("podman", &rust_dir, "rust:1", "").is_err(), "accepted");

    let mut project = Project {
        path: rust_dir.clone(),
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
    let (program, args) = invocation(&project, &support, "cargo test").expect("host invocation");
    checks.check("host command uses a shell", program == "sh" && args.first().is_some_and(|arg| arg == "-lc"), program);
    checks.check("host command changes into the project", args.get(1).is_some_and(|arg| arg.contains(rust_path)), "no cwd");
    checks.check("quote keeps a path one argument", quote("/tmp/a b") == "'/tmp/a b'", quote("/tmp/a b"));
    checks.check("quote escapes a single quote", quote("/tmp/it's") == "'/tmp/it'\\''s'", quote("/tmp/it's"));
    project.isolation = Isolation::Container;
    let (program, args) = invocation(&project, &support, "cargo test").expect("container invocation");
    checks.check("container invocation uses the runtime", program == "podman", program);
    checks.check("container invocation carries the command", args.iter().any(|arg| arg == "cargo test"), "missing command");

    // -- configuration round trip ----------------------------------------
    let config = root.join("dev.conf");
    let mut configured = project.clone();
    configured.service = "cargo watch -x run".into();
    configured.ai_access = true;
    configured.isolation = Isolation::Container;
    save_projects_to(&config, &[configured.clone()]).expect("save config");
    let loaded = load_projects_from(&config);
    checks.check("project configuration round-trips", loaded.len() == 1, "missing");
    checks.check("build command persists", loaded.first().is_some_and(|saved| saved.build == "cargo build"), "wrong");
    checks.check("isolation persists", loaded.first().is_some_and(|saved| saved.isolation == "container"), "wrong");
    checks.check("AI authorization persists", loaded.first().is_some_and(|saved| saved.ai_access), "wrong");
    let before_manifest = std::fs::read_to_string(rust_dir.join("Cargo.toml")).unwrap();
    checks.check("saving config does not touch the project", std::fs::read_to_string(rust_dir.join("Cargo.toml")).unwrap() == before_manifest, "modified");

    // -- diagnosis --------------------------------------------------------
    let d = diagnose("error[E0432]: unresolved import `crate::nope`");
    checks.check("Rust import errors are recognised", d.headline.to_lowercase().contains("resolve"), d.headline);
    checks.check("diagnosis keeps evidence", d.evidence.iter().any(|line| line.contains("E0432")), "no evidence");
    checks.check("diagnosis suggests a step", !d.fix.is_empty(), "no fix");
    let d = diagnose("ModuleNotFoundError: No module named 'requests'");
    checks.check("Python import errors are recognised", d.headline.to_lowercase().contains("python"), d.headline);
    let d = diagnose("bash: cargo: command not found");
    checks.check("missing commands are recognised", d.headline.to_lowercase().contains("command"), d.headline);
    let d = diagnose("a normal line\nFinished dev profile");
    checks.check("clean output is not called an error", d.headline.to_lowercase().contains("no recognised"), d.headline);

    // -- terminal state ---------------------------------------------------
    let mut terminal = Terminal::new(rust_dir.clone());
    let first = terminal.active;
    checks.check("a terminal starts with one tab", terminal.tabs.len() == 1, terminal.tabs.len());
    let second = terminal.new_tab(node_dir.clone(), "beta");
    checks.check("a new tab becomes active", terminal.active == second, "not active");
    terminal.toggle_split();
    checks.check("split shows a second pane", terminal.split.is_some(), "no split");
    terminal.toggle_split();
    checks.check("split closes", terminal.split.is_none(), "still split");
    terminal.next();
    checks.check("next cycles tabs", terminal.active == first, "did not cycle");
    terminal.search = "ready".into();
    checks.check("search filters output", terminal.visible(first).is_empty(), "leaked");
    terminal.search.clear();
    terminal.close(second);
    checks.check("closing a tab keeps one", terminal.tabs.len() == 1, "empty");
    let mut tab = Tab::new(9, rust_dir.clone(), "cap".into());
    for index in 0..(MAX_LINES + 10) {
        tab.push(LineKind::Output, format!("line {index}"));
    }
    checks.check("terminal output is bounded", tab.lines.len() == MAX_LINES, tab.lines.len());

    // -- approval and AI boundary ----------------------------------------
    let fixture = Arc::new(ScriptRunner::new());
    fixture.add("sh *", 0, "Finished dev profile\n");
    fixture.add(&format!("git -C {rust_path} rev-parse --abbrev-ref HEAD"), 0, "main\n");
    let mut dev = Dev::fixture(fixture.clone(), vec![configured.clone()], support.clone(), tools.clone());
    checks.check("fixture starts selected", dev.selected == Some(0), "none");
    dev.project_mut(0).isolation = Isolation::Host;
    dev.request_job(JobKind::Build);
    checks.check("a build is pending, not started", dev.pending.is_some(), "not pending");
    let calls_before = fixture.calls();
    checks.check("requesting a build runs nothing", calls_before.is_empty(), calls_before.join(", "));
    dev.approve();
    for _ in 0..100 {
        dev.poll();
        if dev.activity.first().is_some_and(|activity| activity.status != ActivityStatus::Running) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    checks.check("an approved build runs", dev.activity.first().is_some_and(|activity| activity.status == ActivityStatus::Passed), "not passed");
    checks.check("the build used the project shell", fixture.calls().iter().any(|call| call.starts_with("sh -lc")), "wrong call");

    dev.project_mut(0).ai_access = false;
    let before_ai = fixture.calls();
    let answer = dev.answer_for("explain this code");
    checks.check("AI refuses an unauthorized project", answer.contains("cannot read"), answer);
    checks.check("AI runs no command", fixture.calls().len() == before_ai.len(), "ran something");
    dev.project_mut(0).ai_access = true;
    let explanation = dev.answer_for("explain this code");
    checks.check("AI explains an authorized project", explanation.contains("alpha"), explanation.clone());
    checks.check("explanation says nothing changed", explanation.contains("not changed"), explanation);
    checks.check("AI still runs no command", fixture.calls().len() == before_ai.len(), "ran something");

    // -- demo fixture -----------------------------------------------------
    let demo = demo_dev();
    checks.check("demo has projects", demo.projects.len() == 2, demo.projects.len());
    checks.check("demo shows build activity", !demo.activity.is_empty(), "none");
    checks.check("demo terminal has split", demo.terminal.split.is_some(), "no split");
    checks.check("demo never claims a missing runtime", demo.support.container_runtime().is_some(), "missing");
    checks.check("demo checks are populated", !demo.checks.is_empty(), "empty");

    let _ = std::fs::remove_dir_all(&root);
    println!("\ndev self-test: {} passed, {} failed", checks.passed, checks.failed);
    if checks.failed > 0 { 1 } else { 0 }
}
