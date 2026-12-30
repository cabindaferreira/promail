//! Promail: the Home tab's own functions (`session/promail_inbox.rs`).

use super::*;
use crate::session::PaymentKind;

const DAY: i64 = 86_400;

/// A mailbox of `mail`: the folder, how many days ago, the message's source (its Message-ID
/// `<n@x>` by its place, from 1).
fn mailbox(name: &str, mail: &[(&str, i64, String)]) -> (Session, String) {
    let (mut s, id) = server_account(
        name,
        json!({"email": "zoe@example.org", "password": "pw"}),
        &[("INBOX", FolderRole::Inbox), ("Sent", FolderRole::Sent), ("Trash", FolderRole::Trash), ("Junk", FolderRole::Junk)],
    );
    let store = s.store.clone().unwrap();
    for folder in ["INBOX", "Sent", "Trash", "Junk"] {
        let mut messages = Vec::new();
        for (i, (_, days, raw)) in mail.iter().enumerate().filter(|(_, m)| m.0 == folder) {
            let uid = u32::try_from(i + 1).unwrap();
            let key = promail_model::MessageKey { account: id.clone(), folder: folder.into(), validity: 9, uid };
            let raw = format!("Message-ID: <{uid}@x>\r\n{raw}");
            store.write_body(&key, raw.as_bytes()).unwrap();
            let mut m = promail_mime::summary_from_full(raw.as_bytes(), key, Default::default(), u32::try_from(raw.len()).unwrap(), 0);
            m.date = s.clock.now - days * DAY - 60;
            m.received = 0;
            messages.push(m);
        }
        messages.sort_by_key(|m| std::cmp::Reverse(m.date));
        let st = promail_store::FolderState {
            validity: 9,
            uid_next: 999,
            highest_modseq: 0,
            messages: messages.into_iter().map(Into::into).collect(),
            window: 0,
        };
        store.save_folder(&id, folder, &st).unwrap();
        s.apply(Event::FolderChanged { account: id.clone(), folder: folder.into() });
    }
    store.save_folders(&id, &s.account(&id).unwrap().folders).unwrap();
    s.look_whole(&|_| None);
    (s, id)
}

fn mail(from: &str, to: &str, subject: &str, extra: &str, body: &str) -> String {
    format!("From: {from}\r\nTo: {to}\r\nSubject: {subject}\r\n{extra}Content-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n")
}

const ME: &str = "Zoe <zoe@example.org>";

#[test]
fn who_is_waiting_is_told_from_the_last_message() {
    let ana = "Ana <ana@cliente.example>";
    let (mut s, _) = mailbox(
        "funcoes-esperar",
        &[
            ("INBOX", 6, mail(ana, ME, "Orçamento", "", "Pode enviar o orçamento?")),
            // Answered: the last word is the user's.
            ("INBOX", 5, mail("Rui <rui@x.example>", ME, "Reunião", "", "Quinta serve?")),
            ("Sent", 4, mail(ME, "Rui <rui@x.example>", "Re: Reunião", "In-Reply-To: <2@x>\r\n", "Serve, até lá.")),
            // Asked, and no answer yet.
            ("Sent", 3, mail(ME, "Eva <eva@x.example>", "Contrato", "", "Pode confirmar a data de assinatura?")),
            // Asked and answered with thanks: closed.
            ("INBOX", 2, mail("Gil <gil@x.example>", ME, "Documentos", "", "Obrigado!")),
            // Nobody waits: a machine's, a list's, and one only copied to the user.
            ("INBOX", 1, mail("Banco <no-reply@banco.example>", ME, "Aviso", "", "Pode consultar?")),
            ("INBOX", 1, mail("Loja <loja@loja.example>", ME, "Promoções", "List-Id: <promo.loja.example>\r\nPrecedence: bulk\r\n", "Já viu?")),
            ("INBOX", 1, mail("Leo <leo@x.example>", "Outro <outro@x.example>", "Turnos", &format!("Cc: {ME}\r\n"), "Podes trocar?")),
            // Too long ago, and told only today.
            ("INBOX", 60, mail(ana, ME, "Antigo", "", "Pode ver?")),
            ("Sent", 0, mail(ME, "Ivo <ivo@x.example>", "Hoje", "", "Pode ver?")),
        ],
    );
    let (on_me, on_them) = s.waiting();
    assert_eq!(on_me.iter().map(|w| (w.who.name.as_str(), w.days, w.asks)).collect::<Vec<_>>(), [("Ana", 6, true)]);
    assert_eq!(on_them.iter().map(|w| (w.who.name.as_str(), w.days)).collect::<Vec<_>>(), [("Eva", 3)]);
    // A reminder is written over what was sent, to who should answer, and nothing goes by itself.
    let key = on_them[0].message.key.to_id();
    s.run("mail.remind", &json!({ "key": key })).unwrap();
    let c = s.compose.as_ref().unwrap();
    assert!(c.to.contains("eva@x.example") && !c.to.contains("zoe@"), "{}", c.to);
    assert!(c.body.starts_with("Bom dia,"), "{}", c.body);
    assert!(!s.take_jobs().iter().any(|j| matches!(j, Job::Send { .. })));
    // Dismissed: gone, also after a restart; a new message in it brings it back by itself.
    s.run("mail.notWaiting", &json!({"key": on_me[0].message.key.to_id()})).unwrap();
    assert!(s.waiting().0.is_empty());
    let mut again = Session::open(s.store.clone(), s.clock);
    again.look_whole(&|_| None);
    assert!(again.waiting().0.is_empty() && again.waiting().1.len() == 1);
}

#[test]
fn important_people_filter_the_list_and_are_heard_in_a_pause() {
    let (mut s, id) = mailbox(
        "funcoes-vip",
        &[("INBOX", 1, mail("Ana <ana@x.example>", ME, "a", "", "olá")), ("INBOX", 1, mail("Rui <rui@x.example>", ME, "b", "", "olá"))],
    );
    s.run("people.important", &json!({"email": "ANA@x.example", "name": "Ana"})).unwrap();
    assert!(s.is_vip("ana@x.example") && !s.is_vip("rui@x.example"));
    s.run("folder.open", &json!({"account": id, "folder": "INBOX"})).unwrap();
    s.run("list.filter", &json!({"value": "vip"})).unwrap();
    assert_eq!(s.list.iter().map(|m| m.from.name.as_str()).collect::<Vec<_>>(), ["Ana"]);
    let ana = s.list[0].clone();
    assert!(s.announced_now(&ana, false), "in a pause too");
    s.run("people.important", &json!({"always": false})).unwrap();
    assert!(!s.announced_now(&ana, false) && s.announced_now(&ana, true));
    s.run("people.important", &json!({"always": true})).unwrap();
    s.prefs.notify = false;
    assert!(!s.announced_now(&ana, false), "notifications off are off for everyone");
    assert_eq!(Session::open(s.store.clone(), s.clock).vips().len(), 1, "kept");
    // The last one taken out: the list shows everything again.
    s.run("people.important", &json!({"email": "ana@x.example", "on": false})).unwrap();
    assert_eq!((s.filter, s.list.len()), (ListFilter::All, 2));
    assert!(s.run("people.important", &json!({"email": "não é"})).is_err());
}

/// `country`'s IBAN with the right check digits, for a made-up account.
fn iban(rest: &str) -> String {
    (2..99).map(|n| format!("AO{n:02}{rest}")).find(|i| crate::session::valid_iban(i)).unwrap()
}

#[test]
fn bills_are_found_marked_and_a_changed_iban_told() {
    let (one, other) = (iban("004000001234567810155"), iban("000600009876543210122"));
    let bill = |n: &str, total: &str, iban: &str| {
        mail(
            "Contas <contas@fornecedor.example>",
            ME,
            &format!("Fatura {n}"),
            "",
            &format!("Total a pagar: {total} Kz\r\nIBAN: {iban}\r\nVencimento: 10/01/2027"),
        )
    };
    let (mut s, _) = mailbox(
        "funcoes-pagar",
        &[
            ("INBOX", 20, bill("1", "1.000,00", &one)),
            ("INBOX", 10, bill("2", "2.500,50", &one)),
            // The same again: once.
            ("INBOX", 8, bill("2", "2.500,50", &one).replace("Subject: ", "Subject: Re: ")),
            ("INBOX", 3, bill("3", "900.000,00", &other)),
            ("INBOX", 2, mail("Cliente <c@cliente.example>", ME, "Comprovativo de transferência", "", "Montante: 80.000,00 Kz")),
            ("Junk", 1, bill("9", "9,00", &other)),
            ("Sent", 1, mail(ME, "x@x.example", "Fatura 7", "", "Total: 50,00 Kz")),
        ],
    );
    let bills = s.bills();
    let shown: Vec<_> = bills.iter().map(|b| (b.message.subject.as_str(), b.payment.amount.map(|a| a.0), b.state)).collect();
    assert_eq!(
        shown,
        [
            ("Comprovativo de transferência", Some(8_000_000), PaymentKind::Received),
            ("Fatura 3", Some(90_000_000), PaymentKind::ToPay),
            ("Re: Fatura 2", Some(250_050), PaymentKind::ToPay),
            ("Fatura 1", Some(100_000), PaymentKind::ToPay),
        ]
    );
    assert_eq!(bills.iter().map(|b| b.iban_was.clone()).collect::<Vec<_>>(), [None, Some(one), None, None]);
    s.run("payment.mark", &json!({"id": bills[3].id, "paid": true})).unwrap();
    assert_eq!(s.bills()[3].state, PaymentKind::Paid);
    s.run("payment.mark", &json!({"id": bills[2].id, "notAPayment": true})).unwrap();
    assert!(!s.bills().iter().any(|b| b.id == bills[2].id));
    assert!(s.run("payment.mark", &json!({"id": "x"})).is_err());
    let book = s.bills_workbook(&bills);
    assert!(book.starts_with(b"PK\x03\x04") && book.windows(9).any(|w| w == b"Fatura 3<"));
}

#[test]
fn newsletters_are_counted_left_and_deleted() {
    let list = |way: &str| format!("List-Id: <novas.{way}.example>\r\nPrecedence: bulk\r\n");
    let web = format!("{}List-Unsubscribe: <https://web.example/sair>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n", list("web"));
    let page = format!("{}List-Unsubscribe: <https://page.example/sair>\r\n", list("page"));
    let post = format!("{}List-Unsubscribe: <mailto:sair@post.example?subject=sair>\r\n", list("post"));
    let from = |n: &str, h: &str| mail(&format!("{n} <n@{n}.example>"), ME, "Novidades", h, "olá");
    let (mut s, id) = mailbox(
        "funcoes-listas",
        &[
            ("INBOX", 1, from("web", &web)),
            ("INBOX", 8, from("web", &web)),
            ("INBOX", 15, from("web", &web)),
            ("INBOX", 2, from("page", &page)),
            ("INBOX", 3, from("post", &post)),
            // Automatic, but no list.
            ("INBOX", 3, mail("Loja <x@loja.example>", ME, "A sua encomenda", "Precedence: bulk\r\n", "olá")),
        ],
    );
    let lists = s.newsletters();
    assert_eq!(lists.iter().map(|n| (n.from.name.as_str(), n.count)).collect::<Vec<_>>()[0], ("web", 3));
    assert_eq!(lists.len(), 3);
    let id_of = |n: &str| lists.iter().find(|l| l.from.name == n).unwrap().id.clone();
    s.take_jobs();
    assert_eq!(s.run("newsletter.cancel", &json!({"id": id_of("web")})).unwrap()["asked"], true);
    assert!(s.take_jobs().iter().any(|j| matches!(j, Job::LeaveList { url, .. } if url == "https://web.example/sair")));
    assert_eq!(s.run("newsletter.cancel", &json!({"id": id_of("page")})).unwrap()["page"], "https://page.example/sair");
    assert_eq!(s.run("newsletter.cancel", &json!({"id": id_of("post")})).unwrap()["mail"], "sair@post.example");
    let sent =
        s.take_jobs().into_iter().find_map(|j| if let Job::Send { raw, recipients, .. } = j { Some((raw, recipients)) } else { None }).unwrap();
    assert_eq!(sent.1, ["sair@post.example"]);
    assert!(String::from_utf8_lossy(&sent.0).contains("Subject: sair"));
    assert!(s.newsletters().iter().all(|n| n.left.is_some()));
    // Refused by its server: still on, and said.
    s.apply(Event::ListLeft { list: id_of("web"), error: Some("HTTP 500".into()) });
    assert_eq!(s.newsletters().iter().filter(|n| n.left.is_none()).count(), 1);
    s.run("newsletter.delete", &json!({"id": id_of("web")})).unwrap();
    assert_eq!(s.newsletters().len(), 2);
    assert_eq!(s.folder_state(&id, "INBOX").messages.len(), 3);
}

#[test]
fn every_file_is_listed_and_saved_without_writing_over() {
    let with_file = |text: &str| {
        format!(
            "From: Ana <ana@x.example>\r\nTo: {ME}\r\nSubject: Ficheiro\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nolá\r\n--b\r\nContent-Type: text/csv; name=\"dados.csv\"\r\nContent-Disposition: attachment; filename=\"dados.csv\"\r\n\r\n{text}\r\n--b--\r\n"
        )
    };
    let (mut s, _) = mailbox("funcoes-ficheiros", &[("INBOX", 1, with_file("um")), ("INBOX", 2, with_file("dois")), ("Trash", 1, with_file("lixo"))]);
    let files = s.all_files();
    assert_eq!(files.iter().map(|f| f.file.name.as_str()).collect::<Vec<_>>(), ["dados.csv", "dados.csv"]);
    let dir = s.store.as_ref().unwrap().root().join("guardados");
    std::fs::create_dir_all(&dir).unwrap();
    let asked: Vec<_> = files.iter().map(|f| json!({"key": f.message.key.to_id(), "index": f.file.index})).collect();
    s.run("files.save", &json!({"dir": dir, "files": asked})).unwrap();
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap().trim().to_string();
    assert_eq!((read("dados.csv"), read("dados (2).csv")), ("um".to_string(), "dois".to_string()));
}

#[test]
fn what_the_mail_says_is_read_once() {
    let bill = |n: u32| {
        mail("Contas <contas@fornecedor.example>", ME, &format!("Fatura {n}"), "", &format!("Total a pagar: {n}00,00 Kz\r\nVencimento: 10/01/2027"))
    };
    let (mut s, id) = mailbox("funcoes-lidos", &[("INBOX", 1, bill(1)), ("INBOX", 2, bill(2)), ("INBOX", 3, bill(3))]);
    let found = s.bills();
    assert_eq!(found.len(), 3);
    let sources = |s: &mut Session| {
        let mut n = 0;
        s.look();
        while s.look_state().busy {
            if let Some(b) = s.look_step() {
                n += 1;
                let f = crate::session::body_facts(&b.raw, b.mine, &|_| None);
                s.look_read(b.key, f);
            }
        }
        n
    };
    // Let go of, it's found again without a source read.
    assert!(s.look_rest() && s.bills().is_empty());
    assert_eq!(sources(&mut s), 0);
    assert_eq!(s.bills(), found);
    // The same after a restart.
    let store = s.store.clone().unwrap();
    let clock = s.clock;
    drop(s);
    let mut s = Session::open(Some(store.clone()), clock);
    assert_eq!(sources(&mut s), 0);
    assert_eq!(s.bills(), found);
    // Kept by another version's reader: read again.
    store.save_account_doc(&id, "promail-lidos.json", &json!({"reader": 0, "folders": {}})).unwrap();
    assert!(s.look_rest());
    assert_eq!(sources(&mut s), 3);
    assert_eq!(s.bills(), found);
    // A message gone is let go of on the disk too.
    let mut st = store.load_folder(&id, "INBOX").unwrap();
    st.messages.remove(0);
    store.save_folder(&id, "INBOX", &st).unwrap();
    s.apply(Event::FolderChanged { account: id.clone(), folder: "INBOX".into() });
    assert_eq!((sources(&mut s), s.bills().len()), (0, 2));
    let kept: serde_json::Value = store.load_account_doc(&id, "promail-lidos.json").unwrap();
    assert_eq!(kept["folders"]["INBOX"].as_array().unwrap().len(), 2);
}

/// What it costs with a big mailbox: `cargo test --release … -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn the_look_through_a_big_mailbox_measured() {
    fn rss() -> usize {
        let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        s.lines().find_map(|l| l.strip_prefix("VmRSS:")).and_then(|l| l.trim().split(' ').next()?.parse::<usize>().ok()).unwrap_or(0) / 1024
    }
    let body = |i: usize| {
        let text = "Bom dia, segue o que foi pedido na reuniao desta semana.\r\n".repeat(40);
        if i % 3 == 0 {
            format!(
                "From: Contas <c{}@fornecedor{}.example>\r\nTo: {ME}\r\nSubject: Fatura {i}\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/plain\r\n\r\nTotal a pagar: {i}.000,00 Kz\r\n{text}\r\n--b\r\nContent-Type: application/octet-stream; name=\"f{i}.bin\"\r\nContent-Disposition: attachment; filename=\"f{i}.bin\"\r\n\r\n{}\r\n--b--\r\n",
                i % 300,
                i % 300,
                "x".repeat(60_000)
            )
        } else {
            mail("Ana <ana@x.example>", ME, &format!("Assunto {i}"), "", &text)
        }
    };
    let all: Vec<(&str, i64, String)> = (0..12_000).map(|i| ("INBOX", (i / 40) as i64, body(i))).collect();
    let start = std::time::Instant::now();
    let (mut s, id) = mailbox("funcoes-medida", &all);
    drop(all);
    println!("made and looked through in {:?}, {} MB", start.elapsed(), rss());
    s.look_rest();
    let store = s.store.clone().unwrap();
    let clock = s.clock;
    drop(s);
    let mut s = Session::open(Some(store.clone()), clock);
    store.remove_account_doc(&id, "promail-lidos.json").unwrap();
    for what in ["first look", "again, kept"] {
        println!("before: {} MB", rss());
        let t = std::time::Instant::now();
        let mut longest = std::time::Duration::ZERO;
        s.look();
        longest = longest.max(t.elapsed());
        while s.look_state().busy {
            let t = std::time::Instant::now();
            let b = s.look_step();
            longest = longest.max(t.elapsed());
            if let Some(b) = b {
                let f = crate::session::body_facts(&b.raw, b.mine, &|_| None);
                let t = std::time::Instant::now();
                s.look_read(b.key, f);
                longest = longest.max(t.elapsed());
            }
        }
        println!("{what}: {:?}, the window held {longest:?} at most, {} bills, {} MB", t.elapsed(), s.bills().len(), rss());
        s.look_rest();
        println!("let go of: {} MB", rss());
    }
}
