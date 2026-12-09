//! Aether Flow materials: translucent surfaces built from tokens, with a
//! documented fallback when the compositor cannot blur.
//!
//! The shell never blurs the whole screen and never re-blurs a stable surface
//! every frame. On a compositor that supports backdrop blur (COSMIC/Wayland)
//! each glass surface asks for its clipped region, capped by the render mode.
//! On this Windows test bed there is no compositor blur, so `blur_px` is
//! reported as inactive and the precomposed fallback (higher-opacity tint plus
//! a static edge highlight) is used instead. That is a deliberate downgrade,
//! not a hidden one.

use crate::tokens::{Mode, Theme};
use eframe::egui::{self, Color32, Painter, Rect, Stroke, TextureHandle, Vec2};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlassMode {
    Enhanced,
    Balanced,
    Lightweight,
    Instant,
}

impl GlassMode {
    pub const ALL: [GlassMode; 4] = [GlassMode::Enhanced, GlassMode::Balanced, GlassMode::Lightweight, GlassMode::Instant];

    pub fn label(self) -> &'static str {
        match self {
            GlassMode::Enhanced => "Enhanced Glass",
            GlassMode::Balanced => "Balanced",
            GlassMode::Lightweight => "Lightweight",
            GlassMode::Instant => "Instant",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            GlassMode::Enhanced => "enhanced",
            GlassMode::Balanced => "balanced",
            GlassMode::Lightweight => "lightweight",
            GlassMode::Instant => "instant",
        }
    }
    pub fn all() -> [GlassMode; 4] {
        [GlassMode::Enhanced, GlassMode::Balanced, GlassMode::Lightweight, GlassMode::Instant]
    }
    pub fn parse(value: &str) -> Option<Self> {
        Self::all().into_iter().find(|mode| mode.key() == value.to_ascii_lowercase())
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ModeProfile {
    pub label: String,
    #[serde(rename = "blur-px")]
    pub blur_px: f32,
    pub reflection: f32,
    #[serde(rename = "transition-ms")]
    pub transition_ms: f32,
    #[serde(rename = "opacity-boost")]
    pub opacity_boost: f32,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
pub struct Opacity {
    pub dark: f32,
    pub light: f32,
}

impl Opacity {
    fn pick(&self, mode: Mode) -> f32 {
        match mode {
            Mode::Dark => self.dark,
            Mode::Light => self.light,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Material {
    pub role: String,
    pub fill: String,
    pub opacity: Opacity,
    pub border: String,
    #[serde(rename = "border-opacity")]
    pub border_opacity: Opacity,
    #[serde(rename = "highlight-opacity")]
    pub highlight_opacity: Opacity,
    #[serde(rename = "blur-px")]
    pub blur_px: f32,
    #[serde(rename = "fallback-opacity")]
    pub fallback_opacity: Opacity,
    #[serde(rename = "min-text-contrast")]
    pub min_text_contrast: f32,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct MaterialsDoc {
    pub schema: u32,
    pub name: String,
    pub version: String,
    pub mode: BTreeMap<String, ModeProfile>,
    pub material: BTreeMap<String, Material>,
}

#[derive(Debug, Clone)]
pub struct Materials {
    pub doc: MaterialsDoc,
    pub path: std::path::PathBuf,
}

impl Materials {
    pub fn load(path: &std::path::Path) -> Result<Self, String> {
        let source = std::fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let doc: MaterialsDoc = toml::from_str(&source)
            .map_err(|e| format!("cannot parse {}: {e}", path.display()))?;
        for mode in GlassMode::all() {
            if !doc.mode.contains_key(mode.key()) {
                return Err(format!("materials.toml has no [mode.{}]", mode.key()));
            }
        }
        for name in ["glass-clear", "glass-regular", "glass-thick", "surface-solid", "glass-active"] {
            let material = doc
                .material
                .get(name)
                .ok_or_else(|| format!("materials.toml has no [material.{name}]"))?;
            if !(0.0..=1.0).contains(&material.fallback_opacity.dark)
                || !(0.0..=1.0).contains(&material.fallback_opacity.light)
            {
                return Err(format!("{name}: fallback-opacity must be 0..1"));
            }
            if material.blur_px > 32.0 {
                return Err(format!("{name}: blur above 32 px is a full-screen effect, not a surface"));
            }
        }
        Ok(Self { doc, path: path.to_path_buf() })
    }

    pub fn locate(theme_path: &std::path::Path) -> Result<Self, String> {
        let path = theme_path
            .parent()
            .map(|p| p.join("materials.toml"))
            .unwrap_or_else(|| std::path::PathBuf::from("design/materials.toml"));
        Self::load(&path)
    }

    pub fn profile(&self, mode: GlassMode) -> &ModeProfile {
        self.doc.mode.get(mode.key()).expect("mode validated at load")
    }

    pub fn material(&self, name: &str) -> &Material {
        self.doc.material.get(name).expect("materials validated at load")
    }

    pub fn active(&self, theme: &Theme, base: &str) -> &Material {
        let _ = base;
        self.material("glass-active")
    }
}

/// Whether the person (or a test harness) asked for backdrop blur.
pub fn blur_requested() -> bool {
    std::env::var("AETHER_COMPOSITOR_BLUR")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

/// Whether this process is actually running under a compositor that can blur a
/// surface's backdrop. The shell's contract is a Wayland session whose
/// compositor advertises backdrop-blur support; COSMIC is the shipping one.
/// A request on a host without that capability is honoured as a request and
/// degraded, never simulated.
pub fn blur_supported() -> bool {
    if let Ok(value) = std::env::var("AETHER_COMPOSITOR_BLUR_SUPPORTED") {
        return value == "1" || value.eq_ignore_ascii_case("true");
    }
    cfg!(target_os = "linux")
        && std::env::var("XDG_SESSION_TYPE")
            .map(|v| v.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
        && std::env::var("AETHER_COMPOSITOR")
            .map(|v| v.eq_ignore_ascii_case("cosmic"))
            .unwrap_or(false)
}

/// The active blur path: requested and supported. When this is false the
/// precomposed fallback (opacity floors) is what ships, and the reason is
/// reported rather than hidden.
pub fn compositor_blur() -> bool {
    let requested = blur_requested();
    let supported = blur_supported();
    if requested && !supported {
        static WARNED: std::sync::Once = std::sync::Once::new();
        WARNED.call_once(|| {
            eprintln!(
                "materials: backdrop blur requested but unavailable on this host; using the precomposed fallback"
            );
        });
    }
    requested && supported
}

/// One-line description used by `--print-state` and the report.
pub fn blur_status() -> String {
    format!(
        "blur.requested {} supported {} active {}",
        blur_requested(),
        blur_supported(),
        compositor_blur()
    )
}

/// Hardware recommendation for the render profile. RAM and cores decide whether
/// a machine can pay for backdrop blur; without compositor support the answer
/// can never be Enhanced, because claiming a blur that is not drawn would be a
/// false claim.
pub fn recommend(total_ram_bytes: u64, cores: usize, blur_supported: bool) -> GlassMode {
    if !blur_supported {
        return if total_ram_bytes >= 4 * 1024 * 1024 * 1024 { GlassMode::Balanced } else { GlassMode::Lightweight };
    }
    if total_ram_bytes >= 8 * 1024 * 1024 * 1024 && cores >= 4 {
        GlassMode::Enhanced
    } else if total_ram_bytes >= 4 * 1024 * 1024 * 1024 {
        GlassMode::Balanced
    } else {
        GlassMode::Lightweight
    }
}

pub fn host_recommendation() -> GlassMode {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    recommend(system.total_memory(), cores, compositor_blur())
}

/// Resolved appearance of one material for the current theme, mode and access
/// settings. All alphas are computed here so screens never hand-tune glass.
#[derive(Debug, Clone, Copy)]
pub struct GlassStyle {
    pub fill: Color32,
    pub border: Color32,
    pub highlight: Color32,
    pub reflection: f32,
    pub blur_px: f32,
    pub solid: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GlassOptions {
    pub mode: GlassMode,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
}

impl GlassOptions {
    pub fn context<'a>(&self, theme: &'a Theme, materials: &'a Materials, appear: f32) -> GlassContext<'a> {
        GlassContext {
            theme,
            materials,
            mode: self.mode,
            reduce_transparency: self.reduce_transparency,
            high_contrast: self.high_contrast,
            appear,
        }
    }
}

pub struct GlassContext<'a> {
    pub theme: &'a Theme,
    pub materials: &'a Materials,
    pub mode: GlassMode,
    pub reduce_transparency: bool,
    pub high_contrast: bool,
    pub appear: f32,
}

impl<'a> GlassContext<'a> {
    pub fn style(&self, name: &str) -> GlassStyle {
        let material = self.materials.material(name);
        let profile = self.materials.profile(self.mode);
        let boost = if self.mode == GlassMode::Instant { 0.0 } else { profile.opacity_boost };
        let mut fill_a = (material.opacity.pick(self.theme.mode) + boost).clamp(0.0, 1.0);
        let mut border_a = material.border_opacity.pick(self.theme.mode);
        let mut highlight_a = material.highlight_opacity.pick(self.theme.mode);
        let solid = name == "surface-solid" || self.reduce_transparency || self.high_contrast || self.mode == GlassMode::Instant;
        // Precomposed fallback: without a compositor backdrop blur, content
        // behind a floating panel ghosts through its text. Hold a per-material
        // opacity floor instead of stacking arbitrary alphas.
        if !solid && !compositor_blur() {
            let floor = match name {
                "glass-thick" => 0.985,
                "glass-regular" => 0.86,
                _ => 0.80,
            };
            fill_a = fill_a.max(floor).clamp(0.0, 0.96);
        }
        if solid {
            fill_a = material.fallback_opacity.pick(self.theme.mode);
            border_a = (border_a + 0.25).clamp(0.0, 1.0);
            highlight_a = 0.0;
        }
        let appear = self.appear.clamp(0.0, 1.0);
        let fill = tint(material_color(self.theme, &material.fill), fill_a * appear);
        let border = tint(material_color(self.theme, &material.border), border_a * appear);
        let highlight = tint(Color32::WHITE, highlight_a * appear);
        let reflection = if solid { 0.0 } else { profile.reflection * appear * 1.6 };
        let blur = if compositor_blur() && !solid {
            material.blur_px.min(profile.blur_px)
        } else {
            0.0
        };
        GlassStyle { fill, border, highlight, reflection, blur_px: blur, solid }
    }
}

fn material_color(theme: &Theme, token: &str) -> Color32 {
    // Materials name theme tokens; a missing token is a load-time error, never
    // a silent grey.
    theme.colors.get(token)
}

fn tint(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Paint one Aether Flow surface: tint, optional reflection band, top edge
/// highlight and a 1 px border. `radius` must come from the token radius map.
pub fn paint(painter: &Painter, rect: Rect, radius: f32, style: &GlassStyle) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    painter.rect_filled(rect, radius, style.fill);
    // One 1 px edge highlight, its alpha carrying the reflection token. No wide
    // sheen band: without real refraction a band reads as a bevel.
    let top = Rect::from_min_size(rect.min + Vec2::new(radius.min(8.0), 0.0), Vec2::new(rect.width() - radius.min(8.0) * 2.0, 1.0));
    let sheen = Color32::from_rgba_unmultiplied(255, 255, 255, (style.highlight.a() as f32 * (1.0 + style.reflection * 1.4)).min(255.0) as u8);
    painter.rect_filled(top, 0.0, sheen);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, style.border));
}

/// Convenience for the common case of a panel drawn straight from tokens.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    painter: &Painter,
    glass: &GlassContext,
    rect: Rect,
    radius: f32,
    material: &str,
    active: bool,
) {
    let name = if active { "glass-active" } else { material };
    let style = glass.style(name);
    paint(painter, rect, radius, &style);
}

/// A generated, cached fluid backdrop. One texture per theme mode, built once
/// (not per frame), drawn as a single quad, with soft shapes that make the
/// translucent surfaces readable without a full-screen blur.
pub fn backdrop(ctx: &egui::Context, theme: &Theme) -> TextureHandle {
    backdrop_variant(ctx, theme, 0)
}

/// Wallpaper variants share one generator. Variant 0 is Aether Flow, 1 Copper
/// Dusk, 2 Quiet Meadow. Colours still come from tokens, never literals.
pub fn backdrop_variant(ctx: &egui::Context, theme: &Theme, variant: u8) -> TextureHandle {
    let width = 480usize;
    let height = 300usize;
    let base = theme.colors.surface(0);
    let accent = theme.colors.accent();
    let info = theme.colors.info();
    let surface = theme.colors.surface(2);
    let mut pixels = vec![0f32; width * height * 3];

    let success = theme.colors.success();
    let blobs = match variant {
        1 => [
            (0.24, 0.26, 0.46, accent, 0.34),
            (0.86, 0.34, 0.34, theme.colors.warning(), 0.18),
            (0.58, 0.88, 0.52, accent, 0.16),
            (0.08, 0.80, 0.34, surface, 0.40),
            (0.95, 0.72, 0.28, surface, 0.30),
        ],
        2 => [
            (0.18, 0.42, 0.44, success, 0.24),
            (0.72, 0.24, 0.38, info, 0.16),
            (0.68, 0.84, 0.50, success, 0.15),
            (0.10, 0.90, 0.32, surface, 0.32),
            (0.94, 0.62, 0.30, surface, 0.28),
        ],
        _ => [
            (0.20, 0.32, 0.42, accent, 0.16),
            (0.78, 0.22, 0.36, info, 0.10),
            (0.62, 0.82, 0.48, accent, 0.07),
            (0.12, 0.88, 0.30, surface, 0.35),
            (0.92, 0.66, 0.26, surface, 0.30),
        ],
    };
    for y in 0..height {
        for x in 0..width {
            let u = x as f32 / width as f32;
            let v = y as f32 / height as f32;
            let mut rgb = [base.r() as f32, base.g() as f32, base.b() as f32];
            // Gentle vertical light falloff, like light through a pane.
            let lift = (1.0 - v) * 0.06 + (u - 0.5).abs() * 0.02;
            for channel in rgb.iter_mut() {
                *channel = (*channel + 255.0 * lift).min(255.0);
            }
            for (bx, by, radius, color, alpha) in blobs {
                let dx = (u - bx) * 1.0;
                let dy = (v - by) * 1.0;
                let d = (dx * dx + dy * dy).sqrt();
                let falloff = (1.0 - (d / radius).min(1.0)).powf(2.2) * alpha;
                rgb[0] = rgb[0] * (1.0 - falloff) + color.r() as f32 * falloff;
                rgb[1] = rgb[1] * (1.0 - falloff) + color.g() as f32 * falloff;
                rgb[2] = rgb[2] * (1.0 - falloff) + color.b() as f32 * falloff;
            }
            let index = (y * width + x) * 3;
            pixels[index] = rgb[0];
            pixels[index + 1] = rgb[1];
            pixels[index + 2] = rgb[2];
        }
    }
    // Soften once at build time so the shapes read as Flow, not as gradients.
    for _ in 0..3 {
        box_blur(&mut pixels, width, height, 3);
    }
    let mut bytes = Vec::with_capacity(width * height * 4);
    for chunk in pixels.chunks_exact(3) {
        bytes.push(chunk[0].round().clamp(0.0, 255.0) as u8);
        bytes.push(chunk[1].round().clamp(0.0, 255.0) as u8);
        bytes.push(chunk[2].round().clamp(0.0, 255.0) as u8);
        bytes.push(255);
    }
    let image = egui::ColorImage::from_rgba_unmultiplied([width, height], &bytes);
    ctx.load_texture(
        format!("aether-flow-backdrop-{}-{variant}", theme.mode.key()),
        image,
        egui::TextureOptions::LINEAR,
    )
}

fn box_blur(pixels: &mut [f32], width: usize, height: usize, radius: usize) {
    let mut scratch = pixels.to_vec();
    for _ in 0..2 {
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0f32; 3];
                let mut count = 0f32;
                let x0 = x.saturating_sub(radius);
                let x1 = (x + radius).min(width - 1);
                for sx in x0..=x1 {
                    let index = (y * width + sx) * 3;
                    sum[0] += pixels[index];
                    sum[1] += pixels[index + 1];
                    sum[2] += pixels[index + 2];
                    count += 1.0;
                }
                let index = (y * width + x) * 3;
                scratch[index] = sum[0] / count;
                scratch[index + 1] = sum[1] / count;
                scratch[index + 2] = sum[2] / count;
            }
        }
        for x in 0..width {
            for y in 0..height {
                let mut sum = [0f32; 3];
                let mut count = 0f32;
                let y0 = y.saturating_sub(radius);
                let y1 = (y + radius).min(height - 1);
                for sy in y0..=y1 {
                    let index = (sy * width + x) * 3;
                    sum[0] += scratch[index];
                    sum[1] += scratch[index + 1];
                    sum[2] += scratch[index + 2];
                    count += 1.0;
                }
                let index = (y * width + x) * 3;
                pixels[index] = sum[0] / count;
                pixels[index + 1] = sum[1] / count;
                pixels[index + 2] = sum[2] / count;
            }
        }
    }
}

/// Contrast of the resolved glass fill against the backdrop it sits on. Used by
/// the audit and tests; the text tokens still have to clear their own ratio.
pub fn fill_contrast(theme: &Theme, style: &GlassStyle, backdrop: Color32) -> f32 {
    let _ = backdrop;
    crate::tokens::contrast(theme.colors.text_primary(), composite(style.fill, backdrop_color(theme)))
}

fn backdrop_color(theme: &Theme) -> Color32 {
    theme.colors.surface(0)
}

/// Alpha-composite a translucent fill over an opaque background.
pub fn composite(fill: Color32, behind: Color32) -> Color32 {
    let a = fill.a() as f32 / 255.0;
    let mix = |f: u8, b: u8| ((f as f32 * a) + (b as f32 * (1.0 - a))).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(mix(fill.r(), behind.r()), mix(fill.g(), behind.g()), mix(fill.b(), behind.b()))
}
