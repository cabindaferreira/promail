//! Commands: Promail's Chat module, the organisation's Campfire shown in the window. The page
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
            Ok(json!({"url": s.prefs.chat_url}))
        })
        .params(r#"{"url": string (https://…; empty: no chat)}"#)
        .setting("chat_url"),
    ]
}
