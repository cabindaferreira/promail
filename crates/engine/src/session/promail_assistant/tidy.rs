//! What passes between the assistant's model and the chat, made tidy both ways:
//! - what a tool read goes to the model short and clean ([`for_model`]): the fields it needs to
//!   answer and to act (the keys), not the program's own (servers, Unix seconds, flags off), and a
//!   message's text without the HTML left over, the quoted replies under it or its signature;
//! - what the model says comes to the user as words ([`clean_answer`]): no thinking, no tool calls
//!   written as text, no JSON the model copied from what its tools gave;
//! - a model that writes its tool calls as text, not as calls (some compatible ones, DeepSeek's
//!   when it slips), has them read ([`text_calls`]) so the loop goes on.

use mailcraft_model::ai::AiCall;
use serde_json::{Map, Value, json};

/// The most characters of a message's text the model is given.
pub const BODY_MAX: usize = 6_000;
/// The most characters of a message's preview in a list.
const PREVIEW_MAX: usize = 160;
/// The most characters of any other text in what a tool gives.
const TEXT_MAX: usize = 1_500;
/// The most folders of an account listed.
const FOLDERS_MAX: usize = 80;

/// `s` cut at `max` characters, with `…` when it was longer.
pub fn cut(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

/// One line: its whitespace made single spaces.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What tool `tool` gave, as the model is told it: the fields it needs, short.
pub fn for_model(tool: &str, v: &Value) -> Value {
    match tool {
        "search_mail" | "list_messages" => {
            let mut out = Map::new();
            for k in ["query", "found", "total", "folder"] {
                if let Some(x) = v.get(k).filter(|x| !x.is_null()) {
                    out.insert(k.into(), x.clone());
                }
            }
            let list: Vec<Value> = v["messages"].as_array().into_iter().flatten().map(summary).collect();
            if v.get("found").is_none() && v.get("total").is_none() {
                out.insert("found".into(), json!(list.len()));
            }
            out.insert("messages".into(), Value::Array(list));
            Value::Object(out)
        }
        "read_message" => message(v),
        "list_accounts" => Value::Array(v.as_array().into_iter().flatten().map(account).collect()),
        "everything_with" => {
            let mut v = v.clone();
            if let Some(threads) = v.get_mut("conversations").and_then(Value::as_array_mut) {
                threads.truncate(30);
                for t in threads {
                    if let Some(ms) = t.get_mut("messages").and_then(Value::as_array_mut) {
                        ms.truncate(10);
                        for m in ms.iter_mut() {
                            *m = summary(m);
                        }
                    }
                }
            }
            for k in ["files", "links", "meetings", "people"] {
                if let Some(a) = v.get_mut(k).and_then(Value::as_array_mut) {
                    a.truncate(30);
                }
            }
            prune(&v, 0).unwrap_or(Value::Null)
        }
        "list_events" => {
            let events: Vec<Value> = v["events"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| {
                    let mut e = e.clone();
                    if let Some(o) = e.as_object_mut() {
                        for k in ["start", "end", "showAs", "busyOnly", "account"] {
                            o.remove(k);
                        }
                        if o.get("calendarId") == o.get("calendar") {
                            o.remove("calendarId");
                        }
                        if o.get("recurring") != Some(&json!(true)) {
                            o.remove("occurrence");
                        }
                        if let Some(n) = o.get("notes").and_then(Value::as_str) {
                            let n = cut(&clean_body(n, 600), 600);
                            o.insert("notes".into(), json!(n));
                        }
                    }
                    prune(&e, 0).unwrap_or(Value::Null)
                })
                .collect();
            json!({"events": events})
        }
        _ => prune(v, 0).unwrap_or_else(|| json!({"ok": true})),
    }
}

/// A message in a list, as the model needs it.
fn summary(m: &Value) -> Value {
    let mut o = Map::new();
    let s = |k: &str| m.get(k).and_then(Value::as_str).unwrap_or_default();
    o.insert("key".into(), json!(s("key")));
    o.insert("from".into(), json!(s("from")));
    if !s("to").is_empty() {
        o.insert("to".into(), json!(cut(s("to"), 120)));
    }
    o.insert("subject".into(), json!(s("subject")));
    o.insert("when".into(), json!(s("when")));
    let folder = if s("folderName").is_empty() { s("folder") } else { s("folderName") };
    o.insert("folder".into(), json!(folder));
    for k in ["unread", "flagged", "attachments"] {
        if m.get(k) == Some(&json!(true)) {
            o.insert(k.into(), json!(true));
        }
    }
    let preview = one_line(&clean_body(s("preview"), PREVIEW_MAX * 2));
    if !preview.is_empty() {
        o.insert("preview".into(), json!(cut(&preview, PREVIEW_MAX)));
    }
    Value::Object(o)
}

/// A message read, as the model needs it: its text clean.
fn message(v: &Value) -> Value {
    if v.get("text").is_none() {
        // Not downloaded: its summary.
        let mut s = summary(v);
        s["downloaded"] = json!(false);
        return s;
    }
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
    let mut o = Map::new();
    for k in ["key", "from", "to", "cc", "when", "subject"] {
        if !s(k).is_empty() {
            o.insert(k.into(), json!(cut(s(k), 400)));
        }
    }
    o.insert("text".into(), json!(clean_body(s("text"), BODY_MAX)));
    let files: Vec<Value> = v["attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .take(30)
        .map(|a| json!({"name": a["name"], "size": a["size"]}))
        .collect();
    if !files.is_empty() {
        o.insert("attachments".into(), Value::Array(files));
    }
    if v.get("unread") == Some(&json!(true)) {
        o.insert("unread".into(), json!(true));
    }
    Value::Object(o)
}

/// An account as the model needs it: its address and folders, not its servers.
fn account(a: &Value) -> Value {
    let folders: Vec<Value> = a["folders"]
        .as_array()
        .into_iter()
        .flatten()
        .take(FOLDERS_MAX)
        .map(|f| {
            let mut o = Map::new();
            o.insert("path".into(), f["path"].clone());
            if f["name"] != f["path"] {
                o.insert("name".into(), f["name"].clone());
            }
            if let Some(r) = f["role"].as_str().filter(|r| !r.is_empty() && *r != "none") {
                o.insert("role".into(), json!(r));
            }
            if f["unread"].as_u64().is_some_and(|n| n > 0) {
                o.insert("unread".into(), f["unread"].clone());
            }
            if let Some(t) = f["total"].as_u64() {
                o.insert("total".into(), json!(t));
            }
            Value::Object(o)
        })
        .collect();
    let mut o = json!({"account": a["account"], "email": a["email"], "name": a["name"], "folders": folders});
    if let Some(addr) = a["addresses"].as_array().filter(|x| x.len() > 1) {
        o["addresses"] = Value::Array(addr.iter().map(|x| x["address"].clone()).collect());
    }
    o
}

/// `v` without what says nothing (nulls, empty texts and lists, `false`), its long texts cut.
pub fn prune(v: &Value, depth: usize) -> Option<Value> {
    if depth > 12 {
        return None;
    }
    match v {
        Value::Null | Value::Bool(false) => None,
        Value::String(s) if s.trim().is_empty() => None,
        Value::String(s) => Some(json!(cut(s, TEXT_MAX))),
        Value::Array(a) => {
            let a: Vec<Value> = a.iter().take(200).filter_map(|x| prune(x, depth + 1)).collect();
            (!a.is_empty()).then_some(Value::Array(a))
        }
        Value::Object(o) => {
            let o: Map<String, Value> = o.iter().filter_map(|(k, x)| prune(x, depth + 1).map(|x| (k.clone(), x))).collect();
            (!o.is_empty()).then_some(Value::Object(o))
        }
        other => Some(other.clone()),
    }
}

/// Whether `line` starts what a reply quotes of the message before it ("On … wrote:", "Em …
/// escreveu:", an Outlook header block, a forwarded or original message's rule).
fn quote_starts(lines: &[&str], i: usize) -> bool {
    let l = lines[i].trim();
    let lower = l.to_lowercase();
    if lower.starts_with("-----original message")
        || lower.starts_with("-----mensagem original")
        || lower.starts_with("----- original message")
        || lower.starts_with("________________________________")
    {
        return true;
    }
    let wrote = |s: &str| {
        let s = s.trim_end();
        (s.starts_with("on ") && s.ends_with("wrote:"))
            || (s.starts_with("em ") && (s.ends_with("escreveu:") || s.ends_with("escreveu :")))
            || (s.starts_with("le ") && s.ends_with("a écrit :"))
            || (s.starts_with("el ") && s.ends_with("escribió:"))
    };
    if wrote(&lower) {
        return true;
    }
    // "On Mon, … <a@b>" and "wrote:" on the next line.
    if (lower.starts_with("on ") || lower.starts_with("em ")) && lines.get(i + 1).is_some_and(|n| wrote(&format!("{lower} {}", n.trim().to_lowercase())))
    {
        return true;
    }
    // From:/De: then Sent:/Enviado: within the next lines.
    if lower.starts_with("from:") || lower.starts_with("de:") {
        return lines.iter().skip(i + 1).take(3).any(|n| {
            let n = n.trim().to_lowercase();
            ["sent:", "enviado:", "enviada:", "date:", "data:", "enviado em:"].iter().any(|p| n.starts_with(p))
        });
    }
    false
}

/// A message's text as the model reads it: no quoted replies, no signature, no long links, its
/// blank lines few, cut at `max` characters.
pub fn clean_body(text: &str, max: usize) -> String {
    let text = text.replace("\r\n", "\n").replace('\u{a0}', " ");
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut omitted = false;
    for i in 0..lines.len() {
        let l = lines[i];
        if l.trim_start().starts_with('>') {
            omitted = true;
            continue;
        }
        if quote_starts(&lines, i) {
            omitted = true;
            break;
        }
        // A signature's rule.
        if l == "-- " || l == "--" {
            break;
        }
        out.push(links(l.trim_end()));
    }
    // Few blank lines.
    let mut tidy = String::with_capacity(text.len().min(max + 64));
    let mut blank = 0;
    for l in out {
        if l.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        tidy.push_str(&l);
        tidy.push('\n');
    }
    let mut tidy = tidy.trim().to_string();
    if tidy.chars().count() > max {
        tidy = tidy.chars().take(max).collect();
        tidy.push_str(" […texto cortado]");
    }
    if omitted && !tidy.is_empty() {
        tidy.push_str("\n[mensagens anteriores citadas omitidas]");
    }
    tidy
}

/// Long links in `line` made short (their site and `…`): `<https://…>` as HTML mail's text has
/// them, and bare ones.
fn links(line: &str) -> String {
    if !line.contains("http") {
        return line.to_string();
    }
    line.split(' ')
        .map(|w| {
            let bare = w.trim_matches(|c| matches!(c, '<' | '>' | '(' | ')' | '[' | ']'));
            if (bare.starts_with("http://") || bare.starts_with("https://")) && bare.len() > 60 {
                let rest = bare.split_once("://").map_or(bare, |x| x.1);
                let site = rest.split('/').next().unwrap_or(rest);
                format!("{site}/…")
            } else {
                w.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Tags whose content is the model's working, never the answer.
const HIDDEN_TAGS: &[&str] = &[
    "think",
    "thinking",
    "reasoning",
    "thought",
    "tool_call",
    "tool_calls",
    "toolcall",
    "function_call",
    "function_calls",
    "functioncall",
    "tool_result",
    "tool_response",
    "tool_code",
    "tool_output",
    "invoke",
];

/// `text` without the `<tag>…</tag>` blocks of [`HIDDEN_TAGS`] (one not closed: to its end).
fn without_tags(text: &str) -> String {
    let mut s = text.to_string();
    for tag in HIDDEN_TAGS {
        loop {
            let lower = s.to_lowercase();
            let open = format!("<{tag}");
            let Some(i) = lower.find(&open) else { break };
            // `<think>` or `<think …>`, not `<thinker>`.
            let after = lower[i + open.len()..].chars().next();
            if !matches!(after, Some('>' | ' ' | '\n' | '/')) {
                break;
            }
            let close = format!("</{tag}>");
            let end = lower[i..].find(&close).map_or(s.len(), |j| i + j + close.len());
            s.replace_range(i..end, "");
        }
    }
    // A closing tag left alone (the opening one was in a part not given): what's before it was
    // the thinking.
    for tag in ["think", "thinking", "reasoning"] {
        let close = format!("</{tag}>");
        if let Some(i) = s.to_lowercase().find(&close) {
            s.replace_range(..i + close.len(), "");
        }
    }
    s
}

/// `text` without special tokens some models leak (`<｜tool▁calls▁begin｜>…`, `<|im_end|>`),
/// and the tool calls between DeepSeek's.
fn without_tokens(text: &str) -> String {
    let mut s = text.to_string();
    // DeepSeek's calls written out: all of it goes.
    if let Some(i) = s.find("<｜tool▁calls▁begin｜>").or_else(|| s.find("<｜tool▁call▁begin｜>")) {
        let end = s.find("<｜tool▁calls▁end｜>").map_or(s.len(), |j| j + "<｜tool▁calls▁end｜>".len());
        if end > i {
            s.replace_range(i..end, "");
        } else {
            s.truncate(i);
        }
    }
    for (open, close) in [("<｜", "｜>"), ("<|", "|>")] {
        while let Some(i) = s.find(open) {
            let Some(j) = s[i..].find(close) else { break };
            if j > 60 {
                break;
            }
            s.replace_range(i..i + j + close.len(), "");
        }
    }
    s
}

/// Whether `v` (JSON the model wrote) is a tool call or what a tool gave, not something for the
/// user.
fn tool_json(v: &Value) -> bool {
    let has = |o: &Map<String, Value>, k: &str| o.contains_key(k);
    match v {
        Value::Object(o) => {
            (has(o, "name") && (has(o, "arguments") || has(o, "parameters") || has(o, "args") || has(o, "input")))
                || has(o, "tool")
                || has(o, "function")
                || has(o, "tool_calls")
                || has(o, "functionCall")
                || has(o, "key")
                || has(o, "messages")
                || has(o, "found")
                || has(o, "events")
                || has(o, "result")
                || has(o, "error")
        }
        Value::Array(a) => a.first().is_some_and(tool_json),
        _ => false,
    }
}

/// The code blocks of `text` that are tool calls or what tools gave (JSON of theirs, Gemini's
/// `tool_code`, `print(default_api.…)`) taken out; other code (a CSV the user asked for) stays.
fn without_tool_code(text: &str, tools: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("```") {
        let Some(j) = rest[i + 3..].find("```") else { break };
        let block = &rest[i + 3..i + 3 + j];
        let (info, code) = block.split_once('\n').unwrap_or((block, ""));
        let info = info.trim().to_ascii_lowercase();
        let parsed = serde_json::from_str::<Value>(code.trim()).ok();
        let toolish = info.starts_with("tool")
            || info == "function_call"
            || code.contains("default_api.")
            || parsed.as_ref().is_some_and(tool_json)
            || (info.is_empty() || info == "json") && parsed.is_none() && looks_like_call(code, tools);
        out.push_str(&rest[..i]);
        if !toolish {
            out.push_str(&rest[i..i + 3 + j + 3]);
        }
        rest = &rest[i + 3 + j + 3..];
    }
    out.push_str(rest);
    // Lines that are a call or JSON on their own.
    out.lines()
        .filter(|l| {
            let t = l.trim();
            if t.starts_with('{') || t.starts_with('[') {
                return !serde_json::from_str::<Value>(t).ok().as_ref().is_some_and(tool_json);
            }
            !looks_like_call(t, tools)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `s` is a tool's call written as code: `search_mail(query="…")`,
/// `print(default_api.search_mail(…))`.
fn looks_like_call(s: &str, tools: &[&str]) -> bool {
    let t = s.trim().trim_start_matches("print(").trim_start_matches("default_api.");
    tools.iter().any(|name| t.starts_with(name) && t[name.len()..].trim_start().starts_with('(') && t.trim_end().ends_with(')'))
}

/// What the model said, as the user is shown it: no thinking, no tool calls or results written
/// as text, its blank lines few. `tools`: the tools' names.
pub fn clean_answer(text: &str, tools: &[&str]) -> String {
    let s = without_tokens(&without_tags(text));
    let s = without_tool_code(&s, tools);
    let mut out = String::with_capacity(s.len());
    let mut blank = 0;
    for l in s.lines() {
        if l.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(l.trim_end());
        out.push('\n');
    }
    out.trim().to_string()
}

/// The tool calls the model wrote as text (when it made none as calls): `<tool_call>{…}`, a JSON
/// `{"name": …, "arguments": …}` in a code block or on its own, DeepSeek's written out. Only
/// calls of `tools`.
pub fn text_calls(text: &str, tools: &[&str]) -> Vec<AiCall> {
    let mut calls = Vec::new();
    let mut push = |name: &str, args: Value| {
        if tools.contains(&name) && calls.len() < 8 {
            let args = match args {
                Value::String(s) => serde_json::from_str(&s).unwrap_or_else(|_| json!({})),
                Value::Object(_) => args,
                _ => json!({}),
            };
            calls.push(AiCall { id: format!("text_{}", calls.len()), name: name.to_string(), args, signature: String::new() });
        }
    };
    // DeepSeek's: `<｜tool▁sep｜>name` then the arguments' JSON.
    if text.contains("<｜tool▁sep｜>") {
        for part in text.split("<｜tool▁sep｜>").skip(1) {
            let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            let args = part.find('{').and_then(|i| first_json(&part[i..]).map(|x| x.0)).unwrap_or_else(|| json!({}));
            push(&name, args);
        }
        return calls;
    }
    let mut at = 0;
    while let Some(i) = text[at..].find('{') {
        let start = at + i;
        match first_json(&text[start..]) {
            Some((v, len)) => {
                if let Some(o) = v.as_object() {
                    let f = o.get("function").and_then(Value::as_object).unwrap_or(o);
                    let name = f.get("name").or_else(|| o.get("tool")).and_then(Value::as_str).unwrap_or_default();
                    let args = ["arguments", "parameters", "args", "input"].iter().find_map(|k| f.get(*k).or_else(|| o.get(*k))).cloned();
                    if !name.is_empty() {
                        push(name, args.unwrap_or_else(|| json!({})));
                    }
                }
                at = start + len;
            }
            None => at = start + 1,
        }
    }
    calls
}

/// The JSON value `s` starts with, and how long it is.
fn first_json(s: &str) -> Option<(Value, usize)> {
    let mut it = serde_json::Deserializer::from_str(s).into_iter::<Value>();
    let v = it.next()?.ok()?;
    Some((v, it.byte_offset()))
}

/// `text` with the message keys of `known` it names bare (`chave: work:1:2:INBOX`, in
/// backticks) written `[[key]]`, as the chat makes links of.
pub fn link_keys<'a>(text: &str, known: impl Iterator<Item = &'a String>) -> String {
    let mut s = text.to_string();
    let mut keys: Vec<&String> = known.filter(|k| text.contains(k.as_str())).collect();
    // The longest first: one key that starts another.
    keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    let key_char = |c: char| c.is_alphanumeric() || matches!(c, ':' | '/' | '.' | '-' | '_' | '@');
    for k in keys {
        let mut out = String::with_capacity(s.len() + 8);
        let mut rest = s.as_str();
        while let Some(i) = rest.find(k.as_str()) {
            let before = &rest[..i];
            let after = &rest[i + k.len()..];
            let boundary = !before.chars().next_back().is_some_and(key_char) && !after.chars().next().is_some_and(key_char);
            let linked = before.ends_with("[[") || before.ends_with("[[ ");
            if boundary && !linked {
                let before = before.strip_suffix('`').unwrap_or(before);
                out.push_str(before);
                out.push_str("[[");
                out.push_str(k);
                out.push_str("]]");
                rest = after.strip_prefix('`').unwrap_or(after);
            } else {
                out.push_str(&rest[..i + k.len()]);
                rest = after;
            }
        }
        out.push_str(rest);
        s = out;
    }
    s
}
