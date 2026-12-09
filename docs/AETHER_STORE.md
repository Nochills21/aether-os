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

- `aether-shell --test-store` runs the self-test (50 checks) using the
  scripted `ScriptRunner`; it never calls flatpak, apt, dnf or pacman.
- `tests/test_store.py` runs the self-test against the release binary and
  checks the store sources exist; `tests/run-all.sh` runs it.
- `scripts/render-screens.py` renders a `store` layout proof at
  1280x800, 1920x1080 and 2560x1600.

## Environment note

This host has no Flatpak, apt, dnf or pacman. Live package operations on a
Linux host require one of those backends; the scripted `ScriptRunner` and
`--test-store` cover the engine paths on any host.
