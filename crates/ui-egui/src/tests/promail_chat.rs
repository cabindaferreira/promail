//! UI tests: Promail's Chat module, the organisation's chat page laid over its pane by the app.
//! Here (no web view) it offers the browser; with one, the pane asks for the page where it is,
//! and hidden under dialogs and menus; without one chosen it offers the services.

use super::*;

const SIZE: egui::Vec2 = egui::vec2(1280.0, 900.0);

/// The desktop as on Windows: the app lays a web view over the pane.
struct WebView;

impl crate::Services for WebView {
    fn clock(&self) -> (i64, i32) {
        (NOW, 0)
    }
    fn pick_files(&mut self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    fn save_path(&mut self, _: &str) -> Option<std::path::PathBuf> {
        None
    }
    fn open_path(&mut self, _: &std::path::Path) -> Result<(), String> {
        Ok(())
    }
    fn chat_web_available(&self) -> bool {
        true
    }
}

/// The sample's account as a mailbox of the company's: its chat is theirs.
fn of_the_company(a: &mut MailApp) {
    for x in &mut a.session.accounts {
        x.config.email = "riley@procenter.co.ao".into();
    }
}

fn shown(ctx: &egui::Context, a: &mut MailApp) -> Vec<String> {
    for _ in 0..2 {
        sized_frame(ctx, a, SIZE, vec![]);
    }
    drawn_strings(ctx, a, SIZE)
}

/// Chat in each of its states, for the tours (the language's, the layouts').
pub(crate) fn chat_tour(a: &mut MailApp, ctx: &egui::Context) {
    a.run("view.module", json!({"name": "chat"}));
    frame(ctx, a, vec![]);
    frame(ctx, a, vec![]);
    a.run("chat.url", json!({"url": "https://chat.example.org"}));
    a.session.chat_page_said(r#"{"t":"unread","n":3}"#, false);
    frame(ctx, a, vec![]);
    a.ui.chat.query = "relatório".into();
    frame(ctx, a, vec![]);
    a.ui.chat.query.clear();
}

#[test]
fn without_a_web_view_the_chat_opens_in_the_browser() {
    let (mut a, _) = app("promail-chat-browser");
    let ctx = egui::Context::default();
    of_the_company(&mut a);
    a.run("view.chat", json!({}));
    let drawn = shown(&ctx, &mut a);
    assert!(has(&drawn, "Abrir no navegador"), "{drawn:?}");
    assert!(has(&drawn, "https://talk.procenter.co.ao"), "{drawn:?}");
    let web = a.chat_web();
    assert!(!web.visible, "no page laid over it: {web:?}");
}

/// Someone from outside the company isn't told of its chat: they choose a service, with a click,
/// and its page is the one opened.
#[test]
fn from_outside_the_company_a_service_is_chosen() {
    let (mut a, _) = app("promail-chat-unset");
    a.services = Box::new(WebView);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.run("view.chat", json!({}));
    let drawn = shown(&ctx, &mut a);
    assert!(has(&drawn, "Ligar um serviço de mensagens"), "{drawn:?}");
    for c in &mailcraft_engine::CHAT_SERVICES {
        assert!(has(&drawn, c.name), "{}: {drawn:?}", c.name);
    }
    assert!(!drawn.iter().any(|d| d.contains("procenter") || d.contains("Chat da empresa")), "{drawn:?}");
    let web = a.chat_web();
    assert!(web.url.is_none() && !web.visible);
    let b = named(&ctx, &mut a, SIZE).iter().find(|n| n.name() == Some("Ligar: WhatsApp")).and_then(|n| n.rect).unwrap();
    for pressed in [true, false] {
        let e = egui::Event::PointerButton { pos: b.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        sized_frame(&ctx, &mut a, SIZE, vec![egui::Event::PointerMoved(b.center()), e]);
    }
    shown(&ctx, &mut a);
    let web = a.chat_web();
    assert_eq!(web.url.as_deref(), Some("https://web.whatsapp.com/"));
    assert!(web.visible, "{web:?}");
    // Its own search is in its page.
    a.ui.chat.query = "olá".into();
    crate::promail_chat::search_entered(&a.session, &mut a.ui);
    assert_eq!(a.chat_web().navigate, None);
}

/// Those of the company have its chat at once, and may choose another in the settings.
#[test]
fn the_companys_people_have_its_chat() {
    let (mut a, _) = app("promail-chat-company");
    a.session.prefs.classic_layout = false;
    a.services = Box::new(WebView);
    of_the_company(&mut a);
    let ctx = egui::Context::default();
    a.run("view.chat", json!({}));
    shown(&ctx, &mut a);
    assert_eq!(a.chat_web().url.as_deref(), Some("https://talk.procenter.co.ao"));
    a.act(crate::Action::ChatSettings);
    let drawn = shown(&ctx, &mut a);
    for what in ["Serviço de mensagens", "Chat da empresa", "Em uso", "Telegram", "O chat da sua empresa"] {
        assert!(has(&drawn, what), "{what}: {drawn:?}");
    }
}

#[test]
fn the_organisations_address_is_the_one_opened() {
    let (mut a, _) = app("promail-chat-org");
    a.services = Box::new(WebView);
    let ctx = egui::Context::default();
    let org = mailcraft_engine::policy::Organisation::from_sources(vec![(
        "test".into(),
        json!({"settings": {"chatUrl": {"value": "https://chat.company.example", "locked": true}}}),
        true,
    )]);
    a.session.set_organisation(org);
    a.run("view.chat", json!({}));
    shown(&ctx, &mut a);
    assert_eq!(a.chat_web().url.as_deref(), Some("https://chat.company.example"));
}

#[test]
fn the_page_is_laid_over_the_pane_and_hidden_under_a_dialog() {
    let (mut a, _) = app("promail-chat-web");
    a.services = Box::new(WebView);
    let ctx = egui::Context::default();
    of_the_company(&mut a);
    a.run("view.chat", json!({}));
    shown(&ctx, &mut a);
    let web = a.chat_web();
    assert_eq!(web.url.as_deref(), Some("https://talk.procenter.co.ao"));
    assert!(web.visible, "{web:?}");
    let [x, y, w, h] = web.rect;
    assert!(x > 0 && y > 0 && w > 400 && h > 300, "in the window, beside the rail: {web:?}");
    assert!(x + w <= SIZE.x as i32 && y + h <= SIZE.y as i32, "{web:?}");
    // A dialog: hidden, where it was.
    a.ui.dialog = Some(Dialog::new_event(&a.session, Some(NOW + 86_400)));
    shown(&ctx, &mut a);
    let under = a.chat_web();
    assert!(!under.visible, "under a dialog: {under:?}");
    assert_eq!(under.rect, web.rect);
    a.ui.dialog = None;
    shown(&ctx, &mut a);
    assert!(a.chat_web().visible, "back once it's closed");
    // Settings (the File page): hidden.
    a.ui.backstage = Some(crate::backstage::Backstage::new(crate::backstage::Page::Options));
    shown(&ctx, &mut a);
    assert!(!a.chat_web().visible, "under Settings");
    a.ui.backstage = None;
    // Another module: hidden.
    a.run("view.mail", json!({}));
    shown(&ctx, &mut a);
    assert!(!a.chat_web().visible, "Mail shown");
}

#[test]
fn the_page_says_unread_rooms_and_messages_come_are_announced() {
    let (mut a, _) = app("promail-chat-ipc");
    a.services = Box::new(WebView);
    let ctx = egui::Context::default();
    of_the_company(&mut a);
    a.run("view.chat", json!({}));
    shown(&ctx, &mut a);
    a.chat_web_said(r#"{"t":"unread","n":2}"#, true);
    assert_eq!(a.session.chat_unread(), 2);
    // Looked at: not announced; behind another window: announced.
    a.chat_web_said(r#"{"t":"msg","room":"Geral","from":"Ana","text":"Bom dia"}"#, true);
    assert!(a.session.take_chat_news().is_empty());
    a.chat_web_said(r#"{"t":"msg","room":"Geral","from":"Ana","text":"Bom dia"}"#, false);
    assert_eq!(a.session.take_chat_news().len(), 1);
    // In Mail: announced, and the rail's Chat shows the count.
    a.run("view.mail", json!({}));
    shown(&ctx, &mut a);
    a.chat_web_said(r#"{"t":"msg","room":"Geral","from":"Rui","text":"Olá"}"#, true);
    assert_eq!(a.session.take_chat_news().len(), 1);
}

#[test]
fn a_search_in_chat_goes_to_the_chats_search() {
    let (mut a, _) = app("promail-chat-search");
    a.services = Box::new(WebView);
    of_the_company(&mut a);
    a.run("view.chat", json!({}));
    a.ui.chat.query = "relatório final".into();
    crate::promail_chat::search_entered(&a.session, &mut a.ui);
    let web = a.chat_web();
    assert_eq!(web.navigate.as_deref(), Some("https://talk.procenter.co.ao/searches?q=relat%C3%B3rio%20final"));
    assert_eq!(a.chat_web().navigate, None, "once");
}

/// Another company's own chat: its address given, it's opened and kept to come back to; the top
/// bar searches it only when it's a Campfire.
#[test]
fn any_company_has_its_own_chat() {
    let (mut a, _) = app("promail-chat-other-company");
    a.session.prefs.classic_layout = false;
    a.services = Box::new(WebView);
    let ctx = egui::Context::default();
    a.run("chat.url", json!({"url": "chat.empresa.example"}));
    a.run("view.chat", json!({}));
    shown(&ctx, &mut a);
    assert_eq!(a.chat_web().url.as_deref(), Some("https://chat.empresa.example"));
    assert!(!a.session.chat_searches());
    a.chat_web_said(r#"{"t":"campfire"}"#, true);
    assert!(a.session.chat_searches());
    a.run("chat.service", json!({"service": "slack"}));
    assert!(!a.session.chat_searches());
    a.act(crate::Action::ChatSettings);
    let drawn = shown(&ctx, &mut a);
    assert!(has(&drawn, "https://chat.empresa.example") && has(&drawn, "Ligar"), "{drawn:?}");
    a.run("chat.service", json!({"service": ""}));
    shown(&ctx, &mut a);
    assert_eq!(a.chat_web().url.as_deref(), Some("https://chat.empresa.example"));
}
