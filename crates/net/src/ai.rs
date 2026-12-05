//! Promail's built-in AI: a question ([`AiAsk`]) put to the provider the user set up, over HTTPS,
//! with the key the keychain keeps. Only that provider is ever asked, and only when the user asks
//! for something. One answer, whole (no streaming): what the window shows to accept or leave.
//!
//! The answers are untrusted text: their size is capped, and only their text is taken.

use mailcraft_model::ai::{AiAsk, AiProvider, AiRole};
use serde_json::{Value, json};

use crate::http::{Request, Response, send};

/// The largest answer read.
const ANSWER_MAX: usize = 4 << 20;

/// Where each provider is asked, unless the settings give another address.
fn base(ask: &AiAsk) -> Result<String, String> {
    let given = ask.settings.base_url.trim().trim_end_matches('/');
    let url = match (ask.settings.provider, given.is_empty()) {
        (AiProvider::Compatible, true) => return Err("Indique o endereço do serviço compatível (ex.: https://openrouter.ai/api/v1).".into()),
        (_, false) => given.to_string(),
        (AiProvider::OpenAi, true) => "https://api.openai.com/v1".into(),
        (AiProvider::Anthropic, true) => "https://api.anthropic.com/v1".into(),
        (AiProvider::Gemini, true) => "https://generativelanguage.googleapis.com/v1beta".into(),
    };
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains(['\r', '\n', ' ']) {
        return Err(format!("O endereço `{url}` não é válido."));
    }
    Ok(url)
}

/// The request that asks `ask` with `key`.
pub fn request(ask: &AiAsk, key: &str) -> Result<Request, String> {
    let key = key.trim();
    if key.is_empty() || key.contains(['\r', '\n']) {
        return Err("Falta a chave da API: indique-a em Ficheiro › Opções › Inteligência artificial.".into());
    }
    let model = ask.settings.model();
    if model.is_empty() {
        return Err("Indique o modelo a usar.".into());
    }
    // Gemini's goes in the address.
    if ask.settings.provider == AiProvider::Gemini && model.contains(['/', '?', '#', ' ', '%']) {
        return Err(format!("O modelo `{model}` não é válido."));
    }
    let base = base(ask)?;
    let role = |r: AiRole, assistant: &'static str| if r == AiRole::User { "user" } else { assistant };
    let req = match ask.settings.provider {
        AiProvider::OpenAi | AiProvider::Compatible => {
            let mut messages = Vec::new();
            if !ask.system.is_empty() {
                messages.push(json!({"role": "system", "content": ask.system}));
            }
            messages.extend(ask.turns.iter().map(|t| json!({"role": role(t.role, "assistant"), "content": t.text})));
            let body = json!({"model": model, "messages": messages});
            Request::post(&format!("{base}/chat/completions"), "application/json", body.to_string().into_bytes(), ANSWER_MAX)
                .header("Authorization", &format!("Bearer {key}"))
        }
        AiProvider::Anthropic => {
            let messages: Vec<Value> = ask.turns.iter().map(|t| json!({"role": role(t.role, "assistant"), "content": t.text})).collect();
            let mut body = json!({"model": model, "max_tokens": ask.max_tokens.max(1), "messages": messages});
            if !ask.system.is_empty() {
                body["system"] = json!(ask.system);
            }
            Request::post(&format!("{base}/messages"), "application/json", body.to_string().into_bytes(), ANSWER_MAX)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
        }
        AiProvider::Gemini => {
            let contents: Vec<Value> = ask.turns.iter().map(|t| json!({"role": role(t.role, "model"), "parts": [{"text": t.text}]})).collect();
            let mut body = json!({"contents": contents, "generationConfig": {"maxOutputTokens": ask.max_tokens.max(1)}});
            if !ask.system.is_empty() {
                body["systemInstruction"] = json!({"parts": [{"text": ask.system}]});
            }
            Request::post(&format!("{base}/models/{model}:generateContent"), "application/json", body.to_string().into_bytes(), ANSWER_MAX)
                .header("x-goog-api-key", key)
        }
    };
    Ok(req)
}

/// The answer's text, or why there is none (the provider's own words when it says).
pub fn answer(provider: AiProvider, resp: &Response) -> Result<String, String> {
    let v: Value = serde_json::from_slice(&resp.body).unwrap_or(Value::Null);
    if !resp.ok() {
        let said = v
            .pointer("/error/message")
            .or_else(|| v.get("error").filter(|e| e.is_string()))
            .or_else(|| v.get("message"))
            .and_then(Value::as_str)
            .map(|m| m.chars().take(400).collect::<String>());
        let what = match resp.status {
            401 | 403 => "a chave da API foi recusada",
            404 => "o modelo ou o endereço não existe",
            429 => "limite de pedidos ou de crédito atingido",
            500..=599 => "o serviço está com problemas",
            _ => "o pedido foi recusado",
        };
        return Err(match said {
            Some(m) => format!("{} ({}): {m}", capital(what), resp.status),
            None => format!("{} ({}).", capital(what), resp.status),
        });
    }
    let text = match provider {
        AiProvider::OpenAi | AiProvider::Compatible => v.pointer("/choices/0/message/content").and_then(Value::as_str).map(str::to_string),
        AiProvider::Anthropic => v.get("content").and_then(Value::as_array).map(|parts| {
            parts
                .iter()
                .filter(|p| p.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect()
        }),
        AiProvider::Gemini => v.pointer("/candidates/0/content/parts").and_then(Value::as_array).map(|parts| {
            parts
                .iter()
                .filter(|p| p.get("thought").and_then(Value::as_bool) != Some(true))
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect()
        }),
    };
    match text.map(|t: String| t.trim().to_string()) {
        Some(t) if !t.is_empty() => Ok(t),
        _ => Err("O serviço não devolveu texto (a resposta pode ter sido bloqueada pelos filtros dele).".into()),
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Ask `ask` with `key`, waiting for the answer (on a thread of the caller's).
pub fn complete(ask: &AiAsk, key: &str) -> Result<String, String> {
    let req = request(ask, key)?;
    let resp = send(&req).map_err(|e| format!("Não foi possível contactar o serviço de IA: {e}"))?;
    answer(ask.settings.provider, &resp)
}

#[cfg(test)]
mod tests {
    use mailcraft_model::ai::{AiSettings, AiTurn};

    use super::*;

    fn ask(provider: AiProvider) -> AiAsk {
        let mut a = AiAsk::new(AiSettings { provider, ..Default::default() }, "És um assistente.", "Olá");
        a.turns.push(AiTurn { role: AiRole::Assistant, text: "Olá!".into() });
        a.turns.push(AiTurn::user("Escreve um e-mail"));
        a
    }

    fn body(r: &Request) -> Value {
        serde_json::from_slice(&r.body).unwrap()
    }

    fn header<'a>(r: &'a Request, name: &str) -> Option<&'a str> {
        r.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn ok(body: Value) -> Response {
        Response { status: 200, headers: Vec::new(), body: body.to_string().into_bytes() }
    }

    #[test]
    fn openai_request_and_answer() {
        let r = request(&ask(AiProvider::OpenAi), " sk-test ").unwrap();
        assert_eq!(r.url, "https://api.openai.com/v1/chat/completions");
        assert_eq!(header(&r, "Authorization"), Some("Bearer sk-test"));
        let b = body(&r);
        assert_eq!(b["model"], "gpt-4o-mini");
        assert_eq!(b["messages"][0], json!({"role": "system", "content": "És um assistente."}));
        assert_eq!(b["messages"][2]["role"], "assistant");
        assert_eq!(b["messages"][3]["content"], "Escreve um e-mail");
        let a = answer(AiProvider::OpenAi, &ok(json!({"choices": [{"message": {"role": "assistant", "content": " Caro João, \n"}}]})));
        assert_eq!(a.as_deref(), Ok("Caro João,"));
    }

    #[test]
    fn compatible_needs_its_address() {
        let mut a = ask(AiProvider::Compatible);
        assert!(request(&a, "k").is_err());
        a.settings.base_url = "https://openrouter.ai/api/v1/".into();
        a.settings.model = "deepseek/deepseek-chat".into();
        let r = request(&a, "k").unwrap();
        assert_eq!(r.url, "https://openrouter.ai/api/v1/chat/completions");
        assert_eq!(body(&r)["model"], "deepseek/deepseek-chat");
        a.settings.base_url = "ftp://x".into();
        assert!(request(&a, "k").is_err());
    }

    #[test]
    fn anthropic_request_and_answer() {
        let r = request(&ask(AiProvider::Anthropic), "sk-ant").unwrap();
        assert_eq!(r.url, "https://api.anthropic.com/v1/messages");
        assert_eq!(header(&r, "x-api-key"), Some("sk-ant"));
        assert_eq!(header(&r, "anthropic-version"), Some("2023-06-01"));
        assert!(header(&r, "Authorization").is_none());
        let b = body(&r);
        assert_eq!(b["model"], "claude-sonnet-5-5");
        assert_eq!(b["system"], "És um assistente.");
        assert_eq!(b["max_tokens"], 2048);
        assert_eq!(b["messages"].as_array().unwrap().len(), 3);
        let a = answer(AiProvider::Anthropic, &ok(json!({"content": [{"type": "text", "text": "Bom "}, {"type": "text", "text": "dia"}]})));
        assert_eq!(a.as_deref(), Ok("Bom dia"));
    }

    #[test]
    fn gemini_request_and_answer() {
        let r = request(&ask(AiProvider::Gemini), "AIza").unwrap();
        assert_eq!(r.url, "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent");
        assert_eq!(header(&r, "x-goog-api-key"), Some("AIza"));
        let b = body(&r);
        assert_eq!(b["systemInstruction"]["parts"][0]["text"], "És um assistente.");
        assert_eq!(b["contents"][1]["role"], "model");
        assert_eq!(b["contents"][2]["parts"][0]["text"], "Escreve um e-mail");
        let a = answer(
            AiProvider::Gemini,
            &ok(json!({"candidates": [{"content": {"parts": [{"text": "a pensar", "thought": true}, {"text": "Resposta"}]}}]})),
        );
        assert_eq!(a.as_deref(), Ok("Resposta"));
    }

    #[test]
    fn refusals_are_said() {
        assert!(request(&ask(AiProvider::OpenAi), "  ").is_err());
        let r = Response { status: 401, headers: Vec::new(), body: br#"{"error": {"message": "Incorrect API key provided"}}"#.to_vec() };
        let e = answer(AiProvider::OpenAi, &r).unwrap_err();
        assert!(e.contains("401") && e.contains("Incorrect API key") && e.starts_with('A'), "{e}");
        let r = Response { status: 429, headers: Vec::new(), body: b"not json".to_vec() };
        assert!(answer(AiProvider::Anthropic, &r).unwrap_err().contains("429"));
        assert!(answer(AiProvider::Gemini, &ok(json!({"candidates": []}))).is_err());
        assert!(answer(AiProvider::OpenAi, &ok(json!({"choices": [{"message": {"content": "  "}}]}))).is_err());
    }
}
