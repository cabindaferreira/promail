//! Engine tests: Promail's chat. Nothing is asked of the chat service until the Chat module is
//! opened; what it says is kept for the window; commands become its work; chat messages stay out
//! of the mail views (and the Inbox's count, and new mail's notifications) while chat is on.

use mailcraft_model::chat::{ChatAccountState, ChatEntry, ChatInfo, ChatMessage, ChatSaid, ChatWork};

use super::*;

fn chat_jobs(s: &mut Session) -> Vec<ChatWork> {
    s.take_jobs().into_iter().filter_map(|j| if let Job::Chat { work } = j { Some(work) } else { None }).collect()
}

fn said(s: &mut Session, said: ChatSaid) {
    s.apply(Event::Chat { said });
}

fn entry(id: u32, name: &str, unread: u32) -> ChatEntry {
    ChatEntry { id, name: name.into(), unread, summary: "Olá".into(), time: NOW, ..Default::default() }
}

#[test]
fn chat_starts_only_once_it_is_opened() {
    let mut s = sample_session("chat-lazy");
    assert!(s.prefs.chat, "on by default");
    s.chat_tick();
    assert!(chat_jobs(&mut s).is_empty(), "never used: nothing at start");
    s.run("view.chat", &json!({})).unwrap();
    assert_eq!(s.module, crate::Module::Chat);
    let jobs = chat_jobs(&mut s);
    assert!(matches!(&jobs[..], [ChatWork::Start { accounts }] if accounts.iter().any(|a| a.id == "sample")), "{jobs:?}");
    assert!(s.prefs.chat_used && s.chat.started);
    // Used once: the next run starts it with Promail.
    let mut next = sample_session("chat-lazy-2");
    next.prefs.chat_used = true;
    next.chat_tick();
    assert!(matches!(&chat_jobs(&mut next)[..], [ChatWork::Start { .. }]));
    next.chat_tick();
    assert!(chat_jobs(&mut next).is_empty(), "once");
    // The module by its name too.
    s.run("view.module", &json!({"name": "mail"})).unwrap();
    s.run("view.module", &json!({"name": "chat"})).unwrap();
    assert_eq!(s.module, crate::Module::Chat);
}

#[test]
fn what_the_service_says_is_kept_and_commands_become_its_work() {
    let mut s = sample_session("chat-said");
    s.run("view.chat", &json!({})).unwrap();
    chat_jobs(&mut s);
    said(&mut s, ChatSaid::Account { account: "sample".into(), state: ChatAccountState::Configuring { progress: 300 } });
    said(&mut s, ChatSaid::Account { account: "sample".into(), state: ChatAccountState::Ready });
    said(&mut s, ChatSaid::Chats { account: "sample".into(), chats: vec![entry(10, "Ana", 2), entry(11, "Equipa", 3), ChatEntry { muted: true, ..entry(12, "Ruído", 9) }] });
    assert_eq!(s.chat_account().as_deref(), Some("sample"));
    assert_eq!(s.chat_unread(), 5, "muted chats aren't counted");
    // Opened: read at once as far as the list knows, and asked of the service.
    s.run("chat.open", &json!({"chat": 10})).unwrap();
    assert_eq!(s.chat_unread(), 3);
    let jobs = chat_jobs(&mut s);
    assert!(jobs.contains(&ChatWork::Open { account: "sample".into(), chat: 10 }), "{jobs:?}");
    let messages = vec![ChatMessage { id: 1, text: "Olá".into(), from_name: "Ana".into(), ..Default::default() }];
    said(&mut s, ChatSaid::Messages { account: "sample".into(), chat: 10, info: ChatInfo { id: 10, name: "Ana".into(), ..Default::default() }, messages: messages.clone() });
    assert_eq!(s.chat.messages, messages);
    // Another chat's messages, come late, aren't shown.
    said(&mut s, ChatSaid::Messages { account: "sample".into(), chat: 11, info: ChatInfo::default(), messages: vec![] });
    assert_eq!(s.chat.messages, messages);
    // The open chat's count stays at none as the list comes again.
    said(&mut s, ChatSaid::Chats { account: "sample".into(), chats: vec![entry(10, "Ana", 1), entry(11, "Equipa", 3)] });
    assert_eq!(s.chat_unread(), 3);

    s.run("chat.send", &json!({"text": "Bom dia  "})).unwrap();
    assert_eq!(chat_jobs(&mut s), vec![ChatWork::Send { account: "sample".into(), chat: 10, text: "Bom dia".into() }]);
    assert!(s.run("chat.send", &json!({"text": "   "})).is_err());
    s.run("chat.new", &json!({"address": " ana@example.org ", "name": "Ana"})).unwrap();
    assert_eq!(chat_jobs(&mut s), vec![ChatWork::NewChat { account: "sample".into(), address: "ana@example.org".into(), name: "Ana".into() }]);
    assert!(s.run("chat.new", &json!({"address": "not an address"})).is_err());
    s.run("chat.newGroup", &json!({"name": "Equipa", "members": "ana@example.org; rui@example.org"})).unwrap();
    assert_eq!(
        chat_jobs(&mut s),
        vec![ChatWork::NewGroup { account: "sample".into(), name: "Equipa".into(), members: vec!["ana@example.org".into(), "rui@example.org".into()] }]
    );
    s.run("chat.invite", &json!({})).unwrap();
    assert_eq!(chat_jobs(&mut s), vec![ChatWork::Invite { account: "sample".into(), chat: None }]);
    said(&mut s, ChatSaid::Invite { account: "sample".into(), chat: None, link: "https://i.delta.chat/#X".into() });
    assert_eq!(s.chat.invite.as_ref().map(|i| i.2.as_str()), Some("https://i.delta.chat/#X"));
    assert!(s.run("chat.join", &json!({"link": "https://evil.example/#x"})).is_err());
    s.run("chat.join", &json!({"link": "https://i.delta.chat/#ABC"})).unwrap();
    assert!(matches!(&chat_jobs(&mut s)[..], [ChatWork::Join { .. }]));
    // A chat made elsewhere (joined, a new one): shown.
    said(&mut s, ChatSaid::Opened { account: "sample".into(), chat: 11 });
    assert_eq!(s.chat.open, Some(("sample".into(), 11)));
    said(&mut s, ChatSaid::Failed { account: "sample".into(), error: "nope".into() });
    assert_eq!(s.chat.error.as_deref(), Some("nope"));

    // Leaving the module: no longer marked seen as they come.
    s.run("view.mail", &json!({})).unwrap();
    assert!(chat_jobs(&mut s).contains(&ChatWork::Close));
    // A message from the open chat while away is announced; one on screen isn't.
    said(&mut s, ChatSaid::Incoming { account: "sample".into(), chat: 11, from: "Ana".into(), text: "Estás?".into() });
    assert_eq!(s.take_chat_news(), vec![("Ana".to_string(), "Estás?".to_string())]);
    s.run("view.chat", &json!({})).unwrap();
    said(&mut s, ChatSaid::Incoming { account: "sample".into(), chat: 11, from: "Ana".into(), text: "?".into() });
    assert!(s.take_chat_news().is_empty());

    // Turned off: stopped, forgotten; commands refused.
    s.run("chat.enabled", &json!({"on": false})).unwrap();
    assert!(chat_jobs(&mut s).contains(&ChatWork::Stop));
    assert!(s.chat.chats.is_empty() && s.chat_unread() == 0);
    assert!(s.run("chat.send", &json!({"text": "x", "chat": 1})).is_err());
    said(&mut s, ChatSaid::Chats { account: "sample".into(), chats: vec![entry(1, "x", 4)] });
    assert_eq!(s.chat_unread(), 0, "late words after it's off are dropped");
}

#[test]
fn a_missing_program_is_kept_and_tried_again() {
    let mut s = sample_session("chat-missing");
    s.run("view.chat", &json!({})).unwrap();
    chat_jobs(&mut s);
    said(&mut s, ChatSaid::Missing { why: "deltachat-rpc-server isn't installed beside Promail".into() });
    assert!(s.chat.missing.is_some() && !s.chat.started);
    s.run("view.mail", &json!({})).unwrap();
    s.run("view.chat", &json!({})).unwrap();
    assert!(matches!(&chat_jobs(&mut s)[..], [ChatWork::Start { .. }, ..]));
}

/// A message with a `Chat-Version` header (Delta Chat's) is in Chat, not with the mail, while
/// chat is on: not listed, not counted in the Inbox, not announced as mail.
#[test]
fn chat_messages_stay_out_of_the_mail() {
    let mut s = sample_session("chat-hidden");
    s.run("folder.open", &json!({"account": "sample", "folder": "INBOX"})).unwrap();
    let raw = b"Chat-Version: 1.0\r\nFrom: Ana <ana@example.org>\r\nTo: riley@studio.example\r\nSubject: Message from Ana\r\nMessage-ID: <chat1@example.org>\r\nDate: Tue, 1 Dec 2026 10:00:00 +0000\r\n\r\nOla!\r\n";
    let key = mailcraft_model::MessageKey { uid: 9500, ..next_key(&s, "sample", "INBOX") };
    let key = file_whole(&mut s, key, raw);
    s.refresh_list();
    assert!(s.list.iter().all(|m| m.key != key), "chat messages aren't listed");
    // The Inbox's count leaves it out.
    let unread_before = s.folder("sample", "INBOX").map(|f| f.unread).unwrap();
    let mut folders = s.account("sample").unwrap().folders.clone();
    for f in &mut folders {
        if f.role == FolderRole::Inbox {
            f.unread = unread_before + 1;
        }
    }
    s.apply(Event::Folders { account: "sample".into(), folders: folders.clone() });
    assert_eq!(s.folder("sample", "INBOX").map(|f| f.unread), Some(unread_before), "the chat message isn't counted");
    // Chat off: shown as mail.
    s.run("chat.enabled", &json!({"on": false})).unwrap();
    assert!(s.list.iter().any(|m| m.key == key && m.chat), "listed again with chat off");
}
