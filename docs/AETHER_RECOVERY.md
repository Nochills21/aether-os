# Aether Recovery

Aether Recovery is one place for the three things that keep a machine
recoverable: **system snapshots**, **personal backups** and **updates with a way
back**. The window is `WindowId::Recovery` (window #5, "Aether Recovery"); the
engine is `shell/src/recovery.rs`; the screen is `shell/src/screens/recovery.rs`.

The rule behind every screen: say what is true on *this* machine. When a
foundation cannot do something, the surface says so instead of showing a button
that does nothing.

## Snapshots are not backups

| | System snapshot | Personal backup |
|---|---|---|
| Lives on | The same physical disk | Another disk, network share or folder you chose |
| Protects against | A bad update, a broken config, a wrong driver | Disk failure, theft, a wiped machine |
| Speed | Seconds | Minutes |
| Encryption | Whatever the filesystem provides | Always, with a key outside the repository |
| Managed by | snapper, Btrfs, NixOS generations, rpm-ostree | restic |

A snapshot on the disk that fails cannot be restored from. The Overview card and
the Snapshots footer both say this; Aether never presents a snapshot as a
backup.

## Snapshots

The engine detects the foundation at startup and only offers what it supports.

| Foundation | Create | Restore from the running system | Delete | Boot entry |
|---|---|---|---|---|
| snapper on Btrfs (`snapper`) | yes | yes | yes, one at a time | yes, when configured |
| Btrfs without snapper | yes (`btrfs subvolume snapshot -r`) | no | yes | no |
| NixOS generations | automatic on rebuild | yes (`nix-env --rollback` / generation switch) | yes | yes, in the boot menu |
| rpm-ostree (Atomic) | automatic deployment | yes (deployment rollback) | no separate snapshot | yes, in the boot menu |
| Anything else | no | no | no | no |

- Automatic **pre-update** points are created before an update runs whenever the
  foundation supports snapshots. They are marked in the list and are never
  removed by retention.
- Retention keeps the newest *N* automatic points (default 5) and every manual
  point. The rule is applied only when you press it, after a confirmation that
  names the count.
- Restoring a snapshot is a whole-system change and always asks first. On
  snapper the system asks for a restart to finish it; the engine sets
  `pending_restart` instead of rebooting.

## Personal backups

Backups use **restic** through a fixed argument list. There is no shell string,
no `eval`, and no download-and-run step.

- **Targets** are drives, network shares or folders you add. A target must be
  reachable when it is added (`ls` succeeds) and is re-probed before each run.
  Targets persist to `~/.config/aether/recovery-targets.tsv`
  (`AETHER_RECOVERY_TARGETS` overrides the path).
- **Prepare once** creates the encrypted repository (`restic init`). Preparing
  never deletes anything already in the folder.
- **Backup** copies only the selected folders. `Documents`, `Pictures`,
  `Desktop` and `Videos` are on by default; the engine refuses to start a backup
  with Documents switched off. Temporary and cache paths (`**/.cache`,
  `**/tmp`, `**/node_modules`, Trash) are the only automatic exclusions.
- **Incremental** by nature: restic only stores changed chunks. Progress is
  parsed from restic's JSON status lines; the log keeps the last 220 lines.
- **Verify** runs `restic check --read-data-subset=2%` and records the result on
  the target. A backup that has not been verified is shown as unverified.
- **Restore files** writes the selected backup back into a separate folder
  (`AETHER_RESTORE_DIR`, default `~/Aether Restore`) instead of overwriting the
  live home folder. It always asks first.
- **Interrupting** a backup cancels the stream (restic sees a cancel flag and
  exits 130). A cancelled run is recorded as cancelled and never updates the
  "last backup" timestamp.

The encryption key is read from the file named by `AETHER_BACKUP_KEY_FILE` and
passed as `--password-file`. The engine never opens, prints or logs the file.
On Unix the permissions are checked and a key readable by other users is
reported as a problem. Losing the key means the backup cannot be read; Aether
says that in the Backups section.

## Updates

| Updater | Detection | Per-package install | Rollback |
|---|---|---|---|
| apt | `apt-get --version` | yes, one package at a time | from the pre-update snapshot |
| dnf | `dnf --version` | yes | from the pre-update snapshot |
| pacman | `pacman --version` | yes | from the pre-update snapshot |
| rpm-ostree | `rpm-ostree --version` | whole deployment | `rpm-ostree rollback` |
| none | - | no | no |

The order is fixed and visible in the log:

1. create a pre-update recovery point (when the foundation supports it),
2. check dependencies with the package manager's dry run
   (`apt-get -s install --only-upgrade …`, `dnf install --assumeno …`),
3. install (`apt-get -y install --only-upgrade …` or the equivalent),
4. report the result.

Nothing restarts the machine. When an update needs a restart the window offers
it and leaves the decision to you. A failed update is kept on record
(`last_update_failed`), written to history, and the window offers the recovery
point from before it. Aether never rolls back on its own.

## Recovery environment

The Recovery section reports whether an independent recovery entry is installed
(`/boot/aether-recovery.img`, or the foundation's own recovery entry).

- **Restart into recovery** asks for confirmation, then runs
  `systemctl reboot --boot-loader-entry=aether-recovery`. If the entry is not
  present the button does nothing except say so.
- **Check filesystem** is read-only (`btrfs scrub start -Bd /`, or `fsck -n` on
  ext4). It reports what it found and never repairs.
- **Repair** is deliberately not automatic. `repair_filesystem` refuses every
  request from the running desktop and explains that repair happens in the
  recovery environment, after a confirmation there.
- **Rebuild boot entries** runs `grub-mkconfig -o /boot/grub/grub.cfg` after a
  confirmation; the previous file is kept beside it.
- **Recovery log** reads `/var/log/aether-recovery.log` (last 60 lines). A
  missing log is reported as missing, not as an empty log.

Aether does not promise that a broken boot can be fixed. The recovery
environment is where diagnosis, snapshot restore and filesystem checks happen
when the desktop cannot start; the window says that plainly when no entry is
installed.

## Aether AI

The assistant may explain what a snapshot is, recommend keeping a backup on
another disk, read the status line, and guide a recovery. It cannot format a
disk, delete a backup repository, restore a snapshot or reboot. Those actions
exist only as confirmed commands from the Recovery window, and every destructive
one records a confirmation id (`recovery-restore`, `recovery-delete`,
`recovery-retention`, `recovery-backup`, `recovery-restore-files`,
`recovery-prepare`, `recovery-update`, `recovery-update-all`,
`recovery-rollback`, `recovery-reboot`, `recovery-bootloader`).

## Security

- Commands are fixed argument lists. No shell interpolation, no user text in a
  command position.
- Destructive operations take a `confirmed: bool` and refuse without it. The
  self-test asserts that a refused operation runs nothing.
- The backup key stays in the file the user named; only the path is passed on.
- Update sources are the distribution's own signed repositories, verified by
  the package manager. Aether does not add remotes here.
- Verification is restic's own checksum check; a failed verification clears the
  target's verified timestamp.
- History and target files are plain text in the user's config directory. They
  contain labels, paths and timestamps, never key material.
- `AETHER_RESTORE_DIR` keeps a file restore out of the live home folder.

## Supported and unsupported scenarios

Supported:

- Create, list, restore and delete snapshots on snapper, Btrfs, NixOS and
  rpm-ostree, with retention that never touches manual or pre-update points.
- Create an encrypted backup on a second drive, verify it, and restore files
  from it into a separate folder.
- Install package updates with a pre-update recovery point and a dependency
  check, and keep the failure on record when one fails.
- Detect a missing drive, a missing key, an interrupted backup and a corrupt
  repository, and say which one it is.
- Open the recovery environment when an entry exists; read the recovery log.
- Explain the difference between a snapshot and a backup in the UI and in AI
  guidance.

Not supported, and shown as such:

- A snapshot that survives the failure of the disk it lives on.
- Repairing a filesystem, formatting a disk, or deleting a backup repository
  from the desktop.
- Automatic rollback, automatic reboot, or "silent" recovery.
- Snapshots on ext4, XFS (without a snapshot manager) or a live USB session.
- Backups without restic, or without the key file.
- Any operation over a target that is not currently mounted.
- Changing an rpm-ostree base image in place; the deployment is replaced and a
  restart is required.
- Reading update release notes from the network. The window says the package
  manager or the distribution publishes them; Aether does not fetch them.

## Testing

`aether-shell --test-recovery` runs 115 checks against a scripted runner, so it
works on a host with none of these tools installed. It covers:

- hosts with no snapshot or update support (honest refusals, nothing run),
- snapper + apt + restic detection and parsing,
- target add/remove, mounted and missing drives, missing key,
- snapshot create/restore/delete, retention ordering and confirmation gates,
- prepare, backup (with progress), verify, file restore,
- updates: pre-update point, dependency check before install, failure record,
  no forced restart, rollback,
- recovery environment request, filesystem check, repair refusal, boot rebuild,
  missing log,
- an interrupted backup cancelling cleanly without a success timestamp,
- a corrupted repository failing verification without being marked verified,
- advice that never runs a command, and a final assertion that no destructive
  command (`mkfs`, `wipefs`, `shred`, `rm -rf`) ran in the whole session.

`tests/test_recovery.py` runs that binary in `tests/run-all.sh`; the design proof
`recovery-{1280x800,1920x1080,2560x1600}.svg` is generated by
`scripts/render-screens.py`, and the live captures
`recovery-1280x800.png` / `recovery-1920x1080.png` come from
`scripts/capture-live.sh`.

## Environment

| Variable | Purpose |
|---|---|
| `AETHER_BACKUP_KEY_FILE` | restic password file; never read or logged by Aether |
| `AETHER_RECOVERY_TARGETS` | target list path (default `~/.config/aether/recovery-targets.tsv`) |
| `AETHER_RECOVERY_HISTORY` | history path (default `~/.config/aether/recovery-history.tsv`) |
| `AETHER_RESTORE_DIR` | destination for a file restore (default `~/Aether Restore`) |
