//! Promail: when new mail is announced (`session/promail_notify.rs`).

use super::*;

/// Mail coming in to `id`'s Inbox: what's announced of it.
fn arrive(s: &mut Session, id: &str, uid: u32) -> usize {
    let m = |uid: u32| promail_model::Summary {
        key: promail_model::MessageKey { account: id.into(), folder: "INBOX".into(), validity: 9, uid },
        subject: format!("m{uid}"),
        from: promail_model::EmailAddress::new("", "ana@x.example"),
        date: s.clock.now - 10,
        ..Default::default()
    };
    let st = promail_store::FolderState {
        validity: 9,
        uid_next: 99,
        highest_modseq: 0,
        messages: (1..=uid).rev().map(m).map(Into::into).collect(),
        window: 0,
    };
    s.store.clone().unwrap().save_folder(id, "INBOX", &st).unwrap();
    s.apply(Event::FolderChanged { account: id.into(), folder: "INBOX".into() });
    s.take_new_mail().len()
}

fn session(name: &str) -> (Session, String) {
    let (mut s, id) = server_account(name, json!({"email": "zoe@example.org", "password": "pw"}), &[("INBOX", FolderRole::Inbox)]);
    assert_eq!(arrive(&mut s, &id, 1), 0, "the first look sets the mark");
    (s, id)
}

#[test]
fn a_mailbox_left_out_and_a_pause_come_in_quietly() {
    let (mut s, id) = session("notify-quiet");
    assert_eq!(arrive(&mut s, &id, 2), 1);
    s.run("notify.when", &json!({"account": id, "on": false})).unwrap();
    assert_eq!(arrive(&mut s, &id, 3), 0, "this mailbox isn't announced");
    s.run("notify.when", &json!({"account": id, "on": true})).unwrap();
    assert_eq!(arrive(&mut s, &id, 4), 1);
    s.run("notify.when", &json!({"pause": 60})).unwrap();
    assert!(s.notifications_paused().is_some());
    assert_eq!(arrive(&mut s, &id, 5), 0, "paused");
    s.set_clock(s.clock.now + 3601, s.clock.offset);
    assert_eq!(arrive(&mut s, &id, 6), 1, "the pause ends by itself");
    // A clock put back a month doesn't leave a pause that never ends.
    s.run("notify.when", &json!({"pause": 60})).unwrap();
    s.set_clock(s.clock.now - 30 * 86_400, s.clock.offset);
    assert!(!s.notifications_quiet());
    // What it was missing is in the bell all the same.
    assert_eq!(s.bell_mail().len(), 6);
    for bad in [json!({"pause": -1}), json!({"pause": 99_999}), json!({"from": 1440}), json!({"account": "nobody", "on": false})] {
        assert!(s.run("notify.when", &bad).is_err(), "{bad}");
    }
}

#[test]
fn quiet_hours_go_over_midnight() {
    let (mut s, _) = session("notify-hours");
    let midnight = s.local_midnight(promail_model::dates::today(&s.clock));
    let at = |s: &mut Session, h: i64| {
        s.set_clock(midnight + h * 3600, s.clock.offset);
        s.notifications_quiet()
    };
    assert!(!at(&mut s, 22), "off until asked for");
    s.run("notify.when", &json!({"quiet": true, "from": 19 * 60, "to": 7 * 60})).unwrap();
    assert_eq!([18, 19, 23, 3, 6, 7, 12].map(|h| at(&mut s, h)), [false, true, true, true, true, false, false]);
    s.run("notify.when", &json!({"from": 12 * 60, "to": 14 * 60})).unwrap();
    assert_eq!([11, 12, 13, 14, 23].map(|h| at(&mut s, h)), [false, true, true, false, false]);
    s.run("notify.when", &json!({"quiet": false})).unwrap();
    assert!(!at(&mut s, 13));
}
