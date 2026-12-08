//! Promail's chat: conversations over email through Delta Chat's core.
//!
//! The core is the official `deltachat-rpc-server` program (chatmail/core, MPL-2.0), installed
//! beside Promail and started only once chat is wanted. It keeps its profiles in
//! `<data>/chat/accounts` (`DC_ACCOUNTS_PATH`), one for each Promail account that chats, signed in
//! to the account's own IMAP and SMTP servers with its own password (never guessed servers), and
//! is spoken to over JSON-RPC on its standard input and output ([`rpc`]).
//!
//! [`Chat`] owns a thread of its own that does the engine's [`ChatWork`] and turns Delta Chat's
//! events into [`ChatSaid`]: a change to an account's chats reads its list again, one to the
//! open chat reads its messages again (several events in a row read once). Signing a profile in
//! to its servers runs on a thread of its own, so the rest goes on meanwhile.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use mailcraft_model::AccountConfig;
use mailcraft_model::chat::{ChatAccountState, ChatEntry, ChatSaid, ChatWork};
use serde_json::{Value, json};

use crate::worker::Credentials;

pub mod dc;
pub mod rpc;
#[cfg(test)]
mod tests;

pub use rpc::{Rpc, RpcError};

/// The program's file name, beside Promail's own.
pub const SERVER_NAME: &str = if cfg!(windows) { "deltachat-rpc-server.exe" } else { "deltachat-rpc-server" };

/// Names another program to use instead (for testing a newer core).
pub const SERVER_ENV: &str = "PROMAIL_CHAT_SERVER";

/// How long signing a profile in to its servers may take.
const CONFIGURE_WAIT: Duration = Duration::from_secs(600);

/// The newest messages of a chat shown.
const SHOWN: usize = 400;

/// Where the chat program is: [`SERVER_ENV`], else beside the running program. `None` when it
/// isn't there.
pub fn server_path() -> Option<PathBuf> {
    server_path_from(std::env::var_os(SERVER_ENV).map(PathBuf::from), std::env::current_exe().ok())
}

/// [`server_path`], given the variable's value and the running program's path.
fn server_path_from(named: Option<PathBuf>, exe: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(p) = named.filter(|p| !p.as_os_str().is_empty()) {
        return p.is_file().then_some(p);
    }
    let p = exe?.parent()?.join(SERVER_NAME);
    p.is_file().then_some(p)
}

/// The chat program, started: its answers, its requests, and the process (none for a fake).
pub struct Launched {
    pub input: Box<dyn Read + Send>,
    pub output: Box<dyn Write + Send>,
    pub child: Option<Child>,
}

/// Starts the chat program with its profiles in `accounts` (a folder it makes).
pub trait Launch: Send {
    fn launch(&self, accounts: &Path) -> Result<Launched, String>;
}

/// The real program ([`server_path`]).
pub struct Program;

impl Launch for Program {
    fn launch(&self, accounts: &Path) -> Result<Launched, String> {
        let path = server_path().ok_or_else(|| format!("{SERVER_NAME} isn't installed beside Promail"))?;
        let mut cmd = Command::new(&path);
        cmd.env("DC_ACCOUNTS_PATH", accounts).stdin(Stdio::piped()).stdout(Stdio::piped());
        // What it logs, for when something goes wrong: next to its profiles.
        let log = accounts.parent().map(|d| d.join("chat-server.log")).and_then(|p| std::fs::File::create(p).ok());
        cmd.stderr(log.map_or_else(Stdio::null, Stdio::from));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: no console window flashes up.
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", path.display()))?;
        let input = child.stdout.take().ok_or("no output from the chat program")?;
        let output = child.stdin.take().ok_or("no input to the chat program")?;
        Ok(Launched { input: Box::new(input), output: Box::new(output), child: Some(child) })
    }
}

/// Where what the service says goes.
pub type Emit = Arc<dyn Fn(ChatSaid) + Send + Sync>;

enum Msg {
    Work(ChatWork),
    /// One of Delta Chat's events (`{contextId, event: {kind, …}}`).
    Event(Value),
    /// The event thread ended: the program has stopped.
    Ended,
    /// A profile's sign-in to its servers ended.
    Configured { account: String, profile: u32, result: Result<(), String> },
    Stop,
}

/// The chat service, as the pool holds it.
pub struct Chat {
    tx: Sender<Msg>,
    thread: Option<JoinHandle<()>>,
}

impl Chat {
    /// The service, its data in `dir` (`<data>/chat`), the passwords from `creds`.
    pub fn new(dir: PathBuf, creds: Arc<dyn Credentials>, launch: Box<dyn Launch>, emit: Emit) -> Chat {
        let (tx, rx) = mpsc::channel();
        let own = tx.clone();
        let thread = std::thread::Builder::new()
            .name("chat".into())
            .spawn(move || Service::new(dir, creds, launch, emit, own).run(&rx))
            .map_err(|e| log::warn!("chat: no thread: {e}"))
            .ok();
        Chat { tx, thread }
    }

    pub fn submit(&self, work: ChatWork) {
        let _ = self.tx.send(Msg::Work(work));
    }

    /// Stop the program, waiting a little for it to go.
    pub fn stop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
        if let Some(t) = self.thread.take() {
            let end = Instant::now() + Duration::from_secs(2);
            while !t.is_finished() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

impl Drop for Chat {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Which Delta Chat profile each address has (`profiles.json`): kept across runs, so an
/// account's chats are found again.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Profiles {
    #[serde(default)]
    by_address: BTreeMap<String, u32>,
}

struct Service {
    dir: PathBuf,
    creds: Arc<dyn Credentials>,
    launch: Box<dyn Launch>,
    emit: Emit,
    own: Sender<Msg>,
    rpc: Option<Arc<Rpc>>,
    child: Option<Child>,
    profiles: Profiles,
    /// Promail's account → its profile, and back.
    accounts: HashMap<String, u32>,
    by_profile: HashMap<u32, String>,
    /// Signed in to their servers, or being.
    ready: BTreeSet<String>,
    configuring: BTreeSet<String>,
    open: Option<(String, u32)>,
    /// Lists to read again, and the open chat.
    stale_lists: BTreeSet<String>,
    stale_open: bool,
}

fn key(address: &str) -> String {
    address.trim().to_ascii_lowercase()
}

impl Service {
    fn new(dir: PathBuf, creds: Arc<dyn Credentials>, launch: Box<dyn Launch>, emit: Emit, own: Sender<Msg>) -> Service {
        let profiles = std::fs::read(dir.join("profiles.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Service {
            dir,
            creds,
            launch,
            emit,
            own,
            rpc: None,
            child: None,
            profiles,
            accounts: HashMap::new(),
            by_profile: HashMap::new(),
            ready: BTreeSet::new(),
            configuring: BTreeSet::new(),
            open: None,
            stale_lists: BTreeSet::new(),
            stale_open: false,
        }
    }

    fn run(mut self, rx: &Receiver<Msg>) {
        while let Ok(first) = rx.recv() {
            // Everything waiting, then the lists and the open chat read once.
            for m in std::iter::once(first).chain(rx.try_iter().collect::<Vec<_>>()) {
                if matches!(m, Msg::Stop) {
                    self.shut();
                    return;
                }
                self.take(m);
            }
            self.refresh();
        }
        self.shut();
    }

    fn say(&self, said: ChatSaid) {
        (self.emit)(said);
    }

    fn take(&mut self, m: Msg) {
        match m {
            Msg::Work(w) => self.work(w),
            Msg::Event(v) => self.event(&v),
            Msg::Ended => {
                if self.rpc.take().is_some() {
                    self.reap();
                    self.ready.clear();
                    self.configuring.clear();
                    self.say(ChatSaid::Missing { why: "The chat program stopped".into() });
                }
            }
            Msg::Configured { account, profile, result } => {
                self.configuring.remove(&account);
                match result {
                    Ok(()) => {
                        self.ready.insert(account.clone());
                        self.start_io(profile);
                        self.say(ChatSaid::Account { account: account.clone(), state: ChatAccountState::Ready });
                        self.stale_lists.insert(account);
                    }
                    Err(error) => self.say(ChatSaid::Account { account, state: ChatAccountState::Failed { error } }),
                }
            }
            Msg::Stop => {}
        }
    }

    /// Stop the program: its input closed (it ends by itself then), and ended for sure.
    fn shut(&mut self) {
        if let Some(rpc) = self.rpc.take() {
            let _ = rpc.call_for("stop_io_for_all_accounts", json!([]), Some(Duration::from_secs(3)));
        }
        self.reap();
    }

    fn reap(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    /// The program, started if it isn't.
    fn running(&mut self) -> Option<Arc<Rpc>> {
        if let Some(r) = self.rpc.as_ref().filter(|r| !r.closed()) {
            return Some(r.clone());
        }
        self.reap();
        if let Err(e) = std::fs::create_dir_all(&self.dir) {
            self.say(ChatSaid::Missing { why: e.to_string() });
            return None;
        }
        let launched = match self.launch.launch(&self.dir.join("accounts")) {
            Ok(l) => l,
            Err(why) => {
                self.say(ChatSaid::Missing { why });
                return None;
            }
        };
        let rpc = match Rpc::start(launched.input, launched.output) {
            Ok(r) => r,
            Err(e) => {
                self.say(ChatSaid::Missing { why: e.to_string() });
                return None;
            }
        };
        self.child = launched.child;
        // Its events, one after another, to this thread.
        let (r, tx) = (rpc.clone(), self.own.clone());
        let events = std::thread::Builder::new().name("chat-events".into()).spawn(move || {
            loop {
                match r.call_for("get_next_event", json!([]), None) {
                    Ok(v) => {
                        if tx.send(Msg::Event(v)).is_err() {
                            return;
                        }
                    }
                    Err(RpcError::Closed) => break,
                    Err(e) => {
                        log::warn!("chat: {e}");
                        if r.closed() {
                            break;
                        }
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
            let _ = tx.send(Msg::Ended);
        });
        if let Err(e) = events {
            self.say(ChatSaid::Missing { why: e.to_string() });
            return None;
        }
        self.rpc = Some(rpc.clone());
        Some(rpc)
    }

    fn save_profiles(&self) {
        if let Ok(b) = serde_json::to_vec_pretty(&self.profiles) {
            let _ = std::fs::write(self.dir.join("profiles.json"), b);
        }
    }

    fn profile_of(&self, account: &str) -> Option<u32> {
        self.accounts.get(account).copied()
    }

    fn failed(&self, account: &str, e: impl std::fmt::Display) {
        self.say(ChatSaid::Failed { account: account.to_string(), error: e.to_string() });
    }

    fn start_io(&self, profile: u32) {
        if let Some(rpc) = &self.rpc
            && let Err(e) = rpc.call("start_io", json!([profile]))
        {
            log::warn!("chat: start_io {profile}: {e}");
        }
    }

    /// Each account a profile, signed in to its servers where it isn't yet.
    fn start(&mut self, accounts: Vec<AccountConfig>) {
        let Some(rpc) = self.running() else { return };
        let existing: BTreeSet<u32> = match rpc.call("get_all_account_ids", json!([])) {
            Ok(v) => serde_json::from_value(v).unwrap_or_default(),
            Err(e) => {
                self.say(ChatSaid::Missing { why: e.to_string() });
                return;
            }
        };
        // Accounts gone from Promail: not followed any more (their profiles stay).
        let wanted: BTreeSet<&str> = accounts.iter().map(|a| a.id.as_str()).collect();
        self.accounts.retain(|a, _| wanted.contains(a.as_str()));
        self.ready.retain(|a| wanted.contains(a.as_str()));
        for acc in accounts {
            if let Some(why) = dc::unsupported(&acc) {
                self.say(ChatSaid::Account { account: acc.id.clone(), state: ChatAccountState::Unsupported { why: why.into() } });
                continue;
            }
            if self.ready.contains(&acc.id) || self.configuring.contains(&acc.id) {
                continue;
            }
            let profile = match self.profiles.by_address.get(&key(&acc.email)).copied().filter(|p| existing.contains(p)) {
                Some(p) => p,
                None => match rpc.call("add_account", json!([])).map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok())) {
                    Ok(Some(p)) => {
                        self.profiles.by_address.insert(key(&acc.email), p);
                        self.save_profiles();
                        p
                    }
                    Ok(None) => continue,
                    Err(e) => {
                        self.say(ChatSaid::Account { account: acc.id.clone(), state: ChatAccountState::Failed { error: e.to_string() } });
                        continue;
                    }
                },
            };
            self.accounts.insert(acc.id.clone(), profile);
            self.by_profile.insert(profile, acc.id.clone());
            if let Err(e) = rpc.call("batch_set_config", json!([profile, dc::profile_config(&acc)])) {
                log::warn!("chat: settings of {}: {e}", acc.id);
            }
            let configured = rpc.call("is_configured", json!([profile])).ok().and_then(|v| v.as_bool()).unwrap_or(false);
            if configured {
                self.ready.insert(acc.id.clone());
                self.start_io(profile);
                self.say(ChatSaid::Account { account: acc.id.clone(), state: ChatAccountState::Ready });
                self.stale_lists.insert(acc.id.clone());
                continue;
            }
            let Some(password) = self.creds.get(&acc).filter(|p| !p.is_empty()) else {
                let error = "No password is kept for this account: sign in to it again".to_string();
                self.say(ChatSaid::Account { account: acc.id.clone(), state: ChatAccountState::Failed { error } });
                continue;
            };
            let smtp = acc.smtp_username.as_ref().and_then(|_| self.creds.get_smtp(&acc));
            let param = dc::login_param(&acc, &password, smtp.as_deref());
            self.configuring.insert(acc.id.clone());
            self.say(ChatSaid::Account { account: acc.id.clone(), state: ChatAccountState::Configuring { progress: 0 } });
            let (rpc, tx, account) = (rpc.clone(), self.own.clone(), acc.id.clone());
            let spawned = std::thread::Builder::new().name("chat-sign-in".into()).spawn(move || {
                let result = rpc.call_for("add_or_update_transport", json!([profile, param]), Some(CONFIGURE_WAIT)).map(|_| ()).map_err(|e| e.to_string());
                let _ = tx.send(Msg::Configured { account, profile, result });
            });
            if let Err(e) = spawned {
                self.configuring.remove(&acc.id);
                self.say(ChatSaid::Account { account: acc.id.clone(), state: ChatAccountState::Failed { error: e.to_string() } });
            }
        }
    }

    /// A contact for an address: the one there is, else one made.
    fn contact(&self, rpc: &Rpc, profile: u32, address: &str, name: &str) -> Result<u32, RpcError> {
        let found = rpc.call("lookup_contact_id_by_addr", json!([profile, address.trim()]))?;
        if let Some(id) = found.as_u64().and_then(|n| u32::try_from(n).ok()) {
            return Ok(id);
        }
        let name = if name.trim().is_empty() { Value::Null } else { json!(name.trim()) };
        let made = rpc.call("create_contact", json!([profile, address.trim(), name]))?;
        made.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or(RpcError::Server { code: 0, message: "no contact made".into() })
    }

    fn opened(&mut self, account: &str, chat: u32) {
        self.open = Some((account.to_string(), chat));
        self.stale_open = true;
        self.stale_lists.insert(account.to_string());
        self.say(ChatSaid::Opened { account: account.to_string(), chat });
    }

    fn work(&mut self, w: ChatWork) {
        if let ChatWork::Start { accounts } = w {
            return self.start(accounts);
        }
        if matches!(w, ChatWork::Stop) {
            return self.shut();
        }
        if let ChatWork::Close = w {
            self.open = None;
            return;
        }
        let account = match &w {
            ChatWork::List { account }
            | ChatWork::Open { account, .. }
            | ChatWork::Send { account, .. }
            | ChatWork::SendFile { account, .. }
            | ChatWork::NewChat { account, .. }
            | ChatWork::NewGroup { account, .. }
            | ChatWork::Accept { account, .. }
            | ChatWork::Block { account, .. }
            | ChatWork::Delete { account, .. }
            | ChatWork::Invite { account, .. }
            | ChatWork::Join { account, .. } => account.clone(),
            ChatWork::Start { .. } | ChatWork::Stop | ChatWork::Close => return,
        };
        let (Some(rpc), Some(profile)) = (self.rpc.clone().filter(|r| !r.closed()), self.profile_of(&account)) else {
            return self.failed(&account, "Chat isn't ready for this account yet");
        };
        let done: Result<(), RpcError> = match w {
            ChatWork::List { .. } => {
                self.stale_lists.insert(account.clone());
                Ok(())
            }
            ChatWork::Open { chat, .. } => {
                self.open = Some((account.clone(), chat));
                self.stale_open = true;
                rpc.call("marknoticed_chat", json!([profile, chat])).map(|_| ())
            }
            ChatWork::Send { chat, text, .. } => rpc.call("misc_send_text_message", json!([profile, chat, text])).map(|_| ()),
            ChatWork::SendFile { chat, path, text, .. } => {
                let name = mailcraft_model::file_name(&path).to_string();
                let text = if text.trim().is_empty() { Value::Null } else { json!(text) };
                rpc.call("misc_send_msg", json!([profile, chat, text, path, name, null, null])).map(|_| ())
            }
            ChatWork::NewChat { address, name, .. } => self.contact(&rpc, profile, &address, &name).and_then(|c| {
                let chat = rpc.call("create_chat_by_contact_id", json!([profile, c]))?;
                if let Some(chat) = chat.as_u64().and_then(|n| u32::try_from(n).ok()) {
                    self.opened(&account, chat);
                }
                Ok(())
            }),
            ChatWork::NewGroup { name, members, .. } => self.new_group(&rpc, profile, &account, &name, &members),
            ChatWork::Accept { chat, .. } => rpc.call("accept_chat", json!([profile, chat])).map(|_| ()),
            ChatWork::Block { chat, .. } => rpc.call("block_chat", json!([profile, chat])).map(|_| ()),
            ChatWork::Delete { chat, .. } => {
                if self.open == Some((account.clone(), chat)) {
                    self.open = None;
                }
                rpc.call("delete_chat", json!([profile, chat])).map(|_| ())
            }
            ChatWork::Invite { chat, .. } => rpc.call("get_chat_securejoin_qr_code", json!([profile, chat])).map(|v| {
                let link = v.as_str().unwrap_or_default().to_string();
                self.say(ChatSaid::Invite { account: account.clone(), chat, link });
            }),
            ChatWork::Join { link, .. } => rpc.call_for("secure_join", json!([profile, link.trim()]), Some(Duration::from_secs(120))).map(|v| {
                if let Some(chat) = v.as_u64().and_then(|n| u32::try_from(n).ok()) {
                    self.opened(&account, chat);
                }
            }),
            ChatWork::Start { .. } | ChatWork::Stop | ChatWork::Close => Ok(()),
        };
        if let Err(e) = done {
            self.failed(&account, e);
        }
        self.stale_lists.insert(account);
    }

    /// A group with these people: encrypted when every one of them can be (a key-contact, who
    /// chats with Delta Chat or Promail), else a classic email group (Delta Chat 2 keeps the two
    /// apart).
    fn new_group(&mut self, rpc: &Rpc, profile: u32, account: &str, name: &str, members: &[String]) -> Result<(), RpcError> {
        let mut ids = Vec::new();
        for m in members.iter().filter(|m| !m.trim().is_empty()) {
            ids.push(self.contact(rpc, profile, m, "")?);
        }
        let contacts = rpc.call("get_contacts_by_ids", json!([profile, ids]))?;
        let encrypted = !ids.is_empty()
            && ids.iter().all(|id| contacts.get(id.to_string()).and_then(|c| c.get("isKeyContact")).and_then(Value::as_bool).unwrap_or(false));
        let chat = if encrypted {
            rpc.call("create_group_chat", json!([profile, name, false]))?
        } else {
            rpc.call("create_group_chat_unencrypted", json!([profile, name]))?
        };
        let chat = chat.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or(RpcError::Server { code: 0, message: "no group made".into() })?;
        for id in ids {
            rpc.call("add_contact_to_chat", json!([profile, chat, id]))?;
        }
        self.opened(account, chat);
        Ok(())
    }

    fn event(&mut self, v: &Value) {
        let profile = v.get("contextId").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        let Some(account) = self.by_profile.get(&profile).cloned() else { return };
        let e = v.get("event").cloned().unwrap_or(Value::Null);
        let kind = e.get("kind").and_then(Value::as_str).unwrap_or_default();
        let chat = e.get("chatId").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok());
        let open_here = self.open.as_ref().is_some_and(|(a, c)| *a == account && chat.is_none_or(|x| x == 0 || x == *c));
        match kind {
            "ConfigureProgress" => {
                let progress = e.get("progress").and_then(Value::as_u64).and_then(|n| u16::try_from(n).ok()).unwrap_or(0);
                if (1..1000).contains(&progress) && self.configuring.contains(&account) {
                    self.say(ChatSaid::Account { account, state: ChatAccountState::Configuring { progress } });
                }
            }
            "IncomingMsg" => {
                self.stale_lists.insert(account.clone());
                if open_here {
                    self.stale_open = true;
                } else if let (Some(chat), Some(msg)) = (chat, e.get("msgId").and_then(Value::as_u64)) {
                    self.announce(&account, profile, chat, msg);
                }
            }
            "ChatlistChanged" | "ChatlistItemChanged" | "IncomingMsgBunch" | "MsgsNoticed" | "ChatModified" | "ChatDeleted" | "ContactsChanged"
            | "MsgsChanged" | "MsgDelivered" | "MsgRead" | "MsgFailed" | "MsgDeleted" | "ReactionsChanged" => {
                self.stale_lists.insert(account);
                if open_here {
                    self.stale_open = true;
                }
            }
            "Error" | "ErrorSelfNotInGroup" => log::warn!("chat: {}", e.get("msg").and_then(Value::as_str).unwrap_or_default()),
            _ => {}
        }
    }

    /// A message that came, for a notification: who from and its words.
    fn announce(&self, account: &str, profile: u32, chat: u32, msg: u64) {
        let Some(rpc) = &self.rpc else { return };
        let Ok(got) = rpc.call("get_messages", json!([profile, [msg]])) else { return };
        let Some(m) = got.get(msg.to_string()).and_then(dc::message) else { return };
        if m.info {
            return;
        }
        let text = if m.text.trim().is_empty() { m.file.as_ref().map(|f| f.name.clone()).unwrap_or_default() } else { m.text };
        self.say(ChatSaid::Incoming { account: account.to_string(), chat, from: m.from_name, text });
    }

    /// The lists and the open chat that changed, read again.
    fn refresh(&mut self) {
        let Some(rpc) = self.rpc.clone() else {
            self.stale_lists.clear();
            self.stale_open = false;
            return;
        };
        for account in std::mem::take(&mut self.stale_lists) {
            let Some(profile) = self.profile_of(&account) else { continue };
            if !self.ready.contains(&account) {
                continue;
            }
            match chat_list(&rpc, profile) {
                Ok(chats) => self.say(ChatSaid::Chats { account, chats }),
                Err(e) => log::warn!("chat: the chats of {account}: {e}"),
            }
        }
        if std::mem::take(&mut self.stale_open)
            && let Some((account, chat)) = self.open.clone()
            && let Some(profile) = self.profile_of(&account)
        {
            match chat_messages(&rpc, profile, chat) {
                Ok((info, messages, unseen)) => {
                    if !unseen.is_empty() {
                        let _ = rpc.call("markseen_msgs", json!([profile, unseen]));
                    }
                    self.say(ChatSaid::Messages { account, chat, info, messages });
                }
                Err(e) => self.failed(&account, e),
            }
        }
    }
}

/// An account's chats, in Delta Chat's order (pinned first, then the newest).
fn chat_list(rpc: &Rpc, profile: u32) -> Result<Vec<ChatEntry>, RpcError> {
    let ids: Vec<u32> = serde_json::from_value(rpc.call("get_chatlist_entries", json!([profile, null, null, null]))?).unwrap_or_default();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let items = rpc.call("get_chatlist_items_by_entries", json!([profile, ids]))?;
    let mut chats: Vec<(ChatEntry, Option<u64>)> = ids
        .iter()
        .filter_map(|id| items.get(id.to_string()))
        .filter_map(|v| dc::chat_entry(v).map(|e| (e, v.get("dmChatContact").and_then(Value::as_u64))))
        .collect();
    // The other person's address in a chat with one, for their photo.
    let people: Vec<u64> = chats.iter().filter_map(|(_, c)| *c).collect();
    if !people.is_empty()
        && let Ok(contacts) = rpc.call("get_contacts_by_ids", json!([profile, people]))
    {
        for (e, c) in &mut chats {
            if let Some(a) = c.and_then(|c| contacts.get(c.to_string())).and_then(|c| c.get("address")).and_then(Value::as_str) {
                e.address = a.to_string();
            }
        }
    }
    Ok(chats.into_iter().map(|(e, _)| e).collect())
}

/// The open chat: what it is, its newest messages (oldest first), and those of them come but not
/// seen yet.
fn chat_messages(rpc: &Rpc, profile: u32, chat: u32) -> Result<(mailcraft_model::chat::ChatInfo, Vec<mailcraft_model::chat::ChatMessage>, Vec<u32>), RpcError> {
    let info = dc::chat_info(&rpc.call("get_full_chat_by_id", json!([profile, chat]))?);
    let mut ids: Vec<u32> = serde_json::from_value(rpc.call("get_message_ids", json!([profile, chat, false, false]))?).unwrap_or_default();
    let skip = ids.len().saturating_sub(SHOWN);
    ids.drain(..skip);
    if ids.is_empty() {
        return Ok((info, Vec::new(), Vec::new()));
    }
    let got = rpc.call("get_messages", json!([profile, ids]))?;
    let mut messages = Vec::new();
    let mut unseen = Vec::new();
    for id in &ids {
        let Some(v) = got.get(id.to_string()) else { continue };
        // DC_STATE_IN_FRESH (10) and DC_STATE_IN_NOTICED (13): come, not seen.
        if matches!(v.get("state").and_then(Value::as_u64), Some(10 | 13)) {
            unseen.push(*id);
        }
        if let Some(m) = dc::message(v) {
            messages.push(m);
        }
    }
    Ok((info, messages, unseen))
}
