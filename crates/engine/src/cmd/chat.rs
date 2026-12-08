//! Commands: Promail's chat over email (the Chat module). What's asked goes to the chat service
//! ([`mailcraft_model::chat::ChatWork`]); what it answers comes later, as the chat's list and
//! messages change.

use mailcraft_model::chat::ChatWork;

use super::*;

fn chat_on(s: &Session) -> Option<&'static str> {
    if s.prefs.chat { None } else { Some("chat is turned off") }
}

/// `account` from the params, else the one whose chats are shown.
fn chat_account(s: &Session, v: &Value) -> Result<String, CmdError> {
    match p::str(v, "account") {
        Some(a) if s.account(a).is_some() => Ok(a.to_string()),
        Some(a) => Err(CmdError::Params(format!("no account `{a}`"))),
        None => s.chat_account().ok_or_else(|| CmdError::Disabled("no account can chat".into())),
    }
}

/// `chat` from the params, else the open one (of `account`).
fn chat_param(s: &Session, v: &Value, account: &str) -> Result<u32, CmdError> {
    if let Some(c) = p::u64(v, "chat") {
        return u32::try_from(c).map_err(|_| CmdError::Params("`chat` is too big".into()));
    }
    match &s.chat.open {
        Some((a, c)) if a == account => Ok(*c),
        _ => Err(CmdError::Params("`chat` is required (no chat is open)".into())),
    }
}

fn work(s: &mut Session, w: ChatWork) -> CmdResult {
    s.chat_work(w).map_err(CmdError::Disabled)?;
    Ok(json!({"asked": true}))
}

/// A plausible address: something@domain.
fn address(v: &Value, k: &str) -> Result<String, CmdError> {
    let a = p::req_str(v, k)?.trim();
    let ok = a.split_once('@').is_some_and(|(u, d)| !u.is_empty() && d.contains('.') && !a.contains([' ', ',', ';', '<', '>']));
    if ok { Ok(a.to_string()) } else { Err(CmdError::Params(format!("`{a}` isn't an email address"))) }
}

pub(super) fn commands() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("view.chat", "Chat", "Navigation", |s, _| set_module(s, crate::Module::Chat)).key("Mod+6"),
        CommandSpec::new("chat.enabled", "Chat", "File › Options › Personalize", |s, v| {
            let on = p::bool(v, "on").unwrap_or(!s.prefs.chat);
            s.set_chat(on);
            Ok(json!({"on": s.prefs.chat}))
        })
        .params(r#"{"on"?: bool}"#)
        .setting("chat"),
        // Start the service, or try again (the program missing, an account that failed to sign in).
        CommandSpec::new("chat.start", "Start chat", "Chat", |s, _| {
            s.chat.missing = None;
            s.start_chat();
            Ok(json!({"started": s.chat.started}))
        })
        .when(chat_on),
        CommandSpec::new("chat.list", "Chats", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chats = s.chat.chats.get(&account).cloned().unwrap_or_default();
            Ok(json!({"account": account, "state": s.chat.states.get(&account), "chats": chats, "unread": s.chat_unread()}))
        })
        .params(r#"{"account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.account", "Chats of an account", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            if s.chat.open.as_ref().is_some_and(|(a, _)| *a != account) {
                s.close_chat();
            }
            s.chat.account = Some(account.clone());
            work(s, ChatWork::List { account })
        })
        .params(r#"{"account": string}"#)
        .when(chat_on),
        CommandSpec::new("chat.open", "Open a chat", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chat = chat_param(s, v, &account)?;
            s.chat_work(ChatWork::List { account: account.clone() }).map_err(CmdError::Disabled)?;
            s.open_chat(account.clone(), chat);
            Ok(json!({"account": account, "chat": chat}))
        })
        .params(r#"{"chat": number, "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.close", "Close the chat", "Chat", |s, _| {
            s.close_chat();
            Ok(json!({}))
        }),
        CommandSpec::new("chat.messages", "The open chat's messages", "Chat", |s, _| {
            Ok(json!({"open": s.chat.open, "info": s.chat.info, "messages": s.chat.messages}))
        })
        .when(chat_on),
        CommandSpec::new("chat.send", "Send in a chat", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chat = chat_param(s, v, &account)?;
            let text = p::req_str(v, "text")?;
            if text.trim().is_empty() {
                return Err(CmdError::Params("`text` is empty".into()));
            }
            work(s, ChatWork::Send { account, chat, text: text.trim_end().to_string() })
        })
        .params(r#"{"text": string, "chat"?: number (the open one), "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.sendFile", "Send a file in a chat", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chat = chat_param(s, v, &account)?;
            let path = p::req_str(v, "path")?.to_string();
            if !std::path::Path::new(&path).is_file() {
                return Err(CmdError::Params(format!("`{path}` isn't a file")));
            }
            let text = p::str(v, "text").unwrap_or_default().to_string();
            work(s, ChatWork::SendFile { account, chat, path, text })
        })
        .params(r#"{"path": string, "text"?: string, "chat"?: number (the open one), "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.new", "New chat", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let address = address(v, "address")?;
            let name = p::str(v, "name").unwrap_or_default().trim().to_string();
            work(s, ChatWork::NewChat { account, address, name })
        })
        .params(r#"{"address": string, "name"?: string, "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.newGroup", "New group", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let name = p::req_str(v, "name")?.trim().to_string();
            if name.is_empty() {
                return Err(CmdError::Params("`name` is empty".into()));
            }
            let given: Vec<&str> = match v.get("members") {
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
                Some(Value::String(x)) => x.split([',', ';', '\n']).collect(),
                _ => Vec::new(),
            };
            let mut members = Vec::new();
            for m in given.into_iter().map(str::trim).filter(|m| !m.is_empty()) {
                members.push(address(&json!({"a": m}), "a")?);
            }
            if members.is_empty() {
                return Err(CmdError::Params("`members` is empty".into()));
            }
            work(s, ChatWork::NewGroup { account, name, members })
        })
        .params(r#"{"name": string, "members": [address] | "a@x, b@y", "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.accept", "Accept the contact request", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chat = chat_param(s, v, &account)?;
            work(s, ChatWork::Accept { account, chat })
        })
        .params(r#"{"chat"?: number (the open one), "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.block", "Block the sender", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chat = chat_param(s, v, &account)?;
            if s.chat.open == Some((account.clone(), chat)) {
                s.close_chat();
            }
            work(s, ChatWork::Block { account, chat })
        })
        .params(r#"{"chat"?: number (the open one), "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.delete", "Delete the chat", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chat = chat_param(s, v, &account)?;
            if s.chat.open == Some((account.clone(), chat)) {
                s.close_chat();
            }
            work(s, ChatWork::Delete { account, chat })
        })
        .params(r#"{"chat"?: number (the open one), "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.invite", "Invitation link", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let chat = p::u64(v, "chat").and_then(|c| u32::try_from(c).ok());
            s.chat.invite = None;
            work(s, ChatWork::Invite { account, chat })
        })
        .params(r#"{"chat"?: number (a group's; none: to chat with you), "account"?: string}"#)
        .when(chat_on),
        CommandSpec::new("chat.join", "Join by an invitation link", "Chat", |s, v| {
            let account = chat_account(s, v)?;
            let link = p::req_str(v, "link")?.trim().to_string();
            let lower = link.to_ascii_lowercase();
            if !(lower.starts_with("https://i.delta.chat/") || lower.starts_with("openpgp4fpr:")) {
                return Err(CmdError::Params("that isn't an invitation link (https://i.delta.chat/…)".into()));
            }
            work(s, ChatWork::Join { account, link })
        })
        .params(r#"{"link": string (https://i.delta.chat/#… or OPENPGP4FPR:…), "account"?: string}"#)
        .when(chat_on),
    ]
}
