//! What AI agents change, as tools of MailCraft's MCP server: each one a command of MailCraft's
//! (the registry's), its arguments those of the command, so the window asks the user about it as
//! it asks about any command an agent sends (`engine.execute`), and runs it only once allowed.
//! These are the everyday ones, with their arguments described; `list_commands` and
//! `execute_command` reach every other command.

use serde_json::{Map, Value, json};

/// A tool that changes something: its name, title and description, its arguments (a JSON schema),
/// and the command it runs with which params.
pub struct AgentAction {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub schema: fn() -> Value,
    /// The command and its params, from the tool's arguments (already checked against `schema`).
    pub command: fn(&Value) -> Result<(&'static str, Value), String>,
    /// It deletes, or can't be undone.
    pub destructive: bool,
}

fn object(props: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

fn string(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn boolean(description: &str) -> Value {
    json!({"type": "boolean", "description": description})
}

fn keys() -> Value {
    json!({"type": "array", "items": {"type": "string"}, "minItems": 1, "maxItems": 500,
           "description": "The messages' keys, as list_messages, search_mail or read_message give them."})
}

/// The tool's arguments, as they are: the command takes the same names.
fn same(args: &Value) -> Map<String, Value> {
    args.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null()).collect()
}

/// The fields of a message, as `mail.send` and `mail.write` take them.
fn message_fields(mut props: Value) -> Value {
    let common = json!({
        "cc": string("Cc: addresses, as \"Name <address>, other@example.com\"."),
        "bcc": string("Bcc: addresses, as To's."),
        "importance": {"type": "string", "enum": ["high", "normal", "low"], "description": "Its importance (default normal)."},
        "readReceipt": boolean("Ask for a read receipt."),
        "sendAfter": {"type": "integer", "description": "Unix seconds: kept in the Outbox and sent then (MailCraft must be running)."},
    });
    if let (Some(p), Some(c)) = (props.as_object_mut(), common.as_object()) {
        for (k, v) in c {
            p.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    props
}

/// The fields of an event, as `event.create` and `event.update` take them.
fn event_fields() -> Value {
    json!({
        "summary": string("Its title."),
        "start": string("When it starts: YYYY-MM-DD (all day) or YYYY-MM-DDTHH:MM, in the user's time zone."),
        "end": string("When it ends, as start (default: an hour after it, or the same day)."),
        "allDay": boolean("All day."),
        "location": string("Where."),
        "description": string("Its notes."),
        "attendees": string("Guests, as \"a@example.com, Name <b@example.com>\": each is sent an invitation by mail. \"\" takes them all off."),
        "repeat": string("daily, weekly, monthly, yearly, an RRULE, or none."),
        "reminder": {"anyOf": [{"type": "integer"}, {"type": "string"}], "description": "Minutes before it starts, or \"none\"."},
        "showAs": {"type": "string", "enum": ["free", "workingElsewhere", "tentative", "busy", "oof"], "description": "How the time shows to others."},
        "privacy": {"type": "string", "enum": ["public", "private", "confidential"], "description": "Who sees what it is."},
        "categories": string("Categories, as \"Work, Clients\"."),
        "calendar": string("The calendar (its id or name; list_events gives calendarId)."),
        "account": string("The account (default: the calendar's, else the first)."),
    })
}

/// The fields of a contact, as `contact.create` and `contact.update` take them.
fn contact_fields() -> Value {
    let list = |what: &str| json!({"anyOf": [{"type": "array", "items": {"type": "string"}}, {"type": "string"}], "description": what});
    json!({
        "name": string("The name shown."),
        "given": string("First name."),
        "family": string("Last name."),
        "nickname": string("Nickname."),
        "emails": list("Addresses: a list, or \"a@x.com, b@y.com\"."),
        "phones": {"type": "array", "description": "Phone numbers: strings, or {\"value\": string, \"kind\": \"work\"|\"home\"|\"cell\"|\"fax\"|\"pager\"}."},
        "addresses": {"type": "array", "description": "Postal addresses: {\"kind\"?: \"work\"|\"home\", \"street\"?, \"city\"?, \"region\"?, \"postcode\"?, \"country\"?}."},
        "webPages": {"type": "array", "description": "Web pages: strings, or {\"value\", \"kind\"}."},
        "org": string("Company."),
        "department": string("Department."),
        "title": string("Job title."),
        "birthday": string("YYYY-MM-DD, or \"\" for none."),
        "categories": list("Categories."),
        "note": string("Notes."),
    })
}

/// The fields of a task, as `task.create` and `task.update` take them.
fn task_fields() -> Value {
    json!({
        "title": string("Its title."),
        "notes": string("Its notes."),
        "start": string("YYYY-MM-DD, or \"\" for none."),
        "due": string("YYYY-MM-DD, or \"\" for none."),
        "status": {"type": "string", "enum": ["notStarted", "inProgress", "completed", "waiting", "deferred"]},
        "percent": {"type": "integer", "minimum": 0, "maximum": 100},
        "priority": {"type": "string", "enum": ["low", "normal", "high"]},
        "categories": {"anyOf": [{"type": "array", "items": {"type": "string"}}, {"type": "string"}]},
        "reminder": string("YYYY-MM-DDTHH:MM, or \"none\"."),
        "repeat": string("daily, weekly, monthly, yearly, an RRULE, or none."),
        "list": string("The task list's id (default: the account's)."),
        "account": string("The account."),
    })
}

fn with(mut props: Value, more: Value) -> Value {
    if let (Some(p), Some(m)) = (props.as_object_mut(), more.as_object()) {
        for (k, v) in m {
            p.insert(k.clone(), v.clone());
        }
    }
    props
}

/// A message to send: `mode` with the tool's arguments.
fn sending(mode: &str, args: &Value) -> Value {
    let mut p = same(args);
    if p.remove("replyAll") == Some(json!(true)) && mode == "reply" {
        p.insert("mode".into(), json!("replyAll"));
    }
    p.entry("mode").or_insert_with(|| json!(mode));
    Value::Object(p)
}

/// Every tool agents change things with.
pub const AGENT_ACTIONS: &[AgentAction] = &[
    AgentAction {
        name: "send_mail",
        title: "Send a message",
        description: "Write a new message and send it. MailCraft asks the user in its window first, showing whom it goes to, its subject and its start: the call waits for their answer (Allow or Deny). The account's signature is added as for any new message. Held by MailCraft's checks before sending (a lookalike address, many people shown each other's), it stays open in the window and the answer says why: send again with checked true only if the user agrees.",
        schema: || {
            object(
                message_fields(json!({
                    "to": string("To: addresses, as \"Name <address>, other@example.com\"."),
                    "subject": string("Its subject."),
                    "body": string("Its text (plain text; it goes above the signature)."),
                    "account": string("The account it's sent from (list_accounts; default: the one in view, else the first)."),
                    "checked": boolean("Send though MailCraft's checks before sending found something (only once the user agreed)."),
                })),
                &["to", "subject", "body"],
            )
        },
        command: |a| Ok(("mail.send", sending("new", a))),
        destructive: true,
    },
    AgentAction {
        name: "reply",
        title: "Reply to a message",
        description: "Reply to a message (to its sender, or with replyAll to everyone on it) and send the reply, with the original quoted below the text and the account's signature, as MailCraft replies. MailCraft asks the user first, showing whom it goes to and its subject: the call waits for their answer.",
        schema: || {
            object(
                message_fields(json!({
                    "key": string("The message replied to (its key)."),
                    "body": string("The reply's text (plain text; above the quoted original)."),
                    "replyAll": boolean("Reply to everyone on it, not only the sender."),
                    "to": string("Who it goes to, in place of the sender (rarely needed)."),
                    "subject": string("Its subject (default \"Re: …\")."),
                    "checked": boolean("Send though MailCraft's checks before sending found something (only once the user agreed)."),
                })),
                &["key", "body"],
            )
        },
        command: |a| Ok(("mail.send", sending("reply", a))),
        destructive: true,
    },
    AgentAction {
        name: "forward",
        title: "Forward a message",
        description: "Forward a message, its files with it, to other people, with a text of the user's above it. MailCraft asks the user first, showing whom it goes to: the call waits for their answer.",
        schema: || {
            object(
                message_fields(json!({
                    "key": string("The message forwarded (its key)."),
                    "to": string("Who it goes to, as \"Name <address>, other@example.com\"."),
                    "body": string("A text above the forwarded message."),
                    "subject": string("Its subject (default \"Fw: …\")."),
                    "checked": boolean("Send though MailCraft's checks before sending found something (only once the user agreed)."),
                })),
                &["key", "to"],
            )
        },
        command: |a| Ok(("mail.send", sending("forward", a))),
        destructive: true,
    },
    AgentAction {
        name: "draft_mail",
        title: "Write a message for the user to send",
        description: "Open a new message, a reply or a forward in MailCraft's window, filled in, and leave it there for the user to read, change and send themselves: nothing is sent. MailCraft asks the user first.",
        schema: || {
            object(
                message_fields(json!({
                    "mode": {"type": "string", "enum": ["new", "reply", "replyAll", "forward"], "description": "A new message (default), a reply, a reply to all, or a forward of the message `key`."},
                    "key": string("The message replied to or forwarded."),
                    "to": string("To: addresses."),
                    "subject": string("Its subject."),
                    "body": string("Its text (plain text)."),
                    "account": string("A new message's account."),
                })),
                &[],
            )
        },
        command: |a| Ok(("mail.write", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "move_messages",
        title: "Move messages",
        description: "Move messages to another folder (its path, from list_accounts; or role:archive, role:inbox, role:junk…). With account, to a folder of another account. MailCraft asks the user first.",
        schema: || {
            object(
                json!({"keys": keys(), "folder": string("The folder's path, or role:archive, role:inbox…"), "account": string("The folder's account, when it isn't the messages' own.")}),
                &["keys", "folder"],
            )
        },
        command: |a| Ok(("mail.move", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "copy_messages",
        title: "Copy messages",
        description: "Copy messages to another folder (its path), of the same account or, with account, another. MailCraft asks the user first.",
        schema: || {
            object(
                json!({"keys": keys(), "folder": string("The folder's path."), "account": string("The folder's account, when it isn't the messages' own.")}),
                &["keys", "folder"],
            )
        },
        command: |a| Ok(("mail.copy", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "delete_messages",
        title: "Delete messages",
        description: "Delete messages: into Deleted Items, or for good with permanent (and always for good in Deleted Items). MailCraft always asks the user first, saying how many.",
        schema: || object(json!({"keys": keys(), "permanent": boolean("Delete for good, not into Deleted Items.")}), &["keys"]),
        command: |a| Ok(("mail.delete", Value::Object(same(a)))),
        destructive: true,
    },
    AgentAction {
        name: "archive_messages",
        title: "Archive messages",
        description: "Move messages to their account's Archive folder. MailCraft asks the user first.",
        schema: || object(json!({"keys": keys()}), &["keys"]),
        command: |a| Ok(("mail.archive", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "flag_messages",
        title: "Flag messages",
        description: "Flag messages for follow-up (optionally due on a day), or take the flag off. MailCraft asks the user first.",
        schema: || {
            object(
                json!({
                    "keys": keys(),
                    "on": boolean("Flag (default true); false takes the flag off."),
                    "due": string("today, tomorrow, thisWeek, nextWeek, none, or YYYY-MM-DD."),
                    "complete": boolean("Mark the follow-up complete."),
                }),
                &["keys"],
            )
        },
        command: |a| {
            let mut p = same(a);
            if !p.contains_key("complete") {
                p.entry("on").or_insert(json!(true));
            }
            Ok(("mail.flag", Value::Object(p)))
        },
        destructive: false,
    },
    AgentAction {
        name: "mark_read",
        title: "Mark messages read or unread",
        description: "Mark messages as read, or with read false as unread. MailCraft asks the user first.",
        schema: || object(json!({"keys": keys(), "read": boolean("Read (default true) or unread.")}), &["keys"]),
        command: |a| {
            let read = a.get("read").and_then(Value::as_bool).unwrap_or(true);
            Ok((if read { "mail.markRead" } else { "mail.markUnread" }, json!({"keys": a["keys"]})))
        },
        destructive: false,
    },
    AgentAction {
        name: "categorize_messages",
        title: "Categorize messages",
        description: "Give messages a category (list_categories has them), or with on false take it off. MailCraft asks the user first.",
        schema: || {
            object(
                json!({"keys": keys(), "category": string("The category's name."), "on": boolean("Give it (default true) or take it off.")}),
                &["keys", "category"],
            )
        },
        command: |a| Ok(("mail.categorize", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "mark_junk",
        title: "Junk or not junk",
        description: "Move messages to Junk Email, or with junk false back to the Inbox. MailCraft asks the user first.",
        schema: || object(json!({"keys": keys(), "junk": boolean("Junk (default true) or not junk.")}), &["keys"]),
        command: |a| {
            let junk = a.get("junk").and_then(Value::as_bool).unwrap_or(true);
            Ok((if junk { "mail.junk" } else { "mail.notJunk" }, json!({"keys": a["keys"]})))
        },
        destructive: false,
    },
    AgentAction {
        name: "create_folder",
        title: "New folder",
        description: "Make a mail folder, at the top of an account or inside another folder. MailCraft asks the user first.",
        schema: || {
            object(
                json!({"name": string("Its name."), "parent": string("The folder it goes in (its path)."), "account": string("The account (default: the one in view).")}),
                &["name"],
            )
        },
        command: |a| Ok(("folder.create", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "create_rule",
        title: "New rule",
        description: "Add a mail rule (list_rules shows the ones there are, in the same form): conditions on mail arriving (or sent), and what's done with it. MailCraft always asks the user first: a rule acts on mail to come.",
        schema: || {
            object(
                json!({"rule": {"type": "object", "description": "{\"name\": string, \"conditions\": [{\"if\": \"from\"|\"to\"|\"subject\"|\"anyText\", \"value\": string} | {\"if\": \"hasAttachment\"|\"bulk\"}], \"matchAll\"?: bool, \"actions\": [{\"do\": \"moveTo\", \"value\": folder} | {\"do\": \"moveToRole\", \"value\": \"archive\"|…} | {\"do\": \"categorize\", \"value\": name} | {\"do\": \"markRead\"|\"flag\"|\"pin\"|\"delete\"}], \"account\"?: string, \"stop\"?: bool, \"enabled\"?: bool}"}}),
                &["rule"],
            )
        },
        command: |a| Ok(("rules.add", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "create_event",
        title: "New event",
        description: "Put an event in the user's calendar; with attendees, a meeting whose guests are sent invitations by mail. MailCraft asks the user first.",
        schema: || object(event_fields(), &["summary", "start"]),
        command: |a| Ok(("event.create", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "update_event",
        title: "Change an event",
        description: "Change an event (its uid from list_events): only the fields given change. With occurrence, that occurrence of a series alone. The guests of the user's own meeting are told of the change by mail. MailCraft asks the user first.",
        schema: || {
            let props = with(
                event_fields(),
                json!({"uid": string("The event's uid."), "occurrence": {"type": "integer", "description": "That occurrence of a series alone (its start in Unix seconds, list_events' `occurrence`)."}}),
            );
            object(props, &["uid"])
        },
        command: |a| Ok(("event.update", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "delete_event",
        title: "Delete an event",
        description: "Delete an event, or one occurrence of a series. The guests of the user's own meeting are sent its cancellation unless notify is false. MailCraft always asks the user first.",
        schema: || {
            object(
                json!({
                    "uid": string("The event's uid."),
                    "occurrence": {"type": "integer", "description": "Only that occurrence (Unix seconds)."},
                    "notify": boolean("Tell the guests (default true)."),
                    "message": string("Words said in the cancellation."),
                }),
                &["uid"],
            )
        },
        command: |a| Ok(("event.delete", Value::Object(same(a)))),
        destructive: true,
    },
    AgentAction {
        name: "respond_to_event",
        title: "Answer an invitation",
        description: "Accept, tentatively accept or decline a meeting the user is invited to (its uid from list_events): the organizer is sent the answer by mail. MailCraft asks the user first.",
        schema: || {
            object(
                json!({
                    "uid": string("The meeting's uid."),
                    "answer": {"type": "string", "enum": ["accepted", "tentative", "declined"]},
                    "occurrence": {"type": "integer", "description": "Only that occurrence of a series (Unix seconds)."},
                }),
                &["uid", "answer"],
            )
        },
        command: |a| Ok(("event.respond", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "create_contact",
        title: "New contact",
        description: "Add a person to the user's contacts. MailCraft asks the user first.",
        schema: || object(with(contact_fields(), json!({"account": string("The address book's account.")})), &["name"]),
        command: |a| Ok(("contact.create", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "update_contact",
        title: "Change a contact",
        description: "Change a contact (its uid from list_contacts): only the fields given change. MailCraft asks the user first.",
        schema: || object(with(contact_fields(), json!({"uid": string("The contact's uid.")})), &["uid"]),
        command: |a| Ok(("contact.update", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "delete_contact",
        title: "Delete a contact",
        description: "Delete a contact (its uid from list_contacts). MailCraft always asks the user first.",
        schema: || object(json!({"uid": string("The contact's uid.")}), &["uid"]),
        command: |a| Ok(("contact.delete", Value::Object(same(a)))),
        destructive: true,
    },
    AgentAction {
        name: "create_task",
        title: "New task",
        description: "Add a task to the user's tasks. MailCraft asks the user first.",
        schema: || object(task_fields(), &["title"]),
        command: |a| Ok(("task.create", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "update_task",
        title: "Change a task",
        description: "Change a task (its uid from list_tasks): only the fields given change. MailCraft asks the user first.",
        schema: || object(with(task_fields(), json!({"uid": string("The task's uid.")})), &["uid"]),
        command: |a| Ok(("task.update", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "complete_task",
        title: "Mark a task done",
        description: "Mark a task done (a repeating one moves on to its next time), or with done false not done. MailCraft asks the user first.",
        schema: || object(json!({"uid": string("The task's uid."), "done": boolean("Done (default true).")}), &["uid"]),
        command: |a| Ok(("task.complete", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "delete_task",
        title: "Delete a task",
        description: "Delete a task. MailCraft always asks the user first.",
        schema: || object(json!({"uid": string("The task's uid.")}), &["uid"]),
        command: |a| Ok(("task.delete", Value::Object(same(a)))),
        destructive: true,
    },
    AgentAction {
        name: "create_note",
        title: "New note",
        description: "Add a note to the user's notes. MailCraft asks the user first.",
        schema: || {
            object(
                json!({"text": string("Its text."), "color": {"type": "integer", "minimum": 0, "maximum": 4, "description": "0 blue, 1 green, 2 pink, 3 yellow, 4 white."}, "account": string("The account.")}),
                &["text"],
            )
        },
        command: |a| Ok(("note.create", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "update_note",
        title: "Change a note",
        description: "Change a note's text or colour (its uid from list_notes). MailCraft asks the user first.",
        schema: || {
            object(
                json!({"uid": string("The note's uid."), "text": string("Its new text."), "color": {"type": "integer", "minimum": 0, "maximum": 4}}),
                &["uid"],
            )
        },
        command: |a| Ok(("note.update", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "delete_note",
        title: "Delete a note",
        description: "Delete a note. MailCraft always asks the user first.",
        schema: || object(json!({"uid": string("The note's uid.")}), &["uid"]),
        command: |a| Ok(("note.delete", Value::Object(same(a)))),
        destructive: true,
    },
    AgentAction {
        name: "set_signature",
        title: "Write a signature",
        description: "Write one of an account's signatures (list_signatures has them): its text, or its look as HTML. A new name adds one. MailCraft always asks the user first.",
        schema: || {
            object(
                json!({
                    "account": string("The account."),
                    "signature": string("Its text."),
                    "name": string("Its name (default: the one for new messages, else the first; a new name adds one)."),
                    "html": string("Its look as HTML (bold, colours, links); its text then comes from it."),
                }),
                &["account", "signature"],
            )
        },
        command: |a| Ok(("account.setSignature", Value::Object(same(a)))),
        destructive: false,
    },
    AgentAction {
        name: "set_default_signature",
        title: "Choose the default signatures",
        description: "Choose which of an account's signatures new messages, and replies and forwards, get (null: none). MailCraft always asks the user first.",
        schema: || {
            object(
                json!({
                    "account": string("The account."),
                    "new": {"anyOf": [{"type": "string"}, {"type": "null"}], "description": "The signature for new messages (its name), or null for none."},
                    "reply": {"anyOf": [{"type": "string"}, {"type": "null"}], "description": "The signature for replies and forwards, or null for none."},
                }),
                &["account"],
            )
        },
        command: |a| {
            // Null says none here: kept, not dropped.
            Ok(("account.signatureDefaults", a.clone()))
        },
        destructive: false,
    },
];

/// The tools' definitions as MCP lists them, each marked as changing something.
pub fn agent_action_list() -> Vec<Value> {
    AGENT_ACTIONS
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "title": t.title,
                "description": t.description,
                "inputSchema": (t.schema)(),
                "annotations": {"title": t.title, "readOnlyHint": false, "destructiveHint": t.destructive, "idempotentHint": false, "openWorldHint": true},
            })
        })
        .collect()
}

/// The action `name`, if there is one.
pub fn agent_action(name: &str) -> Option<&'static AgentAction> {
    AGENT_ACTIONS.iter().find(|a| a.name == name)
}
