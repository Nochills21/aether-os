//! Dock thumbnails (mission 38).
//!
//! The shell draws every app inside its one OS window, so an app has no
//! separate native surface. The thumbnail is a crop of the real rendered
//! pixels of that app's pane: the shell window is read back through the same
//! capture pipeline the studio uses, the client area is located, and the pane
//! rectangle is cut out and scaled down.
//!
//! The card never shows an empty picture. A minimized app, a pane that another
//! window covers, a pane that is too small, or a failed read is a stated reason
//! in the card.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{self, ColorImage, Rect, TextureHandle};

use crate::app::WindowId;

/// Width of a thumbnail, in pixels.
pub const WIDTH: u32 = 208;
/// Tallest thumbnail, so a tall window does not fill the screen.
pub const MAX_HEIGHT: u32 = 132;
/// A thumbnail older than this is read again while its card is open.
const FRESH: Duration = Duration::from_secs(2);
/// After a refusal, wait this long before trying the same app again.
const RETRY: Duration = Duration::from_secs(3);

pub struct Thumb {
    pub texture: TextureHandle,
    pub width: u32,
    pub height: u32,
    at: Instant,
}

/// A scaled crop, ready to upload as a texture.
#[derive(Debug)]
pub struct Ready {
    pub image: image::RgbaImage,
    pub width: u32,
    pub height: u32,
}

pub struct Thumbnails {
    entries: Vec<(WindowId, Thumb)>,
    pending: Option<WindowId>,
    error: Option<(WindowId, String, Instant)>,
    receiver: Option<Receiver<(WindowId, Result<Ready, String>)>>,
}

impl Default for Thumbnails {
    fn default() -> Self {
        Self::new()
    }
}

impl Thumbnails {
    pub fn new() -> Self {
        Self { entries: Vec::new(), pending: None, error: None, receiver: None }
    }

    pub fn texture(&self, id: WindowId) -> Option<&Thumb> {
        self.entries.iter().find(|(cached, _)| *cached == id).map(|(_, thumb)| thumb)
    }

    pub fn error(&self, id: WindowId) -> Option<&str> {
        self.error.as_ref().and_then(|(cached, why, _)| (*cached == id).then_some(why.as_str()))
    }

    pub fn is_pending(&self, id: WindowId) -> bool {
        self.pending == Some(id)
    }

    /// Drop a cached picture, for example when the app closes.
    pub fn forget(&mut self, id: WindowId) {
        self.entries.retain(|(cached, _)| *cached != id);
        if self.error.as_ref().is_some_and(|(cached, _, _)| *cached == id) {
            self.error = None;
        }
    }

    /// Ask for a thumbnail of `pane` (points inside the shell window `screen`).
    /// A fresh picture or a running request is reused.
    pub fn request(&mut self, id: WindowId, pane: Rect, screen: Rect, ctx: &egui::Context) {
        if self.pending == Some(id) || self.receiver.is_some() {
            return;
        }
        if let Some(thumb) = self.texture(id) {
            if thumb.at.elapsed() < FRESH {
                return;
            }
        }
        if let Some((_, _, at)) = &self.error {
            if at.elapsed() < RETRY {
                return;
            }
        }
        let (tx, rx) = channel();
        self.receiver = Some(rx);
        self.pending = Some(id);
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("aether-dock-thumb".into()).spawn(move || {
            let result = capture_pane(pane, screen);
            let _ = tx.send((id, result));
            ctx.request_repaint();
        });
        if spawned.is_err() {
            self.receiver = None;
            self.pending = None;
            self.error = Some((id, "The preview worker could not start.".into(), Instant::now()));
        }
    }

    /// Take a finished picture and load it as a texture. Called every frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(receiver) = &self.receiver else { return };
        match receiver.try_recv() {
            Ok((id, result)) => {
                self.receiver = None;
                self.pending = None;
                match result {
                    Ok(ready) => {
                        let color = ColorImage::from_rgba_unmultiplied(
                            [ready.width as usize, ready.height as usize],
                            ready.image.as_raw(),
                        );
                        let texture = ctx.load_texture(format!("dock-thumb-{}", id.key()), color, egui::TextureOptions::LINEAR);
                        self.entries.retain(|(cached, _)| *cached != id);
                        self.entries.push((id, Thumb { texture, width: ready.width, height: ready.height, at: Instant::now() }));
                        self.error = None;
                    }
                    Err(why) => {
                        self.entries.retain(|(cached, _)| *cached != id);
                        self.error = Some((id, why, Instant::now()));
                    }
                }
            }
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                if let Some(id) = self.pending.take() {
                    self.error = Some((id, "The preview worker stopped.".into(), Instant::now()));
                }
            }
            Err(TryRecvError::Empty) => {}
        }
    }
}

/// Read this shell's own window and cut out one pane.
fn capture_pane(pane: Rect, screen: Rect) -> Result<Ready, String> {
    let captured = crate::capture_studio::grab_own_window()?;
    crop_pane(&captured.image, captured.client, screen, pane)
}

/// The pure part: map a pane in points to pixels of the captured window and
/// scale it down. Split out so the geometry can be tested without a display.
pub fn crop_pane(image: &image::RgbaImage, client: (u32, u32, u32, u32), screen: Rect, pane: Rect) -> Result<Ready, String> {
    let (cx, cy, cw, ch) = client;
    if cw < 8 || ch < 8 || screen.width() < 8.0 || screen.height() < 8.0 {
        return Err("The shell window has no client area to read.".into());
    }
    if pane.width() < 8.0 || pane.height() < 8.0 {
        return Err("The window is too small to preview.".into());
    }
    if !screen.contains_rect(pane) {
        return Err("The window is outside the shell surface.".into());
    }
    let sx = cw as f32 / screen.width();
    let sy = ch as f32 / screen.height();
    let x = cx as f32 + (pane.left() - screen.left()) * sx;
    let y = cy as f32 + (pane.top() - screen.top()) * sy;
    let width = (pane.width() * sx).round().max(1.0) as u32;
    let height = (pane.height() * sy).round().max(1.0) as u32;
    let (image_width, image_height) = image.dimensions();
    let x0 = (x.max(0.0) as u32).min(image_width.saturating_sub(1));
    let y0 = (y.max(0.0) as u32).min(image_height.saturating_sub(1));
    let width = width.min(image_width.saturating_sub(x0));
    let height = height.min(image_height.saturating_sub(y0));
    if width < 8 || height < 8 {
        return Err("The app pane is outside the captured window.".into());
    }
    let crop = image::imageops::crop_imm(image, x0, y0, width, height).to_image();
    let scaled_height = ((height as f32 * WIDTH as f32 / width as f32).round() as u32).clamp(24, MAX_HEIGHT);
    let small = image::imageops::resize(&crop, WIDTH, scaled_height, image::imageops::FilterType::Triangle);
    // One flat colour means the read did not return this app.
    let mut seen = std::collections::HashSet::new();
    for pixel in small.pixels().step_by(5) {
        seen.insert([pixel[0], pixel[1], pixel[2]]);
        if seen.len() > 3 {
            break;
        }
    }
    if seen.len() <= 1 {
        return Err("The app pane came back as one colour; there is no picture to show.".into());
    }
    Ok(Ready { image: small, width: WIDTH, height: scaled_height })
}

/// Write an egui frame to a PNG, for the demo and QA mode.
pub fn save_color_image(image: &egui::ColorImage, path: &std::path::Path) -> bool {
    let pixels: Vec<u8> = image.pixels.iter().flat_map(|color| color.to_array()).collect();
    match image::RgbaImage::from_raw(image.size[0] as u32, image.size[1] as u32, pixels) {
        Some(buffer) => buffer.save(path).is_ok(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Pos2, Vec2};

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))
    }

    /// A 1300x840 image with a bright block where the pane sits; the client
    /// area starts at (10, 40) and is 1280x800.
    fn picture() -> image::RgbaImage {
        let mut image = image::RgbaImage::from_pixel(1300, 840, image::Rgba([12, 12, 12, 255]));
        for y in 40 + 100..40 + 300 {
            for x in 10 + 200..10 + 600 {
                let colour = if (x / 40) % 2 == 0 { [200, 120, 60, 255] } else { [40, 90, 170, 255] };
                image.put_pixel(x, y, image::Rgba(colour));
            }
        }
        image
    }

    fn pane() -> Rect {
        Rect::from_min_size(Pos2::new(200.0, 100.0), Vec2::new(400.0, 200.0))
    }

    #[test]
    fn a_pane_is_cut_from_the_client_area() {
        let ready = crop_pane(&picture(), (10, 40, 1280, 800), screen(), pane()).unwrap();
        assert_eq!(ready.width, WIDTH);
        assert_eq!(ready.height, 104, "a 2:1 pane keeps its shape at 208 px wide");
        // The striped block fills the crop, so the picture is not one colour.
        let colours: std::collections::HashSet<[u8; 3]> = ready.image.pixels().map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect();
        assert!(colours.len() > 2, "{colours:?}");
        let middle = ready.image.get_pixel(WIDTH / 2, ready.height / 2);
        assert!(middle[0] > 30 || middle[1] > 30, "{middle:?}");
    }

    #[test]
    fn a_flat_pane_is_refused_instead_of_shown() {
        let flat = image::RgbaImage::from_pixel(1300, 840, image::Rgba([12, 12, 12, 255]));
        let error = crop_pane(&flat, (10, 40, 1280, 800), screen(), pane()).unwrap_err();
        assert!(error.contains("one colour"), "{error}");
    }

    #[test]
    fn tiny_or_outside_panes_are_refused() {
        let image = picture();
        let tiny = Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(4.0, 4.0));
        assert!(crop_pane(&image, (10, 40, 1280, 800), screen(), tiny).unwrap_err().contains("too small"));
        let outside = Rect::from_min_size(Pos2::new(1200.0, 700.0), Vec2::new(300.0, 200.0));
        assert!(crop_pane(&image, (10, 40, 1280, 800), screen(), outside).unwrap_err().contains("outside"));
        assert!(crop_pane(&image, (0, 0, 0, 0), screen(), pane()).unwrap_err().contains("client area"));
    }

    #[test]
    fn a_closed_app_forgets_its_picture() {
        let mut thumbnails = Thumbnails::new();
        assert!(thumbnails.texture(WindowId::Files).is_none());
        assert!(!thumbnails.is_pending(WindowId::Files));
        thumbnails.forget(WindowId::Files);
        assert!(thumbnails.error(WindowId::Files).is_none());
    }
}
