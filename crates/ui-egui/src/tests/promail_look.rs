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

/// Home's buttons together at the far end, in the order a message is dealt with, nothing at the
/// row's start, and no "New mail" (the bar has it).
#[test]
fn home_is_one_group_at_the_far_end() {
    let mut a = modern("promail-home-end");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let nodes = names(&ctx, &mut a);
    let rect = |n: &str| find(&nodes, n).and_then(|x| x.rect).unwrap_or_else(|| panic!("{n} on the toolbar"));
    let person = find(&nodes, "Mostrar o painel do contacto").or_else(|| find(&nodes, "Fechar o painel do contacto")).and_then(|x| x.rect).unwrap();
    let mut row: Vec<egui::Rect> = ["Reply", "Reply all", "Forward", "Archive", "Move to", "Delete"].map(rect).to_vec();
    row.extend([rect("Flag"), rect("More actions"), rect("Filter"), person]);
    for w in row.windows(2) {
        assert!(w[0].right() <= w[1].left(), "in order: {w:?}");
        assert!(w[1].left() - w[0].right() < 50.0, "together: {w:?}");
    }
    assert!(person.right() > SIZE.x - 20.0 && person.right() <= SIZE.x, "to the far end: {person:?}");
    assert!(row[0].left() > SIZE.x * 0.4, "the start is empty: {:?}", row[0]);
    assert!(find(&nodes, "New mail").is_none(), "New mail is the bar's");
}

/// Home's buttons stay where they are, at every width and scale: from one frame to the next,
/// with another message selected, and with it read or not (they were placed by the frame
/// before's widths, and shook).
#[test]
fn home_never_shakes() {
    let places = |ctx: &egui::Context, a: &mut MailApp, size| -> Vec<(String, egui::Rect)> {
        named(ctx, a, size)
            .into_iter()
            .filter_map(|n| Some((n.name()?.to_string(), n.rect? / ctx.pixels_per_point())))
            .filter(|(n, _)| ["Reply", "Reply all", "Forward", "Archive", "Move to", "Delete", "Flag", "More actions", "Filter"].contains(&n.as_str()))
            .filter(|(_, r)| r.top() < 125.0)
            .collect()
    };
    for scale in [1.0, 1.25, 1.5] {
        let mut a = modern("promail-home-still");
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        ctx.set_pixels_per_point(scale);
        // The scale takes a few frames to settle.
        for _ in 0..4 {
            sized_frame(&ctx, &mut a, egui::vec2(760.0, 900.0), vec![]);
        }
        for width in (760..1700).step_by(37) {
            let size = egui::vec2(width as f32, 900.0);
            for _ in 0..2 {
                sized_frame(&ctx, &mut a, size, vec![]);
            }
            let first = places(&ctx, &mut a, size);
            assert!(first.len() >= 9, "all there at {width}: {first:?}");
            assert!(first.iter().all(|(_, r)| r.left() >= 0.0 && r.right() <= ctx.content_rect().right()), "in the window at {width}: {first:?}");
            for frame in 0..5 {
                assert_eq!(first, places(&ctx, &mut a, size), "still at {width}, scale {scale}, frame {frame}");
            }
        }
        let size = egui::vec2(1366.0, 768.0);
        for _ in 0..3 {
            sized_frame(&ctx, &mut a, size, vec![]);
        }
        let first = places(&ctx, &mut a, size);
        let keys: Vec<_> = a.session.list.iter().take(3).map(|m| m.key.clone()).collect();
        for k in keys {
            a.run("list.open", json!({"key": k.to_id()}));
            for _ in 0..2 {
                assert_eq!(first, places(&ctx, &mut a, size), "still with another message");
                a.run("mail.toggleRead", json!({}));
            }
        }
    }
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

/// In Portuguese, whose names are longer: at rest and in the window at every width, against the
/// far end, with every name shown on a usual laptop's.
#[test]
fn home_in_portuguese_rests_at_the_far_end() {
    let mut a = modern("promail-home-pt");
    a.ui.language = "pt-pt".into();
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    for width in (760..1960).step_by(29) {
        let size = egui::vec2(width as f32, 900.0);
        let mut seen: Vec<Vec<egui::Rect>> = Vec::new();
        for frame in 0..6 {
            let nodes = named(&ctx, &mut a, size);
            if frame < 2 {
                continue;
            }
            let row = ["Reply", "Reply all", "Forward", "Archive", "Move to", "Delete", "Flag", "More actions"]
                .map(|n| find(&nodes, tl!(n)).and_then(|x| x.rect).unwrap_or_else(|| panic!("{n} at {width}")));
            let person = find(&nodes, "Mostrar o painel do contacto").or_else(|| find(&nodes, "Fechar o painel do contacto")).and_then(|x| x.rect).unwrap();
            assert!(row[0].left() >= 0.0 && person.right() <= size.x && person.right() > size.x - 20.0, "at the far end at {width}: {row:?} {person:?}");
            if width >= 1366 {
                assert!(row[2].width() > 40.0 && row[5].width() > 40.0, "named at {width}: {row:?}");
            }
            seen.push(row.into_iter().chain([person]).collect());
        }
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "at rest at {width}: {seen:?}");
    }
    crate::i18n::set_current(crate::i18n::Lang::EN);
}
