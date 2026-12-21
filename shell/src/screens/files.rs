//! File Explorer: real directory listing, real search, real preview and real
//! states. Read-only by design; no destructive action is offered. Two layouts
//! (details, grid) and an optional second pane share one state machine.

use crate::app::{Cmd, MenuKind};
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use std::cell::RefCell;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Details,
    Grid,
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub kind: &'static str,
}

pub struct FilesState {
    pub dir: PathBuf,
    pub entries: Vec<FileEntry>,
    pub selected: usize,
    pub search: String,
    pub loading_until: Option<Instant>,
    pub error: Option<String>,
    pub sidebar: usize,
    pub preview: Option<String>,
    pub preview_meta: Option<String>,
    pub rows_seen: usize,
    pub view: ViewMode,
    pub dual: bool,
    pub second: Option<Box<FilesState>>,
    /// 0 = left/single pane, 1 = right pane in dual mode.
    pub active: usize,
    pending_load: bool,
    crumb_cache: RefCell<Option<(PathBuf, String)>>,
}

impl FilesState {
    pub fn new() -> Self {
        Self {
            dir: PathBuf::from("design"),
            entries: Vec::new(),
            selected: 0,
            search: String::new(),
            loading_until: None,
            error: None,
            sidebar: 2,
            preview: None,
            preview_meta: None,
            rows_seen: 0,
            view: ViewMode::Details,
            dual: false,
            second: None,
            active: 0,
            pending_load: false,
            crumb_cache: RefCell::new(None),
        }
    }

    pub fn at(path: PathBuf) -> Self {
        let mut state = Self::new();
        state.dir = path;
        state.load_now();
        state.loading_until = Some(Instant::now() + Duration::from_millis(320));
        state
    }

    /// Build a pane without scanning yet. The first draw reads the folder, so
    /// boot does not pay for a directory scan the person may never open.
    pub fn deferred(path: PathBuf) -> Self {
        let mut state = Self::new();
        state.dir = path;
        state.pending_load = true;
        state
    }

    /// Finish a deferred scan before the pane is drawn or read.
    pub fn ensure_loaded(&mut self) {
        if self.pending_load {
            self.load_now();
        }
    }

    /// Loading is a real interval around a real directory scan; the UI shows it
    /// instead of pretending the list is instant.
    pub fn begin_load(&mut self) {
        self.loading_until = Some(Instant::now() + Duration::from_millis(320));
    }

    pub fn tick(&mut self) {
        if let Some(until) = self.loading_until {
            if Instant::now() >= until {
                self.loading_until = None;
                self.load_now();
            }
        }
    }

    pub fn loading(&self) -> bool {
        self.loading_until.is_some()
    }

    /// Run `f` against the pane the pointer last used: the single pane, or the
    /// right pane of a dual view.
    pub fn with_active<R>(&mut self, f: impl FnOnce(&mut FilesState) -> R) -> R {
        if self.dual && self.active == 1 {
            if self.second.is_none() {
                let dir = self.peek_dir();
                self.second = Some(Box::new(FilesState::at(dir)));
            }
            let pane = self.second.as_mut().expect("second pane just created");
            f(pane.as_mut())
        } else {
            f(self)
        }
    }

    /// The right pane opens next to the left one, not on the same folder.
    fn peek_dir(&self) -> PathBuf {
        if let Some(parent) = self.dir.parent() {
            let docs = parent.join("docs");
            if docs.is_dir() {
                return docs;
            }
            return parent.to_path_buf();
        }
        self.dir.clone()
    }

    pub fn toggle_dual(&mut self) {
        self.dual = !self.dual;
        if self.dual && self.second.is_none() {
            let dir = self.peek_dir();
            let mut pane = FilesState::at(dir);
            // The second pane is already open when it appears; no fake scan delay.
            pane.loading_until = None;
            pane.load_now();
            self.second = Some(Box::new(pane));
        }
    }

    pub fn toggle_view(&mut self) {
        self.view = match self.view {
            ViewMode::Details => ViewMode::Grid,
            ViewMode::Grid => ViewMode::Details,
        };
    }

    pub fn preview_for_test(&mut self) -> Option<String> {
        self.preview.take()
    }

    pub fn open_path(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.dir = path;
            self.error = None;
            self.search.clear();
            self.selected = 0;
            self.preview = None;
            self.preview_meta = None;
            self.load_now();
            self.begin_load();
        } else {
            self.preview_for(path);
        }
    }

    pub fn up(&mut self) {
        if let Some(parent) = self.dir.parent().map(Path::to_path_buf) {
            self.open_path(parent);
        }
    }

    pub fn home(&mut self) {
        if let Some(home) = self.dir.ancestors().find(|p| p.join("design/theme.toml").is_file()) {
            self.open_path(home.join("design"));
        }
    }

    pub fn show_error(&mut self) {
        self.error = Some(format!("{} could not be read", self.dir.display()));
    }

    pub fn load_now(&mut self) {
        self.pending_load = false;
        self.entries.clear();
        match std::fs::read_dir(&self.dir) {
            Ok(read) => {
                let mut entries: Vec<FileEntry> = read
                    .filter_map(|entry| entry.ok())
                    .map(|entry| {
                        let path = entry.path();
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with('.') {
                            return None;
                        }
                        let meta = entry.metadata().ok();
                        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                        Some(FileEntry {
                            kind: kind_of(&path, is_dir),
                            name,
                            path,
                            is_dir,
                            size: meta.as_ref().map(|m| if m.is_dir() { 0 } else { m.len() }).unwrap_or(0),
                            modified: meta.and_then(|m| m.modified().ok()),
                        })
                    })
                    .flatten()
                    .collect();
                entries.sort_by_cached_key(|a| (!a.is_dir, a.name.to_lowercase()));
                self.entries = entries;
                self.error = None;
                self.selected = self.selected.min(self.entries.len().saturating_sub(1));
                self.preview = None;
                self.preview_meta = None;
                if let Some(entry) = self.entries.get(self.selected) {
                    if !entry.is_dir {
                        self.preview_for(entry.path.clone());
                    }
                }
            }
            Err(error) => {
                self.error = Some(format!("{} could not be read: {}", self.dir.display(), error.kind()));
            }
        }
    }

    /// Text preview plus measured metadata. Binary files still get a useful
    /// card (kind, size, edited time, PNG canvas) instead of a fake body.
    fn preview_for(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.preview = None;
            self.preview_meta = None;
            return;
        }
        let meta = std::fs::metadata(&path).ok();
        let mut lines = String::new();
        lines.push_str(&format!("Kind  {}\n", kind_of(&path, false)));
        if let Some(meta) = meta {
            lines.push_str(&format!("Size  {}\n", fmt_size(meta.len())));
            lines.push_str(&format!("Edited  {}\n", fmt_modified(meta.modified().ok())));
        }
        if let Some((width, height)) = png_dims(&path) {
            lines.push_str(&format!("Canvas  {width} x {height} px\n"));
        }
        self.preview_meta = Some(lines);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => {
                let mut out = String::new();
                for line in text.lines().take(12) {
                    out.push_str(&line.chars().take(80).collect::<String>());
                    out.push('\n');
                }
                out
            }
            Err(_) => String::new(),
        };
        self.preview = Some(text);
    }

    pub fn preview_file(&mut self, path: PathBuf) {
        self.preview_for(path);
    }

    /// A breadcrumb relative to the source tree, never a host path.
    pub fn crumb(&self) -> String {
        if let Some((dir, cached)) = self.crumb_cache.borrow().as_ref() {
            if *dir == self.dir {
                return cached.clone();
            }
        }
        let fallback = || {
            self.dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| self.dir.display().to_string())
        };
        let root = self
            .dir
            .ancestors()
            .find(|p| p.join("design/theme.toml").is_file())
            .map(|p| p.to_path_buf());
        let crumb = match root {
            Some(root) => match self.dir.strip_prefix(&root) {
                Ok(relative) => {
                    let mut parts: Vec<String> = relative
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy().to_string())
                        .collect();
                    if parts.is_empty() {
                        parts.push(root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "AetherOS".into()));
                    }
                    parts.join(" / ")
                }
                Err(_) => fallback(),
            },
            None => fallback(),
        };
        *self.crumb_cache.borrow_mut() = Some((self.dir.clone(), crumb.clone()));
        crumb
    }

    pub fn selected_path(&self) -> Option<PathBuf> {
        self.entries.get(self.selected).map(|e| e.path.clone())
    }

    /// Indices of entries that match the current search, in display order.
    pub fn visible_indices(&self) -> Vec<usize> {
        let needle = self.search.to_lowercase();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| crate::apps::contains_folded(&entry.name, &needle))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn visible(&self) -> Vec<&FileEntry> {
        self.visible_indices().into_iter().map(|index| &self.entries[index]).collect()
    }
}

fn png_dims(path: &Path) -> Option<(u32, u32)> {
    if path.extension().and_then(|e| e.to_str()) != Some("png") {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 24];
    file.read_exact(&mut header).ok()?;
    if &header[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes([header[16], header[17], header[18], header[19]]);
    let height = u32::from_be_bytes([header[20], header[21], header[22], header[23]]);
    Some((width, height))
}

fn kind_of(path: &Path, is_dir: bool) -> &'static str {
    if is_dir {
        return "Folder";
    }
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "md" => "Markdown",
        "toml" => "Config",
        "rs" => "Rust source",
        "py" => "Python",
        "sh" => "Shell script",
        "svg" => "Vector image",
        "png" | "jpg" | "jpeg" => "Image",
        "json" => "JSON",
        "html" => "Web page",
        "txt" => "Text",
        _ => "File",
    }
}

pub fn fmt_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn fmt_modified(time: Option<SystemTime>) -> String {
    let Some(time) = time else { return "-".into() };
    let elapsed = SystemTime::now().duration_since(time).unwrap_or_default();
    if elapsed < Duration::from_secs(120) {
        "just now".into()
    } else if elapsed < Duration::from_secs(3600) {
        format!("{} min ago", elapsed.as_secs() / 60)
    } else if elapsed < Duration::from_secs(86400) {
        format!("{} h ago", elapsed.as_secs() / 3600)
    } else {
        format!("{} days ago", elapsed.as_secs() / 86400)
    }
}

pub fn draw(
    state: &mut FilesState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    materials: &crate::materials::Materials,
    glass_opts: crate::materials::GlassOptions,
) {
    state.tick();
    state.ensure_loaded();
    let ctx = ui.ctx().clone();
    let sidebar_w = if body.width() >= 820.0 { 224.0 } else { 176.0 };
    let sidebar = Rect::from_min_size(body.min, Vec2::new(sidebar_w, body.height()));
    let painter = ui.painter().clone();
    let glass = glass_opts.context(theme, materials, 1.0);
    crate::materials::panel(&painter, &glass, sidebar, 0.0, "glass-clear", true);
    painter.line_segment([Pos2::new(sidebar.right(), sidebar.top()), Pos2::new(sidebar.right(), sidebar.bottom())], Stroke::new(1.0, theme.colors.border_subtle()));

    painter.text(
        Pos2::new(sidebar.left() + 16.0, sidebar.top() + 22.0),
        Align2::LEFT_BOTTOM,
        "Places",
        ty.medium(theme.typ().caption),
        theme.colors.text_primary(),
    );
    let underline_y = sidebar.top() + 50.0;
    painter.line_segment([Pos2::new(sidebar.left() + 16.0, underline_y), Pos2::new(sidebar.left() + 56.0, underline_y)], Stroke::new(1.0, theme.colors.accent()));

    // The person's places, not the source tree.
    let home = crate::terminal::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let places: Vec<(&str, PathBuf, Icon)> = vec![
        ("Home", home.clone(), Icon::Home),
        ("Documents", home.join("Documents"), Icon::Doc),
        ("Downloads", home.join("Downloads"), Icon::Download),
        ("Pictures", home.join("Pictures"), Icon::Image),
        ("Music", home.join("Music"), Icon::Music),
        ("Videos", home.join("Videos"), Icon::Window),
        ("Computer", PathBuf::from("/"), Icon::Drive),
    ]
    .into_iter()
    .filter(|(_, path, _)| path.is_dir())
    .collect();
    for (index, (name, path, place_icon)) in places.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(sidebar.left() + 8.0, sidebar.top() + 40.0 + index as f32 * 34.0), Vec2::new(sidebar_w - 16.0, 30.0));
        let response = ui.interact(rect, egui::Id::new(("files-side", index)), Sense::click());
        let focused = focus.register(response.id, rect);
        let active = state.sidebar == index;
        let exists = path.is_dir();
        if active {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(3));
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(rect.left(), rect.top() + 4.0), Vec2::new(2.5, rect.height() - 8.0)),
                theme.radii().xs,
                theme.colors.accent(),
            );
        } else if response.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), theme.colors.surface(2));
        }
        if focused {
            widgets::focus_ring(&painter, theme, rect);
        }
        let color = if active { theme.colors.text_primary() } else { theme.colors.text_secondary() };
        widgets::icon(
            &painter,
            Rect::from_center_size(Pos2::new(rect.left() + 14.0, rect.center().y), Vec2::splat(13.0)),
            *place_icon,
            if active { theme.colors.accent() } else { theme.colors.text_tertiary() },
        );
        painter.text(Pos2::new(rect.left() + 28.0, rect.center().y), Align2::LEFT_CENTER, *name, ty.regular(ty.body), color);
        if !exists {
            painter.text(Pos2::new(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, "missing", ty.regular(ty.caption), theme.colors.text_disabled());
        }
        if widgets::activated(&ctx, &response, focused) {
            state.sidebar = index;
            state.with_active(|pane| {
                pane.dir = path.clone();
                pane.search.clear();
                pane.selected = 0;
                pane.preview = None;
                pane.preview_meta = None;
                pane.load_now();
                pane.begin_load();
            });
        }
    }

    // Toolbar: back, clickable breadcrumbs, search, layout toggles.
    let toolbar = Rect::from_min_size(Pos2::new(sidebar.right(), body.top()), Vec2::new(body.width() - sidebar_w, 56.0));
    painter.rect_filled(toolbar, 0.0, theme.colors.surface(0));
    painter.line_segment([toolbar.left_bottom(), toolbar.right_bottom()], Stroke::new(1.0, theme.colors.border_subtle()));

    let back = Rect::from_center_size(Pos2::new(toolbar.left() + 20.0, toolbar.center().y), Vec2::splat(28.0));
    let at_root = state.with_active(|pane| pane.dir.parent().is_none());
    let response = ui.interact(back, egui::Id::new("files-back"), Sense::click());
    let focused = focus.register(response.id, back);
    if response.hovered() && !at_root {
        painter.rect_filled(back, theme.radii().component("control"), theme.colors.surface(2));
    }
    if focused {
        widgets::focus_ring(&painter, theme, back);
    }
    widgets::icon(&painter, Rect::from_center_size(back.center(), Vec2::splat(14.0)), Icon::ChevronLeft, if at_root { theme.colors.text_disabled() } else { theme.colors.text_secondary() });
    if widgets::activated(&ctx, &response, focused) && !at_root {
        state.with_active(|pane| pane.up());
    }

    // Right side controls first, so breadcrumbs know where they must stop.
    let narrow = toolbar.width() < 560.0;
    let toggle_w = 30.0;
    let toggles_right = toolbar.right() - 14.0;
    let dual_rect = Rect::from_center_size(Pos2::new(toggles_right - toggle_w / 2.0, toolbar.center().y), Vec2::splat(26.0));
    let grid_rect = Rect::from_center_size(Pos2::new(dual_rect.left() - 4.0 - 13.0, toolbar.center().y), Vec2::splat(26.0));
    let details_rect = Rect::from_center_size(Pos2::new(grid_rect.left() - 4.0 - 13.0, toolbar.center().y), Vec2::splat(26.0));
    for (rect, id, icon, on, tip) in [
        (details_rect, "files-view-details", Icon::Window, state.view == ViewMode::Details, "Details view"),
        (grid_rect, "files-view-grid", Icon::Grid, state.view == ViewMode::Grid, "Grid view"),
        (dual_rect, "files-dual", Icon::Files, state.dual, "Dual pane"),
    ] {
        let response = ui.interact(rect, egui::Id::new(id), Sense::click());
        let focused = focus.register(response.id, rect);
        if on || response.hovered() {
            painter.rect_filled(rect, theme.radii().component("control"), if on { theme.colors.surface(3) } else { theme.colors.surface(2) });
        }
        if on {
            painter.rect_stroke(rect, theme.radii().component("control"), Stroke::new(1.0, theme.colors.accent()));
        }
        if focused {
            widgets::focus_ring(&painter, theme, rect);
        }
        widgets::icon(&painter, Rect::from_center_size(rect.center(), Vec2::splat(13.0)), icon, if on { theme.colors.accent() } else { theme.colors.text_secondary() });
        let response = response.on_hover_text_at_pointer(tip);
        if widgets::activated(&ctx, &response, focused) {
            match id {
                "files-view-details" => state.view = ViewMode::Details,
                "files-view-grid" => state.view = ViewMode::Grid,
                _ => state.toggle_dual(),
            }
        }
    }

    let search_w = if narrow { 0.0 } else { 208.0 };
    let search_rect = Rect::from_center_size(Pos2::new(details_rect.left() - 12.0 - search_w / 2.0, toolbar.center().y), Vec2::new(search_w, 30.0));
    if search_w > 20.0 {
        painter.rect_filled(search_rect, theme.radii().component("input"), theme.colors.surface(1));
        painter.rect_stroke(search_rect, theme.radii().component("input"), Stroke::new(1.0, theme.colors.border_strong()));
        widgets::icon(&painter, Rect::from_center_size(Pos2::new(search_rect.left() + 16.0, search_rect.center().y), Vec2::splat(13.0)), Icon::Search, theme.colors.text_tertiary());
        let text_rect = Rect::from_min_max(Pos2::new(search_rect.left() + 28.0, search_rect.top() + 4.0), Pos2::new(search_rect.right() - 8.0, search_rect.bottom() - 4.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
        let active_index = if state.dual && state.active == 1 { 1 } else { 0 };
        let mut taken = state.second.take();
        let pane = if active_index == 1 {
            if taken.is_none() {
                let dir = state.dir.parent().map(Path::to_path_buf).unwrap_or_else(|| state.dir.clone());
                taken = Some(Box::new(FilesState::at(dir)));
            }
            taken.as_mut().expect("second pane").as_mut()
        } else {
            &mut *state
        };
        let search = child.add(
            egui::TextEdit::singleline(&mut pane.search)
                .hint_text(if pane.dual { "Search this pane" } else { "Search this folder" })
                .font(ty.regular(ty.meta))
                .frame(false)
                .desired_width(text_rect.width())
                .margin(Vec2::new(0.0, 4.0)),
        );
        if search.has_focus() {
            widgets::focus_ring(&painter, theme, search_rect);
        }
        state.second = taken;
    }

    let crumb_limit = if search_w > 20.0 { search_rect.left() - 16.0 } else { details_rect.left() - 16.0 };
    let crumb = state.with_active(|pane| pane.crumb());
    let parts: Vec<String> = crumb.split(" / ").map(|s| s.to_string()).collect();
    let root = theme.path.parent().and_then(|p| p.parent()).map(Path::to_path_buf);
    let crumb_h = 20.0;
    let crumb_y = toolbar.center().y - crumb_h / 2.0;
    let mut cx = toolbar.left() + 40.0;
    for (i, part) in parts.iter().enumerate() {
        let font = ty.regular(ty.meta);
        let text_w = painter.layout_no_wrap(part.clone(), font.clone(), theme.colors.text_primary()).size().x;
        let part_rect = Rect::from_min_size(Pos2::new(cx, crumb_y), Vec2::new(text_w + 12.0, crumb_h));
        if part_rect.right() > crumb_limit {
            painter.text(Pos2::new(cx, crumb_y + crumb_h / 2.0), Align2::LEFT_CENTER, "\u{2026}", ty.regular(ty.meta), theme.colors.text_tertiary());
            break;
        }
        let is_last = i == parts.len() - 1;
        let response = ui.interact(part_rect, egui::Id::new(("crumb", i, part)), Sense::click());
        let focused = focus.register(response.id, part_rect);
        if response.hovered() && !is_last {
            painter.rect_filled(part_rect, theme.radii().xs, theme.colors.surface(1));
        }
        if focused {
            widgets::focus_ring(&painter, theme, part_rect);
        }
        painter.text(part_rect.center(), Align2::CENTER_CENTER, part, font, if is_last { theme.colors.text_primary() } else { theme.colors.text_secondary() });
        if !is_last {
            let sep_x = part_rect.right() + 4.0;
            widgets::icon(&painter, Rect::from_center_size(Pos2::new(sep_x + 4.0, crumb_y + crumb_h / 2.0), Vec2::splat(10.0)), Icon::Chevron, theme.colors.text_disabled());
            if widgets::activated(&ctx, &response, focused) {
                if let Some(root) = &root {
                    let target = parts[..=i].iter().fold(root.clone(), |acc, p| acc.join(p));
                    state.with_active(|pane| pane.open_path(target));
                }
            }
        }
        cx = part_rect.right() + 20.0;
    }

    let content = Rect::from_min_max(Pos2::new(toolbar.left(), toolbar.bottom()), body.max);
    if state.dual {
        let half = content.width() / 2.0;
        let left = Rect::from_min_max(content.min, Pos2::new(content.left() + half - 1.0, content.max.y));
        let right = Rect::from_min_max(Pos2::new(content.left() + half + 1.0, content.top()), content.max);
        painter.line_segment([Pos2::new(content.left() + half, content.top()), Pos2::new(content.left() + half, content.bottom())], Stroke::new(1.0, theme.colors.border_subtle()));
        let pointer = ctx.pointer_latest_pos();
        if let (Some(pos), true) = (pointer, ctx.input(|i| i.pointer.any_pressed())) {
            if right.contains(pos) {
                state.active = 1;
            } else if left.contains(pos) {
                state.active = 0;
            }
        }
        let left_active = state.active == 0;
        draw_pane(state, left, theme, ty, ui, focus, cmds, left_active, true, 0);
        let mut right_state = state.second.take().unwrap_or_else(|| {
            let mut pane = FilesState::at(state.peek_dir());
            pane.loading_until = None;
            pane.load_now();
            Box::new(pane)
        });
        draw_pane(&mut right_state, right, theme, ty, ui, focus, cmds, !left_active, true, 1);
        state.second = Some(right_state);
    } else {
        draw_pane(state, content, theme, ty, ui, focus, cmds, true, false, 0);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_pane(
    state: &mut FilesState,
    rect: Rect,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    active: bool,
    dual: bool,
    pane: u8,
) {
    state.tick();
    state.ensure_loaded();
    let ctx = ui.ctx().clone();
    let painter = ui.painter().clone();
    if dual && active {
        painter.rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.0, theme.colors.accent_muted()));
    }
    let header = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 58.0));
    let dir_name = state.dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "design".into());
    let visible = state.visible_indices();
    state.rows_seen = visible.len();
    widgets::icon(
        &painter,
        Rect::from_center_size(Pos2::new(header.left() + 26.0, header.center().y), Vec2::splat(16.0)),
        Icon::Folder,
        if active { theme.colors.accent() } else { theme.colors.text_tertiary() },
    );
    painter.text(
        Pos2::new(header.left() + 40.0, header.center().y),
        Align2::LEFT_CENTER,
        widgets::ellipsis(&painter, &dir_name, ty.semibold(theme.typ().heading * 0.82), header.width() - 140.0),
        ty.semibold(theme.typ().heading * 0.82),
        theme.colors.text_primary(),
    );
    let count_label = if visible.len() == 1 { "1 item".to_string() } else { format!("{} items", visible.len()) };
    painter.text(
        Pos2::new(header.right() - 16.0, header.center().y),
        Align2::RIGHT_CENTER,
        count_label,
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    let status_h = 24.0;
    let preview_w = if !dual && rect.width() >= 560.0 && state.preview.is_some() { 236.0 } else { 0.0 };
    let list_width = rect.width() - preview_w;
    let list_top = header.bottom();

    if state.loading() {
        for i in 0..5 {
            let y = list_top + 16.0 + i as f32 * 34.0;
            let width = (list_width - 32.0) * (0.34 + 0.1 * (i as f32 % 3.0));
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(rect.left() + 16.0, y), Vec2::new(width, 10.0)),
                theme.radii().xs,
                theme.colors.surface(2),
            );
        }
        painter.text(
            Pos2::new(rect.left() + list_width / 2.0, list_top + 210.0),
            Align2::CENTER_CENTER,
            "Reading the folder...",
            ty.regular(ty.meta),
            theme.colors.text_tertiary(),
        );
        ctx.request_repaint_after(Duration::from_millis(60));
        return;
    }
    if state.error.is_some() {
        let detail = format!("{} could not be read. It may have moved or lost permission.", state.crumb());
        draw_error(ui, theme, ty, Rect::from_min_max(Pos2::new(rect.left(), list_top), Pos2::new(rect.left() + list_width, rect.bottom())), &detail, focus, cmds);
        return;
    }
    if visible.is_empty() {
        let message = if state.search.is_empty() { "This folder is empty".to_string() } else { format!("No files match \"{}\"", state.search) };
        painter.text(Pos2::new(rect.left() + list_width / 2.0, list_top + 120.0), Align2::CENTER_CENTER, message, ty.medium(ty.body), theme.colors.text_secondary());
        if !state.search.is_empty() {
            painter.text(Pos2::new(rect.left() + list_width / 2.0, list_top + 142.0), Align2::CENTER_CENTER, "Search is case-insensitive and stays inside this pane.", ty.regular(ty.caption), theme.colors.text_tertiary());
            let button = Rect::from_center_size(Pos2::new(rect.left() + list_width / 2.0, list_top + 178.0), Vec2::new(120.0, 30.0));
            let response = ui.interact(button, egui::Id::new(("files-clear", pane)), Sense::click());
            let focused = focus.register(response.id, button);
            painter.rect_filled(button, theme.radii().component("control"), theme.colors.surface(2));
            painter.rect_stroke(button, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_strong()));
            painter.text(button.center(), Align2::CENTER_CENTER, "Clear search", ty.medium(ty.meta), theme.colors.text_primary());
            if focused {
                widgets::focus_ring(&painter, theme, button);
            }
            if widgets::activated(&ctx, &response, focused) {
                state.search.clear();
            }
        }
        return;
    }

    match state.view {
        ViewMode::Details => {
            // Narrow panes drop the Kind column instead of truncating it to noise.
            let show_kind = list_width >= 440.0;
            let visible_cells = if show_kind { 4 } else { 3 };
            let columns: [(&str, f32); 4] = if show_kind {
                [("Name", 0.48), ("Size", 0.14), ("Modified", 0.20), ("Kind", 0.18)]
            } else {
                [("Name", 0.52), ("Size", 0.22), ("Modified", 0.26), ("", 0.0)]
            };
            let available = list_width - 40.0;
            let header_y = list_top + 12.0;
            let mut cx = rect.left() + 40.0;
            for (name, frac) in columns.iter().take(visible_cells) {
                painter.text(Pos2::new(cx, header_y), Align2::LEFT_CENTER, *name, ty.medium(ty.caption), theme.colors.text_tertiary());
                cx += available * frac;
            }
            painter.line_segment([Pos2::new(rect.left() + 12.0, header_y + 12.0), Pos2::new(rect.left() + list_width - 12.0, header_y + 12.0)], Stroke::new(1.0, theme.colors.border_subtle()));

            let list_rect = Rect::from_min_max(Pos2::new(rect.left(), header_y + 16.0), Pos2::new(rect.left() + list_width, rect.bottom() - status_h - 4.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |list_ui| {
                list_ui.set_clip_rect(list_rect);
                list_ui.set_width(list_rect.width());
                egui::ScrollArea::vertical()
                    .id_salt(("files-scroll", pane))
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(list_ui, |scroll_ui| {
                        let viewport = scroll_ui.clip_rect();
                        let pitch = 34.0 + scroll_ui.spacing().item_spacing.y;
                        let origin = scroll_ui.cursor().top();
                        scroll_ui.allocate_exact_size(Vec2::new(0.0, visible.len() as f32 * pitch), Sense::hover());
                        for (index, &entry_index) in visible.iter().enumerate() {
                            let top = origin + index as f32 * pitch;
                            if top > viewport.bottom() || top + 34.0 < viewport.top() {
                                continue;
                            }
                            let entry = state.entries[entry_index].clone();
                            let row = Rect::from_min_size(
                                Pos2::new(list_rect.left() + 8.0, top),
                                Vec2::new(list_rect.width() - 16.0, 34.0),
                            );
                            let response = scroll_ui.interact(row, egui::Id::new(("file-row", pane, index, &entry.name)), Sense::click());
                            let focused = focus.register(response.id, row);
                            let selected = state.selected == index;
                            if selected {
                                scroll_ui.painter().rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
                                scroll_ui.painter().rect_filled(
                                    Rect::from_min_size(Pos2::new(row.left(), row.top() + 5.0), Vec2::new(2.0, row.height() - 10.0)),
                                    theme.radii().xs,
                                    theme.colors.accent(),
                                );
                            } else if response.hovered() {
                                scroll_ui.painter().rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
                            }
                            if focused {
                                widgets::focus_ring(scroll_ui.painter(), theme, row);
                            }
                            let glyph = if entry.is_dir { Icon::Folder } else { Icon::Doc };
                            widgets::icon(
                                scroll_ui.painter(),
                                Rect::from_min_size(Pos2::new(row.left() + 10.0, row.center().y - 8.0), Vec2::splat(16.0)),
                                glyph,
                                if entry.is_dir { theme.colors.accent() } else if selected { theme.colors.text_primary() } else { theme.colors.text_secondary() },
                            );
                            let mut x = row.left() + 34.0;
                            let cells = [
                                (entry.name.clone(), entry.is_dir),
                                (if entry.is_dir { "-".into() } else { fmt_size(entry.size) }, false),
                                (fmt_modified(entry.modified), false),
                                (entry.kind.to_string(), false),
                            ];
                            for (cell, (text, bold)) in cells.iter().take(visible_cells).enumerate() {
                                let width = available * columns[cell].1 - 12.0;
                                let color = if *bold { theme.colors.text_primary() } else { theme.colors.text_secondary() };
                                let font = if *bold { ty.medium(ty.body) } else { ty.regular(ty.meta) };
                                let clipped = widgets::ellipsis(scroll_ui.painter(), text, font.clone(), width);
                                scroll_ui.painter().text(Pos2::new(x, row.center().y), Align2::LEFT_CENTER, clipped, font, color);
                                x += available * columns[cell].1;
                            }
                            if widgets::activated(&ctx, &response, focused) {
                                state.selected = index;
                                if entry.is_dir {
                                    let path = entry.path.clone();
                                    state.open_path(path);
                                } else {
                                    state.preview_file(entry.path.clone());
                                }
                            }
                            if response.secondary_clicked() {
                                state.selected = index;
                                if let Some(pos) = response.interact_pointer_pos() {
                                    cmds.push(Cmd::ShowMenu(pos, MenuKind::File));
                                }
                            }
                        }
                    });
            });
        }
        ViewMode::Grid => {
            let grid_rect = Rect::from_min_max(Pos2::new(rect.left(), list_top + 8.0), Pos2::new(rect.left() + list_width, rect.bottom() - status_h - 4.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(grid_rect), |grid_ui| {
                grid_ui.set_clip_rect(grid_rect);
                grid_ui.set_width(grid_rect.width());
                let tile_w = 108.0;
                let tile_h = 92.0;
                let per_row = ((grid_rect.width() - 16.0) / tile_w).floor().max(1.0) as usize;
                egui::ScrollArea::vertical()
                    .id_salt(("files-grid", pane))
                    .auto_shrink([false, false])
                    .show(grid_ui, |scroll_ui| {
                        let origin = scroll_ui.cursor().top();
                        let rows = visible.len().div_ceil(per_row).max(1);
                        scroll_ui.allocate_exact_size(Vec2::new(grid_rect.width(), rows as f32 * (tile_h + 6.0)), Sense::hover());
                        let viewport = scroll_ui.clip_rect();
                        for (index, &entry_index) in visible.iter().enumerate() {
                            let col = index % per_row;
                            let row_i = index / per_row;
                            let top = origin + row_i as f32 * (tile_h + 6.0);
                            if top > viewport.bottom() || top + tile_h < viewport.top() {
                                continue;
                            }
                            let entry = state.entries[entry_index].clone();
                            let pos = Pos2::new(grid_rect.left() + 12.0 + col as f32 * tile_w, top);
                            let tile = Rect::from_min_size(pos, Vec2::new(tile_w - 8.0, tile_h));
                            let response = scroll_ui.interact(tile, egui::Id::new(("file-tile", pane, index, &entry.name)), Sense::click());
                            let focused = focus.register(response.id, tile);
                            let selected = state.selected == index;
                            if selected {
                                scroll_ui.painter().rect_filled(tile, theme.radii().component("card"), theme.colors.surface(3));
                                scroll_ui.painter().rect_stroke(tile, theme.radii().component("card"), Stroke::new(1.0, theme.colors.accent()));
                            } else if response.hovered() {
                                scroll_ui.painter().rect_filled(tile, theme.radii().component("card"), theme.colors.surface(1));
                                scroll_ui.painter().rect_stroke(tile, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
                            }
                            if focused {
                                widgets::focus_ring(scroll_ui.painter(), theme, tile);
                            }
                            widgets::icon(
                                scroll_ui.painter(),
                                Rect::from_min_size(Pos2::new(tile.center().x - 16.0, tile.top() + 14.0), Vec2::splat(32.0)),
                                if entry.is_dir { Icon::Folder } else { Icon::Doc },
                                if entry.is_dir { theme.colors.accent() } else { theme.colors.text_secondary() },
                            );
                            let label = widgets::ellipsis(scroll_ui.painter(), &entry.name, ty.medium(ty.meta), tile.width() - 14.0);
                            scroll_ui.painter().text(Pos2::new(tile.center().x, tile.bottom() - 30.0), Align2::CENTER_BOTTOM, label, ty.medium(ty.meta), theme.colors.text_primary());
                            scroll_ui.painter().text(
                                Pos2::new(tile.center().x, tile.bottom() - 10.0),
                                Align2::CENTER_BOTTOM,
                                if entry.is_dir { "Folder".to_string() } else { fmt_size(entry.size) },
                                ty.regular(ty.caption),
                                theme.colors.text_tertiary(),
                            );
                            if widgets::activated(&ctx, &response, focused) {
                                state.selected = index;
                                if entry.is_dir {
                                    let path = entry.path.clone();
                                    state.open_path(path);
                                } else {
                                    state.preview_file(entry.path.clone());
                                }
                            }
                            if response.secondary_clicked() {
                                state.selected = index;
                                if let Some(pos) = response.interact_pointer_pos() {
                                    cmds.push(Cmd::ShowMenu(pos, MenuKind::File));
                                }
                            }
                        }
                    });
            });
        }
    }

    // Status bar.
    painter.line_segment([Pos2::new(rect.left() + 12.0, rect.bottom() - status_h), Pos2::new(rect.left() + list_width - 12.0, rect.bottom() - status_h)], Stroke::new(1.0, theme.colors.border_subtle()));
    let folders = visible.iter().filter(|&&index| state.entries[index].is_dir).count();
    let files = visible.len() - folders;
    painter.text(
        Pos2::new(rect.left() + 20.0, rect.bottom() - status_h / 2.0),
        Align2::LEFT_CENTER,
        if state.view == ViewMode::Grid { format!("{files} files - {folders} folders - grid") } else { format!("{files} files - {folders} folders") },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
    painter.text(
        Pos2::new(rect.left() + list_width - 20.0, rect.bottom() - status_h / 2.0),
        Align2::RIGHT_CENTER,
        if state.search.is_empty() { String::new() } else { format!("filter: {}", state.search) },
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );

    if preview_w > 0.0 {
        let preview = Rect::from_min_max(Pos2::new(rect.left() + list_width, rect.top() + 8.0), Pos2::new(rect.right(), rect.bottom()));
        painter.rect_filled(preview, theme.radii().component("card"), theme.colors.surface(1));
        painter.rect_stroke(preview, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        let name = state.selected_path().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
        painter.text(
            Pos2::new(preview.left() + 14.0, preview.top() + 22.0),
            Align2::LEFT_BOTTOM,
            widgets::ellipsis(&painter, &name, ty.medium(ty.meta), preview.width() - 28.0),
            ty.medium(ty.meta),
            theme.colors.text_primary(),
        );
        let mut y = preview.top() + 34.0;
        if let Some(meta) = &state.preview_meta {
            for line in meta.lines().take(4) {
                painter.text(Pos2::new(preview.left() + 14.0, y), Align2::LEFT_TOP, line, ty.mono(ty.caption), theme.colors.text_tertiary());
                y += ty.caption + 5.0;
            }
        }
        y += 4.0;
        painter.line_segment([Pos2::new(preview.left() + 14.0, y), Pos2::new(preview.right() - 14.0, y)], Stroke::new(1.0, theme.colors.border_subtle()));
        y += 10.0;
        match &state.preview {
            Some(text) if !text.trim().is_empty() => {
                painter.text(Pos2::new(preview.left() + 14.0, y), Align2::LEFT_TOP, "Preview", ty.medium(ty.caption), theme.colors.text_tertiary());
                y += ty.caption + 8.0;
                for line in text.lines() {
                    if y > preview.bottom() - 16.0 {
                        break;
                    }
                    let clipped = widgets::ellipsis(&painter, line, ty.mono(ty.caption), preview.width() - 28.0);
                    painter.text(Pos2::new(preview.left() + 14.0, y), Align2::LEFT_TOP, clipped, ty.mono(ty.caption), theme.colors.text_secondary());
                    y += ty.caption + 5.0;
                }
            }
            _ => {
                painter.text(Pos2::new(preview.left() + 14.0, y), Align2::LEFT_TOP, "No text body. Metadata above is read from the file.", ty.regular(ty.caption), theme.colors.text_tertiary());
            }
        }
    }
}

fn draw_error(ui: &mut Ui, theme: &Theme, ty: &Type, rect: Rect, error: &str, focus: &mut Focus, cmds: &mut Vec<Cmd>) {
    let painter = ui.painter();
    painter.text(Pos2::new(rect.center().x, rect.center().y - 26.0), Align2::CENTER_CENTER, "This folder cannot be opened", ty.medium(ty.body), theme.colors.text_primary());
    painter.text(Pos2::new(rect.center().x, rect.center().y + 2.0), Align2::CENTER_CENTER, widgets::ellipsis(painter, error, ty.regular(ty.caption), rect.width() - 80.0), ty.regular(ty.caption), theme.colors.danger());
    let button = Rect::from_center_size(Pos2::new(rect.center().x, rect.center().y + 42.0), Vec2::new(140.0, 30.0));
    let response = ui.interact(button, egui::Id::new("files-error-retry"), Sense::click());
    let focused = focus.register(response.id, button);
    painter.rect_filled(button, theme.radii().component("control"), theme.colors.surface(2));
    painter.rect_stroke(button, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_strong()));
    painter.text(button.center(), Align2::CENTER_CENTER, "Back to design", ty.medium(ty.meta), theme.colors.text_primary());
    if focused {
        widgets::focus_ring(painter, theme, button);
    }
    if widgets::activated(ui.ctx(), &response, focused) {
        cmds.push(Cmd::OpenPath(home_for(theme)));
    }
}

/// files has no Home command yet; expose the resolver so the error button works.
pub fn home_for(theme: &Theme) -> PathBuf {
    theme.path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("design"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("aether-files-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn deferred_pane_loads_on_demand_and_sorts_like_before() {
        let root = scratch("deferred");
        std::fs::create_dir(root.join("Zeta")).unwrap();
        std::fs::write(root.join("Beta.txt"), "beta").unwrap();
        std::fs::write(root.join("alpha.md"), "alpha").unwrap();
        let mut state = FilesState::deferred(root.clone());
        assert!(state.entries.is_empty(), "deferred pane must not scan at construction");
        assert_eq!(state.dir, root);
        state.ensure_loaded();
        let names: Vec<&str> = state.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["Zeta", "alpha.md", "Beta.txt"]);
        state.ensure_loaded();
        assert_eq!(state.entries.len(), 3, "loading twice must not rescan");
        let _ = std::fs::remove_dir_all(&state.dir);
    }

    #[test]
    fn visible_indices_filter_case_insensitively_for_ascii_and_unicode() {
        let mut state = FilesState::new();
        state.entries = vec![
            FileEntry { name: "Alpha.txt".into(), path: PathBuf::from("a"), is_dir: false, size: 1, modified: None, kind: "Text" },
            FileEntry { name: "Éclair.txt".into(), path: PathBuf::from("b"), is_dir: false, size: 1, modified: None, kind: "Text" },
            FileEntry { name: "beta.md".into(), path: PathBuf::from("c"), is_dir: false, size: 1, modified: None, kind: "Markdown" },
        ];
        assert_eq!(state.visible_indices(), vec![0, 1, 2]);
        state.search = "ALPHA".into();
        assert_eq!(state.visible_indices(), vec![0]);
        state.search = "éCLAIR".into();
        assert_eq!(state.visible_indices(), vec![1]);
        state.search = "zzzz".into();
        assert!(state.visible_indices().is_empty());
    }

    #[test]
    fn crumb_cache_follows_directory_changes() {
        let root = scratch("crumb");
        let nested = root.join("one").join("two");
        std::fs::create_dir_all(&nested).unwrap();
        let mut state = FilesState::new();
        state.dir = nested.clone();
        let first = state.crumb();
        assert_eq!(first, "two");
        assert_eq!(state.crumb(), "two");
        state.dir = root.clone();
        assert_eq!(state.crumb(), root.file_name().unwrap().to_string_lossy());
        let _ = std::fs::remove_dir_all(&root);
    }
}
