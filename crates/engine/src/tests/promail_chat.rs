//! Engine tests: Promail's Chat module (the organisation's Campfire in a web view). Its address
//! comes from the settings (the organisation's first), and what the page says through the web
//! view becomes the unread count and notifications.

use crate::policy::Organisation;

use super::*;

fn org(v: Value) -> Organisation {
    Organisation::from_sources(vec![("test".into(), v, true)])
}

#[test]
fn the_companys_chat_is_for_its_mailboxes_only() {
    let mut s = sample_session("chat-company");
    assert!(!s.has_company_chat());
    assert_eq!(s.chat_url(), None, "someone from outside has none until they choose");
    let refused = s.run("chat.service", &json!({"service": "company"})).unwrap_err().to_string();
    assert!(refused.contains("own mailboxes") && !refused.contains("procenter"), "{refused}");
    // Nor by writing it in the settings' file.
    s.prefs.chat_service = "company".into();
    assert_eq!(s.chat_url(), None);
    s.prefs.chat_service.clear();
    for (email, theirs) in [
        ("ana@procenter.co.ao", true),
        ("Ana@BRALEZA.com", true),
        ("ana@angoprocurement.com", true),
        ("ana@tercasa.ao", true),
        ("ana@procenter.co.ao.evil.example", false),
        ("procenter.co.ao@gmail.com", false),
    ] {
        s.accounts[0].config.email = email.into();
        assert_eq!(s.chat_url().as_deref(), theirs.then_some("https://talk.procenter.co.ao"), "{email}");
    }
    // Another service chosen, and back.
    s.accounts[0].config.email = "ana@procenter.co.ao".into();
    s.run("chat.service", &json!({"service": "telegram"})).unwrap();
    assert_eq!(s.chat_url().as_deref(), Some("https://web.telegram.org/a/"));
    s.run("chat.service", &json!({"service": "company"})).unwrap();
    assert_eq!(s.chat_url().as_deref(), Some("https://talk.procenter.co.ao"));
}

#[test]
fn a_service_or_an_address_is_chosen() {
    let mut s = sample_session("chat-choose");
    s.run("view.chat", &json!({})).unwrap();
    assert_eq!(s.module, crate::Module::Chat);
    for c in &crate::CHAT_SERVICES {
        s.run("chat.service", &json!({"service": c.id})).unwrap();
        assert_eq!(s.chat_url().as_deref(), Some(c.url));
        assert_eq!(s.chat_service_shown().map(|x| x.id), Some(c.id));
        assert!(crate::chat_opens_inside(c.url, c.url));
    }
    assert!(s.run("chat.service", &json!({"service": "nope"})).is_err());
    // What the one before said is forgotten.
    s.chat_page_said(r#"{"t":"unread","n":4}"#, false);
    // An address of their own, written without its scheme, instead of the service.
    s.run("chat.url", &json!({"url": "  chat.example.org/ "})).unwrap();
    assert_eq!(s.chat_url().as_deref(), Some("https://chat.example.org/"));
    assert_eq!((s.chat_unread(), s.chat_service_shown()), (0, None));
    assert!(s.run("chat.url", &json!({"url": "ftp://x.example"})).is_err(), "not a web address");
    assert!(s.run("chat.url", &json!({"url": "javascript:alert(1)"})).is_err());
    s.chat_page_said(r#"{"t":"unread","n":4}"#, false);
    s.run("chat.url", &json!({"url": ""})).unwrap();
    assert_eq!((s.chat_url(), s.chat_unread()), (None, 0));
}

#[test]
fn a_services_sign_in_opens_inside_and_nothing_else() {
    use crate::chat_opens_inside as inside;
    let teams = crate::chat_service("teams").unwrap().url;
    assert!(inside("https://login.microsoftonline.com/common/oauth2", teams));
    assert!(!inside("https://login.microsoftonline.com.evil.example/", teams));
    assert!(!inside("http://login.microsoftonline.com/", teams), "https only");
    let whats = crate::chat_service("whatsapp").unwrap().url;
    assert!(inside("https://web.whatsapp.com/send?x=1", whats));
    assert!(!inside("https://notwhatsapp.com/", whats) && !inside("https://discord.com/", whats));
    // A company's own chat: its site, and where its people may sign in.
    assert!(inside("https://login.microsoftonline.com/x", "https://chat.empresa.example"));
    assert!(!inside("https://procenter.co.ao/", "https://talk.procenter.co.ao"));
}

#[test]
fn the_organisations_chat_address_comes_first() {
    let mut s = sample_session("chat-org");
    s.set_organisation(org(json!({"settings": {"chatUrl": {"value": "https://chat.company.example", "locked": true}}})));
    assert_eq!(s.chat_url().as_deref(), Some("https://chat.company.example"));
    let refused = s.run("chat.url", &json!({"url": "https://elsewhere.example"})).unwrap_err().to_string();
    assert!(refused.contains("Set by your organisation"), "{refused}");
    assert_eq!(s.chat_url().as_deref(), Some("https://chat.company.example"));
    // A default only: given once, the person may change it.
    let mut s = sample_session("chat-org-default");
    s.set_organisation(org(json!({"settings": {"chatUrl": {"value": "https://chat.company.example"}}})));
    assert_eq!(s.chat_url().as_deref(), Some("https://chat.company.example"));
    s.run("chat.url", &json!({"url": "https://mine.example"})).unwrap();
    assert_eq!(s.chat_url().as_deref(), Some("https://mine.example"));
}

#[test]
fn what_the_page_says_is_read_defensively() {
    use crate::{ChatSaid, parse_chat_said};
    assert_eq!(parse_chat_said(r#"{"t":"unread","n":3}"#), Some(ChatSaid::Unread(3)));
    assert_eq!(parse_chat_said(r#"{"t":"unread","n":0}"#), Some(ChatSaid::Unread(0)));
    assert_eq!(
        parse_chat_said(r#"{"t":"msg","room":"Geral","from":"Ana  Costa","text":"Olá\n a todos"}"#),
        Some(ChatSaid::Message { room: "Geral".into(), from: "Ana Costa".into(), text: "Olá a todos".into() })
    );
    for bad in
        ["", "nonsense", "[]", r#"{"t":"unread"}"#, r#"{"t":"unread","n":-1}"#, r#"{"t":"unread","n":"3"}"#, r#"{"t":"msg"}"#, r#"{"t":"other"}"#]
    {
        assert_eq!(parse_chat_said(bad), None, "{bad}");
    }
    let long = format!(r#"{{"t":"msg","from":"x","text":"{}"}}"#, "a".repeat(1000));
    let Some(ChatSaid::Message { text, .. }) = parse_chat_said(&long) else { panic!("a long message is still one") };
    assert_eq!(text.chars().count(), 201, "cut, with …");
}

#[test]
fn the_page_counts_unread_rooms_and_announces_messages_not_seen() {
    let mut s = sample_session("chat-ipc");
    s.prefs.chat_service = "whatsapp".into();
    s.chat_page_said(r#"{"t":"unread","n":2}"#, false);
    assert_eq!(s.chat_unread(), 2);
    s.chat_page_said(r#"{"t":"msg","room":"Geral","from":"Ana","text":"Bom dia"}"#, false);
    s.chat_page_said(r#"{"t":"msg","room":"Ana","from":"Ana","text":"Viste?"}"#, false);
    assert_eq!(s.take_chat_news(), vec![("Ana · Geral".to_string(), "Bom dia".to_string()), ("Ana".to_string(), "Viste?".to_string())]);
    assert!(s.take_chat_news().is_empty());
    // Looked at: not announced.
    s.chat_page_said(r#"{"t":"msg","room":"Geral","from":"Rui","text":"Olá"}"#, true);
    assert!(s.take_chat_news().is_empty());
    // Notifications off: nothing either.
    s.prefs.notify = false;
    s.chat_page_said(r#"{"t":"msg","room":"Geral","from":"Rui","text":"Olá"}"#, false);
    assert!(s.take_chat_news().is_empty());
}

#[test]
fn only_the_chats_own_site_opens_inside() {
    use crate::{chat_origin, same_origin};
    let chat = "https://talk.procenter.co.ao";
    assert_eq!(chat_origin("HTTPS://Talk.Procenter.co.ao:443/rooms/1?x#y").as_deref(), Some("https://talk.procenter.co.ao"));
    assert_eq!(chat_origin("http://localhost:3000/x").as_deref(), Some("http://localhost:3000"));
    assert!(same_origin("https://talk.procenter.co.ao/rooms/3", chat));
    assert!(same_origin("https://talk.procenter.co.ao", chat));
    assert!(!same_origin("https://talk.procenter.co.ao.evil.example/", chat));
    assert!(!same_origin("https://evil.example/?u=https://talk.procenter.co.ao", chat));
    assert!(!same_origin("https://user@evil.example", chat));
    assert!(!same_origin("http://talk.procenter.co.ao/", chat), "another scheme is another site");
    assert!(!same_origin("https://talk.procenter.co.ao:8443/", chat));
    assert!(!same_origin("about:blank", chat));
    assert!(!same_origin("javascript:alert(1)", chat));
}

/// As the README tells a company to set it, in its `policies.json`.
#[test]
fn a_company_gives_its_chat_to_its_people() {
    let mut s = sample_session("chat-policy");
    s.set_organisation(org(json!({"organisation": "A Minha Empresa", "settings": {"chatUrl": "https://chat.minhaempresa.com"}})));
    assert_eq!(s.chat_url().as_deref(), Some("https://chat.minhaempresa.com"));
    let mut s = sample_session("chat-policy-service");
    s.set_organisation(org(json!({"settings": {"chatService": "teams"}})));
    assert_eq!(s.chat_service_shown().map(|c| c.name), Some("Microsoft Teams"));
}
