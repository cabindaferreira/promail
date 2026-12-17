//! Promail: the window drawn by the processor, without the graphics card.
//!
//! Where the graphics have no DirectX 12 nor an OpenGL Promail can use, Windows' own software
//! renderer (WARP) drew it: measured on a PC without a graphics card, each typed character took
//! about half a second of the processors' time, all cores busy, and moving the mouse kept three
//! of four cores busy. Here egui's triangles are drawn by a renderer made for them
//! (`promail-desenho-cpu`: tiled, each shape kept and drawn again only when it changes, SIMD), a
//! typed character in well under a millisecond on one core, and the picture is handed to the
//! window by the system's own 2D drawing (softbuffer: GDI's `BitBlt` on Windows).
//!
//! Turned on with [`draw_with_processor`] before the window opens; [`Painter`](super::Painter)
//! then sends every window here, and there's no wgpu device at all.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{ViewportId, ViewportIdMap, ViewportIdSet};
use promail_desenho_cpu::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender, SharedTextures};

static ON: AtomicBool = AtomicBool::new(false);

/// From now on, windows are drawn by the processor (before the first opens).
pub fn draw_with_processor(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Whether windows are drawn by the processor.
pub fn draws_with_processor() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The largest texture side handed to egui (its font atlas).
pub const MAX_TEXTURE_SIDE: usize = 8192;

type Surface = softbuffer::Surface<Arc<winit::window::Window>, Arc<winit::window::Window>>;

struct Drawn {
    surface: Surface,
    render: EguiSoftwareRender,
    size: (u32, u32),
    /// The picture as the renderer leaves it (BGRA), copied into the window's buffer.
    pixels: Vec<[u8; 4]>,
}

/// Every window's drawing.
pub struct Processor {
    textures: SharedTextures,
    /// Keeps the shared textures in step with each frame's changes.
    keeper: EguiSoftwareRender,
    windows: ViewportIdMap<Drawn>,
}

impl Default for Processor {
    fn default() -> Self {
        let textures = SharedTextures::default();
        Processor { keeper: EguiSoftwareRender::new_sharing(ColorFieldOrder::Bgra, Arc::clone(&textures)), textures, windows: ViewportIdMap::default() }
    }
}

impl Processor {
    pub fn set_window(&mut self, viewport_id: ViewportId, window: Option<Arc<winit::window::Window>>) -> Result<(), String> {
        let Some(window) = window else {
            self.windows.clear();
            return Ok(());
        };
        if self.windows.contains_key(&viewport_id) {
            return Ok(());
        }
        let context = softbuffer::Context::new(Arc::clone(&window)).map_err(|e| format!("softbuffer: {e}"))?;
        let surface = softbuffer::Surface::new(&context, window).map_err(|e| format!("softbuffer: {e}"))?;
        let render = EguiSoftwareRender::new_sharing(ColorFieldOrder::Bgra, Arc::clone(&self.textures));
        if self.windows.is_empty() {
            log::info!("graphics: drawn by the processor (Promail's renderer, presented with the system's 2D drawing)");
        }
        self.windows.insert(viewport_id, Drawn { surface, render, size: (0, 0), pixels: Vec::new() });
        Ok(())
    }

    /// One window's frame drawn and shown; screenshots asked for get it.
    pub fn paint(
        &mut self,
        viewport_id: ViewportId,
        pixels_per_point: f32,
        clear_color: [f32; 4],
        clipped_primitives: &[epaint::ClippedPrimitive],
        textures_delta: &mut epaint::textures::TexturesDelta,
        capture_data: Vec<egui::ScreenshotCallback>,
        window: &Arc<winit::window::Window>,
    ) {
        // The frame's texture changes, whether or not the window is drawn now (minimized).
        self.keeper.update_textures(textures_delta);
        textures_delta.clear();
        let unchanged = epaint::textures::TexturesDelta::default();
        let Some(d) = self.windows.get_mut(&viewport_id) else { return };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        if d.size != (size.width, size.height) {
            if let Err(e) = d.surface.resize(w, h) {
                log::error!("graphics: the window's picture couldn't be resized: {e}");
                return;
            }
            d.size = (size.width, size.height);
        }
        let (wu, hu) = (size.width as usize, size.height as usize);
        // The background the frame is drawn over (egui's clear colour, as wgpu clears to it).
        let to8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let bg = [to8(clear_color[2]), to8(clear_color[1]), to8(clear_color[0]), 255];
        d.pixels.clear();
        d.pixels.resize(wu * hu, bg);
        {
            let mut target = BufferMutRef::new(&mut d.pixels, wu, hu);
            d.render.render(&mut target, clipped_primitives, &unchanged, pixels_per_point);
        }
        let mut buffer = match d.surface.buffer_mut() {
            Ok(b) => b,
            Err(e) => {
                log::error!("graphics: the window's picture couldn't be had: {e}");
                return;
            }
        };
        for (out, p) in buffer.iter_mut().zip(d.pixels.iter()) {
            *out = u32::from(p[2]) << 16 | u32::from(p[1]) << 8 | u32::from(p[0]);
        }
        if let Err(e) = buffer.present() {
            log::error!("graphics: the window's picture couldn't be shown: {e}");
        }
        if !capture_data.is_empty() {
            let rgba: Vec<egui::Color32> = d.pixels.iter().map(|p| egui::Color32::from_rgba_unmultiplied(p[2], p[1], p[0], 255)).collect();
            let image = Arc::new(egui::ColorImage::new([wu, hu], rgba));
            for c in capture_data {
                c.complete(Arc::clone(&image));
            }
        }
    }

    pub fn gc_viewports(&mut self, active: &ViewportIdSet) {
        self.windows.retain(|id, _| active.contains(id));
    }

    pub fn destroy(&mut self) {
        self.windows.clear();
    }
}
