//! The trash, in the freedesktop.org layout: `files/<name>` holds each deleted
//! item and `info/<name>.trashinfo` records where it came from and when it was
//! deleted. Because the layout is the standard one, anything that follows the
//! specification (Firefox, GTK and Qt programs, `gio trash`) shares this trash,
//! and the Trash window can really restore an item to where it was.
//!
//! Nothing here is permanent except [`Trash::delete_forever`] and
//! [`Trash::empty`], which the Trash window only calls after the person has
//! confirmed. Moving into the trash is a rename, so it works within one
//! filesystem; across filesystems it fails with the system's message rather
//! than copying and deleting behind the person's back.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The name inside `files/`, which is also the stem of its `.trashinfo`.
    pub name: String,
    /// Where it was before it was deleted.
    pub original: PathBuf,
    /// Local time of deletion, `2026-12-20T09:45:00`.
    pub deleted: String,
    pub is_dir: bool,
    /// Bytes for a file; for a folder, the size of the folder entry only.
    pub size: u64,
}

impl Entry {
    /// The name the item had before deletion.
    pub fn display_name(&self) -> String {
        self.original.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| self.name.clone())
    }
}

#[derive(Clone, Debug)]
pub struct Trash {
    root: PathBuf,
}

/// Percent-encode a path for `Path=`, keeping `/` readable.
fn encode_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn ensure_private_dir(path: &Path) -> std::io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        // chmod the opened directory inode so a path swap cannot redirect it
        // to a symlink target between a metadata check and set_permissions.
        let directory = fs::OpenOptions::new()
            .read(true)
            .custom_flags(0o200000 | 0o400000) // O_DIRECTORY | O_NOFOLLOW
            .open(path)?;
        if !directory.metadata()?.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("{} must be a real directory", path.display()),
            ));
        }
        directory.set_permissions(fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.file_type().is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("{} must be a real directory, not a symlink or special file", path.display()),
            ));
        }
    }
    Ok(())
}

const MAX_TRASHINFO_BYTES: u64 = 16 * 1024;

fn read_trash_info(path: &Path) -> std::io::Result<String> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(0o400000); // O_NOFOLLOW
    }
    #[cfg(not(unix))]
    if fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "trash metadata symlinks are not followed",
        ));
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "trash metadata is not a regular file",
        ));
    }
    if metadata.len() > MAX_TRASHINFO_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "trash metadata exceeds 16 KB",
        ));
    }
    let mut text = String::new();
    file.take(MAX_TRASHINFO_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_TRASHINFO_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "trash metadata exceeds 16 KB",
        ));
    }
    Ok(text)
}

fn decode_path(text: &str) -> Option<PathBuf> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = text.get(index + 1..index + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok().map(PathBuf::from)
}

/// The per-user trash directory, `$XDG_DATA_HOME/Trash`.
pub fn default_root() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local").join("share")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join("Trash")
}

impl Trash {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn ensure_layout(&self) -> std::io::Result<()> {
        if self.root.parent().is_none() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the filesystem root cannot be used as a trash directory",
            ));
        }
        fs::create_dir_all(&self.root)?;
        let root_meta = fs::symlink_metadata(&self.root)?;
        if !root_meta.file_type().is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the trash root must be a real directory, not a symlink or special file",
            ));
        }
        ensure_private_dir(&self.files_dir())?;
        ensure_private_dir(&self.info_dir())?;
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn files_dir(&self) -> PathBuf {
        self.root.join("files")
    }

    fn info_dir(&self) -> PathBuf {
        self.root.join("info")
    }

    /// Move `path` into the trash and record where it came from. Returns the
    /// item's new path inside `files/`.
    pub fn trash(&self, path: &Path) -> Result<PathBuf, String> {
        let original = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(path) };
        let base = original.file_name().ok_or_else(|| "That item has no name.".to_string())?.to_string_lossy().to_string();
        self.ensure_layout().map_err(|error| format!("Could not prepare the private trash folder: {error}"))?;
        // Claim a free name by creating its info file; two deletions of the same name get " 2", " 3" and so on.
        let (name, mut info_file) = {
            let mut attempt = 1u32;
            loop {
                let candidate = if attempt == 1 { base.clone() } else { format!("{base} {attempt}") };
                let mut options = fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                match options.open(self.info_dir().join(format!("{candidate}.trashinfo"))) {
                    Ok(file) => {
                        match self.files_dir().join(&candidate).symlink_metadata() {
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                                break (candidate, file);
                            }
                            Ok(_) => {
                                let _ = fs::remove_file(self.info_dir().join(format!("{candidate}.trashinfo")));
                                attempt += 1;
                            }
                            Err(error) => {
                                let _ = fs::remove_file(self.info_dir().join(format!("{candidate}.trashinfo")));
                                return Err(format!("Could not inspect the trash destination: {error}"));
                            }
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => attempt += 1,
                    Err(error) => return Err(format!("Could not record the deletion: {error}")),
                }
                if attempt > 10_000 {
                    return Err("The trash has too many items with that name.".into());
                }
            }
        };
        let info_path = self.info_dir().join(format!("{name}.trashinfo"));
        let stamp = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
        let write = write!(info_file, "[Trash Info]\nPath={}\nDeletionDate={stamp}\n", encode_path(&original));
        drop(info_file);
        if let Err(error) = write {
            let _ = fs::remove_file(&info_path);
            return Err(format!("Could not record the deletion: {error}"));
        }
        let target = self.files_dir().join(&name);
        if let Err(error) = rename_no_replace(&original, &target) {
            let _ = fs::remove_file(&info_path);
            return Err(error.to_string());
        }
        Ok(target)
    }

    /// Everything in the trash that has a readable record, newest first. An
    /// item without a record is not listed: it cannot be restored honestly.
    pub fn list(&self) -> Vec<Entry> {
        if self.ensure_layout().is_err() {
            return Vec::new();
        }
        let Ok(read) = fs::read_dir(self.info_dir()) else { return Vec::new() };
        let mut entries = Vec::new();
        for item in read.flatten() {
            let file_name = item.file_name().to_string_lossy().to_string();
            let Some(name) = file_name.strip_suffix(".trashinfo") else { continue };
            let Ok(text) = read_trash_info(&item.path()) else { continue };
            let (mut path, mut date) = (None, String::new());
            for line in text.lines() {
                if let Some(value) = line.strip_prefix("Path=") {
                    path = decode_path(value.trim());
                } else if let Some(value) = line.strip_prefix("DeletionDate=") {
                    date = value.trim().to_string();
                }
            }
            let Some(original) = path else { continue };
            let Ok(meta) = self.files_dir().join(name).symlink_metadata() else { continue };
            entries.push(Entry { name: name.to_string(), original, deleted: date, is_dir: meta.is_dir(), size: meta.len() });
        }
        entries.sort_by(|a, b| b.deleted.cmp(&a.deleted).then_with(|| a.name.cmp(&b.name)));
        entries
    }

    /// Put an item back where it was. It never overwrites: if something is
    /// already there the restore stops and says so.
    pub fn restore(&self, name: &str) -> Result<PathBuf, String> {
        let entry = self.list().into_iter().find(|entry| entry.name == name).ok_or_else(|| "That item is no longer in the trash.".to_string())?;
        if entry.original.symlink_metadata().is_ok() {
            return Err(format!("Something named {} is already in {}.", entry.display_name(), entry.original.parent().map(|p| p.display().to_string()).unwrap_or_default()));
        }
        if let Some(parent) = entry.original.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Could not recreate the folder: {e}"))?;
        }
        rename_no_replace(&self.files_dir().join(&entry.name), &entry.original).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(self.info_dir().join(format!("{}.trashinfo", entry.name)));
        Ok(entry.original)
    }

    /// Permanently remove one item.
    pub fn delete_forever(&self, name: &str) -> Result<(), String> {
        self.ensure_layout().map_err(|error| format!("Could not access the private trash folder: {error}"))?;
        if name.is_empty() || name.contains('/') || name.contains('\\') || name == "." || name == ".." {
            return Err("That is not a trash item name.".into());
        }
        let target = self.files_dir().join(name);
        match target.symlink_metadata() {
            Ok(meta) if meta.is_dir() => fs::remove_dir_all(&target),
            Ok(_) => fs::remove_file(&target),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
        .map_err(|error| format!("Could not permanently remove {}: {error}", target.display()))?;

        let info = self.info_dir().join(format!("{name}.trashinfo"));
        match fs::remove_file(&info) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("The item is gone but its trash record could not be removed: {error}")),
        }
    }

    /// Permanently remove everything. Returns how many items went.
    pub fn empty(&self) -> Result<usize, String> {
        let entries = self.list();
        let mut failed = Vec::new();
        for entry in &entries {
            if let Err(why) = self.delete_forever(&entry.name) {
                failed.push(format!("{}: {why}", entry.display_name()));
            }
        }
        if failed.is_empty() {
            Ok(entries.len())
        } else {
            Err(format!("{} item(s) could not be removed: {}", failed.len(), failed.join("; ")))
        }
    }
}

fn rename_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let from = CString::new(from.as_os_str().as_bytes()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "source path contains a NUL byte")
        })?;
        let to = CString::new(to.as_os_str().as_bytes()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "destination path contains a NUL byte")
        })?;
        let result = unsafe {
            libc::renameat2(
                libc::AT_FDCWD,
                from.as_ptr(),
                libc::AT_FDCWD,
                to.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        };
        if result == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        if std::fs::symlink_metadata(to).is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("{} already exists", to.display()),
            ));
        }
        std::fs::rename(from, to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(tag: &str) -> (PathBuf, Trash) {
        let base = std::env::temp_dir().join(format!("aether-trash-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("home")).unwrap();
        (base.join("home"), Trash::new(base.join("Trash")))
    }

    #[test]
    fn rename_no_replace_preserves_an_existing_destination() {
        let (home, _) = sandbox("rename-collision");
        let source = home.join("source.txt");
        let destination = home.join("destination.txt");
        fs::write(&source, "source").unwrap();
        fs::write(&destination, "keep this").unwrap();

        let error = rename_no_replace(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&source).unwrap(), "source");
        assert_eq!(fs::read_to_string(&destination).unwrap(), "keep this");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn trashing_records_the_origin_and_restoring_puts_it_back() {
        let (home, trash) = sandbox("roundtrip");
        let file = home.join("notes.txt");
        fs::write(&file, "keep me").unwrap();
        let moved = trash.trash(&file).unwrap();
        assert!(!file.exists() && moved.exists());
        let info = fs::read_to_string(trash.info_dir().join("notes.txt.trashinfo")).unwrap();
        assert!(info.starts_with("[Trash Info]\nPath=") && info.contains("DeletionDate="), "{info}");
        let listed = trash.list();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].original, file);
        assert_eq!(listed[0].display_name(), "notes.txt");
        assert_eq!(trash.restore("notes.txt").unwrap(), file);
        assert_eq!(fs::read_to_string(&file).unwrap(), "keep me");
        assert!(trash.list().is_empty());
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn trash_directories_and_metadata_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let (home, trash) = sandbox("private-layout");
        fs::create_dir_all(trash.files_dir()).unwrap();
        fs::create_dir_all(trash.info_dir()).unwrap();
        fs::set_permissions(trash.files_dir(), fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(trash.info_dir(), fs::Permissions::from_mode(0o755)).unwrap();
        let source = home.join("private.txt");
        fs::write(&source, "private").unwrap();

        trash.trash(&source).unwrap();

        assert_eq!(fs::metadata(trash.files_dir()).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(trash.info_dir()).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(trash.info_dir().join("private.txt.trashinfo")).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn trash_refuses_a_symlinked_metadata_directory() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("symlink-layout");
        fs::create_dir_all(trash.files_dir()).unwrap();
        let outside = home.parent().unwrap().join("outside-info");
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, trash.info_dir()).unwrap();

        let source = home.join("private.txt");
        fs::write(&source, "private").unwrap();
        assert!(trash.trash(&source).is_err());
        assert!(source.exists());
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        assert!(trash.list().is_empty());
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn trash_listing_does_not_follow_metadata_symlinks() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("info-symlink");
        let source = home.join("visible.txt");
        fs::write(&source, "visible").unwrap();
        let moved = trash.trash(&source).unwrap();
        let info = trash.info_dir().join("visible.txt.trashinfo");
        fs::remove_file(&info).unwrap();
        let external = home.parent().unwrap().join("external.txt");
        fs::write(&external, "[Trash Info]\\nPath=/etc/shadow\\nDeletionDate=2026-12-23T00:00:00\\n").unwrap();
        symlink(&external, &info).unwrap();

        assert!(trash.list().is_empty(), "a metadata symlink is not a trash record");
        assert!(moved.exists(), "the item remains safely in the trash");
        assert!(fs::read_to_string(&external).unwrap().contains("Path=/etc/shadow"));
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn trash_listing_ignores_oversized_metadata() {
        let (home, trash) = sandbox("info-oversized");
        let source = home.join("visible.txt");
        fs::write(&source, "visible").unwrap();
        trash.trash(&source).unwrap();
        let info = trash.info_dir().join("visible.txt.trashinfo");
        fs::write(&info, "x".repeat(MAX_TRASHINFO_BYTES as usize + 1)).unwrap();

        assert!(trash.list().is_empty(), "oversized metadata is ignored");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn same_name_twice_keeps_both() {
        let (home, trash) = sandbox("twice");
        let file = home.join("a b.txt");
        fs::write(&file, "one").unwrap();
        trash.trash(&file).unwrap();
        fs::write(&file, "two").unwrap();
        trash.trash(&file).unwrap();
        let names: Vec<String> = trash.list().into_iter().map(|e| e.name).collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.contains(&"a b.txt".to_string()) && names.contains(&"a b.txt 2".to_string()));
        // Both restore to the same path, so the second one stops rather than overwrite.
        trash.restore("a b.txt").unwrap();
        let blocked = trash.restore("a b.txt 2").unwrap_err();
        assert!(blocked.contains("already in"), "{blocked}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "one", "the restored file was not overwritten");
        assert_eq!(trash.list().len(), 1, "the blocked item is still in the trash");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn permanent_delete_removes_only_the_record_when_item_is_already_missing() {
        let (home, trash) = sandbox("delete-missing");
        let file = home.join("missing.txt");
        fs::write(&file, "data").unwrap();
        trash.trash(&file).unwrap();
        let stored = trash.files_dir().join("missing.txt");
        fs::remove_file(&stored).unwrap();

        assert!(trash.delete_forever("missing.txt").is_ok());
        assert!(trash.info_dir().join("missing.txt.trashinfo").symlink_metadata().is_err());
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn paths_with_spaces_and_unicode_survive_the_record() {
        let (home, trash) = sandbox("unicode");
        let folder = home.join("مستندات 100%");
        fs::create_dir_all(folder.join("inner")).unwrap();
        fs::write(folder.join("inner").join("x.txt"), "x").unwrap();
        trash.trash(&folder).unwrap();
        let entry = trash.list().remove(0);
        assert!(entry.is_dir);
        assert_eq!(entry.original, folder);
        trash.restore(&entry.name).unwrap();
        assert!(folder.join("inner").join("x.txt").exists(), "a whole folder comes back");
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn restore_recreates_a_missing_folder() {
        let (home, trash) = sandbox("recreate");
        let deep = home.join("a").join("b");
        fs::create_dir_all(&deep).unwrap();
        let file = deep.join("f.txt");
        fs::write(&file, "f").unwrap();
        trash.trash(&file).unwrap();
        fs::remove_dir_all(home.join("a")).unwrap();
        trash.restore("f.txt").unwrap();
        assert!(file.exists());
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn delete_forever_and_empty_remove_item_and_record() {
        let (home, trash) = sandbox("forever");
        for name in ["one", "two", "three"] {
            let file = home.join(name);
            fs::write(&file, name).unwrap();
            trash.trash(&file).unwrap();
        }
        trash.delete_forever("one").unwrap();
        assert!(!trash.files_dir().join("one").exists() && !trash.info_dir().join("one.trashinfo").exists());
        assert_eq!(trash.list().len(), 2);
        assert_eq!(trash.empty().unwrap(), 2);
        assert!(trash.list().is_empty());
        assert_eq!(fs::read_dir(trash.files_dir()).unwrap().count(), 0);
        assert_eq!(fs::read_dir(trash.info_dir()).unwrap().count(), 0);
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn names_that_escape_the_trash_are_refused() {
        let (home, trash) = sandbox("escape");
        let outside = home.join("precious.txt");
        fs::write(&outside, "do not delete").unwrap();
        for bad in ["../home/precious.txt", "..", "", "a/b"] {
            assert!(trash.delete_forever(bad).is_err(), "{bad:?} was accepted");
        }
        assert!(outside.exists());
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn an_item_without_a_record_is_not_listed_and_a_damaged_record_is_skipped() {
        let (home, trash) = sandbox("damaged");
        fs::create_dir_all(trash.files_dir()).unwrap();
        fs::create_dir_all(trash.info_dir()).unwrap();
        fs::write(trash.files_dir().join("orphan"), "x").unwrap();
        fs::write(trash.files_dir().join("bad"), "x").unwrap();
        fs::write(trash.info_dir().join("bad.trashinfo"), "[Trash Info]\nPath=%ZZ\n").unwrap();
        assert!(trash.list().is_empty());
        assert!(trash.restore("orphan").is_err());
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn path_encoding_round_trips() {
        for text in ["/home/a/b.txt", "/home/a b/ü%x#.txt", "/tmp/مستند"] {
            assert_eq!(decode_path(&encode_path(Path::new(text))).unwrap(), PathBuf::from(text));
        }
        assert!(encode_path(Path::new("/a b")).contains("%20"));
        assert!(decode_path("%G1").is_none());
    }
}
