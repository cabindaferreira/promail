//! Commands: a message made, filled in and sent (or left open) in one step, as AI agents ask for
//! it through MailCraft's MCP server (`session/agent_mail.rs`).

use super::*;

/// What `mail.send` and `mail.write` take.
const PARAMS: &str = r#"{"mode"?: "new"|"reply"|"replyAll"|"forward" (default new), "key"?: string (the message replied to or forwarded), "account"?: string (a new message's account), "to"?: string, "cc"?: string, "bcc"?: string, "subject"?: string (a reply's or forward's own by default), "body"?: string (plain text, above the signature and the quoted original), "importance"?: "high"|"normal"|"low", "readReceipt"?: bool, "replyTo"?: string, "sendAfter"?: number (Unix seconds: held in the Outbox until then), "checked"?: bool (mail.send: sent though the checks before sending found something)}"#;

pub(super) fn commands() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("mail.send", "Send a message", "Home › New", |s, v| s.agent_send_mail(v)).params(PARAMS).when(has_account).asks(),
        CommandSpec::new("mail.write", "Write a message", "Home › New", |s, v| s.agent_write_mail(v)).params(PARAMS).when(has_account),
    ]
}
