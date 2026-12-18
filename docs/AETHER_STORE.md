# Aether Store

Aether Store is the in-shell package marketplace for the AetherOS shell (Rust
+ egui). It lists native applications, shows install state, update badges,
permissions and sandbox information, and performs real package operations
through the package managers that already exist on the system.

## Where the code lives

| File | Role |
|---|---|
| `shell/src/store.rs` | package engine: model, backends, jobs, streaming output, catalog parsing |
| `shell/src/store/support.rs` | `ScriptRunner` (scripted stand-in for tests), `demo_store`, `self_test` |
| `shell/src/screens/store.rs` | Store window UI: home, search, filters, details, screenshots, permissions |
| `shell/src/app.rs` | `WindowId::Store`, `Cmd::StoreOpen/StoreInstall/StoreRemove/StoreUpdate/StoreUpdateAll/StoreRemoteAdd/StoreRemoteRemove`, confirm dialogs (`Dialog.target_id`), store window registration, monitor status |
| `shell/src/screens/{launcher,menus,settings,monitor,assistant}.rs` | Store entries in dock, launcher, menus, Settings Apps section, monitor chip, assistant suggestion pill |

## Package model

- Backends: `Flatpak`, `Apt`, `Dnf`, `Pacman`, or `None`. Detection is
  read-only; `Backend::None` means the Store opens but never mutates packages.
- The catalog is editorial plus data parsed from the backend
  (`flatpak list --app`, `flatpak remote-ls --updates`, `flatpak info`,
  permission output). Installed and update lists come from the backend as
  well.
- Packages carry id, name, summary, version, origin remote, installed flag,
  permissions (network, filesystem, cameras) and download size.
- Screenshots are lazy: `Store::screenshot` loads them only for a package
  that ships them. Packages without shipped screenshots get an honest
  illustration card, never a fake screenshot.
- Ratings and reviews are not shown: there is no reliable review source
  connected.

## Operations

All work runs on a worker thread and streams progress through a channel;
the UI polls with `Store::poll` and never blocks on a download. Every
mutation goes through the package manager with a fixed argument list and the
user confirms it first:

| Action | Confirm id | Command |
|---|---|---|
| install | yes | `store-install` |
| remove | yes | `store-remove` |
| update | yes | `store-update` |
| update all | no | `store-update-all` |
| add remote (flathub) | no | `store-remote-add` |
| remove remote | yes | `store-remote-remove` |

There is no installer from a downloaded file: every command uses an
application id that came from that manager's own catalog or from the
configured remotes. `install`, `remove`, `update`, `update_all`,
`add_flathub` and `remove_remote` are the engine entry points;
`cancel_job` stops the current job.

## APT backend (Batch B5)

AetherOS uses the distribution's APT. The store never installs a second
package ecosystem and never runs `dpkg -i` on a downloaded file.

- Fixed argument lists, no shell string:
  - list installed: `dpkg-query -W -f=...`
  - list updates: `apt list --upgradable`
  - search: `apt-cache search --names-only <word>...`
  - detail: `apt-cache policy <id>`, `apt-cache show <id>`, `apt-cache depends <id>`
  - install: `apt-get -y install <id>`
  - remove: `apt-get -y remove <id>`
  - update: `apt-get -y install --only-upgrade <id>`
  - update all: `apt-get -y upgrade`
- Every package id and search word is checked before use: alphanumeric plus
  `. + - _`, never a leading `-`. A wrong id such as `--help` or
  `hello;rm` is refused before any process starts.
- `RealRunner` sets `DEBIAN_FRONTEND=noninteractive` and `LC_ALL=C` so apt
  never waits on a prompt and messages parse the same way on every host.

### Authentication

Package changes need administrator rights. `stream_command_priv` runs the
command directly as root; for a normal user it prefixes `pkexec` (policykit
prompt on the desktop). When neither root nor `pkexec` is available the
action fails before a process starts. A dismissed or refused prompt exits
126 and is shown as "Authentication was cancelled or refused."

### Failures

`classify_failure` turns apt-get output into a message the user can act on:
busy lock, no network or failed fetch, package not found, interrupted dpkg,
not enough disk space, unmet dependencies, refused authentication, and a
fallback with the last `E:` line. Progress comes from real `Get:` byte
sizes against the `Need to get` total (0 to 90%), then streamed lines.

### Catalog and trust

The catalog is the editorial list plus packages that APT reports. Search
text on the APT backend also queries `apt-cache search --names-only` and
merges those results; a new search replaces the old remote results. The
detail panel shows:

- the candidate version and origin repository from `apt-cache policy`
- the repository URL and signature state: "Signed APT repository, checked
  by apt (GPG)" when a configured repository provides the candidate, or
  "Installed package; no repository candidate" when only the local dpkg
  status has it
- installed size (kB to human size) and Maintainer from `apt-cache show`
- dependencies from `apt-cache show` or `apt-cache depends`
- native package permissions: full user filesystem, no sandbox namespace

The store does not invent a publisher, rating or screenshot. A missing
Maintainer is shown as "Unknown - not reported by the package manager".

### Flatpak is optional

Flatpak is used only when the `flatpak` binary is installed on the host.
The AetherOS image ships APT without Flatpak, so the sandbox filter,
Flathub controls and Flatpak remotes do not appear there. When Flatpak is
installed, its existing screens work as before.

### Real APT probe

`aether-shell --store-probe [--store-package hello]` runs against the real
backend on a Linux host: backend detection, installed list, `apt-cache`
search, detail (version, repository, signature, size), wrong-id refusal,
install of one small package, and removal. It needs network access and,
on a non-root host, a working `pkexec`; run it in a disposable guest.

## Integration points

- Store window is window #5 (id `WindowId::Store`), opened from the dock,
  the launcher, the Desktop menu, the Dock menu, Settings → Apps
  ("Open Aether Store"), the monitor chip ("Aether Store: {status}") and
  the assistant suggestion pill ("Open" pushes `Cmd::StoreOpen(id)`).
- The Store screen emits the store `Cmd` variants; the Confirm dialog
  dispatches them with a toast on completion.
- `Store::status_label` feeds the monitor chip; job completion is surfaced
  as a notice ("{id} installed/could not be installed").

## Tests

- `aether-shell --test-store` runs the self-test (121 checks) using the
  scripted `ScriptRunner` for Flatpak and APT; it never calls flatpak, apt,
  dnf or pacman. The APT block covers search, detail, policy signatures,
  fixed argv, the `pkexec` prefix, lock, offline, refused-authentication and
  missing-package failures, and wrong-id refusal.
- `shell/tests/test_store.rs` has 8 tests for the APT parsers against the
  recorded `tests/fixtures/apt/` files (real Debian trixie output).
- `tests/test_store.py` runs the self-test against the release binary and
  checks the store sources, fixtures and hardening rules; `tests/run-all.sh`
  runs it.
- `aether-shell --store-probe` runs the real APT path on a Linux host.
- `scripts/render-screens.py` renders a `store` layout proof at
  1280x800, 1920x1080 and 2560x1600.

## Environment note

The Windows build host has no Flatpak, apt, dnf or pacman. Live APT
operations were checked on the WSL Debian 13.5 host with `--store-probe`;
the scripted `ScriptRunner` and `--test-store` cover the engine paths on any
host. QEMU guest testing and physical hardware testing remain open.
