//! Issue #223: people's photos, a contact's own (its card's `PHOTO`) and their organisation's,
//! asked of an on-premises Exchange account's server as they're shown.

use mailcraft_model::pim::StoredCard;
use mailcraft_model::vcard::{Card, Typed};

use super::*;

/// A tiny picture's bytes, and as base64.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nphoto";
const PNG_B64: &str = "iVBORw0KGgpwaG90bw==";

fn card(uid: &str, email: &str, photo_line: &str) -> StoredCard {
    let card = Card {
        uid: uid.into(),
        name: uid.into(),
        emails: vec![Typed { value: email.into(), ..Default::default() }],
        extra: vec![photo_line.to_string()],
        ..Default::default()
    };
    StoredCard { book: "local".into(), card, ..Default::default() }
}

#[test]
fn a_contacts_own_photo_is_read_from_its_card() {
    let mut s = sample_session("photos-cards");
    let p = s.pim_mut("sample");
    p.cards.push(card("v3", "pat@x.example", &format!("PHOTO;ENCODING=b;TYPE=PNG:{PNG_B64}")));
    p.cards.push(card("v4", "lee@x.example", &format!("item1.PHOTO:data:image/png;base64,{PNG_B64}")));
    // Its comma escaped, as RFC 6350's erratum 3845 writes it, and its semicolon too, as Radicale
    // writes it back (issue #307).
    p.cards.push(card("escaped", "kim@x.example", &format!("PHOTO:data:image/png\\;base64\\,{PNG_B64}")));
    // At a web address: not fetched. Not a picture, or not base64: none.
    p.cards.push(card("web", "web@x.example", "PHOTO;VALUE=uri:https://pics.example/web.jpg"));
    p.cards.push(card("text", "text@x.example", "PHOTO:data:text/plain;base64,aGk="));
    p.cards.push(card("junk", "junk@x.example", "PHOTO;ENCODING=b:@@@"));
    s.pim_revision += 1;
    s.want_photos(&[]);
    assert_eq!(s.photo("PAT@x.example").as_deref(), Some(PNG));
    assert_eq!(s.photo(" lee@x.example ").as_deref(), Some(PNG));
    assert_eq!(s.photo("kim@x.example").as_deref(), Some(PNG));
    for none in ["web@x.example", "text@x.example", "junk@x.example", "nobody@x.example"] {
        assert!(s.photo(none).is_none(), "{none}");
    }
    assert!(!s.take_jobs().iter().any(|j| matches!(j, Job::FetchPhoto { .. })), "no Exchange account: nothing asked");
    // A card's photo taken away: gone once the address book changed.
    s.pim_mut("sample").cards.retain(|c| c.card.uid != "v3");
    s.pim_revision += 1;
    s.want_photos(&[]);
    assert!(s.photo("pat@x.example").is_none());
}

#[test]
fn the_organisations_photo_is_asked_of_exchange_once() {
    let mut s = sample_session("photos-ews");
    let p = json!({"email": "riley@contoso.example", "password": "pw", "username": "CONTOSO\\riley", "ews": "mail.contoso.example"});
    let account = s.run("account.add", &p).unwrap()["account"].as_str().unwrap().to_string();
    s.take_jobs();
    let asked = |s: &mut Session| -> Vec<String> {
        s.take_jobs().into_iter().filter_map(|j| if let Job::FetchPhoto { email, .. } = j { Some(email) } else { None }).collect()
    };
    s.want_photos(&["Ana@Contoso.example".into(), "sam@contoso.example".into(), "not an address".into()]);
    assert_eq!(asked(&mut s), ["ana@contoso.example", "sam@contoso.example"]);
    // Shown again while asked: not asked twice.
    s.want_photos(&["ana@contoso.example".into()]);
    assert!(asked(&mut s).is_empty());
    let rev = s.photos.rev;
    s.apply(Event::Photo { account: account.clone(), email: "ana@contoso.example".into(), photo: Some(PNG.to_vec()), error: None, logo: false });
    s.apply(Event::Photo { account: account.clone(), email: "sam@contoso.example".into(), photo: None, error: None, logo: false });
    assert!(s.photos.rev != rev, "the window draws again");
    assert_eq!(s.photo("ana@contoso.example").as_deref(), Some(PNG));
    assert!(s.photo("sam@contoso.example").is_none());
    // Sam has none: not asked again for hours.
    s.want_photos(&["sam@contoso.example".into(), "ana@contoso.example".into()]);
    assert!(asked(&mut s).is_empty());
    s.clock.now += 7 * 3600;
    s.want_photos(&["sam@contoso.example".into()]);
    assert_eq!(asked(&mut s), ["sam@contoso.example"]);
    // A photo nobody asked for isn't kept.
    s.apply(Event::Photo { account: account.clone(), email: "eve@contoso.example".into(), photo: Some(PNG.to_vec()), error: None, logo: false });
    assert!(s.photo("eve@contoso.example").is_none());
    // Many shown at once: a few asked at a time.
    let many: Vec<String> = (0..50).map(|i| format!("p{i}@contoso.example")).collect();
    s.want_photos(&many);
    assert!(asked(&mut s).len() <= 8);
    // A contact's own photo comes first: the server isn't asked for them.
    s.pim_mut("sample").cards.push(card("zoe", "zoe@contoso.example", &format!("PHOTO;ENCODING=b:{PNG_B64}")));
    s.pim_revision += 1;
    s.apply(Event::Photo { account, email: "p0@contoso.example".into(), photo: None, error: Some("offline".into()), logo: false });
    s.want_photos(&["zoe@contoso.example".into()]);
    assert!(!asked(&mut s).contains(&"zoe@contoso.example".to_string()));
    assert_eq!(s.photo("zoe@contoso.example").as_deref(), Some(PNG));
}

/// Issue #307: a contact's picture added, changed and taken away in MailCraft, as `contact.create`
/// and `contact.update` take it (a picture as a `data:` URI; nothing, to take it away), and shown
/// as the person's photo. One `PHOTO` at a time, in the card's own vCard form (3.0's
/// `ENCODING=b`, else a `data:` URI). Not a picture, not base64, or too big: refused, the card as
/// it was.
#[test]
fn a_contacts_picture_is_added_changed_and_taken_away() {
    let mut s = sample_session("photos-edit");
    let shown = |s: &mut Session| {
        s.want_photos(&[]);
        s.photo("pat@x.example").map(|p| p.to_vec())
    };
    let uri = |kind: &str, b64: &str| format!("data:image/{kind};base64,{b64}");
    let made = s.run("contact.create", &json!({"name": "Pat Lee", "emails": ["pat@x.example"], "photo": uri("png", PNG_B64)})).unwrap();
    let uid = made["uid"].as_str().unwrap().to_string();
    assert_eq!(shown(&mut s).as_deref(), Some(PNG));
    let lines = |s: &Session| -> Vec<String> {
        s.find_person(&uid).unwrap().card.extra.iter().filter(|l| l.to_ascii_uppercase().contains("PHOTO")).cloned().collect()
    };
    // Its comma escaped, as every 4.0 value's (RFC 6350 erratum 3845).
    assert_eq!(lines(&s), [format!("PHOTO:data:image/png;base64\\,{PNG_B64}")]);

    // Changed: the new one in its place, never two.
    let jpeg: &[u8] = b"\xff\xd8\xff\xe0 another";
    let jpeg_b64 = mailcraft_model::base64::encode(jpeg);
    s.run("contact.update", &json!({"uid": uid, "photo": uri("jpeg", &jpeg_b64)})).unwrap();
    assert_eq!(shown(&mut s).as_deref(), Some(jpeg));
    assert_eq!(lines(&s).len(), 1);
    // Taken away.
    s.run("contact.update", &json!({"uid": uid, "photo": ""})).unwrap();
    assert!(shown(&mut s).is_none() && lines(&s).is_empty());

    // A vCard 3.0 card (as Google's CardDAV keeps them) takes 3.0's form.
    let p = s.pim_mut("sample");
    let card = p.cards.iter_mut().find(|c| c.card.uid == uid).unwrap();
    card.card.version = "3.0".into();
    s.pim_revision += 1;
    s.run("contact.update", &json!({"uid": uid, "photo": uri("png", PNG_B64)})).unwrap();
    assert_eq!(lines(&s), [format!("PHOTO;ENCODING=b;TYPE=PNG:{PNG_B64}")]);
    assert_eq!(shown(&mut s).as_deref(), Some(PNG));

    // Refused, and the card left as it was.
    let big = mailcraft_model::base64::encode(&vec![0u8; 600 * 1024]);
    for bad in
        [uri("svg+xml", PNG_B64), "data:text/plain;base64,aGk=".into(), uri("png", "@@@"), uri("png", &big), "https://pics.example/p.jpg".into()]
    {
        let e = s.run("contact.update", &json!({"uid": uid, "photo": bad})).unwrap_err().to_string();
        assert!(e.contains("picture"), "{e}");
    }
    assert_eq!(lines(&s), [format!("PHOTO;ENCODING=b;TYPE=PNG:{PNG_B64}")]);

    // An Exchange account's contacts (sent to Graph and EWS field by field) don't keep one:
    // refused, rather than shown until the next sync takes it away; taking one away still works.
    assert!(s.keeps_contact_picture(None, Some(&uid)) && s.keeps_contact_picture(Some("sample"), None));
    let p = s.pim_mut("sample");
    p.carddav_home = Some("graph".into());
    if let Some(c) = p.cards.iter_mut().find(|c| c.card.uid == uid) {
        c.book = "contacts".into();
    }
    assert!(!s.keeps_contact_picture(None, Some(&uid)) && !s.keeps_contact_picture(Some("sample"), None));
    let e = s.run("contact.update", &json!({"uid": uid, "photo": uri("png", PNG_B64)})).unwrap_err().to_string();
    assert!(e.contains("Exchange"), "{e}");
    let e = s.run("contact.create", &json!({"name": "Sam", "photo": uri("png", PNG_B64)})).unwrap_err().to_string();
    assert!(e.contains("Exchange"), "{e}");
    s.run("contact.update", &json!({"uid": uid, "photo": ""})).unwrap();
    assert!(lines(&s).is_empty());
}

/// Promail: with an IMAP account and photos from the internet on, a sender with no contact photo
/// is asked of the internet (on the network layer's own threads); off, nobody is asked anything.
#[test]
fn senders_photos_are_asked_of_gravatar_only_while_it_is_on() {
    let mut s = sample_session("photos-web");
    s.run("account.add", &json!({"email": "ana@studio.test", "password": "pw"})).unwrap();
    s.take_jobs();
    assert!(s.prefs.web_photos, "on unless turned off");
    s.want_photos(&["Zoe@Gallery.example".into()]);
    let jobs = s.take_jobs();
    assert!(jobs.iter().any(|j| matches!(j, Job::FetchPhoto { email, web: true, .. } if email == "zoe@gallery.example")), "{jobs:?}");
    s.run("view.webPhotos", &json!({"on": false})).unwrap();
    s.want_photos(&["sam@else.example".into()]);
    assert!(!s.take_jobs().iter().any(|j| matches!(j, Job::FetchPhoto { .. })), "off: nothing asked");
}

/// Promail: no Exchange account, photos from the internet on: asked of the internet alone (no
/// account named, so none is signed in for it); a failure to ask (offline, nothing resolving
/// at start) is asked again in minutes, never taken for "none" for hours.
#[test]
fn a_failure_to_ask_is_asked_again_in_minutes() {
    let mut s = sample_session("photos-retry");
    s.run("account.add", &json!({"email": "ana@studio.test", "password": "pw"})).unwrap();
    s.take_jobs();
    let asked = |s: &mut Session| -> Vec<(String, String)> {
        s.take_jobs().into_iter().filter_map(|j| if let Job::FetchPhoto { account, email, .. } = j { Some((account, email)) } else { None }).collect()
    };
    s.want_photos(&["zoe@gallery.example".into(), "sam@gallery.example".into()]);
    assert_eq!(asked(&mut s), [(String::new(), "zoe@gallery.example".into()), (String::new(), "sam@gallery.example".into())]);
    let came = |s: &mut Session, email: &str, error: Option<&str>| {
        s.apply(Event::Photo { account: String::new(), email: email.into(), photo: None, error: error.map(Into::into), logo: false })
    };
    came(&mut s, "zoe@gallery.example", Some("the account is offline"));
    came(&mut s, "sam@gallery.example", None);
    s.clock.now += 60;
    s.want_photos(&["zoe@gallery.example".into(), "sam@gallery.example".into()]);
    assert!(asked(&mut s).is_empty(), "not at once");
    s.clock.now += 5 * 60;
    s.want_photos(&["zoe@gallery.example".into(), "sam@gallery.example".into()]);
    assert_eq!(asked(&mut s), [(String::new(), "zoe@gallery.example".into())], "the failure again in minutes; the none in hours");
}

/// Promail: a company's logo stands in for someone with no photo of their own, until one is
/// found: asked about again in hours, shown meanwhile, and a photo of their own replaces it
/// (a failure to ask keeps it shown).
#[test]
fn a_companys_logo_is_shown_until_a_photo_of_their_own_is_found() {
    let mut s = sample_session("photos-logo");
    s.run("account.add", &json!({"email": "rui@studio.test", "password": "pw"})).unwrap();
    s.take_jobs();
    let logo: &[u8] = b"\x89PNG\r\n\x1a\nlogo";
    let email = "ana@acme.co.ao";
    s.want_photos(&[email.into()]);
    assert_eq!(s.take_jobs().iter().filter(|j| matches!(j, Job::FetchPhoto { web: true, .. })).count(), 1);
    s.apply(Event::Photo { account: String::new(), email: email.into(), photo: Some(logo.to_vec()), error: None, logo: true });
    assert_eq!(s.photo(email).as_deref(), Some(logo));
    s.want_photos(&[email.into()]);
    assert!(s.take_jobs().is_empty());
    s.clock.now += 7 * 3600;
    s.want_photos(&[email.into()]);
    assert_eq!(s.take_jobs().len(), 1, "a logo is asked about again");
    assert_eq!(s.photo(email).as_deref(), Some(logo), "and shown meanwhile");
    s.apply(Event::Photo { account: String::new(), email: email.into(), photo: None, error: Some("offline".into()), logo: false });
    assert_eq!(s.photo(email).as_deref(), Some(logo), "a failure keeps it");
    s.clock.now += 5 * 60;
    s.want_photos(&[email.into()]);
    assert_eq!(s.take_jobs().len(), 1);
    s.apply(Event::Photo { account: String::new(), email: email.into(), photo: Some(PNG.to_vec()), error: None, logo: false });
    assert_eq!(s.photo(email).as_deref(), Some(PNG), "their own photo wins");
    s.clock.now += 30 * 86_400;
    s.want_photos(&[email.into()]);
    assert!(s.take_jobs().is_empty(), "and isn't asked about again");
}
