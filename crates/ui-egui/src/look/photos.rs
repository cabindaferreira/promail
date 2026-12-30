//! People's photos in their avatars' place (issue #223): the person's photo as the session knows
//! it (their contact's, or their organisation's), cropped to the circle; their initials while
//! there's none. Who was shown is noted, for the session to ask after their photos as the frame
//! ends ([`take_shown`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use egui::{Color32, Pos2, Rect, Ui, pos2, vec2};
use promail_engine::Session;

use super::widgets;

/// The most photos kept as pictures for drawing, and people noted in a frame.
const MAX_TEXTURES: usize = 300;
const MAX_SHOWN: usize = 200;
/// The size photos are decoded at (they're drawn at most 72 points across).
const DECODED: u32 = 160;

/// The photos drawn, as pictures, by address: the photo each was made from (to tell when it
/// changes), and the picture (`None`: it couldn't be read).
#[derive(Default)]
struct Kept {
    textures: HashMap<String, Picture>,
    shown: Vec<String>,
}

struct Picture {
    made_of: Arc<[u8]>,
    texture: Option<egui::TextureHandle>,
    /// A logo cut out of nothing (its corners are clear): drawn whole on a white ground.
    cut_out: bool,
}

type Shared = Arc<Mutex<Kept>>;

fn kept(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Shared>(egui::Id::unique("people-photos")).clone())
}

/// Whether a picture's corners are clear.
pub(crate) fn cut_out(i: &egui::ColorImage) -> bool {
    let [w, h] = i.size;
    let at = |x: usize, y: usize| i.pixels.get(y * w + x).is_some_and(|p| p.a() < 128);
    w > 1 && h > 1 && [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().filter(|(x, y)| at(*x, *y)).count() >= 2
}

/// The corners of a picture `radius` across from its middle: a circle, or a rounded square.
fn corners(s: &Session, radius: f32) -> f32 {
    if s.prefs.photo_shape == "rounded" { (radius * 0.45).round() } else { radius }
}

/// A person's avatar: their photo where there's one, else `initials` on `color`.
pub fn avatar(ui: &Ui, s: &Session, center: Pos2, radius: f32, email: &str, initials: &str, color: Color32) {
    let photo = (!email.trim().is_empty()).then(|| s.photo(email)).flatten();
    let shared = kept(ui.ctx());
    let texture = {
        let Ok(mut k) = shared.lock() else {
            return lettered(ui, s, center, radius, initials, color);
        };
        if k.shown.len() < MAX_SHOWN && !email.trim().is_empty() && !k.shown.iter().any(|e| e.eq_ignore_ascii_case(email)) {
            k.shown.push(email.trim().to_string());
        }
        match photo {
            None => None,
            Some(photo) => {
                let key = email.trim().to_lowercase();
                let fresh = k.textures.get(&key).is_some_and(|p| Arc::ptr_eq(&p.made_of, &photo));
                if !fresh {
                    if k.textures.len() >= MAX_TEXTURES {
                        k.textures.clear();
                    }
                    let limit = ui.ctx().input(|i| i.max_texture_side).try_into().unwrap_or(u32::MAX);
                    let mut clear = false;
                    let tex = crate::reading::decode_pixels(&photo, DECODED, limit).map(|(image, filter)| {
                        clear = cut_out(&image);
                        ui.ctx().load_texture(
                            format!("photo:{key}"),
                            image,
                            egui::TextureOptions { magnification: egui::TextureFilter::Linear, ..filter },
                        )
                    });
                    k.textures.insert(key.clone(), Picture { made_of: photo, texture: tex, cut_out: clear });
                }
                k.textures.get(&key).and_then(|p| Some((p.texture.clone()?, p.cut_out)))
            }
        }
    };
    match texture {
        Some((tex, true)) => on_white(ui, &tex, center, radius, corners(s, radius)),
        Some((tex, false)) => cornered(ui, &tex, center, radius, corners(s, radius)),
        None => lettered(ui, s, center, radius, initials, color),
    }
}

/// The initials, in the shape chosen.
fn lettered(ui: &Ui, s: &Session, center: Pos2, radius: f32, initials: &str, color: Color32) {
    if s.prefs.photo_shape != "rounded" {
        return widgets::avatar(ui, center, radius, initials, color);
    }
    let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    ui.painter().rect_filled(rect, corners(s, radius), color);
    ui.painter().text(center, egui::Align2::CENTER_CENTER, initials, crate::theme::semibold(radius * 0.8), Color32::WHITE);
}

/// A logo with no ground of its own: whole, on white, in either theme.
fn on_white(ui: &Ui, tex: &egui::TextureHandle, center: Pos2, radius: f32, corner: f32) {
    let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    let line = egui::Stroke::new(1.0, Color32::from_gray(0xDD));
    ui.painter().rect(rect, corner, Color32::WHITE, line, egui::StrokeKind::Inside);
    let [w, h] = tex.size().map(|v| v.max(1) as f32);
    let most = radius * 1.36;
    let size = vec2(w, h) * (most / w.max(h));
    egui::Image::new((tex.id(), size)).paint_at(ui, Rect::from_center_size(center, size));
}

/// A photo in a circle: the middle of one that isn't square, as much as fills it.
pub fn round(ui: &Ui, tex: &egui::TextureHandle, center: Pos2, radius: f32) {
    cornered(ui, tex, center, radius, radius);
}

fn cornered(ui: &Ui, tex: &egui::TextureHandle, center: Pos2, radius: f32, corner: f32) {
    let rect = Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0));
    let [w, h] = tex.size().map(|v| v.max(1) as f32);
    let uv = if w > h {
        let cut = (1.0 - h / w) / 2.0;
        Rect::from_min_max(pos2(cut, 0.0), pos2(1.0 - cut, 1.0))
    } else {
        let cut = (1.0 - w / h) / 2.0;
        Rect::from_min_max(pos2(0.0, cut), pos2(1.0, 1.0 - cut))
    };
    egui::Image::new((tex.id(), rect.size())).uv(uv).corner_radius(corner).paint_at(ui, rect);
}

/// A photo as a picture to draw, made once for the bytes it's given (`name`: one of its own for
/// each place that draws one); `None` when it can't be read.
pub fn texture_of(ui: &Ui, name: &str, photo: &Arc<[u8]>) -> Option<egui::TextureHandle> {
    type One = Arc<Mutex<Option<(Arc<[u8]>, Option<egui::TextureHandle>)>>>;
    let one = ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<One>(egui::Id::unique("photo-texture").with(name)).clone());
    let mut k = one.lock().ok()?;
    if !k.as_ref().is_some_and(|(made_of, _)| Arc::ptr_eq(made_of, photo)) {
        let limit = ui.ctx().input(|i| i.max_texture_side).try_into().unwrap_or(u32::MAX);
        let tex = crate::reading::decode_pixels(photo, DECODED, limit).map(|(image, filter)| {
            ui.ctx().load_texture(format!("photo:{name}"), image, egui::TextureOptions { magnification: egui::TextureFilter::Linear, ..filter })
        });
        *k = Some((photo.clone(), tex));
    }
    k.as_ref().and_then(|(_, t)| t.clone())
}

/// Who was shown since this was last asked: the session asks after their photos.
pub fn take_shown(ctx: &egui::Context) -> Vec<String> {
    kept(ctx).lock().map(|mut k| std::mem::take(&mut k.shown)).unwrap_or_default()
}
