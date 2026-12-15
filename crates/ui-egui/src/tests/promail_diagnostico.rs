//! Promail: Help › Send diagnostics: a message to the organisation's support address with this
//! copy's facts, and nothing of anyone's mail.

use super::*;
use crate::promail_diagnostico::{FrameTimes, body, slow_lines, subject};

fn modern(name: &str) -> (MailApp, std::path::PathBuf) {
    let (mut a, dir) = app(name);
    a.session.prefs.classic_layout = false;
    a.session.prefs.plain_top_bar = false;
    (a, dir)
}

/// Every subject, address and name of the mail the session holds, and the accounts' own.
fn mail_data(a: &mut MailApp) -> Vec<String> {
    let mut out = Vec::new();
    let folders: Vec<(String, String)> =
        a.session.accounts.iter().flat_map(|ac| ac.folders.iter().map(|f| (ac.config.id.clone(), f.path.clone()))).collect();
    for (acc, f) in folders {
        for m in &a.session.folder_state(&acc, &f).messages {
            out.push(m.subject.clone());
            for who in std::iter::once(&m.from).chain(&m.to).chain(&m.cc) {
                out.push(who.email.clone());
                out.push(who.name.clone());
            }
        }
    }
    for ac in &a.session.accounts {
        out.push(ac.config.email.clone());
        out.push(ac.config.username.clone());
    }
    out.retain(|s| s.trim().len() > 3);
    out.sort();
    out.dedup();
    out
}

/// The item in Help (the "?" of the top bar) opens a message to the organisation's support
/// address, its subject the version's, its text counts and timings only.
#[test]
fn help_send_diagnostics_opens_a_message_to_support() {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let (mut a, _dir) = modern("promail-diagnostico");
    a.session.set_organisation(mailcraft_engine::policy::Organisation::from_sources(vec![(
        "policies.json".into(),
        json!({"organisation": "Procenter", "supportEmail": "i.t@procenter.co.ao"}),
        true,
    )]));
    for _ in 0..3 {
        frame(&ctx, &mut a, vec![]);
    }
    click_named(&ctx, &mut a, "Ajuda e atalhos de teclado");
    frame(&ctx, &mut a, vec![]);
    click_named(&ctx, &mut a, &format!("📋  {}", tl!("Send diagnostics…")));
    frame(&ctx, &mut a, vec![]);
    let c = a.session.compose.clone().expect("a message opened");
    assert!(c.to.contains("i.t@procenter.co.ao"), "{}", c.to);
    assert_eq!(c.subject, format!("Diagnóstico do Promail {}", env!("CARGO_PKG_VERSION")));
    for bit in ["Versão: ", "Sistema: ", "Contas: 1", "Pastas: ", "Mensagens guardadas no PC: ", "Fotogramas", "Registo"] {
        assert!(c.body.contains(bit), "{bit} not in:\n{}", c.body);
    }
    let data = mail_data(&mut a);
    assert!(data.len() > 10, "the sample has mail: {data:?}");
    for d in &data {
        assert!(!c.body.contains(d.as_str()), "{d:?} is in the diagnostics:\n{}", c.body);
    }
}

/// Without a support address the message's To is empty.
#[test]
fn without_a_support_address_to_is_empty() {
    let (mut a, _dir) = modern("promail-diagnostico-sem");
    a.send_diagnostics();
    let c = a.session.compose.clone().expect("a message opened");
    assert_eq!((c.to.trim(), c.subject.starts_with("Diagnóstico do Promail ")), ("", true));
}

/// The log's last fifty `slow:` lines, nothing else of it, any address taken out; frames' times.
#[test]
fn the_body_takes_the_logs_slow_lines_and_no_mail() {
    let (mut a, _dir) = modern("promail-diagnostico-log");
    let data = mail_data(&mut a);
    let subject_line = data.first().cloned().unwrap_or_default();
    let mut log = String::new();
    for i in 0..80 {
        log.push_str(&format!(
            "2026-12-15 10:00:{i:02} WARN mailcraft_ui_egui::app: slow: a frame took {} ms (module Mail, 12 messages listed, writing: true)\n",
            400 + i
        ));
        log.push_str(&format!("2026-12-15 10:00:{i:02} INFO sync: ann@corp.example INBOX: {subject_line}\n"));
    }
    log.push_str("2026-12-15 10:01:00 WARN x: slow: ana.silva@procenter.co.ao took 900 ms\n");
    let lines = slow_lines(&log);
    assert_eq!(lines.len(), 50);
    assert!(lines.iter().all(|l| l.contains("slow:") && !l.contains('@')), "{lines:?}");
    assert!(lines.last().is_some_and(|l| l.contains("[endereço]")));
    let mut frames = FrameTimes::default();
    for ms in [5, 7, 9, 450] {
        frames.add(std::time::Duration::from_millis(ms));
    }
    let facts = crate::promail_diagnostico::Facts {
        version: "1.9.2",
        log: Some(&log),
        data_size: Some((3 << 30, false)),
        frames: &frames,
        performance: a.session.performance_said(),
    };
    let text = body(&a.session, &facts);
    assert!(text.contains("Versão: 1.9.2") && text.contains("3.0 GB") && text.contains("1 lentos") && text.contains("Desempenho: modo"), "{text}");
    assert!(text.contains("Últimas linhas «slow:» do registo (50)"), "{text}");
    for d in &data {
        assert!(!text.contains(d.as_str()), "{d:?} is in the diagnostics:\n{text}");
    }
    assert_eq!(subject("1.9.2"), "Diagnóstico do Promail 1.9.2");
}
