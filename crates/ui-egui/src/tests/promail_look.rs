//! UI tests: Promail's modern layout (`Prefs::classic_layout` off): the modules in a rail, the
//! short Home toolbar, and the person beside the open message.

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

/// The modules stand one above another at the window's start, left of the folders; Home is a
/// short toolbar, the rest of its commands under "More actions".
#[test]
fn the_modules_are_a_rail_and_home_is_short() {
    let mut a = modern("promail-rail");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let nodes = names(&ctx, &mut a);
    let mail = find(&nodes, "Mail").and_then(|n| n.rect).expect("Mail in the rail");
    let calendar = find(&nodes, "Calendar").and_then(|n| n.rect).expect("Calendar in the rail");
    assert!(calendar.top() > mail.bottom() - 1.0 && (calendar.left() - mail.left()).abs() < 1.0, "{mail:?} {calendar:?}");
    assert!(mail.right() <= 56.0, "at the window's start: {mail:?}");
    let inbox = nodes.iter().filter(|n| n.name().is_some_and(|x| x.starts_with("Inbox"))).filter_map(|n| n.rect).next().unwrap();
    assert!(inbox.left() >= mail.right(), "the folders after the rail");
    for shown in ["New mail", "Reply", "Reply all", "Forward", "Delete", "Archive", "Move to", "More actions", "Filter"] {
        assert!(find(&nodes, shown).is_some(), "{shown} on the toolbar");
    }
    for promail in ["Menu", "Inteligência artificial"] {
        assert!(find(&nodes, promail).is_some(), "{promail} in sight");
    }
    for gone in ["Quick steps", "Rules", "Categorize", "Snooze"] {
        assert!(find(&nodes, gone).is_none(), "{gone} only under More actions");
    }
    // The classic layout is a setting away, and gives the full ribbon back.
    a.run("view.classicLayout", json!({"on": true}));
    let nodes = names(&ctx, &mut a);
    assert!(find(&nodes, "Quick steps").is_some(), "the full ribbon");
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
