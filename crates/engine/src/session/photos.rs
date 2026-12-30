//! People's photos (issue #223), shown where their initials were: a contact's own, as its card
//! has it (vCard's `PHOTO`, inline), else the one the organisation has, asked of an on-premises
//! Exchange account's own server as the person is shown ([`Job::FetchPhoto`]). A card's photo at
//! a web address isn't fetched.
//!
//! Promail: with "Photos from the internet" on (File › Options › Personalize), someone the
//! server has none of is looked for on the internet too, on the network layer's own threads
//! whatever state the accounts are in: Gravatar, Libravatar, else their company's logo (an
//! address at a free mail service has the service's), which is shown until a photo of their own is
//! found. What was found is kept on disk there, so the next start shows it at once. An answer
//! that couldn't be had (offline, the account not started yet) is asked again in minutes, not
//! taken for "none" for hours.

use std::collections::HashMap;
use std::sync::Arc;

use super::*;

/// The most people whose photo, or that they have none, is kept.
const MAX_KNOWN: usize = 2_000;
/// The most asked of servers at once.
const MAX_ASKING: usize = 8;
/// How long a server's "none" (or a company's logo, in place of the person's own photo) stands
/// before it's asked again.
const NONE_FOR: i64 = 6 * 3600;
/// How long a failure to ask (offline, the account's connection not made yet) stands.
const FAILED_FOR: i64 = 4 * 60;
/// How long a question unanswered stands (a worker gone) before it's asked again.
const ASKING_FOR: i64 = 120;
/// The largest photo kept, and the longest `PHOTO` value read.
const MAX_BYTES: usize = 512 * 1024;

/// What's known of each person's photo, by address in lower case.
#[derive(Debug, Default)]
pub struct Photos {
    known: HashMap<String, Known>,
    /// The contacts' photos, by address, as read at `cards_at` ([`Session::pim_revision`]).
    cards: HashMap<String, Arc<[u8]>>,
    cards_at: Option<u64>,
    /// Bumped whenever a photo comes or goes: what the window drew from may have changed.
    pub rev: u64,
    /// Promail: the photos chosen for accounts, as read.
    pub(crate) accounts: super::promail_account_photo::AccountPhotos,
}

#[derive(Debug)]
enum Known {
    /// Asked since `since`; `had`, the picture shown meanwhile (a logo asked about again).
    Asking { since: i64, had: Option<Arc<[u8]>> },
    /// A picture; `until`, when it's asked about again (a logo, or one kept as a failure came
    /// asking about it again), `None` never (the person's own).
    Have { photo: Arc<[u8]>, until: Option<i64> },
    /// None, till `until`.
    None { until: i64 },
}

/// Lower case, trimmed: how photos are kept.
fn key(email: &str) -> String {
    email.trim().to_lowercase()
}

/// A card's own photo, when its `PHOTO` is in it (vCard 3's `ENCODING=b`, vCard 4's `data:`
/// URI); `None` for one at a web address, or none.
pub fn card_photo(card: &promail_model::vcard::Card) -> Option<Vec<u8>> {
    for line in &card.extra {
        let Some((head, value)) = line.split_once(':') else { continue };
        let mut parts = head.split(';');
        let name = parts.next().unwrap_or_default();
        // A group before the name (`item1.PHOTO`).
        let name = name.rsplit('.').next().unwrap_or(name);
        if !name.eq_ignore_ascii_case("PHOTO") || value.len() > MAX_BYTES * 2 {
            continue;
        }
        let base64 = parts.any(|p| {
            let p = p.trim().to_ascii_lowercase();
            p == "encoding=b" || p == "encoding=base64"
        });
        let data = if base64 {
            value.to_string()
        } else {
            // A 4.0 value's escapes undone (`base64\,`, as RFC 6350 erratum 3845 writes it, and
            // `\;`, as Radicale writes it back).
            let value = value.trim().replace("\\,", ",").replace("\\;", ";");
            match value.split_once(',') {
                Some((kind, data)) if kind.to_ascii_lowercase().starts_with("data:image/") && kind.to_ascii_lowercase().ends_with(";base64") => {
                    data.to_string()
                }
                _ => continue,
            }
        };
        if let Some(bytes) = promail_mime::decode_base64(&data).filter(|b| !b.is_empty() && b.len() <= MAX_BYTES) {
            return Some(bytes);
        }
    }
    None
}

impl Session {
    /// The photo of the person at `email`, when one's known: their contact's, else their
    /// organisation's.
    pub fn photo(&self, email: &str) -> Option<Arc<[u8]>> {
        // Promail: one of the accounts' own, its photo chosen for it.
        if let Some(p) = self.own_account_photo(email) {
            return Some(p);
        }
        let k = key(email);
        if let Some(p) = self.photos.cards.get(&k) {
            return Some(p.clone());
        }
        // Promail: a mail service's mark (a picture asked about again), when the user would rather
        // have the initials.
        let initials = !self.prefs.service_logos && k.rsplit_once('@').is_some_and(|(_, d)| promail_model::lookalike::is_free_mail(d));
        match self.photos.known.get(&k) {
            Some(Known::Asking { .. } | Known::Have { until: Some(_), .. }) if initials => None,
            Some(Known::Have { photo, .. }) => Some(photo.clone()),
            Some(Known::Asking { had, .. }) => had.clone(),
            _ => None,
        }
    }

    /// The people shown now: their contacts' photos read (when the address books changed), and
    /// the organisation's server asked for those it hasn't been yet.
    pub fn want_photos(&mut self, emails: &[String]) {
        if self.photos.cards_at != Some(self.pim_revision) {
            self.read_card_photos();
        }
        let Some((account, web)) = self.photo_account() else { return };
        let now = self.clock.now;
        // Promail: fewer at once on a modest computer.
        let most = MAX_ASKING.min(self.performance_knobs().photos_asking);
        let mut asking = self.photos.known.values().filter(|k| matches!(k, Known::Asking { since, .. } if now - since < ASKING_FOR)).count();
        for email in emails {
            let k = key(email);
            if asking >= most || !k.contains('@') || k.len() > 320 || self.photos.cards.contains_key(&k) {
                continue;
            }
            let stale = match self.photos.known.get(&k) {
                None => true,
                Some(Known::Have { until, .. }) => until.is_some_and(|u| now >= u),
                Some(Known::Asking { since, .. }) => now - since >= ASKING_FOR,
                Some(Known::None { until }) => now >= *until,
            };
            if !stale {
                continue;
            }
            if self.photos.known.len() >= MAX_KNOWN && !self.photos.known.contains_key(&k) {
                // The answers with no photo go first; those with one if that's not enough.
                self.photos.known.retain(|_, v| !matches!(v, Known::None { .. }));
                if self.photos.known.len() >= MAX_KNOWN {
                    self.photos.known.clear();
                    self.photos.rev = self.photos.rev.wrapping_add(1);
                }
            }
            let had = self.photo(&k);
            self.photos.known.insert(k.clone(), Known::Asking { since: now, had });
            self.jobs.push(Job::FetchPhoto { account: account.clone(), email: k, web });
            asking += 1;
        }
    }

    /// What a server (or the internet, `logo`: the person's company's logo) said of someone's
    /// photo.
    pub(crate) fn photo_came(&mut self, email: &str, photo: Option<Vec<u8>>, error: Option<String>, logo: bool) {
        let k = key(email);
        // Only an answer asked for is kept (a server can't put photos here unasked).
        let Some(Known::Asking { had, .. }) = self.photos.known.get(&k) else { return };
        let had = had.clone();
        if let Some(e) = &error {
            log::info!("photo: {e}");
        }
        let now = self.clock.now;
        let known = match (photo.filter(|p| !p.is_empty() && p.len() <= MAX_BYTES), error) {
            (Some(p), _) => Known::Have { photo: p.into(), until: logo.then_some(now + NONE_FOR) },
            // Couldn't be asked: asked again in minutes, what was shown still shown.
            (None, Some(_)) => match had {
                Some(photo) => Known::Have { photo, until: Some(now + FAILED_FOR) },
                None => Known::None { until: now + FAILED_FOR },
            },
            (None, None) => Known::None { until: now + NONE_FOR },
        };
        self.photos.known.insert(k, known);
        self.photos.rev = self.photos.rev.wrapping_add(1);
    }

    /// The account the organisation's photos are asked of: an on-premises Exchange one (the
    /// network layer asks the internet instead while it isn't connected); else, with photos from
    /// the internet on (Promail) and an account with a server, none (empty): the internet alone
    /// is asked. And whether the internet is asked.
    fn photo_account(&self) -> Option<(String, bool)> {
        let web = self.prefs.web_photos;
        match self.accounts.iter().find(|a| a.config.ews.is_some() && !a.is_local()) {
            Some(a) => Some((a.config.id.clone(), web)),
            // Only someone with mail from a server is asked about (not this computer's sample).
            None => (web && self.accounts.iter().any(|a| !a.is_local())).then(|| (String::new(), true)),
        }
    }

    /// Every contact's photo, by each of its addresses (the first card with one wins).
    fn read_card_photos(&mut self) {
        let mut cards: HashMap<String, Arc<[u8]>> = HashMap::new();
        for p in self.pim.values() {
            for c in &p.cards {
                let emails: Vec<String> = c.card.emails.iter().map(|e| key(&e.value)).filter(|e| !cards.contains_key(e)).collect();
                if emails.is_empty() {
                    continue;
                }
                let Some(photo) = card_photo(&c.card) else { continue };
                let photo: Arc<[u8]> = photo.into();
                for e in emails {
                    if cards.len() < MAX_KNOWN {
                        cards.insert(e, photo.clone());
                    }
                }
            }
        }
        self.photos.rev = self.photos.rev.wrapping_add(1);
        self.photos.cards = cards;
        self.photos.cards_at = Some(self.pim_revision);
    }
}
