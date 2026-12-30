//! Promail's Chat module in the session: a messaging service's page, shown in the window by a web
//! view the app places over the module's pane. Which one: the company's own chat (Campfire) for
//! those with a mailbox of the company, and only them; a service anyone may have an account with
//! ([`SERVICES`]); or an address of their own (`chatUrl`, the organisation's or the person's).
//! Until one is chosen, someone from outside the company has none. Here too is what the page says through the web view
//! (a small script there posts JSON): how many rooms have unread messages, and messages that came
//! while nobody was looking, for the system's notifications.

use serde_json::Value;

use super::*;

/// Procenter's companies' own chat, and whose mailboxes it is for (any other company gives its own
/// with `chatUrl`). Everyone else isn't offered it (and
/// it lets no one in without one of these mailboxes and its password).
const COMPANY_CHAT: &str = "https://talk.procenter.co.ao";
const COMPANY_DOMAINS: [&str; 4] = ["procenter.co.ao", "braleza.com", "angoprocurement.com", "tercasa.ao"];

/// [`Prefs::chat_service`] for the company's chat.
pub const COMPANY_SERVICE: &str = "company";

/// A messaging service with a page of its own for the Chat module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChatService {
    pub id: &'static str,
    pub name: &'static str,
    /// What it's for, or what signing in takes.
    pub about: &'static str,
    pub url: &'static str,
    /// The sites (and those under them) that open inside, its sign-in's too; any other link
    /// opens in the browser.
    sites: &'static [&'static str],
}

/// The services anyone can choose.
pub const SERVICES: [ChatService; 6] = [
    ChatService {
        id: "whatsapp",
        name: "WhatsApp",
        about: "Lê-se um código QR com o telemóvel",
        url: "https://web.whatsapp.com/",
        sites: &["whatsapp.com"],
    },
    ChatService {
        id: "telegram",
        name: "Telegram",
        about: "Com o número de telefone ou um código QR",
        url: "https://web.telegram.org/a/",
        sites: &["web.telegram.org"],
    },
    ChatService {
        id: "teams",
        name: "Microsoft Teams",
        about: "Com a conta Microsoft, da empresa ou pessoal",
        url: "https://teams.microsoft.com/v2/",
        sites: &[
            "teams.microsoft.com",
            "teams.cloud.microsoft",
            "teams.live.com",
            "login.microsoftonline.com",
            "login.microsoft.com",
            "login.live.com",
        ],
    },
    ChatService {
        id: "slack",
        name: "Slack",
        about: "Com a conta do seu espaço de trabalho",
        url: "https://app.slack.com/client",
        sites: &["slack.com"],
    },
    ChatService {
        id: "discord",
        name: "Discord",
        about: "Com a conta Discord ou um código QR",
        url: "https://discord.com/channels/@me",
        sites: &["discord.com"],
    },
    ChatService {
        id: "messenger",
        name: "Messenger",
        about: "Com a conta Facebook",
        url: "https://www.facebook.com/messages/",
        sites: &["facebook.com", "messenger.com"],
    },
];

/// Where a company's chat may send its people to sign in: inside too, or they couldn't.
const SIGN_IN_SITES: [&str; 3] = ["login.microsoftonline.com", "login.microsoft.com", "login.live.com"];

/// The service called `id`, of [`SERVICES`].
pub fn chat_service(id: &str) -> Option<&'static ChatService> {
    SERVICES.iter().find(|s| s.id == id)
}

/// Whether `url` opens inside the chat at `chat`: on its own site, or on one of its service's
/// (a company's own chat: where it signs in), over `https` only.
pub fn chat_opens_inside(url: &str, chat: &str) -> bool {
    if same_origin(url, chat) {
        return true;
    }
    let sites = SERVICES.iter().find(|s| same_origin(chat, s.url)).map_or(&SIGN_IN_SITES[..], |s| s.sites);
    let Some(origin) = chat_origin(url) else { return false };
    let Some(host) = origin.strip_prefix("https://") else { return false };
    sites.iter().any(|s| host == *s || host.strip_suffix(s).is_some_and(|h| h.ends_with('.')))
}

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
    /// The page is a Campfire: the top bar can search it.
    campfire: bool,
}

/// What the chat's page says (`window.ipc.postMessage` of a JSON object).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatSaid {
    /// `{"t":"unread","n":3}`: the rooms with unread messages.
    Unread(u32),
    /// `{"t":"campfire"}`: the page is a Campfire's, someone signed in.
    Campfire,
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
        "campfire" => Some(ChatSaid::Campfire),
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
    let split = if host_port.starts_with('[') {
        host_port.split_once("]:").map(|(h, p)| (format!("{h}]"), p))
    } else {
        host_port.split_once(':').map(|(h, p)| (h.to_string(), p))
    };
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
    /// Whether one of the accounts is a mailbox of the companies' ([`COMPANY_DOMAINS`]): the
    /// company's chat is theirs.
    pub fn has_company_chat(&self) -> bool {
        self.accounts.iter().any(|a| !a.is_data_file() && COMPANY_DOMAINS.contains(&crate::policy::domain_of(&a.config.email).as_str()))
    }

    /// The chat's address: the service chosen, else the address in the settings (the
    /// organisation's, else the person's), else the company's chat for those of the company.
    /// `None`: none chosen yet.
    pub fn chat_url(&self) -> Option<String> {
        let company = || self.has_company_chat().then(|| COMPANY_CHAT.to_string());
        // An address the organisation locked is the one there is.
        if self.setting_locked("chat_url") {
            return chat_address(&self.prefs.chat_url);
        }
        match self.prefs.chat_service.as_str() {
            COMPANY_SERVICE => company(),
            id => chat_service(id).map(|s| s.url.to_string()).or_else(|| chat_address(&self.prefs.chat_url)).or_else(company),
        }
    }

    /// Whether the top bar's search works in the chat (a Campfire's; the others have their own in
    /// their page).
    pub fn chat_searches(&self) -> bool {
        self.chat_url().is_some_and(|u| u == COMPANY_CHAT || (self.chat.campfire && self.chat_service_shown().is_none()))
    }

    /// The chat's name, for its buttons and what's said of it: the service's, or `None` for a
    /// Campfire (the company's, or at an address given).
    pub fn chat_service_shown(&self) -> Option<&'static ChatService> {
        let url = self.chat_url()?;
        SERVICES.iter().find(|s| s.url == url)
    }

    /// Rooms with messages not read yet (for the bell and the Chat button's badge); none while
    /// there's no chat.
    pub fn chat_unread(&self) -> u32 {
        if self.chat_url().is_none() { 0 } else { self.chat.unread }
    }

    /// Another chat is opened: what the one before said isn't of this one.
    pub(crate) fn forget_chat(&mut self) {
        self.chat = Chats::default();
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
            Some(ChatSaid::Campfire) => self.chat.campfire = true,
            Some(ChatSaid::Message { room, from, text }) => {
                if seen || !self.prefs.notify || self.notifications_quiet() {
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
