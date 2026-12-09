//! Frame-pacing harness. Drives the real shell through a sustained sequence of
//! glass-surface updates (launcher, Control Center, menus, refocus, Light/Dark)
//! and records per-frame times from the GL paint path in each Aether Flow mode,
//! paced against a 60 Hz budget and unpaced. The numbers come from the binary,
//! not from a model of the binary.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, Rect, Vec2};
use eframe::glow::{self, HasContext};

use crate::app::{Cmd, ShellCore};
use crate::tokens::Theme;
use crate::Args;

const FRAME_BUDGET_MS: f64 = 1000.0 / 60.0;

struct FrameStats {
    work_ms: Vec<f64>,
    interval_ms: Vec<f64>,
}

impl FrameStats {
    fn new() -> Self {
        Self { work_ms: Vec::new(), interval_ms: Vec::new() }
    }
    fn mean(values: &[f64]) -> f64 {
        if values.is_empty() { 0.0 } else { values.iter().sum::<f64>() / values.len() as f64 }
    }
    fn p95(values: &[f64]) -> f64 {
        if values.is_empty() {
            return 0.0;
        }
        let mut sorted = values.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let index = ((sorted.len() as f64 - 1.0) * 0.95).round() as usize;
        sorted[index]
    }
    fn max(values: &[f64]) -> f64 {
        values.iter().cloned().fold(0.0, f64::max)
    }
    fn jank(intervals: &[f64], budget: f64) -> usize {
        intervals.iter().filter(|value| **value > budget).count()
    }
}

struct ModeResult {
    mode: crate::materials::GlassMode,
    paced: bool,
    stats: FrameStats,
    frames: usize,
}

struct PacingApp {
    args: Args,
    theme: Theme,
    gl: Option<Arc<glow::Context>>,
    frames: u64,
    ran: bool,
    target: usize,
    report: Option<PathBuf>,
}

impl eframe::App for PacingApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.frames += 1;
        if self.gl.is_none() {
            self.gl = frame.gl().cloned();
        }
        if self.frames < 2 {
            ctx.request_repaint();
            return;
        }
        if self.ran {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.ran = true;

        let gl = match self.gl.clone() {
            Some(gl) => gl,
            None => {
                eprintln!("pacing: no GL context; cannot measure the paint path");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        };

        let renderer = unsafe { gl.get_parameter_string(glow::RENDERER) };
        let vendor = unsafe { gl.get_parameter_string(glow::VENDOR) };
        let version = unsafe { gl.get_parameter_string(glow::VERSION) };
        let software = {
            let r = renderer.to_ascii_lowercase();
            ["llvmpipe", "softpipe", "swiftshader", "gdi", "software", "warp"]
                .iter()
                .any(|needle| r.contains(needle))
        };
        println!("pacing: renderer={renderer}");
        println!("pacing: vendor={vendor}");
        println!("pacing: version={version}");
        println!("pacing: software_rasterizer={software}");

        let mut results: Vec<ModeResult> = Vec::new();
        for mode in crate::materials::GlassMode::ALL {
            for paced in [false, true] {
                match measure_mode(&gl, &self.args, &self.theme, mode, paced, self.target) {
                    Ok(stats) => {
                        println!(
                            "pacing: mode={} paced={} frames={} mean={:.2}ms p95={:.2}ms max={:.2}ms jank={}",
                            mode.key(),
                            paced,
                            self.target,
                            FrameStats::mean(&stats.interval_ms),
                            FrameStats::p95(&stats.interval_ms),
                            FrameStats::max(&stats.interval_ms),
                            FrameStats::jank(&stats.interval_ms, FRAME_BUDGET_MS * if paced { 1.5 } else { 1.0 }),
                        );
                        results.push(ModeResult { mode, paced, stats, frames: self.target });
                    }
                    Err(error) => eprintln!("pacing failed for {}: {error}", mode.key()),
                }
            }
        }

        if let Some(path) = &self.report {
            if let Err(error) = write_report(path, &renderer, &vendor, &version, software, &results) {
                eprintln!("pacing: cannot write report: {error}");
            } else {
                println!("pacing: wrote {}", path.display());
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

pub fn run(mut args: Args, theme: Theme, frames: u32) -> Result<(), String> {
    let target = frames.max(12) as usize;
    args.screen = crate::Screen::Files;
    args.size = (1280.0, 800.0);
    args.pixels_per_point = 1.0;
    args.state_path = Some(std::env::temp_dir().join(format!(
        "aether-pacing-state-{}.toml",
        std::process::id()
    )));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([360.0, 240.0])
            .with_decorations(false)
            .with_visible(false)
            .with_title("AetherOS frame pacing"),
        ..Default::default()
    };
    let report = args.report.clone();
    eframe::run_native(
        "AetherOS frame pacing",
        options,
        Box::new(move |cc| {
            crate::fonts::install(&cc.egui_ctx, &theme.doc.fonts);
            Ok(Box::new(PacingApp {
                args,
                theme,
                gl: None,
                frames: 0,
                ran: false,
                target,
                report,
            }))
        }),
    )
    .map_err(|error| format!("eframe: {error}"))
}

/// Move the shell through a repeating interaction script. Every block changes a
/// glass surface, so the frame includes real material resolution and painting,
/// not a static screen.
fn script(core: &mut ShellCore, frame: usize) {
    let dock_y = core.args.size.1 - 46.0;
    core.pointer = Pos2::new(430.0 + ((frame * 37) % 300) as f32, dock_y);
    match frame % 120 {
        0 => {
            core.handle(Cmd::OpenLauncher(true));
        }
        12 => {
            core.handle(Cmd::OpenLauncher(false));
            core.handle(Cmd::OpenControl(true));
        }
        24 => {
            core.handle(Cmd::OpenControl(false));
            core.handle(Cmd::ShowMenu(
                Pos2::new(core.args.size.0 - 40.0, 56.0),
                crate::app::MenuKind::Desktop,
            ));
        }
        36 => {
            core.menu = None;
            core.handle(Cmd::OpenLauncher(true));
        }
        48 => {
            core.handle(Cmd::OpenLauncher(false));
            let next = match core.active {
                Some(crate::app::WindowId::Files) => crate::app::WindowId::Settings,
                _ => crate::app::WindowId::Files,
            };
            core.handle(Cmd::Focus(next));
        }
        60 => {
            core.handle(Cmd::OpenControl(true));
        }
        72 => {
            core.handle(Cmd::OpenControl(false));
            core.handle(Cmd::ToggleNightLight);
        }
        84 => {
            core.handle(Cmd::ToggleNightLight);
            let mode = if core.theme.mode == crate::tokens::Mode::Dark {
                crate::tokens::Mode::Light
            } else {
                crate::tokens::Mode::Dark
            };
            core.handle(Cmd::SetMode(mode));
        }
        96 => {
            core.handle(Cmd::OpenLauncher(true));
        }
        108 => {
            core.handle(Cmd::OpenLauncher(false));
        }
        _ => {}
    }
}

struct PaintTarget {
    painter: egui_glow::Painter,
    fbo: glow::Framebuffer,
    texture: glow::Texture,
    width: i32,
    height: i32,
}

impl PaintTarget {
    fn new(gl: &Arc<glow::Context>, size: (f32, f32), ppp: f32) -> Result<Self, String> {
        let (width, height) = ((size.0 * ppp).round() as i32, (size.1 * ppp).round() as i32);
        unsafe {
            let painter = egui_glow::Painter::new(gl.clone(), "", None, false)
                .map_err(|e| format!("gl painter: {e}"))?;
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                width,
                height,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                None,
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(texture), 0);
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return Err("framebuffer incomplete".into());
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Ok(Self { painter, fbo, texture, width, height })
        }
    }
}

fn measure_mode(
    gl: &Arc<glow::Context>,
    args: &Args,
    theme: &Theme,
    mode: crate::materials::GlassMode,
    paced: bool,
    frames: usize,
) -> Result<FrameStats, String> {
    let ctx = egui::Context::default();
    crate::fonts::install(&ctx, &theme.doc.fonts);
    ctx.set_pixels_per_point(1.0);
    let mut shell_args = args.clone();
    shell_args.state_path = Some(std::env::temp_dir().join(format!(
        "aether-pacing-{}-{}-{}.toml",
        std::process::id(),
        mode.key(),
        paced
    )));
    let _ = std::fs::remove_file(shell_args.state_path.as_ref().unwrap());
    let mut core = ShellCore::new(shell_args, theme.clone());
    core.glass_mode = mode;
    core.files.load_now();

    let mut target = PaintTarget::new(gl, (1280.0, 800.0), 1.0)?;
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0)));
    raw.focused = true;
    let mut stats = FrameStats::new();
    // Warm-up compiles shaders, uploads the backdrop and settles allocators so
    // the first measured frame is not the first frame ever drawn.
    let warmup = 20;
    for frame in 0..warmup {
        script(&mut core, frame);
        let mut input = raw.clone();
        input.time = Some(frame as f64 * 0.016);
        input.predicted_dt = 0.016;
        let output = ctx.run(input, |ctx| core.draw(ctx));
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fbo));
            gl.viewport(0, 0, target.width, target.height);
            gl.clear(glow::COLOR_BUFFER_BIT);
            target.painter.paint_and_update_textures(
                [target.width as u32, target.height as u32],
                1.0,
                &primitives,
                &output.textures_delta,
            );
            gl.finish();
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }
    let mut next_start = Instant::now();
    for frame in 0..frames {
        script(&mut core, frame + warmup);
        let mut input = raw.clone();
        input.time = Some(frame as f64 * 0.016);
        input.predicted_dt = 0.016;
        let start = Instant::now();
        let output = ctx.run(input, |ctx| core.draw(ctx));
        let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fbo));
            gl.viewport(0, 0, target.width, target.height);
            gl.clear_color(0.05, 0.05, 0.05, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            target.painter.paint_and_update_textures(
                [target.width as u32, target.height as u32],
                1.0,
                &primitives,
                &output.textures_delta,
            );
            gl.finish();
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        let work = start.elapsed().as_secs_f64() * 1000.0;
        stats.work_ms.push(work);
        if paced {
            let deadline = next_start + Duration::from_secs_f64(FRAME_BUDGET_MS / 1000.0);
            let now = Instant::now();
            if let Some(wait) = deadline.checked_duration_since(now) {
                // Windows sleeps overshoot by up to a timer tick. Sleep most of
                // the budget and spin the last 2 ms so pacing is the loop's, not
                // the scheduler's.
                if wait > Duration::from_millis(3) {
                    std::thread::sleep(wait - Duration::from_millis(2));
                }
                while Instant::now() < deadline {
                    std::hint::spin_loop();
                }
            }
            let next = Instant::now();
            stats.interval_ms.push((next - next_start).as_secs_f64() * 1000.0);
            next_start = next;
        } else {
            stats.interval_ms.push(work);
        }
    }
    drop(target);
    Ok(stats)
}

fn write_report(
    path: &std::path::Path,
    renderer: &str,
    vendor: &str,
    version: &str,
    software: bool,
    results: &[ModeResult],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut out = String::new();
    out.push_str("# Aether Flow frame pacing\n\n");
    out.push_str("Generated by `aether-shell --bench-frames N --report PATH` on the build under test.\n\n");
    out.push_str(&format!("- GL renderer: `{renderer}`\n- Vendor: `{vendor}`\n- GL version: `{version}`\n"));
    out.push_str(&format!(
        "- Rasterizer: {}\n",
        if software { "software (GPU path BLOCKED)" } else { "hardware" }
    ));
    out.push_str("- Resolution: 1280x800 at 1.0x\n- Frame budget: 16.67 ms (60 Hz)\n");
    out.push_str("- Sequence per frame: pointer over the Dock; every 120 frames the script opens/closes the launcher, Control Center and desktop menu, refocuses a window, toggles night light and switches Light/Dark.\n");
    out.push_str("- Jank: interval above 16.67 ms unpaced, above 25.0 ms paced.\n\n");
    for paced in [false, true] {
        out.push_str(&format!("## {} frames\n\n", if paced { "Paced" } else { "Unpaced" }));
        out.push_str("| Mode | mean | p95 | max | jank | mean work |\n| --- | --- | --- | --- | --- | --- |\n");
        for result in results.iter().filter(|result| result.paced == paced) {
            out.push_str(&format!(
                "| {} | {:.2} ms | {:.2} ms | {:.2} ms | {} / {} | {:.2} ms |\n",
                result.mode.label(),
                FrameStats::mean(&result.stats.interval_ms),
                FrameStats::p95(&result.stats.interval_ms),
                FrameStats::max(&result.stats.interval_ms),
                FrameStats::jank(&result.stats.interval_ms, FRAME_BUDGET_MS * if paced { 1.5 } else { 1.0 }),
                result.frames,
                FrameStats::mean(&result.stats.work_ms),
            ));
        }
        out.push('\n');
    }
    out.push_str("Unpaced means the loop draws as fast as the path allows; paced means each frame waits for the 60 Hz deadline. Pacing here is measured on an offscreen framebuffer with `glFinish`, so it includes GPU completion but not window presentation, vsync or a compositor. It is not a COSMIC/Wayland frame-pacing result.\n");
    std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}
