//! UI tests: Promail's modern layout (`Prefs::classic_layout` off): the modules at the side
//! pane's bottom, the short Home toolbar, the person beside the open message, and the assistant's
//! button at the bottom right once the AI is set up.

use super::*;

const SIZE: egui::Vec2 = egui::vec2(1600.0, 900.0);

fn modern(name: &str) -> MailApp {
    let (mut a, _) = app(name);
    a.session.prefs.classic_layout = false;
    a.session.prefs.plain_top_bar = true;
    a
}

fn names(ctx: &egui::Context, a: &mut MailApp) -> Vec<Named> {
    for _ in 0..2 {
        sized_frame(ctx, a, SIZE, vec![]);
    }
    named(ctx, a, SIZE).into_iter().filter(|n| n.rect.is_some() && n.name().is_some()).collect()
}

fn find<'a>(nodes: &'a [Named], name: &str) -> Option<&'a Named> {
    nodes.iter().find(|n| n.name() == Some(name))
}

/// The modules stand side by side at the bottom of the folder pane (as eM Client's), under the
/// folders; Home is a short toolbar, the rest of its commands under "More actions".
#[test]
fn the_modules_are_at_the_bottom_and_home_is_short() {
    let mut a = modern("promail-rail");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let nodes = names(&ctx, &mut a);
    let mail = find(&nodes, "Mail").and_then(|n| n.rect).expect("Mail among the modules");
    let calendar = find(&nodes, "Calendar").and_then(|n| n.rect).expect("Calendar among the modules");
    assert!(find(&nodes, "Contacts").is_some(), "People are called Contacts");
    assert!((calendar.top() - mail.top()).abs() < 1.0 && calendar.left() > mail.right() - 1.0, "side by side: {mail:?} {calendar:?}");
    assert!(mail.bottom() > SIZE.y - 80.0, "at the bottom: {mail:?}");
    let inbox = nodes.iter().filter(|n| n.name().is_some_and(|x| x.starts_with("Inbox"))).filter_map(|n| n.rect).next().unwrap();
    assert!(inbox.bottom() <= mail.top() && mail.left() < 60.0, "under the folders, at the window's start: {inbox:?} {mail:?}");
    for shown in ["Novo e-mail (Ctrl+N)", "Reply", "Reply all", "Forward", "Delete", "Archive", "Move to", "More actions", "Filter"] {
        assert!(find(&nodes, shown).is_some(), "{shown} on the toolbar");
    }
    assert!(find(&nodes, "Menu").is_some(), "☰ in sight");
    assert!(find(&nodes, "Assistente Promail").is_none(), "no assistant's button before the AI is set up");
    for gone in ["Quick steps", "Rules", "Categorize", "Snooze"] {
        assert!(find(&nodes, gone).is_none(), "{gone} only under More actions");
    }
    // The classic layout is a setting away, and gives the full ribbon back.
    a.run("view.classicLayout", json!({"on": true}));
    let nodes = names(&ctx, &mut a);
    assert!(find(&nodes, "Quick steps").is_some(), "the full ribbon");
}

/// Home's groups spread over the whole width: Reply at the start, the contact pane's button at
/// the far end, the buttons with names when there's room, and no "New mail" (the bar has it).
#[test]
fn home_fills_the_width_in_the_order_mail_is_dealt_with() {
    let mut a = modern("promail-home-spread");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let nodes = names(&ctx, &mut a);
    let rect = |n: &str| find(&nodes, n).and_then(|x| x.rect).unwrap_or_else(|| panic!("{n} on the toolbar"));
    let (reply, forward, archive, delete, more, filter) =
        (rect("Reply"), rect("Forward"), rect("Archive"), rect("Delete"), rect("More actions"), rect("Filter"));
    let person = find(&nodes, "Mostrar o painel do contacto").or_else(|| find(&nodes, "Fechar o painel do contacto")).and_then(|x| x.rect).unwrap();
    assert!(reply.right() < forward.left() && forward.right() < archive.left() && archive.right() < delete.left(), "answer, then put away");
    assert!(delete.right() < more.left() && more.right() < filter.left() && filter.right() < person.left(), "mark, then how it's shown");
    assert!(person.right() > SIZE.x - 40.0, "to the far end: {person:?}");
    assert!(archive.left() - forward.right() > 100.0, "the groups spread: {forward:?} {archive:?}");
    assert!(find(&nodes, "Flag").is_some_and(|n| n.rect.is_some_and(|r| r.width() > 40.0)), "named when there's room");
    assert!(find(&nodes, "New mail").is_none(), "New mail is the bar's");
}

/// An open message has its person beside it: their name, address and job from the address
/// book, a way to write to them; the button on the toolbar closes the pane and opens it again.
#[test]
fn the_person_is_beside_the_open_message() {
    let mut a = modern("promail-person");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    assert!(find(&names(&ctx, &mut a), "Escrever-lhe").is_none(), "nothing open, no pane");
    let k = a.session.list.iter().find(|m| m.subject == "Storyboard review on Thursday").map(|m| m.key.clone()).unwrap();
    a.run("list.open", json!({"key": k.to_id()}));
    let nodes = names(&ctx, &mut a);
    let write = find(&nodes, "Escrever-lhe").and_then(|n| n.rect).expect("the pane");
    let reading = a.ui.panes.iter().find(|(p, _)| *p == crate::Pane::Reading).map(|(_, r)| *r).unwrap();
    assert!(write.left() > reading.right() - 1.0, "beside the message: {write:?} {reading:?}");
    let drawn = drawn_strings(&ctx, &mut a, SIZE);
    for text in ["zoe@studio.example", "Director · Studio Lantern", "Mensagens recentes"] {
        assert!(drawn.iter().any(|d| d == text), "{text} in the pane");
    }
    click_named(&ctx, &mut a, "Escrever-lhe");
    assert!(a.session.compose.as_ref().is_some_and(|c| c.to.contains("zoe@studio.example")), "a message to her");
    a.session.compose = None;
    click_named(&ctx, &mut a, "Fechar o painel do contacto");
    let nodes = names(&ctx, &mut a);
    assert!(find(&nodes, "Escrever-lhe").is_none(), "closed");
    click_named(&ctx, &mut a, "Mostrar o painel do contacto");
    assert!(find(&names(&ctx, &mut a), "Escrever-lhe").is_some(), "open again");
}

/// Once the AI is on and has a key, a round button at the window's bottom right opens the
/// assistant's chat above it, and closes it again.
#[test]
fn the_assistant_is_a_chat_at_the_bottom_right() {
    let mut a = modern("promail-assistant-button");
    a.session.prefs.ai.enabled = true;
    a.session.prefs.ai_key = true;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let nodes = names(&ctx, &mut a);
    let b = find(&nodes, "Assistente Promail").and_then(|n| n.rect).expect("the assistant's button");
    assert!(b.right() > SIZE.x - 30.0 && b.bottom() > SIZE.y - 30.0, "at the bottom right: {b:?}");
    let click = |down| egui::Event::PointerButton { pos: b.center(), button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
    sized_frame(&ctx, &mut a, SIZE, vec![egui::Event::PointerMoved(b.center()), click(true), click(false)]);
    assert!(crate::promail_ia::assistant_open(&ctx), "open after a click");
    let nodes = names(&ctx, &mut a);
    let send = nodes.iter().filter(|n| n.name() == Some("Enviar")).filter_map(|n| n.rect).next().expect("the chat's Enviar");
    assert!(send.bottom() < b.top() && send.right() <= SIZE.x, "the chat above the button: {send:?} {b:?}");
    a.session.prefs.ai_key = false;
    let nodes = names(&ctx, &mut a);
    assert!(find(&nodes, "Assistente Promail").is_none() && !crate::promail_ia::assistant_open(&ctx), "gone without a key");
}
