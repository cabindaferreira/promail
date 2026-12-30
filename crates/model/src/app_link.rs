//! `promail:` links: Promail's own, which its notifications carry (issue #273). Clicked, the
//! system starts Promail with the link (`promail.exe --open "promail:show?key=…"`), which
//! hands it to the Promail running: it comes forward, at the message the link names.
//!
//! Promail: its buttons have links of their own, to answer the message (`promail:reply?key=…`:
//! an answer opened to be written, never sent) and to mark it read (`promail:read?key=…`).
//!
//! Any program or web page can start such a link too, so one does no more than that: it shows a
//! message already here, or nothing; nothing is ever sent, moved or deleted by one. It's read capped, and a key that doesn't read is no key.

use crate::MessageKey;
use crate::mailto::{percent_decode, percent_encode};

/// The scheme, as the installer registers it.
pub const SCHEME: &str = "promail";
/// What a notification's link asks: Promail shown.
const SHOW: &str = "promail:show";
const REPLY: &str = "promail:reply";
const READ: &str = "promail:read";
/// Longest link read: a key is an account, two numbers and a folder's path.
pub const MAX_LINK: usize = 4096;

/// The link that shows Promail, at `key` when there's one.
pub fn show_link(key: Option<&MessageKey>) -> String {
    match key {
        Some(k) => format!("{SHOW}?key={}", percent_encode(&k.to_id())),
        None => SHOW.to_string(),
    }
}

/// What a notification's button asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// An answer to the message, opened to be written.
    Reply,
    /// The message marked read; Promail stays where it is.
    Read,
}

/// The link of a notification's button about the message `key`.
pub fn button_link(button: Button, key: &MessageKey) -> String {
    let what = match button {
        Button::Reply => REPLY,
        Button::Read => READ,
    };
    format!("{what}?key={}", percent_encode(&key.to_id()))
}

/// The button a link is of, and its message. `None`: another link, or one with no message.
pub fn parse_button(link: &str) -> Option<(Button, MessageKey)> {
    let link = link.trim();
    if link.len() > MAX_LINK {
        return None;
    }
    let (what, query) = link.split_once('?')?;
    let button = if what.eq_ignore_ascii_case(REPLY) {
        Button::Reply
    } else if what.eq_ignore_ascii_case(READ) {
        Button::Read
    } else {
        return None;
    };
    let key = query.split('&').find_map(|field| field.strip_prefix("key="))?;
    Some((button, MessageKey::from_id(&percent_decode(key))?))
}

/// Whether `s` is a `promail:` link (any letter case), leading blanks ignored.
pub fn is_app_link(s: &str) -> bool {
    let s = s.trim_start();
    s.get(..SCHEME.len() + 1).is_some_and(|p| p.eq_ignore_ascii_case("promail:"))
}

/// What a link asks for: Promail shown (`Some(None)`), at a message (`Some(Some(key))`);
/// `None` for anything else, or one too long. A key that doesn't read is no key: Promail is
/// shown all the same.
pub fn parse(link: &str) -> Option<Option<MessageKey>> {
    let link = link.trim();
    if link.len() > MAX_LINK || !is_app_link(link) {
        return None;
    }
    let rest = link.get(SHOW.len()..).filter(|_| link.get(..SHOW.len()).is_some_and(|p| p.eq_ignore_ascii_case(SHOW)))?;
    let query = match rest.strip_prefix('?') {
        Some(q) => q,
        None if rest.is_empty() || rest == "/" => return Some(None),
        None => return None,
    };
    let key = query.split('&').find_map(|field| field.strip_prefix("key=")).and_then(|k| MessageKey::from_id(&percent_decode(k)));
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_buttons_link_reads_back_and_does_no_more() {
        let k = key("INBOX/Á & b");
        for b in [Button::Reply, Button::Read] {
            let link = button_link(b, &k);
            assert_eq!(parse_button(&link), Some((b, k.clone())), "{link}");
            assert_eq!(parse(&link), None, "not one to show");
        }
        for not_ours in
            ["promail:reply", "promail:read?key=", "promail:delete?key=a%3A1%3A2%3AX", "promail:show?key=a%3A1%3A2%3AX", "", "mailto:a@b.example"]
        {
            assert_eq!(parse_button(not_ours), None, "{not_ours}");
        }
    }

    fn key(folder: &str) -> MessageKey {
        MessageKey { account: "acc-1".into(), folder: folder.into(), validity: 7, uid: 42 }
    }

    #[test]
    fn a_link_names_the_message_it_shows() {
        let k = key("Projects/Short film & more ?#%");
        let link = show_link(Some(&k));
        assert!(link.starts_with("promail:show?key=acc-1%3A7%3A42%3AProjects%2F"), "{link}");
        assert_eq!(parse(&link), Some(Some(k)));
        assert_eq!(parse(&show_link(None)), Some(None));
        assert_eq!(parse("  Promail:SHOW?key=acc-1%3A7%3A42%3AINBOX "), Some(Some(key("INBOX"))));
        assert_eq!(parse("promail:show/"), Some(None));
    }

    #[test]
    fn anything_else_shows_nothing_or_no_message() {
        for not_ours in ["mailto:a@b.example", "https://x.example", "promail:", "promail:open?key=a%3A1%3A2%3AX", "promail:showme", "", "mail"] {
            assert_eq!(parse(not_ours), None, "{not_ours}");
        }
        assert_eq!(parse(&format!("promail:show?key={}", "a".repeat(MAX_LINK))), None, "too long");
        // Promail is shown; no message for a key that doesn't read.
        for junk in ["promail:show?key=", "promail:show?key=%3A%3A%3A", "promail:show?key=a%3Ax%3A1%3AF", "promail:show?other=1", "promail:show?"] {
            assert_eq!(parse(junk), Some(None), "{junk}");
        }
        assert!(!is_app_link("mailcraf"));
        assert!(is_app_link(" PROMAIL:show"));
    }

    proptest! {
        #[test]
        fn every_key_goes_there_and_back(account in "[^:]{1,20}", folder in "\\PC{1,40}", validity in any::<u32>(), uid in any::<u32>()) {
            let k = MessageKey { account, folder, validity, uid };
            prop_assert_eq!(parse(&show_link(Some(&k))), Some(Some(k)));
        }

        #[test]
        fn junk_never_panics(s in "\\PC{0,200}") {
            let _ = parse(&format!("promail:show?{s}"));
            let _ = parse(&s);
        }
    }
}
