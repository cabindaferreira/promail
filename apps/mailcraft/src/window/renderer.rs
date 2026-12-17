//! Promail: what draws the window. A graphics card's DirectX 12 when it has one wgpu takes; else
//! the processor, with Promail's own renderer (`vendor/egui-wgpu/src/processador.rs`): no
//! graphics driver involved, a typed character drawn in about a millisecond. Windows' software
//! renderer (WARP), which drew these PCs before, took about half a second of every core for each.
//!
//! By hand (`PROMAIL_RENDERER`, or Settings › General, saved as `renderer`): `dx12`, `cpu`,
//! `gl` (the card's OpenGL, through egui_glow) or `warp`. A start with OpenGL that fails is
//! noted in `opengl-falhou.txt` and Promail starts again drawn by the processor; one that dies
//! before its first frames leaves `opengl-a-testar.txt`, which counts as a failure next time. A
//! start drawn by the processor that fails starts again with WARP.

use std::path::PathBuf;

/// What draws the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// wgpu as configured (`graphics.rs`): DirectX 12 on Windows, its pick elsewhere.
    Gpu,
    /// The card's OpenGL, through egui_glow.
    OpenGl,
    /// The processor, with Promail's renderer.
    Processor,
    /// Windows' software renderer, WARP (wgpu with the fallback adapter): the last resort.
    Warp,
}

impl Choice {
    pub fn parse(s: &str) -> Option<Choice> {
        match s.trim().to_ascii_lowercase().as_str() {
            "gl" | "opengl" | "glow" => Some(Choice::OpenGl),
            "dx12" | "directx" | "wgpu" | "gpu" | "placa" => Some(Choice::Gpu),
            "cpu" | "software" | "processador" => Some(Choice::Processor),
            "warp" => Some(Choice::Warp),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Choice::Gpu => "dx12",
            Choice::OpenGl => "gl",
            Choice::Processor => "cpu",
            Choice::Warp => "warp",
        }
    }
}

/// What to start again with when OpenGL failed: the processor.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn after_opengl() -> &'static str {
    Choice::Processor.code()
}

/// What draws the window this start, once [`apply`] chose.
static CHOSEN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn chosen() -> Choice {
    match CHOSEN.load(std::sync::atomic::Ordering::Relaxed) {
        1 => Choice::OpenGl,
        2 => Choice::Processor,
        3 => Choice::Warp,
        _ => Choice::Gpu,
    }
}

/// The window's options for `c`. Every renderer shows a frame as soon as it's drawn (one frame
/// queued, not two: a key shows a frame sooner); on the processor, without waiting for the
/// screen's refresh either.
pub fn apply(options: &mut eframe::NativeOptions, c: Choice) {
    CHOSEN.store(
        match c {
            Choice::Gpu => 0,
            Choice::OpenGl => 1,
            Choice::Processor => 2,
            Choice::Warp => 3,
        },
        std::sync::atomic::Ordering::Relaxed,
    );
    options.wgpu_options.surface = eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY;
    match c {
        Choice::Gpu => {}
        Choice::OpenGl => {
            options.renderer = eframe::Renderer::Glow;
            options.glow_options.vsync = true;
            options.multisampling = 0;
            options.depth_buffer = 0;
            options.stencil_buffer = 0;
            opengl_trying();
            log::info!("graphics: drawing with the graphics card's OpenGL");
        }
        Choice::Processor => {
            eframe::egui_wgpu::processador::draw_with_processor(true);
            super::graphics::set_software_adapter();
        }
        Choice::Warp => {
            options.wgpu_options.surface.present_mode = eframe::wgpu::PresentMode::AutoNoVsync;
            super::graphics::set_software_adapter();
        }
    }
    // Measurements (`promail-medir.yml`): what each part of drawing costs.
    if std::env::var_os("PROMAIL_TESTE_SEM_DITHER").is_some() {
        options.dithering = false;
    }
}

/// The variable that chooses by hand.
pub const VAR: &str = "PROMAIL_RENDERER";
/// Noted when OpenGL couldn't draw the window.
const GL_FAILED: &str = "opengl-falhou.txt";
/// Present while a start with OpenGL hasn't drawn its first frames yet.
const GL_TRYING: &str = "opengl-a-testar.txt";

/// Where the notes are kept: Promail's folder in the user's roaming profile.
fn notes_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").filter(|a| !a.is_empty()).map(|a| PathBuf::from(a).join("Promail"))
}

/// The choice the variable makes, then the one saved in the settings (`saved`).
pub fn asked(saved: Option<&str>) -> Option<Choice> {
    std::env::var(VAR).ok().as_deref().and_then(Choice::parse).or_else(|| saved.and_then(Choice::parse))
}

/// What draws the window this start: `saved` is the settings' choice ("auto" or none: chosen
/// here).
pub fn decide(saved: Option<&str>) -> Choice {
    if let Some(c) = asked(saved) {
        log::info!("graphics: {} chosen by hand", c.code());
        // OpenGL from the settings that failed here: not again until it's chosen anew.
        if c == Choice::OpenGl && std::env::var_os(VAR).is_none() && opengl_failed_before() {
            log::warn!("graphics: OpenGL failed before here ({GL_FAILED}): drawn by the processor");
            return Choice::Processor;
        }
        return c;
    }
    if !cfg!(windows) || cfg!(target_pointer_width = "32") || std::env::var_os("WGPU_BACKEND").is_some() {
        return Choice::Gpu;
    }
    if super::graphics::software_requested() {
        return Choice::Warp;
    }
    let (hardware, found) = dx12_adapters();
    if hardware {
        return Choice::Gpu;
    }
    log::warn!("graphics: DirectX 12 has no graphics card to draw with ({found}): drawn by the processor");
    Choice::Processor
}

/// Whether OpenGL failed on this PC before, or a start with it died before its first frames.
fn opengl_failed_before() -> bool {
    let Some(dir) = notes_dir() else { return false };
    if dir.join(GL_TRYING).exists() {
        note_opengl_failed("a start with OpenGL ended before drawing its first frames");
        return true;
    }
    dir.join(GL_FAILED).exists()
}

/// OpenGL couldn't draw the window: noted, so the next starts don't try it.
pub fn note_opengl_failed(why: &str) {
    let Some(dir) = notes_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::remove_file(dir.join(GL_TRYING));
    let _ = std::fs::write(dir.join(GL_FAILED), format!("{why}\n"));
}

/// A start with OpenGL begins: noted until its first frames are drawn ([`opengl_works`]).
pub fn opengl_trying() {
    let Some(dir) = notes_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(GL_TRYING), "");
}

/// OpenGL drew the first frames.
pub fn opengl_works() {
    if let Some(dir) = notes_dir() {
        let _ = std::fs::remove_file(dir.join(GL_TRYING));
    }
}

/// Whether DirectX 12 has a graphics card wgpu takes (wgpu leaves out those short of resource
/// binding tier 2), and what it found, for the log.
#[cfg(windows)]
fn dx12_adapters() -> (bool, String) {
    use eframe::wgpu;
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::DX12;
    desc.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(desc);
    let adapters = wait(instance.enumerate_adapters(wgpu::Backends::DX12));
    let infos: Vec<_> = adapters.iter().map(wgpu::Adapter::get_info).collect();
    let hardware = infos.iter().any(|i| i.device_type != wgpu::DeviceType::Cpu);
    let found = infos.iter().map(|i| format!("{:?} ({:?})", i.name, i.device_type)).collect::<Vec<_>>().join(", ");
    (hardware, if found.is_empty() { "none".into() } else { found })
}

#[cfg(not(windows))]
fn dx12_adapters() -> (bool, String) {
    (true, String::new())
}

/// A future run to its end on this thread (wgpu's enumeration is ready at once on DirectX 12).
#[cfg(windows)]
fn wait<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_read() {
        assert_eq!(Choice::parse("GL"), Some(Choice::OpenGl));
        assert_eq!(Choice::parse(" dx12 "), Some(Choice::Gpu));
        assert_eq!(Choice::parse("processador"), Some(Choice::Processor));
        assert_eq!(Choice::parse("auto"), None);
        for c in [Choice::Gpu, Choice::OpenGl, Choice::Processor] {
            assert_eq!(Choice::parse(c.code()), Some(c));
        }
    }

}
