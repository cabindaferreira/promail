//! Promail: a sender's picture from the internet, for people with no contact photo (asked only
//! while File › Options › Personalize › "Photos from the internet" is on). In order: their own
//! photo on Gravatar, then on Libravatar (only the address's SHA-256 hash goes out, and the
//! services' made-up pictures are refused with `d=404`); else, for an address at a company's
//! own domain (not a free mail service's), that company's logo, as its web site gives it to
//! phones (`apple-touch-icon`), names it in its home page's `<link rel="icon">`, or keeps it
//! where browsers look (`favicon.ico`); the company's main domain is asked when the address's
//! own (`news.acme.com`) has none. Someone at a free mail service has that service's.
//!
//! Everything is fetched from the public internet only ([`crate::http::get_public_within`]),
//! each request waiting [`WAIT`] at most, and only pictures (PNG, JPEG, GIF, WebP, ICO, by
//! their first bytes) are kept. What was found, and what wasn't, is kept on disk ([`Disk`]) a while,
//! so the next start shows the photos at once and asks nothing again.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use crate::http::{Response, Url};

/// The longest one request (each connection, read or write) waits.
pub const WAIT: Duration = Duration::from_secs(8);
/// The largest picture taken.
pub const MAX: usize = 512 * 1024;
/// The most of a home page read for its icons.
const MAX_PAGE: usize = 384 * 1024;
/// The most icons a home page names that are tried.
const MAX_LINKS: usize = 3;
/// The smallest logo shown (in pixels, when its size can be read): a 16-pixel favicon
/// stretched over an avatar is worse than the initials.
const MIN_LOGO: u32 = 48;
/// The smallest shown when a site has none better.
const LEAST_LOGO: u32 = 28;

/// How long what's kept on disk stands: a person's photo, their having none, a domain's logo,
/// its having none.
const PERSON_FOR: u64 = 14 * 86_400;
const PERSON_NONE_FOR: u64 = 86_400;
const LOGO_FOR: u64 = 14 * 86_400;
const LOGO_NONE_FOR: u64 = 3 * 86_400;
/// The most files, and bytes, kept on disk; the oldest go first.
const MAX_FILES: usize = 3_000;
const MAX_DISK: u64 = 32 << 20;
/// The most domains whose logo (or that they have none) is kept in memory.
const MAX_DOMAINS: usize = 1_000;

/// What was found for someone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Their own photo.
    Person(Vec<u8>),
    /// None of their own: their organisation's logo.
    Logo(Vec<u8>),
    /// Nothing.
    None,
    /// The services couldn't be asked (offline, no name resolves): to be asked again soon, not
    /// taken for "none".
    Failed(String),
}

/// How a page or picture is fetched: `get_public_within` in use, a stand-in in the tests.
pub type Get<'a> = &'a mut dyn FnMut(&str, usize) -> crate::Result<Response>;

/// The address as Gravatar and Libravatar hash it: trimmed, lower case, SHA-256 in hex.
pub fn hash(text: &str) -> String {
    let d = ring::digest::digest(&ring::digest::SHA256, text.trim().to_lowercase().as_bytes());
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Where someone's own photo is asked for, in order: 160 pixels, none rather than a made-up one.
pub fn person_urls(email: &str) -> [String; 2] {
    let h = hash(email);
    [format!("https://gravatar.com/avatar/{h}?s=160&d=404"), format!("https://seccdn.libravatar.org/avatar/{h}?s=160&d=404")]
}

/// The domain whose logo stands for someone without a photo: their address's, unless anyone can
/// have an address there (a free mail service's).
pub fn logo_domain(email: &str) -> Option<String> {
    let (_, domain) = email.trim().rsplit_once('@')?;
    let d = domain.trim().trim_end_matches('.').to_ascii_lowercase();
    let plausible = d.contains('.')
        && d.len() <= 253
        && d.split('.').all(|l| !l.is_empty() && l.len() <= 63 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    (plausible && !promail_model::lookalike::is_free_mail(&d)).then_some(d)
}

/// Where the free mail services keep their own mark (their domains answer no one), by the first
/// label of their domains (`yahoo.co.uk`).
const SERVICES: [(&[&str], &str); 8] = [
    (&["gmail", "googlemail"], "https://mail.google.com/favicon.ico"),
    (&["outlook", "hotmail", "live", "msn"], "https://res.cdn.office.net/assets/mail/pwa/v1/pngs/apple-touch-icon.png"),
    (&["yahoo", "ymail", "rocketmail"], "https://mail.yahoo.com/favicon.ico"),
    (&["icloud", "me", "mac"], "https://www.icloud.com/favicon.ico"),
    (&["proton", "protonmail", "pm"], "https://proton.me/favicon.ico"),
    (&["aol"], "https://www.aol.com/favicon.ico"),
    (&["zoho", "zohomail"], "https://www.zoho.com/favicon.ico"),
    (&["gmx"], "https://www.gmx.net/favicon.ico"),
];

/// The free mail service an address is at, and where its mark is.
pub fn service(email: &str) -> Option<(&'static str, &'static str)> {
    let domain = email.trim().rsplit_once('@')?.1.trim_end_matches('.').to_ascii_lowercase();
    if !promail_model::lookalike::is_free_mail(&domain) {
        return None;
    }
    let name = domain.split('.').next()?;
    SERVICES.iter().find(|(names, _)| names.contains(&name)).and_then(|(names, url)| Some((*names.first()?, *url)))
}

/// The domain's own site and its `www.` one, the site's addresses tried for a logo.
fn sites(domain: &str) -> Vec<String> {
    let bare = domain.strip_prefix("www.").unwrap_or(domain);
    vec![format!("https://{bare}"), format!("https://www.{bare}")]
}

/// The pictures a web site keeps where phones look for them, in order.
pub fn touch_icon_urls(domain: &str) -> Vec<String> {
    sites(domain).into_iter().map(|s| format!("{s}/apple-touch-icon.png")).collect()
}

/// The home pages whose `<link>`s name the site's icons, in order.
pub fn home_page_urls(domain: &str) -> Vec<String> {
    sites(domain).into_iter().map(|s| format!("{s}/")).collect()
}

/// Whether `b` is a picture the window draws: PNG, JPEG, GIF or WebP, by its first bytes (a
/// site answers a missing icon with its home page as often as with a 404).
pub fn is_picture(b: &[u8]) -> bool {
    b.starts_with(b"\x89PNG\r\n\x1a\n")
        || b.starts_with(&[0xff, 0xd8, 0xff])
        || b.starts_with(b"GIF87a")
        || b.starts_with(b"GIF89a")
        || (b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP")
        || ico_width(b).is_some()
}

/// The width of the largest picture in a Windows icon, when it's one and whole.
fn ico_width(b: &[u8]) -> Option<u32> {
    let rest = b.strip_prefix(&[0, 0, 1, 0])?;
    let count = usize::from(u16::from_le_bytes([*rest.first()?, *rest.get(1)?]));
    let entries = rest.get(2..2 + count.checked_mul(16)?)?;
    let mut widest = None;
    for e in entries.as_chunks::<16>().0 {
        let at = |i: usize| e.get(i..i + 4).and_then(|v| v.try_into().ok()).map(u32::from_le_bytes).and_then(|v| usize::try_from(v).ok());
        let (size, from) = (at(8)?, at(12)?);
        if size == 0 || from.checked_add(size)? > b.len() {
            return None;
        }
        // 0 is 256.
        let w = e.first().map(|w| if *w == 0 { 256 } else { u32::from(*w) });
        widest = widest.max(w);
    }
    widest
}

/// A PNG's width, when it's one.
fn png_width(b: &[u8]) -> Option<u32> {
    (b.starts_with(b"\x89PNG\r\n\x1a\n") && b.len() >= 24 && &b[12..16] == b"IHDR").then(|| u32::from_be_bytes([b[16], b[17], b[18], b[19]]))
}

/// A picture in an answer, or `None`.
fn picture(r: &Response) -> Option<Vec<u8>> {
    (r.ok() && !r.body.is_empty() && r.body.len() <= MAX && is_picture(&r.body)).then(|| r.body.clone())
}

/// A logo good enough to show: a picture, and not a tiny one. A small one is put by in `small`,
/// for a site that turns out to have nothing better.
fn usable_logo(r: &Response, small: &mut Option<Vec<u8>>) -> Option<Vec<u8>> {
    let p = picture(r)?;
    match png_width(&p).or_else(|| ico_width(&p)) {
        Some(w) if w < MIN_LOGO => {
            if w >= LEAST_LOGO && small.is_none() {
                *small = Some(p);
            }
            None
        }
        _ => Some(p),
    }
}

/// Someone's own photo: Gravatar's, else Libravatar's. `Err` only when neither could be asked.
pub fn person(email: &str, get: Get<'_>) -> Result<Option<Vec<u8>>, String> {
    let mut failed = None;
    let mut answered = false;
    for url in person_urls(email) {
        match get(&url, MAX) {
            Ok(r) => {
                if let Some(p) = picture(&r) {
                    return Ok(Some(p));
                }
                answered = true;
            }
            Err(e) => {
                log::info!("photo: {}: {e}", url.split('/').nth(2).unwrap_or_default());
                failed.get_or_insert_with(|| e.to_string());
            }
        }
    }
    match failed {
        Some(e) if !answered => Err(e),
        _ => Ok(None),
    }
}

/// The icons a home page names, best first: `apple-touch-icon`s (made for a phone's home
/// screen, 180 pixels), then `icon`s, the biggest first; SVG ones left out (the window can't
/// draw them), each resolved against `page`.
pub fn icon_links(html: &str, page: &Url) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<(u8, u32, String)> = Vec::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<link") {
        let start = at + i + 5;
        let attrs = attributes(&html[start..]);
        at = start;
        let get = |name: &str| attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
        let rel: Vec<String> = get("rel").unwrap_or_default().split_ascii_whitespace().map(str::to_ascii_lowercase).collect();
        let rank = if rel.iter().any(|r| r.starts_with("apple-touch-icon")) {
            0
        } else if rel.iter().any(|r| r == "icon") {
            1
        } else {
            continue;
        };
        let Some(href) = get("href").map(|h| h.trim().replace("&amp;", "&")).filter(|h| !h.is_empty()) else { continue };
        let kind = get("type").unwrap_or_default().to_ascii_lowercase();
        let path = href.split(['?', '#']).next().unwrap_or_default().to_ascii_lowercase();
        if href.to_ascii_lowercase().starts_with("data:") || path.ends_with(".svg") || kind.contains("svg") {
            continue;
        }
        // `sizes="180x180"` (the biggest of several); unsaid, an apple-touch-icon is 180.
        let size = get("sizes")
            .unwrap_or_default()
            .split_ascii_whitespace()
            .filter_map(|s| s.to_ascii_lowercase().split_once('x').and_then(|(w, _)| w.parse::<u32>().ok()))
            .max()
            .unwrap_or(if rank == 0 { 180 } else { 0 });
        if size != 0 && size < MIN_LOGO {
            continue;
        }
        let Ok(url) = page.join(&href) else { continue };
        let url = format!("{}{}", url.origin(), url.path);
        if !found.iter().any(|(_, _, u)| *u == url) {
            found.push((rank, size, url));
        }
    }
    found.sort_by_key(|(rank, size, _)| (*rank, std::cmp::Reverse(*size)));
    found.into_iter().map(|(_, _, u)| u).collect()
}

/// A tag's attributes, from just after its name to its `>`: names in lower case, values as
/// written (quoted with `"` or `'`, or bare).
fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut chars = tag.char_indices().peekable();
    loop {
        while chars.next_if(|(_, c)| c.is_whitespace() || *c == '/').is_some() {}
        let Some(&(start, c)) = chars.peek() else { break };
        if c == '>' || c == '<' {
            break;
        }
        let mut end = start;
        while let Some(&(i, c)) = chars.peek() {
            if c.is_whitespace() || c == '=' || c == '>' || c == '/' {
                break;
            }
            end = i + c.len_utf8();
            chars.next();
        }
        let name = tag[start..end].to_ascii_lowercase();
        while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
        let mut value = String::new();
        if chars.next_if(|(_, c)| *c == '=').is_some() {
            while chars.next_if(|(_, c)| c.is_whitespace()).is_some() {}
            match chars.peek().map(|(_, c)| *c) {
                Some(q @ ('"' | '\'')) => {
                    chars.next();
                    let mut closed = false;
                    for (_, c) in chars.by_ref() {
                        if c == q {
                            closed = true;
                            break;
                        }
                        value.push(c);
                    }
                    // A quote never closed: the page ends inside the tag, which says nothing.
                    if !closed {
                        break;
                    }
                }
                _ => {
                    while let Some((_, c)) = chars.next_if(|(_, c)| !c.is_whitespace() && *c != '>') {
                        value.push(c);
                    }
                }
            }
        }
        if name.is_empty() {
            // Nothing read: a stray character, skipped so this always ends.
            chars.next();
            continue;
        }
        out.push((name, value));
        if out.len() > 32 {
            break;
        }
    }
    out
}

/// A company's logo: its domain's, else its main domain's (mail from `news.acme.com` is
/// acme.com's).
pub fn logo(domain: &str, get: Get<'_>) -> Option<Vec<u8>> {
    let mut small = None;
    let base = crate::autoconfig::base_domain(domain);
    let bare = domain.strip_prefix("www.").unwrap_or(domain);
    site_logo(domain, get, &mut small).or_else(|| if base == bare { None } else { site_logo(&base, get, &mut small) }).or(small)
}

/// A site's logo: the picture it keeps for phones, one its home page names, else its
/// `favicon.ico`.
fn site_logo(domain: &str, get: Get<'_>, small: &mut Option<Vec<u8>>) -> Option<Vec<u8>> {
    let mut answered = false;
    for url in touch_icon_urls(domain) {
        if let Ok(r) = get(&url, MAX) {
            answered = true;
            if let Some(p) = usable_logo(&r, small) {
                return Some(p);
            }
        }
    }
    for page in home_page_urls(domain) {
        let Ok(r) = get(&page, MAX_PAGE) else { continue };
        answered = true;
        if !r.ok() {
            continue;
        }
        let Ok(base) = Url::parse(&page) else { continue };
        let html = String::from_utf8_lossy(&r.body);
        for icon in icon_links(&html, &base).into_iter().take(MAX_LINKS) {
            if let Some(p) = get(&icon, MAX).ok().as_ref().and_then(|r| usable_logo(r, small)) {
                return Some(p);
            }
        }
        // The site answered: its `www.` one is the same site.
        break;
    }
    // A site that said nothing to either isn't asked, and waited for, twice more.
    if answered {
        for site in sites(domain) {
            if let Some(p) = get(&format!("{site}/favicon.ico"), MAX).ok().as_ref().and_then(|r| usable_logo(r, small)) {
                return Some(p);
            }
        }
    }
    None
}

/// A free mail service's mark.
fn service_logo(url: &str, get: Get<'_>) -> Option<Vec<u8>> {
    let mut small = None;
    get(url, MAX).ok().as_ref().and_then(|r| usable_logo(r, &mut small)).or(small)
}

/// What's kept on disk: a file for each person (`p-<hash>`) and domain (`l-<hash>`), their
/// picture, or empty for none; its age is the file's.
#[derive(Debug)]
pub struct Disk {
    dir: PathBuf,
}

impl Disk {
    pub fn new(dir: PathBuf) -> Disk {
        let d = Disk { dir };
        d.prune();
        d
    }

    fn path(&self, kind: &str, key: &str) -> PathBuf {
        self.dir.join(format!("{kind}-{}", hash(key)))
    }

    /// What's kept for `key` and still stands: `Some(None)`, kept as having none.
    fn read(&self, kind: &str, key: &str, have_for: u64, none_for: u64) -> Option<Option<Vec<u8>>> {
        let path = self.path(kind, key);
        let age = std::fs::metadata(&path).ok()?.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok()).unwrap_or_default();
        let bytes = std::fs::read(&path).ok()?;
        let stands = age.as_secs() < if bytes.is_empty() { none_for } else { have_for };
        if !stands {
            return None;
        }
        Some((!bytes.is_empty()).then_some(bytes).filter(|b| is_picture(b)))
    }

    fn write(&self, kind: &str, key: &str, photo: Option<&[u8]>) {
        if std::fs::create_dir_all(&self.dir).is_err() {
            return;
        }
        let path = self.path(kind, key);
        let part = path.with_extension(format!("part{:?}", std::thread::current().id()).replace(|c: char| !c.is_ascii_alphanumeric(), ""));
        if std::fs::write(&part, photo.unwrap_or_default()).is_ok() && std::fs::rename(&part, &path).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }

    /// The oldest files gone while there are too many, or they take too much room.
    pub fn prune(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return };
        let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                m.is_file().then(|| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), e.path()))
            })
            .collect();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        if files.len() <= MAX_FILES && total <= MAX_DISK {
            return;
        }
        files.sort_by_key(|f| f.0);
        let mut left = files.len();
        for (_, len, path) in files {
            if left <= MAX_FILES * 3 / 4 && total <= MAX_DISK * 3 / 4 {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                left -= 1;
                total = total.saturating_sub(len);
            }
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

/// Finds people's pictures: what's on disk first, then the internet.
#[derive(Debug)]
pub struct Finder {
    disk: Option<Disk>,
    /// Domains' logos (or that they have none), this run.
    logos: Mutex<HashMap<String, Option<Vec<u8>>>>,
    /// Files written since the disk was last pruned.
    written: Mutex<usize>,
}

impl Finder {
    pub fn new(disk: Option<Disk>) -> Finder {
        Finder { disk, logos: Mutex::default(), written: Mutex::new(0) }
    }

    fn keep(&self, kind: &str, key: &str, photo: Option<&[u8]>) {
        let Some(d) = &self.disk else { return };
        d.write(kind, key, photo);
        let mut n = self.written.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        *n += 1;
        if *n >= 200 {
            *n = 0;
            d.prune();
        }
    }

    /// `email`'s picture: their own, else their company's logo. `offline`: only what's kept.
    pub fn find(&self, email: &str, offline: bool, get: Get<'_>) -> Answer {
        let email = email.trim().to_lowercase();
        if !email.contains('@') {
            return Answer::None;
        }
        let kept = self.disk.as_ref().and_then(|d| d.read("p", &email, PERSON_FOR, PERSON_NONE_FOR));
        match kept {
            Some(Some(p)) => return Answer::Person(p),
            Some(None) => {}
            None if offline => return Answer::Failed("working offline".into()),
            None => match person(&email, get) {
                Ok(Some(p)) => {
                    self.keep("p", &email, Some(&p));
                    return Answer::Person(p);
                }
                Ok(None) => self.keep("p", &email, None),
                // Nothing answered: the computer is likely offline; no logo is looked for
                // either (a site not answering would be taken for one without a logo).
                Err(e) => return Answer::Failed(e),
            },
        }
        let found = match (logo_domain(&email), service(&email)) {
            (Some(domain), _) => self.known_logo(&domain, offline, || logo(&domain, get)),
            (None, Some((name, url))) => self.known_logo(name, offline, || service_logo(url, get)),
            (None, None) => return Answer::None,
        };
        match found {
            Some(Some(l)) => Answer::Logo(l),
            Some(None) => Answer::None,
            None => Answer::Failed("working offline".into()),
        }
    }

    /// The domain's logo (`Some(None)`: it has none); `None` when offline with nothing kept.
    fn known_logo(&self, domain: &str, offline: bool, look: impl FnOnce() -> Option<Vec<u8>>) -> Option<Option<Vec<u8>>> {
        let lock = || self.logos.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(l) = lock().get(domain) {
            return Some(l.clone());
        }
        let found = match self.disk.as_ref().and_then(|d| d.read("l", domain, LOGO_FOR, LOGO_NONE_FOR)) {
            Some(l) => l,
            None if offline => return None,
            None => {
                let l = look();
                self.keep("l", domain, l.as_deref());
                l
            }
        };
        let mut logos = lock();
        if logos.len() >= MAX_DOMAINS {
            logos.clear();
        }
        logos.insert(domain.to_string(), found.clone());
        Some(found)
    }
}

/// The real fetch: from the internet only, waiting [`WAIT`] at most each time.
pub fn get_public(url: &str, max: usize) -> crate::Result<Response> {
    crate::http::get_public_within(url, max, WAIT)
}

#[cfg(test)]
mod tests;
