//! Mail an AI agent sends, or leaves open for the user, in one step (MailCraft's MCP server,
//! `mailcraft-cli mcp`): a new message, a reply, a reply to all or a forward, made, filled in and
//! then sent (`mail.send`) or left open in the window (`mail.write`). Each is one command, so the
//! window asks the user about it once, with whom it goes to and its subject in words; sending is
//! never run without asking ([`Session::agent_always_asks`]).

use mailcraft_model::summary::MessageKey;
use serde_json::{Value, json};

use super::*;

/// The fields of the message an agent may fill in, as `compose.update` takes them.
const FIELDS: [&str; 8] = ["to", "cc", "bcc", "subject", "importance", "readReceipt", "replyTo", "sendAfter"];

impl Session {
    /// Make the message `v` asks for: `mode` new (default), reply, replyAll or forward (of the
    /// message `key`), its fields filled in, and `body` written above the signature and the
    /// quoted original. It's the message being written, once made.
    pub(crate) fn agent_compose(&mut self, v: &Value) -> Result<(), CmdError> {
        let text = |k: &str| v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        match text("mode").unwrap_or("new") {
            "new" => {
                let mut p = json!({});
                if let Some(a) = text("account") {
                    p["account"] = json!(a);
                }
                self.run("mail.new", &p)?;
            }
            mode @ ("reply" | "replyAll" | "forward") => {
                let id = text("key").ok_or_else(|| CmdError::Params(format!("`key`: the message to {mode}")))?;
                let key = MessageKey::from_id(id).ok_or_else(|| CmdError::Params(format!("`{id}` isn't a message's key")))?;
                if !self.agent_sees(&key.account) {
                    return Err(CmdError::Params(format!("no message `{id}`")));
                }
                self.reveal_message(&key)?;
                if self.reading.as_ref().is_none_or(|r| r.key != key) {
                    self.open_message(&key);
                }
                self.finish_pending_body();
                let command = match mode {
                    "reply" => "mail.reply",
                    "replyAll" => "mail.replyAll",
                    _ => "mail.forward",
                };
                self.run(command, &json!({}))?;
            }
            other => return Err(CmdError::Params(format!("`mode` is new, reply, replyAll or forward, not `{other}`"))),
        }
        let mut fields = json!({});
        for k in FIELDS {
            if let Some(x) = v.get(k).filter(|x| !x.is_null()) {
                fields[k] = x.clone();
            }
        }
        if fields.as_object().is_some_and(|o| !o.is_empty()) {
            self.run("compose.update", &fields)?;
        }
        if let Some(body) = v.get("body").and_then(Value::as_str).filter(|b| !b.trim().is_empty()) {
            let c = self.composing_mut()?;
            let old = c.body.trim_start_matches('\n').to_string();
            let text = if old.trim().is_empty() { body.trim_end().to_string() } else { format!("{}\n\n{old}", body.trim_end()) };
            c.set_text(text);
        }
        Ok(())
    }

    /// `mail.send`: the message made ([`Session::agent_compose`]) and sent. Held by the checks
    /// before sending (a lookalike address, many people shown each other's), or not sent, it
    /// stays open in the window, and the answer says so.
    pub(crate) fn agent_send_mail(&mut self, v: &Value) -> CmdResult {
        self.agent_compose(v)?;
        let checked = v.get("checked").and_then(Value::as_bool).unwrap_or(false);
        let id = self.compose.as_ref().map(|c| c.id);
        match self.send_compose(false, checked) {
            Ok(r) if r.get("check").is_some() => Ok(json!({
                "sent": false,
                "check": r["check"],
                "note": "held: the message stays open in MailCraft; send it again with \"checked\": true once the user agrees, or let them send it",
            })),
            Ok(r) => Ok(json!({"sent": true, "compose": id, "result": r})),
            Err(e) => Err(CmdError::Failed(format!("{e} (the message stays open in MailCraft)"))),
        }
    }

    /// `mail.write`: the message made ([`Session::agent_compose`]) and left open in the window,
    /// for the user to read and send.
    pub(crate) fn agent_write_mail(&mut self, v: &Value) -> CmdResult {
        self.agent_compose(v)?;
        let c = self.composing()?;
        Ok(json!({"compose": c.id, "to": c.to, "subject": c.subject, "open": true, "sent": false}))
    }
}
