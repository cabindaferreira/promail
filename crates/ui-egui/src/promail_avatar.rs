//! Promail: an account's round picture (as eM Client shows one on each mailbox), the same
//! wherever accounts are shown: the folder pane's mailboxes, the top bar, File › Info. In order:
//! the photo chosen for the account, else its address's photo from the internet (Gravatar,
//! Libravatar, its company's logo, as senders' are found), else its initials in its colour.

use std::sync::Arc;

use egui::{Color32, Pos2, Response, Sense, Ui, vec2};
use image::ImageEncoder as _;
use mailcraft_engine::Session;
use mailcraft_engine::model::AccountConfig;

use crate::{photos, theme};

/// Where an account's picture comes from.
#[derive(Clone, Debug)]
pub enum AccountAvatar {
    /// The photo chosen for it (its mailbox's menu, or File › Info).
    Chosen(Arc<[u8]>),
    /// Its address's photo, as found for senders.
    Web(Arc<[u8]>),
    /// Its initials, on its colour.
    Initials { letters: String, color: Color32 },
}

/// The picture account `c` is shown with now.
pub fn account_avatar_source(s: &Session, c: &AccountConfig) -> AccountAvatar {
    if let Some(p) = s.account_photo(&c.id) {
        return AccountAvatar::Chosen(p);
    }
    if !c.email.trim().is_empty()
        && let Some(p) = s.photo(&c.email)
    {
        return AccountAvatar::Web(p);
    }
    AccountAvatar::Initials { letters: initials(c), color: theme::account_color(c.color) }
}

/// An account's initials: of its name, else of its address.
pub fn initials(c: &AccountConfig) -> String {
    crate::promail_topbar::initials(&c.name, &c.email)
}

/// Account `c`'s picture, round, `radius` across from `center`. Its address is noted as shown,
/// for its photo to be looked for on the internet as a sender's is.
pub fn paint_account_avatar(ui: &Ui, s: &Session, c: &AccountConfig, center: Pos2, radius: f32) {
    if let AccountAvatar::Chosen(p) = account_avatar_source(s, c)
        && let Some(tex) = photos::texture_of(ui, &format!("account:{}", c.id), &p)
    {
        photos::round(ui, &tex, center, radius);
        return;
    }
    photos::avatar(ui, s, center, radius, &c.email, &initials(c), theme::account_color(c.color));
}

/// Account `c`'s picture in a square `size` across, laid out as a widget.
pub fn account_avatar(ui: &mut Ui, s: &Session, c: &AccountConfig, size: f32) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_account_avatar(ui, s, c, r.center(), size / 2.0);
    resp
}

/// A picture file as an account's photo: turned the way its camera says, its middle square,
/// at most [`mailcraft_engine::ACCOUNT_PHOTO_SIDE`] pixels across, as PNG; `None` when it isn't
/// a picture Promail reads.
pub fn photo_for_account(data: &[u8]) -> Option<Vec<u8>> {
    let side_max = mailcraft_engine::ACCOUNT_PHOTO_SIDE;
    let (img, _) = crate::reading::decode_pixels(data, side_max * 2, side_max * 4)?;
    let [w, h] = img.size;
    let (w, h) = (u32::try_from(w).ok()?, u32::try_from(h).ok()?);
    let rgba: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    let full = image::RgbaImage::from_raw(w, h, rgba)?;
    let side = w.min(h).max(1);
    let square = image::imageops::crop_imm(&full, (w - side) / 2, (h - side) / 2, side, side).to_image();
    let out_side = side.min(side_max);
    let small = if out_side == side { square } else { image::imageops::resize(&square, out_side, out_side, image::imageops::FilterType::Lanczos3) };
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out).write_image(small.as_raw(), out_side, out_side, image::ExtendedColorType::Rgba8).ok()?;
    (!out.is_empty()).then_some(out)
}
