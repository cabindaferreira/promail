//! Promail's chat in the session: what the chat service last said (each account's state and
//! chats, the open chat and its messages) and the work asked of it ([`Job::Chat`]). Nothing runs
//! until chat is wanted: the first time the Chat module is shown with chat on, the service is
//! started with the accounts; from then on (`prefs.chat_used`) it starts with Promail, so new
//! messages are counted and announced. Turned off, it's stopped, and mail views show chat
//! messages again.

use std::collections::BTreeMap;

use mailcraft_model::chat::{ChatAccountState, ChatEntry, ChatInfo, ChatMessage, ChatSaid, ChatWork};

use super::*;
use crate::Module;

/// What the session knows of chat.
#[derive(Clone, Debug, Default)]
pub struct Chats {
    /// The service was asked to start (this run).
    pub started: bool,
    /// The chat program isn't there, or stopped: why.
    pub missing: Option<String>,
    /// Each account's state, by its id.
    pub states: BTreeMap<String, ChatAccountState>,
    /// Each account's chats, by its id.
    pub chats: BTreeMap<String, Vec<ChatEntry>>,
    /// The account whose chats are shown (none: the first that chats).
    pub account: Option<String>,
    /// The chat open, and what the service said of it.
    pub open: Option<(String, u32)>,
    pub info: Option<ChatInfo>,
    pub messages: Vec<ChatMessage>,
    /// The invitation link last asked for: whose, and for which chat (none: to the user).
    pub invite: Option<(String, Option<u32>, String)>,
    /// What the last thing asked failed with.
    pub error: Option<String>,
    /// Messages come, for notifications: who from, and what.
    news: Vec<(String, String)>,
}

impl Chats {
    /// The open chat's entry in its account's list.
    pub fn open_entry(&self) -> Option<&ChatEntry> {
        let (a, c) = self.open.as_ref()?;
        self.chats.get(a)?.iter().find(|e| e.id == *c)
    }
}

impl Session {
    /// The account whose chats are shown: the one picked, else the first that chats (or is
    /// still getting ready to).
    pub fn chat_account(&self) -> Option<String> {
        let chats = |id: &str| !matches!(self.chat.states.get(id), Some(ChatAccountState::Unsupported { .. }));
        self.chat
            .account
            .clone()
            .filter(|a| self.account(a).is_some())
            .or_else(|| self.accounts.iter().map(|a| a.config.id.clone()).find(|id| chats(id) && self.chat.states.contains_key(id)))
            .or_else(|| self.accounts.iter().map(|a| a.config.id.clone()).find(|id| chats(id)))
    }

    /// Chat messages not read yet, in every account's chats but muted ones (for the bell and
    /// the Chat button's badge). None while chat is off.
    pub fn chat_unread(&self) -> u32 {
        if !self.prefs.chat {
            return 0;
        }
        self.chat.chats.values().flatten().filter(|c| !c.muted && !c.archived).map(|c| c.unread).sum()
    }

    /// Messages come since the last call, for notifications: who from, and what.
    pub fn take_chat_news(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.chat.news)
    }

    fn chat_job(&mut self, work: ChatWork) {
        self.jobs.push(Job::Chat { work });
    }

    /// Start the chat service with the accounts (again: accounts added since are set up).
    pub(crate) fn start_chat(&mut self) {
        if !self.prefs.chat {
            return;
        }
        self.chat.started = true;
        self.prefs.chat_used = true;
        let accounts = self.accounts.iter().map(|a| a.config.clone()).collect();
        self.chat_job(ChatWork::Start { accounts });
    }

    /// Called as each frame begins: chat once used starts with Promail.
    pub fn chat_tick(&mut self) {
        if self.prefs.chat && self.prefs.chat_used && !self.chat.started && !self.accounts.is_empty() {
            self.start_chat();
        }
    }

    /// The module shown changed (`from` to `self.module`): entering Chat starts it and shows the
    /// open chat's messages again (seen now); leaving it, they're no longer marked seen as they
    /// come.
    pub(crate) fn chat_module_changed(&mut self, from: Module) {
        if self.module == Module::Chat && from != Module::Chat {
            self.start_chat();
            if let Some((account, chat)) = self.chat.open.clone() {
                self.chat_job(ChatWork::Open { account, chat });
            }
        } else if from == Module::Chat && self.module != Module::Chat && self.chat.open.is_some() {
            self.chat_job(ChatWork::Close);
        }
    }

    /// Chat turned on or off. Off: the service stops, what it said is forgotten.
    pub(crate) fn set_chat(&mut self, on: bool) {
        if self.prefs.chat == on {
            return;
        }
        self.prefs.chat = on;
        if on {
            if self.module == Module::Chat {
                self.start_chat();
            }
        } else {
            if self.chat.started {
                self.chat_job(ChatWork::Stop);
            }
            self.chat = Chats::default();
        }
        // Mail views show chat messages again, or not.
        self.refresh_list();
    }

    /// The chat `chat` of `account` shown.
    pub(crate) fn open_chat(&mut self, account: String, chat: u32) {
        if self.chat.open.as_ref() != Some(&(account.clone(), chat)) {
            self.chat.info = None;
            self.chat.messages.clear();
        }
        // Read, as far as the list knows, at once.
        if let Some(e) = self.chat.chats.get_mut(&account).and_then(|l| l.iter_mut().find(|e| e.id == chat)) {
            e.unread = 0;
        }
        self.chat.account = Some(account.clone());
        self.chat.open = Some((account.clone(), chat));
        self.chat_job(ChatWork::Open { account, chat });
    }

    pub(crate) fn close_chat(&mut self) {
        if self.chat.open.take().is_some() {
            self.chat.info = None;
            self.chat.messages.clear();
            self.chat_job(ChatWork::Close);
        }
    }

    /// Work for the service about an account (`Send`, `NewChat`…): asked only once chat has
    /// started.
    pub(crate) fn chat_work(&mut self, work: ChatWork) -> Result<(), String> {
        if !self.prefs.chat {
            return Err("chat is turned off".into());
        }
        if !self.chat.started {
            self.start_chat();
        }
        self.chat.error = None;
        self.chat_job(work);
        Ok(())
    }

    /// What the chat service said.
    pub(crate) fn chat_said(&mut self, said: ChatSaid) {
        // Said after chat was turned off: nothing to keep.
        if !self.prefs.chat {
            return;
        }
        match said {
            ChatSaid::Missing { why } => {
                self.chat.missing = Some(why);
                // Asked again (the module shown again, accounts changed) tries again.
                self.chat.started = false;
            }
            ChatSaid::Account { account, state } => {
                self.chat.missing = None;
                self.chat.states.insert(account, state);
            }
            ChatSaid::Chats { account, mut chats } => {
                // The open chat is read as it's shown.
                if self.module == Module::Chat
                    && let Some((a, c)) = &self.chat.open
                    && *a == account
                    && let Some(e) = chats.iter_mut().find(|e| e.id == *c)
                {
                    e.unread = 0;
                }
                self.chat.chats.insert(account, chats);
            }
            ChatSaid::Messages { account, chat, info, messages } => {
                if self.chat.open == Some((account, chat)) {
                    self.chat.info = Some(info);
                    self.chat.messages = messages;
                }
            }
            ChatSaid::Opened { account, chat } => {
                self.module = Module::Chat;
                self.open_chat(account, chat);
            }
            ChatSaid::Invite { account, chat, link } => self.chat.invite = Some((account, chat, link)),
            ChatSaid::Failed { error, .. } => self.chat.error = Some(error),
            ChatSaid::Incoming { account, chat, from, text } => {
                let on_screen = self.module == Module::Chat && self.chat.open == Some((account, chat));
                if self.prefs.notify && !on_screen {
                    self.chat.news.push((from, text));
                    let excess = self.chat.news.len().saturating_sub(20);
                    self.chat.news.drain(..excess);
                }
            }
        }
    }
}
