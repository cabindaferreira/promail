//! Promail's AI in the window: what the model's answers are made into, the key going to the
//! keychain through the bus, a message's IA strip putting what was written in place of the text,
//! and Perguntar à IA searching the mail with the model's searches and answering from them.

use promail_engine::model::{EmailAddress, Event, Job};
use serde_json::json;

use super::ask::{searches, words};
use super::compose::{ComposeAi, Kind, clean};
use super::merge::personalise_question;
use super::*;
use crate::tests::{app, frame};

#[test]
fn answers_are_made_plain_text() {
    assert_eq!(clean("Assunto: Reunião\n\n**Olá** Ana,\n# Pontos\n* um\n  * dois\n"), "Olá Ana,\nPontos\n• um\n  * dois");
    assert_eq!(clean("  Bom dia  \n"), "Bom dia");
}

#[test]
fn the_models_searches_are_read() {
    let said = "1. from:rui orçamento\n- subject:\"orçamento 2027\"\n`has:attachment fatura`\nPesquisas:\nfrom:rui orçamento\nmais uma\n";
    assert_eq!(searches(said), vec!["from:rui orçamento", "subject:\"orçamento 2027\"", "has:attachment fatura"]);
    assert_eq!(words("Quando é a reunião sobre o orçamento com a Procenter?"), vec!["orçamento", "procenter", "reunião"]);
}

#[test]
fn a_merge_personalises_for_the_person() {
    let q = personalise_question(&EmailAddress::new("Ana Lima", "ana@x.ao"), "Olá Ana", " tom caloroso ");
    assert!(q.contains("Ana Lima <ana@x.ao>") && q.contains("Instruções: tom caloroso") && q.ends_with("Olá Ana"), "{q}");
    let q = personalise_question(&EmailAddress::new("", "rui@x.ao"), "Olá", "");
    assert!(q.contains("destinatário rui@x.ao.") && q.contains("Adapta ligeiramente"), "{q}");
}

/// The jobs the session handed out this frame (the null backend drops them; they're taken
/// before it can).
fn jobs(a: &mut crate::MailApp) -> Vec<Job> {
    a.session.take_jobs()
}

#[test]
fn the_key_goes_to_the_keychain_through_the_bus_and_the_card_shows() {
    let (mut a, _dir) = app("promail-ai-key");
    let ctx = egui::Context::default();
    frame(&ctx, &mut a, vec![]);
    a.ui.backstage = Some(crate::backstage::Backstage::new(crate::backstage::Page::Options));
    crate::tests::options_part(&mut a, crate::backstage::Section::Agents);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Inteligência artificial"), "{texts:?}");
    assert!(crate::tests::has(&texts, "Chave da API"), "{texts:?}");
    lock(&bus(&ctx)).key_to_keep = Some("sk-abc".into());
    a.session.take_jobs();
    let mut out = Vec::new();
    let t = a.ui.tokens;
    crate::promail_ia::frame(&mut a.session, &t, &ctx, &mut out);
    assert!(a.session.prefs.ai_key);
    assert!(matches!(&jobs(&mut a)[..], [Job::AiKey { key }] if key.0 == "sk-abc"));
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Chave da API ✔"), "{texts:?}");
    // Off: the windows aren't there.
    a.run("ai.settings", json!({"enabled": false}));
    open(&ctx, Window::Ask);
    crate::promail_ia::frame(&mut a.session, &t, &ctx, &mut out);
    assert!(!lock(&bus(&ctx)).enabled);
    assert!(!lock(&bus(&ctx)).ask.open);
}

/// A new message always shows Escrever com IA: with the AI off its menu leads to the settings.
#[test]
fn a_new_message_offers_the_ai_even_when_it_is_off() {
    let (mut a, _dir) = app("promail-ai-off-button");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.run("ai.settings", json!({"enabled": false}));
    a.run("mail.new", json!({}));
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "IA"), "{texts:?}");
    crate::tests::click_named(&ctx, &mut a, "Escrever com IA");
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "A IA ainda não está ligada."), "{texts:?}");
    crate::tests::click_named(&ctx, &mut a, "Ligar a IA…");
    frame(&ctx, &mut a, vec![]);
    assert!(a.ui.backstage.is_some(), "Options opened");
}

#[test]
fn what_the_ai_wrote_takes_the_texts_place() {
    let (mut a, _dir) = app("promail-ai-compose");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.session.prefs.ai_key = true;
    a.run("mail.new", json!({}));
    a.run("compose.update", json!({"to": "ana@example.org", "body": "ola ana tudo bem"}));
    frame(&ctx, &mut a, vec![]);
    let c = a.session.compose.clone().expect("a message being written");
    let own = super::compose::own_end(&c);
    assert_eq!(c.body.chars().take(own).collect::<String>(), "ola ana tudo bem");
    // As the menu's Melhorar o texto asks it, and the answer come.
    {
        let b = bus(&ctx);
        let mut b = lock(&b);
        b.composes
            .insert(c.id, ComposeAi { open: true, kind: Kind::Improve, range: 0..own, body_then: c.body.clone(), busy: true, ..Default::default() });
        b.compose_asks.push((c.id, super::writer(), "Melhora: ola ana tudo bem".into()));
    }
    a.session.take_jobs();
    let t = a.ui.tokens;
    let mut out = Vec::new();
    crate::promail_ia::frame(&mut a.session, &t, &ctx, &mut out);
    let asked = jobs(&mut a).into_iter().find_map(|j| match j {
        Job::Ai { id, ask } => Some((id, ask)),
        _ => None,
    });
    let (id, ask) = asked.expect("the question went to the network layer");
    assert_eq!(ask.system, super::writer());
    a.session.apply(Event::AiAnswer { id, answer: Ok("**Olá Ana**, tudo bem?".into()) });
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Olá Ana, tudo bem?"), "{texts:?}");
    crate::tests::click_named(&ctx, &mut a, "Substituir o texto");
    frame(&ctx, &mut a, vec![]);
    let body = a.session.compose.as_ref().map(|c| c.body.clone()).unwrap_or_default();
    assert!(body.starts_with("Olá Ana, tudo bem?"), "{body:?}");
    assert!(!body.contains("ola ana"), "{body:?}");
    assert!(!lock(&bus(&ctx)).composes.contains_key(&c.id), "the strip closes once it's put in");
}

#[test]
fn a_question_is_answered_from_what_the_searches_find() {
    let (mut a, _dir) = app("promail-ai-ask");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.session.prefs.ai_key = true;
    frame(&ctx, &mut a, vec![]);
    let t = a.ui.tokens;
    let mut out = Vec::new();
    open(&ctx, Window::Ask);
    frame(&ctx, &mut a, vec![]);
    lock(&bus(&ctx)).ask.question = "Quando é a revisão do storyboard?".into();
    a.session.take_jobs();
    crate::tests::click_named(&ctx, &mut a, "Perguntar");
    // Asked in the frame the click is in; the job taken before the frame's end hands it out.
    let first = lock(&bus(&ctx)).ask.stage_id().expect("asked for searches");
    a.session.apply(Event::AiAnswer { id: first, answer: Ok("subject:storyboard\nreview".into()) });
    a.session.take_jobs();
    crate::promail_ia::frame(&mut a.session, &t, &ctx, &mut out);
    let (second, told) = jobs(&mut a)
        .into_iter()
        .find_map(|j| if let Job::Ai { id, ask } = j { Some((id, ask.turns[0].text.clone())) } else { None })
        .expect("asked the question with the mail found");
    assert!(told.contains("Storyboard review on Thursday") && told.contains("[1]"), "{told}");
    a.session.apply(Event::AiAnswer { id: second, answer: Ok("Na quinta-feira [1].".into()) });
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Na quinta-feira [1]."), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("[1] ") && t.contains("Storyboard")), "{texts:?}");
    // Nothing on screen changed meanwhile: no search in the box.
    assert!(a.session.search.is_none());
}

#[test]
fn the_models_message_references_are_numbered() {
    use super::markdown::{Block, Span, parse};
    let k = "sample:7:12:INBOX";
    let key = promail_engine::model::MessageKey::from_id(k).expect("a key");
    let doc = parse(&format!("Ver [[{k}]] e [[ {k} ]], não [[isto]]."));
    assert_eq!(doc.messages, vec![key]);
    let Block::Paragraph(spans) = &doc.blocks[0] else { panic!("{doc:?}") };
    assert_eq!(spans.iter().filter(|s| **s == Span::Message(1)).count(), 2, "{spans:?}");
    assert_eq!(super::markdown::plain(&doc), "Ver [1] e [1], não [[isto]].");
    assert_eq!(super::markdown::plain(&parse("sem [[ fim")), "sem [[ fim");
}

#[test]
fn an_answer_in_markdown_is_drawn_formatted() {
    use super::markdown::{Block, Span, parse, plain};
    let text = "### Faturas de novembro\n\nRecebeu **3 faturas**, uma *em atraso*:\n\n- **EDP** — 120 €\n- Água — ver [site](https://example.com/a)\n  1. detalhe\n\n| Fornecedor | Valor |\n|---|---:|\n| EDP | 120 € |\n\n```\nnome,valor\nEDP,120\n```";
    let doc = parse(text);
    assert!(
        matches!(&doc.blocks[0], Block::Heading(3, s) if s == &vec![Span::Text { text: "Faturas de novembro".into(), bold: false, italic: false, code: false }]),
        "{:?}",
        doc.blocks[0]
    );
    let Block::Paragraph(p) = &doc.blocks[1] else { panic!("{:?}", doc.blocks[1]) };
    assert!(p.contains(&Span::Text { text: "3 faturas".into(), bold: true, italic: false, code: false }), "{p:?}");
    assert!(p.contains(&Span::Text { text: "em atraso".into(), bold: false, italic: true, code: false }), "{p:?}");
    assert!(matches!(&doc.blocks[2], Block::Item { depth: 0, marker, .. } if marker == "•"));
    assert!(
        matches!(&doc.blocks[3], Block::Item { spans, .. } if spans.contains(&Span::Link { text: "site".into(), url: "https://example.com/a".into() }))
    );
    assert!(matches!(&doc.blocks[4], Block::Item { depth: 1, marker, .. } if marker == "1."));
    assert!(matches!(&doc.blocks[5], Block::Table(rows) if rows.len() == 2 && rows[0].len() == 2));
    assert!(matches!(&doc.blocks[6], Block::Code(c) if c == "nome,valor\nEDP,120"));
    let copied = plain(&doc);
    assert!(!copied.contains("**") && !copied.contains("###") && !copied.contains("|---"), "{copied}");
    // An address's underscores and a lone star stay as written.
    let doc = parse("Escreva a ana_lima@x.ao * ou 2 * 3");
    assert_eq!(plain(&doc), "Escreva a ana_lima@x.ao * ou 2 * 3");

    // In the window: the words without their marks.
    let (mut a, _dir) = app("promail-ai-markdown");
    let ctx = egui::Context::default();
    a.session.prefs.ai_key = true;
    frame(&ctx, &mut a, vec![]);
    open(&ctx, Window::Assistant);
    {
        let b = bus(&ctx);
        let mut b = lock(&b);
        b.assistant.chat.say(&mut a.session, "Que faturas recebi?");
    }
    let id = lock(&bus(&ctx)).assistant.chat.waiting.expect("asked");
    a.session.apply(Event::AiReply { id, reply: Ok(promail_engine::model::ai::AiReply { text: text.into(), calls: Vec::new() }) });
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Faturas de novembro"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "3 faturas"), "{texts:?}");
    assert!(crate::tests::has(&texts, "Fornecedor"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("**") || t.contains("###") || t.contains("|---")), "{texts:?}");
}

/// A whole request with a scripted model: it searches, then reads, then answers. The user sees
/// their words, a line of what it's doing while it works, one folded "Passos" line and the
/// answer: never the tools' names, their JSON or what the model said between calls.
#[test]
fn a_two_step_request_shows_only_the_answer() {
    use promail_engine::model::ai::{AiCall, AiReply};
    let (mut a, _dir) = app("promail-ai-two-steps");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.session.prefs.ai_key = true;
    frame(&ctx, &mut a, vec![]);
    open(&ctx, Window::Assistant);
    frame(&ctx, &mut a, vec![]);
    lock(&bus(&ctx)).assistant.input = "O que diz a Ana sobre a mistura de som?".into();
    a.session.take_jobs();
    crate::tests::click_named(&ctx, &mut a, "Enviar");
    let waiting = |ctx: &egui::Context| lock(&bus(ctx)).assistant.chat.waiting;
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "A pensar…"), "{texts:?}");

    // 1. A search, with words between the calls.
    let id = waiting(&ctx).expect("asked");
    let search = AiCall { id: "c1".into(), name: "search_mail".into(), args: json!({"query": "from:ana mix"}), signature: String::new() };
    a.session
        .apply(Event::AiReply { id, reply: Ok(AiReply { text: "Vou chamar search_mail {\"query\": \"from:ana\"}".into(), calls: vec![search] }) });
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "A procurar nas mensagens…"), "{texts:?}");
    let key = {
        let b = bus(&ctx);
        let b = lock(&b);
        b.assistant.chat.subjects.iter().find(|(_, s)| s.as_str() == "Sound mix, version 3").map(|(k, _)| k.clone()).expect("found")
    };

    // 2. It reads it.
    let id = waiting(&ctx).expect("asked again with what the search found");
    let read = AiCall { id: "c2".into(), name: "read_message".into(), args: json!({"key": key}), signature: String::new() };
    a.session.apply(Event::AiReply { id, reply: Ok(AiReply { text: String::new(), calls: vec![read] }) });
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "A ler as mensagens…"), "{texts:?}");

    // 3. Its answer.
    let id = waiting(&ctx).expect("asked again with the message");
    a.session
        .apply(Event::AiReply {
            id, reply: Ok(AiReply { text: format!("A Ana diz que a **versão 3** está pronta [[{key}]]."), calls: Vec::new() })
        });
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "A Ana diz que a "), "{texts:?}");
    assert!(texts.iter().any(|t| t == "versão 3"), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("↗ [1] ") && t.contains("Sound mix")), "{texts:?}");
    assert!(crate::tests::has(&texts, "Passos (2)"), "{texts:?}");
    assert!(!crate::tests::has(&texts, "A procurar nas mensagens…"), "the status line went: {texts:?}");
    for leak in ["search_mail", "read_message", "{\"", "\"key\"", "Vou chamar", "Pesquisei", "**", "[[", "sample:"] {
        assert!(!texts.iter().any(|t| t.contains(leak)), "{leak} shown: {texts:?}");
    }
    // The steps open on a click.
    crate::tests::click_named(&ctx, &mut a, "Passos (2)");
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Pesquisei «from:ana mix»"), "{texts:?}");
}

#[test]
fn the_assistant_opens_with_ctrl_shift_i_and_asks_before_deleting_for_good() {
    use promail_engine::model::ai::{AiCall, AiReply};
    let (mut a, _dir) = app("promail-ai-assistant");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.session.prefs.ai_key = true;
    frame(&ctx, &mut a, vec![]);
    frame(&ctx, &mut a, vec![crate::tests::key(egui::Key::I, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT)]);
    assert!(lock(&bus(&ctx)).assistant.open, "Ctrl+Shift+I opens it");
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Assistente Promail"), "{texts:?}");

    let m = a.session.folder_state("sample", "INBOX").messages.iter().find(|m| !m.flags.deleted).cloned().expect("a message");
    let key = m.key.to_id();
    lock(&bus(&ctx)).assistant.input = "Apaga a primeira para sempre".into();
    a.session.take_jobs();
    crate::tests::click_named(&ctx, &mut a, "Enviar");
    // Asked in the frame the click is in (the job handed out at its end): its number.
    let waiting = |ctx: &egui::Context| lock(&bus(ctx)).assistant.chat.waiting;
    let id = waiting(&ctx).expect("the model asked");
    let delete = AiCall {
        id: "c1".into(),
        name: "act_on_messages".into(),
        args: json!({"keys": [key], "action": "delete", "permanent": true}),
        signature: String::new(),
    };
    a.session.apply(Event::AiReply { id, reply: Ok(AiReply { text: String::new(), calls: vec![delete] }) });
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Precisa da sua aprovação"), "{texts:?}");
    assert!(crate::tests::has(&texts, "Apagar para sempre 1 mensagem (não se pode anular)"), "{texts:?}");
    crate::tests::click_named(&ctx, &mut a, "Recusar");
    frame(&ctx, &mut a, vec![]);
    assert!(a.session.folder_state("sample", "INBOX").messages.iter().any(|x| x.key == m.key && !x.flags.deleted), "not deleted");
    let id = waiting(&ctx).expect("the model told it was refused");
    a.session.apply(Event::AiReply { id, reply: Ok(AiReply { text: format!("Não apaguei [[{key}]]."), calls: Vec::new() }) });
    frame(&ctx, &mut a, vec![]);
    let texts = crate::tests::drawn_strings(&ctx, &mut a, egui::vec2(1280.0, 800.0));
    assert!(crate::tests::has(&texts, "Recusado."), "{texts:?}");
    assert!(crate::tests::has(&texts, "Não apaguei "), "{texts:?}");
    assert!(texts.iter().any(|t| t == "[1]"), "{texts:?}");
    assert!(texts.iter().any(|t| t.starts_with("↗ [1] ")), "{texts:?}");
}
