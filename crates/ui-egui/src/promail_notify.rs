//! Promail: what a new mail notification says. Each message has its own, with who wrote, the
//! subject, its first words and the mailbox it came to; many at once are summed up in one. And
//! the mail part of the bell in the top bar, and the settings of when mail is announced.
//!
//! Promail's own words are Portuguese, as in the rest of its own parts.

use egui::{RichText, Ui, vec2};
use promail_engine::Session;
use promail_engine::model::{MessageKey, Summary};
use serde_json::json;

use crate::Action;
use crate::theme::Tokens;

/// This many at once have a notification each; more are summed up in one.
const EACH: usize = 3;
/// The most letters of a message's first words shown.
const PREVIEW: usize = 140;

/// A new mail notification.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MailNote {
    /// Who wrote, or how many messages came.
    pub title: String,
    /// The subject, or whom they're from.
    pub subject: String,
    /// The message's first words (empty: not shown).
    pub preview: String,
    /// The mailbox it came to, when there are several.
    pub mailbox: String,
    /// The message a click shows.
    pub opens: Option<MessageKey>,
    /// It's about that message alone: it can be answered and marked read from the notification.
    pub one: bool,
    /// With a sound.
    pub sound: bool,
    /// Which: one of Promail's own ([`TONES`]), else the system's new mail sound.
    pub tone: String,
    /// The picture of the mailbox it came to, a PNG (`None`: it has none, or isn't wanted).
    pub photo: Option<std::sync::Arc<[u8]>>,
}

/// The sounds there are: each its code and its name.
pub(crate) const TONES: [(&str, &str); 6] = [
    ("quissange", "Quissange"),
    ("cristal", "Cristal"),
    ("harpa", "Harpa"),
    ("brisa", "Brisa"),
    ("marimba", "Marimba"),
    ("windows", "Som do Windows"),
];

/// The picture of the account `id`, as a notification shows it.
pub(crate) fn mailbox_photo(s: &Session, id: &str) -> Option<std::sync::Arc<[u8]>> {
    use crate::promail_avatar::{AccountAvatar, account_avatar_source, photo_for_notification};
    if !s.prefs.notify_photo {
        return None;
    }
    match account_avatar_source(s, &s.account(id)?.config) {
        AccountAvatar::Chosen(p) | AccountAvatar::Web(p) => photo_for_notification(&p).map(Into::into),
        AccountAvatar::Initials { .. } => None,
    }
}

impl MailNote {
    /// Its text in one, for systems that show a title and a text.
    pub fn body(&self) -> String {
        [&self.subject, &self.preview, &self.mailbox].into_iter().filter(|s| !s.is_empty()).map(String::as_str).collect::<Vec<_>>().join("\n")
    }
}

/// One line of at most `most` letters.
fn line(s: &str, most: usize) -> String {
    let words = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= most {
        return words;
    }
    let mut cut: String = words.chars().take(most.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut + "…"
}

/// The notifications for `news`, the oldest first; one sound for all of them.
pub(crate) fn notes(s: &Session, news: &[Summary]) -> Vec<MailNote> {
    let mut news: Vec<&Summary> = news.iter().collect();
    news.sort_by_key(|m| m.when());
    let Some(newest) = news.last() else { return Vec::new() };
    let mailbox = |m: &Summary| s.account(&m.key.account).filter(|_| s.accounts.len() > 1).map(|a| a.config.email.clone()).unwrap_or_default();
    // Issue #4: the system keeps its notifications (Windows, in its history): one for an account
    // kept online only names neither sender nor subject.
    let private = |m: &Summary| s.account(&m.key.account).is_some_and(|a| a.config.keeps_online());
    let sound = s.prefs.notify_sound;
    if news.len() <= EACH {
        return news
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let hidden = private(m);
                MailNote {
                    title: if hidden { tl!("New message").to_string() } else { line(m.from.display(), 80) },
                    subject: match (hidden, m.subject.trim()) {
                        (true, _) => tl!("Open Promail to read it.").to_string(),
                        (_, "") => tl!("(no subject)").to_string(),
                        (_, subject) => line(subject, 120),
                    },
                    preview: if hidden || !s.prefs.notify_when.preview { String::new() } else { line(&m.preview, PREVIEW) },
                    mailbox: mailbox(m),
                    opens: Some(m.key.clone()),
                    one: true,
                    sound: sound && i == 0,
                    tone: s.prefs.notify_tone.clone(),
                    photo: mailbox_photo(s, &m.key.account),
                }
            })
            .collect();
    }
    let from = if news.iter().any(|m| private(m)) {
        tl!("Open Promail to read it.").to_string()
    } else {
        let mut who: Vec<&str> = Vec::new();
        for m in news.iter().rev() {
            let n = m.from.display();
            if !who.contains(&n) {
                who.push(n);
            }
        }
        let names = match who.as_slice() {
            [a] => (*a).to_string(),
            [a, b] => tf!("{a} and {b}", a = a, b = b),
            [a, b, ..] => tf!("{a}, {b} and others", a = a, b = b),
            [] => String::new(),
        };
        tf!("From {names}", names = names)
    };
    // The mailbox, when they all came to one.
    let one_box = news.iter().all(|m| m.key.account == newest.key.account);
    vec![MailNote {
        title: tf!("{n} new messages", n = news.len()),
        subject: from,
        mailbox: if one_box { mailbox(newest) } else { String::new() },
        opens: Some(newest.key.clone()),
        sound,
        tone: s.prefs.notify_tone.clone(),
        photo: if one_box { mailbox_photo(s, &newest.key.account) } else { None },
        ..MailNote::default()
    }]
}

/// The bell's unread mail, newest first: who wrote, the subject and when; a click shows it.
pub(crate) fn bell_mail(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let several = s.accounts.len() > 1;
    for m in s.bell_mail() {
        let width = ui.available_width();
        let who = line(m.from.display(), 34);
        let subject = if m.subject.trim().is_empty() { tl!("(no subject)").to_string() } else { line(&m.subject, 46) };
        let (rect, r) = ui.allocate_exact_size(vec2(width, 44.0), egui::Sense::click());
        crate::widgets::named(ui, &r, &format!("{who}: {subject}"), true, None);
        if r.hovered() || r.has_focus() {
            ui.painter().rect_filled(rect, 6.0, ui.visuals().widgets.hovered.weak_bg_fill);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let p = ui.painter().with_clip_rect(rect.shrink2(vec2(6.0, 0.0)));
        // Who wrote, with their picture; the mailbox's own, small, at its corner when there are several.
        let face = egui::pos2(rect.left() + 24.0, rect.center().y);
        crate::photos::avatar(ui, s, face, 15.0, &m.from.email, &m.from.initials(), crate::theme::avatar_color(&m.from.email, t.dark));
        if several && let Some(a) = s.account(&m.key.account) {
            let at = face + vec2(11.0, 11.0);
            ui.painter().circle_filled(at, 8.0, ui.visuals().window_fill);
            crate::promail_avatar::paint_account_avatar(ui, s, &a.config, at, 6.5);
        }
        let (left, right) = (rect.left() + 48.0, rect.right() - 8.0);
        let small = egui::FontId::proportional(11.0);
        let when = promail_engine::model::dates::list_time(m.when(), &s.clock);
        p.text(egui::pos2(right, rect.top() + 14.0), egui::Align2::RIGHT_CENTER, when, small.clone(), t.faint);
        p.text(egui::pos2(left, rect.top() + 14.0), egui::Align2::LEFT_CENTER, &who, egui::FontId::proportional(13.0), t.text);
        p.text(egui::pos2(left, rect.top() + 31.0), egui::Align2::LEFT_CENTER, &subject, small, t.dim);
        let mailbox = s.account(&m.key.account).map(|a| a.config.email.clone()).unwrap_or_default();
        let r = if several { r.on_hover_text(crate::sayf!("Recebida em {mailbox}" => "Received in {mailbox}")) } else { r };
        if r.clicked() {
            acts.push(Action::Run("view.module", json!({"value": "mail"})));
            acts.push(Action::Run("message.reveal", json!({"key": m.key.to_id()})));
            ui.close();
        }
    }
}

/// The pause ("Não incomodar"), under the bell's lists.
pub(crate) fn pause_menu(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    if !s.prefs.notify {
        ui.label(RichText::new(crate::say("As notificações estão desligadas nas definições")).small().color(t.dim));
        return;
    }
    let mut pause = |ui: &mut Ui, label: &str, v: serde_json::Value| {
        if ui.button(label).clicked() {
            acts.push(Action::Run("notify.when", json!({ "pause": v })));
            ui.close();
        }
    };
    if let Some(until) = s.notifications_paused() {
        let day = if s.clock.local_day(until) == s.clock.local_day(s.clock.now) { "" } else { crate::say("amanhã, ") };
        ui.label(
            RichText::new(crate::sayf!("Não incomodar até {day}{}" => "Do not disturb until {day}{}", crate::calendar::hm(until, s))).color(t.accent),
        );
        pause(ui, crate::say("Voltar a notificar"), json!(0));
        return;
    }
    if s.notifications_quiet() {
        ui.label(RichText::new(crate::say("Horário de silêncio: o correio chega sem aviso")).small().color(t.dim));
    }
    ui.label(RichText::new(crate::say("Não incomodar")).small().color(t.dim));
    ui.horizontal(|ui| {
        pause(ui, "30 min", json!(30));
        pause(ui, crate::say("1 hora"), json!(60));
        pause(ui, crate::say("Até amanhã"), json!("tomorrow"));
    });
}

#[cfg(test)]
mod tests {
    use super::line;

    #[test]
    fn a_line_is_one_line_and_cut_between_letters() {
        assert_eq!(line("  Boa \r\n tarde ", 20), "Boa tarde");
        assert_eq!(line("ação ação ação", 6), "ação…");
        assert_eq!(line("", 5), "");
    }
}
