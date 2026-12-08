//! The chat service against a fake `deltachat-rpc-server`: a peer over pipes that answers the
//! JSON-RPC calls with what the real one sends (the shapes of deltachat-jsonrpc 2.x), and holds
//! `get_next_event` until it has an event to give.

use std::collections::{BTreeSet, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mailcraft_model::chat::{ChatAccountState, ChatSaid, ChatState, ChatWork};
use mailcraft_model::{AccountConfig, Security, ServerConfig};
use serde_json::{Value, json};

use super::*;
use crate::worker::MemoryCredentials;

#[derive(Default)]
struct Peer {
    profiles: Vec<u32>,
    configured: BTreeSet<u32>,
    /// Every call, its method and its params.
    calls: Vec<(String, Value)>,
    /// Events not given yet, and the `get_next_event` calls waiting for one.
    events: VecDeque<Value>,
    waiting: VecDeque<u64>,
    out: Option<std::io::PipeWriter>,
    /// The program has "crashed": no answers any more.
    dead: bool,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Peer>>);

fn answer(out: &mut Option<std::io::PipeWriter>, id: u64, reply: Result<Value, String>) {
    let line = match reply {
        Ok(v) => json!({"jsonrpc": "2.0", "id": id, "result": v}),
        Err(e) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -1, "message": e}}),
    };
    if let Some(o) = out.as_mut() {
        let _ = o.write_all(format!("{line}\n").as_bytes());
        let _ = o.flush();
    }
}

fn message(id: u32, from: u32, text: &str, state: u32) -> Value {
    let sender = if from == 1 {
        json!({"id": 1, "address": "me@example.org", "displayName": "Me", "color": "#aa0000"})
    } else {
        json!({"id": 20, "address": "ana@example.org", "displayName": "Ana", "color": "#00aa00"})
    };
    json!({"kind": "Message", "id": id, "chatId": 10, "fromId": from, "text": text, "state": state, "timestamp": 1_800_000_000 + i64::from(id),
           "isInfo": false, "showPadlock": false, "viewType": "Text", "sender": sender, "file": null})
}

impl Fake {
    fn lock(&self) -> std::sync::MutexGuard<'_, Peer> {
        self.0.lock().unwrap()
    }

    fn emit(&self, profile: u32, event: Value) {
        let mut p = self.lock();
        let ev = json!({"contextId": profile, "event": event});
        match p.waiting.pop_front() {
            Some(id) => answer(&mut p.out, id, Ok(ev)),
            None => p.events.push_back(ev),
        }
    }

    fn calls(&self, method: &str) -> Vec<Value> {
        self.lock().calls.iter().filter(|(m, _)| m == method).map(|(_, p)| p.clone()).collect()
    }

    fn crash(&self) {
        let mut p = self.lock();
        p.dead = true;
        p.out = None;
    }

    fn handle(&self, method: &str, params: &Value, id: u64) {
        let mut p = self.lock();
        if p.dead {
            return;
        }
        p.calls.push((method.to_string(), params.clone()));
        let reply: Result<Value, String> = match method {
            "get_next_event" => match p.events.pop_front() {
                Some(ev) => Ok(ev),
                None => {
                    p.waiting.push_back(id);
                    return;
                }
            },
            "get_all_account_ids" => Ok(json!(p.profiles)),
            "add_account" => {
                let n = p.profiles.len() as u32 + 1;
                p.profiles.push(n);
                Ok(json!(n))
            }
            "batch_set_config" | "start_io" | "markseen_msgs" | "marknoticed_chat" | "stop_io_for_all_accounts" | "accept_chat" | "add_contact_to_chat" => {
                Ok(Value::Null)
            }
            "is_configured" => Ok(json!(p.configured.contains(&(params[0].as_u64().unwrap() as u32)))),
            "add_or_update_transport" => {
                if params[1]["password"] == "wrong" {
                    Err("Cannot login as \"me@example.org\". Please check if the email address and the password are correct.".into())
                } else {
                    p.configured.insert(params[0].as_u64().unwrap() as u32);
                    let ev = json!({"contextId": params[0], "event": {"kind": "ConfigureProgress", "progress": 500, "comment": null}});
                    match p.waiting.pop_front() {
                        Some(w) => answer(&mut p.out, w, Ok(ev)),
                        None => p.events.push_back(ev),
                    }
                    Ok(Value::Null)
                }
            }
            "get_chatlist_entries" => Ok(json!([10, 6])),
            "get_chatlist_items_by_entries" => Ok(json!({
                "10": {"kind": "ChatListItem", "id": 10, "name": "Ana", "avatarPath": null, "color": "#00aa00", "chatType": "Single",
                       "lastUpdated": 1_800_000_101_000i64, "summaryText1": "", "summaryText2": "Olá!", "summaryStatus": 0, "isEncrypted": false,
                       "isGroup": false, "freshMessageCounter": 2, "isSelfTalk": false, "isDeviceTalk": false, "isSendingLocation": false,
                       "isSelfInGroup": true, "isArchived": false, "isPinned": true, "isMuted": false, "isContactRequest": false,
                       "dmChatContact": 20, "freshness": "Normal", "lastMessageType": "Text", "lastMessageId": 100},
                "6": {"kind": "ArchiveLink", "freshMessageCounter": 0}
            })),
            "get_contacts_by_ids" => Ok(json!({"20": {"id": 20, "address": "ana@example.org", "displayName": "Ana", "isKeyContact": false}})),
            "lookup_contact_id_by_addr" => Ok(Value::Null),
            "create_contact" => Ok(json!(20)),
            "create_chat_by_contact_id" => Ok(json!(10)),
            "create_group_chat_unencrypted" => Ok(json!(15)),
            "get_full_chat_by_id" => Ok(json!({"id": 10, "name": "Ana", "chatType": "Single", "isEncrypted": false, "canSend": true, "color": "#00aa00",
                "contacts": [{"id": 20, "address": "ana@example.org", "displayName": "Ana"}], "isContactRequest": false})),
            "get_message_ids" => Ok(json!([100, 101])),
            "get_messages" => {
                let all = json!({"100": message(100, 20, "Olá!", 10), "101": message(101, 1, "Bom dia", 26), "300": message(300, 20, "Estás aí?", 10)});
                let mut got = serde_json::Map::new();
                for id in params[1].as_array().unwrap() {
                    let k = id.to_string();
                    got.insert(k.clone(), all[&k].clone());
                }
                Ok(Value::Object(got))
            }
            "misc_send_text_message" => Ok(json!(102)),
            "misc_send_msg" => Ok(json!([103, message(103, 1, "", 20)])),
            "get_chat_securejoin_qr_code" => Ok(json!("https://i.delta.chat/#ABC&a=me%40example.org")),
            _ => Err(format!("unknown method {method}")),
        };
        answer(&mut p.out, id, reply);
    }
}

impl Launch for Fake {
    fn launch(&self, _accounts: &Path) -> Result<Launched, String> {
        let (req_r, req_w) = std::io::pipe().map_err(|e| e.to_string())?;
        let (ans_r, ans_w) = std::io::pipe().map_err(|e| e.to_string())?;
        self.lock().out = Some(ans_w);
        let me = self.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(req_r).lines() {
                let Ok(line) = line else { break };
                let v: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(v["jsonrpc"], "2.0");
                assert!(v["params"].is_array(), "positional params: {v}");
                me.handle(v["method"].as_str().unwrap(), &v["params"], v["id"].as_u64().unwrap());
            }
        });
        Ok(Launched { input: Box::new(ans_r), output: Box::new(req_w), child: None })
    }
}

fn account(id: &str) -> AccountConfig {
    AccountConfig {
        id: id.into(),
        name: "Me Myself".into(),
        email: "me@example.org".into(),
        username: "me@example.org".into(),
        imap: ServerConfig { host: "mail.example.org".into(), port: 993, security: Security::Tls },
        smtp: ServerConfig { host: "mail.example.org".into(), port: 587, security: Security::StartTls },
        ..Default::default()
    }
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("promail-chat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// The service with the fake behind it, and what it says.
fn service(name: &str, fake: &Fake, password: &str) -> (Chat, mpsc::Receiver<ChatSaid>, PathBuf) {
    let creds = Arc::new(MemoryCredentials::default());
    creds.set(&account("a1"), password).unwrap();
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let emit: Emit = Arc::new(move |said| {
        let _ = tx.lock().unwrap().send(said);
    });
    let dir = scratch(name);
    (Chat::new(dir.clone(), creds, Box::new(fake.clone()), emit), rx, dir)
}

/// The next thing said that `pick` takes, within a few seconds.
fn next<T>(rx: &mpsc::Receiver<ChatSaid>, what: &str, pick: impl Fn(&ChatSaid) -> Option<T>) -> T {
    let end = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let left = end.saturating_duration_since(std::time::Instant::now());
        match rx.recv_timeout(left) {
            Ok(s) => {
                if let Some(t) = pick(&s) {
                    return t;
                }
            }
            Err(_) => panic!("waited for {what}"),
        }
    }
}

#[test]
fn answers_go_to_their_calls_whatever_their_order() {
    let (req_r, req_w) = std::io::pipe().unwrap();
    let (ans_r, mut ans_w) = std::io::pipe().unwrap();
    let rpc = Rpc::start(ans_r, req_w).unwrap();
    // The peer reads two calls, then answers the second first, then an error, then a
    // notification of its own (ignored).
    let peer = std::thread::spawn(move || {
        let mut lines = BufReader::new(req_r).lines();
        let a: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        let b: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        writeln!(ans_w, "{}", json!({"jsonrpc": "2.0", "method": "event", "params": []})).unwrap();
        writeln!(ans_w, "not json").unwrap();
        for (v, n) in [(&b, 2), (&a, 1)] {
            writeln!(ans_w, "{}", json!({"jsonrpc": "2.0", "id": v["id"], "result": {"echo": v["params"][0], "n": n}})).unwrap();
        }
        let c: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        assert_eq!(c["method"], "fails");
        writeln!(ans_w, "{}", json!({"jsonrpc": "2.0", "id": c["id"], "error": {"code": -32601, "message": "no such method"}})).unwrap();
        // Then it ends.
        drop(ans_w);
    });
    let r2 = rpc.clone();
    let first = std::thread::spawn(move || r2.call("echo", json!(["first"])));
    // The first call is surely out before the second.
    std::thread::sleep(Duration::from_millis(100));
    let second = rpc.call("echo", json!(["second"])).unwrap();
    assert_eq!(second, json!({"echo": "second", "n": 2}));
    assert_eq!(first.join().unwrap().unwrap(), json!({"echo": "first", "n": 1}));
    assert_eq!(rpc.call("fails", json!([])), Err(RpcError::Server { code: -32601, message: "no such method".into() }));
    // The peer has ended: calls are told so, at once.
    peer.join().unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !rpc.closed() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rpc.call("echo", json!([])), Err(RpcError::Closed));
}

#[test]
fn a_call_without_an_answer_times_out() {
    let (_req_r, req_w) = std::io::pipe().unwrap();
    let (ans_r, _ans_w) = std::io::pipe().unwrap();
    let rpc = Rpc::start(ans_r, req_w).unwrap();
    assert_eq!(rpc.call_for("slow", json!([]), Some(Duration::from_millis(50))), Err(RpcError::Timeout));
}

#[test]
fn an_account_signs_in_with_its_own_servers() {
    let mut acc = account("a1");
    acc.smtp_username = Some("smtp-user".into());
    let p = dc::login_param(&acc, "secret", Some("smtp-secret"));
    assert_eq!(
        p,
        json!({
            "addr": "me@example.org", "password": "secret",
            "imapServer": "mail.example.org", "imapPort": 993, "imapSecurity": "ssl", "imapUser": "me@example.org",
            "smtpServer": "mail.example.org", "smtpPort": 587, "smtpSecurity": "starttls", "smtpUser": "smtp-user",
            "smtpPassword": "smtp-secret", "certificateChecks": "automatic",
        })
    );
    // No user name of its own: the address; SMTP signs in as IMAP does, with its password.
    let mut plain = account("a2");
    plain.username = String::new();
    plain.imap.security = Security::None;
    let p = dc::login_param(&plain, "pw", Some("ignored"));
    assert_eq!((p["imapUser"].as_str(), p["smtpUser"].as_str(), p["imapSecurity"].as_str()), (Some("me@example.org"), Some("me@example.org"), Some("plain")));
    assert!(p.get("smtpPassword").is_none());
    assert_eq!(dc::profile_config(&acc), json!({"displayname": "Me Myself", "bcc_self": "1", "force_encryption": "0"}));
    // Only IMAP accounts signed in with a password chat.
    assert_eq!(dc::unsupported(&acc), None);
    for other in [
        AccountConfig { oauth: Some("google".into()), ..account("o") },
        AccountConfig { ews: Some("https://x/EWS/Exchange.asmx".into()), ..account("e") },
        AccountConfig { jmap: Some("https://x/jmap".into()), ..account("j") },
        AccountConfig { pop: Some(ServerConfig::default()), ..account("p") },
        AccountConfig { imap: ServerConfig::default(), ..account("c") },
    ] {
        assert!(dc::unsupported(&other).is_some(), "{other:?}");
    }
}

#[test]
fn chats_are_read_in_delta_chats_shapes() {
    let item = json!({"kind": "ChatListItem", "id": 12, "name": "Equipa", "isGroup": true, "freshMessageCounter": 3, "lastUpdated": 1_800_000_000_500i64,
                      "summaryText1": "Ana", "summaryText2": "Reunião às 10h", "isContactRequest": true, "color": "#123456", "somethingNew": [1]});
    let e = dc::chat_entry(&item).unwrap();
    assert_eq!((e.id, e.name.as_str(), e.group, e.unread, e.time, e.request), (12, "Equipa", true, 3, 1_800_000_000, true));
    assert_eq!((e.prefix.as_str(), e.summary.as_str()), ("Ana", "Reunião às 10h"));
    assert!(dc::chat_entry(&json!({"kind": "ArchiveLink", "freshMessageCounter": 1})).is_none());
    assert!(dc::chat_entry(&json!({"kind": "Error", "id": 3, "error": "x"})).is_none());
    // A group by its type, named or numbered (before 2.x); the user isn't a member listed.
    let full = json!({"id": 12, "name": "Equipa", "chatType": "Group", "contacts": [{"id": 1, "address": "me@x"}, {"id": 30, "address": "rui@x", "displayName": "Rui"}]});
    let info = dc::chat_info(&full);
    assert!(info.group && info.can_send);
    assert_eq!(info.members.len(), 1);
    assert!(dc::chat_info(&json!({"chatType": 120})).group);
    assert!(!dc::chat_info(&json!({"chatType": 100})).group);
    // A file, a picture.
    let mut m = message(7, 20, "", 10);
    m["file"] = json!("/data/chat/accounts/x/blobs/foto.jpg");
    m["fileName"] = json!("foto.jpg");
    m["fileBytes"] = json!(2048);
    m["viewType"] = json!("Image");
    let m = dc::message(&m).unwrap();
    let f = m.file.unwrap();
    assert_eq!((f.name.as_str(), f.bytes, f.image, m.outgoing, m.state), ("foto.jpg", 2048, true, false, ChatState::In));
    assert!(dc::message(&json!({"kind": "LoadingError", "error": "gone"})).is_none());
}

#[test]
fn the_service_signs_in_lists_opens_sends_and_follows_events() {
    let fake = Fake::default();
    let (mut chat, rx, dir) = service("flow", &fake, "secret");
    let oauth = AccountConfig { oauth: Some("google".into()), ..account("g1") };
    chat.submit(ChatWork::Start { accounts: vec![account("a1"), oauth] });
    let why = next(&rx, "the OAuth account refused", |s| match s {
        ChatSaid::Account { account, state: ChatAccountState::Unsupported { why } } if account == "g1" => Some(why.clone()),
        _ => None,
    });
    assert!(why.contains("password"), "{why}");
    // (Its progress as Delta Chat tells it may come before or not at all, signing in being so quick.)
    next(&rx, "ready", |s| matches!(s, ChatSaid::Account { state: ChatAccountState::Ready, .. }).then_some(()));
    // Signed in with the account's own servers and password, named as the account.
    let t = fake.calls("add_or_update_transport");
    assert_eq!(t.len(), 1);
    assert_eq!((t[0][1]["imapServer"].as_str(), t[0][1]["password"].as_str()), (Some("mail.example.org"), Some("secret")));
    assert_eq!(fake.calls("batch_set_config")[0][1]["displayname"], "Me Myself");
    assert_eq!(fake.calls("start_io"), vec![json!([1])]);
    // Its chats: the archive's link left out, the other person's address found.
    let chats = next(&rx, "the chats", |s| if let ChatSaid::Chats { chats, .. } = s { Some(chats.clone()) } else { None });
    assert_eq!(chats.len(), 1);
    assert_eq!((chats[0].name.as_str(), chats[0].unread, chats[0].address.as_str(), chats[0].pinned), ("Ana", 2, "ana@example.org", true));
    // The profile is kept for the next run.
    let kept = std::fs::read_to_string(dir.join("profiles.json")).unwrap();
    assert!(kept.contains("me@example.org"), "{kept}");

    // Opened: its messages, the ones come marked seen.
    chat.submit(ChatWork::Open { account: "a1".into(), chat: 10 });
    let (info, messages) =
        next(&rx, "the messages", |s| if let ChatSaid::Messages { info, messages, .. } = s { Some((info.clone(), messages.clone())) } else { None });
    assert_eq!((info.name.as_str(), info.address.as_str(), info.group), ("Ana", "ana@example.org", false));
    assert_eq!(messages.len(), 2);
    assert!(!messages[0].outgoing && messages[0].from_name == "Ana" && messages[0].text == "Olá!");
    assert!(messages[1].outgoing && messages[1].state == ChatState::Delivered);
    assert_eq!(fake.calls("markseen_msgs"), vec![json!([1, [100]])]);
    assert_eq!(fake.calls("marknoticed_chat"), vec![json!([1, 10])]);

    // Sent; the change Delta Chat announces reads the open chat again.
    chat.submit(ChatWork::Send { account: "a1".into(), chat: 10, text: "Até já".into() });
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while fake.calls("misc_send_text_message").is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fake.calls("misc_send_text_message"), vec![json!([1, 10, "Até já"])]);
    let before = fake.calls("get_message_ids").len();
    fake.emit(1, json!({"kind": "MsgsChanged", "chatId": 10, "msgId": 102}));
    next(&rx, "the messages again", |s| matches!(s, ChatSaid::Messages { .. }).then_some(()));
    assert!(fake.calls("get_message_ids").len() > before);

    // A message in another chat: announced.
    fake.emit(1, json!({"kind": "IncomingMsg", "chatId": 12, "msgId": 300}));
    let (from, text) =
        next(&rx, "the notification", |s| if let ChatSaid::Incoming { from, text, chat: 12, .. } = s { Some((from.clone(), text.clone())) } else { None });
    assert_eq!((from.as_str(), text.as_str()), ("Ana", "Estás aí?"));

    // An invitation link.
    chat.submit(ChatWork::Invite { account: "a1".into(), chat: None });
    let link = next(&rx, "the link", |s| if let ChatSaid::Invite { link, .. } = s { Some(link.clone()) } else { None });
    assert!(link.starts_with("https://i.delta.chat/"));

    // A group with someone Delta Chat knows by address only: a classic email group.
    chat.submit(ChatWork::NewGroup { account: "a1".into(), name: "Equipa".into(), members: vec!["ana@example.org".into()] });
    next(&rx, "the group opened", |s| matches!(s, ChatSaid::Opened { chat: 15, .. }).then_some(()));
    assert_eq!(fake.calls("create_group_chat_unencrypted"), vec![json!([1, "Equipa"])]);
    assert_eq!(fake.calls("add_contact_to_chat"), vec![json!([1, 15, 20])]);

    // Started again (accounts changed): nothing signs in twice.
    chat.submit(ChatWork::Start { accounts: vec![account("a1")] });
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while fake.calls("get_all_account_ids").len() < 2 {
        assert!(std::time::Instant::now() < end, "waited for the start again");
        std::thread::sleep(Duration::from_millis(20));
    }
    let lists = fake.calls("get_chatlist_entries").len();
    chat.submit(ChatWork::List { account: "a1".into() });
    while fake.calls("get_chatlist_entries").len() <= lists {
        assert!(std::time::Instant::now() < end, "waited for the chats again");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(fake.calls("add_or_update_transport").len(), 1);
    assert_eq!(fake.calls("add_account").len(), 1);

    // The program goes away: said, not a hang.
    fake.crash();
    let why = next(&rx, "the program gone", |s| if let ChatSaid::Missing { why } = s { Some(why.clone()) } else { None });
    assert!(why.contains("stopped"), "{why}");
    chat.stop();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_refused_password_is_said() {
    let fake = Fake::default();
    let (chat, rx, dir) = service("refused", &fake, "wrong");
    chat.submit(ChatWork::Start { accounts: vec![account("a1")] });
    let error = next(&rx, "the refusal", |s| match s {
        ChatSaid::Account { state: ChatAccountState::Failed { error }, .. } => Some(error.clone()),
        _ => None,
    });
    assert!(error.contains("password"), "{error}");
    drop(chat);
    let _ = std::fs::remove_dir_all(dir);
}

struct Absent;

impl Launch for Absent {
    fn launch(&self, _accounts: &Path) -> Result<Launched, String> {
        Err(format!("{SERVER_NAME} isn't installed beside Promail"))
    }
}

#[test]
fn no_program_is_said_not_a_crash() {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let emit: Emit = Arc::new(move |said| {
        let _ = tx.lock().unwrap().send(said);
    });
    let dir = scratch("absent");
    let chat = Chat::new(dir.clone(), Arc::new(MemoryCredentials::default()), Box::new(Absent), emit);
    chat.submit(ChatWork::Start { accounts: vec![account("a1")] });
    let why = next(&rx, "missing", |s| if let ChatSaid::Missing { why } = s { Some(why.clone()) } else { None });
    assert!(why.contains("deltachat-rpc-server"), "{why}");
    // Work for an account that never started is refused politely.
    chat.submit(ChatWork::Send { account: "a1".into(), chat: 1, text: "x".into() });
    next(&rx, "refused", |s| matches!(s, ChatSaid::Failed { .. }).then_some(()));
    drop(chat);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_program_is_found_beside_promail_or_where_the_variable_says() {
    let dir = scratch("path");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let exe = dir.join("bin").join("promail");
    assert_eq!(server_path_from(None, Some(exe.clone())), None, "not installed");
    let beside = dir.join("bin").join(SERVER_NAME);
    std::fs::write(&beside, b"").unwrap();
    assert_eq!(server_path_from(None, Some(exe.clone())), Some(beside.clone()));
    let other = dir.join("my-server");
    std::fs::write(&other, b"").unwrap();
    assert_eq!(server_path_from(Some(other.clone()), Some(exe.clone())), Some(other), "the variable first");
    assert_eq!(server_path_from(Some(dir.join("absent")), Some(exe.clone())), None, "named but not there");
    assert_eq!(server_path_from(Some(PathBuf::new()), Some(exe)), Some(beside), "an empty variable is none");
    let _ = std::fs::remove_dir_all(dir);
}
