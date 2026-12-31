//! Commands: Promail's own functions in the Home tab (`session/promail_inbox.rs`): the important
//! people, who's waiting for an answer, every file, payments and newsletters.

use super::*;

/// What a reminder says when nothing else is given.
const REMINDER: &str = "Bom dia,\n\nConseguiu ver a mensagem abaixo? Fico a aguardar a sua resposta.\n\nObrigado.\n";

fn key(v: &Value) -> Result<promail_model::MessageKey, CmdError> {
    parse_key(v).ok_or_else(|| CmdError::Params("`key` is required (account:validity:uid:folder)".into()))
}

fn save_files(s: &mut Session, v: &Value) -> CmdResult {
    let dir = p::req_str(v, "dir")?.to_string();
    let files: Vec<(promail_model::MessageKey, usize)> = v
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| Some((parse_key(f)?, usize::try_from(f.get("index")?.as_u64()?).ok()?)))
        .collect();
    if files.is_empty() {
        return Err(CmdError::Params("`files` is a list of {\"key\", \"index\"}".into()));
    }
    s.save_files(std::path::Path::new(&dir), &files)
}

pub(super) fn commands() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("people.important", "Important people", "Home › Importantes", |s, v| s.set_vip(v))
            .params(r#"{"email"?: string, "name"?: string, "on"?: bool (none: the other way), "always"?: bool (their mail announced in a pause and in the quiet hours too)}"#),
        CommandSpec::new("mail.notWaiting", "Not waiting for an answer", "Home › Por responder", |s, v| s.dismiss_waiting(&key(v)?))
            .params(r#"{"key": "account:validity:uid:folder"} (the conversation's last message)"#),
        CommandSpec::new("mail.remind", "Remind who hasn't answered", "Home › Por responder", |s, v| {
            s.remind(&key(v)?, p::str(v, "text").unwrap_or(crate::say(REMINDER)))
        })
        .params(r#"{"key": "account:validity:uid:folder" (a message sent), "text"?: string} (written, not sent)"#),
        CommandSpec::new("files.save", "Save files", "Home › Anexos", save_files)
            .params(r#"{"dir": string, "files": [{"key": string, "index": number}]} (of any messages; none written over another)"#)
            .asks(),
        CommandSpec::new("payment.mark", "Mark a payment", "Home › Pagamentos", |s, v| {
            let id = p::req_str(v, "id")?.to_string();
            s.mark_bill(&id, p::bool(v, "paid"), p::bool(v, "notAPayment").unwrap_or(false))
        })
        .params(r#"{"id": string, "paid"?: bool, "notAPayment"?: bool (leave it out)}"#),
        CommandSpec::new("newsletter.cancel", "Cancel a newsletter", "Home › Newsletters", |s, v| {
            let id = p::req_str(v, "id")?.to_string();
            s.leave_newsletter(&id)
        })
        .params(r#"{"id": string} (answers {"asked"}, {"mail"} or {"page"}: the list's page, to open)"#)
        .asks(),
        CommandSpec::new("newsletter.undoCancel", "A newsletter still on", "Home › Newsletters", |s, v| {
            let id = p::req_str(v, "id")?.to_string();
            s.newsletter_on(&id)
        })
        .params(r#"{"id": string}"#),
        CommandSpec::new("newsletter.delete", "Delete a newsletter's messages", "Home › Newsletters", |s, v| {
            let id = p::req_str(v, "id")?.to_string();
            s.delete_newsletter(&id)
        })
        .params(r#"{"id": string} (to Deleted Items)"#)
        .asks(),
    ]
}
