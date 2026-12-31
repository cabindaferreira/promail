//! Promail: ready-made signatures to start from (the signature editor's "Modelos…"): eight
//! contemporary ones, from a single discreet line for replies to a corporate one with a legal
//! notice, in a colour chosen among a few. Each is HTML code as mail programs show it (tables,
//! styles in the tags only, no classes, no web fonts, at most 600 points wide; colours that read
//! on a dark background too), filled from the account's details (File › Info) where it has them,
//! else with words that say what goes there. Its logo and photo are placeholders, to be
//! replaced by the person's own ("Escolher logótipo…"); its icons are drawn in the colour chosen.
//!
//! Promail's own words, in Portuguese only, as its other screens have them.

use std::collections::BTreeMap;

use egui::{Color32, RichText, Sense, Ui, vec2};

/// The colours a template can be drawn in: its name and the colour.
pub(crate) const ACCENTS: [(&str, [u8; 3]); 6] = [
    ("Azul-marinho", [0x1F, 0x4E, 0x79]),
    ("Vermelho Procenter", [0xC8, 0x10, 0x1E]),
    ("Verde-petróleo", [0x0F, 0x76, 0x6E]),
    ("Grafite", [0x37, 0x41, 0x51]),
    ("Violeta", [0x6D, 0x28, 0xD9]),
    ("Laranja", [0xC2, 0x41, 0x0C]),
];

/// The colour the bundled icons are drawn in, made the one chosen as a template is filled.
const ICONS_IN: [u8; 3] = [0x1F, 0x4E, 0x79];
/// The colour the gallery's pictures of the templates are drawn in (`promail/assinaturas`), made
/// the one chosen as they're shown: far from any grey, so text is never taken for it.
pub(crate) const PREVIEW_KEY: [u8; 3] = [0xFF, 0x00, 0xFF];

/// The pictures they show, small PNGs kept with the program.
use promail_engine::{STAND_IN_LOGO as LOGO, STAND_IN_PHOTO as PHOTO};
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

/// The legal notice the corporate template ends with.
pub(crate) const DISCLAIMER: &str = "Esta mensagem e os seus anexos são confidenciais e destinam-se exclusivamente ao destinatário. \
     Se a recebeu por engano, informe o remetente e elimine-a. Antes de imprimir, pense no ambiente.";

/// A ready-made signature: its name, what it is, its look in the gallery, and its HTML.
pub(crate) struct SignatureTemplate {
    pub name: &'static str,
    pub about: &'static str,
    /// Its picture's name (`look/signature/preview-<key>.png`).
    key: &'static str,
    preview: &'static [u8],
    build: fn(&Details, Accent) -> String,
}

impl SignatureTemplate {
    /// Its HTML code, filled from `details` (as [`Details::from_map`] reads them), in `accent`.
    pub fn html(&self, details: &Details, accent: Accent) -> String {
        (self.build)(details, accent)
    }

    /// Its look in the gallery, as PNG, drawn in [`PREVIEW_KEY`].
    pub fn preview_png(&self) -> &'static [u8] {
        self.preview
    }

    /// Whether it has icons of social pages.
    pub fn has_socials(&self) -> bool {
        matches!(self.key, "cartao" | "colunas")
    }

    /// The name of its look's picture: `preview-<this>.png`.
    pub fn preview_name(&self) -> &'static str {
        self.key
    }
}

pub(crate) const TEMPLATES: [SignatureTemplate; 8] = [
    SignatureTemplate {
        name: "Minimalista",
        about: "Nome, cargo e um traço de cor; os contactos numa só linha, sem imagens.",
        key: "minimalista",
        preview: include_bytes!("../../look/signature/preview-minimalista.png"),
        build: minimal,
    },
    SignatureTemplate {
        name: "Barra de cor",
        about: "Uma barra vertical na cor escolhida e os contactos com ícones.",
        key: "barra",
        preview: include_bytes!("../../look/signature/preview-barra.png"),
        build: bar,
    },
    SignatureTemplate {
        name: "Cartão com fotografia",
        about: "Fotografia redonda, nome, cargo, contactos e redes sociais.",
        key: "cartao",
        preview: include_bytes!("../../look/signature/preview-cartao.png"),
        build: card,
    },
    SignatureTemplate {
        name: "Logótipo e divisória",
        about: "O logótipo à esquerda, uma divisória fina e os contactos à direita.",
        key: "logotipo",
        preview: include_bytes!("../../look/signature/preview-logotipo.png"),
        build: logo_divider,
    },
    SignatureTemplate {
        name: "Compacta para respostas",
        about: "Uma só linha discreta, para respostas e reencaminhamentos.",
        key: "compacta",
        preview: include_bytes!("../../look/signature/preview-compacta.png"),
        build: compact,
    },
    SignatureTemplate {
        name: "Destaque com botão",
        about: "Nome em destaque, logótipo e um botão que leva ao site.",
        key: "destaque",
        preview: include_bytes!("../../look/signature/preview-destaque.png"),
        build: banner,
    },
    SignatureTemplate {
        name: "Duas colunas e redes",
        about: "Nome e redes sociais à esquerda, contactos e morada à direita.",
        key: "colunas",
        preview: include_bytes!("../../look/signature/preview-colunas.png"),
        build: two_columns,
    },
    SignatureTemplate {
        name: "Corporativa com aviso legal",
        about: "Logótipo, contactos, morada e um aviso de confidencialidade.",
        key: "corporativa",
        preview: include_bytes!("../../look/signature/preview-corporativa.png"),
        build: corporate,
    },
];

/// A template's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Accent(pub [u8; 3]);

impl Default for Accent {
    fn default() -> Accent {
        Accent(ACCENTS[0].1)
    }
}

impl Accent {
    /// Colour `i` of [`ACCENTS`] (the first, past the end).
    pub fn nth(i: usize) -> Accent {
        Accent(ACCENTS.get(i).unwrap_or(&ACCENTS[0]).1)
    }

    /// As HTML writes it.
    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    /// It, `share` (0…1) of the way to white: a light tint of it.
    pub fn tint(self, share: f32) -> String {
        Accent(mix(self.0, [255; 3], share)).hex()
    }
}

/// `a` moved `share` of the way to `b`.
fn mix(a: [u8; 3], b: [u8; 3], share: f32) -> [u8; 3] {
    let s = share.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * s).round().clamp(0.0, 255.0) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// How much of `from` a pixel `p` is, laid on white (0: white, 1: `from` itself): `None` for
/// one more than `off` away from that (text in grey, a photo; any, with no `off`).
fn share_of(p: [u8; 3], from: [u8; 3], off: Option<f32>) -> Option<f32> {
    let v = from.map(|c| 255.0 - f32::from(c));
    let d = p.map(|c| 255.0 - f32::from(c));
    let vv: f32 = v.iter().map(|x| x * x).sum();
    if vv < 1.0 {
        return None;
    }
    let k = (d[0] * v[0] + d[1] * v[1] + d[2] * v[2]) / vv;
    let away: f32 = (0..3).map(|i| (d[i] - k * v[i]).powi(2)).sum::<f32>().sqrt();
    (off.is_none_or(|off| away <= off) && k > 0.01).then_some(k.clamp(0.0, 1.0))
}

/// The pixels of `img` drawn in `from` (and its tints on white) drawn in `to` instead: those
/// at most `off` away from them (a picture in which text is grey), or all (`None`: an icon in
/// that colour alone, white in it).
pub(crate) fn recolour(img: &mut image::RgbaImage, from: [u8; 3], to: [u8; 3], off: Option<f32>) {
    if from == to {
        return;
    }
    for p in img.pixels_mut() {
        if p[3] == 0 {
            continue;
        }
        if let Some(k) = share_of([p[0], p[1], p[2]], from, off) {
            let [r, g, b] = mix([255; 3], to, k);
            *p = image::Rgba([r, g, b, p[3]]);
        }
    }
}

/// How far from the key colour a pixel of the gallery's pictures may be and still be of it.
pub(crate) const PREVIEW_OFF: f32 = 3.0;

/// A bundled icon (drawn in [`ICONS_IN`]) in `accent`, as PNG.
fn icon_in(png: &[u8], accent: Accent) -> Vec<u8> {
    if accent.0 == ICONS_IN {
        return png.to_vec();
    }
    let Ok(img) = image::load_from_memory_with_format(png, image::ImageFormat::Png) else { return png.to_vec() };
    let mut rgba = img.to_rgba8();
    recolour(&mut rgba, ICONS_IN, accent.0, None);
    let mut out = std::io::Cursor::new(Vec::new());
    match image::DynamicImage::ImageRgba8(rgba).write_to(&mut out, image::ImageFormat::Png) {
        Ok(()) => out.into_inner(),
        Err(_) => png.to_vec(),
    }
}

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
    /// The person's or company's pages; one not given has no icon.
    pub linkedin: String,
    pub facebook: String,
    pub instagram: String,
}

/// Mail services whose domain is no one's website.
const FREE_MAIL: [&str; 12] = [
    "gmail.com",
    "googlemail.com",
    "hotmail.com",
    "outlook.com",
    "outlook.pt",
    "live.com",
    "msn.com",
    "yahoo.com",
    "icloud.com",
    "me.com",
    "proton.me",
    "protonmail.com",
];

impl Details {
    /// From an account's details as the engine gives them (`name`, `title`, `department`,
    /// `phone`, `mobile`, `office`, `company`, `email`). The website is the address's domain's,
    /// a company's (not a free mail service's).
    pub fn from_map(d: &BTreeMap<String, String>) -> Details {
        let get = |k: &str| d.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let (phone, mobile) = match (get("phone"), get("mobile")) {
            (Some(p), Some(m)) if p != m => (p, Some(m)),
            (Some(p), _) => (p, None),
            (None, Some(m)) => (m, None),
            (None, None) => ("+244 900 000 000".to_string(), None),
        };
        let email = get("email").unwrap_or_else(|| crate::say("nome@empresa.com").into());
        let domain = email.rsplit_once('@').map(|(_, d)| d.trim().to_lowercase()).filter(|d| {
            d.contains('.')
                && !FREE_MAIL.contains(&d.as_str())
                && !d.starts_with("yahoo.")
                && d.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        });
        Details {
            name: get("name").unwrap_or_else(|| crate::say("O seu nome").into()),
            title: get("title").unwrap_or_else(|| crate::say("Cargo").into()),
            department: get("department").unwrap_or_default(),
            company: get("company").unwrap_or_else(|| crate::say("Nome da empresa").into()),
            phone,
            mobile,
            email,
            address: get("office").unwrap_or_else(|| crate::say("Rua Exemplo, 123, Luanda").into()),
            website: domain.map_or_else(|| "www.empresa.com".into(), |d| format!("www.{}", d.trim_start_matches("www."))),
            linkedin: "www.linkedin.com".into(),
            facebook: "www.facebook.com".into(),
            instagram: "www.instagram.com".into(),
        }
    }

    /// As [`Details::from_map`], but what isn't known is left out: the words that say what goes
    /// there ("Cargo", a made-up number) were sent to customers.
    pub fn known(d: &BTreeMap<String, String>) -> Details {
        let get = |k: &str| d.get(k).map(|v| v.trim().to_string()).unwrap_or_default();
        let page = |k: &str| get(k).trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_string();
        let mut out = Details::from_map(d);
        if get("phone").is_empty() && get("mobile").is_empty() {
            out.phone.clear();
        }
        for (key, slot) in [("name", &mut out.name), ("title", &mut out.title), ("company", &mut out.company), ("office", &mut out.address)] {
            if get(key).is_empty() {
                slot.clear();
            }
        }
        if out.website == "www.empresa.com" {
            out.website.clear();
        }
        if !page("website").is_empty() {
            out.website = page("website");
        }
        (out.linkedin, out.facebook, out.instagram) = (page("linkedin"), page("facebook"), page("instagram"));
        out
    }

    /// The title, and the department after it when there's one.
    fn role(&self) -> String {
        [&self.title, &self.department].into_iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join(" · ")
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
    format!("data:image/png;base64,{}", promail_engine::model::base64::encode(png))
}

/// The table every template is in: no gaps, the fonts every computer has.
const TABLE: &str = "<table cellpadding=\"0\" cellspacing=\"0\" border=\"0\" role=\"presentation\" style=\"border-collapse:collapse;";
const FONT: &str = "font-family:'Segoe UI',Arial,Helvetica,sans-serif;font-size:13px;line-height:1.45;color:#374151;";
/// Its colours: a name, text, quieter text, and lines; greys that read on white and on dark.
const NAME: &str = "#111827";
const TEXT: &str = "#374151";
const MUTED: &str = "#6B7280";
const LINE: &str = "#D1D5DB";
const LINK: &str = "color:#374151;text-decoration:none;";

/// A picture's `<img>`, `side` points square.
fn img(png: &[u8], alt: &str, side: u32) -> String {
    format!(
        "<img src=\"{}\" width=\"{side}\" height=\"{side}\" alt=\"{alt}\" style=\"display:block;border:0;width:{side}px;height:{side}px;\">",
        data_png(png)
    )
}

/// `text` in a `<div>` of this style; nothing where there's no text.
fn line(style: &str, text: &str) -> String {
    if text.is_empty() { String::new() } else { format!("<div style=\"{style}\">{}</div>", esc(text)) }
}

/// The role and the company (in `accent`, bold) in a line, a dot between when there are both.
fn role_and_company(d: &Details, colour: &str, accent: Accent) -> String {
    let company = if d.company.is_empty() {
        String::new()
    } else {
        format!("<span style=\"color:{};font-weight:bold;\">{}</span>", accent.hex(), esc(&d.company))
    };
    let parts: Vec<String> = [esc(&d.role()), company].into_iter().filter(|p| !p.is_empty()).collect();
    if parts.is_empty() { String::new() } else { format!("<div style=\"color:{colour};\">{}</div>", parts.join(" &nbsp;·&nbsp; ")) }
}

/// The ways of reaching the person, in order: (icon, its name, a letter, the text, its link).
fn ways(d: &Details) -> Vec<(&'static [u8], &'static str, &'static str, String, String)> {
    let mut out = vec![(ICON_PHONE, crate::say("Telefone"), "T", d.phone.clone(), format!("tel:{}", tel(&d.phone)))];
    if let Some(m) = &d.mobile {
        out.push((ICON_PHONE, crate::say("Telemóvel"), "M", m.clone(), format!("tel:{}", tel(m))));
    }
    out.push((ICON_MAIL, crate::say("E-mail"), "E", d.email.clone(), format!("mailto:{}", d.email)));
    out.push((ICON_GLOBE, crate::say("Site"), "W", d.website.clone(), format!("https://{}", d.website)));
    out.retain(|(.., text, _)| !text.is_empty());
    out
}

/// The contact lines, each its icon (16 points, in `accent`) then its text, linked; the address
/// last when `address`.
fn icon_rows(d: &Details, accent: Accent, address: bool) -> String {
    let row = |icon: &[u8], alt: &str, inner: String| {
        format!(
            "<tr><td style=\"padding:3px 10px 3px 0;vertical-align:middle;\">{}</td><td style=\"padding:3px 0;vertical-align:middle;\">{inner}</td></tr>",
            img(&icon_in(icon, accent), alt, 16)
        )
    };
    let mut rows: String = ways(d)
        .into_iter()
        .map(|(icon, alt, _, text, href)| row(icon, alt, format!("<a href=\"{}\" style=\"{LINK}\">{}</a>", esc(&href), esc(&text))))
        .collect();
    if address && !d.address.is_empty() {
        rows.push_str(&row(ICON_PIN, crate::say("Morada"), format!("<span style=\"color:{MUTED};\">{}</span>", esc(&d.address))));
    }
    format!("{TABLE}\">{rows}</table>")
}

/// The contact lines, each a letter in `accent` (T, M, E, W) then its text, linked.
fn letter_rows(d: &Details, accent: Accent) -> String {
    let rows: String = ways(d)
        .into_iter()
        .map(|(_, _, letter, text, href)| {
            format!(
                "<tr><td style=\"padding:2px 10px 2px 0;vertical-align:middle;font-size:12px;font-weight:bold;color:{};\">{letter}</td>\
                 <td style=\"padding:2px 0;vertical-align:middle;\"><a href=\"{}\" style=\"{LINK}\">{}</a></td></tr>",
                accent.hex(),
                esc(&href),
                esc(&text)
            )
        })
        .collect();
    format!("{TABLE}\">{rows}</table>")
}

/// The contacts in a line: each its letter in `accent`, then its text, linked, apart.
fn letter_line(d: &Details, accent: Accent) -> String {
    ways(d)
        .into_iter()
        .map(|(_, _, letter, text, href)| {
            format!(
                "<span style=\"font-weight:bold;color:{};\">{letter}</span>&nbsp;<a href=\"{}\" style=\"{LINK}\">{}</a>",
                accent.hex(),
                esc(&href),
                esc(&text)
            )
        })
        .collect::<Vec<_>>()
        .join("&nbsp;&nbsp;&nbsp;")
}

/// Social icons (24 points, in `accent`), each a link, in a row.
fn socials(d: &Details, accent: Accent) -> String {
    let whatsapp = tel(d.mobile.as_deref().unwrap_or(&d.phone)).trim_start_matches('+').to_string();
    let cells: String = [
        (SOCIAL_LINKEDIN, "LinkedIn", format!("https://{}", d.linkedin)),
        (SOCIAL_FACEBOOK, "Facebook", format!("https://{}", d.facebook)),
        (SOCIAL_INSTAGRAM, "Instagram", format!("https://{}", d.instagram)),
        (SOCIAL_WHATSAPP, "WhatsApp", format!("https://wa.me/{whatsapp}")),
    ]
    .iter()
    // One with no page, or no number, isn't shown: it led nowhere.
    .filter(|(.., href)| !href.ends_with('/'))
    .map(|(icon, alt, href)| format!("<td style=\"padding:0 6px 0 0;\"><a href=\"{}\">{}</a></td>", esc(href), img(&icon_in(icon, accent), alt, 24)))
    .collect();
    format!("{TABLE}\"><tr>{cells}</tr></table>")
}

/// A short line of colour, `width` by `height` points, as tables draw one in every program.
fn rule(accent: &str, width: u32, height: u32) -> String {
    format!(
        "{TABLE}\" width=\"{width}\"><tr><td bgcolor=\"{accent}\" height=\"{height}\" style=\"width:{width}px;height:{height}px;line-height:{height}px;font-size:0;background-color:{accent};\">&nbsp;</td></tr></table>"
    )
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

/// The placeholder logo in a room `room`.
fn logo(room: (u32, u32)) -> String {
    logo_tag(&data_png(LOGO), room.0, room.1, room)
}

/// The photo's `<img>`, round (its picture is round too, for those that don't round it).
pub(crate) fn photo_tag(src: &str) -> String {
    let s = PHOTO_SIDE;
    format!(
        "<img src=\"{src}\" width=\"{s}\" height=\"{s}\" alt=\"{PHOTO_ALT}\" style=\"display:block;border:0;width:{s}px;height:{s}px;border-radius:50%;\">"
    )
}

/// The name, as most templates write it: `size` points, bold.
fn name_line(d: &Details, size: u32, colour: &str) -> String {
    format!("<div style=\"font-size:{size}px;font-weight:bold;line-height:1.25;color:{colour};\">{}</div>", esc(&d.name))
}

/// 1. The name, the role and company, a short line of colour, the contacts in a line.
fn minimal(d: &Details, a: Accent) -> String {
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr><td style=\"padding:0;\">\
         {name}\
         {about}\
         </td></tr>\
         <tr><td style=\"padding:8px 0;\">{rule}</td></tr>\
         <tr><td style=\"padding:0;font-size:12px;\">{line}</td></tr></table>",
        name = name_line(d, 16, NAME),
        about = role_and_company(d, MUTED, a),
        rule = rule(&a.hex(), 40, 2),
        line = letter_line(d, a),
    )
}

/// 2. A bar of colour down the left; beside it the name, role, company and contacts with icons.
fn bar(d: &Details, a: Accent) -> String {
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr>\
         <td width=\"4\" bgcolor=\"{accent}\" style=\"width:4px;background-color:{accent};font-size:0;line-height:0;\">&nbsp;</td>\
         <td style=\"padding:2px 0 2px 16px;vertical-align:top;\">\
         {name}\
         {role}{company}\
         {contacts}</td></tr></table>",
        accent = a.hex(),
        name = name_line(d, 18, NAME),
        role = line(&format!("color:{TEXT};"), &d.role()),
        company = line(
            &format!("font-size:11px;font-weight:bold;letter-spacing:1px;text-transform:uppercase;color:{};padding:2px 0 8px;", a.hex()),
            &d.company
        ),
        contacts = icon_rows(d, a, false),
    )
}

/// 3. A round photo; beside it the name, role in colour, company, a short line, contacts with
///    icons and the social icons.
fn card(d: &Details, a: Accent) -> String {
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr>\
         <td width=\"116\" style=\"width:116px;padding:0 20px 0 0;vertical-align:top;\">{photo}</td>\
         <td style=\"padding:0;vertical-align:top;\">\
         {name}\
         {role}{company}\
         <div style=\"padding:8px 0;\">{rule}</div>\
         {contacts}\
         <div style=\"padding-top:8px;\">{socials}</div>\
         </td></tr></table>",
        photo = photo_tag(&data_png(PHOTO)),
        name = name_line(d, 18, NAME),
        role = line(&format!("font-weight:bold;color:{};", a.hex()), &d.role()),
        company = line(&format!("color:{MUTED};"), &d.company),
        rule = rule(&a.hex(), 32, 2),
        contacts = icon_rows(d, a, false),
        socials = socials(d, a),
    )
}

/// 4. The logo, a thin grey divider, then the name in colour, role, company and lettered
///    contacts.
fn logo_divider(d: &Details, a: Accent) -> String {
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr>\
         <td style=\"padding:0 20px 0 0;vertical-align:middle;\">{logo}</td>\
         <td width=\"1\" bgcolor=\"{LINE}\" style=\"width:1px;background-color:{LINE};font-size:0;line-height:0;\">&nbsp;</td>\
         <td style=\"padding:0 0 0 20px;vertical-align:middle;\">\
         {name}\
         {role}{company}\
         {contacts}</td></tr></table>",
        logo = logo(LOGO_BOX),
        name = name_line(d, 17, &a.hex()),
        role = line(&format!("color:{TEXT};"), &d.role()),
        company = line(&format!("font-weight:bold;color:{NAME};padding-bottom:6px;"), &d.company),
        contacts = letter_rows(d, a),
    )
}

/// 5. One discreet line: the name, role, company, phone and email, apart by thin bars.
fn compact(d: &Details, a: Accent) -> String {
    let bar = format!("<span style=\"color:{};\">&nbsp;&nbsp;|&nbsp;&nbsp;</span>", a.tint(0.35));
    let span = |style: &str, text: &str| if text.is_empty() { String::new() } else { format!("<span style=\"{style}\">{}</span>", esc(text)) };
    let link = |href: String, text: &str| {
        if text.is_empty() {
            String::new()
        } else {
            format!("<a href=\"{}\" style=\"color:{MUTED};text-decoration:none;\">{}</a>", esc(&href), esc(text))
        }
    };
    let parts: Vec<String> = [
        span(&format!("font-weight:bold;color:{NAME};"), &d.name),
        esc(&d.role()),
        span(&format!("color:{};font-weight:bold;", a.hex()), &d.company),
        link(format!("tel:{}", tel(&d.phone)), &d.phone),
        link(format!("mailto:{}", d.email), &d.email),
    ]
    .into_iter()
    .filter(|p| !p.is_empty())
    .collect();
    format!("{TABLE}{FONT}font-size:12px;max-width:600px;\"><tr><td style=\"padding:0;color:{MUTED};\">{}</td></tr></table>", parts.join(&bar))
}

/// 6. The name large, the logo at the right, contacts with icons in a line, and a button in
///    colour to the website.
fn banner(d: &Details, a: Accent) -> String {
    let item = |icon: &[u8], alt: &str, text: &str, href: &str| {
        if text.is_empty() {
            return String::new();
        }
        format!(
            "<td style=\"padding:0 6px 0 0;vertical-align:middle;\">{}</td>\
             <td style=\"padding:0 16px 0 0;vertical-align:middle;white-space:nowrap;\"><a href=\"{}\" style=\"{LINK}\">{}</a></td>",
            img(&icon_in(icon, a), alt, 16),
            esc(href),
            esc(text)
        )
    };
    let line = [
        item(ICON_PHONE, crate::say("Telefone"), &d.phone, &format!("tel:{}", tel(&d.phone))),
        item(ICON_MAIL, crate::say("E-mail"), &d.email, &format!("mailto:{}", d.email)),
    ]
    .concat();
    let button = if d.website.is_empty() {
        String::new()
    } else {
        format!(
            "<tr><td colspan=\"2\" style=\"padding:2px 0 0;\">{TABLE}\"><tr>\
             <td bgcolor=\"{accent}\" style=\"background-color:{accent};border-radius:4px;padding:8px 18px;\">\
             <a href=\"https://{site}\" style=\"color:#FFFFFF;text-decoration:none;font-weight:bold;font-size:13px;\">Visite o nosso site</a></td>\
             </tr></table></td></tr>",
            accent = a.hex(),
            site = esc(&d.website),
        )
    };
    format!(
        "{TABLE}{FONT}width:520px;max-width:600px;\" width=\"520\">\
         <tr><td style=\"padding:0 0 10px;vertical-align:bottom;\">\
         {name}\
         {about}</td>\
         <td align=\"right\" style=\"padding:0 0 10px 16px;vertical-align:bottom;\">{logo}</td></tr>\
         <tr><td colspan=\"2\" style=\"padding:10px 0;border-top:1px solid {LINE};\">{TABLE}\"><tr>{line}</tr></table></td></tr>\
         {button}</table>",
        name = name_line(d, 20, NAME),
        about = role_and_company(d, TEXT, a),
        logo = logo((150, 50)),
    )
}

/// 7. Two columns: the name, role, company and social icons; a line of colour, then the
///    contacts with icons and the address.
fn two_columns(d: &Details, a: Accent) -> String {
    format!(
        "{TABLE}{FONT}max-width:600px;\"><tr>\
         <td style=\"padding:0 22px 0 0;vertical-align:top;\">\
         {name}\
         {role}{company}\
         {socials}</td>\
         <td style=\"padding:0 0 0 22px;vertical-align:top;border-left:2px solid {tint};\">{contacts}</td>\
         </tr></table>",
        name = name_line(d, 18, NAME),
        role = line(&format!("color:{TEXT};"), &d.role()),
        company = line(
            &format!("font-size:11px;font-weight:bold;letter-spacing:1px;text-transform:uppercase;color:{};padding:2px 0 12px;", a.hex()),
            &d.company
        ),
        socials = socials(d, a),
        tint = a.tint(0.6),
        contacts = icon_rows(d, a, true),
    )
}

/// 8. The logo over the name, role and company; the contacts labelled in two columns, the
///    address; a thin line and the legal notice in small grey.
fn corporate(d: &Details, a: Accent) -> String {
    let label = |what: &str| {
        format!("<div style=\"font-size:10px;font-weight:bold;letter-spacing:1px;text-transform:uppercase;color:{};\">{what}</div>", a.hex())
    };
    let cell = |what: &str, inner: String| {
        if inner.is_empty() { String::new() } else { format!("<td style=\"padding:0 28px 8px 0;vertical-align:top;\">{}{inner}</td>", label(what)) }
    };
    let link = |text: &str, href: &str| {
        if text.is_empty() { String::new() } else { format!("<a href=\"{}\" style=\"{LINK}\">{}</a>", esc(href), esc(text)) }
    };
    let phones = match &d.mobile {
        Some(m) => format!("{}<br>{}", link(&d.phone, &format!("tel:{}", tel(&d.phone))), link(m, &format!("tel:{}", tel(m)))),
        None => link(&d.phone, &format!("tel:{}", tel(&d.phone))),
    };
    format!(
        "{TABLE}{FONT}max-width:600px;\">\
         <tr><td style=\"padding:0 0 12px;\">{logo}</td></tr>\
         <tr><td style=\"padding:0 0 10px;\">{name}{role}{company}</td></tr>\
         <tr><td style=\"padding:0;\">{TABLE}\"><tr>{c1}{c2}</tr><tr>{c3}{c4}</tr></table></td></tr>\
         <tr><td style=\"padding:6px 0 0;border-top:1px solid {LINE};font-size:10px;line-height:1.4;color:#9CA3AF;\">{disclaimer}</td></tr>\
         </table>",
        logo = logo(LOGO_BOX),
        name = name_line(d, 16, NAME),
        role = line(&format!("color:{TEXT};"), &d.role()),
        company = line(&format!("font-weight:bold;color:{};", a.hex()), &d.company),
        c1 = cell(crate::say("Telefone"), phones),
        c2 = cell(crate::say("E-mail"), link(&d.email, &format!("mailto:{}", d.email))),
        c3 = cell(crate::say("Site"), link(&d.website, &format!("https://{}", d.website))),
        c4 = cell(
            crate::say("Morada"),
            if d.address.is_empty() { String::new() } else { format!("<span style=\"color:{TEXT};\">{}</span>", esc(&d.address)) }
        ),
        disclaimer = esc(crate::say(DISCLAIMER)),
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

/// Template `i`'s look in the gallery in colour `accent`, as a texture made once for each.
fn preview(ctx: &egui::Context, i: usize, accent: Accent) -> Option<egui::TextureHandle> {
    let id = egui::Id::unique(("promail-signature-template", i, accent.0));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t);
    }
    let tpl = TEMPLATES.get(i)?;
    let bytes = tpl.preview_png();
    let mut img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    recolour(&mut img, PREVIEW_KEY, accent.0, Some(PREVIEW_OFF));
    let size = [img.width() as usize, img.height() as usize];
    let t = ctx.load_texture(
        format!("signature-template-{}-{}", tpl.preview_name(), accent.hex()),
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

/// The colours to choose from, round swatches in a row; whether one was chosen.
fn swatches(ui: &mut Ui, t: &crate::theme::Tokens, chosen: &mut usize) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::say("Cor")).color(t.dim));
        ui.add_space(4.0);
        for (i, (name, [r, g, b])) in ACCENTS.iter().enumerate() {
            let name = crate::say(name);
            let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
            crate::widgets::named(ui, &resp, name, true, Some(*chosen == i));
            let c = rect.center();
            if *chosen == i {
                ui.painter().circle_stroke(c, 11.0, egui::Stroke::new(2.0, t.text));
            } else if resp.hovered() {
                ui.painter().circle_stroke(c, 11.0, egui::Stroke::new(1.0, t.border));
            }
            ui.painter().circle_filled(c, 8.0, Color32::from_rgb(*r, *g, *b));
            if resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && *chosen != i {
                *chosen = i;
                changed = true;
            }
        }
    });
    changed
}

/// The gallery: the colour to draw them in, then the templates in cards, two (or three, in a
/// wide window) a row, each its look in that colour, its name, what it is and a button to use
/// it (the dialog scrolls them). `enabled`: whether one can be used now (the signature being edited can be kept first).
pub(crate) fn gallery(ui: &mut Ui, t: &crate::theme::Tokens, enabled: bool, accent: &mut usize) -> Option<Picked> {
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::say("Modelos de assinatura")).font(crate::theme::semibold(crate::sizes::SUBTITLE)).color(t.text));
        ui.with_layout(crate::bidi::row_from_end(egui::Align::Center), |ui| {
            if ui.button(crate::say("Fechar")).on_hover_text(crate::say("Voltar à assinatura sem usar um modelo")).clicked() {
                picked = Some(Picked::Close);
            }
        });
    });
    ui.label(
        RichText::new(crate::say("Escolha a cor e um modelo: é preenchido com os seus dados e fica numa assinatura nova, já em uso. A seguir escolhe a fotografia e corrige o que quiser."))
            .color(t.dim)
            .small(),
    );
    ui.add_space(6.0);
    swatches(ui, t, accent);
    ui.add_space(8.0);
    let colour = Accent::nth(*accent);
    let gap = 12.0;
    let width = ui.available_width();
    let per_row = if width >= 900.0 { 3 } else { 2 };
    let card_w = ((width - gap * (per_row as f32 - 1.0)) / per_row as f32).floor();
    let shot_h = 120.0;
    for (r, row) in TEMPLATES.chunks(per_row).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (j, tpl) in row.iter().enumerate() {
                let i = r * per_row + j;
                let start = if crate::i18n::current().rtl() { egui::Align::Max } else { egui::Align::Min };
                ui.allocate_ui_with_layout(vec2(card_w, 0.0), egui::Layout::top_down(start), |ui| {
                    let frame = egui::Frame::new()
                        .fill(t.surface)
                        .stroke(egui::Stroke::new(1.0, t.border))
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::same(10));
                    let shown = frame.show(ui, |ui| {
                        ui.set_width(card_w - 22.0);
                        // Its look, on white as in a message, as large as fits.
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), shot_h), Sense::hover());
                        ui.painter().rect_filled(r, 6.0, Color32::WHITE);
                        if let Some(tex) = preview(ui.ctx(), i, colour) {
                            let [w, h] = tex.size().map(|v| v as f32);
                            let k = ((r.width() - 16.0) / w).min((r.height() - 16.0) / h).min(1.0);
                            let at = egui::Rect::from_center_size(r.center(), vec2(w * k, h * k));
                            ui.painter().image(tex.id(), at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new(crate::say(tpl.name)).font(crate::theme::semibold(crate::sizes::BODY)).color(t.text));
                        ui.add(egui::Label::new(RichText::new(crate::say(tpl.about)).color(t.dim).small()).wrap());
                        ui.add_space(4.0);
                        if ui.add_enabled(enabled, egui::Button::new(crate::say("Usar este modelo"))).clicked() {
                            picked = Some(Picked::Template(i));
                        }
                    });
                    // The card under the pointer, outlined in the colour chosen.
                    if ui.rect_contains_pointer(shown.response.rect) {
                        let [cr, cg, cb] = colour.0;
                        ui.painter().rect_stroke(
                            shown.response.rect,
                            10.0,
                            egui::Stroke::new(1.5, Color32::from_rgb(cr, cg, cb)),
                            egui::StrokeKind::Inside,
                        );
                    }
                });
            }
        });
        ui.add_space(gap);
    }
    picked
}
