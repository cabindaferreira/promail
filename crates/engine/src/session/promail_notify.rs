//! Promail: when new mail and chat messages are announced, and how much the notification says:
//! mailboxes that come in quietly, quiet hours, a pause ("Não incomodar"), and the first words of
//! the message. Calendar reminders are asked for one by one: none of this holds them back.

use std::collections::BTreeSet;

use promail_model::dates;

use super::*;

/// The most minutes a pause lasts (a week).
const PAUSE_MAX: i64 = 7 * 1440;
/// The unread mail the bell lists.
const BELL_MAIL: usize = 6;

/// The person's choices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NotifyWhen {
    /// A notification shows the message's first words (else who wrote and the subject alone).
    pub preview: bool,
    /// The accounts (by id) whose new mail isn't announced.
    pub muted: BTreeSet<String>,
    /// Quiet hours are on, from and to these minutes past midnight (the next day's when `to`
    /// isn't after `from`).
    pub quiet: bool,
    pub from: u16,
    pub to: u16,
    /// Paused until then (Unix seconds); past or 0: not paused.
    pub paused_until: i64,
}

impl Default for NotifyWhen {
    fn default() -> Self {
        NotifyWhen { preview: true, muted: BTreeSet::new(), quiet: false, from: 19 * 60, to: 7 * 60, paused_until: 0 }
    }
}

impl NotifyWhen {
    /// Whether `minute` (past midnight) is in the quiet hours. From and to the same: all day.
    fn quiet_at(&self, minute: u16) -> bool {
        self.quiet && if self.from < self.to { (self.from..self.to).contains(&minute) } else { minute >= self.from || minute < self.to }
    }
}

impl Session {
    /// Nothing is announced now: paused, or in the quiet hours.
    pub fn notifications_quiet(&self) -> bool {
        self.notifications_paused().is_some() || {
            let c = &self.clock;
            let minute = c.now.saturating_sub(c.midnight(dates::today(c))).div_euclid(60).rem_euclid(1440);
            self.prefs.notify_when.quiet_at(u16::try_from(minute).unwrap_or(0))
        }
    }

    /// When the pause ends, while there's one. One further off than a pause can be (the clock was
    /// put back) isn't one: it would never end.
    pub fn notifications_paused(&self) -> Option<i64> {
        let until = self.prefs.notify_when.paused_until;
        (until > self.clock.now && until - self.clock.now <= PAUSE_MAX * 60).then_some(until)
    }

    /// Whether `account`'s new mail is announced now.
    pub(in crate::session) fn announces(&self, account: &str) -> bool {
        self.prefs.notify && !self.prefs.notify_when.muted.contains(account) && !self.notifications_quiet()
    }

    /// Whether the message `key` is here and not read.
    pub fn unread_at(&self, key: &MessageKey) -> bool {
        let st = self.cache.get(&(key.account.clone(), key.folder.clone()));
        st.is_some_and(|st| st.messages.iter().any(|m| m.key == *key && !m.flags.seen))
    }

    /// Mark the message `key` read, wherever it is (a notification's button): the list and what's
    /// selected stay as they are.
    pub(crate) fn mark_read_at(&mut self, key: &MessageKey) -> CmdResult {
        let st = self.cache.get(&(key.account.clone(), key.folder.clone()));
        let found = st.and_then(|st| st.messages.iter().find(|m| m.key == *key).cloned());
        let m = found.ok_or_else(|| CmdError::Failed("that message isn't there any more".into()))?;
        if !m.flags.seen {
            self.mark_selection(&[m], true, |m| m.flags.seen, |keys, on| Op::SetFlag { keys, flag: Flag::Seen, on });
        }
        Ok(serde_json::json!({"key": key.to_id()}))
    }

    /// The newest unread mail in every Inbox, for the bell.
    pub fn bell_mail(&self) -> Vec<Summary> {
        let mut out: Vec<Summary> = Vec::new();
        for a in &self.accounts {
            let Some(f) = a.folder(FolderRole::Inbox) else { continue };
            let Some(st) = self.cache.get(&(a.config.id.clone(), f.path.clone())) else { continue };
            // The list is newest first or nearly: its first few thousand hold the newest few.
            let mut some: Vec<&Summary> = st.messages.iter().take(5_000).map(|m| &**m).filter(|m| !m.flags.seen && !m.flags.deleted).collect();
            some.sort_by_key(|m| std::cmp::Reverse(m.when()));
            out.extend(some.into_iter().take(BELL_MAIL).cloned());
        }
        out.sort_by_key(|m| std::cmp::Reverse(m.when()));
        out.truncate(BELL_MAIL);
        out
    }

    /// `notify.when`: what's given is changed, the rest stays.
    pub(crate) fn set_notify_when(&mut self, v: &serde_json::Value) -> CmdResult {
        let minute = |name: &str| match v.get(name) {
            None => Ok(None),
            Some(m) => m
                .as_u64()
                .filter(|m| *m < 1440)
                .and_then(|m| u16::try_from(m).ok())
                .map(Some)
                .ok_or_else(|| CmdError::Params(format!("`{name}` is minutes past midnight, 0 to 1439"))),
        };
        let mut n = self.prefs.notify_when.clone();
        n.from = minute("from")?.unwrap_or(n.from);
        n.to = minute("to")?.unwrap_or(n.to);
        n.quiet = v.get("quiet").and_then(serde_json::Value::as_bool).unwrap_or(n.quiet);
        n.preview = v.get("preview").and_then(serde_json::Value::as_bool).unwrap_or(n.preview);
        if let Some(id) = v.get("account").and_then(serde_json::Value::as_str) {
            if self.account(id).is_none() {
                return Err(CmdError::Params(format!("no account `{id}`")));
            }
            let on = v.get("on").and_then(serde_json::Value::as_bool).unwrap_or(n.muted.contains(id));
            if on {
                n.muted.remove(id)
            } else {
                n.muted.insert(id.to_string())
            };
        }
        // Accounts since removed aren't kept.
        n.muted.retain(|id| self.account(id).is_some());
        match v.get("pause") {
            None => {}
            Some(p) if p.as_str() == Some("tomorrow") => {
                n.paused_until = self.clock.midnight(dates::today(&self.clock) + 1) + 7 * 3600;
            }
            Some(p) => {
                let m = p.as_i64().filter(|m| (0..=PAUSE_MAX).contains(m));
                let m = m.ok_or_else(|| CmdError::Params(format!("`pause` is minutes (0 to {PAUSE_MAX}) or \"tomorrow\"")))?;
                n.paused_until = if m == 0 { 0 } else { self.clock.now + m * 60 };
            }
        }
        self.prefs.notify_when = n;
        Ok(serde_json::json!({"when": self.prefs.notify_when, "quietNow": self.notifications_quiet()}))
    }
}
