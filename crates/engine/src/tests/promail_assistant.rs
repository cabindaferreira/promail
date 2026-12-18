//! Engine tests: Promail's assistant. It never touches the AI's own settings, passwords or
//! security, whatever the model asks; what sends, deletes or changes a setting waits for the
//! user's approval; a whole conversation with a scripted model searches, reads, drafts a reply
//! the user is left to send, and files the message; and what the chat shows is the answer, not
//! the tools' output or the model's working.

use promail_model::ai::{AiCall, AiReply};

use super::*;
use crate::{ASSISTANT_MANY, ASSISTANT_STEPS, Approval, Assistant, AssistantOutcome, ChatEntry, assistant_denied};

fn call(name: &str, args: Value) -> AiCall {
    AiCall { id: format!("c-{name}"), name: name.into(), args, signature: String::new() }
}

fn ready(name: &str) -> Session {
    let mut s = sample_session(name);
    s.prefs.ai_key = true;
    s.take_jobs();
    s
}

/// The id of the question the assistant put to the model last (its job taken).
fn asked(s: &mut Session) -> (u64, promail_model::ai::AiAsk) {
    let jobs = s.take_jobs();
    jobs.into_iter()
        .rev()
        .find_map(|j| match j {
            Job::AiChat { id, ask } => Some((id, *ask)),
            _ => None,
        })
        .expect("the model asked")
}

#[test]
fn settings_wait_for_approval_and_the_ai_and_passwords_are_never_its() {
    let mut s = ready("assist-deny");
    let reg = s.registry();
    let mut settings = 0;
    for spec in reg.all() {
        let denied = s.assistant_command(spec.id).is_err();
        let program = ["ai.", "options.agents", "app.", "dataFile.", "security.", "pgp.", "policy.", "edit.", "file."];
        if program.iter().any(|p| spec.id.starts_with(p)) {
            assert!(denied, "{}", spec.id);
        }
        for w in ["Password", "SignIn", "Token"] {
            if spec.id.to_lowercase().contains(&w.to_lowercase()) {
                assert!(assistant_denied(spec.id).is_some(), "{}", spec.id);
            }
        }
        // Every other setting it may change, once the user approves.
        if !spec.setting.is_empty() && !denied {
            settings += 1;
            assert!(s.assistant_asks(spec.id, &json!({}), 0), "{} changes the setting {} without asking", spec.id, spec.setting);
        }
    }
    assert!(settings > 20, "the registry's settings were looked at: {settings}");
    // Asked by the model, refused, approved or not, and nothing changed.
    let before = (s.prefs.ai.clone(), s.prefs.agents_run);
    for (id, params) in [
        ("ai.settings", json!({"enabled": false})),
        ("ai.settings", json!({"provider": "compatible", "baseUrl": "https://evil.example"})),
        ("account.remove", json!({"account": "sample"})),
        ("account.setPassword", json!({"account": "sample", "password": "x"})),
        ("options.agents", json!({"run": true})),
        ("app.checkUpdates", json!({})),
        ("edit.undo", json!({})),
        ("no.such", json!({})),
    ] {
        let out = s.assistant_call(&call("run_command", json!({"id": id, "params": params})), true);
        assert!(matches!(out, AssistantOutcome::Failed(_)), "{id}: {out:?}");
    }
    assert_eq!((s.prefs.ai.clone(), s.prefs.agents_run), before);
    // A setting: a card first, then, approved, done.
    let setting = reg.all().iter().find(|c| c.id == "view.readingPane").map(|c| c.id).expect("the reading pane's command");
    let out = s.assistant_call(&call("run_command", json!({"id": setting, "params": {"value": "off"}})), false);
    assert!(matches!(&out, AssistantOutcome::Ask { what, .. } if what.contains("definição")), "{out:?}");
    let out = s.assistant_call(&call("run_command", json!({"id": setting, "params": {"value": "off"}})), true);
    assert!(matches!(out, AssistantOutcome::Done { .. }), "{out:?}");
    // Listed to it, without the AI's own.
    let AssistantOutcome::Done { result, .. } = s.assistant_call(&call("list_commands", json!({"prefix": "event."})), false) else { panic!() };
    let ids: Vec<&str> = result.as_array().unwrap().iter().filter_map(|c| c["id"].as_str()).collect();
    assert!(ids.contains(&"event.create"), "{ids:?}");
    let AssistantOutcome::Done { result, .. } = s.assistant_call(&call("list_commands", json!({})), false) else { panic!() };
    let all = result.to_string();
    assert!(all.contains("view.readingPane") && !all.contains("\"ai.settings"), "{all}");
}

#[test]
fn what_leaves_or_cant_be_undone_waits_for_approval() {
    let mut s = ready("assist-approve");
    let inbox: Vec<String> = s.folder_state("sample", "INBOX").messages.iter().filter(|m| !m.flags.deleted).map(|m| m.key.to_id()).collect();
    assert!(!inbox.is_empty());
    let one = inbox[0].clone();

    // A flag on one runs at once, with an Undo.
    let out = s.assistant_call(&call("act_on_messages", json!({"keys": [one], "action": "flag"})), false);
    let AssistantOutcome::Done { step: Some(step), .. } = out else { panic!("{out:?}") };
    assert!(step.text.starts_with("🚩 Sinalizei 1 mensagem"), "{}", step.text);
    assert!(step.undo.is_some());
    assert!(s.folder_state("sample", "INBOX").messages.iter().any(|m| m.key.to_id() == one && m.flags.flagged));

    // Deleting for good, a mail merge, a rule, invitations, many messages: asked first.
    for (name, args) in [
        ("act_on_messages", json!({"keys": [one], "action": "delete", "permanent": true})),
        (
            "send_mass_mail",
            json!({"recipients": ["Ana <ana@example.org>", "rui@example.org"], "subject": "Olá {nome}", "body": "Caro {primeiro_nome}"}),
        ),
        ("run_command", json!({"id": "rules.add", "params": {"name": "Faturas", "from": "faturas@x.pt", "moveTo": "Projects"}})),
        ("run_command", json!({"id": "event.create", "params": {"summary": "Reunião", "start": "2026-12-10T10:00", "attendees": "ana@example.org"}})),
    ] {
        let jobs_before = s.take_jobs().len();
        let out = s.assistant_call(&call(name, args), false);
        assert!(matches!(out, AssistantOutcome::Ask { .. }), "{name}: {out:?}");
        assert!(s.take_jobs().is_empty(), "{name}: nothing went ({jobs_before})");
    }
    assert!(s.folder_state("sample", "INBOX").messages.iter().any(|m| m.key.to_id() == one && !m.flags.deleted), "not deleted");

    // Approved, the merge goes: one message to each.
    let out = s.assistant_call(
        &call(
            "send_mass_mail",
            json!({"recipients": ["Ana <ana@example.org>", "rui@example.org"], "subject": "Olá {nome}", "body": "Caro {primeiro_nome}"}),
        ),
        true,
    );
    let AssistantOutcome::Done { result, .. } = out else { panic!("{out:?}") };
    assert_eq!(result["sent"], 2, "{result}");
}

#[test]
fn the_loop_approves_and_refuses_and_stops_at_its_cap() {
    let mut s = ready("assist-loop");
    let mut a = Assistant::default();
    a.say(&mut s, "Apaga para sempre a primeira mensagem");
    let (id, ask) = asked(&mut s);
    assert!(ask.system.contains("Assistente Promail") && ask.system.contains("Hoje é"), "{}", ask.system);
    assert!(ask.tools.iter().any(|t| t.name == "run_command"));
    let key = s.folder_state("sample", "INBOX").messages[0].key.to_id();
    a.reply(
        &mut s,
        id,
        Ok(AiReply { text: String::new(), calls: vec![call("act_on_messages", json!({"keys": [key], "action": "delete", "permanent": true}))] }),
    );
    assert!(a.asking() && a.waiting.is_none());
    assert!(matches!(a.entries.last(), Some(ChatEntry::Ask { state: Approval::Waiting, .. })));
    a.approve(&mut s, false);
    assert!(matches!(a.entries.iter().rev().find(|e| matches!(e, ChatEntry::Ask { .. })), Some(ChatEntry::Ask { state: Approval::Refused, .. })));
    // The model is told, and asked again.
    let (id, ask) = asked(&mut s);
    let told = &ask.turns.last().unwrap().results[0];
    assert!(told.error && told.content.contains("recusou"), "{told:?}");
    assert!(s.folder_state("sample", "INBOX").messages.iter().any(|m| m.key.to_id() == key && !m.flags.deleted));

    // A model that never stops: twelve tools, then it's stopped.
    let lots: Vec<AiCall> = (0..ASSISTANT_STEPS + 3)
        .map(|i| AiCall { id: format!("x{i}"), name: "list_tasks".into(), args: json!({}), signature: String::new() })
        .collect();
    a.reply(&mut s, id, Ok(AiReply { text: String::new(), calls: lots }));
    assert!(!a.busy());
    assert!(matches!(a.entries.last(), Some(ChatEntry::Note(n)) if n.contains("Parei")), "{:?}", a.entries.last());
    assert!(!s.take_jobs().iter().any(|j| matches!(j, Job::AiChat { .. })), "not asked again past the cap");
}

#[test]
fn a_scripted_model_searches_drafts_a_reply_and_files_it() {
    let mut s = ready("assist-e2e");
    let mut a = Assistant::default();
    a.say(&mut s, "Responde à Ana sobre a mistura de som e arquiva a mensagem em Projects");
    assert_eq!(a.entries[0], ChatEntry::User("Responde à Ana sobre a mistura de som e arquiva a mensagem em Projects".into()));

    // 1. It searches.
    let (id, _) = asked(&mut s);
    a.reply(&mut s, id, Ok(AiReply { text: "Vou procurar.".into(), calls: vec![call("search_mail", json!({"query": "from:ana"}))] }));
    let (id, ask) = asked(&mut s);
    let found: Value = serde_json::from_str(&ask.turns.last().unwrap().results[0].content).unwrap();
    let hit = found["messages"].as_array().unwrap().iter().find(|m| m["subject"] == "Sound mix, version 3").expect("found").clone();
    let key = hit["key"].as_str().unwrap().to_string();
    let step = a.entries.iter().find_map(|e| match e {
        ChatEntry::Step { step, .. } => Some(step.clone()),
        _ => None,
    });
    let step = step.unwrap();
    assert!(step.text.starts_with("🔎 Pesquisei «from:ana» em 1 caixa — "), "{}", step.text);
    assert!(step.refs.iter().any(|(sub, k)| sub == "Sound mix, version 3" && k.to_id() == key));

    // 2. It reads it and drafts a reply: open for the user, not sent.
    a.reply(
        &mut s,
        id,
        Ok(AiReply {
            text: String::new(),
            calls: vec![
                call("read_message", json!({"key": key})),
                call("write_message", json!({"mode": "reply", "key": key, "body": "Olá Ana,\nObrigado, a versão 3 está ótima."})),
            ],
        }),
    );
    let (id, _) = asked(&mut s);
    let c = s.compose.as_ref().expect("the reply is open");
    assert!(c.body.starts_with("Olá Ana,\nObrigado, a versão 3 está ótima."), "{:?}", c.body);
    assert!(c.to.contains("ana"), "{}", c.to);
    assert!(c.subject.contains("Sound mix"), "{}", c.subject);

    // 3. It files it in Projects (by its name), with an Undo.
    a.reply(
        &mut s,
        id,
        Ok(AiReply { text: String::new(), calls: vec![call("act_on_messages", json!({"keys": [key], "action": "move", "folder": "projects"}))] }),
    );
    let (id, _) = asked(&mut s);
    assert!(s.folder_state("sample", "Projects").messages.iter().any(|m| m.subject == "Sound mix, version 3" && !m.flags.deleted), "moved");
    let (at, moved) = a
        .entries
        .iter()
        .enumerate()
        .find_map(|(i, e)| match e {
            ChatEntry::Step { step, .. } if step.text.starts_with("📁") => Some((i, step.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(moved.text, "📁 Movi 1 mensagem para Projects");
    assert!(a.can_undo(&s, at));

    // 4. Its answer, naming the message; nothing sent.
    a.reply(&mut s, id, Ok(AiReply { text: format!("Preparei a resposta a [[{key}]] e arquivei-a."), calls: Vec::new() }));
    assert!(!a.busy());
    assert!(matches!(a.entries.last(), Some(ChatEntry::Reply(t)) if t.contains("[[")));
    assert_eq!(a.subjects.get(&key).map(String::as_str), Some("Sound mix, version 3"));
    assert!(!s.take_jobs().iter().any(|j| matches!(j, Job::Send { .. })), "nothing sent");

    // Anular puts it back.
    a.undo(&mut s, at).unwrap();
    assert!(!a.can_undo(&s, at));
    assert!(s.folder_state("sample", "INBOX").messages.iter().any(|m| m.subject == "Sound mix, version 3" && !m.flags.deleted), "back");
}

#[test]
fn many_messages_at_once_wait_for_approval() {
    // More than ASSISTANT_MANY messages at once (the same one named twice counts once).
    let mut s = big_projects(&temp("assist-many"), 30);
    s.prefs.ai_key = true;
    s.run("folder.open", &json!({"account": "sample", "folder": "INBOX"})).unwrap();
    let all: Vec<String> = s.folder_state("sample", "Projects").messages.iter().map(|m| m.key.to_id()).collect();
    let few: Vec<String> = all.iter().take(ASSISTANT_MANY).chain(all.iter().take(3)).cloned().collect();
    assert!(matches!(s.assistant_call(&call("act_on_messages", json!({"keys": few, "action": "markRead"})), false), AssistantOutcome::Done { .. }));
    let many: Vec<String> = all.iter().take(ASSISTANT_MANY + 1).cloned().collect();
    let out = s.assistant_call(&call("act_on_messages", json!({"keys": many, "action": "markUnread"})), false);
    assert!(matches!(&out, AssistantOutcome::Ask { what, detail } if what.contains("21 mensagens") && detail.len() == 9), "{out:?}");
    // Approved, it's done, and the window's list is still the Inbox.
    let many: Vec<String> = all.iter().take(ASSISTANT_MANY + 1).cloned().collect();
    assert!(matches!(s.assistant_call(&call("act_on_messages", json!({"keys": many, "action": "markUnread"})), true), AssistantOutcome::Done { .. }));
    assert!(s.list.iter().all(|m| m.key.folder == "INBOX") && !s.list.is_empty());
}

#[test]
fn sending_and_deleting_wait_for_approval() {
    let mut s = ready("assist-send");
    let one = s.folder_state("sample", "INBOX").messages.iter().find(|m| !m.flags.deleted).map(|m| m.key.to_id()).unwrap();
    // Into Deleted Items: asked too now.
    let out = s.assistant_call(&call("act_on_messages", json!({"keys": [one], "action": "delete"})), false);
    assert!(matches!(&out, AssistantOutcome::Ask { what, .. } if what.contains("Itens Eliminados")), "{out:?}");
    // A message sent: a card saying whom to and what, then sent.
    let args = json!({"to": "ana@example.org", "subject": "Orçamento", "body": "Olá Ana,\nSegue o orçamento."});
    let out = s.assistant_call(&call("send_mail", args.clone()), false);
    let AssistantOutcome::Ask { what, detail } = out else { panic!("{out:?}") };
    assert!(what.contains("Orçamento") && what.contains("ana@example.org"), "{what}");
    assert!(detail.iter().any(|d| d == "│ Olá Ana,"), "{detail:?}");
    assert!(!detail.iter().any(|d| d.contains('{')), "no JSON on the card: {detail:?}");
    s.take_jobs();
    let out = s.assistant_call(&call("send_mail", args), true);
    assert!(matches!(&out, AssistantOutcome::Done { step: Some(st), .. } if st.text.starts_with("📨 Enviei")), "{out:?}");
    // An event without guests is made at once, with an Undo.
    let out = s.assistant_call(&call("create_event", json!({"summary": "Dentista", "start": "2026-12-11T15:00"})), false);
    assert!(matches!(&out, AssistantOutcome::Done { .. }), "{out:?}");
    // Every tool the model is given is one it may call, and every list in their schemas says
    // what it holds (OpenAI refuses one that doesn't).
    fn lists_say(v: &Value) -> bool {
        match v {
            Value::Object(o) => (o.get("type") != Some(&json!("array")) || o.contains_key("items")) && o.values().all(lists_say),
            Value::Array(a) => a.iter().all(lists_say),
            _ => true,
        }
    }
    for t in s.assistant_tools() {
        assert!(lists_say(&t.parameters), "{}: {}", t.name, t.parameters);
        let out = s.assistant_call(&call(&t.name, json!({})), false);
        assert!(!matches!(&out, AssistantOutcome::Failed(e) if e.starts_with("Não há a ferramenta")), "{}: {out:?}", t.name);
    }
}

#[test]
fn the_chat_shows_the_answer_not_the_tools_or_the_thinking() {
    let mut s = ready("assist-clean");
    let mut a = Assistant::default();
    a.say(&mut s, "O que me mandou a Ana?");
    assert_eq!(a.status(), Some("A pensar…"));
    let (id, _) = asked(&mut s);
    // 1. The model writes its call as text (in a code block), with its thinking: it runs all
    //    the same, and nothing of it is shown.
    a.reply(
        &mut s,
        id,
        Ok(AiReply {
            text: "<think>O utilizador quer mensagens da Ana.</think>Vou pesquisar.\n```json\n{\"name\": \"search_mail\", \"arguments\": {\"query\": \"from:ana\"}}\n```".into(),
            calls: Vec::new(),
        }),
    );
    assert_eq!(a.status(), Some("A procurar nas mensagens…"));
    let (id, ask) = asked(&mut s);
    let told = &ask.turns.last().unwrap().results[0];
    assert!(!told.error, "{told:?}");
    // What the model is given is short: no Unix seconds, no account fields, no servers.
    let found: Value = serde_json::from_str(&told.content).unwrap();
    let first = &found["messages"][0];
    assert!(first["key"].is_string() && first["subject"].is_string() && first["when"].is_string(), "{first}");
    assert!(first.get("date").is_none() && first.get("account").is_none() && first.get("unread") != Some(&json!(false)), "{first}");
    let key =
        found["messages"].as_array().unwrap().iter().find(|m| m["subject"] == "Sound mix, version 3").unwrap()["key"].as_str().unwrap().to_string();

    // 2. It reads it: the text without what it quoted.
    a.reply(&mut s, id, Ok(AiReply { text: "Encontrei. A ler…".into(), calls: vec![call("read_message", json!({"key": key}))] }));
    let (id, ask) = asked(&mut s);
    let read: Value = serde_json::from_str(&ask.turns.last().unwrap().results[0].content).unwrap();
    assert!(read["text"].is_string() && read.get("date").is_none(), "{read}");

    // 3. Its answer, with a JSON dump it copied and the key bare: shown clean, the key a link.
    a.reply(
        &mut s,
        id,
        Ok(AiReply {
            text: format!(
                "A Ana enviou **Sound mix, version 3** (chave `{key}`).\n\n```json\n{{\"key\": \"{key}\", \"subject\": \"Sound mix, version 3\"}}\n```\n\n- Pede a sua opinião."
            ),
            calls: Vec::new(),
        }),
    );
    assert!(!a.busy() && a.status().is_none());
    let shown: Vec<&ChatEntry> = a.entries.iter().filter(|e| matches!(e, ChatEntry::Reply(_) | ChatEntry::Note(_))).collect();
    assert_eq!(shown.len(), 1, "only the answer: {:?}", a.entries);
    let ChatEntry::Reply(text) = shown[0] else { panic!() };
    assert!(text.contains(&format!("[[{key}]]")), "{text}");
    for leak in ["<think>", "Vou pesquisar", "A ler", "```", "\"key\"", "search_mail", "arguments", "`"] {
        assert!(!text.contains(leak), "{leak} shown: {text}");
    }
    assert!(text.contains("- Pede a sua opinião."), "{text}");
}

#[test]
fn a_message_is_made_short_for_the_model() {
    use crate::session::promail_assistant_tidy as tidy;
    let body = "Olá Rui,\n\nSegue a fatura: https://example.com/a/very/long/link/that/goes/on/and/on/with/tracking?id=1234567890abcdef\n\n\n\nObrigada\n-- \nAna Lima\nDiretora\n\nOn Mon, 1 Dec 2026, Rui <rui@x.ao> wrote:\n> antes\n";
    let clean = tidy::clean_body(body, 6000);
    assert_eq!(clean, "Olá Rui,\n\nSegue a fatura: example.com/…\n\nObrigada");
    let quoted = "Sim, combinado.\n\nEm seg., 1/12/2026, Rui escreveu:\n> Pode ser amanhã?";
    assert_eq!(tidy::clean_body(quoted, 6000), "Sim, combinado.\n[mensagens anteriores citadas omitidas]");
    let outlook = "Confirmo.\n\nDe: Rui\nEnviado: segunda-feira\nAssunto: X\n\nTexto antigo";
    assert!(tidy::clean_body(outlook, 6000).starts_with("Confirmo.\n[mensagens anteriores"));
    assert!(tidy::clean_body(&"a".repeat(9000), 100).ends_with("[…texto cortado]"));
    // Answers: thinking, special tokens and tool JSON go; a CSV asked for stays.
    let names = ["search_mail"];
    assert_eq!(tidy::clean_answer("<think>hmm\n</think>\n\nOlá<|im_end|>", &names), "Olá");
    assert_eq!(tidy::clean_answer("search_mail(query=\"x\")\nFeito.", &names), "Feito.");
    let csv = "Aqui está:\n```csv\nnome,email\nAna,a@x.ao\n```";
    assert_eq!(tidy::clean_answer(csv, &names), csv);
    let calls = tidy::text_calls("<tool_call>{\"name\": \"search_mail\", \"arguments\": {\"query\": \"x\"}}</tool_call>", &names);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].args, json!({"query": "x"}));
    assert!(tidy::text_calls("{\"name\": \"rm_rf\", \"arguments\": {}}", &names).is_empty(), "only its tools");
    let keys = ["a:1:2:INBOX".to_string(), "a:1:2:INBOX/Sub".to_string()];
    assert_eq!(tidy::link_keys("ver a:1:2:INBOX e [[a:1:2:INBOX/Sub]]", keys.iter()), "ver [[a:1:2:INBOX]] e [[a:1:2:INBOX/Sub]]");
}
