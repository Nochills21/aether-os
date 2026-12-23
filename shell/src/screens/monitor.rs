//! System Monitor with real metrics from the running machine: CPU, memory,
//! disks, network rates and processes are sampled through sysinfo, never
//! seeded. GPU sensors are reported only when the host exposes one.

use crate::app::Cmd;
use crate::fonts::Type;
use crate::tokens::Theme;
use crate::widgets::{self, Focus, Icon};
use eframe::egui::{self, Align2, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};

pub struct ProcRow {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
    pub is_shell: bool,
}

pub struct MonitorState {
    sys: System,
    disks: Disks,
    nets: Networks,
    last: Instant,
    pub tab: usize,
    pub tab_anim: f32,
    pub cpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disk_used: u64,
    pub disk_total: u64,
    pub disks_info: Vec<(String, u64, u64)>,
    pub procs: Vec<ProcRow>,
    pub selected_proc: usize,
    pub history: VecDeque<f32>,
    pub mem_history: VecDeque<f32>,
    pub disk_history: VecDeque<f32>,
    pub gpu_history: VecDeque<f32>,
    pub rx_history: VecDeque<f32>,
    pub tx_history: VecDeque<f32>,
    pub rx_rate: f32,
    pub tx_rate: f32,
    pub net_names: Vec<String>,
    pub net_up: bool,
    /// True while the first real sample is still being taken. The draw code
    /// shows a skeleton instead of zeroed counters.
    pub loading: bool,
}

impl MonitorState {
    pub fn new() -> Self {
        let sys = System::new();
        let disks = Disks::new_with_refreshed_list();
        let nets = Networks::new_with_refreshed_list();
        let mut state = Self {
            sys,
            disks,
            nets,
            last: Instant::now() - Duration::from_secs(2),
            tab: 0,
            tab_anim: 0.0,
            cpu: 0.0,
            mem_used: 0,
            mem_total: 1,
            disk_used: 0,
            disk_total: 1,
            disks_info: Vec::new(),
            procs: Vec::new(),
            selected_proc: 0,
            history: VecDeque::from(vec![0.0; 59]),
            mem_history: VecDeque::from(vec![0.0; 59]),
            disk_history: VecDeque::from(vec![0.0; 59]),
            gpu_history: VecDeque::new(),
            rx_history: VecDeque::from(vec![0.0; 59]),
            tx_history: VecDeque::from(vec![0.0; 59]),
            rx_rate: 0.0,
            tx_rate: 0.0,
            net_names: Vec::new(),
            net_up: false,
            loading: false,
        };
        // One real sample fills the last history slot so the first frame has
        // measured data. The old warm-up ran ten full process scans with sleeps
        // on every start, even when the Monitor window was never opened.
        state.refresh(true);
        state
    }

    pub fn refresh(&mut self, initial: bool) {
        self.sys.refresh_all();
        self.disks.refresh();
        self.nets.refresh();
        self.cpu = self.sys.global_cpu_usage();
        self.mem_used = self.sys.used_memory();
        self.mem_total = self.sys.total_memory().max(1);
        self.disk_used = self.disks.iter().map(|d| d.total_space() - d.available_space()).sum();
        self.disk_total = self.disks.iter().map(|d| d.total_space()).sum::<u64>().max(1);
        self.disks_info = self
            .disks
            .iter()
            .map(|d| {
                let label = format!(
                    "{} ({})",
                    d.name().to_string_lossy(),
                    d.mount_point().to_string_lossy()
                );
                (label, d.total_space().saturating_sub(d.available_space()), d.total_space().max(1))
            })
            .collect();
        self.history.push_back(self.cpu);
        if self.history.len() > 60 {
            self.history.pop_front();
        }
        let mem_pct = (self.mem_used as f32 / self.mem_total as f32) * 100.0;
        self.mem_history.push_back(mem_pct);
        if self.mem_history.len() > 60 {
            self.mem_history.pop_front();
        }
        let disk_pct = (self.disk_used as f32 / self.disk_total.max(1) as f32) * 100.0;
        self.disk_history.push_back(disk_pct);
        if self.disk_history.len() > 60 {
            self.disk_history.pop_front();
        }
        if let Some(gpu) = gpu_sample() {
            self.gpu_history.push_back(gpu);
            if self.gpu_history.len() > 60 {
                self.gpu_history.pop_front();
            }
        }
        let dt = self.last.elapsed().as_secs_f32().clamp(0.2, 3.0);
        let rx: u64 = self.nets.iter().map(|(_, data)| data.received()).sum();
        let tx: u64 = self.nets.iter().map(|(_, data)| data.transmitted()).sum();
        self.rx_rate = rx as f32 / dt;
        self.tx_rate = tx as f32 / dt;
        for (history, rate) in [(&mut self.rx_history, self.rx_rate), (&mut self.tx_history, self.tx_rate)] {
            history.push_back(rate);
            if history.len() > 60 {
                history.pop_front();
            }
        }
        let mut procs: Vec<ProcRow> = self
            .sys
            .processes()
            .values()
            .map(|p| ProcRow {
                pid: p.pid().as_u32(),
                name: p.name().to_string_lossy().to_string(),
                cpu: p.cpu_usage(),
                memory: p.memory(),
                is_shell: p.name().to_string_lossy().contains("aether-shell"),
            })
            .collect();
        procs.sort_by(|a, b| b.memory.cmp(&a.memory));
        procs.truncate(if initial { 24 } else { 24 });
        self.procs = procs;
        self.selected_proc = self.selected_proc.min(self.procs.len().saturating_sub(1));
        self.update_links();
        self.last = Instant::now();
    }

    /// The cheap part of a sample, for the desktop widget and the panel:
    /// processor, memory, disks and links, without walking every process.
    pub fn refresh_light(&mut self) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.disks.refresh();
        self.nets.refresh();
        self.cpu = self.sys.global_cpu_usage();
        self.mem_used = self.sys.used_memory();
        self.mem_total = self.sys.total_memory().max(1);
        self.disk_used = self.disks.iter().map(|d| d.total_space() - d.available_space()).sum();
        self.disk_total = self.disks.iter().map(|d| d.total_space()).sum::<u64>().max(1);
        self.history.push_back(self.cpu);
        if self.history.len() > 60 {
            self.history.pop_front();
        }
        self.mem_history.push_back((self.mem_used as f32 / self.mem_total.max(1) as f32) * 100.0);
        if self.mem_history.len() > 60 {
            self.mem_history.pop_front();
        }
        self.disk_history.push_back((self.disk_used as f32 / self.disk_total.max(1) as f32) * 100.0);
        if self.disk_history.len() > 60 {
            self.disk_history.pop_front();
        }
        self.update_links();
        self.loading = false;
        self.last = Instant::now();
    }

    /// Network links that are really up. The loopback device is always there
    /// and says nothing about the network, so it is left out; on Linux the
    /// kernel's operstate decides.
    fn update_links(&mut self) {
        self.net_names = self
            .nets
            .iter()
            .map(|(name, _)| name.to_string())
            .filter(|name| name != "lo" && !name.starts_with("Loopback"))
            .filter(|name| match std::fs::read_to_string(format!("/sys/class/net/{name}/operstate")) {
                Ok(state) => state.trim() == "up",
                Err(_) => true,
            })
            .collect();
        self.net_up = !self.net_names.is_empty();
    }

    /// Put the window back into its first-sample state (capture hook).
    pub fn set_loading(&mut self) {
        self.loading = true;
        self.history.clear();
        self.mem_history.clear();
        self.gpu_history.clear();
        self.rx_history.clear();
        self.tx_history.clear();
        self.procs.clear();
    }

    pub fn last_sample(&self) -> Instant {
        self.last
    }

    pub fn tick(&mut self) {
        if self.last.elapsed() > Duration::from_millis(700) {
            self.refresh(false);
        }
    }

    pub fn wants_refresh(&self, now: Instant) -> bool {
        now.duration_since(self.last) > Duration::from_millis(700)
    }

    pub fn network_label(&self) -> String {
        match self.net_names.first() {
            Some(name) => widgets_short(name),
            None => String::new(),
        }
    }

    pub fn network_up(&self) -> bool {
        self.net_up
    }

    /// End the selected process for real. Returns true when the OS accepted the
    /// request. The shell confirms first; this function is only called from the
    /// confirmed dialog action.
    pub fn kill(&mut self, pid: u32) -> bool {
        let killed = self
            .sys
            .processes()
            .values()
            .find(|p| p.pid().as_u32() == pid)
            .map(|p| p.kill())
            .unwrap_or(false);
        if killed {
            self.refresh(true);
        }
        killed
    }

    pub fn proc_name(&self, pid: u32) -> String {
        self.procs
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| format!("process {pid}"))
    }

    pub fn selected_pid(&self) -> Option<u32> {
        self.procs.get(self.selected_proc).map(|p| p.pid)
    }
}

fn widgets_short(name: &str) -> String {
    let cleaned = name.trim_start_matches("\\Device\\NPF_");
    let head: String = cleaned.chars().take(18).collect();
    head
}

impl Default for MonitorState {
    fn default() -> Self {
        Self::new()
    }
}

/// GPU utilization. `None` when this host exposes no GPU sensor; the panel
/// says so instead of drawing a fake zero.
fn gpu_sample() -> Option<f32> {
    gpu_sample_from(std::path::Path::new("/sys/class/drm"))
}

/// Read the AMDGPU busy counter exposed by the kernel. Keep this
/// driver-specific and honest: drivers without a counter return None rather
/// than drawing a synthetic zero. At most the small DRM card directory is
/// scanned; each counter is a tiny sysfs value.
fn gpu_sample_from(root: &std::path::Path) -> Option<f32> {
    let mut cards: Vec<(u32, std::path::PathBuf)> = std::fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            let index = name.strip_prefix("card")?.parse::<u32>().ok()?;
            Some((index, entry.path().join("device/gpu_busy_percent")))
        })
        .collect();
    cards.sort_by_key(|(index, _)| *index);
    for (_, counter) in cards {
        let Ok(raw) = std::fs::read_to_string(counter) else {
            continue;
        };
        let Ok(percent) = raw.trim().parse::<f32>() else {
            continue;
        };
        if percent.is_finite() && (0.0..=100.0).contains(&percent) {
            return Some(percent);
        }
    }
    None
}

fn human_rate(bytes: f32) -> String {
    if bytes < 1024.0 {
        format!("{bytes:.0} B/s")
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB/s", bytes / 1024.0)
    } else {
        format!("{:.1} MB/s", bytes / (1024.0 * 1024.0))
    }
}

fn spark(painter: &egui::Painter, theme: &Theme, rect: Rect, values: &VecDeque<f32>, max: f32) {
    if values.len() < 2 {
        return;
    }
    let n = values.len().max(2) as f32;
    let points: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            Pos2::new(
                rect.left() + rect.width() * (i as f32 / (n - 1.0)),
                rect.bottom() - rect.height() * (value / max).clamp(0.0, 1.0),
            )
        })
        .collect();
    let mut fill = points.clone();
    fill.push(Pos2::new(rect.right(), rect.bottom()));
    fill.push(Pos2::new(rect.left(), rect.bottom()));
    painter.add(Shape::convex_polygon(fill, theme.colors.accent().gamma_multiply(0.12), Stroke::NONE));
    for pair in points.windows(2) {
        painter.line_segment([pair[0], pair[1]], Stroke::new(1.5, theme.colors.accent()));
    }
}

pub fn draw(
    state: &mut MonitorState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    cmds: &mut Vec<Cmd>,
    store_status: &str,
) {
    let painter = ui.painter().clone();
    painter.rect_filled(body, 0.0, theme.colors.surface(0));
    let bar = Rect::from_min_size(body.min, Vec2::new(body.width(), 54.0));
    crate::materials::glass_tokens(&painter, theme, bar, 0.0, "glass-clear", false);
    if state.loading {
        painter.text(Pos2::new(body.left() + 20.0, body.top() + 52.0), Align2::LEFT_BOTTOM, "Reading counters from this host...", ty.regular(ty.meta), theme.colors.text_secondary());
        let inset = 20.0;
        let gap = 12.0;
        let card_w = (body.width() - inset * 2.0 - gap * 2.0) / 3.0;
        for index in 0..3 {
            let card = Rect::from_min_size(Pos2::new(body.left() + inset + index as f32 * (card_w + gap), body.top() + 100.0), Vec2::new(card_w, 72.0));
            crate::materials::glass_tokens(&painter, theme, card, theme.radii().component("card"), "glass-regular", false);
            painter.rect_filled(Rect::from_min_size(Pos2::new(card.left() + 14.0, card.top() + 16.0), Vec2::new(card.width() * 0.4, 8.0)), theme.radii().xs, theme.colors.surface(3));
            painter.rect_filled(Rect::from_min_size(Pos2::new(card.left() + 14.0, card.top() + 36.0), Vec2::new(card.width() * 0.62, 16.0)), theme.radii().xs, theme.colors.surface(3));
        }
        let chart = Rect::from_min_size(Pos2::new(body.left() + inset, body.top() + 188.0), Vec2::new(body.width() - inset * 2.0, 150.0));
        crate::materials::glass_tokens(&painter, theme, chart, theme.radii().component("card"), "glass-regular", false);
        for row in 0..4 {
            let bar = Rect::from_min_size(Pos2::new(chart.left() + 16.0, chart.top() + 24.0 + row as f32 * 30.0), Vec2::new(chart.width() * (0.7 - row as f32 * 0.12), 8.0));
            painter.rect_filled(bar, theme.radii().xs, theme.colors.surface(3));
        }
        for row in 0..4 {
            let bar = Rect::from_min_size(Pos2::new(body.left() + inset, body.top() + 356.0 + row as f32 * 28.0), Vec2::new(body.width() - inset * 2.0, 10.0));
            painter.rect_filled(bar, theme.radii().xs, theme.colors.surface(2));
        }
        return;
    }
    let tabs = ["Overview", "Processes"];
    let mut tx = body.left() + 20.0;
    for (index, label) in tabs.iter().enumerate() {
        let rect = Rect::from_min_size(Pos2::new(tx, body.top() + 16.0), Vec2::new(104.0, 30.0));
        let response = ui.interact(rect, egui::Id::new(("mon-tab", index)), Sense::click());
        let focused = focus.register(response.id, rect);
        let active = state.tab == index;
        painter.text(
            Pos2::new(rect.center().x, rect.center().y),
            Align2::CENTER_CENTER,
            *label,
            ty.medium(ty.meta),
            if active { theme.colors.text_primary() } else { theme.colors.text_secondary() },
        );
        if focused {
            widgets::focus_ring(&painter, theme, rect);
        }
        if widgets::activated(ui.ctx(), &response, focused) && state.tab != index {
            state.tab = index;
        }
        tx += 112.0;
    }
    // Animated underline: it slides between tabs instead of jumping.
    let target = body.left() + 20.0 + state.tab as f32 * 112.0;
    state.tab_anim += (target - state.tab_anim) * 0.3;
    if (target - state.tab_anim).abs() > 0.4 {
        ui.ctx().request_repaint();
    } else {
        state.tab_anim = target;
    }
    painter.line_segment(
        [Pos2::new(state.tab_anim + 12.0, body.top() + 48.0), Pos2::new(state.tab_anim + 92.0, body.top() + 48.0)],
        Stroke::new(2.0, theme.colors.accent()),
    );

    // Store status chip: what the Aether Store is doing right now.
    let store_chip = Rect::from_min_size(Pos2::new(body.left() + 244.0, body.top() + 12.0), Vec2::new(150.0, 24.0));
    painter.rect_filled(store_chip, theme.radii().component("control"), theme.colors.surface(1));
    painter.rect_stroke(store_chip, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_strong()));
    painter.text(
        Pos2::new(store_chip.left() + 8.0, store_chip.center().y),
        Align2::LEFT_CENTER,
        format!("Aether Store: {store_status}"),
        ty.medium(ty.meta),
        theme.colors.text_secondary(),
    );

    let refresh = Rect::from_min_size(Pos2::new(body.right() - 132.0, body.top() + 18.0), Vec2::new(112.0, 30.0));
    let response = ui.interact(refresh, egui::Id::new("mon-refresh"), Sense::click());
    let focused = focus.register(response.id, refresh);
    painter.rect_filled(refresh, theme.radii().component("control"), theme.colors.surface(2));
    painter.rect_stroke(refresh, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_strong()));
    painter.text(refresh.center(), Align2::CENTER_CENTER, "Refresh now", ty.medium(ty.meta), theme.colors.text_primary());
    if focused {
        widgets::focus_ring(&painter, theme, refresh);
    }
    if widgets::activated(ui.ctx(), &response, focused) {
        state.refresh(true);
        cmds.push(Cmd::Toast("Sampled".into()));
    }

    if state.tab == 0 {
        let inset = 20.0;
        let gap = 12.0;
        let card_w = (body.width() - inset * 2.0 - gap * 2.0) / 3.0;
        let cards_y = body.top() + 66.0;
        let mem_pct = state.mem_used as f32 / state.mem_total as f32 * 100.0;
        let gpu = gpu_sample();
        let graphs: [(&str, String, VecDeque<f32>, f32); 3] = [
            ("CPU", format!("{:.0}%", state.cpu), state.history.clone(), 100.0),
            ("Memory", format!("{:.0}%", mem_pct), state.mem_history.clone(), 100.0),
            (
                "GPU",
                match gpu {
                    Some(value) => format!("{value:.0}%"),
                    None => "No sensor".to_string(),
                },
                state.gpu_history.clone(),
                100.0,
            ),
        ];
        for (index, (label, value, history, max)) in graphs.iter().enumerate() {
            let rect = Rect::from_min_size(Pos2::new(body.left() + inset + index as f32 * (card_w + gap), cards_y), Vec2::new(card_w, 96.0));
            crate::materials::glass_tokens(&painter, theme, rect, theme.radii().component("card"), "glass-regular", false);
            painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 20.0), Align2::LEFT_BOTTOM, *label, ty.medium(ty.caption), theme.colors.text_tertiary());
            painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 44.0), Align2::LEFT_BOTTOM, value.clone(), ty.semibold(theme.typ().heading * 0.9), theme.colors.text_primary());
            if index == 2 && gpu.is_none() {
                painter.text(Pos2::new(rect.left() + 14.0, rect.top() + 64.0), Align2::LEFT_BOTTOM, "this host exposes no GPU counter", ty.regular(ty.caption), theme.colors.text_disabled());
            } else {
                let plot = Rect::from_min_max(Pos2::new(rect.left() + 14.0, rect.top() + 54.0), Pos2::new(rect.right() - 14.0, rect.bottom() - 22.0));
                spark(&painter, theme, plot, history, *max);
            }
            let note = match index {
                0 => format!("{} logical cores", num_cpus()),
                1 => format!("{:.1} / {:.1} GB", state.mem_used as f64 / 1e9, state.mem_total as f64 / 1e9),
                _ => "driver dependent".to_string(),
            };
            painter.text(Pos2::new(rect.left() + 14.0, rect.bottom() - 8.0), Align2::LEFT_BOTTOM, note, ty.regular(ty.caption), theme.colors.text_tertiary());
        }

        // Storage and network: two more real readings, side by side.
        let row2 = cards_y + 108.0;
        let storage_w = (body.width() - inset * 2.0 - gap) * 0.56;
        let net_w = body.width() - inset * 2.0 - gap - storage_w;
        let storage = Rect::from_min_size(Pos2::new(body.left() + inset, row2), Vec2::new(storage_w, 104.0));
        crate::materials::glass_tokens(&painter, theme, storage, theme.radii().component("card"), "glass-regular", false);
        painter.rect_stroke(storage, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        widgets::icon(
            &painter,
            Rect::from_center_size(Pos2::new(storage.left() + 18.0, storage.top() + 20.0), Vec2::splat(13.0)),
            Icon::Drive,
            theme.colors.text_tertiary(),
        );
        painter.text(Pos2::new(storage.left() + 30.0, storage.top() + 25.0), Align2::LEFT_BOTTOM, "Storage", ty.medium(ty.caption), theme.colors.text_tertiary());
        painter.text(
            Pos2::new(storage.right() - 14.0, storage.top() + 25.0),
            Align2::RIGHT_BOTTOM,
            format!("{:.0} / {:.0} GB", state.disk_used as f64 / 1e9, state.disk_total as f64 / 1e9),
            ty.mono(ty.caption),
            theme.colors.text_secondary(),
        );
        let mut sy = storage.top() + 44.0;
        for (label, used, total) in state.disks_info.iter().take(2) {
            painter.text(Pos2::new(storage.left() + 14.0, sy), Align2::LEFT_CENTER, widgets::ellipsis(&painter, label, ty.regular(ty.caption), storage.width() - 150.0), ty.regular(ty.caption), theme.colors.text_secondary());
            painter.text(Pos2::new(storage.right() - 14.0, sy), Align2::RIGHT_CENTER, fmt_gb(*used, *total), ty.mono(ty.caption), theme.colors.text_tertiary());
            let track = Rect::from_min_size(Pos2::new(storage.left() + 14.0, sy + 9.0), Vec2::new(storage.width() - 28.0, 3.0));
            painter.rect_filled(track, theme.radii().xs, theme.colors.surface(3));
            painter.rect_filled(Rect::from_min_size(track.min, Vec2::new(track.width() * (*used as f32 / *total as f32).clamp(0.0, 1.0), 3.0)), theme.radii().xs, theme.colors.accent());
            sy += 30.0;
        }

        let net = Rect::from_min_size(Pos2::new(storage.right() + gap, row2), Vec2::new(net_w, 104.0));
        crate::materials::glass_tokens(&painter, theme, net, theme.radii().component("card"), "glass-regular", false);
        painter.rect_stroke(net, theme.radii().component("card"), Stroke::new(1.0, theme.colors.border_subtle()));
        widgets::icon(
            &painter,
            Rect::from_center_size(Pos2::new(net.left() + 18.0, net.top() + 20.0), Vec2::splat(13.0)),
            Icon::Network,
            theme.colors.text_tertiary(),
        );
        painter.text(Pos2::new(net.left() + 30.0, net.top() + 25.0), Align2::LEFT_BOTTOM, "Network", ty.medium(ty.caption), theme.colors.text_tertiary());
        painter.text(
            Pos2::new(net.right() - 14.0, net.top() + 25.0),
            Align2::RIGHT_BOTTOM,
            if state.net_up { state.network_label() } else { "offline".to_string() },
            ty.mono(ty.caption),
            if state.net_up { theme.colors.text_secondary() } else { theme.colors.text_disabled() },
        );
        painter.text(Pos2::new(net.left() + 14.0, net.top() + 48.0), Align2::LEFT_BOTTOM, format!("\u{2193} {}", human_rate(state.rx_rate)), ty.mono(ty.meta), theme.colors.text_primary());
        painter.text(Pos2::new(net.left() + 110.0, net.top() + 48.0), Align2::LEFT_BOTTOM, format!("\u{2191} {}", human_rate(state.tx_rate)), ty.mono(ty.meta), theme.colors.text_secondary());
        let rx_plot = Rect::from_min_max(Pos2::new(net.left() + 14.0, net.top() + 56.0), Pos2::new(net.right() - 14.0, net.bottom() - 12.0));
        let peak = state.rx_history.iter().chain(state.tx_history.iter()).cloned().fold(1.0f32, f32::max);
        spark(&painter, theme, rx_plot, &state.rx_history, peak);

        let table_top = row2 + 124.0;
        let heading = "Top processes by memory";
        painter.text(Pos2::new(body.left() + inset, table_top + 12.0), Align2::LEFT_BOTTOM, heading, ty.medium(theme.typ().window_title), theme.colors.text_primary());
        painter.text(
            Pos2::new(body.right() - inset, table_top + 12.0),
            Align2::RIGHT_BOTTOM,
            format!("{} processes - sampled {:.1}s ago", state.sys.processes().len(), state.last.elapsed().as_secs_f32()),
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
        draw_process_table(state, theme, ty, ui, body, focus, &painter, table_top + 38.0, 6, false, cmds);
    } else {
        draw_process_table(state, theme, ty, ui, body, focus, &painter, body.top() + 112.0, usize::MAX, true, cmds);
    }

    ui.ctx().request_repaint_after(Duration::from_millis(800));
}

fn fmt_gb(used: u64, total: u64) -> String {
    format!("{:.1} / {:.1} GB", used as f64 / 1e9, total as f64 / 1e9)
}

#[allow(clippy::too_many_arguments)]
fn draw_process_table(
    state: &mut MonitorState,
    theme: &Theme,
    ty: &Type,
    ui: &mut Ui,
    body: Rect,
    focus: &mut Focus,
    painter: &egui::Painter,
    top: f32,
    max_rows: usize,
    manage: bool,
    cmds: &mut Vec<Cmd>,
) {
    let columns = [("Process", 0.44f32), ("CPU", 0.14), ("Memory", 0.18), ("PID", 0.10), ("Kind", 0.14)];
    let width = body.width() - 40.0;
    let mut cx = body.left() + 20.0;
    if manage {
        let end = Rect::from_min_size(Pos2::new(body.right() - 132.0, top - 40.0), Vec2::new(112.0, 26.0));
        let enabled = state.selected_pid().is_some();
        let response = ui.interact(end, egui::Id::new("proc-end"), Sense::click());
        let focused = focus.register(response.id, end);
        painter.rect_filled(end, theme.radii().component("control"), if enabled { theme.colors.surface(2) } else { theme.colors.surface(1) });
        painter.rect_stroke(end, theme.radii().component("control"), Stroke::new(1.0, theme.colors.border_strong()));
        painter.text(end.center(), Align2::CENTER_CENTER, "End task", ty.medium(ty.meta), if enabled { theme.colors.text_primary() } else { theme.colors.text_disabled() });
        if focused {
            widgets::focus_ring(painter, theme, end);
        }
        if enabled && widgets::activated(ui.ctx(), &response, focused) {
            if let Some(pid) = state.selected_pid() {
                cmds.push(Cmd::ProcKill(pid));
            }
        }
        painter.text(
            Pos2::new(body.left() + 20.0, top - 27.0),
            Align2::LEFT_BOTTOM,
            "Select a process; ending it asks for confirmation.",
            ty.regular(ty.caption),
            theme.colors.text_tertiary(),
        );
    }
    for (name, frac) in columns {
        painter.text(Pos2::new(cx, top), Align2::LEFT_BOTTOM, name, ty.medium(ty.caption), theme.colors.text_tertiary());
        cx += width * frac;
    }
    painter.line_segment([Pos2::new(body.left() + 12.0, top + 8.0), Pos2::new(body.right() - 12.0, top + 8.0)], Stroke::new(1.0, theme.colors.border_subtle()));

    let list_rect = Rect::from_min_max(Pos2::new(body.left(), top + 10.0), Pos2::new(body.right(), body.bottom() - 26.0));
    let ctx = ui.ctx().clone();
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |list_ui| {
        list_ui.set_clip_rect(list_rect);
        let rows: Vec<usize> = if max_rows == usize::MAX { (0..state.procs.len()).collect() } else { (0..state.procs.len().min(max_rows)).collect() };
        egui::ScrollArea::vertical().id_salt("proc-scroll").auto_shrink([false, false]).show(list_ui, |scroll| {
            for (slot, index) in rows.iter().enumerate() {
                let proc_row = &state.procs[*index];
                let row = Rect::from_min_size(Pos2::new(list_rect.left() + 8.0, scroll.cursor().top()), Vec2::new(list_rect.width() - 16.0, 30.0));
                scroll.allocate_exact_size(Vec2::new(0.0, 30.0), Sense::hover());
                let response = scroll.interact(row, egui::Id::new(("proc", slot)), Sense::click());
                let focused = focus.register(response.id, row);
                let selected = manage && state.selected_proc == *index;
                if selected {
                    scroll.painter().rect_filled(row, theme.radii().component("control"), theme.colors.surface(3));
                    scroll.painter().rect_filled(
                        Rect::from_min_size(Pos2::new(row.left(), row.top() + 5.0), Vec2::new(2.0, row.height() - 10.0)),
                        theme.radii().xs,
                        theme.colors.accent(),
                    );
                } else if proc_row.is_shell {
                    scroll.painter().rect_filled(row, theme.radii().component("control"), theme.colors.selection());
                } else if response.hovered() {
                    scroll.painter().rect_filled(row, theme.radii().component("control"), theme.colors.surface(1));
                }
                if focused {
                    widgets::focus_ring(scroll.painter(), theme, row);
                }
                let cells = [
                    (proc_row.name.clone(), true),
                    (format!("{:.1}%", proc_row.cpu), false),
                    (crate::screens::files::fmt_size(proc_row.memory), false),
                    (proc_row.pid.to_string(), false),
                    (if proc_row.is_shell { "this shell".to_string() } else { "background".to_string() }, false),
                ];
                let mut x = row.left() + 12.0;
                for (cell, (text, primary)) in cells.iter().enumerate() {
                    let max = width * columns[cell].1 - 14.0;
                    let clipped = widgets::ellipsis(scroll.painter(), text, ty.regular(ty.meta), max);
                    scroll.painter().text(
                        Pos2::new(x, row.center().y),
                        Align2::LEFT_CENTER,
                        clipped,
                        if *primary { ty.medium(ty.meta) } else { ty.regular(ty.meta) },
                        if *primary { theme.colors.text_primary() } else { theme.colors.text_secondary() },
                    );
                    x += width * columns[cell].1;
                }
                if manage && widgets::activated(&ctx, &response, focused) {
                    state.selected_proc = *index;
                }
            }
        });
    });

    painter.text(
        Pos2::new(body.left() + 20.0, body.bottom() - 10.0),
        Align2::LEFT_CENTER,
        "Memory is RSS as reported by the OS; the shell's own cost is measured separately.",
        ty.regular(ty.caption),
        theme.colors.text_tertiary(),
    );
}

fn num_cpus() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_realistic_amdgpu_busy_counter_without_inventing_values() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "aether-monitor-gpu-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let counter = root.join("card0/device/gpu_busy_percent");
        std::fs::create_dir_all(counter.parent().unwrap()).unwrap();
        std::fs::write(&counter, "47\\n").unwrap();
        assert_eq!(gpu_sample_from(&root), Some(47.0));
        std::fs::write(&counter, "101\\n").unwrap();
        assert_eq!(gpu_sample_from(&root), None);
        std::fs::write(&counter, "busy\\n").unwrap();
        assert_eq!(gpu_sample_from(&root), None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn unsupported_gpu_driver_reports_no_sample() {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "aether-monitor-gpu-empty-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(gpu_sample_from(&root), None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn startup_takes_one_real_sample_with_full_history_shape() {
        let state = MonitorState::new();
        assert_eq!(state.history.len(), 60);
        assert_eq!(state.mem_history.len(), 60);
        assert_eq!(state.rx_history.len(), 60);
        assert_eq!(state.tx_history.len(), 60);
        assert_eq!(state.history.back().copied(), Some(state.cpu));
        assert!(state.mem_total > 1);
        assert!(state.last_sample().elapsed() < Duration::from_secs(5));
        assert!(!state.loading);
    }
}
