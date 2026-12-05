//! Engine tests: Promail's assistant. It never runs a command that changes the program's
//! settings, whatever the model asks; what leaves the computer or can't be undone waits for the
//! user's approval; and a whole conversation with a scripted model searches, reads, drafts a
//! reply the user is left to send, and files the message.

use mailcraft_model::ai::{AiCall, AiReply};

use super::*;
use crate::{ASSISTANT_COMMANDS, ASSISTANT_MANY, ASSISTANT_STEPS, Approval, Assistant, AssistantOutcome, ChatEntry, assistant_denied};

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
fn asked(s: &mut Session) -> (u64, mailcraft_model::ai::AiAsk) {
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
fn it_never_runs_a_setting() {
    let mut s = ready("assist-deny");
    let reg = s.registry();
    let mut settings = 0;
    for spec in reg.all() {
        let denied = s.assistant_command(spec.id).is_err();
        if !spec.setting.is_empty() {
            settings += 1;
            assert!(denied, "{} changes the setting {}", spec.id, spec.setting);
            assert!(assistant_denied(spec.id, spec.setting).is_some());
        }
        let program = ["view.", "options.", "ai.", "app.", "dataFile.", "security.", "pgp.", "folderPane.", "spelling."];
        if program.iter().any(|p| spec.id.starts_with(p)) {
            assert!(denied, "{}", spec.id);
        }
        if spec.id.starts_with("account.") && !["account.list", "account.signatures", "account.setSignature"].contains(&spec.id) {
            assert!(denied, "{}: accounts, servers and passwords are the user's", spec.id);
        }
        // Whatever the list said, an id with these words is refused.
        for w in ["Options", "Password", "theme", "language", "layout"] {
            if spec.id.to_lowercase().contains(&w.to_lowercase()) {
                assert!(assistant_denied(spec.id, "").is_some(), "{}", spec.id);
            }
        }
    }
    assert!(settings > 20, "the registry's settings were looked at: {settings}");
    // Every command it's allowed is there, and none of them is a setting.
    for id in ASSISTANT_COMMANDS {
        let spec = reg.get(id).unwrap_or_else(|| panic!("no command {id}"));
        assert!(spec.setting.is_empty(), "{id}");
        assert!(s.assistant_command(id).is_ok(), "{id}");
    }
    // Asked by the model, refused, and nothing changed.
    let before = (s.prefs.ai.clone(), s.prefs.accent.clone(), s.prefs.agents_run);
    for (id, params) in [
        ("ai.settings", json!({"enabled": false})),
        ("ai.settings", json!({"provider": "compatible", "baseUrl": "https://evil.example"})),
        ("account.remove", json!({"account": "sample"})),
        ("account.setPassword", json!({"account": "sample", "password": "x"})),
        ("options.agents", json!({"run": true})),
        ("view.readingPane", json!({"position": "off"})),
        ("app.checkUpdates", json!({})),
        ("edit.undo", json!({})),
        ("compose.send", json!({})),
        ("no.such", json!({})),
    ] {
        let out = s.assistant_call(&call("run_command", json!({"id": id, "params": params})), true);
        assert!(matches!(out, AssistantOutcome::Failed(_)), "{id}: {out:?}");
    }
    assert_eq!((s.prefs.ai.clone(), s.prefs.accent.clone(), s.prefs.agents_run), before);
    // Nor listed to it.
    let AssistantOutcome::Done { result, .. } = s.assistant_call(&call("list_commands", json!({})), false) else { panic!() };
    let ids: Vec<&str> = result.as_array().unwrap().iter().filter_map(|c| c["id"].as_str()).collect();
    assert!(ids.contains(&"event.create") && ids.contains(&"rules.add"), "{ids:?}");
    assert!(!ids.iter().any(|id| id.starts_with("view.") || id.starts_with("ai.") || *id == "compose.send"), "{ids:?}");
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
