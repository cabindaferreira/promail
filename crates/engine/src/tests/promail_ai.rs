//! Engine tests: Promail's built-in AI. Its settings, an organisation turning it off, questions
//! handed to the network layer only with a key, their answers kept for the window, and a mail
//! merge's messages each to one person, the message being written left as it was.

use mailcraft_model::ai::AiProvider;

use super::*;
use crate::policy::Organisation;

#[test]
fn merge_fields_are_filled() {
    let t = "Caro {nome}, ({primeiro_nome}) o seu endereço é {EMAIL}; {{Nome}} {outro}";
    assert_eq!(crate::merge_fields(t, "  Ana Lima ", "ana@example.org"), "Caro Ana Lima, (Ana) o seu endereço é ana@example.org; Ana Lima {outro}");
    assert_eq!(crate::merge_fields("Olá {first_name}!", "", "x@y.z"), "Olá !");
}

#[test]
fn merge_people_from_pasted_lists() {
    let pasted =
        "nome,email\nAna Lima,ana@example.org\n\"Rui\";rui@example.org\nZoe <zoe@example.org>\nbob@example.org\nANA@example.org\nsem endereço\n";
    let (people, skipped) = crate::merge_people(pasted);
    let got: Vec<(&str, &str)> = people.iter().map(|a| (a.name.as_str(), a.email.as_str())).collect();
    assert_eq!(got, vec![("Ana Lima", "ana@example.org"), ("Rui", "rui@example.org"), ("Zoe", "zoe@example.org"), ("", "bob@example.org")]);
    // The header row and the line with no address.
    assert_eq!(skipped, 2);
}

#[test]
fn settings_change_and_an_organisation_can_turn_it_off() {
    let mut s = sample_session("ai-settings");
    assert!(s.prefs.ai.enabled);
    let v = s.run("ai.settings", &json!({"provider": "anthropic"})).unwrap();
    assert_eq!(v["provider"], "anthropic");
    assert_eq!(s.prefs.ai.model(), "claude-sonnet-5-5");
    s.run("ai.settings", &json!({"provider": "compatible", "baseUrl": "https://openrouter.ai/api/v1", "model": "x/y"})).unwrap();
    assert_eq!(
        (s.prefs.ai.provider, s.prefs.ai.base_url.as_str(), s.prefs.ai.model()),
        (AiProvider::Compatible, "https://openrouter.ai/api/v1", "x/y")
    );
    assert!(s.run("ai.settings", &json!({"provider": "skynet"})).is_err());
    assert!(s.run("ai.settings", &json!({"baseUrl": "file:///etc/passwd"})).is_err());
    // Another provider: the last one's model and address go.
    s.run("ai.settings", &json!({"provider": "gemini"})).unwrap();
    assert_eq!((s.prefs.ai.model(), s.prefs.ai.base_url.as_str()), ("gemini-3.5-flash-lite", ""));

    s.set_organisation(Organisation::from_sources(vec![(
        "test".into(),
        json!({"settings": {"ai": {"value": {"enabled": false}, "locked": true}}}),
        true,
    )]));
    assert!(!s.prefs.ai.enabled);
    assert!(s.setting_locked("ai"));
    assert!(s.run("ai.settings", &json!({"enabled": true})).is_err());
    assert!(!s.prefs.ai.enabled);
    s.prefs.ai_key = true;
    assert!(s.ask_ai("", "Olá").is_err());
}

#[test]
fn questions_go_only_with_a_key_and_answers_are_kept() {
    let mut s = sample_session("ai-ask");
    s.take_jobs();
    assert!(s.ask_ai("sys", "Olá").is_err(), "no key yet");
    assert!(s.take_jobs().is_empty());
    s.set_ai_key("  sk-123  ");
    assert!(s.prefs.ai_key);
    let jobs = s.take_jobs();
    assert!(matches!(&jobs[..], [Job::AiKey { key }] if key.0 == "sk-123"), "{jobs:?}");
    // The key never goes into the settings saved.
    assert!(!serde_json::to_string(&s.prefs).unwrap().contains("sk-123"));
    let id = s.ask_ai("sys", "Olá").unwrap();
    let jobs = s.take_jobs();
    let [Job::Ai { id: asked, ask }] = &jobs[..] else { panic!("{jobs:?}") };
    assert_eq!((*asked, ask.system.as_str(), ask.turns[0].text.as_str()), (id, "sys", "Olá"));
    s.apply(Event::AiAnswer { id, answer: Ok("Bom dia".into()) });
    assert_eq!(s.take_ai_answers(), vec![(id, Ok("Bom dia".to_string()))]);
    assert!(s.take_ai_answers().is_empty());
    s.set_ai_key("");
    assert!(!s.prefs.ai_key);
}

#[test]
fn a_merge_sends_each_message_to_one_person() {
    let (mut s, id) = server_account(
        "ai-merge",
        json!({"email": "zoe@example.org", "password": "pw", "name": "Zoe Park"}),
        &[("INBOX", FolderRole::Inbox), ("Sent", FolderRole::Sent)],
    );
    s.run("account.setSignature", &json!({"account": id, "name": "Full", "signature": "Zoe Park\nStudio"})).unwrap();
    s.run("account.signatureDefaults", &json!({"account": id, "new": "Full", "reply": "Full"})).unwrap();
    s.run("mail.new", &json!({})).unwrap();
    s.run("compose.update", &json!({"to": "other@example.org", "body": "being written"})).unwrap();
    s.take_jobs();
    let to = mailcraft_model::EmailAddress::new("Ana Lima", "ana@example.org");
    let body = crate::merge_fields("Olá {primeiro_nome},\n\nObrigado.", &to.name, &to.email);
    s.send_merged(Some(&id), &to, "Convite", &body).unwrap();
    let jobs = s.take_jobs();
    let Some(Job::Send { recipients, raw, sent_folder, .. }) = jobs.into_iter().find(|j| matches!(j, Job::Send { .. })) else {
        panic!("nothing sent")
    };
    assert_eq!(recipients, vec!["ana@example.org".to_string()]);
    assert_eq!(sent_folder.as_deref(), Some("Sent"));
    let p = mailcraft_mime::parse(&raw).unwrap();
    assert_eq!(p.subject, "Convite");
    assert!(p.text.contains("Olá Ana,") && p.text.contains("Zoe Park"), "{}", p.text);
    assert!(p.cc.is_empty() && p.to.len() == 1);
    // The message being written is as it was.
    let c = s.compose.as_ref().unwrap();
    assert_eq!((c.to.as_str(), c.body.starts_with("being written")), ("other@example.org", true));
    assert!(s.send_merged(Some(&id), &mailcraft_model::EmailAddress::new("", "not an address"), "x", "y").is_err());
    assert!(s.send_merged(Some(&id), &to, " ", "y").is_err());
}
