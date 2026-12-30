use std::collections::HashMap;

use super::*;
use crate::NetError;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\xb4\0\0\0\xb4photo";
const TINY_PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x10\0\0\0\x10tiny";
const JPEG: &[u8] = b"\xff\xd8\xff\xe0 a person";

/// A Windows icon with one picture `w` pixels wide.
fn ico(w: u8) -> Vec<u8> {
    let mut b = vec![0, 0, 1, 0, 1, 0, w, w, 0, 0, 1, 0, 32, 0, 4, 0, 0, 0, 22, 0, 0, 0];
    b.extend([1, 2, 3, 4]);
    b
}

fn ok(body: &[u8]) -> crate::Result<Response> {
    Ok(Response { status: 200, headers: Vec::new(), body: body.to_vec() })
}

fn not_found() -> crate::Result<Response> {
    Ok(Response { status: 404, ..Default::default() })
}

fn down() -> crate::Result<Response> {
    Err(NetError::Protocol("no server could be found".into()))
}

/// A stand-in internet: what each address answers (404 for the rest), and every address asked,
/// in order.
struct Web {
    pages: HashMap<String, crate::Result<Response>>,
    asked: Vec<String>,
    offline: bool,
}

impl Web {
    fn new(pages: Vec<(String, crate::Result<Response>)>) -> Web {
        Web { pages: pages.into_iter().collect(), asked: Vec::new(), offline: false }
    }

    fn get(&mut self, url: &str, _max: usize) -> crate::Result<Response> {
        self.asked.push(url.to_string());
        if self.offline {
            return down();
        }
        match self.pages.get(url) {
            Some(Ok(r)) => Ok(r.clone()),
            Some(Err(e)) => Err(NetError::Protocol(e.to_string())),
            None => not_found(),
        }
    }
}

fn find(f: &Finder, web: &mut Web, email: &str) -> Answer {
    f.find(email, false, &mut |u: &str, m: usize| web.get(u, m))
}

#[test]
fn the_address_is_hashed_as_gravatar_asks() {
    // Gravatar's own example: trimmed and in lower case first.
    assert_eq!(hash(" MyEmailAddress@example.com "), "84059b07d4be67b806386c0aad8070a23f18836bbaae342275dc0a83414c32ee");
    let [g, l] = person_urls("a@b.example");
    assert!(g.starts_with("https://gravatar.com/avatar/") && g.ends_with("?s=160&d=404"));
    assert!(l.starts_with("https://seccdn.libravatar.org/avatar/") && l.ends_with("?s=160&d=404"));
}

#[test]
fn only_a_companys_own_domain_has_a_logo() {
    assert_eq!(logo_domain("Ana@Sonangol.co.ao").as_deref(), Some("sonangol.co.ao"));
    for free in ["a@gmail.com", "a@hotmail.fr", "a@yahoo.co.uk", "a@outlook.com.br", "nobody", "a@localhost", "a@bad_host.example"] {
        assert!(logo_domain(free).is_none(), "{free}");
    }
    assert_eq!(touch_icon_urls("x.co.ao"), ["https://x.co.ao/apple-touch-icon.png", "https://www.x.co.ao/apple-touch-icon.png"]);
    assert_eq!(home_page_urls("www.x.co.ao"), ["https://x.co.ao/", "https://www.x.co.ao/"]);
}

#[test]
fn only_pictures_are_taken() {
    assert!(is_picture(PNG) && is_picture(JPEG) && is_picture(b"GIF89a..") && is_picture(b"RIFF\0\0\0\0WEBPVP8 "));
    assert!(!is_picture(b"<!doctype html><html>") && !is_picture(b"") && !is_picture(b"\0\0\x01\0 an ico"));
    assert!(is_picture(&ico(0)) && ico_width(&ico(0)) == Some(256) && !is_picture(&ico(48)[..24]));
}

#[test]
fn a_home_pages_icons_are_read_best_first() {
    let page = Url::parse("https://www.acme.co.ao/pt/").unwrap();
    let html = r#"<html><head>
        <LINK REL="shortcut icon" href="/favicon.ico">
        <link rel=icon type="image/png" sizes="32x32" href="/i/32.png">
        <link rel="icon" type="image/svg+xml" href="/logo.svg">
        <link href='img/192.png?v=2&amp;x=1' rel='icon' sizes='192x192 96x96'>
        <link rel="stylesheet" href="/site.css">
        <link rel="apple-touch-icon-precomposed" href="//cdn.acme.co.ao/touch.png">
        <link rel="icon" href="data:image/png;base64,AAAA">
        <link rel="icon" href="/plain.png">
        </head>"#;
    assert_eq!(
        icon_links(html, &page),
        [
            "https://cdn.acme.co.ao/touch.png",
            "https://www.acme.co.ao/pt/img/192.png?v=2&x=1",
            "https://www.acme.co.ao/favicon.ico",
            "https://www.acme.co.ao/plain.png",
        ]
    );
    // Broken markup: nothing, and no end without one.
    assert!(icon_links("<link rel=\"icon\" href=\"unterminated", &page).is_empty());
    assert!(icon_links("<link", &page).is_empty());
    assert!(icon_links("<link =x <link rel=icon>", &page).is_empty());
}

#[test]
fn a_persons_own_photo_comes_before_their_companys_logo() {
    let f = Finder::new(None);
    let email = "ana@acme.co.ao";
    let [gravatar, libravatar] = person_urls(email);
    // Gravatar has none, Libravatar has one: the logo isn't looked for.
    let mut web = Web::new(vec![(libravatar.clone(), ok(JPEG)), ("https://acme.co.ao/apple-touch-icon.png".into(), ok(PNG))]);
    assert_eq!(find(&f, &mut web, email), Answer::Person(JPEG.to_vec()));
    assert_eq!(web.asked, [gravatar.clone(), libravatar.clone()]);
    // Gravatar first.
    let mut web = Web::new(vec![(gravatar.clone(), ok(JPEG)), (libravatar.clone(), ok(PNG))]);
    assert_eq!(find(&f, &mut web, email), Answer::Person(JPEG.to_vec()));
    assert_eq!(web.asked, [gravatar]);
}

#[test]
fn without_a_photo_the_companys_logo_is_looked_for_in_order_once() {
    let f = Finder::new(None);
    // No touch icon (one site answers its home page instead, another a tiny one): the home
    // page's icons, the www. site's when the bare domain doesn't answer.
    let mut web = Web::new(vec![
        ("https://acme.co.ao/apple-touch-icon.png".into(), ok(b"<!doctype html>")),
        ("https://www.acme.co.ao/apple-touch-icon.png".into(), ok(TINY_PNG)),
        ("https://acme.co.ao/".into(), down()),
        ("https://www.acme.co.ao/".into(), ok(br#"<link rel="icon" href="/a.png"><link rel="apple-touch-icon" href="/t.png">"#)),
        ("https://www.acme.co.ao/a.png".into(), ok(PNG)),
    ]);
    assert_eq!(find(&f, &mut web, "ana@acme.co.ao"), Answer::Logo(PNG.to_vec()));
    let [g, l] = person_urls("ana@acme.co.ao");
    assert_eq!(
        web.asked,
        [
            g,
            l,
            "https://acme.co.ao/apple-touch-icon.png".into(),
            "https://www.acme.co.ao/apple-touch-icon.png".into(),
            "https://acme.co.ao/".into(),
            "https://www.acme.co.ao/".into(),
            "https://www.acme.co.ao/t.png".into(),
            "https://www.acme.co.ao/a.png".into(),
        ]
    );
    // A colleague: only their own photo asked; the logo is known.
    web.asked.clear();
    assert_eq!(find(&f, &mut web, "rui@acme.co.ao"), Answer::Logo(PNG.to_vec()));
    assert_eq!(web.asked.len(), 2);
    // At a free mail service: its mark, asked for once.
    let mut web = Web::new(vec![("https://mail.google.com/favicon.ico".into(), ok(&ico(0)))]);
    assert_eq!(find(&f, &mut web, "rui@gmail.com"), Answer::Logo(ico(0)));
    assert_eq!(web.asked.len(), 3);
    assert_eq!(find(&f, &mut web, "ana@googlemail.com"), Answer::Logo(ico(0)));
    assert_eq!(web.asked.len(), 5);
    // The touch icon, when there is one, before the home page.
    let mut web = Web::new(vec![("https://www.beta.ao/apple-touch-icon.png".into(), ok(PNG))]);
    assert_eq!(find(&f, &mut web, "x@beta.ao"), Answer::Logo(PNG.to_vec()));
    assert_eq!(web.asked.last().unwrap(), "https://www.beta.ao/apple-touch-icon.png");
    assert!(!web.asked.iter().any(|u| u.ends_with('/')));
}

#[test]
fn nothing_answering_is_a_failure_not_none() {
    let f = Finder::new(None);
    let mut web = Web::new(Vec::new());
    web.offline = true;
    assert!(matches!(find(&f, &mut web, "ana@acme.co.ao"), Answer::Failed(_)));
    // Offline, no logo is looked for (a site not answering isn't one without a logo).
    assert_eq!(web.asked.len(), 2);
    // Back online: asked again, the logo found.
    let mut web = Web::new(vec![("https://acme.co.ao/apple-touch-icon.png".into(), ok(PNG))]);
    assert_eq!(find(&f, &mut web, "ana@acme.co.ao"), Answer::Logo(PNG.to_vec()));
    // Only one of the two services answering is an answer.
    let [g, _] = person_urls("b@gmail.com");
    let mut web = Web::new(vec![(g, down())]);
    assert_eq!(find(&f, &mut web, "b@gmail.com"), Answer::None);
}

#[test]
fn what_was_found_is_kept_on_disk_for_the_next_start() {
    let dir = crate::data_files::scratch::scratch("web-photos");
    let f = Finder::new(Some(Disk::new(dir.clone())));
    let [g, _] = person_urls("pat@x.example");
    let mut web = Web::new(vec![(g, ok(JPEG)), ("https://acme.co.ao/apple-touch-icon.png".into(), ok(PNG))]);
    assert_eq!(find(&f, &mut web, "Pat@X.example"), Answer::Person(JPEG.to_vec()));
    assert_eq!(find(&f, &mut web, "ana@acme.co.ao"), Answer::Logo(PNG.to_vec()));
    assert_eq!(find(&f, &mut web, "nobody@gmail.com"), Answer::None);
    // The next start: nothing asked of the internet, even offline.
    let again = Finder::new(Some(Disk::new(dir.clone())));
    let mut web = Web::new(Vec::new());
    web.offline = true;
    assert_eq!(again.find("pat@x.example", true, &mut |u: &str, m: usize| web.get(u, m)), Answer::Person(JPEG.to_vec()));
    assert_eq!(again.find("ana@acme.co.ao", true, &mut |u: &str, m: usize| web.get(u, m)), Answer::Logo(PNG.to_vec()));
    assert_eq!(again.find("nobody@gmail.com", true, &mut |u: &str, m: usize| web.get(u, m)), Answer::None);
    assert!(web.asked.is_empty(), "{:?}", web.asked);
    // Someone never asked, working offline: not taken for none.
    assert!(matches!(again.find("new@y.example", true, &mut |u: &str, m: usize| web.get(u, m)), Answer::Failed(_)));
    assert!(web.asked.is_empty());
}

#[test]
fn the_disk_is_kept_small() {
    let dir = crate::data_files::scratch::scratch("web-photos-prune");
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..MAX_FILES + 10 {
        std::fs::write(dir.join(format!("p-{i}")), b"").unwrap();
    }
    Disk::new(dir.clone());
    let left = std::fs::read_dir(&dir).unwrap().count();
    assert!(left <= MAX_FILES * 3 / 4, "{left}");
}

#[test]
fn a_company_without_a_phones_icon_is_still_shown() {
    // Mail sent from a part of the domain: the company's own site, and its browser icon.
    let f = Finder::new(None);
    let mut web = Web::new(vec![("https://www.acme.co.ao/favicon.ico".into(), ok(&ico(64)))]);
    assert_eq!(find(&f, &mut web, "news@mail.acme.co.ao"), Answer::Logo(ico(64)));
    // A small one only when there's nothing better; a tiny one never.
    let mut web = Web::new(vec![("https://beta.ao/favicon.ico".into(), ok(&ico(32))), ("https://www.beta.ao/favicon.ico".into(), ok(&ico(64)))]);
    assert_eq!(find(&f, &mut web, "x@beta.ao"), Answer::Logo(ico(64)));
    let mut web = Web::new(vec![("https://gama.ao/favicon.ico".into(), ok(&ico(32)))]);
    assert_eq!(find(&f, &mut web, "x@gama.ao"), Answer::Logo(ico(32)));
    let mut web = Web::new(vec![("https://delta.ao/favicon.ico".into(), ok(&ico(16)))]);
    assert_eq!(find(&f, &mut web, "x@delta.ao"), Answer::None);
}

/// Against the real internet: `cargo test … -- --ignored --nocapture`, `DOMAINS=a.com,b.ao`.
#[test]
#[ignore = "asks the internet"]
fn real_logos() {
    let f = Finder::new(None);
    for d in std::env::var("DOMAINS").unwrap_or_default().split(',').filter(|d| !d.is_empty()) {
        let t = std::time::Instant::now();
        let a = f.find(&format!("ninguem-aqui-9731@{d}"), false, &mut get_public);
        let said = match a {
            Answer::Logo(b) => format!("{} bytes, {:?} wide", b.len(), png_width(&b).or_else(|| ico_width(&b))),
            other => format!("{other:?}"),
        };
        println!("{d}: {said} ({:?})", t.elapsed());
    }
}
