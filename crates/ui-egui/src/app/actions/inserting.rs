//! What goes into the message being written, or the signature being edited: pictures, a
//! signature, files attached.

use crate::*;

impl MailApp {
    pub(super) fn insert_signature(&mut self, name: Option<String>) {
        let mut p = json!({"at": self.picture_at()});
        if let Some(name) = name {
            p["name"] = json!(name);
        }
        let r = self.session.run("compose.insertSignature", &p);
        match r {
            Ok(v) => {
                // The cursor after it.
                let end = v.get("end").and_then(serde_json::Value::as_u64).and_then(|e| usize::try_from(e).ok()).unwrap_or(0);
                if let Some(ed) = self.ui.editor.as_mut() {
                    ed.refocus = Some(end..end);
                }
            }
            Err(e) => self.session.notice(e.to_string(), true),
        }
    }

    /// Pictures from files, at the cursor (the browser's picker answers later).
    pub(super) fn insert_picture(&mut self) {
        if self.services.pick_later(&crate::Picked::Picture) {
            return;
        }
        for p in self.services.pick_pictures() {
            // Wider than a page: in at a page's width (its header read, nothing decoded).
            let head = read_capped(&p, 1 << 20);
            let size = head.ok().as_deref().and_then(rich_edit::own_size);
            let (width, line) = (rich_edit::fitted_width(size), rich_edit::own_line(size));
            let r =
                self.session.run("compose.insertPicture", &self.picture_place(json!({"path": p.to_string_lossy(), "width": width, "line": line})));
            self.place_picture(r);
        }
    }

    pub(super) fn paste_picture(&mut self) {
        // Formatted text that came with a picture (from Word or a web page) was pasted
        // as text.
        let text = clipboard_html().is_some_and(|h| !promail_engine::mime::pasted_html(&h).0.trim().is_empty());
        if !text && let Some(png) = self.services.clipboard_picture() {
            let size = rich_edit::own_size(&png);
            let (width, line) = (rich_edit::fitted_width(size), rich_edit::own_line(size));
            let handed = self.session.hand(png);
            let params = self.picture_place(json!({"name": "pasted.png", "handed": handed, "width": width, "line": line}));
            let r = self.session.run("compose.insertPicture", &params);
            self.place_picture(r);
        }
    }

    /// Files attached (the browser's picker answers later).
    pub(super) fn attach_files(&mut self) {
        if self.services.pick_later(&crate::Picked::Attach) {
            return;
        }
        for p in self.services.pick_files() {
            self.run("compose.attach", json!({"path": p.to_string_lossy()}));
        }
    }

    /// Where a picture goes: at the cursor in the message.
    pub(crate) fn picture_at(&self) -> usize {
        let n = self.session.compose.as_ref().map_or(0, |c| c.body.chars().count());
        self.ui.editor.as_ref().filter(|e| self.session.compose.as_ref().is_some_and(|c| c.id == e.id)).map_or(n, |e| e.sel.start.min(n))
    }

    /// Where a picture goes, put into `params`: the text's cursor, or that of the block of the
    /// quoted original being changed (`quoteCell`).
    pub(crate) fn picture_place(&self, mut params: serde_json::Value) -> serde_json::Value {
        match self.quote_cell() {
            Some((n, at)) => {
                params["at"] = json!(at);
                params["quoteCell"] = json!(n);
            }
            None => params["at"] = json!(self.picture_at()),
        }
        params
    }

    /// The block of the quoted original with the cursor, and where in it the cursor is.
    fn quote_cell(&self) -> Option<(usize, usize)> {
        let c = self.session.compose.as_ref().filter(|c| c.quote.is_some())?;
        let (id, n) = self.ui.quote_focus.filter(|(id, _)| *id == c.id)?;
        Some((n, self.ui.quote_editors.get(&(id, n)).map_or(0, |e| e.sel.start)))
    }

    /// A picture for the contact being edited (issue #307), chosen from files (the browser's
    /// picker answers later).
    pub(crate) fn contact_picture(&mut self) {
        if !matches!(self.ui.dialog, Some(Dialog::Contact(_))) || self.services.pick_later(&crate::Picked::ContactPicture) {
            return;
        }
        let Some(p) = self.services.pick_pictures().into_iter().next() else { return };
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        // Larger than a picture is read, or not read at all: refused as it's decoded.
        let data = read_capped(&p, (30 << 20) + 1).unwrap_or_default();
        self.contact_picture_picked(&name, &data);
    }

    /// The picture file `name` as the contact's being edited, shrunk to what a card keeps.
    pub(crate) fn contact_picture_picked(&mut self, name: &str, data: &[u8]) {
        let picture = crate::pim_dialogs::picture_for_contact(data);
        let Some(Dialog::Contact(f)) = self.ui.dialog.as_mut() else { return };
        match picture {
            Some(p) => {
                f.photo = Some(p.into());
                f.photo_changed = true;
            }
            None => self.session.notice(tf!("{name} can't be a contact's picture: it isn't a picture Promail can read", name = name), true),
        }
    }

    /// A picture into the signature being edited, at its cursor: pasted, or chosen from files.
    pub(crate) fn signature_picture(&mut self, paste: bool) {
        /// Promail: the widest or tallest a signature's picture is kept, in pixels (twice what it
        /// shows at, for sharp screens).
        const SIGNATURE_PICTURE_SIDE: u32 = 640;
        use promail_engine::mime::{InlinePicture, SIGNATURE_PICTURE_MAX, SIGNATURE_PICTURE_TYPES, SIGNATURE_PICTURES, mime_from_name};
        if !matches!(self.ui.dialog, Some(Dialog::Signature(_))) {
            return;
        }
        let pictures: Vec<(String, Vec<u8>)> = if paste {
            self.services.clipboard_picture().map(|png| ("pasted.png".to_string(), png)).into_iter().collect()
        } else {
            let read = |p: &std::path::PathBuf| {
                // Promail: up to 25 MB read, made small below (a phone's photo, a big logo).
                let v = read_capped(p, (25 << 20) + 1).ok()?;
                Some((p.file_name()?.to_string_lossy().to_string(), v))
            };
            self.services.pick_pictures().iter().filter_map(read).collect()
        };
        let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() else { return };
        for (name, data) in pictures {
            let mut mime = mime_from_name(&name);
            let mut size = rich_edit::own_size(&data);
            // Promail: too big or too wide for a signature, made small rather than refused.
            let mut data = data;
            let mut name = name;
            if (data.len() > SIGNATURE_PICTURE_MAX || size.is_some_and(|(w, h)| w > SIGNATURE_PICTURE_SIDE || h > SIGNATURE_PICTURE_SIDE))
                && data.len() <= 25 << 20
                && let Some((png, _, _)) = crate::dialogs::fitted_logo(&data, (SIGNATURE_PICTURE_SIDE / 2, SIGNATURE_PICTURE_SIDE / 2))
            {
                data = png;
                mime = "image/png";
                size = rich_edit::own_size(&data);
                name = format!("{}.png", name.rsplit_once('.').map_or(name.as_str(), |(b, _)| b));
            }
            if data.len() > SIGNATURE_PICTURE_MAX
                || f.compose.inline.len() >= SIGNATURE_PICTURES
                || size.is_none()
                || !SIGNATURE_PICTURE_TYPES.contains(&mime)
            {
                self.session
                    .notice(crate::sayf!("{name} não pode entrar na assinatura: use PNG, JPEG, GIF ou WebP (até 25 MB), no máximo 10 imagens" => "{name} can't go in the signature: use PNG, JPEG, GIF or WebP (up to 25 MB), 10 pictures at most"), true);
                continue;
            }
            let cid = (1..).map(promail_engine::mime::signature_cid).find(|c| !f.compose.inline.iter().any(|p| &p.cid == c)).unwrap_or_default();
            f.compose.inline.push(InlinePicture { cid: cid.clone(), name, mime: mime.to_string(), data });
            let n = f.compose.body.chars().count();
            let at = f.editor.0.sel.start.min(n);
            // Promail: a signature's picture goes in at a signature's size (a logo, a photo):
            // up to 160 points wide, changed after from the bar under the editor.
            let width = size.filter(|(w, _)| *w > 160).map(|_| 160u16);
            promail_engine::cmd::insert_picture_at(&mut f.compose, at, &cid, width);
            f.editor.0.sel = at + 1..at + 1;
            f.editor.0.refocus = Some(at + 1..at + 1);
        }
    }

    /// Promail: a ready-made signature's logo or photo (`photo`) replaced by a picture chosen
    /// from files; a large one is made small (it needn't be 1 MB already).
    pub(crate) fn signature_template_picture(&mut self, photo: bool) {
        /// The largest picture read to be made small.
        const READ_MAX: u64 = 25 << 20;
        if !matches!(self.ui.dialog, Some(Dialog::Signature(_))) {
            return;
        }
        let Some(path) = self.services.pick_pictures().into_iter().next() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let bytes = read_capped(&path, READ_MAX + 1).ok().filter(|b| b.len() as u64 <= READ_MAX);
        let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() else { return };
        if !bytes.is_some_and(|b| f.choose_template_picture(photo, &b)) {
            self.session.notice(crate::sayf!("{name} não pode ser usada: escolha uma imagem PNG, JPEG, GIF ou WebP (até 25 MB)" => "{name} can't be used: choose a PNG, JPEG, GIF or WebP picture (up to 25 MB)"), true);
        }
    }

    /// Promail: picture `n` of the signature's code replaced by a picture chosen from files.
    pub(crate) fn signature_code_picture(&mut self, n: usize) {
        if !matches!(self.ui.dialog, Some(Dialog::Signature(_))) {
            return;
        }
        let Some(path) = self.services.pick_pictures().into_iter().next() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let bytes = read_capped(&path, (25 << 20) + 1).unwrap_or_default();
        let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() else { return };
        if bytes.len() > 25 << 20 || !f.change_picture(n, &bytes) {
            self.session.notice(crate::sayf!("{name} não pode ser usada: escolha uma imagem PNG, JPEG, GIF ou WebP (até 25 MB)" => "{name} can't be used: choose a PNG, JPEG, GIF or WebP picture (up to 25 MB)"), true);
        }
    }

    /// Promail: the signature on the clipboard, copied from another program with its look and
    /// its pictures, as a new one: laid out as it was, its pictures kept in it (those on the web
    /// fetched, as it's shown). A picture alone is a signature too.
    pub(crate) fn signature_paste(&mut self) {
        use crate::dialogs::signature_visual as visual;
        if !matches!(self.ui.dialog, Some(Dialog::Signature(_))) {
            return;
        }
        let html = clipboard_html().filter(|h| {
            let text = !promail_engine::mime::pasted_html(h).0.trim().is_empty();
            text || h.to_ascii_lowercase().contains("<table")
        });
        let code = match html {
            Some(h) => Some(visual::small_pictures(&h)),
            None => self.services.clipboard_picture().and_then(|b| visual::picture_code(&b)),
        };
        let Some(code) = code else {
            self.session.notice(crate::say("Não há nenhuma assinatura copiada. Selecione a assinatura no Outlook, no Gmail ou noutro programa, copie-a (Ctrl+C) e volte a carregar em «Colar assinatura»."), true);
            return;
        };
        let mut acts = Vec::new();
        let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() else { return };
        let Some((web, lost)) = f.use_pasted(&self.session, &code, &mut acts) else {
            self.session.notice(crate::say("Dê primeiro um nome válido à assinatura que está a editar."), true);
            return;
        };
        for a in acts {
            self.act(a);
        }
        self.session.fetch_pictures(&web);
        if lost > 0 {
            self.session.notice(
                crate::say(
                    "Uma imagem não veio com a cópia, porque o outro programa não a entregou. Use «Trocar imagem…» para a escolher do computador.",
                ),
                true,
            );
        }
    }

    /// Promail: account `account`'s picture chosen from files (its middle square, made small),
    /// or (`remove`) taken away.
    pub(crate) fn account_photo(&mut self, account: &str, remove: bool) {
        if remove {
            if let Err(e) = self.session.set_account_photo(account, None) {
                self.session.notice(e.to_string(), true);
            }
            return;
        }
        if self.services.pick_later(&crate::Picked::AccountPhoto(account.to_string())) {
            return;
        }
        let Some(p) = self.services.pick_pictures().into_iter().next() else { return };
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let data = read_capped(&p, (30 << 20) + 1).unwrap_or_default();
        self.account_photo_picked(account, &name, &data);
    }

    /// The picture file `name` as account `account`'s picture.
    pub(crate) fn account_photo_picked(&mut self, account: &str, name: &str, data: &[u8]) {
        let Some(png) = crate::promail_avatar::photo_for_account(data) else {
            self.session.notice(format!("{name}: {}", tl!("This picture can't be shown.")), true);
            return;
        };
        if let Err(e) = self.session.set_account_photo(account, Some(&png)) {
            self.session.notice(e.to_string(), true);
        }
    }

    /// A signature saved as a web page, as the one being edited's HTML code (issue #11): an
    /// Outlook `.htm` signature, its pictures read from the folder beside it (that folder only,
    /// pictures only, each 1 MB at most).
    pub(crate) fn signature_file(&mut self) {
        use promail_engine::mime;
        if !matches!(self.ui.dialog, Some(Dialog::Signature(_))) {
            return;
        }
        let Some(path) = self.services.pick_files().into_iter().next() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let read = read_capped(&path, mime::SIGNATURE_CODE_MAX as u64 + 1);
        let bytes = match read {
            Ok(b) if b.len() <= mime::SIGNATURE_CODE_MAX => b,
            _ => {
                self.session.notice(tf!("{name} can't be read as a signature", name = name), true);
                return;
            }
        };
        let html = signature_page(&path, &bytes);
        if let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() {
            f.take_code(&html);
        }
    }

    /// Promail: the signature being edited, as it is now, or every one of its account, to a file
    /// where the person says.
    pub(crate) fn export_signatures(&mut self, all: bool) {
        let Some(Dialog::Signature(f)) = &self.ui.dialog else { return };
        let (name, list) = f.to_export(&self.session, all);
        if list.is_empty() {
            self.session.notice(crate::say("Não há nenhuma assinatura para exportar."), true);
            return;
        }
        let n = list.len();
        let bytes = crate::dialogs::signatures_file(&list);
        let file = if self.services.downloads() {
            self.services.download(&name, &bytes);
            name
        } else {
            let Some(path) = self.services.save_path(&name) else { return };
            if let Err(e) = std::fs::write(&path, &bytes) {
                self.session.notice(crate::sayf!("Não foi possível guardar o ficheiro: {e}" => "The file couldn't be saved: {e}"), true);
                return;
            }
            path.file_name().unwrap_or_default().to_string_lossy().to_string()
        };
        let what = if n == 1 {
            crate::say("1 assinatura exportada").to_string()
        } else {
            crate::sayf!("{n} assinaturas exportadas" => "{n} signatures exported")
        };
        self.session.notice(crate::sayf!("{what} para {file}." => "{what} to {file}."), false);
    }

    /// Promail: signatures from a file Promail exported, or one saved as a web page (Outlook's
    /// `.htm`), added to the account being edited: none there is replaced, and the last one is
    /// shown.
    pub(crate) fn import_signatures(&mut self) {
        use promail_engine::mime;
        if !matches!(self.ui.dialog, Some(Dialog::Signature(_))) {
            return;
        }
        let Some(path) = self.services.pick_signatures_file() else { return };
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let most = crate::dialogs::SIGNATURES_FILE_MAX;
        let bytes = match read_capped(&path, most + 1) {
            Ok(b) if b.len() as u64 <= most => b,
            _ => {
                self.session.notice(crate::sayf!("Não foi possível ler {file}." => "{file} couldn't be read."), true);
                return;
            }
        };
        let page = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("htm") || e.eq_ignore_ascii_case("html"));
        let found = if page && bytes.len() <= mime::SIGNATURE_CODE_MAX {
            let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            vec![json!({"name": name, "signature": "", "code": signature_page(&path, &bytes)})]
        } else {
            crate::dialogs::signatures_in(&bytes)
        };
        if found.is_empty() {
            self.session
                .notice(crate::sayf!("{file} não tem assinaturas. Escolha um ficheiro exportado pelo Promail ou uma assinatura .htm do Outlook." => "{file} has no signatures. Choose a file exported by Promail or an Outlook .htm signature."), true);
            return;
        }
        // The one being edited is kept first, as on picking another.
        let mut acts = Vec::new();
        let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() else { return };
        if !f.keep_first(&mut acts) {
            self.session.notice(crate::say("Dê primeiro um nome válido à assinatura que está a editar."), true);
            return;
        }
        let account = f.account.clone();
        for a in acts {
            self.act(a);
        }
        let (mut added, mut why) = (Vec::new(), None);
        for mut sig in found {
            let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() else { return };
            let name = f.name_for(sig.get("name").and_then(serde_json::Value::as_str).unwrap_or(""));
            sig["name"] = json!(name);
            sig["account"] = json!(account);
            match self.session.run("account.setSignature", &sig) {
                Ok(v) if v.get("saved").is_some() => {
                    f.names.push(name.clone());
                    added.push(name);
                }
                Ok(_) => why = Some(crate::say("está vazia").to_string()),
                Err(e) => why = Some(e.to_string()),
            }
        }
        if let Some(Dialog::Signature(f)) = self.ui.dialog.as_mut() {
            f.imported(&self.session, &added);
        }
        let text = match (added.as_slice(), why) {
            ([], why) => crate::sayf!("Nenhuma assinatura foi importada: {}." => "No signature was imported: {}.", why.unwrap_or_default()),
            ([one], None) => crate::sayf!("Assinatura «{one}» importada." => "Signature “{one}” imported."),
            (many, None) => crate::sayf!("{} assinaturas importadas." => "{} signatures imported.", many.len()),
            (some, Some(why)) => crate::sayf!("{} importadas; as outras não: {why}." => "{} imported; the others weren't: {why}.", some.len()),
        };
        self.session.notice(text, added.is_empty());
    }

    pub(crate) fn place_picture(&mut self, r: promail_engine::CmdResult) {
        match r {
            // In place: the cursor goes after it.
            Ok(v) => {
                let cell = self.quote_cell().and_then(|(n, _)| self.session.compose.as_ref().map(|c| (c.id, n)));
                let ed = match cell {
                    Some(k) => self.ui.quote_editors.get_mut(&k),
                    None => self.ui.editor.as_mut(),
                };
                if let Some(e) = ed {
                    let end = v.get("end").and_then(serde_json::Value::as_u64).and_then(|e| usize::try_from(e).ok()).unwrap_or(e.sel.start + 1);
                    e.sel = end..end;
                }
            }
            Err(e) => self.session.notice(e.to_string(), true),
        }
    }
}

/// A signature saved as a web page as HTML code, its pictures read from the folder beside it
/// (that folder only, pictures only, each 1 MB at most).
fn signature_page(path: &std::path::Path, bytes: &[u8]) -> String {
    use promail_engine::mime;
    let folder = path.parent().and_then(|p| p.canonicalize().ok());
    mime::local_pictures(&mime::pictures_beside(&mime::signature_file(bytes)), |src| {
        let folder = folder.as_ref()?;
        let rel = percent_decoded(src.trim().get(5..)?);
        let file = folder.join(rel.trim_start_matches(['/', '\\'])).canonicalize().ok()?;
        let meta = std::fs::metadata(&file).ok()?;
        if !file.starts_with(folder) || !meta.is_file() || meta.len() > mime::SIGNATURE_PICTURE_MAX as u64 {
            return None;
        }
        let kind = mime::mime_from_name(&file.file_name()?.to_string_lossy()).to_string();
        mime::SIGNATURE_PICTURE_TYPES.contains(&kind.as_str()).then_some(())?;
        Some((kind, std::fs::read(&file).ok()?))
    })
}

/// A file's first `max` bytes (all of it, when it's no bigger): what's read of a file picked,
/// which can be of any size.
fn read_capped(path: &std::path::Path, max: u64) -> std::io::Result<Vec<u8>> {
    let mut v = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(std::fs::File::open(path)?, max), &mut v)?;
    Ok(v)
}

/// `%20` and the like decoded (an address in a saved web page), as UTF-8, else in Windows'
/// Western characters, which Outlook writes a name with an accent in (`Andr%E9_files`).
fn percent_decoded(s: &str) -> String {
    promail_engine::mime::signature_file(&promail_engine::model::mailto::percent_decode_bytes(s))
}
