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

/// Home's buttons for a message together at the far end, in the order it's dealt with, Promail's
/// own functions at the row's start, and no "New mail" (the bar has it).
#[test]
fn home_is_two_groups() {
    let mut a = modern("promail-home-end");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let nodes = names(&ctx, &mut a);
    // (Archive is a folder's name too, under the row.)
    let rect = |n: &str| {
        nodes
            .iter()
            .filter(|x| x.name() == Some(n))
            .filter_map(|x| x.rect)
            .find(|r| r.bottom() < 84.0)
            .unwrap_or_else(|| panic!("{n} on the toolbar"))
    };
    let person = find(&nodes, "Mostrar o painel do contacto").or_else(|| find(&nodes, "Fechar o painel do contacto")).and_then(|x| x.rect).unwrap();
    let mut row: Vec<egui::Rect> = ["Reply", "Reply all", "Forward", "Archive", "Move to", "Delete"].map(rect).to_vec();
    row.extend([rect("Flag"), rect("More actions"), rect("Filter"), person]);
    let own = crate::promail_funcoes::NAMES.map(rect);
    for w in row.windows(2).chain(own.windows(2)) {
        assert!(w[0].right() <= w[1].left(), "in order: {w:?}");
        assert!(w[1].left() - w[0].right() < 50.0, "together: {w:?}");
        assert!((w[0].center().y - w[1].center().y).abs() < 1.5, "one line: {w:?}");
    }
    assert!(person.right() > SIZE.x - 20.0 && person.right() <= SIZE.x, "to the far end: {person:?}");
    assert!(own[0].left() < 20.0 && own[7].right() + 15.0 < row[0].left(), "Promail's own at the start, apart: {own:?}");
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
            .filter(|(n, _)| {
                ["Reply", "Reply all", "Forward", "Archive", "Move to", "Delete", "Flag", "More actions", "Filter"].contains(&n.as_str())
            })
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

/// An open message's person slides in beside it, at the window's end (their name, address and job from
/// the address book, a way to write to them) and goes by itself: not while the pointer's on it,
/// soon after it leaves; the message makes room for it and has it back. Its ×
/// turns it off, the toolbar's button brings it back.
#[test]
fn the_open_messages_person_comes_and_goes_by_itself() {
    let mut a = modern("promail-person");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let clock = std::cell::Cell::new(0.0);
    let pass = |a: &mut MailApp, seconds: f64, events: Vec<egui::Event>| {
        let mut events = Some(events);
        let frames = (seconds / 0.1).ceil().max(1.0) as usize;
        for _ in 0..frames {
            clock.set(clock.get() + 0.1);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
                time: Some(clock.get()),
                events: events.take().unwrap_or_default(),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| a.ui(ui));
            out.textures_delta.clear();
            if frames == 1 {
                return named_in(&out);
            }
        }
        Vec::new()
    };
    let here = |a: &mut MailApp| pass(a, 0.1, vec![]).iter().find(|n| n.name() == Some("Escrever-lhe")).and_then(|n| n.rect);
    pass(&mut a, 0.5, vec![]);
    assert!(here(&mut a).is_none(), "nothing open, no pane");
    let reading = |a: &MailApp| a.ui.panes.iter().find(|(p, _)| *p == crate::Pane::Reading).map(|(_, r)| *r).unwrap();
    let open = |a: &mut MailApp, n: usize| {
        let k = a.session.list[n].key.clone();
        a.run("list.open", json!({"key": k.to_id()}));
    };
    let zoe = a.session.list.iter().position(|m| m.subject == "Storyboard review on Thursday").unwrap();
    open(&mut a, zoe);
    pass(&mut a, 1.0, vec![]);
    let write = here(&mut a).expect("the pane");
    let beside = reading(&a);
    assert!(write.left() > beside.right() - 1.0, "beside the message: {write:?} {beside:?}");
    // Gone by itself, its room the message's again.
    pass(&mut a, 7.0, vec![]);
    assert!(here(&mut a).is_none(), "gone by itself");
    let was = reading(&a);
    assert!((was.right() - beside.right() - 270.0).abs() < 2.0, "its room given back: {beside:?} {was:?}");
    // Another message: again. The pointer on it holds it, and it goes once it leaves.
    let other = if zoe == 0 { 1 } else { 0 };
    open(&mut a, other);
    pass(&mut a, 1.0, vec![]);
    let write = here(&mut a).expect("again");
    pass(&mut a, 10.0, vec![egui::Event::PointerMoved(write.center())]);
    assert!(here(&mut a).is_some(), "held");
    let away = egui::pos2(was.left() + 40.0, was.bottom() - 40.0);
    pass(&mut a, 2.5, vec![egui::Event::PointerMoved(away)]);
    assert!(here(&mut a).is_none(), "gone once left");
    // With a button down (text being selected) nothing moves; let go, it goes.
    open(&mut a, zoe);
    pass(&mut a, 1.0, vec![]);
    let away = egui::pos2(beside.left() + 40.0, beside.bottom() - 40.0);
    let press = |pressed| egui::Event::PointerButton { pos: away, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    pass(&mut a, 8.0, vec![egui::Event::PointerMoved(away), press(true)]);
    assert!(here(&mut a).is_some(), "not under a drag");
    pass(&mut a, 2.5, vec![press(false)]);
    assert!(here(&mut a).is_none(), "then gone");
    // Turned off, it stays so for the next message; the button opens it.
    crate::promail_contact::set_closed(&ctx, true);
    open(&mut a, other);
    pass(&mut a, 1.0, vec![]);
    assert!(here(&mut a).is_none(), "off");
    crate::promail_contact::set_closed(&ctx, false);
    pass(&mut a, 1.0, vec![]);
    assert!(here(&mut a).is_some(), "on again");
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
    let click =
        |down| egui::Event::PointerButton { pos: b.center(), button: egui::PointerButton::Primary, pressed: down, modifiers: egui::Modifiers::NONE };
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
            let person =
                find(&nodes, "Mostrar o painel do contacto").or_else(|| find(&nodes, "Fechar o painel do contacto")).and_then(|x| x.rect).unwrap();
            assert!(
                row[0].left() >= 0.0 && person.right() <= size.x && person.right() > size.x - 20.0,
                "at the far end at {width}: {row:?} {person:?}"
            );
            if width >= 1366 {
                assert!(row[2].width() > 40.0 && row[5].width() > 40.0, "named at {width}: {row:?}");
            }
            seen.push(row.into_iter().chain([person]).collect());
        }
        assert!(seen.windows(2).all(|w| w[0] == w[1]), "at rest at {width}: {seen:?}");
    }
    crate::i18n::set_current(crate::i18n::Lang::EN);
}

/// Notes are on the top bar beside the theme, not at the folder pane's foot: a click shows them,
/// another goes back to Mail. In narrower windows too, over nothing else.
#[test]
fn notes_are_on_the_top_bar_beside_the_theme() {
    let mut a = modern("promail-notes");
    for size in [SIZE, egui::vec2(1280.0, 800.0), egui::vec2(900.0, 700.0)] {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let find = |a: &mut MailApp, what: &str| -> Vec<egui::Rect> {
            named(&ctx, a, size).iter().filter(|n| n.name() == Some(what)).filter_map(|n| n.rect).collect()
        };
        let press = |a: &mut MailApp, pos: egui::Pos2| {
            let button =
                |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            sized_frame(&ctx, a, size, vec![egui::Event::PointerMoved(pos)]);
            sized_frame(&ctx, a, size, vec![button(true)]);
            sized_frame(&ctx, a, size, vec![button(false)]);
        };
        for _ in 0..4 {
            find(&mut a, "");
        }
        let tip = if a.ui.tokens.dark { "Mudar para o tema claro" } else { "Mudar para o tema escuro" };
        // Its button gives its room to the search box where the one line is tight.
        let theme = find(&mut a, tip).first().copied();
        assert!(theme.is_some() || size.x == 1280.0, "{size:?}");
        let notes = find(&mut a, "Notes");
        assert_eq!(notes.len(), 1, "only there: {notes:?}");
        if let Some(theme) = theme {
            assert!((notes[0].center().y - theme.center().y).abs() < 1.0 && (theme.left() - notes[0].right()).abs() < 4.0, "{notes:?} {theme:?}");
        }
        let new = find(&mut a, "Novo e-mail (Ctrl+N)")[0];
        assert!(notes[0].left() >= new.right(), "{size:?}: clear of the bar's start: {notes:?} {new:?}");
        press(&mut a, notes[0].center());
        assert_eq!(a.session.module, promail_engine::Module::Notes, "{size:?}");
        let back = find(&mut a, "Voltar ao correio")[0];
        press(&mut a, back.center());
        assert_eq!(a.session.module, promail_engine::Module::Mail, "{size:?}");
    }
}

/// The tabs, the search box and the controls share one line, centred on it, in the widths people
/// have (a laptop's 1366 or 1280 less the window's own buttons, and wider), over nothing else;
/// the box stays where it is as the Search tab comes.
#[test]
fn the_top_is_one_line() {
    crate::i18n::set_current(crate::i18n::Lang::from_code("pt-pt").unwrap());
    for width in [1142.0, 1228.0, 1366.0, 1920.0] {
        let mut a = modern("promail-one-line");
        a.ui.language = "pt-pt".into();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let size = egui::vec2(width, 800.0);
        let mut nodes = Vec::new();
        for _ in 0..5 {
            nodes = named(&ctx, &mut a, size);
        }
        assert!(!a.ui.bar_two_rows, "one row at {width}");
        let bar = a.ui.top_bar_rect.unwrap();
        assert!((bar.height() - crate::app::frame::TOP_BAR_H).abs() < 0.5, "{bar:?}");
        let input = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("promail-top-search-input-rect"))).unwrap();
        let at = |what: &str| nodes.iter().find(|n| n.name() == Some(what)).and_then(|n| n.rect).unwrap_or_else(|| panic!("{what} at {width}"));
        let row = [
            at("Menu"),
            at("Novo e-mail (Ctrl+N)"),
            at("Definições"),
            at("Início"),
            at("Enviar / Receber"),
            at("Ver"),
            input(&ctx),
            at("Definições rápidas"),
        ];
        for w in row.windows(2) {
            assert!(w[0].right() <= w[1].left() + 0.5, "in order at {width}: {w:?}");
        }
        for r in row {
            assert!((r.center().y - bar.center().y).abs() <= 1.0, "centred at {width}: {r:?} in {bar:?}");
        }
        let was = input(&ctx);
        a.ui.tab = crate::RibbonTab::Search;
        a.run("search.run", json!({"query": "storyboard"}));
        for _ in 0..4 {
            named(&ctx, &mut a, size);
        }
        assert!((input(&ctx).left() - was.left()).abs() < 1.0, "the box stays at {width}: {was:?} {:?}", input(&ctx));
    }
    // Too narrow for that: the tabs and the box on the row under it, nothing past the edge.
    for width in [760.0, 900.0, 1000.0] {
        let mut a = modern("promail-two-lines");
        a.ui.language = "pt-pt".into();
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let size = egui::vec2(width, 700.0);
        let mut nodes = Vec::new();
        for _ in 0..5 {
            nodes = named(&ctx, &mut a, size);
        }
        assert!(a.ui.bar_two_rows, "two rows at {width}");
        let at = |what: &str| nodes.iter().find(|n| n.name() == Some(what)).and_then(|n| n.rect).unwrap_or_else(|| panic!("{what} at {width}"));
        let input: egui::Rect = ctx.data(|d| d.get_temp(egui::Id::unique("promail-top-search-input-rect"))).unwrap();
        assert!(at("Ver").right() <= input.left() && input.right() <= width, "{:?} {input:?}", at("Ver"));
        assert!((at("Ver").center().y - input.center().y).abs() <= 1.0 && at("Ver").top() >= at("Menu").bottom() - 1.0, "at {width}");
        assert!(at("Mudar para o tema escuro").left() >= at("Novo e-mail (Ctrl+N)").right(), "at {width}");
    }
    crate::i18n::set_current(crate::i18n::Lang::from_code("en").unwrap());
}
