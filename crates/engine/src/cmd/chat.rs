//! Commands: Promail's Chat module, a messaging service shown in the window. The page
//! itself is the window's (a web view the app places over the module's pane); here are only the
//! module and the address it opens.

use super::*;

pub(super) fn commands() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("view.chat", "Chat", "Navigation", |s, _| set_module(s, crate::Module::Chat)).key("Mod+6"),
        // The chat's address (Definições › Chat): empty, the module says chat isn't set up.
        CommandSpec::new("chat.url", "Chat address", "Settings › Chat", |s, v| {
            let url = p::req_str(v, "url")?.trim();
            let url = if url.is_empty() {
                String::new()
            } else {
                crate::session::chat_address(url).ok_or_else(|| CmdError::Params(format!("`{url}` isn't a web address (https://…)")))?
            };
            s.prefs.chat_url = url;
            // The address given is the one opened, not the service chosen before.
            s.prefs.chat_service.clear();
            s.forget_chat();
            Ok(json!({"url": s.prefs.chat_url}))
        })
        .params(r#"{"url": string (https://…; empty: no chat)}"#)
        .setting("chat_url"),
        // Which service the Chat module opens: the company's chat (for its mailboxes), or one
        // anyone may have an account with.
        CommandSpec::new("chat.service", "Chat service", "Settings › Chat", |s, v| {
            let id = p::req_str(v, "service")?.trim().to_string();
            if id == crate::session::COMPANY_SERVICE {
                if !s.has_company_chat() {
                    return Err(CmdError::Params("the company's chat is for its own mailboxes".into()));
                }
            } else if !id.is_empty() && crate::session::chat_service(&id).is_none() {
                return Err(CmdError::Params(format!("`{id}` isn't a chat service")));
            }
            s.prefs.chat_service = id;
            s.forget_chat();
            Ok(json!({"service": s.prefs.chat_service, "url": s.chat_url()}))
        })
        .params(r#"{"service": "company"|"whatsapp"|"telegram"|"teams"|"slack"|"discord"|"messenger"|"" (the address in chat.url)}"#)
        .setting("chat_service"),
    ]
}
