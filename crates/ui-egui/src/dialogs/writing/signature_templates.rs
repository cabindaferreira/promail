//! Promail: ready-made signatures to start from (the signature editor's "Modelos…"), four
//! generic ones with pictures: a classic one with a logo, one with a photo, one with a coloured
//! band, and a modern one with contact and social icons. Each is HTML code as mail programs
//! show it (tables, styles in the tags, at most 600 points wide), filled from the account's
//! details (File › Info) where it has them, else with words that say what goes there. Its logo
//! and photo are placeholders, to be replaced by the person's own ("Escolher logótipo…").
//!
//! Promail's own words, in Portuguese only, as its other screens have them.

use std::collections::BTreeMap;

use egui::{Color32, RichText, Ui, vec2};

/// The colour the templates are drawn in (their icons are drawn in it too).
const ACCENT: &str = "#1F4E79";

/// The pictures they show, small PNGs kept with the program.
const LOGO: &[u8] = include_bytes!("../../look/signature/placeholder-logo.png");
const PHOTO: &[u8] = include_bytes!("../../look/signature/placeholder-photo.png");
const ICON_PHONE: &[u8] = include_bytes!("../../look/signature/icon-phone.png");
const ICON_MAIL: &[u8] = include_bytes!("../../look/signature/icon-mail.png");
const ICON_GLOBE: &[u8] = include_bytes!("../../look/signature/icon-globe.png");
const ICON_PIN: &[u8] = include_bytes!("../../look/signature/icon-pin.png");
const SOCIAL_LINKEDIN: &[u8] = include_bytes!("../../look/signature/social-linkedin.png");
const SOCIAL_FACEBOOK: &[u8] = include_bytes!("../../look/signature/social-facebook.png");
const SOCIAL_INSTAGRAM: &[u8] = include_bytes!("../../look/signature/social-instagram.png");
const SOCIAL_WHATSAPP: &[u8] = include_bytes!("../../look/signature/social-whatsapp.png");

/// The `alt` of a template's logo and of its photo: how they're found to be replaced.
pub(crate) const LOGO_ALT: &str = "Logótipo";
pub(crate) const PHOTO_ALT: &str = "Fotografia";
/// The most room a logo takes (points): a wider or taller one is shown smaller.
pub(crate) const LOGO_BOX: (u32, u32) = (180, 60);
/// A photo's side (points); its picture is twice that, for sharp screens.
pub(crate) const PHOTO_SIDE: u32 = 96;

/// A ready-made signature: its name, what it is, its look in the gallery, and its HTML.
pub(crate) struct SignatureTemplate {
    pub name: &'static str,
    pub about: &'static str,
    preview: &'static [u8],
    build: fn(&Details) -> String,
}

impl SignatureTemplate {
    /// Its HTML code, filled from `details` (as [`Details::from_map`] reads them).
    pub fn html(&self, details: &Details) -> String {
        (self.build)(details)
    }
}

pub(crate) const TEMPLATES: [SignatureTemplate; 4] = [
    SignatureTemplate {
        name: "Clássica com logótipo",
        about: "Logótipo à esquerda, contactos à direita, separados por uma linha.",
        preview: include_bytes!("../../look/signature/preview-classica.png"),
        build: classic,
    },
    SignatureTemplate {
        name: "Com fotografia",
        about: "Fotografia redonda ao lado do nome, cargo e contactos.",
        preview: include_bytes!("../../look/signature/preview-fotografia.png"),
        build: with_photo,
    },
    SignatureTemplate {
        name: "Faixa colorida",
        about: "Nome numa faixa de cor, contactos e logótipo por baixo.",
        preview: include_bytes!("../../look/signature/preview-faixa.png"),
        build: band,
    },
    SignatureTemplate {
        name: "Moderna minimalista",
        about: "Linhas simples, ícones de contacto e de redes sociais.",
        preview: include_bytes!("../../look/signature/preview-moderna.png"),
        build: modern,
    },
];

/// The person's details as a template shows them: theirs, else words saying what goes there.
#[derive(Clone, Debug, Default)]
pub(crate) struct Details {
    pub name: String,
    pub title: String,
    pub department: String,
    pub company: String,
    pub phone: String,
    /// A second number, only when both were given.
    pub mobile: Option<String>,
    pub email: String,
    pub address: String,
    pub website: String,
}

impl Details {
    /// From an account's details as the engine gives them (`name`, `title`, `department`,
    /// `phone`, `mobile`, `office`, `company`, `email`).
    pub fn from_map(d: &BTreeMap<String, String>) -> Details {
        let get = |k: &str| d.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let (phone, mobile) = match (get("phone"), get("mobile")) {
            (Some(p), Some(m)) if p != m => (p, Some(m)),
            (Some(p), _) => (p, None),
            (None, Some(m)) => (m, None),
            (None, None) => ("+244 900 000 000".to_string(), None),
        };
        Details {
            name: get("name").unwrap_or_else(|| "O seu nome".into()),
            title: get("title").unwrap_or_else(|| "Cargo".into()),
            department: get("department").unwrap_or_default(),
            company: get("company").unwrap_or_else(|| "Nome da empresa".into()),
            phone,
            mobile,
            email: get("email").unwrap_or_else(|| "nome@empresa.com".into()),
            address: get("office").unwrap_or_else(|| "Rua Exemplo, 123, Luanda".into()),
            website: "www.empresa.com".into(),
        }
    }

    /// The title, and the department after it when there's one.
    fn role(&self) -> String {
        if self.department.is_empty() { self.title.clone() } else { format!("{} · {}", self.title, self.department) }
    }
}

/// HTML's own characters written as text.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// A number as a `tel:` link takes it: its digits, and a `+` first.
fn tel(n: &str) -> String {
    let digits: String = n.chars().filter(char::is_ascii_digit).collect();
    if n.trim_start().starts_with('+') { format!("+{digits}") } else { digits }
}

/// A PNG as an `<img src>` keeps it in the HTML.
pub(crate) fn data_png(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", mailcraft_engine::model::base64::encode(png))
}

/// The table every template is in: no gaps, the font and size mail programs share.
const TABLE: &str = "<table cellpadding=\"0\" cellspacing=\"0\" border=\"0\" role=\"presentation\" style=\"border-collapse:collapse;";
const FONT: &str = "font-family:Arial,Helvetica,sans-serif;font-size:13px;line-height:1.45;color:#1F2937;";
const LINK: &str = "color:#1F2937;text-decoration:none;";

/// A line of contact: its icon (16 points), then its text, linked.
fn contact_row(icon: &[u8], alt: &str, text: &str, href: &str) -> String {
    format!(
        "<tr><td style=\"padding:2px 8px 2px 0;vertical-align:middle;\"><img src=\"{}\" width=\"16\" height=\"16\" alt=\"{alt}\" style=\"display:block;border:0;width:16px;height:16px;\"></td>\
         <td style=\"padding:2px 0;vertical-align:middle;\"><a href=\"{}\" style=\"{LINK}\">{}</a></td></tr>",
        data_png(icon),
        esc(href),
        esc(text)
    )
}

/// The contact lines: phone (and mobile), email, website, and the address when `address`.
fn contacts(d: &Details, address: bool) -> String {
    let mut rows = contact_row(ICON_PHONE, "Telefone", &d.phone, &format!("tel:{}", tel(&d.phone)));
    if let Some(m) = &d.mobile {
        rows.push_str(&contact_row(ICON_PHONE, "Telemóvel", m, &format!("tel:{}", tel(m))));
    }
    rows.push_str(&contact_row(ICON_MAIL, "E-mail", &d.email, &format!("mailto:{}", d.email)));
    rows.push_str(&contact_row(ICON_GLOBE, "Site", &d.website, &format!("https://{}", d.website)));
    if address {
        rows.push_str(&format!(
            "<tr><td style=\"padding:2px 8px 2px 0;vertical-align:middle;\"><img src=\"{}\" width=\"16\" height=\"16\" alt=\"Morada\" style=\"display:block;border:0;width:16px;height:16px;\"></td>\
             <td style=\"padding:2px 0;vertical-align:middle;color:#4B5563;\">{}</td></tr>",
            data_png(ICON_PIN),
            esc(&d.address)
        ));
    }
    format!("{TABLE}\">{rows}</table>")
}

/// The logo's `<img>`, shown `width` by `height`, in the room the template gives it
/// (`data-room`, kept for the next logo chosen; the placeholder fills it).
pub(crate) fn logo_tag(src: &str, width: u32, height: u32, room: (u32, u32)) -> String {
    format!(
        "<img src=\"{src}\" width=\"{width}\" height=\"{height}\" alt=\"{LOGO_ALT}\" data-room=\"{}x{}\" style=\"display:block;border:0;width:{width}px;height:{height}px;\">",
        room.0, room.1
    )
}

/// The room a logo's `<img>` (as [`logo_tag`] writes it) gives a logo: its `data-room`, else
/// its size, else [`LOGO_BOX`].
pub(crate) fn logo_room(tag: &str) -> (u32, u32) {
    let attr = |name: &str| {
        let lower = tag.to_ascii_lowercase();
        let at = lower.find(&format!(" {name}=\""))? + name.len() + 3;
        let end = lower.get(at..)?.find('"')? + at;
        tag.get(at..end).map(str::to_string)
    };
    let num = |v: Option<String>| v.and_then(|v| v.trim().trim_end_matches("px").parse::<u32>().ok()).filter(|n| (8..=600).contains(n));
    if let Some((w, h)) = attr("data-room").and_then(|r| r.split_once('x').map(|(w, h)| (w.to_string(), h.to_string())))
        && let (Some(w), Some(h)) = (num(Some(w)), num(Some(h)))
    {
        return (w, h);
    }
    match (num(attr("width")), num(attr("height"))) {
        (Some(w), Some(h)) => (w, h),
        _ => LOGO_BOX,
    }
}

/// The photo's `<img>`, round (its picture is round too, for those that don't round it).
pub(crate) fn photo_tag(src: &str) -> String {
    let s = PHOTO_SIDE;
    format!(
        "<img src=\"{src}\" width=\"{s}\" height=\"{s}\" alt=\"{PHOTO_ALT}\" style=\"display:block;border:0;width:{s}px;height:{s}px;border-radius:50%;\">"
    )
}

/// 1. The logo on the left, a line, the name and contacts on the right.
fn classic(d: &Details) -> String {
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr>\
         <td style=\"padding:4px 20px 4px 0;vertical-align:middle;\">{logo}</td>\
         <td style=\"padding:4px 0 4px 20px;border-left:2px solid {ACCENT};vertical-align:middle;\">\
         <div style=\"font-size:17px;font-weight:bold;color:{ACCENT};\">{name}</div>\
         <div style=\"color:#4B5563;\">{role}</div>\
         <div style=\"font-weight:bold;color:#1F2937;padding-bottom:8px;\">{company}</div>\
         {contacts}</td></tr></table>",
        logo = logo_tag(&data_png(LOGO), LOGO_BOX.0, LOGO_BOX.1, LOGO_BOX),
        name = esc(&d.name),
        role = esc(&d.role()),
        company = esc(&d.company),
        contacts = contacts(d, true),
    )
}

/// 2. A round photo beside the name, title and contacts.
fn with_photo(d: &Details) -> String {
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr>\
         <td style=\"padding:4px 18px 4px 0;vertical-align:middle;\">{photo}</td>\
         <td style=\"padding:4px 0;vertical-align:middle;\">\
         <div style=\"font-size:18px;font-weight:bold;color:#111827;\">{name}</div>\
         <div style=\"font-weight:bold;color:{ACCENT};\">{role}</div>\
         <div style=\"color:#6B7280;padding-bottom:6px;margin-bottom:6px;border-bottom:1px solid #E5E7EB;\">{company}</div>\
         {contacts}</td></tr></table>",
        photo = photo_tag(&data_png(PHOTO)),
        name = esc(&d.name),
        role = esc(&d.role()),
        company = esc(&d.company),
        contacts = contacts(d, false),
    )
}

/// 3. The name in a coloured band; the contacts and the logo under it.
fn band(d: &Details) -> String {
    format!(
        "{TABLE}{FONT}width:520px;max-width:600px;\" width=\"520\">\
         <tr><td bgcolor=\"{ACCENT}\" style=\"background-color:{ACCENT};padding:14px 20px;\">\
         <div style=\"font-size:19px;font-weight:bold;color:#FFFFFF;\">{name}</div>\
         <div style=\"font-size:13px;color:#D6E4F2;\">{role} &nbsp;|&nbsp; {company}</div></td></tr>\
         <tr><td style=\"padding:12px 20px;border:1px solid #E5E7EB;border-top:0;\">\
         {TABLE}width:100%;\" width=\"100%\"><tr>\
         <td style=\"vertical-align:middle;\">{contacts}</td>\
         <td align=\"right\" style=\"vertical-align:middle;padding-left:16px;\">{logo}</td>\
         </tr></table></td></tr></table>",
        name = esc(&d.name),
        role = esc(&d.role()),
        company = esc(&d.company),
        contacts = contacts(d, true),
        logo = logo_tag(&data_png(LOGO), 150, 50, (150, 50)),
    )
}

/// 4. Simple lines beside an accent bar, contact icons in one line, social icons under them.
fn modern(d: &Details) -> String {
    let item = |icon: &[u8], alt: &str, text: &str, href: &str| {
        format!(
            "<td style=\"padding:0 6px 0 0;vertical-align:middle;\"><img src=\"{}\" width=\"16\" height=\"16\" alt=\"{alt}\" style=\"display:block;border:0;width:16px;height:16px;\"></td>\
             <td style=\"padding:0 16px 0 0;vertical-align:middle;white-space:nowrap;\"><a href=\"{}\" style=\"{LINK}\">{}</a></td>",
            data_png(icon),
            esc(href),
            esc(text)
        )
    };
    let line = [
        item(ICON_PHONE, "Telefone", &d.phone, &format!("tel:{}", tel(&d.phone))),
        item(ICON_MAIL, "E-mail", &d.email, &format!("mailto:{}", d.email)),
        item(ICON_GLOBE, "Site", &d.website, &format!("https://{}", d.website)),
    ]
    .concat();
    let whatsapp = tel(d.mobile.as_deref().unwrap_or(&d.phone)).trim_start_matches('+').to_string();
    let social = [
        (SOCIAL_LINKEDIN, "LinkedIn", "https://www.linkedin.com/".to_string()),
        (SOCIAL_FACEBOOK, "Facebook", "https://www.facebook.com/".to_string()),
        (SOCIAL_INSTAGRAM, "Instagram", "https://www.instagram.com/".to_string()),
        (SOCIAL_WHATSAPP, "WhatsApp", format!("https://wa.me/{whatsapp}")),
    ]
    .iter()
    .map(|(icon, alt, href)| {
        format!(
            "<td style=\"padding:0 8px 0 0;\"><a href=\"{}\"><img src=\"{}\" width=\"24\" height=\"24\" alt=\"{alt}\" style=\"display:block;border:0;width:24px;height:24px;\"></a></td>",
            esc(href),
            data_png(icon)
        )
    })
    .collect::<String>();
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr><td style=\"border-left:3px solid {ACCENT};padding:2px 0 2px 14px;\">\
         <div style=\"font-size:17px;font-weight:bold;color:#111827;\">{name}</div>\
         <div style=\"color:#6B7280;\">{role}</div>\
         <div style=\"font-size:11px;font-weight:bold;letter-spacing:1px;text-transform:uppercase;color:{ACCENT};padding:2px 0 8px;\">{company}</div>\
         {TABLE}\"><tr>{line}</tr></table>\
         {TABLE}margin-top:10px;\"><tr>{social}</tr></table>\
         </td></tr></table>",
        name = esc(&d.name),
        role = esc(&d.role()),
        company = esc(&d.company),
    )
}

/// A logo chosen for a template: shown at most [`LOGO_BOX`] (its proportions kept, never
/// larger than it is), its picture twice that at most, as PNG. With its width and height as
/// shown, `None` when it isn't a picture.
pub(crate) fn fitted_logo(bytes: &[u8], room: (u32, u32)) -> Option<(Vec<u8>, u32, u32)> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let k = (room.0 as f32 / w as f32).min(room.1 as f32 / h as f32);
    let (sw, sh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
    // Twice the shown size for sharp screens, never more than it has.
    let (pw, ph) = if w >= sw * 2 { (sw * 2, sh * 2) } else { (w, h) };
    let small = if (pw, ph) == (w, h) { img } else { img.resize_exact(pw, ph, image::imageops::FilterType::Lanczos3) };
    let mut out = std::io::Cursor::new(Vec::new());
    small.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some((out.into_inner(), sw, sh))
}

/// A photo chosen for a template: its middle square, twice [`PHOTO_SIDE`], round (outside the
/// circle, nothing), as PNG.
pub(crate) fn round_photo(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let side = img.width().min(img.height()).max(1);
    let square = img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side);
    let px = PHOTO_SIDE * 2;
    let mut rgba = square.resize_exact(px, px, image::imageops::FilterType::Lanczos3).to_rgba8();
    let c = px as f32 / 2.0;
    for (x, y, p) in rgba.enumerate_pixels_mut() {
        let d = ((x as f32 + 0.5 - c).powi(2) + (y as f32 + 0.5 - c).powi(2)).sqrt();
        // A soft edge a pixel wide.
        let cover = (c - d + 0.5).clamp(0.0, 1.0);
        p[3] = (f32::from(p[3]) * cover).round() as u8;
    }
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba).write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// A template's look in the gallery, as a texture made once.
fn preview(ctx: &egui::Context, i: usize) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("promail-signature-template", i));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let bytes = TEMPLATES.get(i)?.preview;
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let t = ctx.load_texture(
        format!("signature-template-{i}"),
        egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// What the gallery asks: a template to use, or to be closed.
pub(crate) enum Picked {
    Template(usize),
    Close,
}

/// The gallery: the four templates in two rows, each with its look, name, what it is and a
/// button to use it. `enabled`: whether one can be used now (the signature being edited can
/// be kept first).
pub(crate) fn gallery(ui: &mut Ui, t: &crate::theme::Tokens, enabled: bool) -> Option<Picked> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new("Modelos de assinatura").font(crate::theme::semibold(crate::sizes::BODY)).color(t.text));
        if ui.button("Fechar").on_hover_text("Voltar à assinatura sem usar um modelo").clicked() {
            picked = Some(Picked::Close);
        }
    });
    ui.label(
        RichText::new("Escolha um modelo: é preenchido com os seus dados (Ficheiro › Informações) e fica numa assinatura nova. Depois pode trocar o logótipo ou a fotografia e editar o código.")
            .color(t.dim)
            .small(),
    );
    ui.add_space(6.0);
    let gap = 10.0;
    let card_w = ((ui.available_width() - gap) / 2.0).floor();
    let shot_h = 110.0;
    for row in TEMPLATES.chunks(2).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (j, tpl) in row.1.iter().enumerate() {
                let i = row.0 * 2 + j;
                ui.allocate_ui(vec2(card_w, 0.0), |ui| {
                    egui::Frame::new().stroke(egui::Stroke::new(1.0, t.border)).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(
                        ui,
                        |ui| {
                            ui.set_width(card_w - 18.0);
                            // Its look, on white as in a message, as large as fits.
                            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), shot_h), egui::Sense::hover());
                            ui.painter().rect_filled(r, 4.0, Color32::WHITE);
                            if let Some(tex) = preview(ui.ctx(), i) {
                                let [w, h] = tex.size().map(|v| v as f32);
                                let k = ((r.width() - 8.0) / w).min((r.height() - 8.0) / h).min(1.0);
                                let at = egui::Rect::from_center_size(r.center(), vec2(w * k, h * k));
                                ui.painter().image(
                                    tex.id(),
                                    at,
                                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            ui.add_space(4.0);
                            ui.label(RichText::new(tpl.name).font(crate::theme::semibold(crate::sizes::BODY)).color(t.text));
                            ui.add(egui::Label::new(RichText::new(tpl.about).color(t.dim).small()).wrap());
                            ui.add_space(2.0);
                            if ui.add_enabled(enabled, egui::Button::new("Usar este modelo")).clicked() {
                                picked = Some(Picked::Template(i));
                            }
                        },
                    );
                });
            }
        });
        ui.add_space(gap);
    }
    picked
}
