//! Connecting an AI assistant to MailCraft's MCP server (File › Options › AI agents): the entry
//! that starts it (`mailcraft-cli mcp`), as Claude Desktop, Cursor, VS Code and Claude Code take
//! it, and Claude Desktop's settings file with it added, everything else in it kept. Nothing here
//! asks the network.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// The name the assistant knows MailCraft's server by.
pub const SERVER_NAME: &str = "promail";

/// The command-line program beside the app `app_exe` (`mailcraft.exe` → `mailcraft-cli.exe`):
/// where it's installed, else the first of the usual names there is beside it.
pub fn cli_beside(app_exe: &Path) -> PathBuf {
    let dir = app_exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let ext = app_exe.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let stem = app_exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let own = dir.join(format!("{stem}-cli{ext}"));
    if own.is_file() {
        return own;
    }
    ["promail-cli", "mailcraft-cli"].iter().map(|n| dir.join(format!("{n}{ext}"))).find(|p| p.is_file()).unwrap_or(own)
}

/// The server's entry in an assistant's settings: the program, and `mcp`.
pub fn server_entry(cli: &Path) -> Value {
    json!({"command": cli.to_string_lossy(), "args": ["mcp"]})
}

/// The settings to copy into an assistant's (Cursor, VS Code, Claude Desktop…): `mcpServers`
/// with MailCraft's entry.
pub fn config_snippet(cli: &Path) -> String {
    let v = json!({"mcpServers": {SERVER_NAME: server_entry(cli)}});
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// The command that adds MailCraft to Claude Code.
pub fn claude_code_command(cli: &Path) -> String {
    format!("claude mcp add {SERVER_NAME} -- \"{}\" mcp", cli.display())
}

/// Claude Desktop's settings file: `%APPDATA%\Claude` on Windows, Application Support on a Mac,
/// `~/.config/Claude` elsewhere. `None` when the system names no such place.
pub fn claude_desktop_config() -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library").join("Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))?
    };
    Some(dir.join("Claude").join("claude_desktop_config.json"))
}

/// Claude Desktop's settings `existing` (none: no file yet) with MailCraft's entry put in
/// `mcpServers`, everything else kept. Settings that aren't a JSON object, or whose
/// `mcpServers` isn't one, are refused rather than written over.
pub fn merged_config(existing: Option<&str>, cli: &Path) -> Result<String, String> {
    let mut root = match existing.map(str::trim).filter(|t| !t.is_empty()) {
        Some(text) => match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(o)) => o,
            Ok(_) => return Err("the file isn't a JSON object".into()),
            Err(e) => return Err(format!("the file isn't JSON that can be read ({e})")),
        },
        None => Map::new(),
    };
    let servers = root.entry("mcpServers").or_insert_with(|| Value::Object(Map::new()));
    let Value::Object(servers) = servers else { return Err("its mcpServers isn't a JSON object".into()) };
    servers.insert(SERVER_NAME.into(), server_entry(cli));
    let mut text = serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| e.to_string())?;
    text.push('\n');
    Ok(text)
}

/// Whether Claude Desktop's settings at `path` start MailCraft's server with `cli` already.
pub fn connected(path: &Path, cli: &Path) -> bool {
    let read = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    read.is_some_and(|v| v["mcpServers"][SERVER_NAME] == server_entry(cli))
}

/// Put MailCraft's entry in Claude Desktop's settings at `path` ([`merged_config`]): the file as
/// it was kept beside it (`.bak`), the new one written whole before it takes the old one's place.
pub fn connect_claude_desktop(path: &Path, cli: &Path) -> Result<(), String> {
    let shown = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let existing = match std::fs::read_to_string(path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(shown(&e)),
    };
    let text = merged_config(existing.as_deref(), cli).map_err(|e| shown(&e))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| shown(&e))?;
    }
    if let Some(old) = &existing {
        std::fs::write(path.with_extension("json.bak"), old).map_err(|e| shown(&e))?;
    }
    let new = path.with_extension("json.new");
    std::fs::write(&new, text).map_err(|e| shown(&e))?;
    std::fs::rename(&new, path).map_err(|e| {
        let _ = std::fs::remove_file(&new);
        shown(&e)
    })
}
