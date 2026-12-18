//! Promail: the modern window over a big mailbox (50,000 messages, as a PC that has downloaded
//! years of mail): what each frame costs while typing a message, typing a search and doing
//! nothing, and whether a window left alone keeps asking for frames.

use super::*;
use promail_engine::sample::big;

fn big_modern() -> MailApp {
    let store = Store::memory();
    big::generate(&store, NOW, big::Shape::default()).unwrap();
    big::index(&store, big::ACCOUNT).unwrap();
    let mut s = Session::open(Some(store), Clock::new(NOW, 0));
    s.prefs.classic_layout = false;
    s.prefs.plain_top_bar = false;
    s.prefs.new_mail_window = false;
    MailApp::new(s, Box::new(NullBackend), Box::new(NullServices(NOW)))
}

fn pct(times: &[std::time::Duration], p: usize) -> std::time::Duration {
    let mut t = times.to_vec();
    t.sort();
    t.get(t.len().saturating_sub(1) * p / 100).copied().unwrap_or_default()
}

fn timed(ctx: &egui::Context, a: &mut MailApp, time: f64, events: Vec<Event>) -> (std::time::Duration, std::time::Duration) {
    let size = windows::layout::SIZE.with(std::cell::Cell::get);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        time: Some(time),
        events,
        focused: true,
        ..Default::default()
    };
    let t = std::time::Instant::now();
    let mut out = ctx.run_ui(input, |ui| a.ui(ui));
    let spent = t.elapsed();
    out.textures_delta.clear();
    (spent, out.viewport_output.get(&egui::ViewportId::ROOT).map_or(std::time::Duration::MAX, |v| v.repaint_delay))
}

#[test]
#[ignore = "a measurement"]
fn promail_peso_big_mailbox() {
    let ctx = egui::Context::default();
    let mut a = big_modern();
    let mut t = 1.0;
    for _ in 0..5 {
        timed(&ctx, &mut a, t, vec![]);
        t += 0.1;
    }
    // Idle: frames asked for at once, a minute of frames left alone.
    let mut asked = 0;
    let mut idle = Vec::new();
    for _ in 0..120 {
        let (s, d) = timed(&ctx, &mut a, t, vec![]);
        idle.push(s);
        if d.is_zero() {
            asked += 1;
        }
        t += 0.5;
    }
    eprintln!("IDLE: p50 {:?} p99 {:?}; frames asking for the next at once: {asked}/120", pct(&idle, 50), pct(&idle, 99));
    // Typing a message.
    a.run("mail.new", json!({}));
    a.run("compose.update", json!({"to": "ann@x.example", "subject": "Plan", "body": ""}));
    timed(&ctx, &mut a, t, vec![]);
    t += 0.1;
    let id = crate::rich_edit::body_id(a.session.compose.as_ref().unwrap());
    ctx.memory_mut(|m| m.request_focus(id));
    timed(&ctx, &mut a, t, vec![]);
    t += 0.1;
    let mut typing = Vec::new();
    for c in "Bom dia a todos, segue em anexo o relatorio mensal das vendas.".chars() {
        typing.push(timed(&ctx, &mut a, t, vec![Event::Text(c.to_string())]).0);
        t += 0.12;
    }
    eprintln!(
        "TYPING compose: p50 {:?} p99 {:?} max {:?}; body {:?}",
        pct(&typing, 50),
        pct(&typing, 99),
        typing.iter().max(),
        a.session.compose.as_ref().map(|c| c.body.len())
    );
    let mut asked = 0;
    for _ in 0..60 {
        let (_, d) = timed(&ctx, &mut a, t, vec![]);
        if d.is_zero() {
            asked += 1;
        }
        t += 0.5;
    }
    eprintln!("IDLE in compose: frames asking at once {asked}/60");
}

#[test]
#[ignore = "a measurement"]
fn promail_peso_sync_while_typing() {
    use promail_engine::model::job::Event as Ev;
    let ctx = egui::Context::default();
    let mut a = big_modern();
    let mut t = 1.0;
    for _ in 0..5 {
        timed(&ctx, &mut a, t, vec![]);
        t += 0.1;
    }
    let folder = a.session.list.first().map(|m| (m.key.account.clone(), m.key.folder.clone())).unwrap();
    eprintln!("list {} in {:?}", a.session.list.len(), folder);
    // A message open: the contact pane beside it.
    timed(&ctx, &mut a, t, vec![key(Key::Home, Modifiers::NONE)]);
    t += 0.1;
    timed(&ctx, &mut a, t, vec![key(Key::ArrowDown, Modifiers::NONE)]);
    t += 0.1;
    let mut open = Vec::new();
    for _ in 0..30 {
        open.push(timed(&ctx, &mut a, t, vec![]).0);
        t += 0.1;
    }
    eprintln!("MESSAGE OPEN (contact pane): p50 {:?} p99 {:?}", pct(&open, 50), pct(&open, 99));
    // Sync news for the folder on view between frames.
    let mut sync = Vec::new();
    let mut applied = Vec::new();
    for _ in 0..30 {
        let s0 = std::time::Instant::now();
        a.session.apply(Ev::FolderChanged { account: folder.0.clone(), folder: folder.1.clone() });
        applied.push(s0.elapsed());
        sync.push(timed(&ctx, &mut a, t, vec![Event::Text("x".into())]).0);
        t += 0.12;
    }
    eprintln!(
        "FolderChanged apply: p50 {:?} p99 {:?}; frame after: p50 {:?} p99 {:?}",
        pct(&applied, 50),
        pct(&applied, 99),
        pct(&sync, 50),
        pct(&sync, 99)
    );
    // Another folder's news (sync of the rest).
    let other: Vec<String> = a
        .session
        .account(&folder.0)
        .map(|ac| ac.folders.iter().map(|f| f.path.clone()).filter(|p| *p != folder.1).take(10).collect())
        .unwrap_or_default();
    let mut oth = Vec::new();
    for p in other.iter().cycle().take(30) {
        let s0 = std::time::Instant::now();
        a.session.apply(Ev::FolderChanged { account: folder.0.clone(), folder: p.clone() });
        oth.push(s0.elapsed());
        timed(&ctx, &mut a, t, vec![]);
        t += 0.12;
    }
    eprintln!("other FolderChanged apply: p50 {:?} p99 {:?}", pct(&oth, 50), pct(&oth, 99));
}

#[test]
#[ignore = "a measurement"]
fn promail_peso_download_burst() {
    use promail_engine::model::job::Event as Ev;
    let ctx = egui::Context::default();
    let mut a = big_modern();
    let mut t = 1.0;
    for _ in 0..5 {
        timed(&ctx, &mut a, t, vec![]);
        t += 0.1;
    }
    let some: Vec<_> = a.session.list.iter().take(300).map(|m| (**m).clone()).collect();
    let s0 = std::time::Instant::now();
    for m in &some {
        a.session.apply(Ev::Filled { summary: Box::new(m.clone()) });
    }
    eprintln!("300 Filled: {:?} ({:?} each)", s0.elapsed(), s0.elapsed() / 300);
    let (acc, fol) = (some[0].key.account.clone(), some[0].key.folder.clone());
    let s0 = std::time::Instant::now();
    for _ in 0..10 {
        a.session.apply(Ev::FolderChanged { account: acc.clone(), folder: fol.clone() });
    }
    eprintln!("10 FolderChanged (shown folder) one by one: {:?}", s0.elapsed());
    let s0 = std::time::Instant::now();
    a.session.apply_all((0..10).map(|_| Ev::FolderChanged { account: acc.clone(), folder: fol.clone() }));
    eprintln!("10 FolderChanged (shown folder) as one batch: {:?}", s0.elapsed());
    let f = timed(&ctx, &mut a, t, vec![]).0;
    eprintln!("frame after: {:?}", f);
}

#[test]
#[ignore = "a measurement"]
fn promail_peso_to_box_while_syncing() {
    use promail_engine::model::job::Event as Ev;
    let ctx = egui::Context::default();
    let mut a = big_modern();
    let mut t = 1.0;
    for _ in 0..5 {
        timed(&ctx, &mut a, t, vec![]);
        t += 0.1;
    }
    let acc = a.session.list.first().map(|m| m.key.account.clone()).unwrap();
    let other: Vec<String> =
        a.session.account(&acc).map(|ac| ac.folders.iter().map(|f| f.path.clone()).filter(|p| p != "INBOX").take(5).collect()).unwrap_or_default();
    let s0 = std::time::Instant::now();
    let n = a.session.suggest_contacts("ann", 8).len();
    eprintln!("first suggest_contacts: {:?} ({n})", s0.elapsed());
    let s0 = std::time::Instant::now();
    a.session.suggest_contacts("anne", 8);
    eprintln!("second suggest_contacts: {:?}", s0.elapsed());
    let mut both = Vec::new();
    for (i, p) in other.iter().cycle().take(10).enumerate() {
        a.session.apply(Ev::FolderChanged { account: acc.clone(), folder: p.clone() });
        let s0 = std::time::Instant::now();
        a.session.suggest_contacts(&format!("an{i}"), 8);
        both.push(s0.elapsed());
    }
    eprintln!("suggest after another folder changed: p50 {:?} max {:?}", pct(&both, 50), both.iter().max());
    let s0 = std::time::Instant::now();
    for i in 0..50 {
        a.session.apply(Ev::Photo { account: acc.clone(), email: format!("p{i}@y.example"), photo: None, error: None, logo: false });
    }
    eprintln!("50 photo events {:?}", s0.elapsed());
}

/// A sync's reports of the folder on view, come together, read it again once, not once each.
#[test]
fn a_burst_of_reports_reads_the_folder_on_view_once() {
    use promail_engine::model::job::Event as Ev;
    let ctx = egui::Context::default();
    let (mut a, _dir) = app("promail-burst");
    frame(&ctx, &mut a, vec![]);
    let (acc, fol) = a.session.list.first().map(|m| (m.key.account.clone(), m.key.folder.clone())).unwrap();
    let built = a.session.nav_structure();
    a.session.apply_all((0..10).map(|_| Ev::FolderChanged { account: acc.clone(), folder: fol.clone() }));
    assert_eq!(a.session.nav_structure(), built + 1, "once for the ten");
    a.session.apply(Ev::FolderChanged { account: acc.clone(), folder: fol.clone() });
    assert_eq!(a.session.nav_structure(), built + 2, "one alone, at once");
}

/// Mail a sync brought: one message more in `folder`'s list on disk, as the sync writes it.
fn mail_arrives(store: &Store, account: &str, folder: &str, n: u32) {
    let mut st = store.load_folder(account, folder).unwrap();
    let uid = st.uid_next.max(1);
    let mut m = (*st.messages[0]).clone();
    m.key.uid = uid;
    m.message_id = format!("<arrived-{n}@sync.example>");
    m.date = m.date.saturating_add(60);
    m.flags.seen = false;
    st.messages.insert(0, m.into());
    st.uid_next = uid + 1;
    store.save_folder(account, folder, &st).unwrap();
}

/// For CI (not ignored): a sync reporting changes of a big Inbox while a message is typed. Each
/// report reads only the pages of the list that changed (new mail: the last), never the whole
/// list; reports of nothing new read nothing; a batch reads the folder once; every keystroke
/// lands and the frames stay within budget. A smaller mailbox than the measurements' (9,000 in
/// the Inbox, three pages) so it runs in seconds, still big enough that a whole read per report
/// shows: the cost of one is measured here and the reports held well under it.
#[test]
fn promail_peso_typing_while_a_sync_reports_changes() {
    use promail_engine::model::job::Event as Ev;
    use promail_engine::store::PAGE_MESSAGES;
    const FRAME_BUDGET: std::time::Duration = std::time::Duration::from_millis(250);
    let store = Store::memory();
    big::generate(&store, NOW, big::Shape { folders: 4, messages: 10_000, inbox: 9_000 }).unwrap();
    let mut s = Session::open(Some(store), Clock::new(NOW, 0));
    s.prefs.classic_layout = false;
    s.prefs.plain_top_bar = false;
    s.prefs.new_mail_window = false;
    let mut a = MailApp::new(s, Box::new(NullBackend), Box::new(NullServices(NOW)));
    let ctx = egui::Context::default();
    let mut t = 1.0;
    for _ in 0..3 {
        timed(&ctx, &mut a, t, vec![]);
        t += 0.1;
    }
    let (acc, fol) = a.session.list.first().map(|m| (m.key.account.clone(), m.key.folder.clone())).unwrap();
    let store = a.session.store.clone().unwrap();
    let pages = (store.load_folder(&acc, &fol).unwrap().messages.len()).div_ceil(PAGE_MESSAGES) as u64;
    assert!(pages >= 3, "a list in pages: {pages}");
    // What a whole read of the Inbox costs here (each report cost at least that before 1.9.2).
    let whole = (0..3)
        .map(|_| {
            let s0 = std::time::Instant::now();
            store.load_folder(&acc, &fol).unwrap();
            s0.elapsed()
        })
        .min()
        .unwrap();
    // A message being written, the cursor in its text.
    a.run("mail.new", json!({}));
    a.run("compose.update", json!({"to": "ann@x.example", "subject": "Plan", "body": ""}));
    timed(&ctx, &mut a, t, vec![]);
    t += 0.1;
    let id = crate::rich_edit::body_id(a.session.compose.as_ref().unwrap());
    ctx.memory_mut(|m| m.request_focus(id));
    timed(&ctx, &mut a, t, vec![]);
    t += 0.1;
    // Reports of nothing new: nothing read.
    let read = a.session.list_pages_read();
    for _ in 0..10 {
        a.session.apply(Ev::FolderChanged { account: acc.clone(), folder: fol.clone() });
    }
    assert_eq!(a.session.list_pages_read(), read, "ten reports of an Inbox that didn't change read nothing");
    // Mail arriving between keystrokes, a report for each.
    let listed = a.session.folder_state(&acc, &fol).messages.len();
    let text = "Bom dia, segue o relatorio.";
    let (mut applied, mut frames) = (Vec::new(), Vec::new());
    let read = a.session.list_pages_read();
    for (i, c) in text.chars().enumerate() {
        mail_arrives(&store, &acc, &fol, i as u32);
        let s0 = std::time::Instant::now();
        a.session.apply(Ev::FolderChanged { account: acc.clone(), folder: fol.clone() });
        applied.push(s0.elapsed());
        frames.push(timed(&ctx, &mut a, t, vec![Event::Text(c.to_string())]).0);
        t += 0.12;
    }
    let n = text.chars().count();
    let pages_read = a.session.list_pages_read() - read;
    eprintln!(
        "CI sync while typing: whole read {whole:?}; report applied p50 {:?} max {:?}; frame p50 {:?} p99 {:?}; {pages_read} pages read for {n} reports ({pages} a whole read)",
        pct(&applied, 50),
        applied.iter().max(),
        pct(&frames, 50),
        pct(&frames, 99)
    );
    assert!(pages_read <= n as u64, "each report read more than the page that changed: {pages_read} pages for {n} reports");
    assert_eq!(a.session.folder_state(&acc, &fol).messages.len(), listed + n, "every message that came is in the list");
    assert_eq!(a.session.compose.as_ref().map(|c| c.body.chars().count()), Some(n), "every keystroke landed");
    // A batch of reports: the folder read once.
    mail_arrives(&store, &acc, &fol, 1000);
    let read = a.session.list_pages_read();
    a.session.apply_all((0..10).map(|_| Ev::FolderChanged { account: acc.clone(), folder: fol.clone() }));
    assert!(a.session.list_pages_read() - read <= 1, "ten reports in a batch: one page read");
    // Time: a report costs well under a whole read, and the frames keep to the budget.
    assert!(
        pct(&applied, 50) < whole.mul_f32(0.6).max(std::time::Duration::from_millis(3)),
        "a report cost {:?}, a whole read {whole:?}",
        pct(&applied, 50)
    );
    let worst = applied.iter().zip(&frames).map(|(a, f)| *a + *f).max().unwrap_or_default();
    assert!(
        pct(&frames, 99) < FRAME_BUDGET && worst < FRAME_BUDGET * 2,
        "typing frames: p99 {:?}, worst with its report {worst:?}",
        pct(&frames, 99)
    );
}

/// Promail: what a frame costs to turn into triangles (what a processor-drawn window pays on top
/// of the frame itself), with egui's anti-aliasing edges (feathering) and without.
#[test]
#[ignore = "a measurement"]
fn promail_peso_tessellation() {
    for feather in [true, false] {
        let ctx = egui::Context::default();
        ctx.tessellation_options_mut(|o| o.feathering = feather);
        let mut a = big_modern();
        let mut t = 1.0;
        for _ in 0..5 {
            timed(&ctx, &mut a, t, vec![]);
            t += 0.1;
        }
        a.run("mail.new", json!({}));
        a.run("compose.update", json!({"to": "ann@x.example", "subject": "Plan", "body": ""}));
        timed(&ctx, &mut a, t, vec![]);
        t += 0.1;
        let id = crate::rich_edit::body_id(a.session.compose.as_ref().unwrap());
        ctx.memory_mut(|m| m.request_focus(id));
        timed(&ctx, &mut a, t, vec![]);
        t += 0.1;
        let size = windows::layout::SIZE.with(std::cell::Cell::get);
        let (mut ui_t, mut tess_t, mut verts, mut prims) = (Vec::new(), Vec::new(), 0usize, 0usize);
        for c in "Bom dia a todos, segue em anexo o relatorio.".chars() {
            let input = RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(t),
                events: vec![Event::Text(c.to_string())],
                focused: true,
                ..Default::default()
            };
            let s0 = std::time::Instant::now();
            let out = ctx.run_ui(input, |ui| a.ui(ui));
            ui_t.push(s0.elapsed());
            let s1 = std::time::Instant::now();
            let p = ctx.tessellate(out.shapes, out.pixels_per_point);
            tess_t.push(s1.elapsed());
            prims = p.len();
            verts = p
                .iter()
                .map(|c| match &c.primitive {
                    egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
                    _ => 0,
                })
                .sum();
            t += 0.12;
        }
        eprintln!(
            "TESS feathering={feather} size {size:?}: ui p50 {:?} tessellate p50 {:?} p99 {:?}; {prims} meshes {verts} vertices",
            pct(&ui_t, 50),
            pct(&tess_t, 50),
            pct(&tess_t, 99)
        );
    }
}

/// Promail: what drawing a frame costs on the processor with a renderer made for egui (the
/// window's 1280×800, whole frame and while typing, where only what changed is drawn again).
#[test]
#[ignore = "a measurement"]
fn promail_peso_cpu_draw() {
    use promail_desenho_cpu::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
    let ctx = egui::Context::default();
    let mut a = big_modern();
    let mut t = 1.0;
    let size = windows::layout::SIZE.with(std::cell::Cell::get);
    let (w, h) = (size.x as usize, size.y as usize);
    let mut buf = vec![[0u8; 4]; w * h];
    let mut sw = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
    let frame = |a: &mut MailApp, t: f64, events: Vec<Event>, sw: &mut EguiSoftwareRender, buf: &mut Vec<[u8; 4]>| {
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(t),
            events,
            focused: true,
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| a.ui(ui));
        let p = ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
        let s0 = std::time::Instant::now();
        let mut b = BufferMutRef::new(buf, w, h);
        sw.render(&mut b, &p, &out.textures_delta, out.pixels_per_point);
        let took = s0.elapsed();
        let mut delta = out.textures_delta;
        delta.clear();
        took
    };
    let mut first = Vec::new();
    for _ in 0..5 {
        first.push(frame(&mut a, t, vec![], &mut sw, &mut buf));
        t += 0.1;
    }
    eprintln!("CPU DRAW first frames: {:?}", first);
    let mut idle = Vec::new();
    for _ in 0..20 {
        idle.push(frame(&mut a, t, vec![], &mut sw, &mut buf));
        t += 0.5;
    }
    eprintln!("CPU DRAW unchanged frame: p50 {:?}", pct(&idle, 50));
    a.run("mail.new", json!({}));
    a.run("compose.update", json!({"to": "ann@x.example", "subject": "Plan", "body": ""}));
    frame(&mut a, t, vec![], &mut sw, &mut buf);
    t += 0.1;
    let id = crate::rich_edit::body_id(a.session.compose.as_ref().unwrap());
    ctx.memory_mut(|m| m.request_focus(id));
    frame(&mut a, t, vec![], &mut sw, &mut buf);
    t += 0.1;
    let mut typing = Vec::new();
    for c in "Bom dia a todos, segue em anexo o relatorio mensal.".chars() {
        typing.push(frame(&mut a, t, vec![Event::Text(c.to_string())], &mut sw, &mut buf));
        t += 0.12;
    }
    eprintln!("CPU DRAW typing: p50 {:?} p99 {:?} max {:?}", pct(&typing, 50), pct(&typing, 99), typing.iter().max());
    let mut moving = Vec::new();
    for i in 0..40 {
        let p = egui::pos2(200.0 + 15.0 * i as f32, 300.0 + 3.0 * i as f32);
        moving.push(frame(&mut a, t, vec![Event::PointerMoved(p)], &mut sw, &mut buf));
        t += 0.03;
    }
    eprintln!("CPU DRAW pointer moving: p50 {:?} p99 {:?}", pct(&moving, 50), pct(&moving, 99));
    if let Ok(path) = std::env::var("PROMAIL_PPM") {
        let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
        for p in &buf {
            ppm.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        std::fs::write(path, ppm).unwrap();
    }
}

/// Promail: the gate before a release: typing drawn by the processor (PCs without a graphics
/// card) stays far below a frame's time. Measured at about a millisecond; a change that makes it
/// many times slower stops the release.
#[test]
fn promail_peso_cpu_draw_gate() {
    use promail_desenho_cpu::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
    let ctx = egui::Context::default();
    let mut a = big_modern();
    let size = windows::layout::SIZE.with(std::cell::Cell::get);
    let (w, h) = (size.x as usize, size.y as usize);
    let mut buf = vec![[0u8; 4]; w * h];
    let mut sw = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
    let mut t = 1.0;
    let mut draw = |a: &mut MailApp, t: f64, events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(t),
            events,
            focused: true,
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| a.ui(ui));
        let p = ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
        let s0 = std::time::Instant::now();
        sw.render(&mut BufferMutRef::new(&mut buf, w, h), &p, &out.textures_delta, out.pixels_per_point);
        let took = s0.elapsed();
        let mut delta = out.textures_delta;
        delta.clear();
        took
    };
    for _ in 0..5 {
        draw(&mut a, t, vec![]);
        t += 0.1;
    }
    a.run("mail.new", json!({}));
    draw(&mut a, t, vec![]);
    t += 0.1;
    let id = crate::rich_edit::body_id(a.session.compose.as_ref().unwrap());
    ctx.memory_mut(|m| m.request_focus(id));
    draw(&mut a, t, vec![]);
    t += 0.1;
    let mut typing = Vec::new();
    for c in "Bom dia a todos.".chars() {
        typing.push(draw(&mut a, t, vec![Event::Text(c.to_string())]));
        t += 0.12;
    }
    let p50 = pct(&typing, 50);
    eprintln!("CI CPU draw while typing: p50 {p50:?} max {:?}", typing.iter().max());
    // An unoptimised build (the release's test step) is some ten times slower.
    let limit = std::time::Duration::from_millis(if cfg!(debug_assertions) { 120 } else { 25 });
    assert!(p50 < limit, "typing drawn by the processor took {p50:?} a character");
}
