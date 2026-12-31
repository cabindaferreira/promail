//! Promail's built-in AI, the session's part: questions handed to the network layer
//! ([`Job::Ai`], answered by [`Event::AiAnswer`]), the mail a question about the mailboxes is
//! answered from, and the messages of a mail merge, each sent on its own to one person.

use promail_model::ai::{AiAsk, AiSettings};

use super::*;

/// The most answers kept for the window to take (one never taken is let go of).
const ANSWERS_KEPT: usize = 32;

/// A message found for a question about the mailboxes: what the model is told of it, and the key
/// to open it by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiFound {
    pub key: MessageKey,
    pub date: i64,
    pub when: String,
    pub from: String,
    pub to: String,
    pub subject: String,
    pub preview: String,
    pub folder: String,
}

/// The fields a mail merge fills in a message for one person: `{nome}`, `{primeiro_nome}` and
/// `{email}` (also written `{name}`, `{first_name}`, `{{nome}}`…); any other left as it is.
pub fn merge_fields(template: &str, name: &str, email: &str) -> String {
    let name = name.trim();
    let first = name.split_whitespace().next().unwrap_or("");
    let mut out = template.replace("{{", "{").replace("}}", "}");
    for (keys, value) in [
        (&["{primeiro_nome}", "{primeiro nome}", "{first_name}", "{firstname}"][..], first),
        (&["{nome}", "{name}"][..], name),
        (&["{email}", "{e-mail}"][..], email.trim()),
    ] {
        for k in keys {
            out = replace_ci(&out, k, value);
        }
    }
    out
}

/// `s` with every `key` (ASCII case ignored) replaced by `value`.
fn replace_ci(s: &str, key: &str, value: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    while let Some(i) = lower.get(at..).and_then(|rest| rest.find(key)) {
        out.push_str(s.get(at..at + i).unwrap_or(""));
        out.push_str(value);
        at += i + key.len();
    }
    out.push_str(s.get(at..).unwrap_or(""));
    out
}

/// The people of a mail merge from what the user pasted: a line each, `Name <email>`,
/// `email`, or a CSV/TSV/`;` row with a name and an email (a header row is skipped); each
/// address once. Lines with no address are left out and counted.
pub fn merge_people(text: &str) -> (Vec<EmailAddress>, usize) {
    let mut out: Vec<EmailAddress> = Vec::new();
    let mut skipped = 0;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let cells: Vec<&str> = line.split([',', ';', '\t']).map(|c| c.trim().trim_matches('"').trim()).collect();
        let found = if let Some(email) = cells.iter().find(|c| addr::is_valid_email(c)) {
            let name = cells.iter().find(|c| !c.is_empty() && !addr::is_valid_email(c) && !c.contains('@')).copied().unwrap_or("");
            Some(EmailAddress::new(name.to_string(), (*email).to_string()))
        } else {
            addr::parse_list(line).unwrap_or_default().into_iter().find(|a| addr::is_valid_email(&a.email))
        };
        match found {
            Some(a) if !out.iter().any(|o| o.email.eq_ignore_ascii_case(&a.email)) => out.push(a),
            Some(_) => {}
            None => skipped += 1,
        }
    }
    (out, skipped)
}

impl Session {
    /// Why no AI can be asked now (`None`: it can).
    pub fn ai_unavailable(&self) -> Option<&'static str> {
        if !self.prefs.ai.enabled {
            Some(crate::say("A inteligência artificial está desligada (Ficheiro › Opções › Inteligência artificial)."))
        } else if !self.prefs.ai_key {
            Some(crate::say("Indique primeiro a chave da API em Ficheiro › Opções › Inteligência artificial."))
        } else {
            None
        }
    }

    /// Ask the model `question` (told it's `system`): the number its answer comes under
    /// ([`Session::take_ai_answers`]).
    pub fn ask_ai(&mut self, system: &str, question: &str) -> Result<u64, String> {
        self.ask_ai_with(AiAsk::new(self.prefs.ai.clone(), system, question))
    }

    /// [`Session::ask_ai`] with a whole conversation.
    pub fn ask_ai_with(&mut self, mut ask: AiAsk) -> Result<u64, String> {
        if let Some(why) = self.ai_unavailable() {
            return Err(why.into());
        }
        ask.settings = self.prefs.ai.clone();
        let id = self.fresh_id();
        self.jobs.push(Job::Ai { id, ask: Box::new(ask) });
        Ok(id)
    }

    /// Test the settings `settings` with a short question, whatever is saved (the key must be).
    pub fn test_ai(&mut self, settings: AiSettings) -> Result<u64, String> {
        if !self.prefs.ai_key {
            return Err(crate::say("Guarde primeiro a chave da API.").into());
        }
        let id = self.fresh_id();
        let mut ask = AiAsk::new(settings, "Responde apenas com a palavra OK.", crate::say("Teste de ligação."));
        ask.max_tokens = 16;
        self.jobs.push(Job::Ai { id, ask: Box::new(ask) });
        Ok(id)
    }

    /// The answers come since the last call, by the number each question had.
    pub fn take_ai_answers(&mut self) -> Vec<(u64, Result<String, String>)> {
        std::mem::take(&mut self.ai_answers)
    }

    pub(super) fn ai_answered(&mut self, id: u64, answer: Result<String, String>) {
        if self.ai_answers.len() >= ANSWERS_KEPT {
            let _ = self.ai_answers.remove(0);
        }
        self.ai_answers.push((id, answer));
    }

    /// Keep the provider's key in the keychain (empty: forget it).
    pub fn set_ai_key(&mut self, key: &str) {
        let key = key.trim();
        self.jobs.push(Job::AiKey { key: Secret(key.to_string()) });
        self.prefs.ai_key = !key.is_empty();
    }

    /// The messages of every account (those AI agents may read) that `query` finds, as the
    /// search box finds them, the newest first, `limit` at most. Nothing on screen changes.
    pub fn ai_search(&mut self, query: &str, limit: usize) -> Vec<AiFound> {
        let mut folders = self.scope_folders(SearchScope::All);
        folders.retain(|(a, _)| self.agent_sees(a));
        let found = self.agent_search_in(query, &folders);
        found
            .hits
            .iter()
            .take(limit)
            .map(|m| {
                let folder = self
                    .account(&m.key.account)
                    .and_then(|a| a.folders.iter().find(|f| f.path == m.key.folder))
                    .map(|f| f.display_name())
                    .unwrap_or_else(|| m.key.folder.clone());
                AiFound {
                    key: m.key.clone(),
                    date: m.date,
                    when: promail_model::dates::full_time(m.date, &self.clock),
                    from: m.from.to_string(),
                    to: addr::format_list(&m.to),
                    subject: m.subject.clone(),
                    preview: m.preview.clone(),
                    folder,
                }
            })
            .collect()
    }

    /// The text of message `key` as far as it's on this computer (none: only its summary is).
    pub fn ai_message_text(&self, key: &MessageKey, max: usize) -> Option<String> {
        let raw = self.body_raw(key)?;
        let parsed = mime::parse(&raw)?;
        Some(parsed.text.chars().take(max).collect())
    }

    /// One message of a mail merge: `subject` and `body` (plain text) to `to` alone, from
    /// `account` (none: the one new mail is written from), with the account's signature and the
    /// organisation's disclaimer, as any message written here. Nothing on screen changes: the
    /// message being written stays as it is.
    pub fn send_merged(&mut self, account: Option<&str>, to: &EmailAddress, subject: &str, body: &str) -> CmdResult {
        self.send_one(account, to, subject, body, true)
    }

    /// A short message of plain text to a machine (a mailing list left): no signature.
    pub(crate) fn send_plain(&mut self, account: &str, to: &EmailAddress, subject: &str, body: &str) -> CmdResult {
        self.send_one(Some(account), to, subject, body, false)
    }

    fn send_one(&mut self, account: Option<&str>, to: &EmailAddress, subject: &str, body: &str, signed: bool) -> CmdResult {
        if !addr::is_valid_email(&to.email) {
            return Err(CmdError::Params(crate::sayf!("`{}` não é um endereço" => "`{}` isn't an address", to.email)));
        }
        if subject.trim().is_empty() || body.trim().is_empty() {
            return Err(CmdError::Params(crate::say("a mensagem precisa de assunto e de texto").into()));
        }
        let account = match account {
            Some(a) => self.account(a).map(|a| a.config.id.clone()),
            None => self.current_account().map(|a| self.sending_account(a.config.id.clone())),
        }
        .ok_or_else(|| CmdError::Disabled("add an account first".into()))?;
        self.can_send(&account)?;
        let from = self.account(&account).map(|a| a.config.new_mail_from().to_string()).unwrap_or_default();
        let sig = if signed { self.signature_for(&account, &from, false) } else { None };
        let id = self.fresh_id();
        let (font, size, html) = (self.prefs.compose_font.clone(), self.prefs.compose_size, self.prefs.compose_html);
        let mut c = Compose { id, account: account.clone(), from, font, size, html, ..Default::default() };
        c.to = to.to_string();
        c.subject = subject.trim().chars().take(1000).collect();
        c.set_text(body.trim_end().to_string());
        // The signature, put in as a new message gets it: the message being written is set
        // aside meanwhile, and back as it was after.
        let writing = self.compose.replace(c);
        let put = if signed { self.put_signature(sig.as_ref(), None).map(|_| ()) } else { Ok(()) };
        let made = std::mem::replace(&mut self.compose, writing);
        put?;
        let mut c = made.ok_or_else(|| CmdError::Failed("compose".into()))?;
        self.smime_defaults(&mut c);
        // Never encrypted on its own (a merge goes to people whose keys aren't asked for).
        c.encrypt = false;
        c.encrypt_auto = false;
        let mut d = self.draft_of(&c, false)?;
        if signed && let Some(email) = self.account(&account).map(|a| a.config.sender(&c.from).email) {
            self.add_disclaimer(&email, &mut d);
        }
        let (raw, from) = self.compose_bytes(&c, &d)?;
        let raw = self.with_autocrypt(&account, raw);
        let recipients = d.recipients();
        if recipients.len() != 1 {
            return Err(CmdError::Params(crate::say("uma mensagem de envio em massa vai para uma só pessoa").into()));
        }
        let local = self.account(&account).is_some_and(AccountState::is_local);
        let sent_folder = self.account(&account).and_then(|a| a.folder(FolderRole::Sent)).map(|f| f.path.clone());
        if local {
            if let Some(folder) = &sent_folder {
                self.file_locally(&account, folder, &raw, true)?;
            }
            return Ok(serde_json::json!({ "sent": id, "local": true }));
        }
        self.note_sending(&account, &raw);
        self.jobs.push(Job::Send { account, id, raw, from, recipients, sent_folder });
        Ok(serde_json::json!({ "sending": id }))
    }
}
