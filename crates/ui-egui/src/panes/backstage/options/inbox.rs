//! Options' Notifications card (new mail announced) and Inbox card: the Focused Inbox, meeting
//! invitations once answered, deleting for good and animations.

use promail_engine::AnsweredInvites;
use promail_engine::model::FolderRole;

use super::*;

/// New mail announced: a desktop notification, its sound, and mail in Other too.
pub(in crate::panes::backstage) fn notifications(s: &Session, t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    card(ui, t, tl!("Notifications"), None, |ui| {
        let (label, on) = (tl!("Show a desktop notification when new mail arrives"), s.prefs.notify);
        switch_row(s, ui, t, true, Switch { label, about: None, on, cmd: "view.notifications" }, acts);
        // Issue #308: the system's new mail sound with each, as Outlook's Play a sound.
        if s.prefs.notify {
            let (label, about) = (tl!("Play a sound"), None);
            switch_row(s, ui, t, false, Switch { label, about, on: s.prefs.notify_sound, cmd: "view.notifySound" }, acts);
            if s.prefs.notify_sound {
                tones(s, t, ui, acts);
            }
            let (label, about) =
                (crate::say("Foto da caixa de correio"), Some(crate::say("A notificação mostra a foto da caixa onde o e-mail chegou")));
            switch_row(s, ui, t, false, Switch { label, about, on: s.prefs.notify_photo, cmd: "view.notifyPhoto" }, acts);
        }
        // With both on, Other's mail is announced only when asked (issue #199).
        if s.prefs.focused_inbox && s.prefs.notify {
            let (label, about) = (tl!("Notify of mail in Other too"), Some(tl!("Off, only mail that goes to Focused is announced")));
            switch_row(s, ui, t, false, Switch { label, about, on: s.prefs.notify_other, cmd: "view.notifyOther" }, acts);
        }
        if s.prefs.notify {
            when_announced(s, t, ui, acts);
        }
    });
}

/// Promail: which sound, each heard as it's chosen.
fn tones(s: &Session, t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    const CMD: &str = "view.notifyTone";
    let tones = crate::promail_notify::TONES;
    let now = tones.iter().find(|o| o.0 == s.prefs.notify_tone).copied().unwrap_or(tones[0]);
    let label = crate::say("Som das notificações");
    setting_by(s, CMD, ui, t, false, label, Some(crate::say("Sons próprios do Promail, curtos e suaves; cada um toca quando o escolhe")), |ui| {
        ui.horizontal(|ui| {
            let r = egui::ComboBox::from_id_salt("notify-tone").selected_text(crate::say(now.1)).width(150.0).show_ui(ui, |ui| {
                for (code, name) in tones {
                    if ui.selectable_label(code == now.0, crate::say(name)).clicked() {
                        acts.push(Action::Run(CMD, json!({ "value": code })));
                        acts.push(Action::PlayTone(code));
                    }
                }
            });
            widgets::named(ui, &r.response, label, true, None);
            if ui.button(crate::say("Ouvir")).clicked() {
                acts.push(Action::PlayTone(now.0));
            }
        });
    });
}

/// Promail: with the message's first words or not, the mailboxes announced, quiet hours, and a
/// notification to try. Promail's own words, in Portuguese.
fn when_announced(s: &Session, t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    const CMD: &str = "notify.when";
    let when = &s.prefs.notify_when;
    let label = crate::say("Mostrar o início da mensagem");
    setting_by(s, CMD, ui, t, false, label, Some(crate::say("Desligado, a notificação mostra só quem escreveu e o assunto")), |ui| {
        let mut on = when.preview;
        if widgets::switch(ui, t, &mut on, label).changed() {
            acts.push(Action::Run(CMD, json!({ "preview": on })));
        }
    });
    // One mailbox: the switch at the top is its own.
    let with_mail: Vec<_> = s.accounts.iter().filter(|a| a.folder(FolderRole::Inbox).is_some()).collect();
    if with_mail.len() > 1 {
        for a in with_mail {
            let label = crate::sayf!("Avisar do correio de {}" => "Notify about {}'s mail", a.config.email);
            setting_by(s, CMD, ui, t, false, &label, None, |ui| {
                let mut on = !when.muted.contains(&a.config.id);
                if widgets::switch(ui, t, &mut on, &label).changed() {
                    acts.push(Action::Run(CMD, json!({"account": a.config.id, "on": on})));
                }
            });
        }
    }
    let label = crate::say("Horário de silêncio");
    setting_by(s, CMD, ui, t, false, label, Some(crate::say("Nestas horas o correio chega sem aviso; os lembretes da agenda continuam")), |ui| {
        let mut on = when.quiet;
        if widgets::switch(ui, t, &mut on, label).changed() {
            acts.push(Action::Run(CMD, json!({ "quiet": on })));
        }
    });
    if when.quiet {
        let label = crate::say("Silêncio entre");
        setting_by(s, CMD, ui, t, false, label, None, |ui| {
            ui.horizontal(|ui| {
                // The card lays its controls out from the end.
                let mut one = |ui: &mut Ui, id: &str, name: &str, now: u16, key: &str| {
                    if let Some(m) = super::calendar::time_choice(s, ui, id, name, now, 0..=1410) {
                        acts.push(Action::Run(CMD, json!({ key: m })));
                    }
                };
                if ui.layout().prefer_right_to_left() {
                    one(ui, "quiet-to", crate::say("Fim do silêncio"), when.to, "to");
                    ui.label("e");
                    one(ui, "quiet-from", crate::say("Início do silêncio"), when.from, "from");
                } else {
                    one(ui, "quiet-from", crate::say("Início do silêncio"), when.from, "from");
                    ui.label("e");
                    one(ui, "quiet-to", crate::say("Fim do silêncio"), when.to, "to");
                }
            });
        });
    }
    setting(
        ui,
        t,
        false,
        crate::say("Experimentar"),
        Some(crate::say("Mostra uma notificação agora, para confirmar que aparecem neste computador")),
        |ui| {
            if ui.button(crate::say("Enviar notificação de teste")).clicked() {
                acts.push(Action::TryNotification);
            }
        },
    );
}

pub(in crate::panes::backstage) fn inbox(s: &Session, t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    card(ui, t, tl!("Inbox"), None, |ui| {
        let switches = [
            (tl!("Focused Inbox: put newsletters and automatic mail in Other"), None, s.prefs.focused_inbox, "view.focused"),
            (
                tl!("Add meeting invitations to the calendar as tentative when they arrive"),
                Some(tl!("Before they're answered; nothing is sent until you answer")),
                s.prefs.tentative_invites,
                "calendar.tentativeInvites",
            ),
            (
                tl!("Record guests' answers to your meetings as they arrive"),
                Some(tl!("One from someone not on the guest list, or to an earlier version, waits for Record the answer")),
                s.prefs.record_answers,
                "calendar.recordAnswers",
            ),
        ];
        for (i, (label, about, on, cmd)) in switches.into_iter().enumerate() {
            switch_row(s, ui, t, i == 0, Switch { label, about, on, cmd }, acts);
        }
        answered_invites(s, t, ui, acts);
        let switches = [
            (tl!("Ask before deleting for good"), None, s.prefs.confirm_permanent_delete, "view.confirmDelete"),
            (
                tl!("Play animations"),
                Some(tl!("Hovers, selections and panes ease into place; off, everything changes at once")),
                s.prefs.animations,
                "view.animations",
            ),
        ];
        for (label, about, on, cmd) in switches {
            switch_row(s, ui, t, false, Switch { label, about, on, cmd }, acts);
        }
    });
}

/// Issue #31: Outlook's "Delete meeting requests and notifications from Inbox after
/// responding", with a folder of the user's as a third way; and guests' answers too.
fn answered_invites(s: &Session, t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    setting_by(
        s,
        "options.answeredInvites",
        ui,
        t,
        false,
        tl!("After answering a meeting invitation"),
        Some(tl!(
            "Answered in the message or in the calendar, the invitation and its earlier versions leave the Inbox; a cancellation too, once it's taken in"
        )),
        |ui| {
            let modes = [AnsweredInvites::Keep, AnsweredInvites::Delete, AnsweredInvites::Move];
            let now = modes.iter().position(|m| *m == s.prefs.answered_invites).unwrap_or(0);
            if let Some(i) = widgets::segmented(ui, t, "answered", &[tl!("Leave it"), tl!("Deleted Items"), tl!("A folder")], now)
                && let Some(m) = modes.get(i)
            {
                acts.push(Action::Run("options.answeredInvites", json!({"after": m})));
            }
        },
    );
    if s.prefs.answered_invites == AnsweredInvites::Move {
        for a in &s.accounts {
            let label = tf!("Folder for {email}", email = a.config.email);
            setting_by(s, "options.answeredInvites", ui, t, false, &label, None, |ui| {
                let chosen = s.prefs.answered_folders.get(&a.config.id);
                let fits =
                    |f: &&promail_engine::model::Folder| f.selectable && !matches!(f.role, FolderRole::Inbox | FolderRole::Sent | FolderRole::Drafts);
                let current = chosen
                    .and_then(|c| a.folders.iter().find(|f| &f.path == c))
                    .map_or_else(|| tl!("Choose a folder").to_string(), crate::i18n::folder);
                let r = egui::ComboBox::from_id_salt(("answered-folder", &a.config.id))
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for f in a.folders.iter().filter(fits) {
                            if ui.selectable_label(chosen == Some(&f.path), crate::i18n::folder(f)).clicked() {
                                acts.push(Action::Run("options.answeredInvites", json!({"account": a.config.id, "folder": f.path})));
                            }
                        }
                    })
                    .response
                    .accessible_name(label.as_str());
                let paths: Vec<Option<&String>> = a.folders.iter().filter(fits).map(|f| Some(&f.path)).collect();
                let mut at = chosen;
                crate::drop_down::keys(ui, &r, &mut at, &paths);
                if at != chosen
                    && let Some(folder) = at
                {
                    acts.push(Action::Run("options.answeredInvites", json!({"account": a.config.id, "folder": folder})));
                }
            });
        }
    }
    if s.prefs.answered_invites != AnsweredInvites::Keep {
        setting_by(s, "options.answeredInvites", ui, t, false, tl!("Guests' answers to my meetings go the same way, once recorded"), None, |ui| {
            let mut on = s.prefs.answered_replies;
            if widgets::switch(ui, t, &mut on, tl!("Guests' answers to my meetings go the same way, once recorded")).changed() {
                acts.push(Action::Run("options.answeredInvites", json!({"replies": on})));
            }
        });
    }
}
