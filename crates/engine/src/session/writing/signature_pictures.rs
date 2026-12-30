//! Promail: a signature's pictures on the web, brought into it. Left there, whoever gets the
//! message sees an empty box until they ask for pictures, and everyone does once the site that
//! has them is gone. The person's own signature names them, so nothing is learned by asking.

use promail_model::{Signature, base64};
use serde_json::json;

use crate::session::*;

/// The logo and photo of the ready-made signatures: they show where the person's own go.
pub const STAND_IN_LOGO: &[u8] = include_bytes!("../../look/placeholder-logo.png");
pub const STAND_IN_PHOTO: &[u8] = include_bytes!("../../look/placeholder-photo.png");

/// Whether `png` is a ready-made signature's own logo or photo, kept for the person's.
pub fn is_stand_in(png: &[u8]) -> bool {
    png == STAND_IN_LOGO || png == STAND_IN_PHOTO
}

/// Signature `sig` as it goes into a message: without a stand-in logo or photo, which were sent
/// to customers when none was chosen.
pub(crate) fn as_sent(sig: Signature) -> Signature {
    if !sig.code.contains("<img") {
        return sig;
    }
    let mut out = String::with_capacity(sig.code.len());
    let mut rest = sig.code.as_str();
    let mut found = false;
    while let Some(at) = rest.find("<img") {
        let end = rest.get(at..).and_then(|r| r.find('>')).map_or(rest.len(), |e| at + e + 1);
        let tag = rest.get(at..end).unwrap_or("");
        let src = tag.split_once("src=\"").and_then(|(_, v)| v.split('"').next()).unwrap_or("");
        let stand_in = src.starts_with("data:") && mime::data_picture(src).is_some_and(|b| is_stand_in(&b));
        found |= stand_in;
        out.push_str(rest.get(..if stand_in { at } else { end }).unwrap_or(""));
        rest = rest.get(end..).unwrap_or("");
    }
    if !found {
        return sig;
    }
    out.push_str(rest);
    crate::cmd::signature_param(&json!({"signature": sig.text, "code": out}), sig.name.clone()).unwrap_or(sig)
}

/// The pictures of an account's signatures still on the web, but the organisation's locked one's
/// (that stays as it was written).
fn on_the_web(s: &Session) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    for a in &s.accounts {
        for g in a.config.signatures.iter().filter(|g| g.code.contains("://") && !s.org_signature_locked(&a.config, &g.name)) {
            for u in crate::session::opening::pictures::web_pictures_in(&g.code) {
                if !urls.contains(&u) {
                    urls.push(u);
                }
            }
        }
    }
    urls
}

impl Session {
    /// Ask for the pictures the accounts' signatures still take from the web; those here already
    /// are put in at once.
    pub(crate) fn ask_signature_pictures(&mut self) {
        let urls = on_the_web(self);
        self.request_urls(&urls);
        for u in &urls {
            self.keep_signature_picture(u);
        }
    }

    /// The picture at `url` written into each signature that shows it, once it's here.
    pub(in crate::session) fn keep_signature_picture(&mut self, url: &str) {
        let Some(crate::Picture::Ready(bytes)) = self.pictures.get(url) else { return };
        let kind = match bytes.as_slice() {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
            [b'G', b'I', b'F', b'8', ..] => "image/gif",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
            _ => return,
        };
        if bytes.len() > mime::SIGNATURE_PICTURE_MAX || !on_the_web(self).iter().any(|u| u == url) {
            return;
        }
        let data = format!("data:{kind};base64,{}", base64::encode(bytes));
        let written = url.replace('&', "&amp;");
        let configs: Vec<AccountConfig> = self.accounts.iter().map(|a| a.config.clone()).collect();
        let mut changed = false;
        for mut c in configs {
            let mut mine = false;
            for i in 0..c.signatures.len() {
                let Some(g) = c.signatures.get(i).filter(|g| !self.org_signature_locked(&c, &g.name)).cloned() else { continue };
                let mut code = g.code.clone();
                for u in [url, written.as_str()] {
                    for q in ['"', '\''] {
                        code = code.replace(&format!("src={q}{u}{q}"), &format!("src={q}{data}{q}"));
                    }
                }
                if code == g.code {
                    continue;
                }
                let Ok(made) = crate::cmd::signature_param(&json!({"signature": g.text, "code": code}), g.name.clone()) else { continue };
                if let Some(slot) = c.signatures.get_mut(i) {
                    *slot = promail_model::Signature { text: g.text, ..made };
                    mine = true;
                }
            }
            if mine && let Some(a) = self.accounts.iter_mut().find(|a| a.config.id == c.id) {
                a.config = c;
                changed = true;
            }
        }
        if changed {
            self.save_accounts();
        }
    }
}
