//! Dialogs: an account's signatures (issue #11), as Outlook's Signatures and Stationery: named
//! signatures to pick, make, rename and delete, each formatted here or HTML code made elsewhere,
//! and which goes into new messages and which into replies and forwards ("(none)" for none).

use promail_engine::model::signature::FIRST_SIGNATURE;
use serde_json::Value;

use super::signature_templates::{
    self, Accent, Details, LOGO_ALT, LOGO_BOX, PHOTO_ALT, Picked, TEMPLATES, data_png, fitted_logo, logo_room, logo_tag, photo_tag, round_photo,
};
use super::signature_visual::{self as visual, Visual};
use super::*;

/// Promail: what a signature is made from while its code is still as it was made: the company's
/// template, or a ready-made one. Changing the person's details makes it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Company,
    Template(usize),
}

/// The person's details asked for, and what each is called.
const ASKED: [(&str, &str); 5] =
    [("name", "Nome"), ("title", "Cargo"), ("department", "Departamento"), ("phone", "Telefone"), ("mobile", "Telemóvel")];
/// Those only a ready-made signature with social icons takes.
const PAGES: [(&str, &str); 3] = [("linkedin", "Página do LinkedIn"), ("facebook", "Página do Facebook"), ("instagram", "Página do Instagram")];

/// The signature editor: the account's signatures, the one being edited in a message editor of
/// its own (so it can be formatted, or pasted from Outlook with its look), and its defaults.
#[derive(Clone, Debug)]
pub struct SignatureForm {
    pub account: String,
    /// The account's signatures by name, as saved.
    pub names: Vec<String>,
    /// The one being edited, by its name as saved (`None`: a new one).
    pub editing: Option<String>,
    /// Its name as typed.
    pub name: String,
    pub compose: Compose,
    /// Opened from a message being written: shown over its window, and put into it.
    pub insert: bool,
    pub(crate) editor: SignatureEditor,
    /// The signature as HTML code (`None`: formatted in the editor), its pictures as
    /// `picture:N` (the pictures in [`SignatureForm::pictures`]).
    pub code: Option<String>,
    pub pictures: Vec<String>,
    /// Promail: the code shown as it looks, its words in boxes; or (`show_code`) the code.
    pub(crate) visual: Visual,
    pub(crate) show_code: bool,
    /// Pictures of a pasted one still to come from the web, to be kept in it.
    pub(crate) web: Vec<String>,
    /// The details typed in the boxes: for another template, and the account's once saved.
    pub(crate) typed: std::collections::BTreeMap<String, String>,
    /// Promail: what the code was made from, and the code it made.
    pub(crate) source: Option<(Source, String)>,
    /// Which goes into new messages, and which into replies and forwards (`None`: none).
    pub for_new: Option<String>,
    pub for_reply: Option<String>,
    /// Whether those were chosen here: until they are, an account's first signature is for
    /// both (as the pickers show it), after, they're as chosen ("(none)" too).
    pub picked: bool,
    /// What saving it as it was opened would send: changed from that, it's saved on switching.
    loaded: Value,
    /// HTML code with pictures from the web, switched to the editor (which can't hold them,
    /// issue #91): the code and its pictures, and the editor's text and look it made. Switched
    /// back with these unchanged, the code comes back as it was, its pictures too.
    kept_code: Option<(String, Vec<String>, String, promail_engine::mime::rich::Styles)>,
    /// The account's signatures and its defaults (for new messages, for replies) as the editor
    /// opened: what Cancel puts back, a signature saved on switching or deleted in it included.
    before: (Vec<promail_engine::model::Signature>, Option<String>, Option<String>),
    /// Promail: on saving, the signature copied to the other accounts of the same domain too
    /// (each can be changed after).
    pub to_domain: bool,
    /// Promail: the ready-made signatures shown in place of the editor, to start from one.
    pub gallery: bool,
    /// Promail: the colour they're drawn in, of [`signature_templates::ACCENTS`].
    pub accent: usize,
    /// Promail: Esc pressed: saved and closed, as Save does (it was closed and lost).
    pub closing: bool,
    /// Promail: saved with "Guardar e continuar": once the account has it, it's what Cancel goes
    /// back to.
    settled: bool,
    /// Promail: the organisation's signature, locked as the one for new messages and replies.
    pub org_locked: Option<String>,
}

/// The part of an address after its `@`, lower case.
fn domain_of(email: &str) -> Option<String> {
    email.rsplit_once('@').map(|(_, d)| d.trim().to_ascii_lowercase()).filter(|d| !d.is_empty())
}

/// The other accounts of `account`'s domain (their ids), and the domain.
pub(crate) fn domain_accounts(s: &Session, account: &str) -> (String, Vec<String>) {
    let Some(domain) = s.account(account).and_then(|a| domain_of(&a.config.email)) else { return (String::new(), Vec::new()) };
    let others = s
        .accounts
        .iter()
        .filter(|a| a.config.id != account && domain_of(&a.config.email).as_deref() == Some(domain.as_str()))
        .map(|a| a.config.id.clone())
        .collect();
    (domain, others)
}

/// Whether HTML code shows pictures from the web (`<img src="https://…">`), which only the code
/// keeps.
pub(crate) fn has_web_pictures(code: &str) -> bool {
    let lower = code.to_ascii_lowercase();
    lower.match_indices("<img").any(|(at, _)| {
        let tag = lower.get(at..).and_then(|rest| rest.split('>').next()).unwrap_or("");
        tag.split("src").skip(1).any(|v| {
            let v = v.trim_start().trim_start_matches('=').trim_start().trim_start_matches(['"', '\'']);
            v.starts_with("http://") || v.starts_with("https://") || v.starts_with("//")
        })
    })
}

impl SignatureForm {
    /// The account's signature for new messages (else its first, else a new one) to edit.
    pub fn new(s: &Session, account: &str, insert: bool) -> SignatureForm {
        let config = s.account(account).map(|a| a.config.clone()).unwrap_or_default();
        // From a message: the signature in it, as Outlook's Signature menu opens on it.
        let in_message = s.compose.as_ref().filter(|c| insert && c.account == account).map(|c| c.signature_name.clone());
        let first = in_message
            .and_then(|n| config.signature_named(&n).map(|g| g.name.clone()))
            .or_else(|| config.default_signature(false).map(|g| g.name.clone()))
            .or_else(|| config.signatures.first().map(|g| g.name.clone()));
        let mut f = SignatureForm {
            account: account.to_string(),
            names: config.signatures.iter().map(|g| g.name.clone()).collect(),
            editing: None,
            name: String::new(),
            compose: Compose::default(),
            insert,
            editor: SignatureEditor(crate::rich_edit::Editor::new(crate::rich_edit::SIGNATURE_ID)),
            code: None,
            pictures: Vec::new(),
            visual: Visual::default(),
            show_code: false,
            web: Vec::new(),
            typed: Default::default(),
            source: None,
            for_new: config.signature_new.clone(),
            for_reply: config.signature_reply.clone(),
            picked: false,
            loaded: Value::Null,
            kept_code: None,
            before: (config.signatures.clone(), config.signature_new.clone(), config.signature_reply.clone()),
            to_domain: false,
            gallery: false,
            accent: 0,
            closing: false,
            settled: false,
            org_locked: s.organisation.signature_for(&config.email).filter(|r| r.locked).map(|r| r.name.clone()),
        };
        f.load(s, first.as_deref());
        f
    }

    /// Edit signature `name` (`None`: a new one, given a name not taken).
    pub fn load(&mut self, s: &Session, name: Option<&str>) {
        let sig = name.and_then(|n| s.signature_of(&self.account, n));
        let (body, styles, inline) = sig.as_ref().map(promail_engine::signature_parts).unwrap_or_default();
        let (code, pictures) = match sig.as_ref().map(|g| g.code.clone()).filter(|c| !c.trim().is_empty()) {
            Some(c) => {
                let (c, p) = promail_engine::mime::code_without_pictures(&c);
                (Some(c), p)
            }
            None => (None, Vec::new()),
        };
        self.editing = sig.as_ref().map(|g| g.name.clone());
        self.name = match &sig {
            Some(g) => g.name.clone(),
            None => self.free_name(),
        };
        // Its text with no font of its own shows in the font for new messages, as it's sent in
        // them (issue #267); its size stays Promail's own, the one a signature keeps.
        let font = s.prefs.compose_font.clone();
        self.compose =
            Compose { id: crate::rich_edit::SIGNATURE_ID, account: self.account.clone(), body, styles, inline, font, ..Default::default() };
        self.editor = SignatureEditor(crate::rich_edit::Editor::new(crate::rich_edit::SIGNATURE_ID));
        self.code = code;
        self.pictures = pictures;
        self.visual = Visual::default();
        self.web.clear();
        self.source = None;
        // The company's, still as it was filled in: made again as the details change.
        if let Some(made) = self.company_code(s).filter(|_| sig.is_some())
            && self.full_code().as_deref() == Some(made.as_str())
        {
            self.source = Some((Source::Company, self.code.clone().unwrap_or_default()));
        }
        self.loaded = self.params();
    }

    /// The code with its pictures written in.
    fn full_code(&self) -> Option<String> {
        self.code.as_deref().map(|c| promail_engine::mime::code_with_pictures(c, &self.pictures))
    }

    /// The person's details as the account has them, and over them what was typed here.
    fn known(&self, s: &Session) -> std::collections::BTreeMap<String, String> {
        let mut d = s.account(&self.account).map(|a| Session::details_of(&a.config)).unwrap_or_default();
        d.extend(self.typed.iter().map(|(k, v)| (k.clone(), v.clone())));
        d
    }

    /// The company's signature for this account, filled in with the details as they are here.
    fn company_code(&self, s: &Session) -> Option<String> {
        let mut c = s.account(&self.account)?.config.clone();
        c.details = self.known(s);
        Some(s.org_signature(&c)?.0.code).filter(|c| !c.is_empty())
    }

    /// Promail: made from a template and not changed by hand since.
    fn live(&self) -> Option<Source> {
        self.source.as_ref().filter(|(_, made)| Some(made) == self.code.as_ref()).map(|(from, _)| *from)
    }

    /// Detail `key` of the person's is `text`: the signature made again with it.
    pub(crate) fn tell(&mut self, s: &Session, key: &str, text: &str) {
        self.typed.insert(key.to_string(), text.to_string());
        self.make_again(s);
    }

    /// The code made again from its template, the photo and logo chosen kept.
    fn make_again(&mut self, s: &Session) {
        let Some(from) = self.live() else { return };
        let (photo, logo) = (self.own_picture(true), self.own_picture(false));
        self.make(s, from, photo, logo);
    }

    fn make(&mut self, s: &Session, from: Source, photo: Option<Vec<u8>>, logo: Option<Vec<u8>>) {
        let code = match from {
            Source::Company => self.company_code(s),
            Source::Template(i) => TEMPLATES.get(i).map(|t| t.html(&self.details(s), Accent::nth(self.accent))),
        };
        let Some(code) = code else { return };
        self.take_code(&code);
        if matches!(from, Source::Template(_)) {
            for (is_photo, bytes) in [(true, photo), (false, logo)] {
                if let Some(b) = bytes {
                    self.put_template_picture(is_photo, &b);
                }
            }
        }
        self.source = Some((from, self.code.clone().unwrap_or_default()));
    }

    /// Promail: the company's signature as the one of this account, for new messages and
    /// replies: made anew from what the company gives and the person's details.
    pub fn use_company(&mut self, s: &Session, acts: &mut Vec<Action>) -> bool {
        let Some(name) = s.account(&self.account).and_then(|a| s.org_signature(&a.config)).map(|(_, r)| r.name) else { return false };
        if !self.is_empty() {
            if self.problem().is_some() {
                return false;
            }
            self.save(acts);
        }
        let had = self.names.iter().find(|n| n.eq_ignore_ascii_case(&name)).cloned();
        self.load(s, had.as_deref());
        // Just saved here under that name, not yet in the account.
        self.editing = had;
        self.name = name.clone();
        self.make(s, Source::Company, None, None);
        self.for_new = Some(name.clone());
        self.for_reply = Some(name);
        self.picked = true;
        self.gallery = false;
        self.show_code = false;
        true
    }

    /// A name no signature has: "Signature", else "Signature 2"…
    fn free_name(&self) -> String {
        self.free_name_from(tl!(FIRST_SIGNATURE).to_string())
    }

    /// A name no signature has: `base`, else `base 2`…
    fn free_name_from(&self, base: String) -> String {
        let taken = |n: &str| self.names.iter().any(|x| x.eq_ignore_ascii_case(n));
        if !taken(&base) {
            return base;
        }
        (2..).map(|i| format!("{base} {i}")).find(|n| !taken(n)).unwrap_or(base)
    }

    /// The signature as `account.setSignature` takes it.
    pub fn params(&self) -> Value {
        let mut v = json!({"account": self.account, "name": self.name.trim(), "was": self.editing});
        match &self.code {
            Some(code) => {
                v["signature"] = json!("");
                v["code"] = json!(promail_engine::mime::code_with_pictures(code, &self.pictures));
            }
            None => {
                let text = self.compose.body.trim_end().to_string();
                let mut styles = self.compose.styles.clone();
                styles.fit(&text);
                // Its pictures written into it, so it keeps them.
                if !styles.is_plain() {
                    v["html"] =
                        json!(promail_engine::mime::embed_pictures(&promail_engine::mime::rich::to_html(&text, &styles), &self.compose.inline));
                }
                v["signature"] = json!(text);
            }
        }
        v
    }

    /// What keeps the one being edited from being saved: no name, or another's (saved under it,
    /// it would take that one's place).
    pub fn problem(&self) -> Option<String> {
        if promail_engine::model::signature::signature_name(&self.name).is_none() {
            return Some(tl!("A signature needs a name, on one line.").to_string());
        }
        let mine = |n: &str| self.editing.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(n));
        let taken = self.names.iter().any(|n| n.eq_ignore_ascii_case(self.name.trim()) && !mine(n));
        taken.then(|| tl!("Another signature has that name.").to_string())
    }

    /// Whether there's nothing in the one being edited.
    fn is_empty(&self) -> bool {
        match &self.code {
            Some(c) => c.trim().is_empty(),
            None => self.compose.body.trim().is_empty(),
        }
    }

    /// Save the one being edited, if it changed: the list then names it as saved.
    fn save(&mut self, acts: &mut Vec<Action>) {
        let params = self.params();
        if params == self.loaded {
            return;
        }
        acts.push(Action::Run("account.setSignature", params));
        // Promail: what was typed of the person is theirs from now on, for the next template.
        let mut keep: serde_json::Map<String, Value> =
            self.typed.iter().filter(|(k, _)| promail_engine::DETAILS.contains(&k.as_str())).map(|(k, v)| (k.clone(), json!(v))).collect();
        if !keep.is_empty() {
            keep.insert("account".into(), json!(self.account));
            acts.push(Action::Run("account.details", Value::Object(keep)));
        }
        let name = self.name.trim().to_string();
        let was = self.editing.take();
        let empty = self.is_empty();
        let old = was.clone().unwrap_or_else(|| name.clone());
        for d in [&mut self.for_new, &mut self.for_reply] {
            if d.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&old)) {
                *d = if empty { None } else { Some(name.clone()) };
            }
        }
        self.names.retain(|n| !n.eq_ignore_ascii_case(&old) && !n.eq_ignore_ascii_case(&name));
        if !empty {
            if was.is_none() && !self.picked && self.org_locked.is_none() {
                // Promail: a new one is the one used from now on, for new messages and replies
                // alike (made and then not used, it looked lost), unless others were chosen here.
                self.for_new = Some(name.clone());
                self.for_reply = Some(name.clone());
            }
            self.names.push(name.clone());
            self.editing = Some(name);
        }
        self.loaded = self.params();
    }

    /// Promail: the one being edited saved, when there's something in it; false when it can't be
    /// (its name).
    pub(crate) fn keep_first(&mut self, acts: &mut Vec<Action>) -> bool {
        if self.is_empty() {
            return true;
        }
        if self.problem().is_some() {
            return false;
        }
        self.save(acts);
        true
    }

    /// Promail: a name for an imported signature called `given`: its own, on one line, with a
    /// number when another has it.
    pub(crate) fn name_for(&self, given: &str) -> String {
        use promail_engine::model::signature::{MAX_SIGNATURE_NAME, signature_name};
        let line = given.split_whitespace().collect::<Vec<_>>().join(" ");
        // Room for the number.
        let short: String = line.chars().take(MAX_SIGNATURE_NAME - 4).collect();
        self.free_name_from(signature_name(&short).unwrap_or_else(|| crate::say("Assinatura importada").into()))
    }

    /// Promail: those just imported (`added`) are the account's already: Cancel leaves them, and
    /// the last one is shown.
    pub(crate) fn imported(&mut self, s: &Session, added: &[String]) {
        let Some(last) = added.last() else { return };
        let Some(c) = s.account(&self.account).map(|a| a.config.clone()) else { return };
        self.before.0.extend(added.iter().filter_map(|n| c.signature_named(n).cloned()));
        // An account's first is the one it uses.
        for (now, before, shown) in
            [(&c.signature_new, &mut self.before.1, &mut self.for_new), (&c.signature_reply, &mut self.before.2, &mut self.for_reply)]
        {
            if now.as_ref().is_some_and(|n| added.contains(n)) {
                before.clone_from(now);
                shown.clone_from(now);
            }
        }
        self.gallery = false;
        self.show_code = false;
        self.load(s, Some(last));
    }

    /// Promail: what's exported: the file's name, and the signature being edited as it is now or
    /// (`all`) every one of the account's with it.
    pub(crate) fn to_export(&self, s: &Session, all: bool) -> (String, Vec<Value>) {
        let mut list = Vec::new();
        if !self.is_empty() {
            list.push(self.params());
        }
        let email = s.account(&self.account).map(|a| a.config.email.clone()).unwrap_or_default();
        if all && let Some(c) = s.account(&self.account).map(|a| &a.config) {
            let edited = |n: &str| self.editing.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(n)) || n.eq_ignore_ascii_case(self.name.trim());
            for g in c.signatures.iter().filter(|g| self.is_empty() || !edited(&g.name)) {
                list.push(json!({"name": g.name, "signature": g.text, "html": g.html, "code": g.code}));
            }
        }
        let called = if all {
            crate::sayf!("Assinaturas {email}" => "Signatures {email}")
        } else {
            crate::sayf!("Assinatura {}" => "Signature {}", self.name.trim())
        };
        let safe: String = called.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '-' } else { c }).collect();
        (format!("{}.json", safe.trim()), list)
    }

    /// Put the account's signatures and defaults back as they were when the editor opened (Cancel):
    /// those made since go, those changed or deleted come back as they were.
    fn put_back(&self, s: &Session, acts: &mut Vec<Action>) {
        let Some(now) = s.account(&self.account).map(|a| &a.config) else { return };
        let (before, new, reply) = &self.before;
        let had = |n: &str| before.iter().any(|g| g.name.eq_ignore_ascii_case(n));
        for g in now.signatures.iter().filter(|g| !had(&g.name)) {
            acts.push(Action::Run("account.removeSignature", json!({"account": self.account, "name": g.name})));
        }
        for g in before.iter().filter(|g| now.signature_named(&g.name) != Some(*g)) {
            let mut v = json!({"account": self.account, "name": g.name, "signature": g.text});
            if !g.code.is_empty() {
                v["code"] = json!(g.code);
            } else if !g.html.is_empty() {
                v["html"] = json!(g.html);
            }
            acts.push(Action::Run("account.setSignature", v));
        }
        if (&now.signature_new, &now.signature_reply) != (new, reply) {
            acts.push(Action::Run("account.signatureDefaults", json!({"account": self.account, "new": new, "reply": reply})));
        }
    }

    /// To HTML code (the formatted signature's, to start from) or back to the editor (the
    /// code's text and look).
    pub fn switch(&mut self, to_code: bool) {
        use promail_engine::mime;
        if to_code {
            // Back unchanged from code with web pictures: that code, as it was.
            if let Some((code, pictures, body, styles)) = self.kept_code.take()
                && body == self.compose.body
                && styles == self.compose.styles
            {
                self.code = Some(code);
                self.pictures = pictures;
                return;
            }
            let mut styles = self.compose.styles.clone();
            styles.fit(&self.compose.body);
            let text = self.compose.body.trim_end();
            let html = if text.is_empty() { String::new() } else { mime::embed_pictures(&mime::rich::to_html(text, &styles), &self.compose.inline) };
            let (code, pictures) = mime::code_without_pictures(&html);
            self.code = Some(code);
            self.pictures = pictures;
        } else {
            let code = mime::code_with_pictures(self.code.as_deref().unwrap_or(""), &self.pictures);
            let (body, styles, inline) = mime::signature_html(&mime::signature_code(&code));
            self.kept_code =
                has_web_pictures(&code).then(|| (self.code.clone().unwrap_or_default(), self.pictures.clone(), body.clone(), styles.clone()));
            self.compose.body = body;
            self.compose.styles = styles;
            self.compose.inline = inline;
            self.code = None;
            self.pictures.clear();
        }
    }

    /// Promail: ready-made signature `i` ([`TEMPLATES`]) as a new signature named after it, in
    /// HTML code, filled from the account's details: the one being edited saved first, as on
    /// picking another. Whether it was used (not while the one being edited can't be saved).
    pub fn use_template(&mut self, s: &Session, i: usize, acts: &mut Vec<Action>) -> bool {
        let Some(tpl) = TEMPLATES.get(i) else { return false };
        if !self.is_empty() {
            if self.problem().is_some() {
                return false;
            }
            self.save(acts);
        }
        // The photo and logo of the one before, else the account's own photo: changing template
        // doesn't start again.
        let photo = self.own_picture(true).or_else(|| s.account_photo(&self.account).map(|b| b.to_vec()));
        // The company's logo where the person chose none.
        let logo = self.own_picture(false).or_else(|| {
            let email = &s.account(&self.account)?.config.email;
            promail_engine::mime::data_picture(&s.organisation.signature_for(email)?.logo)
        });
        self.load(s, None);
        self.name = self.free_name_from(tpl.name.to_string());
        self.make(s, Source::Template(i), photo, logo);
        self.gallery = false;
        self.show_code = false;
        true
    }

    /// The person's details: the account's, and over them what was typed here.
    fn details(&self, s: &Session) -> Details {
        let mut d = self.known(s);
        // The company's own where the person gave none.
        let email = s.account(&self.account).map(|a| a.config.email.clone()).unwrap_or_default();
        if let Some(rule) = s.organisation.signature_for(&email) {
            for (k, v) in &rule.details {
                if d.get(k).is_none_or(|h| h.trim().is_empty()) {
                    d.insert(k.clone(), v.clone());
                }
            }
        }
        Details::known(&d)
    }

    /// The person's own photo or logo in a template's place for it (not the stand-in).
    fn own_picture(&self, photo: bool) -> Option<Vec<u8>> {
        use promail_engine::mime;
        let full = mime::code_with_pictures(self.code.as_deref()?, &self.pictures);
        let tag = full.get(Self::template_picture(&full, if photo { PHOTO_ALT } else { LOGO_ALT })?)?;
        let src = tag.split_once("src=\"")?.1.split('"').next()?;
        mime::data_picture(src).filter(|b| !promail_engine::is_stand_in(b))
    }

    /// Promail: a signature copied from another program (`html`, its pictures made small
    /// already) as a new one, the one being edited saved first. The pictures it takes from the
    /// web, to be fetched, and how many didn't come; `None` while the one being edited can't be
    /// saved.
    pub fn use_pasted(&mut self, s: &Session, html: &str, acts: &mut Vec<Action>) -> Option<(Vec<String>, usize)> {
        if !self.is_empty() {
            if self.problem().is_some() {
                return None;
            }
            self.save(acts);
        }
        self.load(s, None);
        self.name = self.free_name_from(crate::say("Assinatura colada").into());
        self.take_code(html);
        self.gallery = false;
        self.show_code = false;
        let (web, lost) = visual::elsewhere(self.code.as_deref().unwrap_or(""));
        self.web.clone_from(&web);
        Some((web, lost))
    }

    /// The addresses of the pictures the code takes from the web.
    pub(crate) fn web_pictures(&self) -> Vec<String> {
        visual::elsewhere(self.code.as_deref().unwrap_or("")).0
    }

    /// The pictures of a pasted signature that have come from the web, written into it: it keeps
    /// them, wherever it was copied from.
    pub(crate) fn take_web(&mut self, s: &Session, acts: &mut Vec<Action>) {
        use promail_engine::Picture;
        let mut failed = false;
        for url in std::mem::take(&mut self.web) {
            match s.pictures.get(&url) {
                Some(Picture::Ready(bytes)) => {
                    if let Some(code) = self.code.as_mut() {
                        failed |= !visual::write_in(code, &mut self.pictures, &url, bytes);
                    }
                }
                Some(Picture::Failed(_)) => failed = true,
                // On its way.
                _ => self.web.push(url),
            }
        }
        if failed {
            acts.push(Action::Notice(
                crate::say("Uma imagem da assinatura não pôde ser descarregada. Use «Trocar imagem…» para a escolher do computador.").into(),
            ));
        }
    }

    /// Picture `n` of the code replaced by `bytes`.
    pub fn change_picture(&mut self, n: usize, bytes: &[u8]) -> bool {
        let Some(code) = self.code.as_mut() else { return false };
        visual::change_picture(code, &mut self.pictures, n, bytes)
    }

    /// Whether the one being edited is the one for new messages and replies.
    fn in_use(&self) -> bool {
        let mine = |d: &Option<String>| {
            d.as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(self.name.trim()) || self.editing.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(n)))
        };
        mine(&self.for_new) && mine(&self.for_reply)
    }

    /// The `<img>` of the code whose `alt` is `alt` (a template's logo or photo): where it
    /// starts and ends in the code with its pictures written in.
    fn template_picture(code: &str, alt: &str) -> Option<std::ops::Range<usize>> {
        let lower = code.to_ascii_lowercase();
        let wanted = format!("alt=\"{}\"", alt.to_lowercase());
        let mut from = 0;
        while let Some(i) = lower.get(from..).and_then(|r| r.find("<img")) {
            let start = from + i;
            let end = lower.get(start..).and_then(|r| r.find('>')).map(|e| start + e + 1)?;
            if lower.get(start..end).is_some_and(|tag| tag.contains(&wanted)) {
                return Some(start..end);
            }
            from = end;
        }
        None
    }

    /// Whether the code has a template's logo (`photo` false) or photo to replace.
    pub fn has_template_picture(&self, photo: bool) -> bool {
        let alt = if photo { PHOTO_ALT } else { LOGO_ALT };
        self.code.as_deref().is_some_and(|c| Self::template_picture(c, alt).is_some())
    }

    /// The template's logo or photo in the code replaced by the picture `bytes` (any kind the
    /// program reads): a logo made to fit the room the template gives it, a photo made round
    /// (each such picture, where the code has it twice). Whether there was one, and it's a
    /// picture.
    pub fn put_template_picture(&mut self, photo: bool, bytes: &[u8]) -> bool {
        use promail_engine::mime;
        let Some(code) = self.code.as_deref() else { return false };
        let alt = if photo { PHOTO_ALT } else { LOGO_ALT };
        let mut full = mime::code_with_pictures(code, &self.pictures);
        let Some(first) = Self::template_picture(&full, alt) else { return false };
        let tag = if photo {
            let Some(png) = round_photo(bytes) else { return false };
            photo_tag(&data_png(&png))
        } else {
            let room = full.get(first).map(logo_room).unwrap_or(LOGO_BOX);
            let Some((png, w, h)) = fitted_logo(bytes, room) else { return false };
            logo_tag(&data_png(&png), w, h, room)
        };
        let mut from = 0;
        while let Some(r) = full.get(from..).and_then(|rest| Self::template_picture(rest, alt)).map(|r| from + r.start..from + r.end) {
            full.replace_range(r.clone(), &tag);
            from = r.start + tag.len();
        }
        let (code, pictures) = mime::code_without_pictures(&full);
        self.code = Some(code);
        self.pictures = pictures;
        true
    }

    /// Whether the template's own logo or photo is still there, for the person's.
    fn has_stand_in(&self) -> bool {
        self.pictures.iter().any(|p| promail_engine::mime::data_picture(p).is_some_and(|b| promail_engine::is_stand_in(&b)))
    }

    /// A picture the person chose for the template: it goes on being made from it.
    pub fn choose_template_picture(&mut self, photo: bool, bytes: &[u8]) -> bool {
        let from = self.live();
        let put = self.put_template_picture(photo, bytes);
        if let Some(from) = from.filter(|_| put) {
            self.source = Some((from, self.code.clone().unwrap_or_default()));
        }
        put
    }

    /// The code in a file (as [`mime::signature_file`] reads it), with its pictures written in.
    pub fn take_code(&mut self, html: &str) {
        let (code, pictures) = promail_engine::mime::code_without_pictures(&promail_engine::mime::signature_code(html));
        self.code = Some(code);
        self.pictures = pictures;
    }
}

/// The accounts mail is sent from, a company's together, each with the signature it uses.
pub(crate) fn sending_accounts(s: &Session) -> Vec<(String, String, String)> {
    let mut all: Vec<(String, String, String)> = s
        .accounts
        .iter()
        .filter(|a| !a.is_data_file() && !a.config.is_calendar_only())
        .map(|a| {
            let c = &a.config;
            let uses = match (c.default_signature(false), c.default_signature(true)) {
                (None, None) => crate::say("sem assinatura").to_string(),
                (Some(n), Some(r)) if n.name != r.name => crate::sayf!("{}, respostas: {}" => "{}, replies: {}", n.name, r.name),
                (Some(g), _) => g.name.clone(),
                (None, Some(g)) => crate::sayf!("só respostas: {}" => "replies only: {}", g.name),
            };
            (c.id.clone(), c.email.clone(), uses)
        })
        .collect();
    all.sort_by_key(|(_, email, _)| (domain_of(email), email.to_lowercase()));
    all
}

/// Promail: whose signature it is: each account has its own, picked here. The one picked.
fn account_picker(ui: &mut Ui, f: &SignatureForm, s: &Session, t: &Tokens) -> Option<String> {
    let all = sending_accounts(s);
    if f.insert || all.len() < 2 {
        return None;
    }
    let mut chosen = None;
    ui.label(RichText::new(crate::say("Caixa de correio")).color(t.dim).small());
    let shown = all.iter().find(|(id, ..)| *id == f.account).map(|(_, email, _)| email.clone()).unwrap_or_default();
    egui::ComboBox::from_id_salt("signature-account")
        .width(ui.available_width().min(460.0))
        .selected_text(shown)
        .show_ui(ui, |ui| {
            let mut last = None;
            for (id, email, uses) in &all {
                let domain = domain_of(email);
                if last != domain {
                    ui.label(RichText::new(domain.clone().unwrap_or_default()).color(t.dim).small());
                    last = domain;
                }
                if ui.selectable_label(*id == f.account, format!("{email}  ({uses})")).clicked() && *id != f.account {
                    chosen = Some(id.clone());
                }
            }
        })
        .response
        .accessible_name(crate::say("Caixa de correio"));
    ui.add_space(6.0);
    chosen
}

/// Promail: the person's details in boxes, while the signature is as its template made it: each
/// change makes it again.
fn details_boxes(ui: &mut Ui, f: &mut SignatureForm, s: &Session, t: &Tokens) {
    let Some(from) = f.live() else { return };
    let known = f.known(s);
    let pages = matches!(from, Source::Template(i) if TEMPLATES.get(i).is_some_and(|p| p.has_socials()));
    let asked: Vec<(&str, &str)> = ASKED.iter().chain(if pages { PAGES.iter() } else { [].iter() }).copied().collect();
    let gap = 12.0;
    let width = ((ui.available_width() - gap * 2.0) / 3.0).floor();
    let mut told: Option<(&str, String)> = None;
    for row in asked.chunks(3) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (key, label) in row {
                ui.allocate_ui_with_layout(vec2(width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(width);
                    ui.label(RichText::new(crate::say(label)).color(t.dim).small());
                    let mut now = known.get(*key).cloned().unwrap_or_default();
                    let r =
                        ui.push_id(("signature-detail", *key), |ui| ui.add(crate::widgets::line_edit(&mut now).desired_width(f32::INFINITY))).inner;
                    if r.changed() {
                        told = Some((*key, now));
                    }
                    r.accessible_name(*label);
                });
            }
        });
        ui.add_space(2.0);
    }
    if let Some((key, now)) = told {
        f.tell(s, key, &now);
    }
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::say("O que ficar vazio não aparece na assinatura.")).color(t.dim).small());
        if ui.link(RichText::new(crate::say("Mudar o resto do texto")).small()).clicked() {
            f.source = None;
        }
    });
    ui.add_space(4.0);
}

/// The editor's state (undo, the selection); a copy starts afresh.
pub(crate) struct SignatureEditor(pub crate::rich_edit::Editor);

impl Clone for SignatureEditor {
    fn clone(&self) -> SignatureEditor {
        SignatureEditor(crate::rich_edit::Editor::new(self.0.id))
    }
}

impl std::fmt::Debug for SignatureEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SignatureEditor")
    }
}

/// A picker of signature names, "(none)" first, its label over it (they were beside, centred in
/// 150 points and ending in colons). Whether one was picked.
fn default_picker(ui: &mut Ui, t: &Tokens, id: &str, label: &str, names: &[String], value: &mut Option<String>) -> bool {
    let before = value.clone();
    crate::bidi::vertical(ui, |ui| {
        label_over(ui, t, label);
        let none = tl!("(none)").to_string();
        let r = egui::ComboBox::from_id_salt(id)
            .width(240.0)
            .selected_text(value.clone().unwrap_or_else(|| none.clone()))
            .show_ui(ui, |ui| {
                ui.selectable_value(value, None, none.as_str());
                for n in names {
                    ui.selectable_value(value, Some(n.clone()), n.as_str());
                }
            })
            .response
            // Named as its label over it says (that's painted, not handed on).
            .accessible_name(tl!(label));
        let choices: Vec<Option<String>> = std::iter::once(None).chain(names.iter().cloned().map(Some)).collect();
        crate::drop_down::keys(ui, &r, value, &choices);
    });
    *value != before
}

pub(crate) fn draw(ui: &mut Ui, f: &mut SignatureForm, s: &Session, t: &Tokens, acts: &mut Vec<Action>) -> bool {
    ui.set_width(crate::sizes::DIALOG_L);
    // Promail: saved a moment ago with "Guardar e continuar": the account has it now.
    if std::mem::take(&mut f.settled)
        && let Some(c) = s.account(&f.account).map(|a| &a.config)
    {
        f.before = (c.signatures.clone(), c.signature_new.clone(), c.signature_reply.clone());
    }
    title(ui, t, "Signatures");
    // Promail: another account's: this one's kept first.
    let next = account_picker(ui, f, s, t);
    if let Some(next) = next.filter(|_| f.is_empty() || f.problem().is_none()) {
        if !f.is_empty() {
            f.save(acts);
        }
        push_defaults(f, acts);
        *f = SignatureForm::new(s, &next, false);
    }
    // Which one: picked from the account's (the one being edited saved first), a new one, or
    // this one deleted.
    let mut pick: Option<Option<String>> = None;
    ui.horizontal_wrapped(|ui| {
        let shown = if f.editing.is_some() { f.name.clone() } else { tl!("New signature").to_string() };
        let r = egui::ComboBox::from_id_salt("signature-pick")
            .width(220.0)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for n in &f.names {
                    let on = f.editing.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(n));
                    if ui.selectable_label(on, n.as_str()).clicked() && !on {
                        pick = Some(Some(n.clone()));
                    }
                }
            })
            .response
            // Which signature is being edited: no label sits beside it.
            .accessible_name(tl!("Signature"));
        let was = f.editing.as_deref().and_then(|e| f.names.iter().position(|n| e.eq_ignore_ascii_case(n)));
        let mut at = was;
        let all: Vec<Option<usize>> = (0..f.names.len()).map(Some).collect();
        crate::drop_down::keys(ui, &r, &mut at, &all);
        if at != was
            && let Some(n) = at.and_then(|i| f.names.get(i))
        {
            pick = Some(Some(n.clone()));
        }
        if ui.button(tl!("New")).clicked() {
            pick = Some(None);
        }
        // Promail: the company's own, one click away.
        let company = s.account(&f.account).and_then(|a| s.organisation.signature_for(&a.config.email));
        if let Some(rule) = company.filter(|r| !r.locked) {
            let on = matches!(f.live(), Some(Source::Company)) && f.in_use();
            let label = crate::sayf!("Assinatura da {}" => "{} signature", rule.details.get("company").unwrap_or(&rule.name));
            if ui
                .add(egui::Button::new(label).selected(on))
                .on_hover_text(crate::say("A assinatura da empresa, com os seus dados e o logótipo, já em uso nesta caixa"))
                .clicked()
                && !on
            {
                f.use_company(s, acts);
            }
        }
        // Promail: a ready-made one to start from.
        if ui
            .add(egui::Button::new(crate::say("Modelos…")).selected(f.gallery))
            .on_hover_text(crate::say("Assinaturas prontas, com logótipo, fotografia ou ícones"))
            .clicked()
        {
            f.gallery = !f.gallery;
        }
        // Promail: one copied from another program, photo and all.
        if ui
            .button(crate::say("Colar assinatura"))
            .on_hover_text(crate::say("Copie a assinatura no Outlook, no Gmail ou noutro programa, com as imagens, e carregue aqui"))
            .clicked()
        {
            acts.push(Action::SignaturePaste);
        }
        if ui
            .button(crate::say("Importar…"))
            .on_hover_text(crate::say("Assinaturas exportadas pelo Promail, ou uma assinatura .htm do Outlook. As que já tem não são alteradas."))
            .clicked()
        {
            acts.push(Action::ImportSignatures);
        }
        let some = !f.is_empty() || !f.names.is_empty();
        let export = ui
            .add_enabled(some, egui::Button::new(crate::say("Exportar")))
            .on_hover_text(crate::say("Guardar num ficheiro, para outro computador ou outra pessoa"));
        egui::Popup::menu(&export).show(|ui| {
            if ui.add_enabled(!f.is_empty(), egui::Button::new(crate::say("Só esta assinatura…"))).clicked() {
                acts.push(Action::ExportSignatures { all: false });
                ui.close();
            }
            if ui.button(crate::say("Todas as desta caixa de correio…")).clicked() {
                acts.push(Action::ExportSignatures { all: true });
                ui.close();
            }
        });
        if ui.add_enabled(f.editing.is_some(), egui::Button::new(tl!("Delete"))).clicked()
            && let Some(name) = f.editing.take()
        {
            acts.push(Action::Run("account.removeSignature", json!({"account": f.account, "name": name})));
            f.names.retain(|n| !n.eq_ignore_ascii_case(&name));
            for d in [&mut f.for_new, &mut f.for_reply] {
                if d.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&name)) {
                    *d = None;
                }
            }
            let next = f.names.first().cloned();
            f.load(s, next.as_deref());
        }
    });
    // Saved first; one that can't be (its name) stays, to be put right.
    let problem = f.problem().filter(|_| !f.is_empty());
    if let Some(next) = pick.filter(|_| problem.is_none()) {
        if !f.is_empty() {
            f.save(acts);
        }
        f.load(s, next.as_deref());
    }
    if f.gallery {
        ui.add_space(6.0);
        let ready = f.is_empty() || f.problem().is_none();
        match signature_templates::gallery(ui, t, ready, &mut f.accent) {
            Some(Picked::Template(i)) => {
                f.use_template(s, i, acts);
            }
            Some(Picked::Close) => f.gallery = false,
            None => {}
        }
        if f.gallery {
            return true;
        }
    }
    ui.add_space(6.0);
    label_over(ui, t, "Name");
    let called = f.name.trim().to_string();
    // Promail: beside it, saved without closing, to go on to the next one.
    let mut keep = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 160.0).max(120.0);
        ui.add(crate::widgets::line_edit(&mut f.name).desired_width(w).char_limit(promail_engine::model::signature::MAX_SIGNATURE_NAME));
        keep = ui
            .add_enabled(f.problem().is_none() && !f.is_empty(), egui::Button::new(crate::say("Guardar e continuar")))
            .on_hover_text(crate::say("Guarda esta assinatura e deixa a janela aberta"))
            .clicked();
    });
    if keep {
        f.save(acts);
        push_defaults(f, acts);
        acts.push(Action::Notice(crate::sayf!("Assinatura «{}» guardada." => "Signature “{}” saved.", f.name.trim())));
        f.settled = true;
    }
    // A new one chosen by its name, named anew: still the one chosen.
    if f.editing.is_none() && f.name.trim() != called {
        let now = f.name.trim().to_string();
        for d in [&mut f.for_new, &mut f.for_reply] {
            if d.as_deref() == Some(called.as_str()) {
                *d = Some(now.clone());
            }
        }
    }
    ui.add_space(4.0);
    // Promail: the one shown, put to use with one click.
    if f.org_locked.is_none() {
        // One height, whichever it says: what's under it stays put.
        ui.allocate_ui_with_layout(vec2(ui.available_width(), crate::sizes::CONTROL_H), crate::bidi::row_from_start(egui::Align::Center), |ui| {
            ui.set_min_height(crate::sizes::CONTROL_H);
            if f.in_use() {
                ui.label(RichText::new(crate::say("Em uso nos e-mails novos e nas respostas.")).color(t.accent));
            } else if ui.add_enabled(!f.is_empty(), egui::Button::new(crate::say("Usar esta assinatura nos e-mails novos e nas respostas"))).clicked()
            {
                let name = f.editing.clone().unwrap_or_else(|| f.name.trim().to_string());
                f.for_new = Some(name.clone());
                f.for_reply = Some(name);
                f.picked = true;
            }
        });
        ui.add_space(4.0);
    }
    // Promail: seen as it looks, its words in boxes; formatted here, or HTML code made elsewhere (a business card in columns): the segmented
    // control every such choice has (it had a style of its own).
    let was_code = f.code.is_some();
    let mut code = was_code;
    let at = if !was_code {
        1
    } else if f.show_code {
        2
    } else {
        0
    };
    if let Some(i) = widgets::segmented(ui, t, "signature-kind", &["Visual", tl!("Formatted"), tl!("HTML code")], at) {
        code = i != 1;
        f.show_code = i == 2;
    }
    if code != was_code {
        f.switch(code);
    }
    if f.code.is_some() && !f.show_code {
        signature_visual(ui, f, s, t, acts);
    } else if f.code.is_some() {
        signature_code(ui, f, t, acts);
    } else {
        signature_text(ui, f, t, acts);
    }
    // Outlook's "Choose default signature", for this account.
    ui.add_space(8.0);
    let email = s.account(&f.account).map(|a| a.config.email.clone()).unwrap_or_default();
    ui.label(RichText::new(tf!("Default signatures for {email}", email = email)).font(theme::semibold(crate::sizes::BODY)).color(t.text));
    let mut names = f.names.clone();
    if f.editing.is_none() && !f.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(f.name.trim())) {
        names.push(f.name.trim().to_string());
    }
    // The account's first signature, not chosen for anything yet: shown for both, as it's saved.
    if !f.picked && f.names.is_empty() && f.editing.is_none() {
        let first = (!f.is_empty()).then(|| f.name.trim().to_string());
        f.for_new.clone_from(&first);
        f.for_reply = first;
    }
    // Promail: a new one, not chosen otherwise, is shown as the one used from now on.
    if !f.picked && f.editing.is_none() && !f.is_empty() && f.org_locked.is_none() {
        let name = f.name.trim().to_string();
        f.for_new = Some(name.clone());
        f.for_reply = Some(name);
    }
    if let Some(org) = &f.org_locked {
        ui.label(
            RichText::new(crate::sayf!("A empresa definiu a assinatura «{org}» para as mensagens novas e as respostas. As suas assinaturas ficam guardadas e podem ser inseridas numa mensagem pelo botão Assinatura." => "Your company set the signature “{org}” for new messages and replies. Your own signatures are kept and can be put in a message with the Signature button."
            ))
            .color(t.dim)
            .small(),
        );
    }
    ui.add_enabled_ui(f.org_locked.is_none(), |ui| {
        ui.horizontal(|ui| {
            f.picked |= default_picker(ui, t, "signature-new", "New messages", &names, &mut f.for_new);
            ui.add_space(12.0);
            f.picked |= default_picker(ui, t, "signature-reply", "Replies and forwards", &names, &mut f.for_reply);
        });
    });
    // Promail: the same signature for the domain's other accounts.
    let (domain, others) = domain_accounts(s, &f.account);
    if !others.is_empty() && !f.is_empty() {
        ui.add_space(4.0);
        let label = tf!("Also copy it to the other @{domain} accounts ({n})", domain = domain, n = others.len());
        ui.checkbox(&mut f.to_domain, label)
            .on_hover_text(tl!("Each one gets this signature as it is here, and its defaults; it can be changed after in that account."));
    }
    let problem = f.problem().filter(|_| !f.is_empty());
    if let Some(p) = &problem {
        ui.label(RichText::new(p.as_str()).color(t.danger).small());
    }
    let (ok, cancel) = buttons(ui, t, if f.insert { "Save and insert" } else { "Save" }, problem.is_none());
    // Promail: Esc saves and closes as Save does; with nothing in it, or a name to put right, it
    // only closes (nothing to keep) or stays (the problem shown).
    let closing = std::mem::take(&mut f.closing);
    if closing && problem.is_some() && !f.is_empty() {
        return true;
    }
    if ok || closing {
        let empty = f.is_empty();
        f.save(acts);
        push_defaults(f, acts);
        if f.to_domain && !empty {
            copy_to_domain(f, &others, acts);
        }

        if f.insert && !empty {
            acts.push(Action::InsertSignature(Some(f.name.trim().to_string())));
        }
        return false;
    }
    // Cancel: nothing changed, what was saved on switching or deleted here included.
    if cancel {
        f.put_back(s, acts);
    }
    !cancel
}

/// The account's defaults as they're chosen; one that isn't kept (emptied) is none.
fn push_defaults(f: &SignatureForm, acts: &mut Vec<Action>) {
    let kept = |d: &Option<String>| d.clone().filter(|n| f.names.iter().any(|x| x.eq_ignore_ascii_case(n)));
    acts.push(Action::Run("account.signatureDefaults", json!({"account": f.account, "new": kept(&f.for_new), "reply": kept(&f.for_reply)})));
}

/// The signature as saved, into each of `others` under the same name (one of that name there is
/// replaced), and for new messages, replies or both as it is here.
fn copy_to_domain(f: &SignatureForm, others: &[String], acts: &mut Vec<Action>) {
    let name = f.name.trim().to_string();
    let mut sig = f.params();
    if let Some(o) = sig.as_object_mut() {
        o.remove("was");
    }
    let mine = |d: &Option<String>| d.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&name));
    for id in others {
        let mut v = sig.clone();
        v["account"] = json!(id);
        acts.push(Action::Run("account.setSignature", v));
        let mut d = json!({"account": id});
        if mine(&f.for_new) {
            d["new"] = json!(name);
        }
        if mine(&f.for_reply) {
            d["reply"] = json!(name);
        }
        if d.as_object().is_some_and(|o| o.len() > 1) {
            acts.push(Action::Run("account.signatureDefaults", d));
        }
    }
}

/// The signature formatted in its own editor, with its bar.
fn signature_text(ui: &mut Ui, f: &mut SignatureForm, t: &Tokens, acts: &mut Vec<Action>) {
    ui.label(RichText::new(tl!("Paste one from Outlook or Word and it keeps its look; Ctrl+B, Ctrl+I and Ctrl+U format it.")).color(t.dim).small());
    // Its pictures from the web can't be here (issue #91): the code has them.
    if f.kept_code.is_some() {
        ui.label(
            RichText::new(tl!("Its pictures from the web aren't shown here. Go back to HTML code without changing it here, and they're kept."))
                .color(t.danger)
                .small(),
        );
    }
    let SignatureForm { compose, editor, .. } = f;
    crate::rich_edit::signature_bar(ui, t, &mut editor.0, compose, acts);
    // A picture on the clipboard is pasted as a picture (as into a message).
    if ui.memory(|m| m.has_focus(crate::rich_edit::body_id(compose)))
        && ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(e, egui::Event::PasteImage(_))
                    || matches!(e, egui::Event::Key { key: egui::Key::V, pressed: true, modifiers, .. } if modifiers.command)
            })
        })
    {
        acts.push(Action::SignaturePicture { paste: true });
    }
    egui::Frame::new().stroke(egui::Stroke::new(1.0, t.border)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("signature-text").max_height(200.0).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_min_height(200.0);
            crate::rich_edit::body(ui, t, &mut editor.0, compose, None, acts);
            crate::rich_edit::link_dialog(ui, t, &mut editor.0, compose);
        });
    });
    picture_bar(ui, f, t);
}

/// Promail: the picture clicked in the signature, sized by name or taken out (dragging its
/// corner and right-clicking it were the only ways, and nobody found them).
fn picture_bar(ui: &mut Ui, f: &mut SignatureForm, t: &Tokens) {
    use promail_engine::mime::rich::{Style, Styles, splice};
    let sel = f.editor.0.sel.clone();
    let style = (sel.end == sel.start + 1).then(|| f.compose.styles.style(sel.start));
    let Some((cid, width)) = style.and_then(|st| st.picture.clone().map(|c| (c, st.picture_width))) else {
        if !f.compose.inline.is_empty() {
            ui.label(RichText::new(crate::say("Clique numa imagem para mudar o tamanho ou a remover.")).color(t.dim).small());
        }
        return;
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::say("Imagem:")).color(t.dim));
        for (label, w) in [
            (crate::say("Pequena"), Some(90u16)),
            (crate::say("Média"), Some(160)),
            (crate::say("Grande"), Some(260)),
            (crate::say("Tamanho original"), None),
        ] {
            if ui.selectable_label(width == w, label).clicked() {
                let mut styles = std::mem::take(&mut f.compose.styles);
                styles.restyle(&f.compose.body, sel.clone(), |s| Style { picture_width: w, ..s.clone() });
                f.compose.styles = styles;
            }
        }
        ui.add_space(8.0);
        if ui.button(crate::say("Remover imagem")).clicked() {
            splice(&mut f.compose.body, &mut f.compose.styles, sel.clone(), "", &Styles::default());
            f.editor.0.sel = sel.start..sel.start;
            let body = f.compose.body.clone();
            let still = |c: &str| {
                body.chars()
                    .enumerate()
                    .any(|(i, ch)| ch == promail_engine::mime::rich::PICTURE && f.compose.styles.style(i).picture.as_deref() == Some(c))
            };
            if !still(&cid) {
                f.compose.inline.retain(|p| p.cid != cid);
            }
        }
    });
}

/// Promail: the signature as it will be sent, its photo and logo changed with a button and its
/// words in boxes.
fn signature_visual(ui: &mut Ui, f: &mut SignatureForm, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    // Ctrl+V with no box being typed in: what was copied, as a new signature.
    if ui.memory(|m| m.focused().is_none()) && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_))))
    {
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Paste(_) | egui::Event::PasteImage(_))));
        acts.push(Action::SignaturePaste);
    }
    let code = f.code.clone().unwrap_or_default();
    if code.trim().is_empty() {
        ui.add_space(12.0);
        ui.label(
            RichText::new(crate::say("Carregue na assinatura da empresa, escolha um modelo em «Modelos…», ou copie uma assinatura de outro programa e carregue em «Colar assinatura»."))
                .color(t.dim),
        );
        ui.add_space(12.0);
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if f.has_template_picture(true)
            && ui
                .button(crate::say("Escolher fotografia…"))
                .on_hover_text(crate::say("A sua fotografia no lugar da do modelo (fica redonda)"))
                .clicked()
        {
            acts.push(Action::SignatureTemplatePicture { photo: true });
        }
        if f.has_template_picture(false)
            && ui.button(crate::say("Escolher logótipo…")).on_hover_text(crate::say("O seu logótipo no lugar do do modelo")).clicked()
        {
            acts.push(Action::SignatureTemplatePicture { photo: false });
        }
        let others = visual::changeable(&code);
        for (i, n) in others.iter().take(6).enumerate() {
            let label = if others.len() == 1 {
                crate::say("Trocar imagem…").to_string()
            } else {
                crate::sayf!("Trocar imagem {}…" => "Change picture {}…", i + 1)
            };
            if ui.button(label).clicked() {
                acts.push(Action::SignatureCodePicture(*n));
            }
        }
        if !f.web.is_empty() {
            ui.spinner();
            ui.label(RichText::new(crate::say("A trazer as imagens…")).color(t.dim).small());
        } else if f.visual.web && ui.link(crate::say("Mostrar as imagens da Internet")).clicked() {
            acts.push(Action::SignatureWebPictures);
        }
    });
    if f.has_stand_in() {
        ui.label(RichText::new(crate::say("A imagem de exemplo do modelo não é enviada: escolha a sua.")).color(t.dim).small());
    }
    ui.add_space(4.0);
    let details = f.details(s);
    f.visual.follow(&code, &f.pictures, &details);
    if let Some((code, typed)) = f.visual.show(ui, t, &f.pictures, f.live().is_none()) {
        f.code = Some(code);
        f.typed.extend(typed.into_iter().map(|(k, v)| (k.to_string(), v)));
    }
    ui.add_space(6.0);
    details_boxes(ui, f, s, t);
}

/// The signature as HTML code: the code, from a file too, saved as written.
fn signature_code(ui: &mut Ui, f: &mut SignatureForm, t: &Tokens, acts: &mut Vec<Action>) {
    ui.label(
        RichText::new(tl!("Paste the HTML of a signature made elsewhere, or open one saved as a web page (Outlook's .htm). It's sent as written, and shown so while you write."))
            .color(t.dim)
            .small(),
    );
    ui.horizontal(|ui| {
        if ui.button(tl!("From a file…")).clicked() {
            acts.push(Action::SignatureFile);
        }
        // Promail: a template's logo and photo, replaced by the person's own.
        if f.has_template_picture(false)
            && ui.button(crate::say("Escolher logótipo…")).on_hover_text(crate::say("Trocar o logótipo do modelo por uma imagem sua")).clicked()
        {
            acts.push(Action::SignatureTemplatePicture { photo: false });
        }
        if f.has_template_picture(true)
            && ui
                .button(crate::say("Escolher fotografia…"))
                .on_hover_text(crate::say("Trocar a fotografia do modelo por uma sua (fica redonda)"))
                .clicked()
        {
            acts.push(Action::SignatureTemplatePicture { photo: true });
        }
    });
    let code = f.code.get_or_insert_with(String::new);
    egui::Frame::new().stroke(egui::Stroke::new(1.0, t.border)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
        egui::ScrollArea::vertical().id_salt("signature-code").max_height(200.0).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_min_height(200.0);
            ui.add(egui::TextEdit::multiline(code).code_editor().desired_width(f32::INFINITY).frame(egui::Frame::NONE));
        });
    });
}

/// Promail: the most an imported file of signatures is read.
pub(crate) const SIGNATURES_FILE_MAX: u64 = 64 * 1024 * 1024;

/// Promail: signatures as a file: each its name, text, look and code, with its pictures in it;
/// nothing of the account's.
pub(crate) fn signatures_file(list: &[Value]) -> Vec<u8> {
    let kept: Vec<Value> = list
        .iter()
        .map(|v| {
            let of = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
            json!({"name": of("name"), "signature": of("signature"), "html": of("html"), "code": of("code")})
        })
        .collect();
    serde_json::to_vec_pretty(&json!({"promailSignatures": 1, "signatures": kept})).unwrap_or_default()
}

/// Promail: the signatures in such a file, as `account.setSignature` takes them (none when it
/// isn't one).
pub(crate) fn signatures_in(bytes: &[u8]) -> Vec<Value> {
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let Ok(v) = serde_json::from_slice::<Value>(text) else { return Vec::new() };
    if v.get("promailSignatures").is_none() {
        return Vec::new();
    }
    let all = v.get("signatures").and_then(Value::as_array).cloned().unwrap_or_default();
    all.iter()
        .take(promail_engine::model::signature::MAX_SIGNATURES)
        .map(|g| {
            let of = |k: &str| g.get(k).and_then(Value::as_str).unwrap_or("");
            let mut out = json!({"name": of("name"), "signature": of("signature")});
            for k in ["html", "code"] {
                if !of(k).trim().is_empty() {
                    out[k] = json!(of(k));
                }
            }
            out
        })
        .collect()
}
