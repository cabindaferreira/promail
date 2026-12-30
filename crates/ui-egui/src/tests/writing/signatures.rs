//! Signatures (issue #11): several by name, made, renamed and deleted in the editor, with one
//! for new messages and one for replies; picked from the message's Signature menu; and as HTML
//! code, from a file saved as Outlook saves one, and back to the formatted editor.

use super::*;
use std::path::PathBuf;

/// Services whose file picker gives this file.
struct PicksFile(PathBuf);

impl crate::Services for PicksFile {
    stub_services!(clock, save_path, open_path);
    fn pick_files(&mut self) -> Vec<PathBuf> {
        vec![self.0.clone()]
    }
}

fn form(a: &MailApp) -> &crate::dialogs::SignatureForm {
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_ref() else { panic!("the editor is open") };
    f
}

/// Outlook's `.htm`: Western characters, VML around its picture, the picture in the folder
/// beside it; one that points out of that folder isn't read. Saved, it's the account's code.
#[test]
fn an_outlook_signature_file_becomes_the_code() {
    let (mut a, dir) = app("signature-file");
    let ctx = egui::Context::default();
    let folder = dir.join("Signatures");
    std::fs::create_dir_all(folder.join("Andr\u{e9} Moss_files")).unwrap();
    let png = promail_engine::sample::sample_png();
    std::fs::write(folder.join("Andr\u{e9} Moss_files").join("image001.png"), &png).unwrap();
    std::fs::write(dir.join("secret.png"), &png).unwrap();
    let mut htm = b"<html xmlns:v=\"urn:schemas-microsoft-com:vml\"><head><meta http-equiv=Content-Type content=\"text/html; charset=windows-1252\">\
        <style>p.MsoNormal{margin:0}</style></head><body lang=EN-US><div class=WordSection1><table><tr><td>\
        <!--[if gte vml 1]><v:shape><v:imagedata src=\"Andr%E9%20Moss_files/image001.png\"/></v:shape><![endif]-->\
        <![if !vml]><img width=80 height=80 src=\"Andr%E9%20Moss_files/image001.png\"><![endif]></td>\
        <td><p class=MsoNormal><b>Andr\xe9 Moss</b></p><p class=MsoNormal>Caf\xe9 \x96 Sales</p>\
        <img src=\"../secret.png\"></td></tr></table></div></body></html>"
        .to_vec();
    htm.retain(|b| *b != b'\r');
    let file = folder.join("Andr\u{e9} Moss.htm");
    std::fs::write(&file, &htm).unwrap();
    a.services = Box::new(PicksFile(file));
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    a.act(crate::Action::SignatureFile);
    let f = form(&a);
    let code = f.code.clone().expect("in code");
    assert!(code.starts_with("<div class=WordSection1>") && code.contains("Andr\u{e9} Moss") && code.contains("Caf\u{e9} \u{2013} Sales"), "{code}");
    assert!(code.contains("src=\"picture:1\"") && !code.contains("v:imagedata") && !code.contains("<![if"), "{code}");
    assert_eq!(f.pictures.len(), 1, "the one beside it, not the one outside its folder");
    assert!(code.contains("<img src=\"file:../secret.png\">"), "left as written, as a file it may not read: {code}");

    // To the formatted editor and back: the text and look, then the code again.
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    let code = promail_engine::mime::code_with_pictures(f.code.as_deref().unwrap_or(""), &f.pictures);
    a.run("account.setSignature", json!({"account": "sample", "signature": "", "code": code}));
    let config = a.session.default_signature("sample", false).unwrap();
    assert!(config.code.contains("data:image/png;base64,"), "kept with its picture");
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    f.switch(false);
    assert!(f.code.is_none() && f.compose.body.contains("Andr\u{e9} Moss") && f.compose.inline.len() == 1, "{:?}", f.compose.body);
    f.switch(true);
    assert!(f.code.as_deref().is_some_and(|c| c.contains("picture:1")), "{:?}", f.code);
    // Opened again later: in code, as saved.
    a.ui.dialog = Dialog::signature(&a.session);
    assert!(form(&a).code.as_deref().is_some_and(|c| c.contains("WordSection1")));
    frame(&ctx, &mut a, vec![]);
}

fn form_mut(a: &mut MailApp) -> &mut crate::dialogs::SignatureForm {
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!("the editor is open") };
    f
}

/// Issue #11: in the editor, a second signature is made (the first kept as it was), chosen for
/// replies, renamed (the defaults following it) and deleted; "(none)" is a choice too.
#[test]
fn signatures_are_made_renamed_and_chosen_in_the_editor() {
    let (mut a, _) = app("signatures-editor");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    assert_eq!(form(&a).name, "Signature", "the one from before");
    assert!(form(&a).compose.body.contains("Riley Moreno"));
    click_named(&ctx, &mut a, "New");
    let f = form_mut(&mut a);
    assert_eq!((f.editing.as_deref(), f.name.as_str()), (None, "Signature 2"), "a name not taken");
    f.name = "Short".into();
    f.compose.set_text("Riley".into());
    f.for_reply = Some("Short".into());
    f.picked = true;
    click_named(&ctx, &mut a, "Save");
    assert!(a.ui.dialog.is_none(), "saved and closed");
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!(config.signatures.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Signature", "Short"]);
    assert_eq!(config.signature_named("Signature").map(|g| g.text.as_str()), Some("Riley Moreno · Studio Lantern"), "kept as it was");
    assert_eq!((config.signature_new.as_deref(), config.signature_reply.as_deref()), (Some("Signature"), Some("Short")));

    // Renamed, then another made: the rename is saved on switching, the defaults follow it.
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    form_mut(&mut a).name = "Full".into();
    click_named(&ctx, &mut a, "New");
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!(config.signature_new.as_deref(), Some("Full"), "{:?}", config.signatures);
    assert_eq!(form(&a).names, ["Short", "Full"]);
    assert_eq!(form(&a).for_new.as_deref(), Some("Full"));
    // Deleted: gone, and none goes into replies.
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    f.load(&a.session, Some("Short"));
    click_named(&ctx, &mut a, "Delete");
    assert!(a.session.account("sample").unwrap().config.signature_named("Short").is_none());
    assert_eq!(form(&a).for_reply, None);
    assert_eq!(form(&a).name, "Full", "the next one to edit");
    form_mut(&mut a).for_new = None;
    click_named(&ctx, &mut a, "Save");
    assert_eq!(a.session.account("sample").unwrap().config.signature_new, None, "(none) for new messages");
    a.run("mail.new", json!({}));
    assert_eq!(a.session.compose.as_ref().unwrap().body, "");
}

/// Promail: a new signature, defaults not chosen, is the one used from then on (new messages
/// and replies); Esc saves it as Save does; a big picture is made small, not refused.
#[test]
fn a_new_signature_is_used_and_esc_keeps_it() {
    let (mut a, _) = app("signatures-esc");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "New");
    let f = form_mut(&mut a);
    f.name = "Nova".into();
    f.compose.set_text("Riley · Promail".into());
    frame(&ctx, &mut a, vec![]);
    frame(
        &ctx,
        &mut a,
        vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }],
    );
    frame(&ctx, &mut a, vec![]);
    assert!(a.ui.dialog.is_none(), "closed");
    let config = a.session.account("sample").unwrap().config.clone();
    assert!(config.signature_named("Nova").is_some(), "kept: {:?}", config.signatures);
    assert_eq!((config.signature_new.as_deref(), config.signature_reply.as_deref()), (Some("Nova"), Some("Nova")));
    a.run("mail.new", json!({}));
    assert!(a.session.compose.as_ref().unwrap().body.contains("Riley · Promail"), "in a new message");
}

/// The message's Signature menu lists the account's signatures: one picked takes the place of
/// the one in the message.
#[test]
fn the_signature_menu_lists_the_accounts_signatures() {
    let (mut a, _) = app("signatures-menu");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.session.prefs.new_mail_window = false;
    a.run("account.setSignature", json!({"account": "sample", "name": "Short", "signature": "R."}));
    a.run("mail.new", json!({}));
    frame(&ctx, &mut a, vec![]);
    // In sight in the reading pane's narrow ribbon too.
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Signature");
    click_named(&ctx, &mut a, "Short");
    let c = a.session.compose.as_ref().unwrap();
    assert!(c.body.ends_with("-- \nR.") && c.body.matches("-- ").count() == 1, "{:?}", c.body);
    assert_eq!(c.signature_name, "Short");
    // From another account: its signature takes the place of the one picked (issue #11).
    a.run("account.add", json!({"email": "desk@studio.example", "password": "pw", "name": "Front desk", "deferSignIn": true}));
    let desk = a.session.accounts.iter().find(|x| x.config.email == "desk@studio.example").map(|x| x.config.id.clone()).unwrap();
    a.run("account.setSignature", json!({"account": desk, "name": "Desk", "signature": "Front desk"}));
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "From");
    click_named(&ctx, &mut a, "Front desk <desk@studio.example>");
    let c = a.session.compose.as_ref().unwrap();
    assert_eq!(c.account, desk);
    assert!(c.body.ends_with("-- \nFront desk") && c.body.matches("-- ").count() == 1, "{:?}", c.body);
}

/// Renamed to another signature's name, it isn't saved (it would take that one's place), nor
/// left behind by switching: the editor says why and waits.
#[test]
fn a_signature_cant_take_anothers_name() {
    let (mut a, _) = app("signatures-taken");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.run("account.setSignature", json!({"account": "sample", "name": "Short", "signature": "R."}));
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    form_mut(&mut a).name = "short".into();
    assert!(form(&a).problem().is_some());
    click_named(&ctx, &mut a, "New");
    assert_eq!(form(&a).name, "short", "still this one, to put right");
    frame(&ctx, &mut a, vec![]);
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!(config.signature_named("Short").map(|g| g.text.as_str()), Some("R."), "the other one untouched");
    assert_eq!(config.signatures.len(), 2);
    form_mut(&mut a).name = "Long".into();
    click_named(&ctx, &mut a, "Save");
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!(config.signatures.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Long", "Short"]);
}

/// An account's first signature shows for new messages and replies alike, as it's saved; one
/// chosen for new messages only, "(none)" for replies, is saved so (it went into both).
#[test]
fn the_first_signature_is_saved_with_the_defaults_chosen() {
    let (mut a, _) = app("signatures-first");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.run("account.removeSignature", json!({"account": "sample", "name": "Signature"}));
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    assert_eq!((form(&a).for_new.clone(), form(&a).for_reply.clone()), (None, None), "nothing written yet");
    form_mut(&mut a).compose.set_text("Riley".into());
    frame(&ctx, &mut a, vec![]);
    let f = form(&a);
    assert_eq!((f.for_new.as_deref(), f.for_reply.as_deref()), (Some("Signature"), Some("Signature")), "shown as it'll be saved");
    // Replies: "(none)", as picked.
    let f = form_mut(&mut a);
    f.for_reply = None;
    f.picked = true;
    frame(&ctx, &mut a, vec![]);
    assert_eq!(form(&a).for_reply, None, "kept as picked");
    click_named(&ctx, &mut a, "Save");
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!((config.signature_new.as_deref(), config.signature_reply.as_deref()), (Some("Signature"), None));
}

/// Issue #90: a signature written as HTML code shows in the message being written as it's sent,
/// its columns side by side, where its text stands; the text itself stays in the message (what's
/// sent is made from it) and isn't drawn. It was its text, one part under another. Sent as plain
/// text, or changed in the message, it's its text again.
#[test]
fn a_signature_in_columns_is_drawn_in_columns_while_writing() {
    const CODE: &str = r#"<table width="560" cellspacing="0" cellpadding="0" style="width:560px"><tr>
<td width="120" style="width:120px">STUDIO</td>
<td width="200" style="width:200px;padding:0 16px 0 12px"><b>Ms. Riley Moreno</b><br>riley@studio.example</td>
<td style="padding:0 0 0 16px;border-left:1px solid #E30613;font-size:11px">12 Harbour Road<br>Portside</td></tr></table>"#;
    let (mut a, _) = app("signature-card");
    let ctx = egui::Context::default();
    a.run("account.setSignature", json!({"account": "sample", "name": "Card", "signature": "", "code": CODE}));
    a.run("account.signatureDefaults", json!({"account": "sample", "new": "Card"}));
    a.run("mail.new", json!({}));
    let size = egui::vec2(1280.0, 800.0);
    // Where a piece of text was drawn by itself (the editor's text is one piece, all of it).
    let piece = |a: &mut MailApp, text: &str| {
        // (Its room is its size from the frame after it's first drawn.)
        for _ in 0..3 {
            drawn_text(&ctx, a, size);
        }
        drawn_text(&ctx, a, size).into_iter().find(|d| d.text.trim() == text).map(|d| d.ink)
    };
    let body = a.session.compose.as_ref().unwrap().body.clone();
    assert!(body.contains("Ms. Riley Moreno") && body.contains("12 Harbour Road"), "its text is in the message: {body:?}");
    assert!(a.session.compose.as_ref().unwrap().signature_card().is_some());
    let (name, address) = (piece(&mut a, "Ms. Riley Moreno").expect("the name, laid out"), piece(&mut a, "12 Harbour Road").expect("the address"));
    assert!(address.left() > name.right() && (address.top() - name.top()).abs() < 12.0, "side by side: {name:?} {address:?}");
    assert_eq!(a.session.compose.as_ref().unwrap().body, body, "drawing it changes nothing");
    // The cursor doesn't stop in its unseen text: put there, it's after the signature.
    let card = a.session.compose.as_ref().unwrap().signature_card().unwrap();
    assert_eq!(card.end, body.chars().count());
    // As plain text, the message goes with the signature's text: shown so.
    a.run("compose.format", json!({"plain": true}));
    assert!(a.session.compose.as_ref().unwrap().signature_card().is_none());
    assert!(piece(&mut a, "12 Harbour Road").is_none(), "its text, in the editor");
    a.run("compose.format", json!({"plain": false}));
    assert!(piece(&mut a, "12 Harbour Road").is_some());
    // Changed in the message, it's the writer's text from then on.
    let changed = body.replace("Harbour", "Harbor");
    a.run("compose.update", json!({"body": changed}));
    assert!(a.session.compose.as_ref().unwrap().signature_card().is_none());
    assert!(piece(&mut a, "12 Harbour Road").is_none());
}

/// The drawn signature is one thing in the text (issue #90): Backspace after it, or Delete
/// before it, takes all of it, its `-- ` line too (letter by letter, the rest of its unseen
/// text came back as text); Undo brings it back. In a reply it's above the original, and text
/// under the signature stays under it. Pictures it names on the web are fetched only once
/// asked for.
#[test]
fn the_drawn_signature_is_one_thing_in_the_text() {
    const CODE: &str = r#"<table width="560" cellspacing="0" cellpadding="0" style="width:560px"><tr>
<td width="120" style="width:120px"><img src="https://studio.example/logo.png" width="96" height="40" alt="Studio"></td>
<td width="200" style="width:200px"><b>Ms. Riley Moreno</b><br>riley@studio.example</td>
<td style="padding:0 0 0 16px;border-left:1px solid #E30613;font-size:11px">12 Harbour Road<br>Portside</td></tr></table>"#;
    let (mut a, _) = app("signature-card-keys");
    // (Written beside the list, where one editor draws it: a window of its own draws it the same.)
    a.session.prefs.new_mail_window = false;
    let ctx = egui::Context::default();
    a.run("account.setSignature", json!({"account": "sample", "name": "Card", "signature": "", "code": CODE}));
    a.run("account.signatureDefaults", json!({"account": "sample", "new": "Card", "reply": "Card"}));
    frame(&ctx, &mut a, vec![]);
    a.run("mail.new", json!({}));
    a.run("compose.update", json!({"body": format!("Hello Ana,{}", a.session.compose.as_ref().unwrap().body)}));
    let size = egui::vec2(1280.0, 800.0);
    let draw = |a: &mut MailApp, events: Vec<egui::Event>| frame(&ctx, a, events);
    let compose = |a: &MailApp| a.session.compose.clone().unwrap();
    let whole = compose(&a).signature_place().expect("the signature, whole");
    let with_it = compose(&a).body;
    // The cursor after it, in the text box; then Backspace.
    let put_cursor = |a: &mut MailApp, at: usize| {
        draw(a, vec![]);
        a.ui.editor.as_mut().unwrap().refocus = Some(at..at);
        draw(a, vec![]);
        draw(a, vec![]);
    };
    put_cursor(&mut a, whole.end);
    draw(&mut a, vec![key(Key::Backspace, Modifiers::NONE)]);
    let without = compose(&a).body;
    assert_eq!(without, "Hello Ana,\n", "the signature and its line are gone, the text stays: {without:?}");
    assert!(compose(&a).signature_card().is_none());
    draw(&mut a, vec![key(Key::Z, Modifiers::COMMAND)]);
    assert_eq!(compose(&a).body, with_it, "Undo brings it back");
    assert!(compose(&a).signature_card().is_some());
    // Delete before it does the same.
    put_cursor(&mut a, whole.start - 1);
    draw(&mut a, vec![key(Key::Delete, Modifiers::NONE)]);
    assert_eq!(compose(&a).body, "Hello Ana,\n");
    draw(&mut a, vec![key(Key::Z, Modifiers::COMMAND)]);
    // The cursor doesn't rest in it: put in its unseen text, it's after it.
    put_cursor(&mut a, whole.start + 6);
    assert_eq!(a.ui.editor.as_ref().unwrap().sel, whole.end..whole.end);

    // Its picture on the web: nothing is asked of the web until Show pictures.
    let pieces = |a: &mut MailApp| {
        for _ in 0..3 {
            drawn_text(&ctx, a, size);
        }
        drawn_text(&ctx, a, size)
    };
    // (Promail asks as it's saved, to keep it in the signature; here it never came.)
    a.session.take_jobs();
    a.session.pictures.clear();
    assert!(pieces(&mut a).iter().any(|d| d.text == "Show pictures"));
    assert!(!a.session.take_jobs().iter().any(|j| matches!(j, promail_engine::model::Job::FetchUrl { .. })));
    a.run("compose.signaturePictures", json!({}));
    let jobs = a.session.take_jobs();
    assert!(
        matches!(jobs.as_slice(), [promail_engine::model::Job::FetchUrl { url }] if url == "https://studio.example/logo.png"),
        "its one picture, asked for: {jobs:?}"
    );
    a.run("compose.discard", json!({}));

    // In a reply: the signature above the original, drawn in its columns.
    let key_of = a.session.list.iter().find(|m| m.subject.contains("Storyboard")).map(|m| m.key.clone()).unwrap();
    a.run("list.open", json!({"key": key_of.to_id()}));
    a.run("mail.reply", json!({}));
    assert!(compose(&a).signature_card().is_some(), "{:?}", compose(&a).body);
    let drawn = pieces(&mut a);
    let top = |text: &str| drawn.iter().find(|d| d.text.trim() == text).map(|d| d.ink.top());
    let (name, address) = (top("Ms. Riley Moreno").expect("the name"), top("12 Harbour Road").expect("the address"));
    assert!((name - address).abs() < 12.0, "side by side: {name} {address}");
    // The original (plain text, quoted in the message's own text) is after it: the text box
    // holds both, the signature's room between what's written and what's quoted.
    let (card, body) = (compose(&a).signature_card().unwrap(), compose(&a).body);
    let quoted = body.chars().skip(card.end).collect::<String>();
    assert!(quoted.contains("Storyboard review"), "{quoted:?}");
    let text_box = drawn.iter().find(|d| d.text.contains("Storyboard review") && d.text.contains("Ms. Riley Moreno")).map(|d| d.ink);
    assert!(text_box.is_some_and(|ink| ink.top() < name && ink.bottom() > name + 40.0), "the signature inside the text: {text_box:?} {name}");
}

/// Issue #91: HTML code with a picture from the web, switched to Formatted (which can't show it)
/// and back unchanged, is the code it was, picture and all; the editor says so. Changed there,
/// it's made from what the editor has.
#[test]
fn a_signatures_web_pictures_survive_a_look_at_formatted() {
    let (mut a, _) = app("signature-web-pictures");
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    let code =
        r#"<table><tr><td><img style="border-style:none" src="https://studio.example/signature/logo.jpg"></td><td><b>Riley</b></td></tr></table>"#;
    form_mut(&mut a).switch(true);
    form_mut(&mut a).code = Some(code.into());
    form_mut(&mut a).switch(false);
    frame(&ctx, &mut a, vec![]);
    let note = "Its pictures from the web aren't shown here. Go back to HTML code without changing it here, and they're kept.";
    assert!(drawn_text(&ctx, &mut a, egui::vec2(1280.0, 900.0)).iter().any(|d| d.text == note), "the editor says so");
    form_mut(&mut a).switch(true);
    assert_eq!(form(&a).code.as_deref(), Some(code), "back as it was");

    // Changed in the editor: made from what's there (the picture can't come with it).
    form_mut(&mut a).switch(false);
    form_mut(&mut a).compose.body.push_str(" Moreno");
    form_mut(&mut a).switch(true);
    assert!(form(&a).code.as_deref().is_some_and(|c| !c.contains("logo.jpg") && c.contains("Moreno")), "{:?}", form(&a).code);

    assert!(crate::dialogs::has_web_pictures(r#"<IMG SRC='http://x.example/a.png'>"#));
    assert!(crate::dialogs::has_web_pictures(r#"<img alt="x" src = "//cdn.example/a.png">"#));
    assert!(!crate::dialogs::has_web_pictures(r#"<img src="cid:logo"><a href="https://x.example">x</a>"#));
}

/// Issue #114: typing above a signature with a picture in it leaves the text under it where it
/// is. The editor laid each frame's text out with the look it had at the frame's start, so in
/// the frame a letter was typed, the picture after it was a letter off and laid out as one: the
/// text under it went up a row and came back, at every letter.
#[test]
fn typing_above_a_signatures_picture_moves_nothing_under_it() {
    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAGAAAAAoCAIAAACO8WhuAAAAWklEQVR4nO3QMQ0AIADAMJRw418FsnDAR9jRZAKWjj2XLo3vB/EAAQIECFA4QIAAAQIUDhAgQIAAhQMECBAgQOEAAQIECFA4QIAAAQIUDhAgQIAAhQMECNDTDuTJ0uI32OGAAAAAAElFTkSuQmCC";
    let (mut a, _) = app("signature-picture-typing");
    a.session.prefs.new_mail_window = false;
    let ctx = egui::Context::default();
    let html = format!(r#"<p><b>Riley Moreno</b></p><p><img src="{PNG}" width="96" height="40"></p>"#);
    a.run("account.setSignature", json!({"account": "sample", "name": "Card", "signature": "Riley Moreno", "html": html}));
    a.run("account.signatureDefaults", json!({"account": "sample", "new": "Card", "reply": "Card"}));
    frame(&ctx, &mut a, vec![]);
    a.run("list.open", json!({"key": "sample:1:1:INBOX"}));
    a.run("mail.reply", json!({}));
    assert_eq!(a.session.compose.as_ref().unwrap().inline.len(), 1, "the signature's picture is in the reply");
    let size = egui::vec2(1280.0, 800.0);
    // The reply's text, signature and original under it, laid out as one piece: where it ends.
    let bottom =
        |drawn: &[crate::tests::Drawn]| drawn.iter().find(|d| d.text.contains("Riley Moreno") && d.text.contains("From:")).map(|d| d.rect.bottom());
    for _ in 0..4 {
        drawn_text(&ctx, &mut a, size);
    }
    a.ui.editor.as_mut().unwrap().refocus = Some(0..0);
    for _ in 0..3 {
        drawn_text(&ctx, &mut a, size);
    }
    let settled = bottom(&drawn_text(&ctx, &mut a, size)).expect("the reply's text is drawn");
    for letter in ["H", "i", "!"] {
        let typed = bottom(&drawn_with(&ctx, &mut a, size, vec![Event::Text(letter.into())]));
        let after = bottom(&drawn_text(&ctx, &mut a, size));
        assert_eq!((typed, after), (Some(settled), Some(settled)), "after {letter:?}: the text under the signature stays put");
    }
    assert!(a.session.compose.as_ref().unwrap().body.starts_with("Hi!"));
}

/// Cancel leaves the account's signatures as they were when the editor opened: one renamed (saved
/// on switching to another), one made and one deleted in it came back, or stayed, after Cancel,
/// beside a button that said nothing would change.
#[test]
fn cancel_puts_the_signatures_back_as_they_were() {
    let (mut a, _) = app("signatures-cancel");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.run("account.setSignature", json!({"account": "sample", "name": "Short", "signature": "R.", "html": "<b>R.</b>"}));
    a.run("account.signatureDefaults", json!({"account": "sample", "new": "Signature", "reply": "Short"}));
    let before = a.session.account("sample").unwrap().config.clone();
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    // "Signature" renamed, saved as "New" is clicked; the new one filled in and saved as "Short"
    // is picked; "Short" deleted.
    form_mut(&mut a).name = "Full".into();
    click_named(&ctx, &mut a, "New");
    form_mut(&mut a).compose.set_text("Riley, quickly".into());
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    f.load(&a.session, Some("Short"));
    click_named(&ctx, &mut a, "Delete");
    assert_ne!(a.session.account("sample").unwrap().config.signatures, before.signatures, "changed while it's open");
    click_named(&ctx, &mut a, "Cancel");
    frame(&ctx, &mut a, vec![]);
    assert!(a.ui.dialog.is_none(), "closed");
    let after = a.session.account("sample").unwrap().config.clone();
    assert_eq!(after.signatures, before.signatures, "as they were");
    assert_eq!((after.signature_new, after.signature_reply), (before.signature_new, before.signature_reply));
}

/// Audit D19: the signature editor's bar is one row at the dialog's width, what's used less in
/// More (it wrapped onto three rows, Decrease and Increase indent on different ones); the default
/// pickers have their labels over them, without colons; Formatted and HTML code are the shared
/// segmented control.
#[test]
fn the_signature_editor_is_one_row_with_labels_over_its_pickers() {
    let (mut a, _) = app("signature-tidy");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.ui.dialog = Some(Dialog::Signature(Box::new(crate::dialogs::SignatureForm::new(&a.session, "sample", false))));
    let size = egui::vec2(1280.0, 900.0);
    for _ in 0..4 {
        let _ = drawn_text(&ctx, &mut a, size);
    }
    let all = named(&ctx, &mut a, size);
    let at = |name: &str| all.iter().find(|n| n.label.as_deref() == Some(name)).and_then(|n| n.rect).unwrap_or_else(|| panic!("no {name}"));
    let (bold, pictures, more) = (at("Bold (Ctrl+B)"), at("Pictures"), at("More formatting"));
    for r in [pictures, more] {
        assert!((r.center().y - bold.center().y).abs() < 2.0, "one row: {r:?} beside Bold {bold:?}");
    }
    let texts = drawn_text(&ctx, &mut a, size);
    let label = texts.iter().find(|d| d.text == "New messages").map(|d| d.rect).expect("New messages, without a colon");
    let picker = at("New messages");
    assert!(label.bottom() <= picker.top() + 1.0, "over its picker");
    assert!(!texts.iter().any(|d| d.text.ends_with(':')), "no label ends in a colon");
    assert!(all.iter().any(|n| n.label.as_deref() == Some("Formatted") && n.selected), "a segment chosen");
}

/// Services whose picture picker gives this file.
struct PicksPicture(PathBuf);

impl crate::Services for PicksPicture {
    stub_services!();
    fn pick_pictures(&mut self) -> Vec<PathBuf> {
        vec![self.0.clone()]
    }
}

/// A PNG `w` by `h`, all one colour.
fn png_of(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 40, 40, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img).write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// Promail's ready-made signatures: each is HTML code a signature can keep (its pictures few
/// and small, the code short), filled from the account's details (written as text, not HTML)
/// or with words saying what goes there; used, it's a new signature in code, saved and opened
/// again as it was.
#[test]
fn ready_made_signatures_are_filled_and_kept() {
    use crate::dialogs::signature_templates::{Accent, Details, TEMPLATES};
    use promail_engine::mime;
    // With nothing known: the words that say what goes there.
    let empty = Details::from_map(&Default::default());
    for tpl in &TEMPLATES {
        let html = tpl.html(&empty, Accent::default());
        assert!(html.contains("O seu nome") && html.contains("Cargo") && html.contains("+244 900 000 000"), "{}", tpl.name);
        assert!(html.contains("tel:+244900000000"), "{}", tpl.name);
    }

    let (mut a, _) = app("signature-templates");
    let ctx = egui::Context::default();
    {
        let c = &mut a.session.accounts.iter_mut().find(|x| x.config.id == "sample").unwrap().config;
        c.details.insert("name".into(), "Ana <b>Costa</b> & Filhos".into());
        c.details.insert("title".into(), "Directora \"Comercial\"".into());
        c.details.insert("phone".into(), "+244 923 456 789".into());
        c.details.insert("company".into(), "Exemplo, Lda".into());
    }
    frame(&ctx, &mut a, vec![]);
    let mut saved: Vec<String> = Vec::new();
    for (i, tpl) in TEMPLATES.iter().enumerate() {
        a.ui.dialog = Dialog::signature(&a.session);
        let mut acts = Vec::new();
        let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
        assert!(f.use_template(&a.session, i, &mut acts));
        assert_eq!(f.name, tpl.name, "named after it");
        assert!(f.editing.is_none(), "a new one");
        let code = f.code.clone().expect("in code");
        assert!(code.contains("Ana &lt;b&gt;Costa&lt;/b&gt; &amp; Filhos") && !code.contains("<b>Costa"), "{code}");
        assert!(code.contains("Directora &quot;Comercial&quot;") && code.contains("Exemplo, Lda") && code.contains("tel:+244923456789"), "{code}");
        assert!(code.contains("mailto:riley@studio.example"), "{code}");
        assert!(!code.contains("O seu nome") && !code.contains("+244 900 000 000"), "{code}");
        // Its pictures: few and small (none, in a text-only one), each a PNG kept with it.
        assert!(f.pictures.len() <= mime::SIGNATURE_PICTURES, "{}: {}", tpl.name, f.pictures.len());
        for p in &f.pictures {
            assert!(p.starts_with("data:image/png;base64,") && p.len() < 16_000, "{}", p.len());
        }
        assert!(code.len() < 20_000, "{}: {}", tpl.name, code.len());
        assert_eq!(code.matches("picture:").count(), f.pictures.len());
        assert!(!code.contains("<style") && !code.contains("<link") && !code.contains("class="), "inline styles only");
        // The code as written, through what a signature keeps: nothing taken out.
        let params = f.params();
        let full = params["code"].as_str().unwrap().to_string();
        assert!(full.len() < mime::SIGNATURE_CODE_MAX);
        assert_eq!(mime::signature_code(&full), full, "nothing a signature drops");
        let (again, pictures) = mime::code_without_pictures(&full);
        assert_eq!((again, pictures.len()), (code.clone(), f.pictures.len()));
        a.run("account.setSignature", params);
        saved.push(code);
    }
    let config = a.session.account("sample").unwrap().config.clone();
    for (tpl, code) in TEMPLATES.iter().zip(&saved) {
        let g = config.signature_named(tpl.name).unwrap_or_else(|| panic!("{} saved: {:?}", tpl.name, config.signatures));
        assert!(g.text.contains("Ana <b>Costa</b> & Filhos"), "its text, for plain messages: {:?}", g.text);
        // Opened again: the same code.
        let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
        f.load(&a.session, Some(tpl.name));
        assert_eq!(f.code.as_deref(), Some(code.as_str()), "{}", tpl.name);
    }
    // A name taken: the next one is numbered.
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    f.names = config.signatures.iter().map(|g| g.name.clone()).collect();
    assert!(f.use_template(&a.session, 0, &mut Vec::new()));
    assert_eq!(f.name, format!("{} 2", TEMPLATES[0].name));
}

/// From the editor's "Modelos…": a template used, its logo and photo replaced by pictures chosen
/// from files, a logo made to fit its room, a photo made round; saved as it shows.
#[test]
fn a_ready_made_signatures_logo_and_photo_are_replaced() {
    let (mut a, dir) = app("signature-template-pictures");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Modelos…");
    assert!(form(&a).gallery);
    // The one with a logo and a divider, from its card's button.
    let logo_one = crate::dialogs::signature_templates::TEMPLATES.iter().position(|t| t.name == "Logótipo e divisória").unwrap();
    let mut acts = Vec::new();
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    assert!(f.use_template(&a.session, logo_one, &mut acts));
    for act in acts {
        a.act(act);
    }
    frame(&ctx, &mut a, vec![]);
    let f = form(&a);
    assert!(!f.gallery && f.code.is_some() && f.name == "Logótipo e divisória", "{}", f.name);
    assert!(f.has_template_picture(false) && !f.has_template_picture(true));
    let before = f.pictures.len();
    // A wide logo: in its room, 180 by 60 at most, its proportions kept.
    let logo = dir.join("logo.png");
    std::fs::write(&logo, png_of(800, 200)).unwrap();
    a.services = Box::new(PicksPicture(logo));
    click_named(&ctx, &mut a, "Escolher logótipo…");
    let f = form(&a);
    let code = f.code.clone().unwrap();
    assert!(code.contains("width=\"180\" height=\"45\"") && code.contains("data-room=\"180x60\""), "{code}");
    assert_eq!(f.pictures.len(), before, "in the placeholder's place");
    // Again, a square one: the same room, not the last logo's.
    let square = dir.join("square.png");
    std::fs::write(&square, png_of(500, 500)).unwrap();
    a.services = Box::new(PicksPicture(square.clone()));
    a.act(crate::Action::SignatureTemplatePicture { photo: false });
    assert!(form(&a).code.as_deref().unwrap().contains("width=\"60\" height=\"60\""), "{:?}", form(&a).code);
    // Not a picture: said, nothing changed.
    let text = dir.join("not.png");
    std::fs::write(&text, b"hello").unwrap();
    let was = form(&a).code.clone();
    a.services = Box::new(PicksPicture(text));
    a.act(crate::Action::SignatureTemplatePicture { photo: false });
    assert_eq!(form(&a).code, was);

    // The photo one: its photo made round.
    let mut acts = Vec::new();
    let photo_one = crate::dialogs::signature_templates::TEMPLATES.iter().position(|t| t.name == "Cartão com fotografia").unwrap();
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    assert!(f.use_template(&a.session, photo_one, &mut acts));
    for act in acts {
        a.act(act);
    }
    assert!(form(&a).has_template_picture(true));
    let photo = dir.join("photo.png");
    std::fs::write(&photo, png_of(300, 200)).unwrap();
    a.services = Box::new(PicksPicture(photo));
    a.act(crate::Action::SignatureTemplatePicture { photo: true });
    let f = form(&a);
    let src = f.pictures.first().unwrap().clone();
    let png = promail_engine::mime::decode_base64(src.trim_start_matches("data:image/png;base64,")).unwrap();
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (192, 192));
    assert_eq!(img.get_pixel(0, 0)[3], 0, "round: nothing in its corners");
    assert_eq!(img.get_pixel(96, 96).0, [200, 40, 40, 255]);
    // What was said of the file that isn't a picture is over the buttons: read, and away.
    a.session.notices.clear();
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Save");
    let config = a.session.account("sample").unwrap().config.clone();
    assert!(config.signature_named("Logótipo e divisória").is_some_and(|g| g.code.contains("data-room")), "{:?}", config.signatures);
    assert!(config.signature_named("Cartão com fotografia").is_some_and(|g| g.code.contains("alt=\"Fotografia\"")));
}

/// Every ready-made signature is what mail programs show alike: tables and styles in the tags
/// only (no style sheet, class, web font, flex or grid), at most 600 points wide, in the colour
/// chosen (its icons too), each value in it once filled.
#[test]
fn ready_made_signatures_are_tables_with_inline_styles_in_the_colour_chosen() {
    use crate::dialogs::signature_templates::{ACCENTS, Accent, Details, TEMPLATES};
    let mut d: std::collections::BTreeMap<String, String> = Default::default();
    for (k, v) in
        [("name", "João Ferreira"), ("title", "Gestora"), ("company", "Procenter"), ("phone", "+244 923 000 000"), ("email", "ana@procenter.co.ao")]
    {
        d.insert(k.into(), v.into());
    }
    let details = Details::from_map(&d);
    assert_eq!(details.website, "www.procenter.co.ao", "a company's address: its domain's site");
    d.insert("email".into(), "ana@gmail.com".into());
    assert_eq!(Details::from_map(&d).website, "www.empresa.com", "a free mail service's: none");
    assert_eq!(TEMPLATES.len(), 8);
    let mut names: Vec<&str> = TEMPLATES.iter().map(|t| t.name).collect();
    names.dedup();
    assert_eq!(names.len(), 8, "each its own name");
    for (i, _) in ACCENTS.iter().enumerate() {
        let accent = Accent::nth(i);
        for tpl in &TEMPLATES {
            let html = tpl.html(&details, accent);
            let lower = html.to_ascii_lowercase();
            for bad in [
                "<style",
                "class=",
                "<link",
                "@import",
                "@font-face",
                "display:flex",
                "display:grid",
                "display: flex",
                "display: grid",
                "<div style=\"display:table",
                "position:",
            ] {
                assert!(!lower.contains(bad), "{}: {bad}", tpl.name);
            }
            assert!(lower.starts_with("<table"), "{}: laid out in a table", tpl.name);
            assert_eq!(lower.matches("<table").count(), lower.matches("</table>").count(), "{}", tpl.name);
            for w in lower.split("width:").skip(1).filter_map(|r| r.split("px").next()).filter_map(|n| n.trim().parse::<u32>().ok()) {
                assert!(w <= 600, "{}: {w}px", tpl.name);
            }
            assert!(html.contains(&accent.hex()), "{}: in {}", tpl.name, accent.hex());
            assert!(html.contains("João Ferreira") && html.contains("Gestora") && html.contains("Procenter"), "{}", tpl.name);
            // Every family named falls back to fonts every computer has.
            for fam in lower.split("font-family:").skip(1) {
                assert!(fam.split([';', '"']).next().unwrap_or("").contains("sans-serif"), "{}", tpl.name);
            }
        }
    }
    // The icons in the colour chosen: other pictures than the first colour's.
    let card = TEMPLATES.iter().find(|t| t.name == "Cartão com fotografia").unwrap();
    assert_ne!(card.html(&details, Accent::nth(0)).replace("#1F4E79", "#C8101E"), card.html(&details, Accent::nth(1)), "its icons too");
    let red = card.html(&details, Accent::nth(1));
    let (_, pictures) = promail_engine::mime::code_without_pictures(&red);
    let icon = pictures.iter().find_map(|p| {
        let png = promail_engine::mime::decode_base64(p.trim_start_matches("data:image/png;base64,"))?;
        let img = image::load_from_memory(&png).ok()?.to_rgba8();
        (img.width() == 32).then_some(img)
    });
    let icon = icon.expect("a contact icon");
    let ink = icon.pixels().max_by_key(|p| p[3]).expect("drawn");
    let near = |a: u8, b: u8| a.abs_diff(b) <= 4;
    assert!(near(ink[0], 0xC8) && near(ink[1], 0x10) && near(ink[2], 0x1E), "drawn in the colour chosen: {ink:?}");
}

/// The gallery's pictures of the templates are drawn in a colour no text is in, made the one
/// chosen: what's in that colour (and its tints on white) changes, greys and white don't.
#[test]
fn the_gallerys_pictures_take_the_colour_chosen() {
    use crate::dialogs::signature_templates::{PREVIEW_KEY, PREVIEW_OFF, recolour};
    let mut img = image::RgbaImage::new(5, 1);
    let px = [[255, 0, 255, 255], [255, 128, 255, 255], [55, 65, 81, 255], [255, 255, 255, 255], [250, 250, 252, 255]];
    for (i, p) in px.iter().enumerate() {
        img.put_pixel(i as u32, 0, image::Rgba(*p));
    }
    recolour(&mut img, PREVIEW_KEY, [0xC8, 0x10, 0x1E], Some(PREVIEW_OFF));
    assert_eq!(img.get_pixel(0, 0).0, [0xC8, 0x10, 0x1E, 255]);
    let half = img.get_pixel(1, 0).0;
    assert!((half[0] as i32 - 227).abs() <= 2 && (half[1] as i32 - 135).abs() <= 3, "a tint stays a tint: {half:?}");
    assert_eq!(img.get_pixel(2, 0).0, [55, 65, 81, 255], "text stays as it is");
    assert_eq!(img.get_pixel(3, 0).0, [255, 255, 255, 255]);
    assert_eq!(img.get_pixel(4, 0).0, [250, 250, 252, 255], "a light grey near white too");
    // Each template's picture is there, in that colour somewhere.
    for tpl in &crate::dialogs::signature_templates::TEMPLATES {
        let img = image::load_from_memory(tpl.preview_png()).unwrap().to_rgba8();
        assert!(img.width() > 200 && img.height() > 20, "{}: {:?}", tpl.name, img.dimensions());
        assert!(img.pixels().any(|p| [p[0], p[1], p[2]] == PREVIEW_KEY), "{}: drawn in the key colour", tpl.name);
    }
}

/// "Modelos…" shows the eight, a colour is chosen from its swatches, and the one used is in it.
#[test]
fn the_template_gallery_opens_and_uses_the_colour_chosen() {
    use crate::dialogs::signature_templates::TEMPLATES;
    let (mut a, _) = app("signature-template-gallery");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Modelos…");
    assert!(form(&a).gallery);
    let texts = drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 900.0));
    // The first row's, side by side (the dialog scrolls to the others).
    let drawn = drawn_text(&ctx, &mut a, egui::vec2(1280.0, 900.0));
    let at = |name: &str| drawn.iter().find(|d| d.text == name).map(|d| d.rect);
    let (first, second) = (at(TEMPLATES[0].name).expect("the first"), at(TEMPLATES[1].name).expect("the second"));
    assert!((first.top() - second.top()).abs() < 1.0 && second.left() > first.right(), "{first:?} {second:?}");
    assert!(texts.iter().filter(|t| *t == "Usar este modelo").count() >= 2, "{texts:?}");
    assert!(has(&texts, "Cor"), "{texts:?}");
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Vermelho Procenter");
    assert_eq!(form(&a).accent, 1);
    click_named(&ctx, &mut a, "Usar este modelo");
    frame(&ctx, &mut a, vec![]);
    let f = form(&a);
    assert!(!f.gallery && f.name == TEMPLATES[0].name, "{}", f.name);
    assert!(f.code.as_deref().is_some_and(|c| c.contains("#C8101E")), "{:?}", f.code);
}

/// Not a test: the templates' HTML written to `$PROMAIL_TEMPLATES_OUT`, to make the gallery's
/// pictures of them from (`promail/assinaturas/previews.py` runs it): drawn in the gallery's key
/// colour, made the one chosen as they're shown.
#[test]
#[ignore = "writes the templates for promail/assinaturas/previews.py"]
fn dump_signature_templates() {
    use crate::dialogs::signature_templates::{Accent, Details, PREVIEW_KEY, TEMPLATES};
    let out = PathBuf::from(std::env::var("PROMAIL_TEMPLATES_OUT").expect("PROMAIL_TEMPLATES_OUT"));
    let mut d: std::collections::BTreeMap<String, String> = Default::default();
    for (k, v) in [
        ("name", "João Ferreira"),
        ("title", "Director Comercial"),
        ("company", "Empresa Exemplo"),
        ("phone", "+244 923 000 000"),
        ("email", "joao.ferreira@empresa.com"),
    ] {
        d.insert(k.into(), v.into());
    }
    for (i, tpl) in TEMPLATES.iter().enumerate() {
        std::fs::write(
            out.join(format!("{i}-{}.html", tpl.preview_name())),
            format!(
                "<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head><body style=\"margin:16px;background:#fff\">{}</body></html>",
                tpl.html(&Details::from_map(&d), Accent(PREVIEW_KEY))
            ),
        )
        .unwrap();
    }
}

/// Services with a picture to pick and one on the clipboard.
struct Pastes;

impl crate::Services for Pastes {
    stub_services!();
    fn clipboard_picture(&mut self) -> Option<Vec<u8>> {
        Some(png_of(300, 120))
    }
}

fn acts_on(a: &mut MailApp, run: impl FnOnce(&mut crate::dialogs::SignatureForm, &Session, &mut Vec<crate::Action>)) {
    let mut acts = Vec::new();
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!("the editor is open") };
    run(f, &a.session, &mut acts);
    for act in acts {
        a.act(act);
    }
}

/// Promail: a template with a photo is seen as it looks, filled in boxes, and used at once; its
/// photo and what was typed go to the next template; the account's signatures alternate, in the
/// editor with a click and in a message from its menu.
#[test]
fn a_template_with_a_photo_is_filled_used_and_alternated() {
    use crate::dialogs::signature_templates::TEMPLATES;
    let (mut a, _) = app("signature-visual");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    let nth = |name: &str| TEMPLATES.iter().position(|t| t.name == name).unwrap();
    acts_on(&mut a, |f, s, acts| {
        assert!(f.use_template(s, nth("Cartão com fotografia"), acts));
        assert!(f.put_template_picture(true, &png_of(300, 300)));
    });
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    assert!(form(&a).visual.height > 60.0, "drawn as it looks: {}", form(&a).visual.height);
    let size = egui::vec2(1280.0, 800.0);
    let texts = drawn_strings(&ctx, &mut a, size);
    assert!(!texts.iter().any(|t| t.contains("<table")), "no code in sight");
    assert!(has(&texts, "Em uso nos e-mails novos e nas respostas."), "{texts:?}");
    // Typed in its box, as anywhere.
    let all = named(&ctx, &mut a, size);
    let name_box = all
        .iter()
        .find(|n| n.label.as_deref() == Some("Nome") && n.rect.is_some_and(|r| r.height() > 24.0))
        .and_then(|n| n.rect)
        .expect("a box for the name");
    click(&ctx, &mut a, name_box.center());
    let select = Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    frame(&ctx, &mut a, vec![select, Event::Text("João Ferreira".into())]);
    frame(&ctx, &mut a, vec![]);
    let code = form(&a).code.clone().unwrap();
    assert!(code.contains("João Ferreira") && !code.contains("Riley Moreno"), "{code}");
    // A number's link goes where it says.
    acts_on(&mut a, |f, s, _| f.tell(s, "phone", "+244 923 111 222"));
    let code = form(&a).code.clone().unwrap();
    assert!(code.contains("tel:+244923111222") && code.contains("wa.me/244923111222") && !code.contains("900000000"), "{code}");
    // Another template: the same person, the same photo.
    acts_on(&mut a, |f, s, acts| assert!(f.use_template(s, nth("Cartão com fotografia"), acts)));
    let f = form(&a);
    assert!(f.code.as_deref().unwrap().contains("João Ferreira"));
    let full = promail_engine::mime::code_with_pictures(f.code.as_deref().unwrap(), &f.pictures);
    let photo = crate::dialogs::signature_templates::PHOTO_ALT;
    assert!(full.contains(photo) && !full.contains(&promail_engine::model::base64::encode(promail_engine::STAND_IN_PHOTO)));
    acts_on(&mut a, |f, s, acts| assert!(f.use_template(s, nth("Compacta para respostas"), acts)));
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    click_named(&ctx, &mut a, "Save");
    assert!(a.ui.dialog.is_none());
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!(config.details.get("name").map(String::as_str), Some("João Ferreira"), "kept for the next one");
    assert_eq!(config.signature_new.as_deref(), Some("Compacta para respostas"));
    // Back to the one with the photo, with one click.
    a.ui.dialog = Dialog::signature(&a.session);
    acts_on(&mut a, |f, s, _| f.load(s, Some("Cartão com fotografia")));
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    click_named(&ctx, &mut a, "Usar esta assinatura nos e-mails novos e nas respostas");
    click_named(&ctx, &mut a, "Save");
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!((config.signature_new.as_deref(), config.signature_reply.as_deref()), (Some("Cartão com fotografia"), Some("Cartão com fotografia")));
    // A new message has it, photo and all; its Signature menu, in sight, puts another in.
    a.session.prefs.new_mail_window = false;
    a.run("mail.new", json!({}));
    let c = a.session.compose.as_ref().unwrap();
    assert!(c.signature_name == "Cartão com fotografia" && c.signature_card_parts().1.len() > 1, "{}", c.signature_name);
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Signature");
    click_named(&ctx, &mut a, "Compacta para respostas");
    let c = a.session.compose.as_ref().unwrap();
    assert_eq!(c.signature_name, "Compacta para respostas");
    assert_eq!(c.body.matches("João Ferreira").count(), 1, "{:?}", c.body);
}

/// Promail: a signature copied from Outlook or Gmail is pasted as it was, its photo kept in it,
/// one from the web too; a picture alone is a signature; nothing copied is said.
#[test]
fn a_copied_signature_is_pasted_with_its_photo() {
    let (mut a, _) = app("signature-paste");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    frame(&ctx, &mut a, vec![]);
    let photo = promail_engine::model::base64::encode(&png_of(1600, 1600));
    let url = "https://lh3.example/photo.png?a=1&b=2";
    crate::TEST_CLIPBOARD_HTML.with(|h| {
        *h.borrow_mut() = Some(format!(
            "<table><tr><td><img width=\"96\" height=\"96\" src=\"data:image/png;base64,{photo}\"></td><td><b>João Ferreira</b><br>Director<br>\
             <a href=\"mailto:joao@empresa.com\">joao@empresa.com</a><br><img src=\"{}\" width=\"120\"></td></tr></table>",
            url.replace('&', "&amp;")
        ))
    });
    click_named(&ctx, &mut a, "Colar assinatura");
    let f = form(&a);
    assert_eq!((f.name.as_str(), f.pictures.len(), f.web.as_slice()), ("Assinatura colada", 1, &[url.to_string()][..]));
    assert!(matches!(a.session.pictures.get(url), Some(promail_engine::Picture::Loading)), "asked for");
    a.session.pictures.insert(url.into(), promail_engine::Picture::Ready(std::sync::Arc::new(png_of(120, 40))));
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    let f = form(&a);
    assert!(f.web.is_empty() && f.pictures.len() == 2 && !f.code.as_deref().unwrap().contains("lh3.example"), "{:?}", f.code);
    let code = form_mut(&mut a).visual.say("E-mail", "jf@empresa.com").unwrap();
    assert!(code.contains("mailto:jf@empresa.com") && code.contains(">jf@empresa.com<"), "{code}");
    // One of its pictures changed, as wide as it was.
    assert!(form_mut(&mut a).change_picture(0, &png_of(400, 200)));
    assert!(form(&a).code.as_deref().unwrap().contains("width=\"96\" height=\"48\""));
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Save");
    let config = a.session.account("sample").unwrap().config.clone();
    assert_eq!(config.signature_new.as_deref(), Some("Assinatura colada"), "used at once");
    assert_eq!(config.signature_named("Assinatura colada").unwrap().code.matches("data:image/png;base64,").count(), 2);
    // A picture alone; then nothing.
    crate::TEST_CLIPBOARD_HTML.with(|h| *h.borrow_mut() = None);
    a.services = Box::new(Pastes);
    a.ui.dialog = Dialog::signature(&a.session);
    a.act(crate::Action::SignaturePaste);
    assert_eq!((form(&a).name.as_str(), form(&a).pictures.len()), ("Assinatura colada 2", 1));
    struct Nothing;
    impl crate::Services for Nothing {
        stub_services!();
    }
    a.services = Box::new(Nothing);
    a.act(crate::Action::SignaturePaste);
    assert_eq!(form(&a).name, "Assinatura colada 2", "as it was");
}

/// Promail: two companies' accounts. The company's signature is one click away and drawn as it
/// goes, the person's telephone typed in a box; another account picked has its own company's.
#[test]
fn each_accounts_company_signature_is_set_with_a_click() {
    let (mut a, _) = app("signature-companies");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let v: serde_json::Value = serde_json::from_str(include_str!("../../../../../promail/procenter/policies.json")).unwrap();
    a.session.set_organisation(promail_engine::policy::Organisation::from_sources(vec![("t".into(), v, true)]));
    let mut ids = Vec::new();
    for d in ["procenter.co.ao", "tercasa.ao"] {
        let host = format!("mail.{d}");
        a.run("account.add", json!({"email": format!("ana@{d}"), "password": "pw", "name": "Ana Costa", "imapHost": host, "smtpHost": host}));
        ids.push(a.session.accounts.last().unwrap().config.id.clone());
    }
    let size = super::super::windows::layout::SIZE.with(std::cell::Cell::get);
    for id in &ids {
        // Put aside by the person before.
        a.run("account.signatureDefaults", json!({"account": id, "new": null, "reply": null}));
    }
    a.act(crate::Action::EditSignature { account: ids[1].clone(), insert: false });
    for _ in 0..4 {
        frame(&ctx, &mut a, vec![]);
    }
    let texts = drawn_strings(&ctx, &mut a, size);
    assert!(has(&texts, "Caixa de correio") && has(&texts, "ana@tercasa.ao") && has(&texts, "Assinatura da TERCASA"), "{texts:?}");
    assert!(form(&a).visual.height > 60.0, "drawn, not an empty box: {}", form(&a).visual.height);
    click_named(&ctx, &mut a, "Assinatura da TERCASA");
    acts_on(&mut a, |f, s, _| {
        f.tell(s, "title", "Gestora");
        f.tell(s, "phone", "+244 923 111 222");
    });
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    let texts = drawn_strings(&ctx, &mut a, size);
    assert!(texts.iter().any(|t| t.contains("+244 923 111 222")) && has(&texts, "Em uso nos e-mails novos e nas respostas."), "{texts:?}");
    click_named(&ctx, &mut a, "Save");
    assert!(a.ui.dialog.is_none(), "saved and closed");
    let c = a.session.account(&ids[1]).unwrap().config.clone();
    assert_eq!((c.signature_new.as_deref(), c.signature_reply.as_deref()), (Some("Tercasa"), Some("Tercasa")));
    let g = c.signature_named("Tercasa").unwrap();
    assert!(g.text.contains("Gestora") && g.text.contains("Telefone: +244 923 111 222") && g.code.contains("data:image/jpeg"), "{}", g.text);
    assert_eq!(c.details.get("phone").map(String::as_str), Some("+244 923 111 222"));
    assert!(a.session.account(&ids[0]).unwrap().config.signature_new.is_none(), "the other's left alone");
    // Opened again, still made from the company's: its boxes are there.
    a.act(crate::Action::EditSignature { account: ids[1].clone(), insert: false });
    frame(&ctx, &mut a, vec![]);
    assert!(has(&drawn_strings(&ctx, &mut a, size), "Departamento"));
    // A template: no made-up words, the company's own address and logo.
    acts_on(&mut a, |f, s, acts| assert!(f.use_template(s, 7, acts)));
    let code = form(&a).code.clone().unwrap();
    assert!(code.contains("Cassequel") && code.contains("www.tercasa.ao") && code.contains("TERCASA") && !code.contains("Rua Exemplo"), "{code}");
    assert!(!form(&a).pictures.iter().any(|p| promail_engine::mime::data_picture(p).is_some_and(|b| promail_engine::is_stand_in(&b))), "its logo");
}

/// Promail: a template's stand-in photo stays in the editor, to be replaced, and never goes in a
/// message.
#[test]
fn a_stand_in_photo_is_never_sent() {
    use crate::dialogs::signature_templates::TEMPLATES;
    let (mut a, _) = app("signature-stand-in");
    let i = TEMPLATES.iter().position(|t| t.name == "Cartão com fotografia").unwrap();
    a.ui.dialog = Dialog::signature(&a.session);
    acts_on(&mut a, |f, s, acts| {
        assert!(f.use_template(s, i, acts));
        acts.push(crate::Action::Run("account.setSignature", f.params()));
        acts.push(crate::Action::Run("account.signatureDefaults", json!({"account": "sample", "new": f.name, "reply": f.name})));
    });
    let photo = promail_engine::model::base64::encode(promail_engine::STAND_IN_PHOTO);
    assert!(a.session.account("sample").unwrap().config.signature_named("Cartão com fotografia").unwrap().code.contains(&photo));
    a.run("mail.new", json!({}));
    let c = a.session.compose.as_ref().unwrap();
    assert!(c.signature_code.contains("Riley Moreno") && !c.signature_code.contains(&photo) && !c.signature_code.contains("900 000 000"));
    assert!(!c.inline.iter().any(|p| p.data == promail_engine::STAND_IN_PHOTO));
}

/// The signature editor drawn to a picture, to be looked at: `PROMAIL_VER=folder`, run alone.
#[test]
#[ignore = "draws pictures to look at"]
fn see_the_signature_editor() {
    use promail_desenho_cpu::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
    let Ok(dir) = std::env::var("PROMAIL_VER") else { return };
    let (mut a, _) = app("signature-see");
    a.session.prefs.classic_layout = false;
    a.session.prefs.new_mail_window = false;
    let v: serde_json::Value = serde_json::from_str(include_str!("../../../../../promail/procenter/policies.json")).unwrap();
    a.session.set_organisation(promail_engine::policy::Organisation::from_sources(vec![("t".into(), v, true)]));
    for d in ["procenter.co.ao", "braleza.com", "angoprocurement.com", "tercasa.ao"] {
        let host = format!("mail.{d}");
        a.run(
            "account.add",
            json!({"email": format!("exemplo@{d}"), "password": "pw", "name": "Nome de Exemplo", "imapHost": host, "smtpHost": host}),
        );
    }
    let ids: Vec<String> = a.session.accounts.iter().filter(|x| x.config.email.starts_with("exemplo@")).map(|x| x.config.id.clone()).collect();
    crate::i18n::set_current(crate::i18n::Lang::from_code("pt-pt").unwrap());
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let (w, h) = (1280usize, 860usize);
    let mut sw = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
    let mut t = 1.0;
    let mut shot = |a: &mut MailApp, name: &str| {
        let mut buf = vec![[0u8; 4]; w * h];
        for _ in 0..6 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w as f32, h as f32))),
                time: Some(t),
                focused: true,
                ..Default::default()
            };
            t += 0.3;
            let mut out = ctx.run_ui(input, |ui| a.ui(ui));
            let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
            let mut target = BufferMutRef::new(&mut buf, w, h);
            sw.render(&mut target, &jobs, &out.textures_delta, out.pixels_per_point);
            out.textures_delta.clear();
        }
        let img = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
            let [b, g, r, _] = buf[y as usize * w + x as usize];
            image::Rgba([r, g, b, 255])
        });
        img.save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    };
    for (id, name) in ids.iter().zip(["procenter", "braleza", "ango", "tercasa"]) {
        a.act(crate::Action::EditSignature { account: id.clone(), insert: false });
        shot(&mut a, name);
        if name == "ango" {
            acts_on(&mut a, |f, s, _| {
                f.tell(s, "title", "Gestora de Compras");
                f.tell(s, "phone", "+244 900 111 222");
            });
            shot(&mut a, "ango-preenchida");
            for i in 0..8 {
                acts_on(&mut a, |f, s, acts| assert!(f.use_template(s, i, acts)));
                shot(&mut a, &format!("modelo-{i}"));
            }
        }
        a.ui.dialog = None;
    }
    a.run("mail.new", json!({}));
    a.run("compose.update", json!({"account": ids[0], "to": "cliente@exemplo.com", "subject": "Proposta"}));
    shot(&mut a, "escrever");
    a.session.compose = None;
    // A provider picked, and the settings of notifications.
    a.session.oauth_available = vec!["microsoft".into()];
    for (n, email) in [("empresa", "exemplo@procenter.co.ao"), ("gmail", "exemplo@gmail.com"), ("outlook", "exemplo@hotmail.com")] {
        let f = crate::dialogs::AccountForm { email: email.into(), ..Default::default() };
        a.ui.dialog = Some(crate::Dialog::AddAccount(Box::new(f)));
        if let Some(crate::Dialog::AddAccount(f)) = &mut a.ui.dialog {
            f.guess();
        }
        shot(&mut a, &format!("conta-{n}"));
    }
    a.ui.dialog = None;
    a.run("notify.when", json!({"quiet": true}));
    a.act(crate::Action::NotificationSettings);
    shot(&mut a, "notificacoes");
    for (c, name) in [(crate::backstage::Category::Appearance, "def-aspeto"), (crate::backstage::Category::Contacts, "def-contactos")] {
        if let Some(b) = &mut a.ui.backstage {
            b.category = c;
        }
        shot(&mut a, name);
    }
    if let Some(b) = &mut a.ui.backstage {
        b.find = "o abrir".into();
    }
    shot(&mut a, "def-transicoes");
    a.ui.backstage = None;
    a.run("notify.when", json!({"quiet": false}));
    let bell =
        named(&ctx, &mut a, egui::vec2(w as f32, h as f32)).into_iter().find_map(|n| n.label.filter(|l| l.starts_with("Notificações:"))).unwrap();
    click_named(&ctx, &mut a, &bell);
    shot(&mut a, "sino");
}

/// Services whose pickers give this file, to open and to save to.
struct OneFile(PathBuf);

impl crate::Services for OneFile {
    stub_services!(clock, open_path);
    fn pick_files(&mut self) -> Vec<PathBuf> {
        vec![self.0.clone()]
    }
    fn save_path(&mut self, _: &str) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

/// Promail: signatures to a file and back: every one with its look, code and pictures, as new
/// ones beside those there, kept on Cancel; a file that isn't one changes nothing.
#[test]
fn signatures_go_to_a_file_and_come_back() {
    let (mut a, dir) = app("signatures-export");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let code = format!(
        "<table><tr><td><b>Ana</b></td><td><img src=\"{}\"></td></tr></table>",
        crate::dialogs::signature_templates::data_png(&promail_engine::sample::sample_png())
    );
    let names = |a: &MailApp| a.session.account("sample").unwrap().config.signatures.iter().map(|g| g.name.clone()).collect::<Vec<_>>();
    for n in names(&a) {
        a.run("account.removeSignature", json!({"account": "sample", "name": n}));
    }
    a.run("account.setSignature", json!({"account": "sample", "name": "Vendas", "signature": "", "code": code}));
    a.run("account.setSignature", json!({"account": "sample", "name": "Curta", "signature": "Ana"}));
    let file = dir.join("Assinaturas.json");
    a.services = Box::new(OneFile(file.clone()));
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    a.act(crate::Action::ExportSignatures { all: true });
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("Vendas") && text.contains("Curta") && text.contains("data:image/png;base64,"), "{text}");
    assert!(!text.contains("\"account\""), "nothing of the account's");

    // Beside those there, named apart, the same as they were.
    a.act(crate::Action::ImportSignatures);
    assert_eq!(names(&a), ["Vendas", "Curta", "Vendas 2", "Curta 2"]);
    let c = a.session.account("sample").unwrap().config.clone();
    assert_eq!(c.signatures[0].code, c.signatures[2].code);
    assert_eq!(c.signatures[1].text, c.signatures[3].text);
    assert_eq!(c.signature_new.as_deref(), Some("Vendas"), "the one in use stays");
    assert_eq!(form(&a).editing.as_deref(), Some("Curta 2"), "the last one is shown");
    // Cancel leaves them.
    let nodes = named(&ctx, &mut a, egui::vec2(1280.0, 1000.0));
    for n in ["Importar…", "Exportar", "Guardar e continuar"] {
        assert!(nodes.iter().any(|x| x.name() == Some(n)), "{n} is there");
    }
    click_named(&ctx, &mut a, "Cancel");
    assert!(a.ui.dialog.is_none());
    assert_eq!(names(&a).len(), 4);

    // One alone, into an account with none: it's the one used.
    a.ui.dialog = Dialog::signature(&a.session);
    a.act(crate::Action::ExportSignatures { all: false });
    for n in names(&a) {
        a.run("account.removeSignature", json!({"account": "sample", "name": n}));
    }
    a.ui.dialog = Dialog::signature(&a.session);
    a.act(crate::Action::ImportSignatures);
    assert_eq!(names(&a), ["Vendas"]);
    assert_eq!(form(&a).for_new.as_deref(), Some("Vendas"));

    // Not a file of signatures.
    std::fs::write(&file, "{\"rules\": []}").unwrap();
    a.act(crate::Action::ImportSignatures);
    assert_eq!(names(&a), ["Vendas"]);
    assert!(a.session.notices.last().is_some_and(|n| n.error && n.text.contains("não tem assinaturas")));
    // Outlook's web page: named after its file.
    let page = dir.join("Rui Costa.htm");
    std::fs::write(&page, "<html><body><p><b>Rui Costa</b></p></body></html>").unwrap();
    a.services = Box::new(OneFile(page));
    a.act(crate::Action::ImportSignatures);
    assert_eq!(names(&a), ["Vendas", "Rui Costa"]);
}

/// Promail: "Guardar e continuar" keeps the signature and the window; Cancel after it goes back
/// to what was kept, not before it.
#[test]
fn a_signature_is_saved_without_closing() {
    let (mut a, _) = app("signature-save-on");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    frame(&ctx, &mut a, vec![]);
    a.ui.dialog = Dialog::signature(&a.session);
    let Some(Dialog::Signature(f)) = a.ui.dialog.as_mut() else { panic!() };
    f.load(&a.session, None);
    f.name = "Nova".into();
    f.compose.body = "Ana Silva".into();
    // Opened, it settles in its place.
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    click_named(&ctx, &mut a, "Guardar e continuar");
    frame(&ctx, &mut a, vec![]);
    assert!(matches!(a.ui.dialog, Some(Dialog::Signature(_))), "still open");
    let has = |a: &MailApp| a.session.account("sample").unwrap().config.signature_named("Nova").is_some();
    assert!(has(&a));
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Cancel");
    assert!(a.ui.dialog.is_none() && has(&a), "kept");
}
