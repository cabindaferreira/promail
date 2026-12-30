//! What the mail's sources were found to say, kept with each account's cache: read once, not
//! each time Promail starts. Only a saving: one lost or made by another version is read again.

use super::*;

const KEPT: &str = "promail-lidos.json";
/// Changed whenever [`facts`] reads something it didn't, or otherwise: all is read again.
const READER: u32 = 1;
/// Sources read before they're written down, in the middle of a long look.
const KEEP_EVERY: usize = 500;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    reader: u32,
    /// By folder: the message's validity and uid, and what it says.
    folders: BTreeMap<String, Vec<(u32, u32, Arc<BodyFacts>)>>,
}

impl Session {
    /// What was kept, read before the first look.
    pub(super) fn load_facts(&mut self) {
        if std::mem::replace(&mut self.looked.loaded, true) {
            return;
        }
        let Some(store) = &self.store else { return };
        for a in &self.accounts {
            let account = &a.config.id;
            let kept: Kept = store.load_account_doc(account, KEPT).unwrap_or_else(|e| {
                log::warn!("{KEPT}: {e}");
                Kept::default()
            });
            if kept.reader != READER {
                continue;
            }
            for (folder, mail) in kept.folders {
                for (validity, uid, f) in mail {
                    self.looked.facts.insert(MessageKey { account: account.clone(), folder: folder.clone(), validity, uid }, f);
                }
            }
        }
    }

    /// Written down once the look is over, and now and then during a long one.
    pub(super) fn keep_facts_in_time(&mut self) {
        let l = &self.looked;
        let over = l.folders.is_empty() && l.bodies.is_empty() && l.away == 0;
        if !l.unkept.is_empty() && (over || l.read_since >= KEEP_EVERY) {
            self.keep_facts();
        }
    }

    fn keep_facts(&mut self) {
        let changed = std::mem::take(&mut self.looked.unkept);
        self.looked.read_since = 0;
        let Some(store) = &self.store else { return };
        for account in changed.iter().filter(|c| self.accounts.iter().any(|a| a.config.id == **c)) {
            let mut kept = Kept { reader: READER, ..Default::default() };
            for (k, f) in self.looked.facts.iter().filter(|(k, _)| k.account == *account) {
                kept.folders.entry(k.folder.clone()).or_default().push((k.validity, k.uid, f.clone()));
            }
            if let Err(e) = store.save_account_doc(account, KEPT, &kept) {
                log::warn!("{KEPT}: {e}");
            }
        }
    }

    /// Nobody looks at it any more: written down and let go of. False while sources are still
    /// away being read (their answers would come to a look that's gone): ask again later.
    pub fn look_rest(&mut self) -> bool {
        if self.looked.away > 0 {
            return false;
        }
        if !self.looked.unkept.is_empty() {
            self.keep_facts();
        }
        // Its revision goes on: what was put together from it before is out of date.
        self.looked = Looked { revision: self.looked.revision + 1, ..Default::default() };
        true
    }
}
