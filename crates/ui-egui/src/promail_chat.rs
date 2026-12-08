//! Promail's Chat module: conversations over email (Delta Chat's core, `mailcraft-net`'s
//! `chat`). The side pane lists the account's chats (contact requests first), the main pane
//! shows the open one as bubbles with a box to write in, or a card to start a chat, a group, or
//! to share and use invitation links. What's shown is what the chat service last said
//! (`Session::chat`); what's asked goes through commands (`chat.*`), so agents can do the same.

use std::collections::HashMap;
use std::path::PathBuf;

use egui::{Align, Color32, Key, Layout, Margin, Modifiers, RichText, Sense, Ui, vec2};
use mailcraft_engine::Session;
use mailcraft_engine::model::chat::{ChatAccountState, ChatEntry, ChatMessage, ChatState};
use mailcraft_engine::model::dates;
use serde_json::json;

use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::{Action, UiState, widgets};

/// What the Chat module keeps between frames: the search, what's being written in each chat,
/// and the card open in the main pane.
#[derive(Default)]
pub struct ChatUi {
    /// The top bar's search, in Chat.
    pub(crate) query: String,
    drafts: HashMap<(String, u32), String>,
    pub(crate) panel: Option<Panel>,
    /// New chat: one person or a group.
    group: bool,
    address: String,
    name: String,
    group_name: String,
    members: String,
    /// An invitation link pasted to join.
    link: String,
    /// The chat whose deletion is being confirmed.
    deleting: Option<u32>,
}

/// A card in the main pane, over the open chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    New,
    Invite,
}

/// `#rrggbb` as a colour.
fn hex(s: &str) -> Option<Color32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// A chat's picture: the person's photo (from the contacts, or found on the internet) in a chat
/// with one person, else a circle in the chat's colour with its initials.
fn avatar(ui: &Ui, s: &Session, t: &Tokens, center: egui::Pos2, radius: f32, name: &str, address: &str, color: &str) {
    let letters = crate::promail_topbar::initials(name, address);
    let fill = hex(color).unwrap_or_else(|| theme::avatar_color(if address.is_empty() { name } else { address }, t.dark));
    if address.is_empty() {
        widgets::avatar(ui, center, radius, &letters, fill);
    } else {
        crate::photos::avatar(ui, s, center, radius, address, &letters, fill);
    }
}

/// The account whose chats are shown, and the chat open in it.
fn open(s: &Session) -> Option<(String, u32)> {
    s.chat.open.clone().filter(|(a, _)| Some(a) == s.chat_account().as_ref())
}

/// The accounts that chat (or may, once ready), for the account picker.
fn chatting_accounts(s: &Session) -> Vec<(String, String)> {
    s.accounts
        .iter()
        .filter(|a| !matches!(s.chat.states.get(&a.config.id), Some(ChatAccountState::Unsupported { .. })))
        .map(|a| (a.config.id.clone(), a.config.email.clone()))
        .collect()
}

/// The side pane: the account picker, the chats.
pub fn nav(s: &Session, st: &mut UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tl!("Chat")).font(theme::semibold(crate::sizes::BODY + 3.0)).color(t.text));
        ui.with_layout(crate::bidi::row_from_end(Align::Center), |ui| {
            if s.prefs.chat && widgets::tiny_icon_button(ui, Icon::Plus, "New chat", &t).clicked() {
                st.chat.panel = Some(Panel::New);
            }
            if s.prefs.chat && widgets::tiny_icon_button(ui, Icon::Link, "Invitation link", &t).clicked() {
                open_invite(s, st, None, acts);
            }
        });
    });
    ui.add_space(4.0);
    if !s.prefs.chat {
        ui.label(RichText::new(tl!("Chat is turned off.")).color(t.faint));
        return;
    }
    let Some(account) = s.chat_account() else {
        ui.label(RichText::new(tl!("No account can chat.")).color(t.faint));
        return;
    };
    let accounts = chatting_accounts(s);
    if accounts.len() > 1 {
        let shown = accounts.iter().find(|(id, _)| *id == account).map_or(account.as_str(), |(_, e)| e.as_str()).to_string();
        egui::ComboBox::from_id_salt("chat-account").width(ui.available_width() - 4.0).selected_text(shown).show_ui(ui, |ui| {
            for (id, email) in &accounts {
                if ui.selectable_label(*id == account, email).clicked() {
                    acts.push(Action::Run("chat.account", json!({"account": id})));
                }
            }
        });
        ui.add_space(4.0);
    }
    let q = st.chat.query.trim().to_lowercase();
    let all = s.chat.chats.get(&account).map(Vec::as_slice).unwrap_or_default();
    let shown: Vec<&ChatEntry> = all
        .iter()
        .filter(|c| !c.archived)
        .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.summary.to_lowercase().contains(&q) || c.address.to_lowercase().contains(&q))
        .collect();
    if shown.is_empty() {
        let text = if !q.is_empty() {
            tl!("No chat matches.")
        } else if matches!(s.chat.states.get(&account), Some(ChatAccountState::Ready)) {
            tl!("No chats yet.")
        } else {
            tl!("Connecting…")
        };
        ui.label(RichText::new(text).color(t.faint));
        return;
    }
    let opened = open(s).map(|(_, c)| c);
    egui::ScrollArea::vertical().auto_shrink(false).id_salt("chat-list").show(ui, |ui| {
        let requests: Vec<&&ChatEntry> = shown.iter().filter(|c| c.request).collect();
        if !requests.is_empty() {
            ui.label(RichText::new(tl!("Contact requests")).font(theme::semibold(crate::sizes::CAPTION)).color(t.accent));
            for c in requests {
                row(ui, s, &t, &account, c, opened == Some(c.id), acts);
            }
            ui.add_space(6.0);
        }
        for c in shown.iter().filter(|c| !c.request) {
            row(ui, s, &t, &account, c, opened == Some(c.id), acts);
        }
    });
}

/// A chat in the list: its picture, name and time, its last message, how many aren't read.
fn row(ui: &mut Ui, s: &Session, t: &Tokens, account: &str, c: &ChatEntry, on: bool, acts: &mut Vec<Action>) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 54.0), Sense::click());
    let name = if c.name.trim().is_empty() { c.address.as_str() } else { c.name.as_str() };
    widgets::named(ui, &resp, name, true, Some(on));
    if on || resp.hovered() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS + 2), if on { t.accent_soft } else { t.hover_row });
    }
    avatar(ui, s, t, egui::pos2(r.left() + 26.0, r.center().y), 18.0, name, &c.address, &c.color);
    let x = r.left() + 52.0;
    let time = if c.time > 0 { crate::i18n::date(&dates::list_time(c.time, &s.clock)) } else { String::new() };
    let time_g = ui.painter().layout_no_wrap(time, theme::regular(crate::sizes::CAPTION), t.faint);
    let time_w = time_g.size().x;
    ui.painter().galley(egui::pos2(r.right() - 6.0 - time_w, r.top() + 9.0), time_g, t.faint);
    let font = if c.unread > 0 { theme::semibold(crate::sizes::BODY) } else { theme::regular(crate::sizes::BODY) };
    let name_g = widgets::one_line(ui, name, font, t.text, (r.right() - x - time_w - 14.0).max(20.0));
    ui.painter().galley(egui::pos2(x, r.top() + 8.0), name_g, t.text);
    let summary = if c.request {
        tl!("Contact request").to_string()
    } else if c.prefix.trim().is_empty() {
        c.summary.clone()
    } else {
        format!("{}: {}", c.prefix, c.summary)
    };
    let badge_w = if c.unread > 0 { 26.0 } else { 0.0 };
    let ink = if c.request { t.accent } else { t.dim };
    let sum_g = widgets::one_line(ui, &summary, theme::regular(crate::sizes::CAPTION + 1.0), ink, (r.right() - x - badge_w - 8.0).max(20.0));
    ui.painter().galley(egui::pos2(x, r.top() + 29.0), sum_g, ink);
    if c.unread > 0 {
        let text = if c.unread > 99 { "99+".to_string() } else { c.unread.to_string() };
        let fill = if c.muted { t.faint } else { t.accent };
        let b = egui::Rect::from_center_size(egui::pos2(r.right() - 16.0, r.top() + 36.0), vec2(if c.unread > 9 { 24.0 } else { 18.0 }, 18.0));
        ui.painter().rect_filled(b, 9.0, fill);
        ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, text, theme::semibold(crate::sizes::CAPTION - 1.5), Color32::WHITE);
    }
    if c.pinned {
        icons::paint(ui.painter(), egui::Rect::from_min_size(egui::pos2(r.right() - 20.0, r.top() + 30.0 - if c.unread > 0 { 18.0 } else { 0.0 }), vec2(11.0, 11.0)), Icon::Pin, t.faint);
    }
    if resp.clicked() {
        acts.push(Action::Run("chat.open", json!({"account": account, "chat": c.id})));
    }
}

/// Ask for the invitation link (to the user, or to a group) and show it.
fn open_invite(s: &Session, st: &mut UiState, chat: Option<u32>, acts: &mut Vec<Action>) {
    st.chat.panel = Some(Panel::Invite);
    if let Some(account) = s.chat_account() {
        acts.push(Action::Run("chat.invite", json!({"account": account, "chat": chat})));
    }
}

/// The main pane.
pub fn show(s: &Session, st: &mut UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    if !s.prefs.chat {
        return off(ui, &t, acts);
    }
    if s.accounts.is_empty() {
        return widgets::empty_state(ui, &t, Icon::Chat, tl!("Add an email account to start chatting."));
    }
    if let Some(why) = &s.chat.missing {
        return missing(ui, &t, why, acts);
    }
    match st.chat.panel {
        Some(Panel::New) => return new_chat(s, st, ui, acts),
        Some(Panel::Invite) => return invite(s, st, ui, acts),
        None => {}
    }
    let Some(account) = s.chat_account() else {
        return widgets::empty_state(ui, &t, Icon::Chat, tl!("No account can chat."));
    };
    let email = s.account(&account).map(|a| a.config.email.clone()).unwrap_or_default();
    match s.chat.states.get(&account) {
        Some(ChatAccountState::Unsupported { why }) => return notice_card(ui, &t, Icon::Info, &tf!("{email} can't chat", email = email), tl!(why.as_str()), None, acts),
        Some(ChatAccountState::Failed { error }) => {
            return notice_card(ui, &t, Icon::Warning, &tf!("Chat couldn't sign in to {email}", email = email), error, Some(("Try again", "chat.start")), acts);
        }
        Some(ChatAccountState::Configuring { progress }) => return connecting(ui, &t, &email, *progress),
        None => return connecting(ui, &t, &email, 0),
        Some(ChatAccountState::Ready) => {}
    }
    match open(s) {
        Some((account, chat)) => conversation(s, st, ui, &account, chat, acts),
        None => welcome(ui, &t, s, st, acts),
    }
}

fn off(ui: &mut Ui, t: &Tokens, acts: &mut Vec<Action>) {
    centered_card(ui, t, |ui| {
        big_icon(ui, t, Icon::Chat);
        ui.label(RichText::new(tl!("Chat is turned off")).font(theme::semibold(crate::sizes::BODY + 3.0)).color(t.text));
        ui.add_space(6.0);
        ui.label(RichText::new(tl!("Turn it on to chat with anyone over email, from your own mailbox.")).color(t.dim));
        ui.add_space(12.0);
        if widgets::primary_button(ui, "Turn on chat", t, true).clicked() {
            acts.push(Action::Run("chat.enabled", json!({"on": true})));
        }
    });
}

fn missing(ui: &mut Ui, t: &Tokens, why: &str, acts: &mut Vec<Action>) {
    centered_card(ui, t, |ui| {
        big_icon(ui, t, Icon::Warning);
        ui.label(RichText::new(tl!("Chat isn't available")).font(theme::semibold(crate::sizes::BODY + 3.0)).color(t.text));
        ui.add_space(6.0);
        ui.label(RichText::new(tl!("The chat component wasn't found or stopped. Installing Promail again puts it back.")).color(t.dim));
        ui.add_space(4.0);
        ui.label(RichText::new(why).color(t.faint).size(crate::sizes::CAPTION));
        ui.add_space(12.0);
        if widgets::secondary_button(ui, "Try again", t, true).clicked() {
            acts.push(Action::Run("chat.start", json!({})));
        }
    });
}

fn connecting(ui: &mut Ui, t: &Tokens, email: &str, progress: u16) {
    centered_card(ui, t, |ui| {
        big_icon(ui, t, Icon::Sync);
        ui.label(RichText::new(tf!("Connecting chat to {email}…", email = email)).font(theme::semibold(crate::sizes::BODY + 1.0)).color(t.text));
        ui.add_space(8.0);
        ui.add(egui::ProgressBar::new(f32::from(progress.min(1000)) / 1000.0).desired_width(260.0).fill(t.accent));
        ui.add_space(6.0);
        ui.label(RichText::new(tl!("Chat signs in to your mailbox with the same servers and password as your email.")).color(t.faint).size(crate::sizes::CAPTION));
    });
}

fn notice_card(ui: &mut Ui, t: &Tokens, icon: Icon, title: &str, text: &str, button: Option<(&'static str, &'static str)>, acts: &mut Vec<Action>) {
    centered_card(ui, t, |ui| {
        big_icon(ui, t, icon);
        ui.label(RichText::new(title).font(theme::semibold(crate::sizes::BODY + 2.0)).color(t.text));
        ui.add_space(6.0);
        ui.label(RichText::new(text).color(t.dim));
        if let Some((label, cmd)) = button {
            ui.add_space(12.0);
            if widgets::secondary_button(ui, label, t, true).clicked() {
                acts.push(Action::Run(cmd, json!({})));
            }
        }
    });
}

fn big_icon(ui: &mut Ui, t: &Tokens, icon: Icon) {
    let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 32.0, t.accent_soft);
    icons::paint(ui.painter(), icons::centered(r, 30.0), icon, t.accent);
    ui.add_space(10.0);
}

/// A card in the middle of the pane, its lines centred.
fn centered_card(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().id_salt("chat-card").auto_shrink(false).show(ui, |ui| {
        ui.add_space((ui.available_height() * 0.12).max(16.0));
        ui.vertical_centered(|ui| {
            let w = ui.available_width().min(460.0);
            egui::Frame::new().fill(t.surface).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 4)).inner_margin(Margin::same(24)).show(ui, |ui| {
                ui.set_width(w - 48.0);
                ui.vertical_centered(add);
            });
        });
    });
}

/// No chat open: what chat is, and how to start.
fn welcome(ui: &mut Ui, t: &Tokens, s: &Session, st: &mut UiState, acts: &mut Vec<Action>) {
    centered_card(ui, t, |ui| {
        big_icon(ui, t, Icon::Chat);
        ui.label(RichText::new(tl!("Chat over email")).font(theme::semibold(crate::sizes::BODY + 4.0)).color(t.text));
        ui.add_space(8.0);
        ui.label(RichText::new(tl!("Chat with anyone who has an email address: messages travel as email, from your own mailbox.")).color(t.dim));
        ui.add_space(4.0);
        ui.label(RichText::new(tl!("Colleagues can chat from their phones too, with the Delta Chat app and the same email address.")).color(t.dim));
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            let w = 280.0;
            ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
            if widgets::pill_button(ui, Icon::Plus, "New chat", t).clicked() {
                st.chat.panel = Some(Panel::New);
            }
            if widgets::pill_button(ui, Icon::Link, "Invitation link", t).clicked() {
                open_invite(s, st, None, acts);
            }
        });
    });
}

/// The open chat: who it's with, its messages, the box to write in.
fn conversation(s: &Session, st: &mut UiState, ui: &mut Ui, account: &str, chat: u32, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let entry = s.chat.open_entry();
    let info = s.chat.info.as_ref().filter(|i| i.id == chat);
    let name = info.map(|i| i.name.clone()).or_else(|| entry.map(|e| e.name.clone())).unwrap_or_default();
    let address = info.map(|i| i.address.clone()).or_else(|| entry.map(|e| e.address.clone())).unwrap_or_default();
    let color = info.map(|i| i.color.clone()).or_else(|| entry.map(|e| e.color.clone())).unwrap_or_default();
    let group = info.map_or_else(|| entry.is_some_and(|e| e.group), |i| i.group);
    let encrypted = info.map_or_else(|| entry.is_some_and(|e| e.encrypted), |i| i.encrypted);
    let request = info.map_or_else(|| entry.is_some_and(|e| e.request), |i| i.request);
    // Its header.
    egui::Panel::top("chat-header").show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin::symmetric(12, 8))).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            avatar(ui, s, &t, r.center(), 20.0, &name, if group { "" } else { &address }, &color);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&name).font(theme::semibold(crate::sizes::BODY + 2.0)).color(t.text));
                    if encrypted {
                        let (r, resp) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        icons::paint(ui.painter(), r, Icon::Lock, t.ok);
                        resp.on_hover_text(tl!("End-to-end encrypted"));
                    }
                });
                let sub = match info {
                    Some(i) if group => tf!("{n} members", n = i.members.len() + 1),
                    _ if group => String::new(),
                    _ => address.clone(),
                };
                ui.label(RichText::new(sub).color(t.dim).size(crate::sizes::CAPTION));
            });
            ui.with_layout(crate::bidi::row_from_end(Align::Center), |ui| {
                if widgets::icon_action(ui, Icon::Delete, "Delete the chat", &t).clicked() {
                    st.chat.deleting = Some(chat);
                }
                if group && widgets::icon_action(ui, Icon::Link, "Invitation link to the group", &t).clicked() {
                    open_invite(s, st, Some(chat), acts);
                }
            });
        });
        if st.chat.deleting == Some(chat) {
            ui.add_space(6.0);
            band(ui, &t, |ui| {
                ui.label(RichText::new(tl!("Delete this chat and its messages from this computer?")).color(t.text));
                ui.with_layout(crate::bidi::row_from_end(Align::Center), |ui| {
                    if widgets::secondary_button(ui, "Cancel", &t, true).clicked() {
                        st.chat.deleting = None;
                    }
                    if widgets::dialog_button(ui, widgets::ButtonKind::Danger, "Delete", &t, true).clicked() {
                        st.chat.deleting = None;
                        acts.push(Action::Run("chat.delete", json!({"account": account, "chat": chat})));
                    }
                });
            });
        }
        if request {
            ui.add_space(6.0);
            band(ui, &t, |ui| {
                ui.label(RichText::new(tl!("Someone new wrote to you. Accept to reply, or block them.")).color(t.text));
                ui.with_layout(crate::bidi::row_from_end(Align::Center), |ui| {
                    if widgets::secondary_button(ui, "Block", &t, true).clicked() {
                        acts.push(Action::Run("chat.block", json!({"account": account, "chat": chat})));
                    }
                    if widgets::primary_button(ui, "Accept", &t, true).clicked() {
                        acts.push(Action::Run("chat.accept", json!({"account": account, "chat": chat})));
                    }
                });
            });
        }
    });
    // The box to write in, at the bottom.
    let can_send = info.is_none_or(|i| i.can_send) && !request;
    egui::Panel::bottom("chat-composer").show_separator_line(false).frame(egui::Frame::new().inner_margin(Margin::symmetric(12, 10))).show(ui, |ui| {
        if s.chat.error.is_some() {
            if let Some(e) = &s.chat.error {
                ui.label(RichText::new(tf!("Not sent: {error}", error = e)).color(t.danger).size(crate::sizes::CAPTION));
            }
            ui.add_space(4.0);
        }
        ui.add_enabled_ui(can_send, |ui| composer(ui, st, &t, account, chat, acts));
    });
    // The messages, the newest at the bottom.
    egui::ScrollArea::vertical().id_salt(("chat-messages", chat)).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
        ui.add_space(8.0);
        if s.chat.messages.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                let text = if info.is_none() { tl!("Loading…") } else { tl!("No messages yet. Say hello!") };
                ui.label(RichText::new(text).color(t.faint));
            });
        }
        let mut day = None;
        for m in &s.chat.messages {
            let d = s.clock.local_day(m.time);
            if day != Some(d) {
                day = Some(d);
                day_separator(ui, &t, s, d);
            }
            message(ui, s, &t, m, group, acts);
        }
        ui.add_space(8.0);
    });
}

/// A band across the header, for a question to answer.
fn band(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(t.accent_soft).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS)).inner_margin(Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(add);
    });
}

fn day_separator(ui: &mut Ui, t: &Tokens, s: &Session, day: i64) {
    let today = dates::today(&s.clock);
    let text = match today - day {
        0 => tl!("Today").to_string(),
        1 => tl!("Yesterday").to_string(),
        _ => crate::i18n::date(&dates::day_short(day, &s.clock)),
    };
    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        egui::Frame::new().fill(t.hover).corner_radius(10.0).inner_margin(Margin::symmetric(10, 3)).show(ui, |ui| {
            ui.label(RichText::new(text).color(t.dim).size(crate::sizes::CAPTION));
        });
    });
    ui.add_space(6.0);
}

/// A message: a bubble, the user's on the right in the accent colour, others' on the left; what
/// the chat itself says, centred and small.
fn message(ui: &mut Ui, s: &Session, t: &Tokens, m: &ChatMessage, group: bool, acts: &mut Vec<Action>) {
    if m.info {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(&m.text).color(t.faint).size(crate::sizes::CAPTION).italics());
        });
        ui.add_space(4.0);
        return;
    }
    let max_w = (ui.available_width() * 0.72).max(160.0);
    let (fill, ink, dim) = if m.outgoing { (t.accent, t.on_accent, t.on_accent.gamma_multiply(0.8)) } else { (t.surface, t.text, t.faint) };
    let rtl = crate::i18n::current().rtl();
    let layout = if m.outgoing != rtl { Layout::right_to_left(Align::Min) } else { Layout::left_to_right(Align::Min) };
    ui.with_layout(layout, |ui| {
        ui.add_space(12.0);
        if !m.outgoing && group {
            let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
            avatar(ui, s, t, r.center(), 14.0, &m.from_name, &m.from_address, &m.from_color);
        }
        let corner = egui::CornerRadius { nw: 14, ne: 14, sw: if m.outgoing { 14 } else { 4 }, se: if m.outgoing { 4 } else { 14 } };
        let edge = if m.outgoing || t.dark { egui::Stroke::NONE } else { egui::Stroke::new(1.0, t.border) };
        egui::Frame::new().fill(fill).stroke(edge).corner_radius(corner).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_max_width(max_w);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                if !m.outgoing && group {
                    let c = hex(&m.from_color).unwrap_or(t.accent);
                    ui.label(RichText::new(&m.from_name).font(theme::semibold(crate::sizes::CAPTION)).color(c));
                }
                if let Some(f) = &m.file {
                    file_chip(ui, t, f, m.outgoing, acts);
                }
                if !m.text.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&m.text).color(ink).size(crate::sizes::BODY)).wrap().selectable(true));
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::panes::calendar::hm(m.time, s)).color(dim).size(crate::sizes::CAPTION - 1.0));
                    if m.outgoing {
                        let (icon, tip) = match m.state {
                            ChatState::Pending => (Icon::Clock, tl!("Sending…")),
                            ChatState::Delivered => (Icon::Done, tl!("Sent")),
                            ChatState::Read => (Icon::CheckCheck, tl!("Read")),
                            ChatState::Failed => (Icon::Warning, tl!("Not sent")),
                            ChatState::In => (Icon::Done, tl!("Sent")),
                        };
                        let (r, resp) = ui.allocate_exact_size(vec2(13.0, 13.0), Sense::hover());
                        icons::paint(ui.painter(), r, icon, if m.state == ChatState::Failed { t.warn } else { dim });
                        let tip = match &m.error {
                            Some(e) => format!("{tip}: {e}"),
                            None => tip.to_string(),
                        };
                        resp.on_hover_text(tip);
                    }
                });
            });
        });
    });
    ui.add_space(4.0);
}

/// A file in a message: its name and size, opened with a click.
fn file_chip(ui: &mut Ui, t: &Tokens, f: &mailcraft_engine::model::chat::ChatFile, outgoing: bool, acts: &mut Vec<Action>) {
    let ink = if outgoing { t.on_accent } else { t.text };
    let fill = if outgoing { Color32::from_white_alpha(36) } else { t.hover };
    let resp = egui::Frame::new()
        .fill(fill)
        .corner_radius(8.0)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icons::paint(ui.painter(), r, if f.image { Icon::Image } else { Icon::File }, ink);
                ui.vertical(|ui| {
                    ui.label(RichText::new(widgets::shorten(&f.name, 40)).color(ink).size(crate::sizes::BODY - 1.0));
                    if f.bytes > 0 {
                        ui.label(RichText::new(widgets::human_bytes(f.bytes)).color(ink.gamma_multiply(0.75)).size(crate::sizes::CAPTION - 1.0));
                    }
                });
            });
        })
        .response
        .interact(Sense::click());
    widgets::named(ui, &resp, &f.name, true, None);
    if resp.on_hover_text(tl!("Open the file")).clicked() {
        acts.push(Action::ChatOpenFile(PathBuf::from(&f.path)));
    }
    ui.add_space(4.0);
}

/// The box to write in: Enter sends, Shift+Enter starts a new line; the paperclip sends a file.
fn composer(ui: &mut Ui, st: &mut UiState, t: &Tokens, account: &str, chat: u32, acts: &mut Vec<Action>) {
    let id = egui::Id::unique("chat-composer").with((account, chat));
    let enter = ui.memory(|m| m.has_focus(id)) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let draft = st.chat.drafts.entry((account.to_string(), chat)).or_default();
    let mut send = enter;
    egui::Frame::new().fill(t.surface).stroke(egui::Stroke::new(1.0, t.border)).corner_radius(20.0).inner_margin(Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            if widgets::icon_action(ui, Icon::Attach, "Send a file", t).clicked() {
                acts.push(Action::ChatAttach { account: account.to_string(), chat });
            }
            let w = (ui.available_width() - 40.0).max(60.0);
            ui.add(
                widgets::text_area(draft)
                    .id(id)
                    .desired_rows(1)
                    .desired_width(w)
                    .frame(egui::Frame::NONE)
                    .hint_text(tl!("Write a message… (Enter sends, Shift+Enter: new line)"))
                    .text_color(t.text),
            );
            let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
            widgets::named(ui, &resp, tl!("Send"), true, None);
            let ready = !draft.trim().is_empty();
            ui.painter().circle_filled(r.center(), 16.0, if ready { t.accent } else { t.hover });
            icons::paint(ui.painter(), icons::centered(r, 16.0), Icon::Sent, if ready { t.on_accent } else { t.faint });
            if resp.on_hover_text(tl!("Send")).clicked() {
                send = true;
            }
        });
    });
    if send && !draft.trim().is_empty() {
        acts.push(Action::Run("chat.send", json!({"account": account, "chat": chat, "text": draft.trim_end()})));
        draft.clear();
        ui.memory_mut(|m| m.request_focus(id));
    }
}

/// The card to start a chat: with one person by address (people from the contacts offered as
/// it's typed), or a group.
fn new_chat(s: &Session, st: &mut UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let c = &mut st.chat;
    let mut close = false;
    card_top(ui, &t, |ui| {
        ui.label(RichText::new(tl!("New chat")).font(theme::semibold(crate::sizes::BODY + 4.0)).color(t.text));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.selectable_label(!c.group, tl!("One person")).clicked() {
                c.group = false;
            }
            if ui.selectable_label(c.group, tl!("Group")).clicked() {
                c.group = true;
            }
        });
        ui.add_space(8.0);
        let ok = if c.group {
            ui.label(RichText::new(tl!("Group name")).color(t.dim));
            ui.add(widgets::line_edit(&mut c.group_name).desired_width(ui.available_width()));
            ui.add_space(6.0);
            ui.label(RichText::new(tl!("Members' email addresses, separated by commas")).color(t.dim));
            ui.add(widgets::text_area(&mut c.members).desired_rows(3).desired_width(ui.available_width()));
            !c.group_name.trim().is_empty() && c.members.contains('@')
        } else {
            ui.label(RichText::new(tl!("Email address")).color(t.dim));
            let resp = ui.add(widgets::line_edit(&mut c.address).desired_width(ui.available_width()));
            // People from the address book, as it's typed.
            let typed = c.address.trim().to_string();
            if typed.chars().count() >= 2 && (resp.has_focus() || !typed.contains('@')) {
                let mut offered = 0;
                for p in s.people(&typed) {
                    for e in &p.card.emails {
                        if offered >= 5 || e.value.eq_ignore_ascii_case(&typed) {
                            continue;
                        }
                        offered += 1;
                        if ui.selectable_label(false, format!("{} <{}>", p.card.display(), e.value)).clicked() {
                            c.address = e.value.clone();
                            c.name = p.card.display().to_string();
                        }
                    }
                }
            }
            ui.add_space(6.0);
            ui.label(RichText::new(tl!("Name (optional)")).color(t.dim));
            ui.add(widgets::line_edit(&mut c.name).desired_width(ui.available_width()));
            c.address.contains('@')
        };
        ui.add_space(8.0);
        ui.label(RichText::new(tl!("Anyone with an email address gets your messages: in Delta Chat or Promail as a chat, elsewhere as an ordinary email.")).color(t.faint).size(crate::sizes::CAPTION));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if widgets::primary_button(ui, "Start chat", &t, ok).clicked() {
                let account = s.chat_account();
                if c.group {
                    acts.push(Action::Run("chat.newGroup", json!({"account": account, "name": c.group_name.trim(), "members": c.members})));
                } else {
                    acts.push(Action::Run("chat.new", json!({"account": account, "address": c.address.trim(), "name": c.name.trim()})));
                }
                close = true;
            }
            if widgets::secondary_button(ui, "Cancel", &t, true).clicked() {
                close = true;
            }
        });
    });
    if close {
        let keep_group = c.group;
        *c = ChatUi { query: std::mem::take(&mut c.query), drafts: std::mem::take(&mut c.drafts), group: keep_group, ..ChatUi::default() };
    }
}

/// The card with the invitation link to share, and a box to join with someone else's.
fn invite(s: &Session, st: &mut UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let c = &mut st.chat;
    let mut close = false;
    card_top(ui, &t, |ui| {
        ui.label(RichText::new(tl!("Invitation link")).font(theme::semibold(crate::sizes::BODY + 4.0)).color(t.text));
        ui.add_space(6.0);
        ui.label(RichText::new(tl!("Share this link to chat with end-to-end encryption. It opens in Delta Chat, on a phone or a computer, or in Promail.")).color(t.dim));
        ui.add_space(8.0);
        match &s.chat.invite {
            Some((_, _, link)) => {
                let mut shown = link.clone();
                ui.add(widgets::line_edit(&mut shown).desired_width(ui.available_width()).interactive(true));
                ui.add_space(4.0);
                if widgets::primary_button(ui, "Copy the link", &t, true).clicked() {
                    ui.ctx().copy_text(link.clone());
                    acts.push(Action::Notice(tl!("The link is copied.").to_string()));
                }
            }
            None => {
                ui.label(RichText::new(tl!("Getting the link…")).color(t.faint));
            }
        }
        ui.add_space(16.0);
        ui.label(RichText::new(tl!("Got a link from someone? Paste it here to chat with them.")).color(t.dim));
        ui.add(widgets::line_edit(&mut c.link).desired_width(ui.available_width()));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ok = c.link.trim().len() > 20;
            if widgets::primary_button(ui, "Join", &t, ok).clicked() {
                acts.push(Action::Run("chat.join", json!({"account": s.chat_account(), "link": c.link.trim()})));
                close = true;
            }
            if widgets::secondary_button(ui, "Close", &t, true).clicked() {
                close = true;
            }
        });
    });
    if close {
        c.panel = None;
        c.link.clear();
    }
}

/// A card at the top of the main pane.
fn card_top(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().id_salt("chat-panel").auto_shrink(false).show(ui, |ui| {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            let w = ui.available_width().min(520.0);
            egui::Frame::new().fill(t.surface).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 4)).inner_margin(Margin::same(22)).show(ui, |ui| {
                ui.set_width(w - 44.0);
                ui.with_layout(Layout::top_down(Align::Min), add);
            });
        });
    });
}

/// Chat's buttons on the ribbon: New chat, the invitation link.
pub fn ribbon(s: &Session, st: &mut UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let on = s.prefs.chat && !s.accounts.is_empty();
    if widgets::accent_button(ui, Icon::Chat, "New chat", &t, on).clicked() {
        st.chat.panel = Some(Panel::New);
    }
    widgets::group_sep(ui, &t);
    if widgets::tool_button(ui, Icon::Link, "Invitation link", &t, on).clicked() {
        open_invite(s, st, None, acts);
    }
}

/// Unread chat messages in the bell's menu: one line opening Chat.
pub fn bell_line(ui: &mut Ui, s: &Session, acts: &mut Vec<Action>) {
    let n = s.chat_unread();
    if !s.prefs.chat || !s.prefs.chat_used {
        return;
    }
    let text = if n == 0 { tl!("No unread chat messages").to_string() } else { tf!("Unread chat messages: {n}", n = n) };
    if ui.add(egui::Button::new(text).frame(false).min_size(vec2(ui.available_width(), 24.0))).clicked() {
        acts.push(Action::Run("view.chat", json!({})));
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::hex;

    #[test]
    fn colours_from_delta_chat() {
        assert_eq!(hex("#ff8000"), Some(egui::Color32::from_rgb(255, 128, 0)));
        assert_eq!(hex("00ff00"), Some(egui::Color32::from_rgb(0, 255, 0)));
        assert_eq!(hex("#fff"), None);
        assert_eq!(hex(""), None);
    }
}
