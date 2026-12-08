//! UI tests: Promail's Chat module draws in each of its states (no chat program here: what the
//! service would say is said to the session), and its buttons become chat commands.

use mailcraft_engine::model::chat::{ChatAccountState, ChatEntry, ChatFile, ChatInfo, ChatMessage, ChatSaid, ChatState};

use super::*;

fn said(a: &mut MailApp, said: ChatSaid) {
    a.session.apply(MailEvent::Chat { said });
}

/// Chat as it is with a conversation going: a request, a group, messages each way and a file.
pub(crate) fn chat_tour(a: &mut MailApp, ctx: &egui::Context) {
    a.run("view.module", json!({"name": "chat"}));
    frame(ctx, a, vec![]);
    let account = a.session.chat_account().unwrap_or_default();
    // Signing in, then a failure, then the program missing.
    said(a, ChatSaid::Account { account: account.clone(), state: ChatAccountState::Configuring { progress: 400 } });
    frame(ctx, a, vec![]);
    said(a, ChatSaid::Account { account: account.clone(), state: ChatAccountState::Failed { error: "wrong password".into() } });
    frame(ctx, a, vec![]);
    said(a, ChatSaid::Missing { why: "not found".into() });
    frame(ctx, a, vec![]);
    a.run("chat.start", json!({}));
    said(a, ChatSaid::Account { account: account.clone(), state: ChatAccountState::Ready });
    frame(ctx, a, vec![]);
    let chats = vec![
        ChatEntry { id: 10, name: "Ana Costa".into(), address: "ana@example.org".into(), summary: "Olá!".into(), time: NOW - 60, unread: 2, ..Default::default() },
        ChatEntry { id: 11, name: "Equipa".into(), group: true, prefix: "Rui".into(), summary: "Amanhã".into(), time: NOW - 90_000, pinned: true, ..Default::default() },
        ChatEntry { id: 12, name: "Desconhecido".into(), address: "x@example.net".into(), request: true, time: NOW - 5, unread: 1, ..Default::default() },
    ];
    said(a, ChatSaid::Chats { account: account.clone(), chats });
    frame(ctx, a, vec![]);
    a.run("chat.open", json!({"chat": 11}));
    let info = ChatInfo { id: 11, name: "Equipa".into(), group: true, encrypted: true, can_send: true, ..Default::default() };
    let messages = vec![
        ChatMessage { id: 1, text: "Bom dia".into(), from_name: "Rui".into(), from_address: "rui@example.org".into(), time: NOW - 90_000, ..Default::default() },
        ChatMessage { id: 2, text: "Membro adicionado".into(), info: true, time: NOW - 80_000, ..Default::default() },
        ChatMessage { id: 3, text: "Aqui está".into(), outgoing: true, time: NOW - 100, state: ChatState::Read, ..Default::default() },
        ChatMessage {
            id: 4,
            outgoing: true,
            time: NOW - 50,
            state: ChatState::Failed,
            error: Some("refused".into()),
            file: Some(ChatFile { name: "relatório.pdf".into(), path: "/nowhere/relatório.pdf".into(), bytes: 120_000, ..Default::default() }),
            ..Default::default()
        },
        ChatMessage { id: 5, text: "A enviar".into(), outgoing: true, time: NOW - 10, state: ChatState::Pending, ..Default::default() },
    ];
    said(a, ChatSaid::Messages { account: account.clone(), chat: 11, info: info.clone(), messages });
    frame(ctx, a, vec![]);
    frame(ctx, a, vec![]);
    // A contact request open.
    a.run("chat.open", json!({"chat": 12}));
    said(a, ChatSaid::Messages { account: account.clone(), chat: 12, info: ChatInfo { id: 12, name: "Desconhecido".into(), request: true, ..Default::default() }, messages: vec![] });
    frame(ctx, a, vec![]);
    // The cards: a new chat (one person, a group), the invitation link.
    a.ui.chat.panel = Some(crate::promail_chat::Panel::New);
    frame(ctx, a, vec![]);
    a.ui.chat.query = "ana".into();
    frame(ctx, a, vec![]);
    a.ui.chat.query.clear();
    a.ui.chat.panel = Some(crate::promail_chat::Panel::Invite);
    frame(ctx, a, vec![]);
    said(a, ChatSaid::Invite { account: account.clone(), chat: None, link: "https://i.delta.chat/#ABC".into() });
    frame(ctx, a, vec![]);
    a.ui.chat.panel = None;
    // Turned off.
    a.run("chat.enabled", json!({"on": false}));
    frame(ctx, a, vec![]);
    a.run("chat.enabled", json!({"on": true}));
    a.run("view.module", json!({"name": "mail"}));
    frame(ctx, a, vec![]);
}

#[test]
fn chat_draws_with_no_chat_program() {
    let ctx = egui::Context::default();
    let (mut a, _dir) = app("chat-draws");
    a.run("view.module", json!({"name": "chat"}));
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    assert_eq!(a.session.module, mailcraft_engine::Module::Chat);
    chat_tour(&mut a, &ctx);
}

#[test]
fn chat_draws_in_promails_own_layout_too() {
    let ctx = egui::Context::default();
    let (mut a, _dir) = app("chat-modern");
    a.session.prefs.classic_layout = false;
    a.session.prefs.plain_top_bar = true;
    chat_tour(&mut a, &ctx);
}

/// The window over the sample mailbox, its jobs kept for the test to look at.
fn app_with_jobs(name: &str) -> (MailApp, Jobs) {
    let store = scratch_store(Store::open(scratch(name)).unwrap());
    sample::seed_if_empty(&store, NOW).unwrap();
    let mut s = Session::open(Some(store), Clock::new(NOW, 0));
    s.prefs.classic_layout = true;
    s.prefs.plain_top_bar = false;
    let jobs = Jobs::default();
    (MailApp::new(s, Box::new(jobs.clone()), Box::new(NullServices(NOW))), jobs)
}

fn chat_work(jobs: &Jobs) -> Vec<mailcraft_engine::model::chat::ChatWork> {
    jobs.take()
        .into_iter()
        .filter_map(|j| match j {
            mailcraft_engine::model::Job::Chat { work } => Some(work),
            _ => None,
        })
        .collect()
}

#[test]
fn what_is_written_is_sent_with_enter() {
    use mailcraft_engine::model::chat::ChatWork;
    let ctx = egui::Context::default();
    let (mut a, jobs) = app_with_jobs("chat-send");
    // (The first frame loads the fonts, drawing nothing.)
    frame(&ctx, &mut a, vec![]);
    a.run("view.module", json!({"name": "chat"}));
    frame(&ctx, &mut a, vec![]);
    let account = a.session.chat_account().unwrap();
    assert!(chat_work(&jobs).iter().any(|w| matches!(w, ChatWork::Start { .. })), "opening Chat starts it");
    said(&mut a, ChatSaid::Account { account: account.clone(), state: ChatAccountState::Ready });
    said(&mut a, ChatSaid::Chats { account: account.clone(), chats: vec![ChatEntry { id: 10, name: "Ana".into(), ..Default::default() }] });
    a.run("chat.open", json!({"chat": 10}));
    said(&mut a, ChatSaid::Messages { account: account.clone(), chat: 10, info: ChatInfo { id: 10, name: "Ana".into(), can_send: true, ..Default::default() }, messages: vec![] });
    frame(&ctx, &mut a, vec![]);
    chat_work(&jobs);
    let id = egui::Id::unique("chat-composer").with((account.as_str(), 10u32));
    ctx.memory_mut(|m| m.request_focus(id));
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![egui::Event::Text("Olá Ana".into())]);
    let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    frame(&ctx, &mut a, vec![enter]);
    frame(&ctx, &mut a, vec![]);
    let sent: Vec<_> = chat_work(&jobs)
        .into_iter()
        .filter_map(|w| match w {
            ChatWork::Send { chat, text, .. } => Some((chat, text)),
            _ => None,
        })
        .collect();
    assert_eq!(sent, vec![(10, "Olá Ana".to_string())]);
}

#[test]
fn the_chat_button_shows_only_while_chat_is_on() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let (mut a, _dir) = app("chat-button");
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, "Chat");
    assert_eq!(a.session.module, mailcraft_engine::Module::Chat);
    a.run("view.module", json!({"name": "mail"}));
    a.run("chat.enabled", json!({"on": false}));
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    let size = windows::layout::SIZE.with(std::cell::Cell::get);
    let all = named(&ctx, &mut a, size);
    assert!(!all.iter().any(|n| n.label.as_deref() == Some("Chat")), "no Chat button while it's off");
}
