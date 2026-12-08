//! Delta Chat's side of the chat: a Promail account as a Delta Chat profile's sign-in
//! (`EnteredLoginParam`), and Delta Chat's answers (camelCase JSON, enums tagged with `kind`) as
//! Promail's chat model. Read leniently: a field missing or of another shape is taken as empty,
//! so a newer `deltachat-rpc-server` that adds or renames one still shows the chat.

use mailcraft_model::AccountConfig;
use mailcraft_model::Security;
use mailcraft_model::SignInMethod;
use mailcraft_model::chat::{ChatEntry, ChatFile, ChatInfo, ChatMember, ChatMessage, ChatState};
use serde_json::{Value, json};

/// Delta Chat's contact id for the user (`DC_CONTACT_ID_SELF`).
pub const SELF_ID: u64 = 1;

/// Why an account can't chat, if it can't: chat signs in to the account's IMAP and SMTP servers
/// with its password, as Delta Chat does.
pub fn unsupported(acc: &AccountConfig) -> Option<&'static str> {
    if acc.oauth.is_some() {
        Some("Signed in through the browser: chat needs an account signed in with a password")
    } else if acc.graph.is_some() || acc.ews.is_some() {
        Some("Exchange accounts can't chat: chat needs an IMAP account")
    } else if acc.jmap.is_some() {
        Some("JMAP accounts can't chat: chat needs an IMAP account")
    } else if acc.pop.is_some() {
        Some("POP accounts can't chat: chat needs an IMAP account")
    } else if acc.imap.host.trim().is_empty() || acc.smtp.host.trim().is_empty() || acc.email.trim().is_empty() {
        Some("This account has no mail servers to chat through")
    } else if acc.sign_in == SignInMethod::Ntlm {
        Some("Accounts signed in with NTLM can't chat")
    } else {
        None
    }
}

/// How Delta Chat names a connection's security (`Socket`).
pub fn socket(s: Security) -> &'static str {
    match s {
        Security::Tls => "ssl",
        Security::StartTls => "starttls",
        Security::None => "plain",
    }
}

/// The sign-in Delta Chat is given for an account: its address, its servers exactly as Promail
/// has them (no guessing), its user names and passwords. `smtp_password`: the outgoing server's
/// own, when it has one (`smtp_username` set).
pub fn login_param(acc: &AccountConfig, password: &str, smtp_password: Option<&str>) -> Value {
    let user = if acc.username.trim().is_empty() { acc.email.trim() } else { acc.username.trim() };
    let smtp_user = acc.smtp_username.as_deref().map(str::trim).filter(|u| !u.is_empty()).unwrap_or(user);
    let mut p = json!({
        "addr": acc.email.trim(),
        "password": password,
        "imapServer": acc.imap.host.trim(),
        "imapPort": acc.imap.port,
        "imapSecurity": socket(acc.imap.security),
        "imapUser": user,
        "smtpServer": acc.smtp.host.trim(),
        "smtpPort": acc.smtp.port,
        "smtpSecurity": socket(acc.smtp.security),
        "smtpUser": smtp_user,
        "certificateChecks": "automatic",
    });
    if let Some(pw) = smtp_password.filter(|p| !p.is_empty() && acc.smtp_username.is_some()) {
        p["smtpPassword"] = json!(pw);
    }
    p
}

/// The settings each profile gets besides its sign-in: the name on what it sends, a copy of
/// what's sent kept on the server (the same address can chat on a phone too), and unencrypted
/// chats allowed (chat over email with anyone, not only Delta Chat's users).
pub fn profile_config(acc: &AccountConfig) -> Value {
    json!({
        "displayname": acc.name.trim(),
        "bcc_self": "1",
        "force_encryption": "0",
    })
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn n(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(Value::as_u64).unwrap_or(0)
}

fn i(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn u32_of(x: u64) -> u32 {
    u32::try_from(x).unwrap_or(u32::MAX)
}

/// A chat list item (`ChatListItemFetchResult` of kind `ChatListItem`); `None` for the archive's
/// link and items that failed to load.
pub fn chat_entry(v: &Value) -> Option<ChatEntry> {
    if v.get("kind").and_then(Value::as_str) != Some("ChatListItem") {
        return None;
    }
    Some(ChatEntry {
        id: u32_of(n(v, "id")),
        name: s(v, "name"),
        avatar: v.get("avatarPath").and_then(Value::as_str).map(str::to_string),
        color: s(v, "color"),
        prefix: s(v, "summaryText1"),
        summary: s(v, "summaryText2"),
        // Milliseconds.
        time: i(v, "lastUpdated") / 1000,
        unread: u32_of(n(v, "freshMessageCounter")),
        group: b(v, "isGroup"),
        encrypted: b(v, "isEncrypted"),
        request: b(v, "isContactRequest"),
        muted: b(v, "isMuted"),
        pinned: b(v, "isPinned"),
        archived: b(v, "isArchived"),
        self_talk: b(v, "isSelfTalk"),
        device: b(v, "isDeviceTalk"),
        address: String::new(),
    })
}

/// Whether a chat type (`chatType`: a name in 2.x, a number before) is one of several people.
fn many(t: Option<&Value>) -> bool {
    match t {
        Some(Value::String(x)) => !x.eq_ignore_ascii_case("single"),
        Some(Value::Number(x)) => x.as_u64().is_some_and(|x| x != 100),
        _ => false,
    }
}

/// The open chat (`FullChat`).
pub fn chat_info(v: &Value) -> ChatInfo {
    let contacts: Vec<&Value> = v.get("contacts").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default();
    let group = many(v.get("chatType")) || b(v, "isGroup");
    let members: Vec<ChatMember> = contacts
        .iter()
        .filter(|c| n(c, "id") != SELF_ID)
        .map(|c| ChatMember { name: s(c, "displayName"), address: s(c, "address") })
        .collect();
    let address = if group { String::new() } else { members.first().map(|m| m.address.clone()).unwrap_or_default() };
    ChatInfo {
        id: u32_of(n(v, "id")),
        name: s(v, "name"),
        color: s(v, "color"),
        group,
        encrypted: b(v, "isEncrypted") || b(v, "isProtected"),
        request: b(v, "isContactRequest"),
        can_send: v.get("canSend").and_then(Value::as_bool).unwrap_or(true),
        members,
        address,
    }
}

/// A message (`MessageLoadResult` of kind `Message`); `None` for one that failed to load.
pub fn message(v: &Value) -> Option<ChatMessage> {
    if v.get("kind").and_then(Value::as_str).is_some_and(|k| k != "Message") {
        return None;
    }
    let sender = v.get("sender").cloned().unwrap_or(Value::Null);
    let outgoing = n(v, "fromId") == SELF_ID;
    let name = v.get("overrideSenderName").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| s(&sender, "displayName"));
    let file = v.get("file").and_then(Value::as_str).filter(|f| !f.is_empty()).map(|path| {
        let kind = s(v, "viewType");
        ChatFile {
            name: v.get("fileName").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| mailcraft_model::file_name(path).to_string()),
            path: path.to_string(),
            bytes: n(v, "fileBytes"),
            mime: s(v, "fileMime"),
            image: matches!(kind.as_str(), "Image" | "Gif" | "Sticker"),
        }
    });
    Some(ChatMessage {
        id: u32_of(n(v, "id")),
        text: s(v, "text"),
        from_name: name,
        from_address: s(&sender, "address"),
        from_color: s(&sender, "color"),
        outgoing,
        info: b(v, "isInfo"),
        time: i(v, "timestamp"),
        state: if outgoing { ChatState::from_dc(u32_of(n(v, "state"))) } else { ChatState::In },
        file,
        error: v.get("error").and_then(Value::as_str).filter(|e| !e.is_empty()).map(str::to_string),
        encrypted: b(v, "showPadlock"),
    })
}
