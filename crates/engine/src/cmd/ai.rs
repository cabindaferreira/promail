//! Commands: Promail's built-in AI settings (File › Options › Inteligência artificial). Its key
//! is never a command's: the window hands it to the keychain itself ([`Session::set_ai_key`]).

use promail_model::ai::AiProvider;

use super::*;

pub(super) fn commands() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("ai.settings", crate::say("Inteligência artificial"), "File › Options › Inteligência artificial", ai_settings)
            .params(r#"{"enabled"?: bool, "provider"?: "openAi" | "anthropic" | "gemini" | "deepSeek" | "compatible", "model"?: string, "baseUrl"?: string}"#)
            .setting("ai"),
    ]
}

fn ai_settings(s: &mut Session, v: &Value) -> CmdResult {
    let provider = match p::str(v, "provider") {
        None => None,
        Some(code) => Some(
            serde_json::from_value::<AiProvider>(json!(code))
                .map_err(|_| CmdError::Params(format!("`{code}` isn't openAi, anthropic, gemini, deepSeek or compatible")))?,
        ),
    };
    let base_url = p::str(v, "baseUrl").map(str::trim);
    if let Some(u) = base_url
        && !u.is_empty()
        && (!(u.starts_with("https://") || u.starts_with("http://")) || u.contains(['\r', '\n', ' ']) || u.len() > 500)
    {
        return Err(CmdError::Params(format!("`{u}` isn't an http(s) address")));
    }
    let model = p::str(v, "model").map(|m| m.trim().chars().take(200).collect::<String>());
    let ai = &mut s.prefs.ai;
    if let Some(on) = p::bool(v, "enabled") {
        ai.enabled = on;
    }
    if let Some(pr) = provider
        && pr != ai.provider
    {
        ai.provider = pr;
        // Another provider's model and address mean nothing to this one.
        if model.is_none() {
            ai.model.clear();
        }
        if base_url.is_none() {
            ai.base_url.clear();
        }
    }
    if let Some(m) = model {
        ai.model = m;
    }
    if let Some(u) = base_url {
        ai.base_url = u.to_string();
    }
    Ok(serde_json::to_value(&s.prefs.ai).unwrap_or_default())
}
