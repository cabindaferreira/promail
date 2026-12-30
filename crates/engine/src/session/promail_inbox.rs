//! Promail: what the Home tab's own functions work on, over the mail of every account: who's
//! waiting for an answer (and whom the user waits for), every file, what there is to pay, the
//! important people and the newsletters.
//!
//! The mail is looked through a piece at a time ([`Session::look_step`]): the folders' lists
//! first, then the sources that say more than their summary ([`facts`]), read on a thread of the
//! window's. What the user decides (a message dismissed, a bill paid, a list left) is kept by
//! Message-ID in a document of its own ([`CHOICES`]).

use std::collections::{BTreeMap, HashSet, VecDeque};

use promail_model::{EmailAddress, thread};

use super::*;

mod export;
pub mod facts;
mod kept;

pub use facts::{BodyFacts, Payment, PaymentKind, body_facts};

/// The user's choices, on the disk.
pub(crate) const CHOICES: &str = "promail-funcoes.json";
/// The most of each kind kept: the oldest go.
const CHOICES_MAX: usize = 2000;
const VIPS_MAX: usize = 200;
/// The newest messages looked through, and the most sources read.
const MAIL_MAX: usize = 30_000;
const BODIES_MAX: usize = 4_000;
/// How far back a conversation is still waiting for an answer, and a newsletter still comes.
const WAITING_DAYS: i64 = 30;
const LIST_DAYS: i64 = 90;
const DAY: i64 = 86_400;

/// What the user decided.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Choices {
    vips: Vec<EmailAddress>,
    /// Mail from them isn't announced in a pause or in the quiet hours.
    vips_held: bool,
    /// Conversations not waiting (their last message's id), and when it was said.
    dismissed: BTreeMap<String, i64>,
    /// Bills said paid (or not, a receipt taken back), and those that aren't one.
    paid: BTreeMap<String, bool>,
    not_bills: BTreeMap<String, i64>,
    /// Newsletters left, and when.
    left: BTreeMap<String, i64>,
}

/// The mail looked through so far.
#[derive(Default)]
pub(crate) struct Looked {
    started: bool,
    /// The mail changed since.
    pub(in crate::session) stale: bool,
    folders: Vec<(String, String, FolderRole)>,
    gathering: Vec<(SharedSummary, FolderRole)>,
    mail: Vec<(SharedSummary, FolderRole)>,
    bodies: VecDeque<(MessageKey, bool)>,
    /// Sources being read.
    away: usize,
    facts: HashMap<MessageKey, Arc<BodyFacts>>,
    /// Messages whose source isn't on this computer.
    missing: usize,
    revision: u64,
    /// What was kept on the disk is in `facts`; the accounts with more to write down, and how
    /// many sources that is.
    loaded: bool,
    unkept: HashSet<String>,
    read_since: usize,
}

/// How far the look has gone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LookState {
    pub busy: bool,
    /// Sources still to read.
    pub left: usize,
    /// Messages not downloaded: their files and bills aren't known.
    pub missing: usize,
    /// Changes with anything found, or decided.
    pub revision: u64,
}

/// A source to read ([`body_facts`]), on whatever thread.
pub struct LookBody {
    pub key: MessageKey,
    pub raw: Vec<u8>,
    pub mine: bool,
}

/// A conversation waiting for an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub message: SharedSummary,
    /// Who the answer goes to, or is expected from.
    pub who: EmailAddress,
    pub days: i64,
    /// It asks something, as far as its first words say.
    pub asks: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundFile {
    pub message: SharedSummary,
    pub file: facts::FileFact,
    pub mine: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bill {
    pub id: String,
    pub message: SharedSummary,
    pub payment: Payment,
    pub state: PaymentKind,
    /// The supplier's IBAN before, when this one asks for the money elsewhere.
    pub iban_was: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Newsletter {
    pub id: String,
    pub from: EmailAddress,
    /// In the last three months: how many came, and how many were opened.
    pub count: usize,
    pub opened: usize,
    pub per_month: f32,
    pub newest: SharedSummary,
    pub unsubscribe: Option<String>,
    pub one_click: bool,
    /// When the user left it.
    pub left: Option<i64>,
    pub keys: Vec<MessageKey>,
}

/// The id a message's choices are kept under.
fn id_of(m: &Summary) -> String {
    let id = thread::norm_id(&m.message_id);
    if id.is_empty() { m.key.to_id() } else { id }
}

/// An address nobody reads: an answer to it isn't waited for.
fn automatic(email: &str) -> bool {
    let local = email.split('@').next().unwrap_or_default().to_ascii_lowercase().replace(['-', '_', '.'], "");
    ["noreply", "donotreply", "naoresponda", "naoresponder", "mailerdaemon", "postmaster", "notification", "notificac", "bounce"]
        .iter()
        .any(|w| local.contains(w))
}

/// Its first words ask for something.
fn asks(m: &Summary) -> bool {
    const WORDS: [&str; 26] = [
        "aguardo",
        "aguardamos",
        "agradecia",
        "agradeco que",
        "agradecemos que",
        "podes",
        "pode ",
        "podem ",
        "poderia",
        "consegue",
        "confirme",
        "confirma ",
        "confirmar",
        "envie",
        "enviar",
        "preciso",
        "precisamos",
        "solicito",
        "solicitamos",
        "diga",
        "informe",
        "por favor",
        "please",
        "could you",
        "can you",
        "let me know",
    ];
    let text = facts::plain(&format!("{} {}", m.subject, m.preview));
    text.contains('?') || WORDS.iter().any(|w| text.contains(w))
}

/// Thanks and no more: it closes a conversation.
fn closes(m: &Summary) -> bool {
    let text = facts::plain(m.preview.trim());
    text.chars().count() <= 60
        && !text.contains('?')
        && ["obrigad", "ok", "certo", "perfeito", "combinado", "recebido", "thank", "thanks", "bem haja", "otimo", "optimo"]
            .iter()
            .any(|w| text.starts_with(w))
}

impl Session {
    pub(super) fn load_choices(&mut self) {
        let Some(store) = &self.store else { return };
        match store.load_doc(CHOICES) {
            Ok(c) => self.choices = c,
            Err(e) => {
                log::warn!("what was decided of the mail's functions couldn't be read: {e}");
                self.docs_unread.insert(CHOICES);
            }
        }
    }

    fn keep_choices(&mut self) {
        self.looked.revision += 1;
        // What couldn't be read isn't written over.
        if self.docs_unread.contains(CHOICES) {
            return;
        }
        fn newest<V: Copy + Into<i64>>(m: &mut BTreeMap<String, V>) {
            while m.len() > CHOICES_MAX {
                let Some(old) = m.iter().min_by_key(|(_, at)| (**at).into()).map(|(k, _)| k.clone()) else { return };
                m.remove(&old);
            }
        }
        newest(&mut self.choices.dismissed);
        newest(&mut self.choices.not_bills);
        newest(&mut self.choices.left);
        newest(&mut self.choices.paid);
        if let Some(store) = &self.store
            && let Err(e) = store.save_doc(CHOICES, &self.choices)
        {
            log::warn!("{CHOICES}: {e}");
        }
    }

    // The important people.

    pub fn vips(&self) -> &[EmailAddress] {
        &self.choices.vips
    }

    pub fn is_vip(&self, email: &str) -> bool {
        let email = email.trim();
        !self.choices.vips.is_empty() && self.choices.vips.iter().any(|v| v.email.eq_ignore_ascii_case(email))
    }

    /// Mail from them is announced in a pause and in the quiet hours too.
    pub fn vips_always(&self) -> bool {
        !self.choices.vips_held
    }

    /// Whether `m` is announced now, `usual` being whether its account's new mail is.
    pub(crate) fn announced_now(&self, m: &Summary, usual: bool) -> bool {
        usual || self.prefs.notify && self.vips_always() && self.is_vip(&m.from.email)
    }

    /// `people.important`.
    pub(crate) fn set_vip(&mut self, v: &serde_json::Value) -> CmdResult {
        if let Some(always) = v.get("always").and_then(serde_json::Value::as_bool) {
            self.choices.vips_held = !always;
        }
        if let Some(email) = v.get("email").and_then(serde_json::Value::as_str) {
            let email = email.trim();
            if !promail_model::addr::is_valid_email(email) {
                return Err(CmdError::Params(format!("`{email}` isn't an address")));
            }
            let was = self.is_vip(email);
            let on = v.get("on").and_then(serde_json::Value::as_bool).unwrap_or(!was);
            if on && !was {
                if self.choices.vips.len() >= VIPS_MAX {
                    return Err(CmdError::Failed(format!("at most {VIPS_MAX} important people")));
                }
                let name = v.get("name").and_then(serde_json::Value::as_str).map(|n| n.trim().chars().take(100).collect::<String>());
                let name = name.or_else(|| self.contact_by_address(email).map(|c| c.display())).unwrap_or_default();
                self.choices.vips.push(EmailAddress::new(name, email.to_string()));
            } else if !on {
                self.choices.vips.retain(|v| !v.email.eq_ignore_ascii_case(email));
            }
        }
        self.keep_choices();
        if self.filter == ListFilter::Vip {
            if self.choices.vips.is_empty() {
                self.filter = ListFilter::All;
            }
            self.refresh_list();
        }
        Ok(serde_json::json!({"people": self.choices.vips, "always": self.vips_always()}))
    }

    // Looking through the mail.

    /// Look through the mail (again, when it changed since). What's found meanwhile stays.
    pub fn look(&mut self) {
        let l = &mut self.looked;
        if l.started && (!l.stale || !l.folders.is_empty() || !l.bodies.is_empty() || l.away > 0) {
            return;
        }
        (l.started, l.stale) = (true, false);
        l.gathering.clear();
        self.load_facts();
        self.looked.folders = self
            .accounts
            .iter()
            .flat_map(|a| a.folders.iter().filter(|f| f.selectable && f.mailbox.is_none()).map(|f| (a.config.id.clone(), f.path.clone(), f.role)))
            .filter(|(_, _, r)| !matches!(r, FolderRole::Junk | FolderRole::Trash | FolderRole::Drafts))
            .collect();
        // The Inboxes and what was sent last (they're taken from the end): met first, a message
        // in several folders (Gmail's labels) is kept where it's met in them.
        self.looked.folders.sort_by_key(|(_, _, r)| match r {
            FolderRole::Inbox => 2,
            FolderRole::Sent => 1,
            _ => 0,
        });
        if self.looked.folders.is_empty() {
            self.gathered();
        }
    }

    pub fn look_state(&self) -> LookState {
        let l = &self.looked;
        let left = l.bodies.len() + l.away;
        LookState { busy: !l.started || !l.folders.is_empty() || left > 0, left, missing: l.missing, revision: l.revision }
    }

    /// One step: a folder's list gathered, or the next source to read, handed out (its facts come
    /// back through [`Session::look_read`]). `None` with nothing for the caller to do.
    pub fn look_step(&mut self) -> Option<LookBody> {
        if let Some((account, folder, role)) = self.looked.folders.pop() {
            let list: Vec<(SharedSummary, FolderRole)> = self
                .folder_state(&account, &folder)
                .messages
                .iter()
                .filter(|m| !m.flags.deleted && !m.flags.draft)
                .take(MAIL_MAX)
                .map(|m| (m.clone(), role))
                .collect();
            self.looked.gathering.extend(list);
            if self.looked.folders.is_empty() {
                self.gathered();
            }
            return None;
        }
        while let Some((key, mine)) = self.looked.bodies.pop_front() {
            match self.body_raw(&key) {
                Some(raw) => {
                    self.looked.away += 1;
                    return Some(LookBody { key, raw, mine });
                }
                None => self.looked.missing += 1,
            }
        }
        None
    }

    /// What a source handed out by [`Session::look_step`] says.
    pub fn look_read(&mut self, key: MessageKey, facts: BodyFacts) {
        self.looked.away = self.looked.away.saturating_sub(1);
        self.looked.unkept.insert(key.account.clone());
        self.looked.read_since += 1;
        self.looked.facts.insert(key, Arc::new(facts));
        self.looked.revision += 1;
        self.keep_facts_in_time();
    }

    /// All of it at once, here (the CLI, tests).
    pub fn look_whole(&mut self, pdf: facts::PdfText<'_>) {
        self.look();
        while self.look_state().busy {
            if let Some(b) = self.look_step() {
                let f = body_facts(&b.raw, b.mine, pdf);
                self.look_read(b.key, f);
            }
        }
    }

    /// Every folder's list gathered: each message once, the newest first, and the sources worth
    /// reading found.
    fn gathered(&mut self) {
        let mut seen: HashSet<String> = HashSet::new();
        let mut mail = std::mem::take(&mut self.looked.gathering);
        mail.retain(|(m, _)| m.message_id.is_empty() || seen.insert(thread::norm_id(&m.message_id)));
        mail.sort_by_key(|(m, _)| std::cmp::Reverse(m.when()));
        mail.truncate(MAIL_MAX);
        let mine = self.own_addresses();
        let mut lists: HashSet<String> = HashSet::new();
        let (mut bodies, mut worth) = (VecDeque::new(), 0);
        for (m, _) in &mail {
            // The newest of each list says how to leave it.
            let newest_of_list = m.bulk && lists.insert(list_of(m));
            let pays = || facts::kind_of(&facts::plain(&format!("{}\n{}", m.subject, m.preview))).is_some();
            if worth >= BODIES_MAX || !(m.has_attachments || newest_of_list || pays()) {
                continue;
            }
            // Those read before count too: a mailbox with more isn't read further at each look.
            worth += 1;
            if !self.looked.facts.contains_key(&m.key) {
                bodies.push_back((m.key.clone(), mine.contains(&m.from.email.trim().to_lowercase())));
            }
        }
        // What's known of mail since gone goes too.
        let here: HashSet<&MessageKey> = mail.iter().map(|(m, _)| &m.key).collect();
        let unkept = &mut self.looked.unkept;
        self.looked.facts.retain(|k, _| {
            let stays = here.contains(k);
            if !stays && !unkept.contains(&k.account) {
                unkept.insert(k.account.clone());
            }
            stays
        });
        self.looked.missing = 0;
        self.looked.mail = mail;
        self.looked.bodies = bodies;
        self.looked.revision += 1;
        self.keep_facts_in_time();
    }

    fn own_addresses(&self) -> HashSet<String> {
        self.accounts
            .iter()
            .flat_map(|a| a.config.addresses().chain([a.config.username.as_str()]))
            .map(|e| e.trim().to_lowercase())
            .filter(|e| e.contains('@'))
            .collect()
    }

    /// Who the message being read came to: their name in its account, else its address.
    pub fn reading_account_name(&self) -> String {
        let account = self.reading.as_ref().and_then(|r| self.account(&r.key.account));
        account
            .map(|a| if a.config.name.trim().is_empty() { a.config.email.clone() } else { format!("{} <{}>", a.config.name, a.config.email) })
            .unwrap_or_default()
    }

    // Who's waiting.

    /// The conversations whose last message waits for the user's answer, and those where the
    /// user waits for someone's: the oldest first.
    pub fn waiting(&self) -> (Vec<Waiting>, Vec<Waiting>) {
        let mine = self.own_addresses();
        let own = |a: &EmailAddress| mine.contains(&a.email.trim().to_lowercase());
        let since = self.clock.now - WAITING_DAYS * DAY;
        let mail: Vec<&SharedSummary> =
            self.looked.mail.iter().map(|(m, _)| m).take_while(|m| m.when() >= since).filter(|m| m.reaction.is_empty()).collect();
        let refs: Vec<&Summary> = mail.iter().map(|m| &***m).collect();
        let (mut on_me, mut on_them) = (Vec::new(), Vec::new());
        for t in thread::threads(&refs) {
            let Some(m) = t.messages.iter().filter_map(|i| mail.get(*i)).max_by_key(|m| m.when()) else { continue };
            if self.choices.dismissed.contains_key(&id_of(m)) || m.bulk || m.from.email.trim().is_empty() || m.when() > self.clock.now + DAY {
                continue;
            }
            let days = (promail_model::dates::today(&self.clock) - self.clock.local_day(m.when())).max(0);
            if own(&m.from) {
                let to = m.to.iter().find(|a| !own(a) && !automatic(&a.email));
                // Asked for something, and given a day to answer.
                if let Some(who) = to.filter(|_| days >= 1 && asks(m)) {
                    on_them.push(Waiting { message: (*m).clone(), who: who.clone(), days, asks: true });
                }
            } else if m.to.iter().any(own) && !m.flags.answered && !automatic(&m.from.email) && !closes(m) {
                on_me.push(Waiting { message: (*m).clone(), who: m.from.clone(), days, asks: asks(m) });
            }
        }
        for v in [&mut on_me, &mut on_them] {
            v.sort_by_key(|w| w.message.when());
        }
        (on_me, on_them)
    }

    /// `mail.notWaiting`: the conversation `key` ends isn't waiting for an answer.
    pub(crate) fn dismiss_waiting(&mut self, key: &MessageKey) -> CmdResult {
        let m = self.looked_message(key)?;
        self.choices.dismissed.insert(id_of(&m), self.clock.now);
        self.keep_choices();
        Ok(serde_json::json!({"dismissed": key.to_id()}))
    }

    fn looked_message(&self, key: &MessageKey) -> Result<SharedSummary, CmdError> {
        let found = self.looked.mail.iter().find(|(m, _)| m.key == *key).map(|(m, _)| m.clone());
        found.or_else(|| self.summary(key).map(|m| Arc::new(m.clone()))).ok_or_else(|| CmdError::Failed("that message isn't there any more".into()))
    }

    /// `mail.remind`: a message to who hasn't answered `key`, over what was sent, to be looked
    /// over and sent by the user.
    pub(crate) fn remind(&mut self, key: &MessageKey, text: &str) -> CmdResult {
        self.reveal_message(key)?;
        self.finish_pending_body();
        let made = self.reply_compose(mime::ReplyMode::ReplyAll)?;
        if let Some(c) = self.compose.as_mut() {
            c.styles.fit(&c.body);
            mime::rich::splice(&mut c.body, &mut c.styles, 0..0, text, &mime::rich::Styles::plain(text));
        }
        Ok(made)
    }

    // Files.

    /// Every file in the mail, the newest first.
    pub fn all_files(&self) -> Vec<FoundFile> {
        let mine = self.own_addresses();
        self.looked
            .mail
            .iter()
            .filter_map(|(m, _)| self.looked.facts.get(&m.key).map(|f| (m, f)))
            .flat_map(|(m, f)| {
                let own = mine.contains(&m.from.email.trim().to_lowercase());
                f.files.iter().map(move |file| FoundFile { message: m.clone(), file: file.clone(), mine: own })
            })
            .collect()
    }

    /// The bytes of file `index` of the message `key`.
    pub fn file_bytes(&self, key: &MessageKey, index: usize) -> Option<Vec<u8>> {
        mime::attachment_data(&self.body_raw(key)?, index)
    }

    /// `files.save`: files of any messages into the folder `dir`, none written over another.
    pub(crate) fn save_files(&self, dir: &std::path::Path, files: &[(MessageKey, usize)]) -> CmdResult {
        let mut saved = 0;
        for (key, index) in files {
            let name = self.looked.facts.get(key).and_then(|f| f.files.iter().find(|f| f.index == *index)).map(|f| f.name.clone());
            let name = mime::sanitize_filename(&name.unwrap_or_else(|| "anexo".into()));
            let bytes = self.file_bytes(key, *index).ok_or_else(|| CmdError::Failed(format!("{name}: its message isn't on this computer")))?;
            let (stem, ext) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(s, e)| (s, format!(".{e}")));
            let mut path = dir.join(&name);
            let mut n = 2;
            loop {
                use std::io::Write;
                match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                    Ok(mut f) => {
                        f.write_all(&bytes).map_err(|e| CmdError::Failed(format!("{}: {e}", path.display())))?;
                        break;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 10_000 => {
                        path = dir.join(format!("{stem} ({n}){ext}"));
                        n += 1;
                    }
                    Err(e) => return Err(CmdError::Failed(format!("{}: {e}", path.display()))),
                }
            }
            saved += 1;
        }
        Ok(serde_json::json!({ "saved": saved }))
    }

    // Payments.

    /// What there is to pay, was paid and was received, the newest first.
    pub fn bills(&self) -> Vec<Bill> {
        // By supplier, the IBANs of the bills before: read from the oldest.
        let mut known: HashMap<String, Vec<String>> = HashMap::new();
        let mut out: Vec<Bill> = Vec::new();
        // Read when an address wasn't the user's yet, their own mail was taken for a supplier's.
        let mine = self.own_addresses();
        for (m, _) in self.looked.mail.iter().rev().filter(|(m, _)| !mine.contains(&m.from.email.trim().to_lowercase())) {
            let Some(p) = self.looked.facts.get(&m.key).and_then(|f| f.payment.clone()) else { continue };
            let id = id_of(m);
            if self.choices.not_bills.contains_key(&id) {
                continue;
            }
            let mut iban_was = None;
            if p.kind == PaymentKind::ToPay && !p.ibans.is_empty() {
                let before = known.entry(supplier(&m.from.email)).or_default();
                if !before.is_empty() && !p.ibans.iter().any(|i| before.contains(i)) {
                    iban_was = before.last().cloned();
                }
                for i in &p.ibans {
                    if !before.contains(i) {
                        before.push(i.clone());
                    }
                }
            }
            // The same bill sent again (a reminder, an answer over it): once, its newest.
            let same = |b: &Bill| {
                b.payment.kind == p.kind
                    && b.payment.amount == p.amount
                    && supplier(&b.message.from.email) == supplier(&m.from.email)
                    && thread::base_subject(&b.message.subject).eq_ignore_ascii_case(&thread::base_subject(&m.subject))
            };
            let paid =
                self.choices.paid.get(&id).copied().or_else(|| out.iter().find(|b| same(b)).and_then(|b| self.choices.paid.get(&b.id).copied()));
            out.retain(|b| !same(b));
            let state = match paid {
                Some(true) => PaymentKind::Paid,
                Some(false) => PaymentKind::ToPay,
                None => p.kind,
            };
            out.push(Bill { id, message: m.clone(), payment: p, state, iban_was });
        }
        out.reverse();
        out
    }

    /// `payment.mark`.
    pub(crate) fn mark_bill(&mut self, id: &str, paid: Option<bool>, not_a_bill: bool) -> CmdResult {
        if !self.bills().iter().any(|b| b.id == id) {
            return Err(CmdError::Params("no payment has that id".into()));
        }
        if not_a_bill {
            self.choices.not_bills.insert(id.to_string(), self.clock.now);
        } else {
            self.choices.paid.insert(id.to_string(), paid.unwrap_or(true));
        }
        self.keep_choices();
        Ok(serde_json::json!({ "id": id }))
    }

    /// The payments `bills` as an Excel workbook.
    pub fn bills_workbook(&self, bills: &[Bill]) -> Vec<u8> {
        export::workbook(bills, &self.clock)
    }

    // Newsletters.

    /// The mailing lists of the last three months, the ones never opened first.
    pub fn newsletters(&self) -> Vec<Newsletter> {
        let since = self.clock.now - LIST_DAYS * DAY;
        let mut at: HashMap<String, usize> = HashMap::new();
        let mut out: Vec<Newsletter> = Vec::new();
        for (m, role) in self.looked.mail.iter().filter(|(m, _)| m.bulk) {
            if *role == FolderRole::Sent || m.when() < since {
                continue;
            }
            let id = list_of(m);
            let i = *at.entry(id.clone()).or_insert_with(|| {
                let facts = self.looked.facts.get(&m.key);
                out.push(Newsletter {
                    from: m.from.clone(),
                    count: 0,
                    opened: 0,
                    per_month: 0.0,
                    newest: m.clone(),
                    unsubscribe: facts.and_then(|f| f.unsubscribe.clone()),
                    one_click: facts.is_some_and(|f| f.one_click),
                    left: self.choices.left.get(&id).copied(),
                    keys: Vec::new(),
                    id,
                });
                out.len() - 1
            });
            if let Some(n) = out.get_mut(i) {
                n.count += 1;
                n.opened += usize::from(m.flags.seen);
                n.keys.push(m.key.clone());
                // Over the days they came in, a month at least (one that came once isn't daily).
                let days = ((n.newest.when() - m.when()) / DAY).max(30);
                n.per_month = n.count as f32 * 30.0 / days as f32;
            }
        }
        // Automatic mail that isn't a list (a bank's notices, an order's) has no way out.
        out.retain(|n| n.unsubscribe.is_some() || !n.newest.list_id.is_empty());
        out.sort_by(|a, b| (a.opened > 0).cmp(&(b.opened > 0)).then(b.count.cmp(&a.count)));
        out
    }

    fn newsletter(&self, id: &str) -> Result<Newsletter, CmdError> {
        self.newsletters().into_iter().find(|n| n.id == id).ok_or_else(|| CmdError::Params("no newsletter has that id".into()))
    }

    /// `newsletter.cancel`: leave a list the way it offers: asked for without a page where it
    /// takes that, by a message, or on its page (`{"page"}`: for the user to open).
    pub(crate) fn leave_newsletter(&mut self, id: &str) -> CmdResult {
        let n = self.newsletter(id)?;
        let Some(way) = n.unsubscribe.clone() else {
            return Err(CmdError::Failed("this list doesn't say how to leave it: block its sender instead".into()));
        };
        let low = way.to_ascii_lowercase();
        let how = if n.one_click && low.starts_with("https://") {
            self.jobs.push(Job::LeaveList { list: n.id.clone(), url: way.clone() });
            serde_json::json!({"asked": true})
        } else if low.starts_with("https://") || low.starts_with("http://") {
            serde_json::json!({ "page": way })
        } else {
            let to = promail_model::mailto::parse(&if low.starts_with("mailto:") { way.clone() } else { format!("mailto:{way}") })
                .ok_or_else(|| CmdError::Failed("this list's address can't be read".into()))?;
            let who = promail_model::addr::parse_list(&to.to).ok().and_then(|l| l.into_iter().next());
            let who = who.ok_or_else(|| CmdError::Failed("this list's address can't be read".into()))?;
            let or = |s: &str| if s.trim().is_empty() { "unsubscribe".to_string() } else { s.to_string() };
            self.send_plain(&n.newest.key.account, &who, &or(&to.subject), &or(&to.body))?;
            serde_json::json!({"mail": who.email})
        };
        self.choices.left.insert(n.id, self.clock.now);
        self.keep_choices();
        Ok(how)
    }

    /// The list's server answered [`Job::LeaveList`]: one that refused is still on.
    pub(super) fn list_left(&mut self, list: &str, error: Option<String>) {
        if let Some(e) = error {
            self.choices.left.remove(list);
            self.keep_choices();
            log::info!("leaving a list: {e}");
            self.notice("The newsletter couldn't be cancelled: open one of its messages and use its Unsubscribe link", true);
        }
    }

    /// `newsletter.undoCancel`: a list said left is on after all.
    pub(crate) fn newsletter_on(&mut self, id: &str) -> CmdResult {
        self.choices.left.remove(id);
        self.keep_choices();
        Ok(serde_json::json!({ "id": id }))
    }

    /// `newsletter.delete`: all its messages to Deleted Items; one Undo brings them back.
    pub(crate) fn delete_newsletter(&mut self, id: &str) -> CmdResult {
        let n = self.newsletter(id)?;
        let mut by_account: BTreeMap<String, Vec<MessageKey>> = BTreeMap::new();
        for k in n.keys {
            by_account.entry(k.account.clone()).or_default().push(k);
        }
        let mut plan = Vec::new();
        for (a, keys) in by_account {
            let trash = self.account(&a).and_then(|a| a.folder(FolderRole::Trash)).map(|f| f.path.clone());
            plan.push((a, trash.ok_or_else(|| CmdError::Failed("this account has no Deleted Items folder".into()))?, keys));
        }
        let ids: HashMap<MessageKey, String> = self.looked.mail.iter().map(|(m, _)| (m.key.clone(), m.message_id.clone())).collect();
        let (mut moved, mut moves) = (0, Vec::new());
        for (a, trash, keys) in plan {
            moved += keys.len();
            let back: Vec<(String, String)> =
                keys.iter().filter_map(|k| ids.get(k).filter(|i| !i.is_empty()).map(|i| (i.clone(), k.folder.clone()))).collect();
            let gone: HashSet<MessageKey> = keys.iter().cloned().collect();
            self.apply_op_checked(&a, Op::Move { keys, to: trash.clone() }).map_err(CmdError::Failed)?;
            self.looked.mail.retain(|(m, _)| !gone.contains(&m.key));
            moves.push((a, trash, back));
        }
        self.moved_at = self.clock.now;
        self.remember(Undo::Move { moves });
        self.looked.revision += 1;
        Ok(serde_json::json!({ "moved": moved }))
    }
}

/// What a bulk message's list is known by: its List-Id, else who sends it.
fn list_of(m: &Summary) -> String {
    if m.list_id.trim().is_empty() { m.from.email.trim().to_lowercase() } else { m.list_id.trim().to_lowercase() }
}

/// Who a bill is from: the company's domain, or the address at one anyone can have.
fn supplier(email: &str) -> String {
    const ANYONE: [&str; 12] = [
        "gmail.com",
        "hotmail.com",
        "outlook.com",
        "outlook.pt",
        "live.com",
        "yahoo.com",
        "yahoo.com.br",
        "icloud.com",
        "sapo.pt",
        "sapo.ao",
        "aol.com",
        "protonmail.com",
    ];
    let email = email.trim().to_lowercase();
    match email.rsplit_once('@') {
        Some((_, d)) if !ANYONE.contains(&d) => d.to_string(),
        _ => email,
    }
}
