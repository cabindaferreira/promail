//! Promail: each company of a group has its own signature, and never another's: an account of
//! another domain, a message from another address, one changed by hand. Its pictures go in the
//! message. Checked with the profile the company's PCs are given.

use promail_model::{Event, Identity, Job, Signature};

use super::*;
use crate::policy::Organisation;

fn companies() -> Organisation {
    let v: Value = serde_json::from_str(include_str!("../../../../promail/procenter/policies.json")).unwrap();
    let o = Organisation::from_sources(vec![("policies.json".into(), v, true)]);
    assert!(o.ignored.is_empty(), "{:?}", o.ignored);
    o
}

fn add(s: &mut Session, email: &str) -> String {
    let domain = email.split('@').nth(1).unwrap();
    let host = format!("mail.{domain}");
    let v = json!({"email": email, "password": "pw", "name": "Ana Costa", "imapHost": host, "smtpHost": host});
    s.run("account.add", &v).unwrap()["account"].as_str().unwrap().to_string()
}

fn session(name: &str) -> Session {
    let mut s = Session::open(Some(temp(name)), promail_model::dates::Clock::new(NOW, 0));
    s.set_organisation(companies());
    s
}

fn send(s: &mut Session) -> String {
    s.take_jobs();
    s.run("compose.update", &json!({"to": "cliente@exemplo.com", "subject": "Proposta"})).unwrap();
    let r = s.run("compose.send", &json!({"checked": true})).unwrap();
    let jobs = s.take_jobs();
    let raw = jobs.iter().find_map(|j| if let Job::Send { raw, .. } = j { Some(raw.clone()) } else { None });
    String::from_utf8_lossy(&raw.unwrap_or_else(|| panic!("{r} {jobs:?}"))).to_string()
}

#[test]
fn each_domain_has_its_own_companys_signature() {
    let mut s = session("marcas-dominios");
    assert!(s.prefs.auto_pictures && s.prefs.all_pictures, "pictures received are shown");
    for (email, brand) in [
        ("ana@procenter.co.ao", Some("Procenter")),
        ("ana@braleza.com", Some("Braleza")),
        ("ana@angoprocurement.com", Some("AngoProcurement")),
        ("ana@tercasa.ao", Some("Tercasa")),
        ("ana.costa@gmail.com", None),
    ] {
        let id = add(&mut s, email);
        let c = s.account(&id).unwrap().config.clone();
        assert_eq!((c.signature_new.as_deref(), c.signature_reply.as_deref()), (brand, brand), "{email}");
        assert_eq!(c.signatures.len(), usize::from(brand.is_some()), "{email}");
        let Some(g) = c.signatures.first() else { continue };
        assert!(!g.code.contains("Telefone") && !g.text.contains("Telefone"), "nothing given, nothing shown: {}", g.text);
        assert!(!g.code.contains("<br><br>"), "no empty line: {email}");
        assert!(!g.code.contains("src=\"http"), "{email}: its picture is in it");
    }
}

#[test]
fn the_companys_picture_goes_in_the_message() {
    let mut s = session("marcas-imagem");
    let id = add(&mut s, "ana@tercasa.ao");
    s.run("account.details", &json!({"account": id, "title": "Gestora", "phone": "+244 923 000 000"})).unwrap();
    s.run("mail.new", &json!({})).unwrap();
    let raw = send(&mut s);
    let p = promail_mime::parse(raw.as_bytes()).unwrap();
    assert!(p.text.contains("Gestora") && p.text.contains("+244 923 000 000"), "{}", p.text);
    assert!(raw.contains("Content-ID: <signature1.") && raw.contains("image/jpeg") && !raw.contains("https://correio"), "carried");
    assert!(p.text.contains("TERCASA não se responsabiliza"), "its own notice");
}

/// From one account to another, and from an address of another company the account also has:
/// the signature and the notice are the company's it's from.
#[test]
fn the_signature_is_the_companys_the_message_is_from() {
    let mut s = session("marcas-remetente");
    let procenter = add(&mut s, "ana@procenter.co.ao");
    let ango = add(&mut s, "ana@angoprocurement.com");
    s.run("mail.new", &json!({})).unwrap();
    s.run("compose.update", &json!({"account": procenter})).unwrap();
    assert!(s.compose.as_ref().unwrap().body.contains("PROCENTER – CENTRO"));
    s.run("compose.update", &json!({"account": ango})).unwrap();
    let body = s.compose.as_ref().unwrap().body.clone();
    assert!(body.contains("AngoProcurement") && !body.contains("PROCENTER"), "{body}");
    s.run("compose.discard", &json!({})).unwrap();

    let mut c = s.account(&procenter).unwrap().config.clone();
    c.set_identity(Identity { email: "vendas@braleza.com".into(), ..Default::default() }).unwrap();
    s.update_account(c, None).unwrap();
    s.run("mail.new", &json!({})).unwrap();
    s.run("compose.update", &json!({"account": procenter})).unwrap();
    s.run("compose.update", &json!({"from": "vendas@braleza.com"})).unwrap();
    let c = s.compose.clone().unwrap();
    assert!(c.body.contains("BRALEZA") && c.body.contains("vendas@braleza.com") && !c.body.contains("PROCENTER"), "{}", c.body);
    let text = promail_mime::parse(send(&mut s).as_bytes()).unwrap().text.clone();
    assert!(text.contains("empresa BRALEZA") && !text.contains("empresa PROCENTER"), "{text}");
}

/// A signature changed by hand stays as From changes: sending says so.
#[test]
fn another_companys_signature_is_held_before_it_goes() {
    let mut s = session("marcas-aviso");
    let procenter = add(&mut s, "ana@procenter.co.ao");
    let ango = add(&mut s, "ana@angoprocurement.com");
    s.run("mail.new", &json!({})).unwrap();
    s.run("compose.update", &json!({"account": procenter})).unwrap();
    let body = s.compose.as_ref().unwrap().body.replace("Ana Costa", "Ana C.");
    s.run("compose.update", &json!({"body": body, "to": "cliente@exemplo.com", "subject": "Proposta"})).unwrap();
    assert!(!s.run("compose.send", &json!({})).unwrap().to_string().contains("otherBrand"), "its own");
    s.take_jobs();
    s.run("mail.new", &json!({})).unwrap();
    s.run("compose.update", &json!({"account": procenter})).unwrap();
    s.run("compose.update", &json!({"body": body, "to": "cliente@exemplo.com", "subject": "Proposta"})).unwrap();
    s.run("compose.update", &json!({"account": ango})).unwrap();
    let held = s.run("compose.send", &json!({})).unwrap().to_string();
    assert!(held.contains("otherBrand") && held.contains("PROCENTER") && held.contains("ana@angoprocurement.com"), "{held}");
}

/// Accounts as earlier versions left them: another company's signature goes, one the person
/// changed stays, and its picture on the web comes into it.
#[test]
fn accounts_set_up_before_are_put_right() {
    let mut s = session("marcas-antes");
    let id = add(&mut s, "ana@tercasa.ao");
    let o = companies();
    let mut c = s.account(&id).unwrap().config.clone();
    let wrong = Session::brand_filled(o.brand_for("x@procenter.co.ao").unwrap(), &c).unwrap();
    c.signatures = vec![wrong];
    (c.signature_new, c.signature_reply) = (Some("Procenter".into()), Some("Procenter".into()));
    c.org_signature = "old\n<p>old</p>".into();
    s.update_account(c, None).unwrap();
    s.set_organisation(companies());
    let c = s.account(&id).unwrap().config.clone();
    assert_eq!(c.signatures.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["Tercasa"]);
    assert_eq!((c.signature_new.as_deref(), c.signature_reply.as_deref()), (Some("Tercasa"), Some("Tercasa")));

    // Changed by the person, its picture on the web.
    let url = "https://correio.procenter.co.ao/assinaturas/tercasa-logo.jpg";
    let mut c = c;
    let code = format!("<p>Ana, Tercasa<br>Telefone: 923</p><p><img src=\"{url}\" width=\"183\"></p>");
    c.signatures = vec![Signature { name: "Tercasa".into(), text: "Ana, Tercasa\nTelefone: 923".into(), code, ..Default::default() }];
    c.org_signature = "{name}\nTERCASA\n<p>{name}<br>TERCASA</p>".into();
    s.update_account(c, None).unwrap();
    s.take_jobs();
    s.set_organisation(companies());
    let kept = &s.account(&id).unwrap().config;
    assert!(kept.signatures[0].code.contains(url), "theirs: {:?} {}", kept.signatures.len(), &kept.signatures[0].text);
    assert!(s.take_jobs().iter().any(|j| matches!(j, Job::FetchUrl { url: u } if u == url)), "asked for");
    s.apply(Event::Fetched { url: url.into(), data: Some(vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]), error: None });
    let g = s.account(&id).unwrap().config.signature_named("Tercasa").unwrap().clone();
    assert!(g.text.contains("Telefone: 923"), "theirs: {}", g.text);
    assert!(g.code.contains("data:image/jpeg;base64,") && !g.code.contains("https://correio") && g.code.contains("width=\"183\""), "{}", g.code);
}

/// The editor shows each as it goes, its picture too: one with no columns was an empty box.
#[test]
fn each_companys_signature_is_drawn() {
    let mut s = session("marcas-desenho");
    for (email, pictures) in [("a@procenter.co.ao", 1), ("a@braleza.com", 0), ("a@angoprocurement.com", 1), ("a@tercasa.ao", 1)] {
        let id = add(&mut s, email);
        let g = s.account(&id).unwrap().config.signatures[0].clone();
        let blocks = promail_mime::layout::signature_layout(&g.code);
        let spans: Vec<_> = promail_mime::layout::text_blocks(&blocks).iter().flat_map(|(l, _)| l.iter().flatten().cloned()).collect();
        assert!(spans.iter().any(|x| x.text.contains("Ana Costa")), "{email}: {spans:?}");
        assert_eq!(spans.iter().filter(|x| x.image.is_some()).count(), pictures, "{email}");
    }
}
