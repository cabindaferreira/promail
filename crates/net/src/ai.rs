//! Promail's built-in AI: a question ([`AiAsk`]) put to the provider the user set up, over HTTPS,
//! with the key the keychain keeps. Only that provider is ever asked, and only when the user asks
//! for something. One answer, whole (no streaming): what the window shows to accept or leave.
//!
//! The answers are untrusted text: their size is capped, and only their text is taken.

use promail_model::ai::{AiAsk, AiCall, AiProvider, AiReply, AiRole, AiTool, AiTurn};
use serde_json::{Value, json};

use crate::http::{Request, Response, send};

/// The largest answer read.
const ANSWER_MAX: usize = 4 << 20;

/// Where each provider is asked, unless the settings give another address.
fn base(ask: &AiAsk) -> Result<String, String> {
    let given = ask.settings.base_url.trim().trim_end_matches('/');
    let url = match (ask.settings.provider, given.is_empty()) {
        (AiProvider::Compatible, true) => {
            return Err(crate::say("Indique o endereço do serviço compatível (ex.: https://openrouter.ai/api/v1).").into());
        }
        (_, false) => given.to_string(),
        (AiProvider::OpenAi, true) => "https://api.openai.com/v1".into(),
        (AiProvider::Anthropic, true) => "https://api.anthropic.com/v1".into(),
        (AiProvider::Gemini, true) => "https://generativelanguage.googleapis.com/v1beta".into(),
        (AiProvider::DeepSeek, true) => "https://api.deepseek.com".into(),
    };
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.contains(['\r', '\n', ' ']) {
        return Err(crate::sayf!("O endereço `{url}` não é válido." => "The address `{url}` isn't valid."));
    }
    Ok(url)
}

/// The request that asks `ask` with `key`.
pub fn request(ask: &AiAsk, key: &str) -> Result<Request, String> {
    let key = key.trim();
    if key.is_empty() || key.contains(['\r', '\n']) {
        return Err(crate::say("Falta a chave da API: indique-a em Ficheiro › Opções › Inteligência artificial.").into());
    }
    let model = model_name(ask.settings.provider, ask.settings.model());
    let model = model.as_str();
    if model.is_empty() {
        return Err(crate::say("Indique o modelo a usar.").into());
    }
    // Gemini's goes in the address.
    if ask.settings.provider == AiProvider::Gemini && model.contains(['/', '?', '#', ' ', '%', ':']) {
        return Err(crate::sayf!("O modelo `{model}` não é válido." => "The model `{model}` isn't valid."));
    }
    let base = base(ask)?;
    let req = match ask.settings.provider {
        AiProvider::OpenAi | AiProvider::Compatible | AiProvider::DeepSeek => {
            let mut body = json!({"model": model, "messages": openai_messages(ask)});
            if !ask.tools.is_empty() {
                body["tools"] = ask
                    .tools
                    .iter()
                    .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.parameters}}))
                    .collect();
            }
            Request::post(&format!("{base}/chat/completions"), "application/json", body.to_string().into_bytes(), ANSWER_MAX)
                .header("Authorization", &format!("Bearer {key}"))
        }
        AiProvider::Anthropic => {
            let mut body = json!({"model": model, "max_tokens": ask.max_tokens.max(1), "messages": anthropic_messages(ask)});
            if !ask.system.is_empty() {
                body["system"] = json!(ask.system);
            }
            if !ask.tools.is_empty() {
                body["tools"] =
                    ask.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.parameters})).collect();
            }
            Request::post(&format!("{base}/messages"), "application/json", body.to_string().into_bytes(), ANSWER_MAX)
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01")
        }
        AiProvider::Gemini => {
            let mut body = json!({"contents": gemini_contents(ask), "generationConfig": {"maxOutputTokens": ask.max_tokens.max(1)}});
            if !ask.system.is_empty() {
                body["systemInstruction"] = json!({"parts": [{"text": ask.system}]});
            }
            if !ask.tools.is_empty() {
                body["tools"] = json!([{"functionDeclarations": ask.tools.iter().map(gemini_tool).collect::<Vec<_>>()}]);
            }
            Request::post(&format!("{base}/models/{model}:generateContent"), "application/json", body.to_string().into_bytes(), ANSWER_MAX)
                .header("x-goog-api-key", key)
        }
    };
    Ok(req)
}

/// The conversation as OpenAI's chat completions take it (DeepSeek's and the compatible ones'
/// too): the system's words first; the model's calls as `tool_calls`, each result its own `tool`
/// message.
fn openai_messages(ask: &AiAsk) -> Vec<Value> {
    let mut messages = Vec::new();
    if !ask.system.is_empty() {
        messages.push(json!({"role": "system", "content": ask.system}));
    }
    for t in &ask.turns {
        match t.role {
            AiRole::Assistant if !t.calls.is_empty() => {
                let calls: Vec<Value> = t
                    .calls
                    .iter()
                    .map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.args.to_string()}}))
                    .collect();
                let content = if t.text.is_empty() { Value::Null } else { json!(t.text) };
                messages.push(json!({"role": "assistant", "content": content, "tool_calls": calls}));
            }
            AiRole::Assistant => messages.push(json!({"role": "assistant", "content": t.text})),
            AiRole::User => {
                for r in &t.results {
                    messages.push(json!({"role": "tool", "tool_call_id": r.id, "content": r.content}));
                }
                if !t.text.is_empty() || t.results.is_empty() {
                    messages.push(json!({"role": "user", "content": t.text}));
                }
            }
        }
    }
    messages
}

/// Turns of one role in a row made one, as Anthropic's and Gemini's want them.
fn joined(turns: &[AiTurn], part: impl Fn(&AiTurn) -> Vec<Value>) -> Vec<(AiRole, Vec<Value>)> {
    let mut out: Vec<(AiRole, Vec<Value>)> = Vec::new();
    for t in turns {
        let parts = part(t);
        if parts.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((role, p)) if *role == t.role => p.extend(parts),
            _ => out.push((t.role, parts)),
        }
    }
    out
}

/// The conversation as Anthropic's messages take it: `tool_use` blocks in the model's turns,
/// `tool_result` ones in the user's.
fn anthropic_messages(ask: &AiAsk) -> Vec<Value> {
    let parts = |t: &AiTurn| {
        let mut p: Vec<Value> =
            t.results.iter().map(|r| json!({"type": "tool_result", "tool_use_id": r.id, "content": r.content, "is_error": r.error})).collect();
        if !t.text.is_empty() {
            p.push(json!({"type": "text", "text": t.text}));
        }
        p.extend(t.calls.iter().map(|c| json!({"type": "tool_use", "id": c.id, "name": c.name, "input": object(&c.args)})));
        p
    };
    joined(&ask.turns, parts)
        .into_iter()
        .map(|(role, content)| json!({"role": if role == AiRole::User { "user" } else { "assistant" }, "content": content}))
        .collect()
}

/// The conversation as Gemini's contents take it: `functionCall` parts in the model's turns (its
/// signature given back), `functionResponse` ones in the user's.
fn gemini_contents(ask: &AiAsk) -> Vec<Value> {
    let parts = |t: &AiTurn| {
        let mut p: Vec<Value> = t
            .results
            .iter()
            .map(|r| {
                let content = serde_json::from_str::<Value>(&r.content).unwrap_or_else(|_| json!(r.content));
                let response = if r.error { json!({"error": content}) } else { json!({"result": content}) };
                json!({"functionResponse": {"name": r.name, "response": response}})
            })
            .collect();
        if !t.text.is_empty() {
            p.push(json!({"text": t.text}));
        }
        for c in &t.calls {
            let mut part = json!({"functionCall": {"name": c.name, "args": object(&c.args)}});
            if !c.signature.is_empty() {
                part["thoughtSignature"] = json!(c.signature);
            }
            p.push(part);
        }
        p
    };
    joined(&ask.turns, parts)
        .into_iter()
        .map(|(role, parts)| json!({"role": if role == AiRole::User { "user" } else { "model" }, "parts": parts}))
        .collect()
}

/// Arguments as an object (what a model said that wasn't one: none).
fn object(v: &Value) -> Value {
    if v.is_object() { v.clone() } else { json!({}) }
}

/// A tool as Gemini declares it: its schema in the part of JSON Schema it takes (no
/// `additionalProperties`, `$schema`, `default`…), and none at all when it takes nothing (an
/// object without properties is refused).
fn gemini_tool(t: &AiTool) -> Value {
    let mut d = json!({"name": t.name, "description": t.description});
    let has_props = t.parameters.get("properties").and_then(Value::as_object).is_some_and(|p| !p.is_empty());
    if has_props {
        d["parameters"] = gemini_schema(&t.parameters, 0);
    }
    d
}

fn gemini_schema(v: &Value, depth: usize) -> Value {
    const KEPT: [&str; 9] = ["type", "description", "properties", "required", "items", "enum", "format", "nullable", "anyOf"];
    match v {
        Value::Object(o) if depth < 16 => {
            let mut out = serde_json::Map::new();
            for (k, x) in o {
                if !KEPT.contains(&k.as_str()) {
                    continue;
                }
                let x = match k.as_str() {
                    "properties" => Value::Object(
                        x.as_object().map(|p| p.iter().map(|(n, s)| (n.clone(), gemini_schema(s, depth + 1))).collect()).unwrap_or_default(),
                    ),
                    "items" => gemini_schema(x, depth + 1),
                    "anyOf" => Value::Array(x.as_array().map(|a| a.iter().map(|s| gemini_schema(s, depth + 1)).collect()).unwrap_or_default()),
                    _ => x.clone(),
                };
                out.insert(k.clone(), x);
            }
            // `anyOf` with null (Gemini has no null type): the other, nullable.
            if let Some(any) = out.get("anyOf").and_then(Value::as_array).cloned() {
                let kept: Vec<Value> = any.into_iter().filter(|s| s.get("type").and_then(Value::as_str) != Some("null")).collect();
                let had_null = kept.len() < out.get("anyOf").and_then(Value::as_array).map_or(0, Vec::len);
                out.remove("anyOf");
                match kept.as_slice() {
                    [] => {
                        out.insert("type".into(), json!("string"));
                    }
                    [one] => {
                        if let Some(o) = one.as_object() {
                            for (k, x) in o {
                                out.entry(k.clone()).or_insert_with(|| x.clone());
                            }
                        }
                    }
                    _ => {
                        out.insert("anyOf".into(), Value::Array(kept));
                    }
                }
                if had_null {
                    out.insert("nullable".into(), json!(true));
                }
            }
            // A list says what it holds.
            if out.get("type").and_then(Value::as_str) == Some("array") && !out.contains_key("items") {
                out.insert("items".into(), json!({"type": "string"}));
            }
            Value::Object(out)
        }
        _ => json!({"type": "string"}),
    }
}

/// The answer's text, or why there is none (the provider's own words when it says).
pub fn answer(provider: AiProvider, resp: &Response) -> Result<String, String> {
    let r = reply(provider, resp)?;
    if r.text.is_empty() { Err(crate::say(NO_TEXT).into()) } else { Ok(r.text) }
}

const NO_TEXT: &str = "O serviço não devolveu texto (a resposta pode ter sido bloqueada pelos filtros dele).";

/// The model's turn: its words and the tools it calls, or why there is none (the provider's own
/// words when it says).
pub fn reply(provider: AiProvider, resp: &Response) -> Result<AiReply, String> {
    let v: Value = serde_json::from_slice(&resp.body).unwrap_or(Value::Null);
    if !resp.ok() {
        let said = v
            .pointer("/error/message")
            .or_else(|| v.get("error").filter(|e| e.is_string()))
            .or_else(|| v.get("message"))
            .and_then(Value::as_str)
            .map(|m| m.chars().take(400).collect::<String>());
        let what = match resp.status {
            401 | 403 => crate::say("a chave da API foi recusada"),
            402 => crate::say("sem saldo na conta do serviço"),
            404 => crate::say("o modelo ou o endereço não existe"),
            429 => crate::say("limite de pedidos ou de crédito atingido"),
            500..=599 => crate::say("o serviço está com problemas"),
            _ => crate::say("o pedido foi recusado"),
        };
        return Err(match said {
            Some(m) => format!("{} ({}): {m}", capital(what), resp.status),
            None => format!("{} ({}).", capital(what), resp.status),
        });
    }
    let str_of = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut r = AiReply::default();
    match provider {
        AiProvider::OpenAi | AiProvider::Compatible | AiProvider::DeepSeek => {
            let m = v.pointer("/choices/0/message").unwrap_or(&Value::Null);
            r.text = str_of(m, "content");
            for (i, c) in m.get("tool_calls").and_then(Value::as_array).into_iter().flatten().enumerate() {
                let f = c.get("function").unwrap_or(&Value::Null);
                let raw = str_of(f, "arguments");
                let args = if raw.trim().is_empty() { json!({}) } else { serde_json::from_str(&raw).unwrap_or(Value::String(raw)) };
                let id = Some(str_of(c, "id")).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("call_{i}"));
                r.calls.push(AiCall { id, name: str_of(f, "name"), args, signature: String::new() });
            }
        }
        AiProvider::Anthropic => {
            for p in v.get("content").and_then(Value::as_array).into_iter().flatten() {
                match p.get("type").and_then(Value::as_str) {
                    Some("text") => r.text.push_str(p.get("text").and_then(Value::as_str).unwrap_or_default()),
                    Some("tool_use") => r.calls.push(AiCall {
                        id: str_of(p, "id"),
                        name: str_of(p, "name"),
                        args: p.get("input").cloned().unwrap_or_else(|| json!({})),
                        signature: String::new(),
                    }),
                    _ => {}
                }
            }
        }
        AiProvider::Gemini => {
            if v.pointer("/candidates/0/finishReason").and_then(Value::as_str) == Some("MALFORMED_FUNCTION_CALL") {
                return Err(crate::say("O modelo pediu uma ação mal formada; tente de novo ou reformule o pedido.").into());
            }
            for (i, p) in v.pointer("/candidates/0/content/parts").and_then(Value::as_array).into_iter().flatten().enumerate() {
                if p.get("thought").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                if let Some(f) = p.get("functionCall") {
                    let id = Some(str_of(f, "id")).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("gemini_{i}"));
                    r.calls.push(AiCall {
                        id,
                        name: str_of(f, "name"),
                        args: f.get("args").cloned().unwrap_or_else(|| json!({})),
                        signature: str_of(p, "thoughtSignature"),
                    });
                } else if let Some(t) = p.get("text").and_then(Value::as_str) {
                    r.text.push_str(t);
                }
            }
        }
    }
    r.text = r.text.trim().to_string();
    r.calls.retain(|c| !c.name.is_empty());
    if r.text.is_empty() && r.calls.is_empty() {
        return Err(crate::say(NO_TEXT).into());
    }
    Ok(r)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The model a provider names in its refusal of a retired one ("… is no longer available …
/// use models/gemini-3.5-flash-lite …"), when it names one other than the one asked for.
pub fn suggested_model(resp: &Response, asked: &str) -> Option<String> {
    if !matches!(resp.status, 400 | 404 | 410) {
        return None;
    }
    let body = String::from_utf8_lossy(&resp.body);
    let lower = body.to_ascii_lowercase();
    let at = lower
        .find(" use models/")
        .map(|i| i + " use models/".len())
        .or_else(|| lower.find("no longer available").and_then(|_| lower.find(" use ").map(|i| i + " use ".len())))?;
    let name: String =
        body[at..].trim_start_matches("models/").chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_')).collect();
    let name = name.trim_end_matches('.').to_string();
    let plausible = name.len() >= 3 && name.chars().any(|c| c.is_ascii_digit()) && name.contains('-');
    (plausible && !name.eq_ignore_ascii_case(asked.trim_start_matches("models/"))).then_some(name)
}

/// The model's name as the provider takes it: as typed, without spaces around it, Google's
/// `models/` before it, or a `:` and what follows (Gemini's goes in the address, where Google
/// refused "unexpected model name format"); Gemini's in lowercase, spaces made dashes.
pub fn model_name(provider: AiProvider, typed: &str) -> String {
    let m = typed.trim();
    let m = m.strip_prefix("models/").unwrap_or(m);
    if provider != AiProvider::Gemini {
        return m.to_string();
    }
    let m = m.split(':').next().unwrap_or("").trim();
    m.split_whitespace().collect::<Vec<_>>().join("-").to_ascii_lowercase()
}

/// Whether Google refused the model itself (its name, or a model it doesn't have for this key).
fn model_refused(resp: &Response) -> bool {
    if !matches!(resp.status, 400 | 404 | 410) {
        return false;
    }
    let b = String::from_utf8_lossy(&resp.body).to_ascii_lowercase();
    b.contains("model name format")
        || (b.contains("model") && (b.contains("not found") || b.contains("no longer available") || b.contains("not supported")))
}

/// The best of the models Google lists for this key: a Gemini one that writes text
/// (`generateContent`), the lite "flash" first, then "flash", then any; never a preview, an
/// experiment, or one that speaks, draws or embeds.
pub fn pick_gemini_model(listing: &Value) -> Option<String> {
    let names: Vec<String> = listing["models"]
        .as_array()?
        .iter()
        .filter(|m| m["supportedGenerationMethods"].as_array().is_some_and(|a| a.iter().any(|x| x == "generateContent")))
        .filter_map(|m| m["name"].as_str())
        .map(|n| n.trim_start_matches("models/").to_string())
        .filter(|n| n.starts_with("gemini-"))
        .filter(|n| !["preview", "exp", "tts", "image", "live", "embedding", "audio", "thinking", "vision"].iter().any(|w| n.contains(w)))
        .collect();
    let best = |want: &dyn Fn(&str) -> bool| -> Option<String> {
        // The newest first: by the version's numbers in the name.
        let mut c: Vec<&String> = names.iter().filter(|n| want(n)).collect();
        c.sort_by_key(|n| std::cmp::Reverse(numbers(n)));
        c.first().map(|n| (*n).clone())
    };
    best(&|n| n.contains("flash-lite")).or_else(|| best(&|n| n.contains("flash"))).or_else(|| best(&|_| true))
}

fn numbers(s: &str) -> Vec<u32> {
    s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).filter_map(|p| p.parse().ok()).collect()
}

/// The models Google has for `key`, at `ask`'s address.
fn gemini_models(ask: &AiAsk, key: &str) -> Option<String> {
    let url = format!("{}/models?pageSize=1000", base(ask).ok()?);
    let resp = send(&Request::get(&url, ANSWER_MAX).header("x-goog-api-key", key.trim())).ok()?;
    if resp.status != 200 {
        return None;
    }
    pick_gemini_model(&serde_json::from_slice(&resp.body).ok()?)
}

/// Sends `ask`; a model the provider has retired is asked again once, as the model it names; a
/// Gemini model Google refuses, as the best one Google lists for this key.
fn send_ask(ask: &AiAsk, key: &str) -> Result<Response, String> {
    let contact = |e| crate::sayf!("Não foi possível contactar o serviço de IA: {e}" => "The AI service couldn't be reached: {e}");
    let resp = send(&request(ask, key)?).map_err(contact)?;
    let asked = model_name(ask.settings.provider, ask.settings.model());
    let other = suggested_model(&resp, &asked).or_else(|| {
        (ask.settings.provider == AiProvider::Gemini && model_refused(&resp)).then(|| gemini_models(ask, key)).flatten().filter(|m| *m != asked)
    });
    let Some(model) = other else { return Ok(resp) };
    log::info!("ai: the model {asked} was refused; asking {model}");
    let mut again = ask.clone();
    again.settings.model = model;
    send(&request(&again, key)?).map_err(contact)
}

/// Ask `ask` with `key`, waiting for the answer (on a thread of the caller's).
pub fn complete(ask: &AiAsk, key: &str) -> Result<String, String> {
    answer(ask.settings.provider, &send_ask(ask, key)?)
}

/// Ask `ask` (tools and all) with `key`, waiting for the model's turn (on a thread of the
/// caller's).
pub fn converse(ask: &AiAsk, key: &str) -> Result<AiReply, String> {
    reply(ask.settings.provider, &send_ask(ask, key)?)
}

#[cfg(test)]
mod tests {
    use promail_model::ai::{AiResult, AiSettings};

    use super::*;

    fn ask(provider: AiProvider) -> AiAsk {
        let mut a = AiAsk::new(AiSettings { provider, ..Default::default() }, "És um assistente.", "Olá");
        a.turns.push(AiTurn::assistant("Olá!"));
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
        assert_eq!(r.url, "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.5-flash-lite:generateContent");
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

    /// A conversation with a tool: asked, the model calls it, it gives back.
    fn with_tools(provider: AiProvider) -> AiAsk {
        let mut a = AiAsk::new(AiSettings { provider, ..Default::default() }, "Assistente.", "Procura a fatura");
        a.tools = vec![
            AiTool {
                name: "search_mail".into(),
                description: "Pesquisa".into(),
                parameters: json!({"type": "object", "properties": {"query": {"type": "string", "default": "x"}}, "required": ["query"], "additionalProperties": false}),
            },
            AiTool { name: "list_accounts".into(), description: "Contas".into(), parameters: json!({"type": "object", "properties": {}}) },
        ];
        let mut t = AiTurn::assistant("Vou procurar.");
        t.calls.push(AiCall { id: "c1".into(), name: "search_mail".into(), args: json!({"query": "fatura"}), signature: "sig".into() });
        a.turns.push(t);
        a.turns.push(AiTurn::results(vec![AiResult { id: "c1".into(), name: "search_mail".into(), content: r#"{"total":2}"#.into(), error: false }]));
        a
    }

    #[test]
    fn deepseek_is_openai_at_its_own_address() {
        let a = AiAsk::new(AiSettings { provider: AiProvider::DeepSeek, ..Default::default() }, "", "Olá");
        let r = request(&a, "sk-ds").unwrap();
        assert_eq!(r.url, "https://api.deepseek.com/chat/completions");
        assert_eq!(header(&r, "Authorization"), Some("Bearer sk-ds"));
        assert_eq!(body(&r)["model"], "deepseek-chat");
        assert_eq!(AiProvider::DeepSeek.key_page(), "https://platform.deepseek.com/api_keys");
        let r = request(&with_tools(AiProvider::DeepSeek), "k").unwrap();
        let b = body(&r);
        assert_eq!(b["tools"][0]["function"]["name"], "search_mail");
        assert_eq!(b["messages"][2]["tool_calls"][0]["function"]["arguments"], r#"{"query":"fatura"}"#);
        assert_eq!(b["messages"][3], json!({"role": "tool", "tool_call_id": "c1", "content": r#"{"total":2}"#}));
        let got = reply(
            AiProvider::DeepSeek,
            &ok(json!({"choices": [{"message": {"content": "", "tool_calls": [{"id": "call_9", "type": "function", "function": {"name": "read_message", "arguments": "{\"key\":\"a|INBOX|1\"}"}}]}}]})),
        )
        .unwrap();
        assert_eq!(
            got.calls,
            vec![AiCall { id: "call_9".into(), name: "read_message".into(), args: json!({"key": "a|INBOX|1"}), signature: String::new() }]
        );
        assert!(got.text.is_empty());
    }

    #[test]
    fn openai_tools_are_given_and_called() {
        let b = body(&request(&with_tools(AiProvider::OpenAi), "k").unwrap());
        assert_eq!(
            b["tools"][1],
            json!({"type": "function", "function": {"name": "list_accounts", "description": "Contas", "parameters": {"type": "object", "properties": {}}}})
        );
        assert_eq!(b["messages"][2]["role"], "assistant");
        assert_eq!(b["messages"][2]["content"], "Vou procurar.");
        assert_eq!(b["messages"].as_array().unwrap().len(), 4);
        let got = reply(
            AiProvider::OpenAi,
            &ok(json!({"choices": [{"message": {"content": null, "tool_calls": [
                {"id": "a", "type": "function", "function": {"name": "list_accounts", "arguments": ""}},
                {"id": "b", "type": "function", "function": {"name": "search_mail", "arguments": "not json"}}
            ]}}]})),
        )
        .unwrap();
        assert_eq!(got.calls[0].args, json!({}));
        assert_eq!(got.calls[1].args, json!("not json"));
    }

    #[test]
    fn anthropic_tools_are_given_and_called() {
        let b = body(&request(&with_tools(AiProvider::Anthropic), "k").unwrap());
        assert_eq!(b["tools"][0]["input_schema"]["required"], json!(["query"]));
        let m = b["messages"].as_array().unwrap();
        assert_eq!(m.len(), 3);
        assert_eq!(m[1]["content"][0], json!({"type": "text", "text": "Vou procurar."}));
        assert_eq!(m[1]["content"][1], json!({"type": "tool_use", "id": "c1", "name": "search_mail", "input": {"query": "fatura"}}));
        assert_eq!(m[2]["role"], "user");
        assert_eq!(m[2]["content"][0], json!({"type": "tool_result", "tool_use_id": "c1", "content": r#"{"total":2}"#, "is_error": false}));
        let got = reply(
            AiProvider::Anthropic,
            &ok(json!({"content": [{"type": "text", "text": "A mover."}, {"type": "tool_use", "id": "toolu_1", "name": "move_messages", "input": {"keys": ["x"], "folder": "Arquivo"}}], "stop_reason": "tool_use"})),
        )
        .unwrap();
        assert_eq!(got.text, "A mover.");
        assert_eq!(got.calls[0].id, "toolu_1");
        assert_eq!(got.calls[0].args["folder"], "Arquivo");
    }

    #[test]
    fn gemini_model_names_are_tidied() {
        assert_eq!(model_name(AiProvider::Gemini, " models/Gemini-3.5-Flash-Lite "), "gemini-3.5-flash-lite");
        assert_eq!(model_name(AiProvider::Gemini, "gemini 3.5 flash"), "gemini-3.5-flash");
        assert_eq!(model_name(AiProvider::Gemini, "gemini-3.5-flash:generateContent"), "gemini-3.5-flash");
        assert_eq!(model_name(AiProvider::OpenAi, " gpt-4o-mini "), "gpt-4o-mini");
        let mut a = ask(AiProvider::Gemini);
        a.settings.model = "models/Gemini-3.5-Flash".into();
        let r = request(&a, "k").unwrap();
        assert_eq!(r.url, "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.5-flash:generateContent");
        let refused = |b: &str| model_refused(&Response { status: 404, headers: Vec::new(), body: b.as_bytes().to_vec() });
        assert!(refused(r#"{"error":{"code":404,"message":"GenerateContentRequest.model: unexpected model name format"}}"#));
        assert!(refused(r#"{"error":{"message":"models/x is not found for API version v1beta"}}"#));
        assert!(!refused(r#"{"error":{"message":"API key not valid"}}"#));
        let listing = json!({"models": [
            {"name": "models/gemini-3.0-flash", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/gemini-3.5-flash-lite-preview", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/gemini-3.5-flash-lite", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/gemini-3.1-flash-lite", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/text-embedding-9", "supportedGenerationMethods": ["embedContent"]}
        ]});
        assert_eq!(pick_gemini_model(&listing).as_deref(), Some("gemini-3.5-flash-lite"));
        assert_eq!(
            pick_gemini_model(&json!({"models": [{"name": "models/gemini-3.0-pro", "supportedGenerationMethods": ["generateContent"]}]})).as_deref(),
            Some("gemini-3.0-pro")
        );
        assert_eq!(pick_gemini_model(&json!({})), None);
    }

    #[test]
    fn gemini_tools_are_given_and_called() {
        let b = body(&request(&with_tools(AiProvider::Gemini), "k").unwrap());
        let decl = &b["tools"][0]["functionDeclarations"];
        assert_eq!(decl[0]["parameters"], json!({"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}));
        assert!(decl[1].get("parameters").is_none(), "{decl}");
        let c = b["contents"].as_array().unwrap();
        assert_eq!(c[1]["role"], "model");
        assert_eq!(c[1]["parts"][1], json!({"functionCall": {"name": "search_mail", "args": {"query": "fatura"}}, "thoughtSignature": "sig"}));
        assert_eq!(c[2]["parts"][0], json!({"functionResponse": {"name": "search_mail", "response": {"result": {"total": 2}}}}));
        let got = reply(
            AiProvider::Gemini,
            &ok(json!({"candidates": [{"content": {"role": "model", "parts": [
                {"functionCall": {"name": "list_events", "args": {"from": "2026-12-05"}}, "thoughtSignature": "s2"},
                {"functionCall": {"name": "list_accounts", "args": {}}}
            ]}}]})),
        )
        .unwrap();
        assert_eq!(got.calls.len(), 2);
        assert_eq!(got.calls[0].signature, "s2");
        assert_ne!(got.calls[0].id, got.calls[1].id);
        assert!(reply(AiProvider::Gemini, &ok(json!({"candidates": [{"finishReason": "MALFORMED_FUNCTION_CALL"}]}))).is_err());
    }

    /// The MCP server's schemas the assistant reuses: a value that may be null, a list that
    /// doesn't say what it holds; Gemini is given what it takes.
    #[test]
    fn gemini_schemas_have_no_null_type_and_lists_say_what_they_hold() {
        let schema = json!({"type": "object", "properties": {
            "new": {"anyOf": [{"type": "string"}, {"type": "null"}], "description": "x"},
            "phones": {"type": "array", "description": "y"},
            "reminder": {"anyOf": [{"type": "integer"}, {"type": "string"}]}
        }, "additionalProperties": false});
        let g = gemini_schema(&schema, 0);
        assert_eq!(g["properties"]["new"], json!({"type": "string", "nullable": true, "description": "x"}));
        assert_eq!(g["properties"]["phones"]["items"], json!({"type": "string"}));
        assert_eq!(g["properties"]["reminder"]["anyOf"].as_array().map(Vec::len), Some(2));
        assert!(g.get("additionalProperties").is_none());
    }

    /// Found in use: Google retired gemini-2.5-flash for new keys and named its successor in
    /// the 404; the successor is asked instead.
    #[test]
    fn a_retired_model_is_asked_again_as_the_one_named() {
        let r = |status: u16, body: &str| Response { status, headers: Vec::new(), body: body.as_bytes().to_vec() };
        let google = r#"{"error":{"code":404,"message":"This model models/gemini-2.5-flash is no longer available to new users. Please update your code to use models/gemini-3.5-flash-lite for the latest features and improvements."}}"#;
        assert_eq!(super::suggested_model(&r(404, google), "gemini-2.5-flash").as_deref(), Some("gemini-3.5-flash-lite"));
        assert_eq!(super::suggested_model(&r(404, google), "gemini-3.5-flash-lite"), None, "not the one asked for again");
        assert_eq!(super::suggested_model(&r(401, google), "x"), None);
        assert_eq!(super::suggested_model(&r(404, r#"{"error":{"message":"Not found"}}"#), "x"), None);
        assert_eq!(super::suggested_model(&r(404, "please use the new API"), "x"), None);
    }
}
