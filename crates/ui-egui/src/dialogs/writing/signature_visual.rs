//! Promail: a signature in HTML code (a ready-made one, one pasted from Outlook or Gmail) seen
//! as it will be sent, its words in boxes to fill in: name, job, numbers. The code was all the
//! editor showed, and nobody could tell what they had. The words are found in the code itself,
//! so any signature can be changed here, and what's around them stays as it was written; a link
//! that goes to what a box says (`mailto:`, `tel:`) follows it.
//!
//! Promail's own words, in Portuguese only, as its other screens have them.

use std::hash::{Hash, Hasher};

use egui::{RichText, Ui, vec2};
use promail_engine::mime;

use super::signature_templates::{Details, LOGO_ALT, PHOTO_ALT, fitted_logo};
use crate::theme::Tokens;

/// Most boxes shown.
const MAX_WORDS: usize = 30;
/// The tallest the signature is shown (a taller one is cut there, its end unseen).
const MAX_H: f32 = 300.0;
/// Pictures at least this wide can be changed (smaller ones are icons).
const ICON: u32 = 40;

/// Words of the code, and the code before them.
#[derive(Clone, Debug)]
struct Words {
    before: String,
    /// As the code has them, and as they read.
    raw: String,
    was: String,
    /// As they are in the box.
    now: String,
    label: &'static str,
}

/// Where the signature is to be drawn, once the dialog's drawn (the drawing needs what the
/// dialog isn't given).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    layer: egui::LayerId,
    rect: egui::Rect,
    clip: egui::Rect,
}

/// The code being edited, taken apart.
#[derive(Clone, Debug, Default)]
pub(crate) struct Visual {
    stamp: u64,
    words: Vec<Words>,
    end: String,
    pub(crate) blocks: Vec<mime::layout::Block>,
    /// Its pictures on the web, not in it.
    pub(crate) web: bool,
    pub(crate) height: f32,
    pub(crate) place: Option<Place>,
}

impl Place {
    /// A [`Ui`] over it.
    pub(crate) fn ui(self, ctx: &egui::Context) -> Ui {
        let mut ui = Ui::new(ctx.clone(), egui::Id::unique("signature-visual"), egui::UiBuilder::new().layer_id(self.layer).max_rect(self.rect));
        ui.set_clip_rect(self.clip);
        ui
    }
}

fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

fn is_phone(s: &str) -> bool {
    digits(s).len() >= 7 && s.chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || "+()-./".contains(c))
}

/// What a box is called, by what it says.
fn label(text: &str, d: &Details) -> &'static str {
    let role = if d.department.is_empty() { d.title.clone() } else { format!("{} · {}", d.title, d.department) };
    if text.eq_ignore_ascii_case(&d.name) {
        "Nome"
    } else if text == role || text == d.title {
        "Cargo"
    } else if text.eq_ignore_ascii_case(&d.company) {
        "Empresa"
    } else if text == d.address {
        "Morada"
    } else if text.contains('@') && !text.contains(' ') {
        "E-mail"
    } else if is_phone(text) {
        "Telefone"
    } else if !text.contains(' ') && (text.starts_with("www.") || text.starts_with("http")) {
        "Site"
    } else {
        "Texto"
    }
}

/// The detail a box gives, as the account keeps it (`website` only for the next template).
pub(crate) fn detail(label: &str) -> Option<&'static str> {
    Some(match label {
        "Nome" => "name",
        "Cargo" => "title",
        "Empresa" => "company",
        "Morada" => "office",
        "Telefone" => "phone",
        "E-mail" => "email",
        "Site" => "website",
        _ => return None,
    })
}

/// HTML's own characters written as text, and read back.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(rest.get(..i).unwrap_or(""));
        rest = rest.get(i..).unwrap_or("");
        let name = rest.find(';').filter(|e| *e <= 10).and_then(|e| rest.get(1..e));
        let ch = name.and_then(|n| match n {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            "middot" => Some('·'),
            "bull" => Some('•'),
            _ => {
                let n = n.strip_prefix('#')?;
                let code = match n.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok()?,
                    None => n.parse().ok()?,
                };
                char::from_u32(code).map(|c| if c == '\u{a0}' { ' ' } else { c })
            }
        });
        match (ch, name) {
            (Some(c), Some(n)) => {
                out.push(c);
                rest = rest.get(n.len() + 2..).unwrap_or("");
            }
            _ => {
                out.push('&');
                rest = rest.get(1..).unwrap_or("");
            }
        }
    }
    out.push_str(rest);
    out
}

/// Where the tag at `from` (its `<`) ends, after its `>`: one in quotes isn't its end.
fn tag_end(code: &str, from: usize) -> usize {
    let mut quote: Option<u8> = None;
    for (i, b) in code.bytes().enumerate().skip(from) {
        match (quote, b) {
            (Some(q), b) if b == q => quote = None,
            (None, b'"' | b'\'') => quote = Some(b),
            (None, b'>') => return i + 1,
            _ => {}
        }
    }
    code.len()
}

/// The `<img>` tags of `code`.
fn pictures(code: &str) -> Vec<std::ops::Range<usize>> {
    let lower = code.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower.get(from..).and_then(|r| r.find("<img")) {
        let end = tag_end(code, from + i);
        out.push(from + i..end);
        from = end;
    }
    out
}

/// Attribute `name` of `tag`: where its value is, its quotes left out.
fn attr(tag: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower.get(from..)?.find(name) {
        let at = from + i;
        from = at + name.len();
        let before = lower.get(..at).and_then(|b| b.chars().last()).is_some_and(|c| c.is_whitespace() || c == '"' || c == '\'');
        let Some(after) = lower.get(from..) else { return None };
        let Some(v) = after.trim_start().strip_prefix('=').filter(|_| before) else { continue };
        let v = v.trim_start();
        let start = tag.len() - v.len();
        return Some(match v.chars().next()? {
            q @ ('"' | '\'') => start + 1..start + 1 + v.get(1..)?.find(q)?,
            _ => start..start + v.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(v.len()),
        });
    }
    None
}

fn attr_text(tag: &str, name: &str) -> Option<String> {
    attr(tag, name).and_then(|r| tag.get(r)).map(|v| unesc(v).trim().to_string())
}

fn width_of(tag: &str) -> Option<u32> {
    attr_text(tag, "width")?.trim_end_matches("px").parse().ok()
}

/// The picture `bytes` as a signature keeps one: as it is when it's small enough and of a kind
/// mail programs show, else made smaller, as PNG. `None`: not a picture.
fn kept(bytes: &[u8]) -> Option<String> {
    let mime = match image::guess_format(bytes) {
        Ok(image::ImageFormat::Png) => Some("image/png"),
        Ok(image::ImageFormat::Jpeg) => Some("image/jpeg"),
        Ok(image::ImageFormat::Gif) => Some("image/gif"),
        Ok(image::ImageFormat::WebP) => Some("image/webp"),
        _ => None,
    };
    if let Some(mime) = mime.filter(|_| bytes.len() <= mime::SIGNATURE_PICTURE_MAX / 2) {
        return Some(format!("data:{mime};base64,{}", promail_engine::model::base64::encode(bytes)));
    }
    [600, 400, 250, 120].into_iter().find_map(|side| {
        let (png, _, _) = fitted_logo(bytes, (side, side))?;
        (png.len() <= mime::SIGNATURE_PICTURE_MAX / 2).then(|| super::signature_templates::data_png(&png))
    })
}

/// Copied HTML with the pictures written in it made small enough to keep.
pub(crate) fn small_pictures(html: &str) -> String {
    let (code, mut pics) = mime::code_without_pictures(html);
    for p in &mut pics {
        if let Some(small) = mime::data_picture(p).and_then(|b| kept(&b)) {
            *p = small;
        }
    }
    mime::code_with_pictures(&code, &pics)
}

/// A picture alone, as a signature's code.
pub(crate) fn picture_code(bytes: &[u8]) -> Option<String> {
    let (_, w, h) = fitted_logo(bytes, (480, 240))?;
    let own = crate::rich_edit::own_size(bytes).map(|(w, _)| w).unwrap_or(w);
    let (w, h) = if own < w { (own, h * own / w.max(1)) } else { (w, h) };
    Some(format!(
        "<p><img src=\"{}\" width=\"{w}\" height=\"{h}\" alt=\"Assinatura\" style=\"border:0;width:{w}px;height:{h}px;\"></p>",
        kept(bytes)?
    ))
}

/// The addresses of the pictures `code` takes from the web, and how many it takes from where
/// they can't be had (files, other programs).
pub(crate) fn elsewhere(code: &str) -> (Vec<String>, usize) {
    let mut web: Vec<String> = Vec::new();
    let mut lost = 0;
    for r in pictures(code) {
        let Some(src) = code.get(r).and_then(|tag| attr_text(tag, "src")) else { continue };
        if crate::reading::on_the_web(&src) {
            if !web.contains(&src) {
                web.push(src);
            }
        } else if !src.starts_with("picture:") && !src.get(..5).is_some_and(|p| p.eq_ignore_ascii_case("data:")) {
            lost += 1;
        }
    }
    (web, lost)
}

/// The picture on the web at `url` written into `code` (its pictures `pics`), as `bytes` has it.
pub(crate) fn write_in(code: &mut String, pics: &mut Vec<String>, url: &str, bytes: &[u8]) -> bool {
    let Some(data) = kept(bytes) else { return false };
    pics.push(data);
    let n = pics.len();
    for r in pictures(code).into_iter().rev() {
        let Some(tag) = code.get(r.clone()).map(str::to_string) else { continue };
        if attr_text(&tag, "src").as_deref() != Some(url) {
            continue;
        }
        let Some(v) = attr(&tag, "src") else { continue };
        let quoted = v.start.checked_sub(1).and_then(|i| tag.as_bytes().get(i)).is_some_and(|b| matches!(b, b'"' | b'\''));
        code.replace_range(r.start + v.start..r.start + v.end, &if quoted { format!("picture:{n}") } else { format!("\"picture:{n}\"") });
    }
    true
}

/// The pictures of `code` that can be changed here: not its icons, nor a template's logo and
/// photo, which have buttons of their own. Each by its place among the code's pictures.
pub(crate) fn changeable(code: &str) -> Vec<usize> {
    pictures(code)
        .into_iter()
        .enumerate()
        .filter(|(_, r)| {
            let Some(tag) = code.get(r.clone()) else { return false };
            let alt = attr_text(tag, "alt").unwrap_or_default();
            alt != LOGO_ALT && alt != PHOTO_ALT && width_of(tag).is_none_or(|w| w >= ICON)
        })
        .map(|(i, _)| i)
        .collect()
}

/// Picture `n` of `code` replaced by `bytes`, as wide as it was.
pub(crate) fn change_picture(code: &mut String, pics: &mut Vec<String>, n: usize, bytes: &[u8]) -> bool {
    let Some(r) = pictures(code).into_iter().nth(n) else { return false };
    let Some(tag) = code.get(r.clone()).map(str::to_string) else { return false };
    let room = width_of(&tag).unwrap_or(160).clamp(16, 600);
    let Some((_, w, h)) = fitted_logo(bytes, (room, room * 2)) else { return false };
    let Some(data) = kept(bytes) else { return false };
    pics.push(data);
    let round = if tag.to_ascii_lowercase().contains("border-radius") { "border-radius:50%;" } else { "" };
    let alt = esc(&attr_text(&tag, "alt").unwrap_or_default());
    code.replace_range(
        r,
        &format!(
            "<img src=\"picture:{}\" width=\"{w}\" height=\"{h}\" alt=\"{alt}\" style=\"border:0;{round}width:{w}px;height:{h}px;\">",
            pics.len()
        ),
    );
    true
}

fn stamp_of(code: &str, pics: &[String]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    (code, pics).hash(&mut h);
    h.finish()
}

impl Visual {
    /// Taken apart again when the code isn't the one it was made from.
    pub(crate) fn follow(&mut self, code: &str, pics: &[String], d: &Details) {
        let stamp = stamp_of(code, pics);
        if stamp == self.stamp && !self.blocks.is_empty() {
            return;
        }
        self.take_apart(code, d);
        self.lay_out(code, pics);
    }

    fn lay_out(&mut self, code: &str, pics: &[String]) {
        self.stamp = stamp_of(code, pics);
        self.blocks = mime::layout::signature_layout(&mime::code_with_pictures(code, pics));
        self.web = !elsewhere(code).0.is_empty();
    }

    fn take_apart(&mut self, code: &str, d: &Details) {
        self.words.clear();
        let lower = code.to_ascii_lowercase();
        let (mut at, mut kept) = (0, 0);
        while at < code.len() {
            if code.as_bytes().get(at) == Some(&b'<') {
                let end = tag_end(code, at);
                // A style sheet's words aren't the signature's.
                at = if lower.get(at..).is_some_and(|r| r.starts_with("<style")) {
                    lower.get(end..).and_then(|r| r.find("</style")).map_or(code.len(), |i| end + i)
                } else {
                    end
                };
                continue;
            }
            let end = code.get(at..).and_then(|r| r.find('<')).map_or(code.len(), |i| at + i);
            let raw = code.get(at..end).unwrap_or("");
            let trimmed = raw.trim();
            let text = unesc(trimmed).split_whitespace().collect::<Vec<_>>().join(" ");
            if self.words.len() < MAX_WORDS && text.chars().filter(|c| c.is_alphanumeric()).count() > 1 && !text.ends_with(':') {
                let start = at + (raw.len() - raw.trim_start().len());
                self.words.push(Words {
                    before: code.get(kept..start).unwrap_or("").to_string(),
                    raw: trimmed.to_string(),
                    label: label(&text, d),
                    was: text.clone(),
                    now: text,
                });
                kept = start + trimmed.len();
            }
            at = end;
        }
        self.end = code.get(kept..).unwrap_or("").to_string();
    }

    /// The code with the words as they are in the boxes, links following them.
    fn together(&self) -> String {
        let mut links: Vec<(String, String)> = Vec::new();
        for w in self.words.iter().filter(|w| w.now != w.was && !w.now.trim().is_empty()) {
            let (was, now) = (w.was.as_str(), w.now.trim());
            match w.label {
                "E-mail" => links.push((format!("mailto:{}", esc(was)), format!("mailto:{}", esc(now)))),
                "Telefone" => {
                    let plus = |s: &str| format!("{}{}", if s.trim_start().starts_with('+') { "+" } else { "" }, digits(s));
                    links.push((format!("tel:{}\"", plus(was)), format!("tel:{}\"", plus(now))));
                    links.push((format!("wa.me/{}\"", digits(was)), format!("wa.me/{}\"", digits(now))));
                }
                "Site" => {
                    let bare = |s: &str| esc(s.trim_start_matches("https://").trim_start_matches("http://"));
                    links.push((format!("://{}\"", bare(was)), format!("://{}\"", bare(now))));
                }
                _ => {}
            }
        }
        let linked = |s: &str| links.iter().fold(s.to_string(), |s, (a, b)| s.replace(a.as_str(), b));
        let mut out = String::new();
        for w in &self.words {
            out.push_str(&linked(&w.before));
            if w.now == w.was { out.push_str(&w.raw) } else { out.push_str(&esc(&w.now)) }
        }
        out.push_str(&linked(&self.end));
        out
    }

    /// The box called `label` says `text` (the first of them); the code then.
    #[cfg(test)]
    pub(crate) fn say(&mut self, label: &str, text: &str) -> Option<String> {
        self.words.iter_mut().find(|w| w.label == label)?.now = text.into();
        Some(self.together())
    }

    /// The signature's room, drawn in after; then its boxes. The code and the details changed.
    /// `boxes`: with its words in boxes under it.
    pub(crate) fn show(&mut self, ui: &mut Ui, t: &Tokens, pics: &[String], boxes: bool) -> Option<(String, Vec<(&'static str, String)>)> {
        egui::Frame::new().fill(t.surface).stroke(egui::Stroke::new(1.0, t.border)).corner_radius(8.0).inner_margin(12.0).show(ui, |ui| {
            let height = if self.height > 0.0 { self.height } else { 120.0 };
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height.clamp(40.0, MAX_H)), egui::Sense::hover());
            self.place = Some(Place { layer: ui.layer_id(), rect, clip: rect.intersect(ui.clip_rect()) });
        });
        if self.words.is_empty() || !boxes {
            return None;
        }
        ui.add_space(6.0);
        let mut changed = Vec::new();
        let gap = 12.0;
        let width = ((ui.available_width() - gap) / 2.0).floor();
        let mut i = 0;
        while i < self.words.len() {
            let long = |w: &Words| w.was.chars().count() > 60;
            let pair = if self.words.get(i).is_some_and(long) || self.words.get(i + 1).is_none_or(long) { 1 } else { 2 };
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for w in self.words.iter_mut().skip(i).take(pair) {
                    let whole = long(w);
                    let room = if whole { ui.available_width() } else { width };
                    ui.allocate_ui_with_layout(vec2(room, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(room);
                        ui.label(RichText::new(crate::say(w.label)).color(t.dim).small());
                        let r = if whole {
                            ui.add(crate::widgets::text_area(&mut w.now).desired_rows(2).desired_width(f32::INFINITY))
                        } else {
                            ui.add(crate::widgets::line_edit(&mut w.now).desired_width(f32::INFINITY))
                        };
                        if r.changed() {
                            w.now = w.now.replace(['\n', '\r'], " ");
                            if let Some(d) = detail(w.label).filter(|_| !w.now.trim().is_empty()) {
                                let now = w.now.trim();
                                match now.split_once(" · ").filter(|_| d == "title") {
                                    Some((title, dep)) => changed.extend([("title", title.to_string()), ("department", dep.to_string())]),
                                    None => changed.push((d, now.to_string())),
                                }
                                if d == "title" && !now.contains(" · ") {
                                    changed.push(("department", String::new()));
                                }
                            }
                        }
                        r.accessible_name(crate::say(w.label));
                    });
                }
            });
            i += pair;
        }
        let code = self.together();
        (stamp_of(&code, pics) != self.stamp).then(|| {
            self.lay_out(&code, pics);
            (code, changed)
        })
    }
}
