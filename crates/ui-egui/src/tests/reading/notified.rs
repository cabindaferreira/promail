//! UI tests: a new-mail notification clicked (issue #273) brings Promail forward at the
//! message it was about.

use std::sync::{Arc, Mutex};

use super::*;

/// Services that remember what each notification would open and whether it sounds, and report
/// a click when told.
#[derive(Default, Clone)]
struct Clicks {
    opens: Arc<Mutex<Vec<Option<MessageKey>>>>,
    sounds: Arc<Mutex<Vec<bool>>>,
    clicked: Arc<Mutex<Option<Option<MessageKey>>>>,
}

impl crate::Services for Clicks {
    stub_services!();
    fn notify_about(&mut self, _title: &str, _body: &str, opens: Option<MessageKey>, sound: bool) {
        self.opens.lock().unwrap().push(opens);
        self.sounds.lock().unwrap().push(sound);
    }
    fn notification_clicked(&mut self) -> Option<Option<MessageKey>> {
        self.clicked.lock().unwrap().take()
    }
}

/// Each new message has its own notification, the newest last; clicked, with the window in the
/// notification area and another folder open, Promail comes back at that message: its folder,
/// the Other tab it's on, it shown.
#[test]
fn a_clicked_notification_shows_its_message() {
    let (mut a, _) = app("notified");
    let clicks = Clicks::default();
    a.services = Box::new(clicks.clone());
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    a.run("view.focused", json!({"on": true}));
    a.run("list.focusTab", json!({"value": "other"}));
    let m = a.session.list.iter().find(|m| m.subject == "Open call: winter group show").map(|m| (**m).clone()).expect("in Other");
    let older = Summary { key: MessageKey { uid: 1, ..m.key.clone() }, date: m.date - 60, ..m.clone() };
    a.run("list.focusTab", json!({"value": "focused"}));
    a.run("folder.open", json!({"account": "sample", "folder": "Sent"}));
    a.session.new_mail = vec![m.clone(), older];
    frame(&ctx, &mut a, vec![]);
    assert_eq!(*clicks.opens.lock().unwrap(), [Some(MessageKey { uid: 1, ..m.key.clone() }), Some(m.key.clone())], "each its own, the newest last");
    // Away in the notification area: only `logic` runs.
    a.ui.in_tray = true;
    *clicks.clicked.lock().unwrap() = Some(Some(m.key.clone()));
    a.logic(&ctx);
    assert!(!a.ui.in_tray, "back from the notification area");
    assert!(matches!(&a.session.view, promail_engine::View::Folder { folder, .. } if folder == "INBOX"), "{:?}", a.session.view);
    assert!(a.session.focus_other, "the Other tab, where it is");
    assert!(a.session.reading.as_ref().is_some_and(|r| r.key == m.key));
    // One about nothing in particular: the window alone.
    a.ui.in_tray = true;
    *clicks.clicked.lock().unwrap() = Some(None);
    a.logic(&ctx);
    assert!(!a.ui.in_tray);
    assert!(a.session.reading.as_ref().is_some_and(|r| r.key == m.key), "left as it was");
}

/// One clicked in the notification centre reaches the window as its `promail:` link, handed
/// over by a launch: the window comes back at its message, as a click on the toast does. A link
/// that isn't one Promail makes opens nothing, and isn't taken for a file.
#[test]
fn a_notifications_link_shows_its_message() {
    let (mut a, _) = app("notified-link");
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let m = a.session.list.iter().find(|m| m.subject == "Character turnarounds").map(|m| m.key.clone()).expect("in the Inbox");
    a.run("folder.open", json!({"account": "sample", "folder": "Sent"}));
    a.ui.in_tray = true;
    a.open_handed(&promail_engine::model::app_link::show_link(Some(&m)));
    a.logic(&ctx);
    assert!(!a.ui.in_tray, "back from the notification area");
    assert!(a.session.reading.as_ref().is_some_and(|r| r.key == m), "{:?}", a.session.reading.as_ref().map(|r| &r.key));
    for not_ours in ["promail:delete?key=x", "promail:show?key=nobody%3A1%3A2%3AINBOX"] {
        a.ui.in_tray = true;
        a.open_handed(not_ours);
        a.logic(&ctx);
        assert!(a.ui.dialog.is_none() && a.session.reading.as_ref().is_some_and(|r| r.key == m), "{not_ours}: nothing opened");
    }
    assert!(a.session.notices.iter().all(|n| !n.text.contains("Couldn't open")), "not taken for a file");
}

/// New mail's notification sounds the system's new mail sound (issue #308: it came silent,
/// whatever the system was set to play), unless Play a sound is turned off; the switch is under
/// the notifications' own, while they're on.
#[test]
fn new_mail_sounds_unless_turned_off() {
    let (mut a, _) = app("notified-sound");
    let clicks = Clicks::default();
    a.services = Box::new(clicks.clone());
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let m = a.session.list.first().map(|m| (**m).clone()).expect("mail");
    a.session.new_mail = vec![m.clone()];
    frame(&ctx, &mut a, vec![]);
    a.run("view.notifySound", json!({"on": false}));
    a.session.new_mail = vec![m];
    frame(&ctx, &mut a, vec![]);
    assert_eq!(*clicks.sounds.lock().unwrap(), [true, false], "on by default, then off");

    a.ui.backstage = Some(crate::backstage::Backstage::new(crate::backstage::Page::Options));
    options_part(&mut a, crate::backstage::Section::Mail);
    let words = |a: &mut MailApp| {
        drawn_text(&ctx, a, egui::vec2(1280.0, 3000.0));
        drawn_text(&ctx, a, egui::vec2(1280.0, 3000.0)).into_iter().map(|d| d.text).collect::<Vec<_>>()
    };
    a.run("view.notifications", json!({"on": true}));
    assert!(words(&mut a).iter().any(|t| t == "Play a sound"), "beside the notifications' switch");
    a.run("view.notifications", json!({"on": false}));
    assert!(!words(&mut a).iter().any(|t| t == "Play a sound"), "not without notifications");
}

/// Services that keep the notifications of new mail whole.
#[derive(Default, Clone)]
struct Notes(crate::tests::Shared<Vec<crate::promail_notify::MailNote>>);

impl crate::Services for Notes {
    stub_services!();
    fn notify_mail(&mut self, note: &crate::promail_notify::MailNote) {
        self.0.borrow_mut().push(note.clone());
    }
}

/// Promail: a message's notification has its subject, its first words when they're wanted, and
/// the mailbox when there are several; more than three at once are one, with one sound.
#[test]
fn a_notification_says_who_what_and_where() {
    let (mut a, _) = app("notified-notes");
    let notes = Notes::default();
    a.services = Box::new(notes.clone());
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let m = Summary { preview: "Bom dia,\n segue  a proposta".into(), subject: "Proposta".into(), ..(**a.session.list.first().unwrap()).clone() };
    let nth = |i: u32| Summary { key: MessageKey { uid: i, ..m.key.clone() }, date: m.date + i64::from(i), ..m.clone() };
    let told = |a: &mut MailApp, news: Vec<Summary>| {
        a.session.new_mail = news;
        frame(&ctx, a, vec![]);
        std::mem::take(&mut *notes.0.borrow_mut())
    };
    let one = told(&mut a, vec![m.clone()]);
    assert_eq!((one.len(), one[0].subject.as_str(), one[0].preview.as_str(), one[0].one), (1, "Proposta", "Bom dia, segue a proposta", true));
    assert_eq!(one[0].mailbox, "", "one account: which goes without saying");
    let three = told(&mut a, (1..=3).map(nth).collect());
    assert_eq!(three.iter().map(|n| n.sound).collect::<Vec<_>>(), [true, false, false], "one sound for the three");
    let many = told(&mut a, (1..=9).map(nth).collect());
    assert!(many.len() == 1 && !many[0].one && many[0].title.contains('9') && many[0].opens == Some(nth(9).key), "{many:?}");
    a.run("notify.when", json!({"preview": false}));
    assert_eq!(told(&mut a, vec![m.clone()])[0].preview, "");
    // Its sound, one of Promail's own unless Windows' is chosen; no picture without one.
    assert_eq!((one[0].tone.as_str(), one[0].photo.is_none()), ("quissange", true));
    a.run("view.notifyTone", json!({"value": "windows"}));
    assert_eq!(told(&mut a, vec![m])[0].tone, "windows");
    assert!(a.session.run("view.notifyTone", &json!({"value": "buzina"})).is_err());
    // The mailbox's picture: square whatever it was, whole on white when it has no ground.
    let wide = crate::promail_avatar::photo_for_notification(&crate::tests::pictures::png(300, 80)).expect("a picture");
    assert_eq!(&wide[16..24], [0, 0, 0, 96, 0, 0, 0, 96]);
}

/// Promail: a notification's buttons: the message marked read with Promail left where it is; an
/// answer to it opened, with nothing sent.
#[test]
fn a_notifications_buttons_answer_and_mark_read() {
    use promail_engine::model::app_link::{Button, button_link};
    let (mut a, _) = app("notified-buttons");
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    let m = a.session.list.iter().find(|m| !m.flags.seen).map(|m| m.key.clone()).expect("unread");
    a.run("folder.open", json!({"account": "sample", "folder": "Sent"}));
    a.ui.in_tray = true;
    for _ in 0..2 {
        // Clicked twice, it isn't marked unread again.
        a.open_handed(&button_link(Button::Read, &m));
        a.logic(&ctx);
        assert!(a.ui.in_tray, "left in the notification area");
        assert!(!a.session.unread_at(&m));
    }
    a.open_handed(&button_link(Button::Reply, &m));
    for _ in 0..4 {
        a.logic(&ctx);
        frame(&ctx, &mut a, vec![]);
    }
    assert!(!a.ui.in_tray && a.ui.reply_to.is_none());
    assert!(a.session.compose.as_ref().is_some_and(|c| c.subject.starts_with("Re") && !c.sending), "the answer, open to be written");
    // A message that's gone: nothing opens.
    a.session.compose = None;
    a.open_handed("promail:reply?key=sample%3A1%3A99999%3AINBOX");
    for _ in 0..3 {
        a.logic(&ctx);
    }
    assert!(a.ui.reply_to.is_none() && a.session.compose.is_none());
}
