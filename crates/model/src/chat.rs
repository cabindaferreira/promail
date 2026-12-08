//! Promail's chat: conversations over email, kept by Delta Chat's core (the `deltachat-rpc-server`
//! program shipped beside Promail), which signs in to the same mail servers as the account.
//! What the engine asks of it ([`ChatWork`], in [`crate::Job::Chat`]) and what it says back
//! ([`ChatSaid`], in [`crate::Event::Chat`]): plain data, so the engine stays sans-I/O and the
//! tests can drive it with made-up answers.

use serde::{Deserialize, Serialize};

use crate::AccountConfig;

/// Work for the chat service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "work", rename_all = "camelCase")]
pub enum ChatWork {
    /// Start the service (once) and make each of these accounts a chat profile, configured with
    /// the account's own servers and password where it isn't yet. Sent again when accounts
    /// change: what's set up already is left as it is.
    Start { accounts: Vec<AccountConfig> },
    /// Stop the service (chat turned off): the program ends, nothing is fetched any more.
    Stop,
    /// The account's chats again.
    List { account: String },
    /// Show a chat: its messages, kept up to date while it's open, and marked seen.
    Open { account: String, chat: u32 },
    /// No chat on screen any more (its messages no longer marked seen as they come).
    Close,
    Send { account: String, chat: u32, text: String },
    /// A file, with words to go with it (may be empty).
    SendFile { account: String, chat: u32, path: String, text: String },
    /// A chat with someone, by address (made, or the one there is): opened once made.
    NewChat { account: String, address: String, name: String },
    /// A group with these addresses: an encrypted one when every member can be (they use Delta
    /// Chat or Promail already), else a classic email group.
    NewGroup { account: String, name: String, members: Vec<String> },
    /// A contact request answered: accepted, or the sender blocked.
    Accept { account: String, chat: u32 },
    Block { account: String, chat: u32 },
    Delete { account: String, chat: u32 },
    /// The invitation link to the user (no chat) or to a group (`chat`).
    Invite { account: String, chat: Option<u32> },
    /// Join through someone's invitation link (`https://i.delta.chat/#…` or `OPENPGP4FPR:…`).
    Join { account: String, link: String },
}

/// How an account stands with chat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ChatAccountState {
    /// Its kind of account can't chat (signed in with a browser, Exchange, JMAP, POP): why.
    Unsupported { why: String },
    /// Signing in to its servers: how far, in thousandths.
    Configuring { progress: u16 },
    Ready,
    /// Signing in failed (a wrong password, a server that refused): what the server said.
    Failed { error: String },
}

/// What the chat service says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "said", rename_all = "camelCase")]
pub enum ChatSaid {
    /// The chat program isn't installed beside Promail (or wouldn't start): why.
    Missing { why: String },
    /// An account's state.
    Account { account: String, state: ChatAccountState },
    /// The account's chats, newest first (pinned ones first of all).
    Chats { account: String, chats: Vec<ChatEntry> },
    /// The open chat: what it is and its messages, oldest first.
    Messages { account: String, chat: u32, info: ChatInfo, messages: Vec<ChatMessage> },
    /// A chat made or joined: to be shown.
    Opened { account: String, chat: u32 },
    /// The invitation link asked for.
    Invite { account: String, chat: Option<u32>, link: String },
    /// Something asked couldn't be done: why.
    Failed { account: String, error: String },
    /// A message came: for a notification.
    Incoming { account: String, chat: u32, from: String, text: String },
}

/// A chat in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatEntry {
    pub id: u32,
    pub name: String,
    /// Its picture's file, when it has one.
    pub avatar: Option<String>,
    /// Its colour, `#rrggbb`.
    pub color: String,
    /// Who said the last thing (`Me`, a name), and what.
    pub prefix: String,
    pub summary: String,
    /// When the last message came, in Unix seconds (0: none).
    pub time: i64,
    pub unread: u32,
    pub group: bool,
    pub encrypted: bool,
    /// Someone new wrote: accept or block.
    pub request: bool,
    pub muted: bool,
    pub pinned: bool,
    pub archived: bool,
    /// The chat with oneself ("Saved messages"), and Delta Chat's own messages to the user.
    pub self_talk: bool,
    pub device: bool,
    /// The other person's address, in a chat with one person (to find their photo).
    pub address: String,
}

/// Someone in a chat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatMember {
    pub name: String,
    pub address: String,
}

/// The open chat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatInfo {
    pub id: u32,
    pub name: String,
    pub color: String,
    pub group: bool,
    pub encrypted: bool,
    pub request: bool,
    pub can_send: bool,
    pub members: Vec<ChatMember>,
    /// The other person's address, in a chat with one person.
    pub address: String,
}

/// Where a message sent is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChatState {
    /// Received (not one of the user's).
    #[default]
    In,
    /// On its way.
    Pending,
    /// Sent to the server.
    Delivered,
    /// Read by the other side (a read receipt came).
    Read,
    Failed,
}

impl ChatState {
    /// From Delta Chat's message state (`DC_STATE_*`).
    pub fn from_dc(state: u32) -> ChatState {
        match state {
            18..=20 => ChatState::Pending,
            24 => ChatState::Failed,
            26 => ChatState::Delivered,
            28 => ChatState::Read,
            _ => ChatState::In,
        }
    }
}

/// A file sent in a chat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatFile {
    pub name: String,
    /// Where Delta Chat keeps it.
    pub path: String,
    pub bytes: u64,
    pub mime: String,
    /// A picture (shown as one).
    pub image: bool,
}

/// A message in a chat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: u32,
    pub text: String,
    pub from_name: String,
    pub from_address: String,
    pub from_color: String,
    /// Written by the user.
    pub outgoing: bool,
    /// Said by the chat itself (someone added to a group, a name changed).
    pub info: bool,
    /// Unix seconds.
    pub time: i64,
    pub state: ChatState,
    pub file: Option<ChatFile>,
    /// Why it failed, when it did.
    pub error: Option<String>,
    pub encrypted: bool,
}

/// Whether a message is a chat message (Delta Chat's, Promail's, or another chat-over-email
/// app's): its header has `Chat-Version`.
pub fn is_chat_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("Chat-Version")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_from_delta_chat() {
        assert_eq!(ChatState::from_dc(10), ChatState::In);
        assert_eq!(ChatState::from_dc(16), ChatState::In);
        assert_eq!(ChatState::from_dc(20), ChatState::Pending);
        assert_eq!(ChatState::from_dc(24), ChatState::Failed);
        assert_eq!(ChatState::from_dc(26), ChatState::Delivered);
        assert_eq!(ChatState::from_dc(28), ChatState::Read);
    }

    #[test]
    fn work_and_said_go_through_json() {
        let w = ChatWork::Send { account: "a1".into(), chat: 12, text: "Olá".into() };
        let back: ChatWork = serde_json::from_value(serde_json::to_value(&w).unwrap()).unwrap();
        assert_eq!(back, w);
        let s = ChatSaid::Account { account: "a1".into(), state: ChatAccountState::Configuring { progress: 400 } };
        let back: ChatSaid = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        // A list kept before a field was added still reads.
        let e: ChatEntry = serde_json::from_value(serde_json::json!({"id": 3, "name": "Ana"})).unwrap();
        assert_eq!((e.id, e.name.as_str(), e.unread), (3, "Ana", 0));
    }
}
