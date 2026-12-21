# Aether Dev

Aether Dev is the optional development ecosystem in AetherOS: a native window
for projects, toolchains, isolated environments, build activity and Aether AI,
plus a project-scoped command surface. It is not installed into the ordinary
desktop's startup path and it does not bundle an IDE.

The design rule is the same as the rest of Aether: read the real machine, and do
not draw a control that would be a lie. Toolchains are installed only from the
distribution's repositories or an existing version manager. Git is read, never
rewritten. Containers mount one directory and cannot become privileged. Builds,
tests, services and installs wait for approval. AI proposes, and never edits,
runs or pushes.

```text
cargo run -- --screen dev      # the Aether Dev window
cargo run -- --test-dev        # scripted engine self-test, exits 0/1
cargo test --test test_dev     # integration tests
```

The window has six sections: **Overview**, **Projects**, **Toolchains**,
**Environments**, **Terminal**, **Aether AI**.

## 1. Development toolkit

The Toolchains section probes what is already present and offers optional
installs for:

| Group | Probe | Source |
| --- | --- | --- |
| Git | `git --version` | distribution package |
| Compilers & build tools | `gcc --version` (plus make/CMake packages) | distribution package |
| Python | `python3 --version` | distribution package (python3, pip, venv) |
| Rust | `cargo --version` | `rustup toolchain install stable` when rustup exists, otherwise distribution packages |
| Node.js | `node --version` | `fnm install --lts` when fnm exists, otherwise distribution packages |
| Debuggers | `gdb --version` | gdb and lldb packages |
| Containers | `podman --version` or `docker --version` | Podman packages (buildah, compose) |
| SSH client | `ssh -V` | openssh packages |
| Development libraries | `pkg-config --version` | pkg-config, OpenSSL and zlib development packages |

Package managers are detected in this order: pacman, APT, DNF, Zypper. The
install plan is a fixed argument vector, never a shell string. When `pkexec` is
available it performs the authenticated package operation; Aether never sees or
stores the password. Without pkexec the plan says the command may be refused.
There is no `curl | sh`, no downloaded installer and no silent repository added.

Installing starts only after the exact command is approved. The window reports
the result and re-reads the toolchain versions; a failed install changes nothing
else.

## 2. Projects

Aether discovers Git work trees under `~/Projects`, `~/Code`, `~/src`, `~/dev`
and `~/Developer`, up to three levels and twelve projects. Override the roots
with `AETHER_DEV_ROOTS` (semicolon-separated) for a controlled setup. A directory
is a project only if it contains `.git`; directories named `node_modules`,
`target`, `build`, `dist`, `vendor` and `Pods` are not walked.

For each project it reads, using Git itself:

- `git -C <path> rev-parse --abbrev-ref HEAD` — current branch,
- `git -C <path> status --porcelain` — changed-file count,
- `git -C <path> log -1 --format=%h %s` — last commit.

No commit, checkout, reset, clean or push is ever run. The changed-file count is
shown, not hidden.

Project kinds are detected from their manifests, with default commands:

| Kind | Build | Test |
| --- | --- | --- |
| Rust (`Cargo.toml`) | `cargo build` | `cargo test` |
| Node (`package.json`) | `npm run build` | `npm test` |
| Python (`pyproject.toml`/`setup.py`/`requirements.txt`) | `python3 -m compileall -q .` | `python3 -m pytest -q` |
| Go (`go.mod`) | `go build ./...` | `go test ./...` |
| CMake (`CMakeLists.txt`) | `cmake -S . -B build && cmake --build build` | `ctest --test-dir build --output-on-failure` |
| Make (`Makefile`) | `make` | `make test` |

Commands are editable in the window and saved to
`$XDG_CONFIG_HOME/aether/dev.conf` (or `~/.config/aether/dev.conf`), **not** into
the repository. Existing project files and Git state are untouched by selecting,
building, testing or saving configuration; the integration tests read the
manifest back after saving to prove it.

Opening a project uses `xdg-open` when available and reports the path otherwise.

## 3. Isolated environments

Each project chooses **Host** or **Container**. Host commands run with the user's
own account. Container runs use the first available runtime, preferring rootless
Podman over Docker, with this complete shape:

```text
podman run --rm
  --userns=keep-id
  --security-opt no-new-privileges
  --cap-drop=all
  -v <project>:/workspace:Z
  -w /workspace
  <image> sh -lc '<build or test command>'
```

The project directory is the only bind mount. The planner never emits
`--privileged`, `--pid=host`, `--net=host`, `--device`, or a Docker socket mount.
Tests assert each of those absences. Each project can choose its own image
(`rust:1`, `node:22`, `python:3.12`, `golang:1`, `debian:stable`,
`ubuntu:24.04`), which is how independent toolchain versions and dependencies
are kept.

If a project is set to Container and no runtime exists, the action refuses and
says so. It does not silently fall back to the host. `toolbox` and `distrobox`
are detected and named, but they do not replace a working image runtime.

Aether does not create, pull or delete images automatically; image pulls are
left to the runtime and the user's existing configuration.

## 4. Builds, tests and services

Build, Test and Start service are approval-gated. The card shows the project,
whether it runs on the host or in a container, and the exact command. Approval
runs the command through the streaming runner; output is captured with a bounded
tail and the activity card records running/passed/failed/stopped.

- A build or test runs once and reports its exit code.
- A service starts in the background, is listed as running, and can be stopped
  from the same window. Services do not capture output; the card says they are
  background processes.
- Running builds can be stopped; the runner kills the child (exit 130 is shown
  as stopped).
- A failed build feeds the diagnosis view. Aether never retries, edits or
  "fixes" it automatically.

## 5. Terminal

The Terminal section is a native, GPU-rendered command surface:

- **Tabs** (`Ctrl+T`), close (`Ctrl+W`), cycle (`Ctrl+Tab`).
- **Split** into two panes (`Ctrl+Shift+D`), each with its own output and input.
- **Search** output (`Ctrl+F`), case-insensitive, with matching lines highlighted
  and non-matches hidden.
- **Profiles** for login shell, Bash, Zsh and POSIX sh.
- **Font size** small/medium/large, bounded output history (600 lines).
- **Project-aware cwd**: a new tab starts in the selected project, and selecting
  a project updates the active tab's directory.
- **History** with Up/Down while the input has focus.

This is deliberately **not a PTY**. Commands run through a streaming runner, so
full-screen interactive programs (`vim`, `top`, an interactive `ssh` session)
belong in the system terminal. The window says this in its footer and in the
first line of every tab. Animation and painting still go through the shell's GPU
painter; "GPU-accelerated" refers to the rendered surface, not to a hidden
terminal emulator.

Commands typed into the terminal run without an approval card because the person
is explicitly typing and executing them. Aether AI cannot type into it.

## 6. Aether AI

AI reads a project only after **Allow Aether to read this project** is enabled
for that project; the permission is stored in the config and defaults to off.

With permission it can:

- explain a project from its manifest, README, branch, last commit and file-name
  counts;
- read the captured build/test output and diagnose common failures (Rust import
  and linker errors, missing Node modules, Python modules, missing commands,
  permissions, disk space);
- suggest next steps tied to evidence lines;
- describe the configured isolation and commands.

It never writes a source file, stages or pushes Git, runs a build or executes a
suggestion. The tests assert that asking AI produces no runner calls, both
without and with authorization.

## 7. Performance

- Nothing here starts at login. The shell constructs an empty engine, and the
  first probe (tools, projects, Git state) runs only when the Dev window is
  opened. It then refreshes at most every 45 seconds, and only while the window
  is open.
- No compiler, indexer, language server or container is started by opening the
  window. Toolchain probes are short version commands.
- Project discovery is a bounded filesystem walk of a few roots; it does not walk
  the home directory.
- Build and test output is bounded; terminal history is bounded.
- The project list, tool list and activity list are capped in the UI.

## 8. Testing

`cargo test --test test_dev` covers:

| Test | What it proves |
| --- | --- |
| `detects_tools_and_package_sources` | probes, manager preference, container runtime, versions |
| `install_plans_use_supported_sources_and_no_shell` | pkexec plan, package names, no shell composition |
| `version_managers_are_preferred_when_present` | rustup and fnm used instead of packages |
| `discovers_git_projects_and_reads_branch_only` | discovery, branch, dirty count, last commit, no write commands |
| `project_kinds_have_real_defaults` | kind detection and build/test defaults |
| `container_plan_cannot_escalate` | namespaces, capabilities, mounts, forbidden flags |
| `host_invocation_quotes_the_directory` | one-argument cwd, quote escaping |
| `saved_configuration_round_trips_without_touching_the_project` | config persistence, manifest untouched |
| `approval_comes_before_build_commands` | pending first, zero commands, approved run, captured output |
| `approved_install_runs_the_exact_planned_command` | install pending first, then the exact repository command |
| `job_without_a_command_is_refused` | no empty command is run |
| `ai_requires_authorization_and_never_runs_commands` | refusal without permission, no runner calls |
| `diagnosis_is_tied_to_captured_output` | Rust/Python/command-not-found/clean output |
| `terminal_tabs_splits_and_search_are_bounded` | tabs, split, search filter, history cap |
| `demo_state_is_complete_and_honest` | capture fixture has projects, isolation, activity, checks |
| `no_temporary_rules_leak_into_the_engine` | no inspection-only capture switch in commands |

The full suite is 753 tests across 25 binaries, including these 16. `cargo run --
--test-dev` adds 77 scripted checks over detection, install plans,
project kinds, discovery, Git reads, container arguments, quoting, persistence,
diagnosis, terminal buffers, approval ordering, AI boundaries and the demo
fixture. It uses a scripted runner, so it is safe on any host.

Captured states from `--capture-all` include every section at 1280×800 and
1920×1080, an approval card, and a host with no projects. Fourteen Dev frames
were rendered and inspected; that inspection fixed chip overflow in the overview,
a commit line colliding with action buttons, environment image chips running into
the AI-permission label, and terminal hints/pane footers colliding.

## 9. Verified on this host versus hardware-dependent

This checkout is developed and tested on a Windows host. The distinction is
deliberate:

| Verified here | How |
| --- | --- |
| Tool probes, package-manager preference, install plans | scripted command output |
| Project discovery and the three Git reads | temporary directories and scripted Git output, including a real `.git` folder |
| Project config round trip and non-modification of the project | integration test reads the manifest before/after |
| Container argument safety | pure argument construction with assertions on every forbidden flag |
| Approval-before-build, captured output, exit status | scripted streaming runner |
| AI authorization and no-execution boundary | runner call log |
| Diagnosis patterns | literal build output |
| Terminal tabs, split, search, bounded history | engine state |
| Layout of all six sections, approval and empty states | 14 offscreen frames inspected |

| Needs a real AetherOS machine | Why it cannot be proven here |
| --- | --- |
| Actual installation through pacman/APT/DNF/Zypper and pkexec authentication | Requires a Linux package manager and the desktop authentication agent |
| A real rootless Podman run, image pull and project build inside the container | Requires Podman and Linux namespaces |
| Compilers/builds actually producing artefacts for real projects | Requires those toolchains |
| Git branch/status on real repositories | Scripted here; a real repository is needed for history edge cases |
| Long-running service lifecycle and process cleanup after a crash | Requires real child processes |
| Terminal responsiveness under heavy output and full-screen programs | Output is bounded and this is not a PTY; heavy/interactive use belongs in the system terminal |
| Screen-reader flow through the terminal surface | Requires the accessibility stack on AetherOS |

Aether reports an unavailable runtime, missing tool or empty project list instead
of fabricating state on either side of that line.

## 10. Deliberate limits

- No browser-based IDE, language server or code editor. Projects open in the
  existing file manager and are edited with the user's chosen tools.
- No Git writes: no commit, stage, checkout, pull or push.
- No debugger UI; debugger packages can be installed, and debugging uses the
  user's own tool.
- No remote SSH session manager; the SSH client can be installed, and sessions
  are opened in the system terminal.
- No automatic image pulls or container creation.
- No terminal emulator/PTY, as described above.
- No project-specific dependency installation button. Package installation is a
  command the user approves in the terminal or a configured build step, not a
  hidden hook.
- Project discovery is bounded to the documented roots; arbitrary paths are not
  scanned.
