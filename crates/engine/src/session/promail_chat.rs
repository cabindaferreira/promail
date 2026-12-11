//! Promail's Chat module in the session: the organisation's Campfire, shown in the window by a
//! web view the app places over the module's pane. The session keeps its address (the settings'
//! `chatUrl`, the organisation's or the person's), and what the page says through the web view
//! (a small script there posts JSON): how many rooms have unread messages, and messages that came
//! while nobody was looking, for the system's notifications.

use serde_json::Value;

use super::*;

/// The chat's address unless the organisation or the person gives another.
pub const DEFAULT_CHAT_URL: &str = "https://talk.procenter.co.ao";

/// The most messages kept for a notification between two frames.
const NEWS_KEPT: usize = 20;

/// The longest a room's name, a sender's or a message's text is kept.
const TEXT_KEPT: usize = 200;

/// What the session knows of the chat's page.
#[derive(Clone, Debug, Default)]
pub struct Chats {
    /// Rooms (and direct chats) with messages not read yet, as the page last said.
    pub unread: u32,
    /// Messages come, for notifications: the title (the sender, and the room), and the text.
    news: Vec<(String, String)>,
}

/// What the chat's page says (`window.ipc.postMessage` of a JSON object).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatSaid {
    /// `{"t":"unread","n":3}`: the rooms with unread messages.
    Unread(u32),
    /// `{"t":"msg","room":…,"from":…,"text":…}`: a message came.
    Message { room: String, from: String, text: String },
}

/// One line of at most [`TEXT_KEPT`] characters: what a page hands over is never trusted to be
/// short or tidy.
fn tidy(v: &Value) -> String {
    let s: String = v.as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= TEXT_KEPT {
        return s;
    }
    let mut out: String = s.chars().take(TEXT_KEPT).collect();
    out.push('…');
    out
}

/// What the page said, read from its JSON; `None` for anything else.
pub fn parse_chat_said(json: &str) -> Option<ChatSaid> {
    if json.len() > 16 * 1024 {
        return None;
    }
    let v: Value = serde_json::from_str(json).ok()?;
    match v.get("t")?.as_str()? {
        "unread" => {
            let n = v.get("n")?.as_u64()?;
            Some(ChatSaid::Unread(u32::try_from(n.min(9_999)).unwrap_or(0)))
        }
        "msg" => {
            let (room, from, text) = (tidy(&v["room"]), tidy(&v["from"]), tidy(&v["text"]));
            (!from.is_empty() || !text.is_empty()).then_some(ChatSaid::Message { room, from, text })
        }
        _ => None,
    }
}

/// A chat address as kept: `https://` put in front when no scheme is written, only `http` and
/// `https`, a host and nothing that isn't an address. `None`: not a web address.
pub fn chat_address(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '`')) {
        return None;
    }
    let url = if url.contains("://") { url.to_string() } else { format!("https://{url}") };
    chat_origin(&url)?;
    Some(url)
}

/// An address's origin, `scheme://host[:port]` in lower case (the usual port left out), as a
/// browser tells sites apart. `None`: not an `http`/`https` address with a host.
pub fn chat_origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // Who signs in (`user:pass@`) isn't the host.
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h).to_ascii_lowercase();
    // `[::1]:8080` (a bracketed address has colons of its own), else `host:port`.
    let split = if host_port.starts_with('[') { host_port.split_once("]:").map(|(h, p)| (format!("{h}]"), p)) } else { host_port.split_once(':').map(|(h, p)| (h.to_string(), p)) };
    let (host, port) = match split {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h, Some(p.to_string())),
        Some(_) => return None,
        None => (host_port.clone(), None),
    };
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':' | '_')) {
        return None;
    }
    let usual = if scheme == "https" { "443" } else { "80" };
    Some(match port {
        Some(p) if p != usual => format!("{scheme}://{host}:{p}"),
        _ => format!("{scheme}://{host}"),
    })
}

/// Whether `url` is on the chat's own site (it opens inside; anything else, in the browser).
pub fn same_origin(url: &str, chat: &str) -> bool {
    match (chat_origin(url), chat_origin(chat)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

impl Session {
    /// The chat's address, as the settings have it (the organisation's, else the person's);
    /// `None`: no chat set up.
    pub fn chat_url(&self) -> Option<String> {
        chat_address(&self.prefs.chat_url)
    }

    /// Rooms with messages not read yet (for the bell and the Chat button's badge); none while
    /// there's no chat.
    pub fn chat_unread(&self) -> u32 {
        if self.chat_url().is_none() { 0 } else { self.chat.unread }
    }

    /// Messages come since the last call, for notifications: a title, and the text.
    pub fn take_chat_news(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.chat.news)
    }

    /// The chat's page said something (its JSON); `seen`: the person is looking at it (Chat
    /// shown, the window in front), so a message that comes isn't announced.
    pub fn chat_page_said(&mut self, json: &str, seen: bool) {
        match parse_chat_said(json) {
            Some(ChatSaid::Unread(n)) => self.chat.unread = n,
            Some(ChatSaid::Message { room, from, text }) => {
                if seen || !self.prefs.notify {
                    return;
                }
                let title = match (from.is_empty(), room.is_empty()) {
                    (false, false) if room != from => format!("{from} · {room}"),
                    (false, _) => from,
                    (true, false) => room,
                    (true, true) => "Chat".to_string(),
                };
                if self.chat.news.len() >= NEWS_KEPT {
                    self.chat.news.remove(0);
                }
                self.chat.news.push((title, text));
            }
            None => {}
        }
    }
}
