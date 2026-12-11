//! Engine tests: Promail's Chat module (the organisation's Campfire in a web view). Its address
//! comes from the settings (the organisation's first), and what the page says through the web
//! view becomes the unread count and notifications.

use crate::policy::Organisation;

use super::*;

fn org(v: Value) -> Organisation {
    Organisation::from_sources(vec![("test".into(), v, true)])
}

#[test]
fn the_chat_is_procenters_unless_set_otherwise() {
    let mut s = sample_session("chat-default");
    assert_eq!(s.chat_url().as_deref(), Some("https://talk.procenter.co.ao"));
    s.run("view.chat", &json!({})).unwrap();
    assert_eq!(s.module, crate::Module::Chat);
    // The person's own address, written without its scheme.
    s.run("chat.url", &json!({"url": "  chat.example.org/ "})).unwrap();
    assert_eq!(s.chat_url().as_deref(), Some("https://chat.example.org/"));
    assert!(s.run("chat.url", &json!({"url": "ftp://x.example"})).is_err(), "not a web address");
    assert!(s.run("chat.url", &json!({"url": "javascript:alert(1)"})).is_err());
    // Emptied: no chat, and nothing counted.
    s.chat_page_said(r#"{"t":"unread","n":4}"#, false);
    s.run("chat.url", &json!({"url": ""})).unwrap();
    assert_eq!(s.chat_url(), None);
    assert_eq!(s.chat_unread(), 0);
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
    for bad in ["", "nonsense", "[]", r#"{"t":"unread"}"#, r#"{"t":"unread","n":-1}"#, r#"{"t":"unread","n":"3"}"#, r#"{"t":"msg"}"#, r#"{"t":"other"}"#] {
        assert_eq!(parse_chat_said(bad), None, "{bad}");
    }
    let long = format!(r#"{{"t":"msg","from":"x","text":"{}"}}"#, "a".repeat(1000));
    let Some(ChatSaid::Message { text, .. }) = parse_chat_said(&long) else { panic!("a long message is still one") };
    assert_eq!(text.chars().count(), 201, "cut, with …");
}

#[test]
fn the_page_counts_unread_rooms_and_announces_messages_not_seen() {
    let mut s = sample_session("chat-ipc");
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
