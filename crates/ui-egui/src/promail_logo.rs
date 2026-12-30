//! Promail's logo, a P that is a speech bubble with an envelope's flap: graphite on a light
//! colour, white on a deep one, and yellow in the dark theme. Drawn from a white picture tinted, so one picture serves every colour.

use egui::{Color32, Rect, pos2, vec2};

const MARK: &[u8] = include_bytes!("look/promail-mark.png");

fn texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique("promail-logo-texture");
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let img = image::load_from_memory_with_format(MARK, image::ImageFormat::Png).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let t = ctx.load_texture("promail-logo", egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()), egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// The logo, as large as fits in `r` (its proportions kept, centred), in `color`.
pub fn paint(ctx: &egui::Context, painter: &egui::Painter, r: Rect, color: Color32) {
    let Some(t) = texture(ctx) else { return };
    let [w, h] = t.size().map(|v| v as f32);
    let k = (r.width() / w).min(r.height() / h);
    let at = Rect::from_center_size(r.center(), vec2(w * k, h * k));
    painter.image(t.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
}
