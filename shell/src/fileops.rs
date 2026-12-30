//! Files 2.0 (mission 35): the browsing and operation engine behind the Files
//! window. It holds tabs, a second pane, selection, sorting and a real undo
//! journal. Deleting moves a file to Aether's own trash folder, so undo is a
//! real move back, not a message that claims a restore.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    Name,
    Size,
    Modified,
    Kind,
}

impl SortKey {
    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "Name",
            SortKey::Size => "Size",
            SortKey::Modified => "Modified",
            SortKey::Kind => "Kind",
        }
    }
    pub fn next(self) -> Self {
        match self {
            SortKey::Name => SortKey::Size,
            SortKey::Size => SortKey::Modified,
            SortKey::Modified => SortKey::Kind,
            SortKey::Kind => SortKey::Name,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sort {
    pub key: SortKey,
    pub ascending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self { key: SortKey::Name, ascending: true }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryMeta {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    pub size: u64,
    pub modified_ms: u64,
    pub hidden: bool,
}

/// A short, human size for a listing row.
pub fn size_label(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

impl EntryMeta {
    pub fn kind_label(&self) -> &'static str {
        if self.dir {
            "Folder"
        } else {
            match self.path.extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" => "Image",
                "txt" | "md" | "pdf" | "doc" | "docx" | "odt" => "Document",
                "rs" | "py" | "js" | "ts" | "c" | "h" | "sh" | "toml" | "json" => "Code",
                "zip" | "tar" | "gz" | "7z" | "rar" => "Archive",
                "mp3" | "wav" | "flac" | "ogg" | "m4a" => "Audio",
                "mp4" | "mkv" | "webm" | "mov" => "Video",
                _ => "File",
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabState {
    pub path: PathBuf,
    pub history: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
    pub selection: BTreeSet<PathBuf>,
    pub sort: Sort,
    pub filter: String,
    pub error: Option<String>,
    pub show_hidden: bool,
}

impl TabState {
    pub fn new(path: PathBuf) -> Self {
        Self { path, history: Vec::new(), forward: Vec::new(), selection: BTreeSet::new(), sort: Sort::default(), filter: String::new(), error: None, show_hidden: false }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UndoOp {
    Move { from: PathBuf, to: PathBuf },
    Copy { created: PathBuf, from: PathBuf },
    Delete { name: String, trash: PathBuf, original: PathBuf },
    Rename { from: PathBuf, to: PathBuf },
    Create { path: PathBuf },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub label: String,
    pub done: usize,
    pub total: usize,
    pub failed: Vec<String>,
}

impl Progress {
    pub fn finished(&self) -> bool {
        self.done >= self.total
    }
}

#[derive(Clone, Debug)]
pub struct Files2 {
    pub tabs: Vec<TabState>,
    pub active: usize,
    pub dual: bool,
    pub second: Option<TabState>,
    pub favorites: Vec<PathBuf>,
    pub recents: Vec<PathBuf>,
    pub undo: Vec<UndoOp>,
    pub redo: Vec<UndoOp>,
    pub progress: Option<Progress>,
    pub notice: Option<String>,
    pub trash_dir: PathBuf,
}

impl Files2 {
    pub fn new(start: PathBuf, trash_dir: PathBuf) -> Self {
        let mut files = Self {
            tabs: vec![TabState::new(start.clone())],
            active: 0,
            dual: false,
            second: None,
            favorites: Vec::new(),
            recents: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            progress: None,
            notice: None,
            trash_dir,
        };
        files.remember(&start);
        files
    }

    pub fn tab(&self) -> &TabState {
        &self.tabs[self.active.min(self.tabs.len() - 1)]
    }

    pub fn tab_mut(&mut self) -> &mut TabState {
        let index = self.active.min(self.tabs.len() - 1);
        &mut self.tabs[index]
    }

    pub fn pane(&self) -> &TabState {
        self.second.as_ref().unwrap_or_else(|| self.tab())
    }

    pub fn open_tab(&mut self, path: PathBuf) -> usize {
        self.tabs.push(TabState::new(path));
        self.active = self.tabs.len() - 1;
        self.active
    }

    pub fn close_tab(&mut self, index: usize) -> bool {
        if self.tabs.len() == 1 || index >= self.tabs.len() {
            return false;
        }
        self.tabs.remove(index);
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        true
    }

    pub fn toggle_dual(&mut self, path: Option<PathBuf>) {
        self.dual = !self.dual;
        if self.dual && self.second.is_none() {
            let start = path.unwrap_or_else(|| self.tab().path.clone());
            self.second = Some(TabState::new(start));
        }
    }

    pub fn remember(&mut self, path: &Path) {
        self.recents.retain(|recent| recent != path);
        self.recents.insert(0, path.to_path_buf());
        self.recents.truncate(20);
    }

    pub fn toggle_favorite(&mut self, path: &Path) {
        if let Some(index) = self.favorites.iter().position(|favorite| favorite == path) {
            self.favorites.remove(index);
        } else {
            self.favorites.push(path.to_path_buf());
        }
    }

    pub fn navigate(&mut self, path: PathBuf) -> Result<(), String> {
        if !path.is_dir() {
            let message = format!("{} is not a folder this process can open.", path.display());
            self.tab_mut().error = Some(message.clone());
            return Err(message);
        }
        let previous = self.tab().path.clone();
        let tab = self.tab_mut();
        tab.history.push(previous);
        tab.forward.clear();
        tab.path = path.clone();
        tab.selection.clear();
        tab.filter.clear();
        tab.error = None;
        self.remember(&path);
        Ok(())
    }

    pub fn back(&mut self) -> bool {
        let tab = self.tab_mut();
        let Some(previous) = tab.history.pop() else { return false };
        tab.forward.push(tab.path.clone());
        tab.path = previous;
        tab.selection.clear();
        true
    }

    pub fn forward(&mut self) -> bool {
        let tab = self.tab_mut();
        let Some(next) = tab.forward.pop() else { return false };
        tab.history.push(tab.path.clone());
        tab.path = next;
        tab.selection.clear();
        true
    }

    pub fn up(&mut self) -> bool {
        let parent = match self.tab().path.parent() {
            Some(parent) => parent.to_path_buf(),
            None => return false,
        };
        self.navigate(parent).is_ok()
    }

    /// Breadcrumb of the current folder; the first crumb is the root.
    pub fn breadcrumb(&self) -> Vec<(String, PathBuf)> {
        let mut crumbs = Vec::new();
        let mut path = PathBuf::new();
        for component in self.tab().path.components() {
            path.push(component.as_os_str());
            let label = match component {
                std::path::Component::RootDir => "Computer".to_string(),
                other => other.as_os_str().to_string_lossy().to_string(),
            };
            crumbs.push((label, path.clone()));
        }
        crumbs
    }

    pub fn list(&self) -> Vec<EntryMeta> {
        self.list_of(self.tab())
    }

    pub fn list_pane(&self) -> Vec<EntryMeta> {
        self.list_of(self.pane())
    }

    fn list_of(&self, tab: &TabState) -> Vec<EntryMeta> {
        let mut entries = Vec::new();
        let Ok(read) = std::fs::read_dir(&tab.path) else { return entries };
        for item in read.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && !tab.show_hidden {
                continue;
            }
            let meta = item.metadata().ok();
            let dir = meta.as_ref().map(|value| value.is_dir()).unwrap_or(false);
            let size = meta.as_ref().map(|value| if dir { 0 } else { value.len() }).unwrap_or(0);
            let modified_ms = meta
                .as_ref()
                .and_then(|value| value.modified().ok())
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|elapsed| elapsed.as_millis() as u64)
                .unwrap_or(0);
            entries.push(EntryMeta { name: name.clone(), path, dir, size, modified_ms, hidden: name.starts_with('.') });
        }
        let query = tab.filter.trim().to_ascii_lowercase();
        if !query.is_empty() {
            entries.retain(|entry| entry.name.to_ascii_lowercase().contains(&query));
        }
        let sort = tab.sort;
        entries.sort_by(|a, b| {
            let order = match sort.key {
                SortKey::Name => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Modified => a.modified_ms.cmp(&b.modified_ms),
                SortKey::Kind => a.kind_label().cmp(b.kind_label()),
            };
            let folded = if sort.ascending { order } else { order.reverse() };
            b.dir.cmp(&a.dir).then(folded)
        });
        entries
    }

    pub fn visible(&self) -> Vec<EntryMeta> {
        self.list()
    }

    pub fn set_sort(&mut self, key: SortKey) {
        let tab = self.tab_mut();
        if tab.sort.key == key {
            tab.sort.ascending = !tab.sort.ascending;
        } else {
            tab.sort.key = key;
            tab.sort.ascending = true;
        }
    }

    pub fn toggle_select(&mut self, path: &Path) {
        let tab = self.tab_mut();
        if !tab.selection.remove(path) {
            tab.selection.insert(path.to_path_buf());
        }
    }

    pub fn select_only(&mut self, path: &Path) {
        let tab = self.tab_mut();
        tab.selection.clear();
        tab.selection.insert(path.to_path_buf());
    }

    pub fn select_all(&mut self) -> usize {
        let paths: Vec<PathBuf> = self.list().into_iter().map(|entry| entry.path).collect();
        let count = paths.len();
        let tab = self.tab_mut();
        for path in paths {
            tab.selection.insert(path);
        }
        count
    }

    pub fn clear_selection(&mut self) {
        self.tab_mut().selection.clear();
    }

    pub fn selection_names(&self) -> Vec<String> {
        self.tab()
            .selection
            .iter()
            .filter_map(|path| path.file_name().map(|name| name.to_string_lossy().to_string()))
            .collect()
    }

    fn destination(&self, dest: &Path, name: &std::ffi::OsStr) -> Result<PathBuf, String> {
        let target = dest.join(name);
        match std::fs::symlink_metadata(&target) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(target),
            Ok(_) => {}
            Err(error) => return Err(format!("Could not inspect {}: {error}", target.display())),
        }
        let stem = Path::new(name).file_stem().and_then(|value| value.to_str()).unwrap_or("item");
        let extension = Path::new(name).extension().and_then(|value| value.to_str()).map(|value| format!(".{value}")).unwrap_or_default();
        for number in 2..9999 {
            let candidate = dest.join(format!("{stem} ({number}){extension}"));
            match std::fs::symlink_metadata(&candidate) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(candidate),
                Ok(_) => continue,
                Err(error) => return Err(format!("Could not inspect {}: {error}", candidate.display())),
            }
        }
        Err(format!("Could not find a free name in {}.", dest.display()))
    }

    /// Copy the selection into a folder. The inverse is recorded for undo.
    pub fn copy_selected(&mut self, dest: &Path) -> Result<usize, String> {
        let selected: Vec<PathBuf> = self.tab().selection.iter().cloned().collect();
        self.transfer(&selected, dest, false)
    }

    pub fn move_selected(&mut self, dest: &Path) -> Result<usize, String> {
        let selected: Vec<PathBuf> = self.tab().selection.iter().cloned().collect();
        self.transfer(&selected, dest, true)
    }

    fn transfer(&mut self, items: &[PathBuf], dest: &Path, moving: bool) -> Result<usize, String> {
        if items.is_empty() {
            return Err("Select at least one item first.".into());
        }
        if !dest.is_dir() {
            return Err(format!("{} is not a folder.", dest.display()));
        }
        let mut progress = Progress { label: if moving { "Moving".into() } else { "Copying".into() }, done: 0, total: items.len(), failed: Vec::new() };
        let mut ops = Vec::new();
        let mut count = 0;
        for item in items {
            let Some(name) = item.file_name() else { continue };
            match self.destination(dest, name) {
                Ok(target) => {
                    let result = if moving { move_item(item, &target) } else { copy_item(item, &target) };
                    match result {
                        Ok(()) => {
                            count += 1;
                            ops.push(if moving {
                                UndoOp::Move { from: target.clone(), to: item.clone() }
                            } else {
                                UndoOp::Copy { created: target.clone(), from: item.clone() }
                            });
                        }
                        Err(why) => progress.failed.push(format!("{}: {why}", name.to_string_lossy())),
                    }
                }
                Err(why) => progress.failed.push(why),
            }
            progress.done += 1;
        }
        if !ops.is_empty() {
            for op in ops {
                self.undo.push(op);
            }
            self.redo.clear();
            self.tab_mut().selection.clear();
        }
        self.notice = Some(if progress.failed.is_empty() {
            format!("{} {count} item(s).", if moving { "Moved" } else { "Copied" })
        } else {
            format!("{} {count} item(s); {} failed.", if moving { "Moved" } else { "Copied" }, progress.failed.len())
        });
        self.progress = Some(progress.clone());
        if progress.failed.is_empty() {
            Ok(count)
        } else if count == 0 {
            Err(progress.failed.join("; "))
        } else {
            Ok(count)
        }
    }

    /// Delete moves items to Aether's own trash so undo can bring them back.
    pub fn delete_selected(&mut self) -> Result<usize, String> {
        let selected: Vec<PathBuf> = self.tab().selection.iter().cloned().collect();
        if selected.is_empty() {
            return Err("Select at least one item first.".into());
        }
        let bin = crate::trash::Trash::new(self.trash_dir.clone());
        let mut ops = Vec::new();
        let mut failed = Vec::new();
        for item in selected.iter() {
            let Some(name) = item.file_name() else { continue };
            match bin.trash(item) {
                Ok(trash) => ops.push(UndoOp::Delete { name: name.to_string_lossy().to_string(), trash, original: item.clone() }),
                Err(why) => failed.push(format!("{}: {why}", name.to_string_lossy())),
            }
        }
        if !ops.is_empty() {
            self.redo.clear();
            self.undo.extend(ops);
            self.tab_mut().selection.clear();
        }
        self.notice = Some(if failed.is_empty() { "Moved to the trash.".into() } else { format!("{} item(s) could not be deleted: {}", failed.len(), failed.join("; ")) });
        let deleted = selected.len() - failed.len();
        if deleted == 0 {
            Err(failed.join("; "))
        } else {
            Ok(deleted)
        }
    }

    pub fn undo(&mut self) -> Option<String> {
        let op = self.undo.pop()?;
        let result = match &op {
            UndoOp::Move { from, to } => rename_no_replace(from, to),
            UndoOp::Copy { created, .. } => remove_tree(created),
            UndoOp::Delete { trash, .. } => {
                let name = trash.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                crate::trash::Trash::new(self.trash_dir.clone()).restore(&name).map(|_| ()).map_err(std::io::Error::other)
            }
            UndoOp::Rename { from, to } => rename_no_replace(to, from),
            UndoOp::Create { path } => std::fs::remove_dir(path),
        };
        match result {
            Ok(()) => {
                self.redo.push(op);
                Some("Undone.".into())
            }
            Err(why) => {
                // A failed undo remains available. Never discard history because
                // a user recreated the original path or a copied item changed.
                self.undo.push(op);
                Some(format!("Undo failed: {why}"))
            }
        }
    }

    pub fn redo(&mut self) -> Option<String> {
        let mut op = self.redo.pop()?;
        let result = match &mut op {
            UndoOp::Move { from, to } => rename_no_replace(to, from),
            UndoOp::Copy { created, from } => copy_item(from, created).map_err(std::io::Error::other),
            UndoOp::Delete { trash, original, .. } => crate::trash::Trash::new(self.trash_dir.clone()).trash(original).map(|moved| *trash = moved).map_err(std::io::Error::other),
            UndoOp::Rename { from, to } => rename_no_replace(from, to),
            UndoOp::Create { path } => std::fs::create_dir(path),
        };
        match result {
            Ok(()) => {
                self.undo.push(op);
                Some("Redone.".into())
            }
            Err(why) => {
                self.redo.push(op);
                Some(format!("Redo failed: {why}"))
            }
        }
    }

    pub fn rename(&mut self, path: &Path, new_name: &str) -> Result<PathBuf, String> {
        let name = new_name.trim();
        if name.is_empty() || name.contains(['/', '\\']) {
            return Err("A name cannot be empty or contain a slash.".into());
        }
        let target = path.parent().ok_or_else(|| "That item has no parent folder.".to_string())?.join(name);
        if std::fs::symlink_metadata(&target).is_ok() {
            return Err(format!("\"{name}\" already exists here."));
        }
        rename_no_replace(path, &target).map_err(|error| format!("Could not rename: {error}"))?;
        self.undo.push(UndoOp::Rename { from: path.to_path_buf(), to: target.clone() });
        self.redo.clear();
        Ok(target)
    }

    pub fn create_folder(&mut self, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() || name.contains(['/', '\\']) {
            return Err("A folder needs a plain name.".into());
        }
        let target = self.tab().path.join(name);
        std::fs::create_dir(&target).map_err(|error| format!("Could not create the folder: {error}"))?;
        self.undo.push(UndoOp::Create { path: target.clone() });
        self.redo.clear();
        Ok(target)
    }

    /// Search under the current folder, depth first, with a hard limit.
    pub fn search(&self, query: &str, limit: usize) -> Vec<EntryMeta> {
        let mut found = Vec::new();
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return found;
        }
        let show_hidden = self.tab().show_hidden;
        let mut stack = vec![(self.tab().path.clone(), 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if depth > 6 || found.len() >= limit {
                break;
            }
            let Ok(read) = std::fs::read_dir(&dir) else { continue };
            for item in read.flatten() {
                let path = item.path();
                let name = item.file_name().to_string_lossy().to_string();
                let hidden = name.starts_with('.');
                if hidden && !show_hidden {
                    continue;
                }
                let is_symlink = item.file_type().map(|kind| kind.is_symlink()).unwrap_or(false);
                let meta = item.metadata().ok();
                let is_dir = meta.as_ref().map(|value| value.is_dir()).unwrap_or(false);
                if name.to_ascii_lowercase().contains(&needle) {
                    found.push(EntryMeta {
                        name: name.clone(),
                        path: path.clone(),
                        dir: is_dir,
                        size: meta.as_ref().map(|value| value.len()).unwrap_or(0),
                        modified_ms: 0,
                        hidden,
                    });
                }
                // The link itself may appear in results, but don't follow it
                // into a different tree or repeatedly walk a self-link.
                if is_dir && !is_symlink {
                    stack.push((path, depth + 1));
                }
            }
        }
        found.truncate(limit);
        found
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
        // RENAME_NOREPLACE makes the existence check and rename one kernel
        // operation: another process cannot win the gap and have its file
        // silently replaced.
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
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} already exists", to.display())));
        }
        std::fs::rename(from, to)
    }
}

fn copy_item(from: &Path, to: &Path) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(from).map_err(|error| error.to_string())?;
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(format!("{} already exists", to.display()));
    }
    if metadata.is_dir() {
        // Create the destination exclusively, then treat the entire directory
        // tree as one transaction. A failed child or read must not leave a
        // partial folder behind with no Undo record.
        std::fs::create_dir(to).map_err(|error| error.to_string())?;
        let result = (|| {
            for item in std::fs::read_dir(from).map_err(|error| error.to_string())? {
                let item = item.map_err(|error| error.to_string())?;
                copy_item(&item.path(), &to.join(item.file_name()))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let cleanup = remove_tree(to);
            return match cleanup {
                Ok(()) => Err(error),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete destination {} could not be fully removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    } else {
        let mut source = std::fs::File::open(from).map_err(|error| error.to_string())?;
        let mut destination = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(to)
            .map_err(|error| error.to_string())?;
        if let Err(error) = std::io::copy(&mut source, &mut destination) {
            drop(destination);
            let cleanup = std::fs::remove_file(to);
            return match cleanup {
                Ok(()) => Err(error.to_string()),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete file {} could not be removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    }
}

fn is_cross_device_error(error: &std::io::Error) -> bool {
    #[cfg(target_os = "linux")]
    {
        error.raw_os_error() == Some(libc::EXDEV)
    }
    #[cfg(target_os = "windows")]
    {
        // ERROR_NOT_SAME_DEVICE from the Windows API.
        error.raw_os_error() == Some(17)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = error;
        false
    }
}

fn move_item(from: &Path, to: &Path) -> Result<(), String> {
    match rename_no_replace(from, to) {
        Ok(()) => return Ok(()),
        Err(error) if is_cross_device_error(&error) => {}
        Err(error) => return Err(error.to_string()),
    }
    // Cross-filesystem moves fall back to copy + remove. The destination copy
    // is exclusive and transactional; other rename failures are not disguised
    // as permission errors followed by an unsafe copy.
    copy_item(from, to)?;
    remove_tree(from).map_err(|error| error.to_string())
}

fn remove_tree(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(tag: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("aether-fileops-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("home");
        std::fs::create_dir_all(home.join("sub")).unwrap();
        std::fs::write(home.join("alpha.txt"), "alpha").unwrap();
        std::fs::write(home.join("beta.txt"), "beta beta").unwrap();
        std::fs::create_dir_all(base.join("target")).unwrap();
        (home, base.join("trash"))
    }

    #[test]
    fn navigation_tracks_history_and_breadcrumbs() {
        let (home, trash) = sandbox("nav");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.navigate(home.join("sub")).is_ok());
        assert!(files.back());
        assert_eq!(files.tab().path, home);
        assert!(files.forward());
        assert_eq!(files.tab().path, home.join("sub"));
        assert!(files.up());
        assert_eq!(files.tab().path, home);
        assert!(files.navigate(home.join("missing")).is_err());
        assert!(files.tab().error.is_some());
        let crumbs = files.breadcrumb();
        assert!(crumbs.len() >= 2);
        assert_eq!(crumbs.last().unwrap().1, home);
    }

    #[test]
    fn list_sorts_filters_and_hides() {
        let (home, trash) = sandbox("list");
        std::fs::write(home.join(".hidden"), "x").unwrap();
        let mut files = Files2::new(home, trash);
        let names: Vec<String> = files.list().iter().map(|entry| entry.name.clone()).collect();
        assert!(names.contains(&"alpha.txt".to_string()));
        assert!(!names.contains(&".hidden".to_string()));
        assert!(files.list()[0].dir, "folders come first");
        files.tab_mut().show_hidden = true;
        assert!(files.list().iter().any(|entry| entry.name == ".hidden"));
        files.tab_mut().filter = "beta".into();
        assert_eq!(files.list().len(), 1);
        files.tab_mut().filter.clear();
        files.set_sort(SortKey::Size);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some(".hidden".to_string()));
        files.set_sort(SortKey::Size);
        assert!(!files.tab().sort.ascending);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some("beta.txt".to_string()));
    }

    #[test]
    fn copy_move_delete_and_undo_are_real() {
        let (home, trash) = sandbox("ops");
        let mut files = Files2::new(home.clone(), trash.clone());
        let target = home.parent().unwrap().join("target");
        files.select_only(&home.join("alpha.txt"));
        assert_eq!(files.copy_selected(&target).unwrap(), 1);
        assert!(target.join("alpha.txt").exists());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!target.join("alpha.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.move_selected(&target).unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(target.join("beta.txt").exists());
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.delete_selected().unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(std::fs::read_dir(trash.join("files")).unwrap().count() == 1);
        assert!(trash.join("info").join("beta.txt.trashinfo").exists(), "the deletion records where the file came from");
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn failed_directory_copy_removes_the_partial_destination() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("partial-copy");
        let source = home.join("broken-folder");
        std::fs::create_dir(&source).unwrap();
        symlink(source.join("missing-target"), source.join("broken-link")).unwrap();
        let target = home.parent().unwrap().join("target");
        let destination = target.join("broken-folder");

        let error = copy_item(&source, &destination).unwrap_err();
        assert!(error.contains("No such file") || error.contains("not found"), "{error}");
        assert!(!destination.exists(), "failed copy must not leave a partial folder");
        assert!(source.is_dir(), "the original folder must remain untouched");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
        let _ = trash;
    }

    #[test]
    fn copy_never_overwrites_an_existing_name() {
        let (home, trash) = sandbox("collide");
        let mut files = Files2::new(home.clone(), trash);
        let target = home.parent().unwrap().join("target");
        std::fs::write(target.join("alpha.txt"), "old").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(target.join("missing-target"), target.join("alpha (2).txt")).unwrap();
        files.select_only(&home.join("alpha.txt"));
        files.copy_selected(&target).unwrap();
        assert_eq!(std::fs::read_to_string(target.join("alpha.txt")).unwrap(), "old");
        #[cfg(unix)]
        assert_eq!(std::fs::read_to_string(target.join("alpha (3).txt")).unwrap(), "alpha");
        #[cfg(not(unix))]
        assert_eq!(std::fs::read_to_string(target.join("alpha (2).txt")).unwrap(), "alpha");
    }

    #[test]
    fn invalid_selection_and_names_report_errors() {
        let (home, trash) = sandbox("errors");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.copy_selected(&home).is_err());
        assert!(files.delete_selected().is_err());
        assert!(files.rename(&home.join("alpha.txt"), "").is_err());
        assert!(files.rename(&home.join("alpha.txt"), "bad/name").is_err());
        let renamed = files.rename(&home.join("alpha.txt"), "gamma.txt").unwrap();
        assert!(renamed.exists());
        files.undo().unwrap();
        assert!(home.join("alpha.txt").exists());
        assert!(files.create_folder("notes").is_ok());
        assert!(files.create_folder("notes").is_err());
    }

    #[test]
    fn rename_no_replace_refuses_existing_files_and_symlinks() {
        let (home, _) = sandbox("rename-no-replace");
        let source = home.join("alpha.txt");
        let destination = home.join("beta.txt");
        let error = rename_no_replace(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&source).unwrap(), "alpha");
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "beta beta");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn failed_undo_keeps_the_record_and_never_overwrites_a_recreated_path() {
        let (home, trash) = sandbox("undo-collision");
        let mut files = Files2::new(home.clone(), trash);
        let original = home.join("alpha.txt");
        let renamed = files.rename(&original, "gamma.txt").unwrap();
        std::fs::write(&original, "new file").unwrap();

        let result = files.undo().unwrap();
        assert!(result.contains("Undo failed"), "{result}");
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "new file");
        assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "alpha");
        assert_eq!(files.undo.len(), 1, "failed undo must remain available");

        std::fs::remove_file(&original).unwrap();
        assert!(files.undo().unwrap().contains("Undone"));
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "alpha");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn created_folders_participate_in_undo_and_redo() {
        let (home, trash) = sandbox("create-undo");
        let mut files = Files2::new(home.clone(), trash);
        let folder = files.create_folder("notes").unwrap();
        assert!(folder.is_dir());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!folder.exists());
        assert!(files.redo().unwrap().contains("Redone"));
        assert!(folder.is_dir());
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn tabs_and_the_second_pane_are_independent() {
        let (home, trash) = sandbox("tabs");
        let mut files = Files2::new(home.clone(), trash);
        files.open_tab(home.join("sub"));
        assert_eq!(files.tabs.len(), 2);
        assert_eq!(files.active, 1);
        files.toggle_dual(Some(home.clone()));
        assert!(files.dual);
        assert_eq!(files.pane().path, home);
        let listed = files.list_pane();
        assert!(!listed.is_empty());
        assert!(files.close_tab(1));
        assert_eq!(files.tabs.len(), 1);
        assert!(!files.close_tab(0));
    }

    #[test]
    fn selection_bulk_and_search() {
        let (home, trash) = sandbox("search");
        let mut files = Files2::new(home.clone(), trash);
        assert_eq!(files.select_all(), 3);
        assert_eq!(files.selection_names().len(), 3);
        files.clear_selection();
        assert!(files.selection_names().is_empty());
        files.toggle_select(&home.join("alpha.txt"));
        assert_eq!(files.selection_names(), vec!["alpha.txt".to_string()]);
        let found = files.search("alpha", 20);
        assert_eq!(found.len(), 1);
        assert!(files.search(" ", 20).is_empty());
    }

    #[test]
    fn recursive_search_respects_the_show_hidden_setting() {
        let (home, trash) = sandbox("search-hidden");
        std::fs::write(home.join(".private-marker"), "hidden").unwrap();
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.search("private-marker", 100).is_empty());
        files.tab_mut().show_hidden = true;
        let matches = files.search("private-marker", 100);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].hidden);
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn recursive_search_does_not_follow_directory_symlinks_outside_the_tree() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("search-symlink");
        let outside = home.parent().unwrap().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("private-marker.txt"), "outside").unwrap();
        symlink(&outside, home.join("linked-folder")).unwrap();
        symlink(&home, home.join("self-link")).unwrap();

        let files = Files2::new(home.clone(), trash);
        assert!(files.search("private-marker", 100).is_empty());
        assert!(files.search("linked-folder", 100).iter().any(|entry| entry.name == "linked-folder"));
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn memory_and_favourites_are_remembered() {
        let (home, trash) = sandbox("memory");
        let mut files = Files2::new(home.clone(), trash);
        files.navigate(home.join("sub")).unwrap();
        assert_eq!(files.recents.first().map(|path| path.clone()), Some(home.join("sub")));
        files.toggle_favorite(&home);
        assert_eq!(files.favorites.len(), 1);
        files.toggle_favorite(&home);
        assert!(files.favorites.is_empty());
    }
}
) {
                    stack.push((path, depth + 1));
                }
            }
        }
        found.truncate(limit);
        found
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
        // RENAME_NOREPLACE makes the existence check and rename one kernel
        // operation: another process cannot win the gap and have its file
        // silently replaced.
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
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} already exists", to.display())));
        }
        std::fs::rename(from, to)
    }
}

fn copy_item(from: &Path, to: &Path) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(from).map_err(|error| error.to_string())?;
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(format!("{} already exists", to.display()));
    }
    if metadata.is_dir() {
        // Create the destination exclusively, then treat the entire directory
        // tree as one transaction. A failed child or read must not leave a
        // partial folder behind with no Undo record.
        std::fs::create_dir(to).map_err(|error| error.to_string())?;
        let result = (|| {
            for item in std::fs::read_dir(from).map_err(|error| error.to_string())? {
                let item = item.map_err(|error| error.to_string())?;
                copy_item(&item.path(), &to.join(item.file_name()))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let cleanup = remove_tree(to);
            return match cleanup {
                Ok(()) => Err(error),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete destination {} could not be fully removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    } else {
        let mut source = std::fs::File::open(from).map_err(|error| error.to_string())?;
        let mut destination = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(to)
            .map_err(|error| error.to_string())?;
        if let Err(error) = std::io::copy(&mut source, &mut destination) {
            drop(destination);
            let cleanup = std::fs::remove_file(to);
            return match cleanup {
                Ok(()) => Err(error.to_string()),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete file {} could not be removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    }
}

fn is_cross_device_error(error: &std::io::Error) -> bool {
    #[cfg(target_os = "linux")]
    {
        error.raw_os_error() == Some(libc::EXDEV)
    }
    #[cfg(target_os = "windows")]
    {
        // ERROR_NOT_SAME_DEVICE from the Windows API.
        error.raw_os_error() == Some(17)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = error;
        false
    }
}

fn move_item(from: &Path, to: &Path) -> Result<(), String> {
    match rename_no_replace(from, to) {
        Ok(()) => return Ok(()),
        Err(error) if is_cross_device_error(&error) => {}
        Err(error) => return Err(error.to_string()),
    }
    // Cross-filesystem moves fall back to copy + remove. The destination copy
    // is exclusive and transactional; other rename failures are not disguised
    // as permission errors followed by an unsafe copy.
    copy_item(from, to)?;
    remove_tree(from).map_err(|error| error.to_string())
}

fn remove_tree(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(tag: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("aether-fileops-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("home");
        std::fs::create_dir_all(home.join("sub")).unwrap();
        std::fs::write(home.join("alpha.txt"), "alpha").unwrap();
        std::fs::write(home.join("beta.txt"), "beta beta").unwrap();
        std::fs::create_dir_all(base.join("target")).unwrap();
        (home, base.join("trash"))
    }

    #[test]
    fn navigation_tracks_history_and_breadcrumbs() {
        let (home, trash) = sandbox("nav");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.navigate(home.join("sub")).is_ok());
        assert!(files.back());
        assert_eq!(files.tab().path, home);
        assert!(files.forward());
        assert_eq!(files.tab().path, home.join("sub"));
        assert!(files.up());
        assert_eq!(files.tab().path, home);
        assert!(files.navigate(home.join("missing")).is_err());
        assert!(files.tab().error.is_some());
        let crumbs = files.breadcrumb();
        assert!(crumbs.len() >= 2);
        assert_eq!(crumbs.last().unwrap().1, home);
    }

    #[test]
    fn list_sorts_filters_and_hides() {
        let (home, trash) = sandbox("list");
        std::fs::write(home.join(".hidden"), "x").unwrap();
        let mut files = Files2::new(home, trash);
        let names: Vec<String> = files.list().iter().map(|entry| entry.name.clone()).collect();
        assert!(names.contains(&"alpha.txt".to_string()));
        assert!(!names.contains(&".hidden".to_string()));
        assert!(files.list()[0].dir, "folders come first");
        files.tab_mut().show_hidden = true;
        assert!(files.list().iter().any(|entry| entry.name == ".hidden"));
        files.tab_mut().filter = "beta".into();
        assert_eq!(files.list().len(), 1);
        files.tab_mut().filter.clear();
        files.set_sort(SortKey::Size);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some(".hidden".to_string()));
        files.set_sort(SortKey::Size);
        assert!(!files.tab().sort.ascending);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some("beta.txt".to_string()));
    }

    #[test]
    fn copy_move_delete_and_undo_are_real() {
        let (home, trash) = sandbox("ops");
        let mut files = Files2::new(home.clone(), trash.clone());
        let target = home.parent().unwrap().join("target");
        files.select_only(&home.join("alpha.txt"));
        assert_eq!(files.copy_selected(&target).unwrap(), 1);
        assert!(target.join("alpha.txt").exists());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!target.join("alpha.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.move_selected(&target).unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(target.join("beta.txt").exists());
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.delete_selected().unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(std::fs::read_dir(trash.join("files")).unwrap().count() == 1);
        assert!(trash.join("info").join("beta.txt.trashinfo").exists(), "the deletion records where the file came from");
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn failed_directory_copy_removes_the_partial_destination() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("partial-copy");
        let source = home.join("broken-folder");
        std::fs::create_dir(&source).unwrap();
        symlink(source.join("missing-target"), source.join("broken-link")).unwrap();
        let target = home.parent().unwrap().join("target");
        let destination = target.join("broken-folder");

        let error = copy_item(&source, &destination).unwrap_err();
        assert!(error.contains("No such file") || error.contains("not found"), "{error}");
        assert!(!destination.exists(), "failed copy must not leave a partial folder");
        assert!(source.is_dir(), "the original folder must remain untouched");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
        let _ = trash;
    }

    #[test]
    fn copy_never_overwrites_an_existing_name() {
        let (home, trash) = sandbox("collide");
        let mut files = Files2::new(home.clone(), trash);
        let target = home.parent().unwrap().join("target");
        std::fs::write(target.join("alpha.txt"), "old").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(target.join("missing-target"), target.join("alpha (2).txt")).unwrap();
        files.select_only(&home.join("alpha.txt"));
        files.copy_selected(&target).unwrap();
        assert_eq!(std::fs::read_to_string(target.join("alpha.txt")).unwrap(), "old");
        #[cfg(unix)]
        assert_eq!(std::fs::read_to_string(target.join("alpha (3).txt")).unwrap(), "alpha");
        #[cfg(not(unix))]
        assert_eq!(std::fs::read_to_string(target.join("alpha (2).txt")).unwrap(), "alpha");
    }

    #[test]
    fn invalid_selection_and_names_report_errors() {
        let (home, trash) = sandbox("errors");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.copy_selected(&home).is_err());
        assert!(files.delete_selected().is_err());
        assert!(files.rename(&home.join("alpha.txt"), "").is_err());
        assert!(files.rename(&home.join("alpha.txt"), "bad/name").is_err());
        let renamed = files.rename(&home.join("alpha.txt"), "gamma.txt").unwrap();
        assert!(renamed.exists());
        files.undo().unwrap();
        assert!(home.join("alpha.txt").exists());
        assert!(files.create_folder("notes").is_ok());
        assert!(files.create_folder("notes").is_err());
    }

    #[test]
    fn rename_no_replace_refuses_existing_files_and_symlinks() {
        let (home, _) = sandbox("rename-no-replace");
        let source = home.join("alpha.txt");
        let destination = home.join("beta.txt");
        let error = rename_no_replace(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&source).unwrap(), "alpha");
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "beta beta");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn failed_undo_keeps_the_record_and_never_overwrites_a_recreated_path() {
        let (home, trash) = sandbox("undo-collision");
        let mut files = Files2::new(home.clone(), trash);
        let original = home.join("alpha.txt");
        let renamed = files.rename(&original, "gamma.txt").unwrap();
        std::fs::write(&original, "new file").unwrap();

        let result = files.undo().unwrap();
        assert!(result.contains("Undo failed"), "{result}");
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "new file");
        assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "alpha");
        assert_eq!(files.undo.len(), 1, "failed undo must remain available");

        std::fs::remove_file(&original).unwrap();
        assert!(files.undo().unwrap().contains("Undone"));
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "alpha");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn created_folders_participate_in_undo_and_redo() {
        let (home, trash) = sandbox("create-undo");
        let mut files = Files2::new(home.clone(), trash);
        let folder = files.create_folder("notes").unwrap();
        assert!(folder.is_dir());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!folder.exists());
        assert!(files.redo().unwrap().contains("Redone"));
        assert!(folder.is_dir());
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn tabs_and_the_second_pane_are_independent() {
        let (home, trash) = sandbox("tabs");
        let mut files = Files2::new(home.clone(), trash);
        files.open_tab(home.join("sub"));
        assert_eq!(files.tabs.len(), 2);
        assert_eq!(files.active, 1);
        files.toggle_dual(Some(home.clone()));
        assert!(files.dual);
        assert_eq!(files.pane().path, home);
        let listed = files.list_pane();
        assert!(!listed.is_empty());
        assert!(files.close_tab(1));
        assert_eq!(files.tabs.len(), 1);
        assert!(!files.close_tab(0));
    }

    #[test]
    fn selection_bulk_and_search() {
        let (home, trash) = sandbox("search");
        let mut files = Files2::new(home.clone(), trash);
        assert_eq!(files.select_all(), 3);
        assert_eq!(files.selection_names().len(), 3);
        files.clear_selection();
        assert!(files.selection_names().is_empty());
        files.toggle_select(&home.join("alpha.txt"));
        assert_eq!(files.selection_names(), vec!["alpha.txt".to_string()]);
        let found = files.search("alpha", 20);
        assert_eq!(found.len(), 1);
        assert!(files.search(" ", 20).is_empty());
    }

    #[test]
    fn memory_and_favourites_are_remembered() {
        let (home, trash) = sandbox("memory");
        let mut files = Files2::new(home.clone(), trash);
        files.navigate(home.join("sub")).unwrap();
        assert_eq!(files.recents.first().map(|path| path.clone()), Some(home.join("sub")));
        files.toggle_favorite(&home);
        assert_eq!(files.favorites.len(), 1);
        files.toggle_favorite(&home);
        assert!(files.favorites.is_empty());
    }
}
) {
            }
        }
        found.truncate(limit);
        found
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
        // RENAME_NOREPLACE makes the existence check and rename one kernel
        // operation: another process cannot win the gap and have its file
        // silently replaced.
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
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} already exists", to.display())));
        }
        std::fs::rename(from, to)
    }
}

fn copy_item(from: &Path, to: &Path) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(from).map_err(|error| error.to_string())?;
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(format!("{} already exists", to.display()));
    }
    if metadata.is_dir() {
        // Create the destination exclusively, then treat the entire directory
        // tree as one transaction. A failed child or read must not leave a
        // partial folder behind with no Undo record.
        std::fs::create_dir(to).map_err(|error| error.to_string())?;
        let result = (|| {
            for item in std::fs::read_dir(from).map_err(|error| error.to_string())? {
                let item = item.map_err(|error| error.to_string())?;
                copy_item(&item.path(), &to.join(item.file_name()))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let cleanup = remove_tree(to);
            return match cleanup {
                Ok(()) => Err(error),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete destination {} could not be fully removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    } else {
        let mut source = std::fs::File::open(from).map_err(|error| error.to_string())?;
        let mut destination = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(to)
            .map_err(|error| error.to_string())?;
        if let Err(error) = std::io::copy(&mut source, &mut destination) {
            drop(destination);
            let cleanup = std::fs::remove_file(to);
            return match cleanup {
                Ok(()) => Err(error.to_string()),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete file {} could not be removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    }
}

fn is_cross_device_error(error: &std::io::Error) -> bool {
    #[cfg(target_os = "linux")]
    {
        error.raw_os_error() == Some(libc::EXDEV)
    }
    #[cfg(target_os = "windows")]
    {
        // ERROR_NOT_SAME_DEVICE from the Windows API.
        error.raw_os_error() == Some(17)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = error;
        false
    }
}

fn move_item(from: &Path, to: &Path) -> Result<(), String> {
    match rename_no_replace(from, to) {
        Ok(()) => return Ok(()),
        Err(error) if is_cross_device_error(&error) => {}
        Err(error) => return Err(error.to_string()),
    }
    // Cross-filesystem moves fall back to copy + remove. The destination copy
    // is exclusive and transactional; other rename failures are not disguised
    // as permission errors followed by an unsafe copy.
    copy_item(from, to)?;
    remove_tree(from).map_err(|error| error.to_string())
}

fn remove_tree(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(tag: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("aether-fileops-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("home");
        std::fs::create_dir_all(home.join("sub")).unwrap();
        std::fs::write(home.join("alpha.txt"), "alpha").unwrap();
        std::fs::write(home.join("beta.txt"), "beta beta").unwrap();
        std::fs::create_dir_all(base.join("target")).unwrap();
        (home, base.join("trash"))
    }

    #[test]
    fn navigation_tracks_history_and_breadcrumbs() {
        let (home, trash) = sandbox("nav");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.navigate(home.join("sub")).is_ok());
        assert!(files.back());
        assert_eq!(files.tab().path, home);
        assert!(files.forward());
        assert_eq!(files.tab().path, home.join("sub"));
        assert!(files.up());
        assert_eq!(files.tab().path, home);
        assert!(files.navigate(home.join("missing")).is_err());
        assert!(files.tab().error.is_some());
        let crumbs = files.breadcrumb();
        assert!(crumbs.len() >= 2);
        assert_eq!(crumbs.last().unwrap().1, home);
    }

    #[test]
    fn list_sorts_filters_and_hides() {
        let (home, trash) = sandbox("list");
        std::fs::write(home.join(".hidden"), "x").unwrap();
        let mut files = Files2::new(home, trash);
        let names: Vec<String> = files.list().iter().map(|entry| entry.name.clone()).collect();
        assert!(names.contains(&"alpha.txt".to_string()));
        assert!(!names.contains(&".hidden".to_string()));
        assert!(files.list()[0].dir, "folders come first");
        files.tab_mut().show_hidden = true;
        assert!(files.list().iter().any(|entry| entry.name == ".hidden"));
        files.tab_mut().filter = "beta".into();
        assert_eq!(files.list().len(), 1);
        files.tab_mut().filter.clear();
        files.set_sort(SortKey::Size);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some(".hidden".to_string()));
        files.set_sort(SortKey::Size);
        assert!(!files.tab().sort.ascending);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some("beta.txt".to_string()));
    }

    #[test]
    fn copy_move_delete_and_undo_are_real() {
        let (home, trash) = sandbox("ops");
        let mut files = Files2::new(home.clone(), trash.clone());
        let target = home.parent().unwrap().join("target");
        files.select_only(&home.join("alpha.txt"));
        assert_eq!(files.copy_selected(&target).unwrap(), 1);
        assert!(target.join("alpha.txt").exists());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!target.join("alpha.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.move_selected(&target).unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(target.join("beta.txt").exists());
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.delete_selected().unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(std::fs::read_dir(trash.join("files")).unwrap().count() == 1);
        assert!(trash.join("info").join("beta.txt.trashinfo").exists(), "the deletion records where the file came from");
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn failed_directory_copy_removes_the_partial_destination() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("partial-copy");
        let source = home.join("broken-folder");
        std::fs::create_dir(&source).unwrap();
        symlink(source.join("missing-target"), source.join("broken-link")).unwrap();
        let target = home.parent().unwrap().join("target");
        let destination = target.join("broken-folder");

        let error = copy_item(&source, &destination).unwrap_err();
        assert!(error.contains("No such file") || error.contains("not found"), "{error}");
        assert!(!destination.exists(), "failed copy must not leave a partial folder");
        assert!(source.is_dir(), "the original folder must remain untouched");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
        let _ = trash;
    }

    #[test]
    fn copy_never_overwrites_an_existing_name() {
        let (home, trash) = sandbox("collide");
        let mut files = Files2::new(home.clone(), trash);
        let target = home.parent().unwrap().join("target");
        std::fs::write(target.join("alpha.txt"), "old").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(target.join("missing-target"), target.join("alpha (2).txt")).unwrap();
        files.select_only(&home.join("alpha.txt"));
        files.copy_selected(&target).unwrap();
        assert_eq!(std::fs::read_to_string(target.join("alpha.txt")).unwrap(), "old");
        #[cfg(unix)]
        assert_eq!(std::fs::read_to_string(target.join("alpha (3).txt")).unwrap(), "alpha");
        #[cfg(not(unix))]
        assert_eq!(std::fs::read_to_string(target.join("alpha (2).txt")).unwrap(), "alpha");
    }

    #[test]
    fn invalid_selection_and_names_report_errors() {
        let (home, trash) = sandbox("errors");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.copy_selected(&home).is_err());
        assert!(files.delete_selected().is_err());
        assert!(files.rename(&home.join("alpha.txt"), "").is_err());
        assert!(files.rename(&home.join("alpha.txt"), "bad/name").is_err());
        let renamed = files.rename(&home.join("alpha.txt"), "gamma.txt").unwrap();
        assert!(renamed.exists());
        files.undo().unwrap();
        assert!(home.join("alpha.txt").exists());
        assert!(files.create_folder("notes").is_ok());
        assert!(files.create_folder("notes").is_err());
    }

    #[test]
    fn rename_no_replace_refuses_existing_files_and_symlinks() {
        let (home, _) = sandbox("rename-no-replace");
        let source = home.join("alpha.txt");
        let destination = home.join("beta.txt");
        let error = rename_no_replace(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&source).unwrap(), "alpha");
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "beta beta");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn failed_undo_keeps_the_record_and_never_overwrites_a_recreated_path() {
        let (home, trash) = sandbox("undo-collision");
        let mut files = Files2::new(home.clone(), trash);
        let original = home.join("alpha.txt");
        let renamed = files.rename(&original, "gamma.txt").unwrap();
        std::fs::write(&original, "new file").unwrap();

        let result = files.undo().unwrap();
        assert!(result.contains("Undo failed"), "{result}");
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "new file");
        assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "alpha");
        assert_eq!(files.undo.len(), 1, "failed undo must remain available");

        std::fs::remove_file(&original).unwrap();
        assert!(files.undo().unwrap().contains("Undone"));
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "alpha");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn created_folders_participate_in_undo_and_redo() {
        let (home, trash) = sandbox("create-undo");
        let mut files = Files2::new(home.clone(), trash);
        let folder = files.create_folder("notes").unwrap();
        assert!(folder.is_dir());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!folder.exists());
        assert!(files.redo().unwrap().contains("Redone"));
        assert!(folder.is_dir());
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn tabs_and_the_second_pane_are_independent() {
        let (home, trash) = sandbox("tabs");
        let mut files = Files2::new(home.clone(), trash);
        files.open_tab(home.join("sub"));
        assert_eq!(files.tabs.len(), 2);
        assert_eq!(files.active, 1);
        files.toggle_dual(Some(home.clone()));
        assert!(files.dual);
        assert_eq!(files.pane().path, home);
        let listed = files.list_pane();
        assert!(!listed.is_empty());
        assert!(files.close_tab(1));
        assert_eq!(files.tabs.len(), 1);
        assert!(!files.close_tab(0));
    }

    #[test]
    fn selection_bulk_and_search() {
        let (home, trash) = sandbox("search");
        let mut files = Files2::new(home.clone(), trash);
        assert_eq!(files.select_all(), 3);
        assert_eq!(files.selection_names().len(), 3);
        files.clear_selection();
        assert!(files.selection_names().is_empty());
        files.toggle_select(&home.join("alpha.txt"));
        assert_eq!(files.selection_names(), vec!["alpha.txt".to_string()]);
        let found = files.search("alpha", 20);
        assert_eq!(found.len(), 1);
        assert!(files.search(" ", 20).is_empty());
    }

    #[test]
    fn recursive_search_respects_the_show_hidden_setting() {
        let (home, trash) = sandbox("search-hidden");
        std::fs::write(home.join(".private-marker"), "hidden").unwrap();
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.search("private-marker", 100).is_empty());
        files.tab_mut().show_hidden = true;
        let matches = files.search("private-marker", 100);
        assert_eq!(matches.len(), 1);
        assert!(matches[0].hidden);
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn recursive_search_does_not_follow_directory_symlinks_outside_the_tree() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("search-symlink");
        let outside = home.parent().unwrap().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("private-marker.txt"), "outside").unwrap();
        symlink(&outside, home.join("linked-folder")).unwrap();
        symlink(&home, home.join("self-link")).unwrap();

        let files = Files2::new(home.clone(), trash);
        assert!(files.search("private-marker", 100).is_empty());
        assert!(files.search("linked-folder", 100).iter().any(|entry| entry.name == "linked-folder"));
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn memory_and_favourites_are_remembered() {
        let (home, trash) = sandbox("memory");
        let mut files = Files2::new(home.clone(), trash);
        files.navigate(home.join("sub")).unwrap();
        assert_eq!(files.recents.first().map(|path| path.clone()), Some(home.join("sub")));
        files.toggle_favorite(&home);
        assert_eq!(files.favorites.len(), 1);
        files.toggle_favorite(&home);
        assert!(files.favorites.is_empty());
    }
}
) {
                    stack.push((path, depth + 1));
                }
            }
        }
        found.truncate(limit);
        found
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
        // RENAME_NOREPLACE makes the existence check and rename one kernel
        // operation: another process cannot win the gap and have its file
        // silently replaced.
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
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} already exists", to.display())));
        }
        std::fs::rename(from, to)
    }
}

fn copy_item(from: &Path, to: &Path) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(from).map_err(|error| error.to_string())?;
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(format!("{} already exists", to.display()));
    }
    if metadata.is_dir() {
        // Create the destination exclusively, then treat the entire directory
        // tree as one transaction. A failed child or read must not leave a
        // partial folder behind with no Undo record.
        std::fs::create_dir(to).map_err(|error| error.to_string())?;
        let result = (|| {
            for item in std::fs::read_dir(from).map_err(|error| error.to_string())? {
                let item = item.map_err(|error| error.to_string())?;
                copy_item(&item.path(), &to.join(item.file_name()))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let cleanup = remove_tree(to);
            return match cleanup {
                Ok(()) => Err(error),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete destination {} could not be fully removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    } else {
        let mut source = std::fs::File::open(from).map_err(|error| error.to_string())?;
        let mut destination = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(to)
            .map_err(|error| error.to_string())?;
        if let Err(error) = std::io::copy(&mut source, &mut destination) {
            drop(destination);
            let cleanup = std::fs::remove_file(to);
            return match cleanup {
                Ok(()) => Err(error.to_string()),
                Err(cleanup_error) => Err(format!(
                    "{error}; incomplete file {} could not be removed: {cleanup_error}",
                    to.display()
                )),
            };
        }
        Ok(())
    }
}

fn is_cross_device_error(error: &std::io::Error) -> bool {
    #[cfg(target_os = "linux")]
    {
        error.raw_os_error() == Some(libc::EXDEV)
    }
    #[cfg(target_os = "windows")]
    {
        // ERROR_NOT_SAME_DEVICE from the Windows API.
        error.raw_os_error() == Some(17)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = error;
        false
    }
}

fn move_item(from: &Path, to: &Path) -> Result<(), String> {
    match rename_no_replace(from, to) {
        Ok(()) => return Ok(()),
        Err(error) if is_cross_device_error(&error) => {}
        Err(error) => return Err(error.to_string()),
    }
    // Cross-filesystem moves fall back to copy + remove. The destination copy
    // is exclusive and transactional; other rename failures are not disguised
    // as permission errors followed by an unsafe copy.
    copy_item(from, to)?;
    remove_tree(from).map_err(|error| error.to_string())
}

fn remove_tree(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sandbox(tag: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("aether-fileops-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("home");
        std::fs::create_dir_all(home.join("sub")).unwrap();
        std::fs::write(home.join("alpha.txt"), "alpha").unwrap();
        std::fs::write(home.join("beta.txt"), "beta beta").unwrap();
        std::fs::create_dir_all(base.join("target")).unwrap();
        (home, base.join("trash"))
    }

    #[test]
    fn navigation_tracks_history_and_breadcrumbs() {
        let (home, trash) = sandbox("nav");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.navigate(home.join("sub")).is_ok());
        assert!(files.back());
        assert_eq!(files.tab().path, home);
        assert!(files.forward());
        assert_eq!(files.tab().path, home.join("sub"));
        assert!(files.up());
        assert_eq!(files.tab().path, home);
        assert!(files.navigate(home.join("missing")).is_err());
        assert!(files.tab().error.is_some());
        let crumbs = files.breadcrumb();
        assert!(crumbs.len() >= 2);
        assert_eq!(crumbs.last().unwrap().1, home);
    }

    #[test]
    fn list_sorts_filters_and_hides() {
        let (home, trash) = sandbox("list");
        std::fs::write(home.join(".hidden"), "x").unwrap();
        let mut files = Files2::new(home, trash);
        let names: Vec<String> = files.list().iter().map(|entry| entry.name.clone()).collect();
        assert!(names.contains(&"alpha.txt".to_string()));
        assert!(!names.contains(&".hidden".to_string()));
        assert!(files.list()[0].dir, "folders come first");
        files.tab_mut().show_hidden = true;
        assert!(files.list().iter().any(|entry| entry.name == ".hidden"));
        files.tab_mut().filter = "beta".into();
        assert_eq!(files.list().len(), 1);
        files.tab_mut().filter.clear();
        files.set_sort(SortKey::Size);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some(".hidden".to_string()));
        files.set_sort(SortKey::Size);
        assert!(!files.tab().sort.ascending);
        assert_eq!(files.list().iter().find(|entry| !entry.dir).map(|entry| entry.name.clone()), Some("beta.txt".to_string()));
    }

    #[test]
    fn copy_move_delete_and_undo_are_real() {
        let (home, trash) = sandbox("ops");
        let mut files = Files2::new(home.clone(), trash.clone());
        let target = home.parent().unwrap().join("target");
        files.select_only(&home.join("alpha.txt"));
        assert_eq!(files.copy_selected(&target).unwrap(), 1);
        assert!(target.join("alpha.txt").exists());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!target.join("alpha.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.move_selected(&target).unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(target.join("beta.txt").exists());
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());

        files.select_only(&home.join("beta.txt"));
        files.delete_selected().unwrap();
        assert!(!home.join("beta.txt").exists());
        assert!(std::fs::read_dir(trash.join("files")).unwrap().count() == 1);
        assert!(trash.join("info").join("beta.txt.trashinfo").exists(), "the deletion records where the file came from");
        files.undo().unwrap();
        assert!(home.join("beta.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn failed_directory_copy_removes_the_partial_destination() {
        use std::os::unix::fs::symlink;
        let (home, trash) = sandbox("partial-copy");
        let source = home.join("broken-folder");
        std::fs::create_dir(&source).unwrap();
        symlink(source.join("missing-target"), source.join("broken-link")).unwrap();
        let target = home.parent().unwrap().join("target");
        let destination = target.join("broken-folder");

        let error = copy_item(&source, &destination).unwrap_err();
        assert!(error.contains("No such file") || error.contains("not found"), "{error}");
        assert!(!destination.exists(), "failed copy must not leave a partial folder");
        assert!(source.is_dir(), "the original folder must remain untouched");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
        let _ = trash;
    }

    #[test]
    fn copy_never_overwrites_an_existing_name() {
        let (home, trash) = sandbox("collide");
        let mut files = Files2::new(home.clone(), trash);
        let target = home.parent().unwrap().join("target");
        std::fs::write(target.join("alpha.txt"), "old").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(target.join("missing-target"), target.join("alpha (2).txt")).unwrap();
        files.select_only(&home.join("alpha.txt"));
        files.copy_selected(&target).unwrap();
        assert_eq!(std::fs::read_to_string(target.join("alpha.txt")).unwrap(), "old");
        #[cfg(unix)]
        assert_eq!(std::fs::read_to_string(target.join("alpha (3).txt")).unwrap(), "alpha");
        #[cfg(not(unix))]
        assert_eq!(std::fs::read_to_string(target.join("alpha (2).txt")).unwrap(), "alpha");
    }

    #[test]
    fn invalid_selection_and_names_report_errors() {
        let (home, trash) = sandbox("errors");
        let mut files = Files2::new(home.clone(), trash);
        assert!(files.copy_selected(&home).is_err());
        assert!(files.delete_selected().is_err());
        assert!(files.rename(&home.join("alpha.txt"), "").is_err());
        assert!(files.rename(&home.join("alpha.txt"), "bad/name").is_err());
        let renamed = files.rename(&home.join("alpha.txt"), "gamma.txt").unwrap();
        assert!(renamed.exists());
        files.undo().unwrap();
        assert!(home.join("alpha.txt").exists());
        assert!(files.create_folder("notes").is_ok());
        assert!(files.create_folder("notes").is_err());
    }

    #[test]
    fn rename_no_replace_refuses_existing_files_and_symlinks() {
        let (home, _) = sandbox("rename-no-replace");
        let source = home.join("alpha.txt");
        let destination = home.join("beta.txt");
        let error = rename_no_replace(&source, &destination).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&source).unwrap(), "alpha");
        assert_eq!(std::fs::read_to_string(&destination).unwrap(), "beta beta");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn failed_undo_keeps_the_record_and_never_overwrites_a_recreated_path() {
        let (home, trash) = sandbox("undo-collision");
        let mut files = Files2::new(home.clone(), trash);
        let original = home.join("alpha.txt");
        let renamed = files.rename(&original, "gamma.txt").unwrap();
        std::fs::write(&original, "new file").unwrap();

        let result = files.undo().unwrap();
        assert!(result.contains("Undo failed"), "{result}");
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "new file");
        assert_eq!(std::fs::read_to_string(&renamed).unwrap(), "alpha");
        assert_eq!(files.undo.len(), 1, "failed undo must remain available");

        std::fs::remove_file(&original).unwrap();
        assert!(files.undo().unwrap().contains("Undone"));
        assert_eq!(std::fs::read_to_string(&original).unwrap(), "alpha");
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn created_folders_participate_in_undo_and_redo() {
        let (home, trash) = sandbox("create-undo");
        let mut files = Files2::new(home.clone(), trash);
        let folder = files.create_folder("notes").unwrap();
        assert!(folder.is_dir());
        assert!(files.undo().unwrap().contains("Undone"));
        assert!(!folder.exists());
        assert!(files.redo().unwrap().contains("Redone"));
        assert!(folder.is_dir());
        let _ = std::fs::remove_dir_all(home.parent().unwrap());
    }

    #[test]
    fn tabs_and_the_second_pane_are_independent() {
        let (home, trash) = sandbox("tabs");
        let mut files = Files2::new(home.clone(), trash);
        files.open_tab(home.join("sub"));
        assert_eq!(files.tabs.len(), 2);
        assert_eq!(files.active, 1);
        files.toggle_dual(Some(home.clone()));
        assert!(files.dual);
        assert_eq!(files.pane().path, home);
        let listed = files.list_pane();
        assert!(!listed.is_empty());
        assert!(files.close_tab(1));
        assert_eq!(files.tabs.len(), 1);
        assert!(!files.close_tab(0));
    }

    #[test]
    fn selection_bulk_and_search() {
        let (home, trash) = sandbox("search");
        let mut files = Files2::new(home.clone(), trash);
        assert_eq!(files.select_all(), 3);
        assert_eq!(files.selection_names().len(), 3);
        files.clear_selection();
        assert!(files.selection_names().is_empty());
        files.toggle_select(&home.join("alpha.txt"));
        assert_eq!(files.selection_names(), vec!["alpha.txt".to_string()]);
        let found = files.search("alpha", 20);
        assert_eq!(found.len(), 1);
        assert!(files.search(" ", 20).is_empty());
    }

    #[test]
    fn memory_and_favourites_are_remembered() {
        let (home, trash) = sandbox("memory");
        let mut files = Files2::new(home.clone(), trash);
        files.navigate(home.join("sub")).unwrap();
        assert_eq!(files.recents.first().map(|path| path.clone()), Some(home.join("sub")));
        files.toggle_favorite(&home);
        assert_eq!(files.favorites.len(), 1);
        files.toggle_favorite(&home);
        assert!(files.favorites.is_empty());
    }
}
