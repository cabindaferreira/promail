//! Issue #255: `mailcraft-cli mcp`, MailCraft's MCP server, on the sample mailbox with no MailCraft
//! open: the MCP lifecycle, the tools listed, the mail read, and what only the open window does
//! refused with what to do, or the window started for it (a launcher standing in for the app,
//! and a control channel of its own standing in for the window).

use std::sync::{Arc, Mutex};

use super::*;

/// A launcher that starts nothing, but counts, and may stand a window up when asked.
#[derive(Clone, Default)]
struct Mock {
    starts: Arc<Mutex<Vec<Option<PathBuf>>>>,
    window: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Launcher for Mock {
    fn start(&mut self, data: Option<&Path>) -> Result<(), String> {
        self.starts.lock().unwrap().push(data.map(Path::to_path_buf));
        if let Some(w) = &self.window {
            w();
        }
        Ok(())
    }
    fn ended(&mut self) -> bool {
        false
    }
}

/// The server's tools on `root`, MailCraft started by `mock`, not waited for long.
fn tools_with(root: &Path, files: &Path, mock: &Mock) -> MailTools {
    let mut t = MailTools::new(root.to_path_buf(), files.to_path_buf());
    t.launcher = Box::new(mock.clone());
    t.start_wait = Duration::from_millis(400);
    t
}

/// The sample mailbox in a data folder of its own, and its files' folder.
fn sample(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("mailcraft-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let files = root.join(mailcraft_engine::store::location::FILES_FOLDER);
    let store = crate::open_store(&root, &files).unwrap();
    let c = crate::clock();
    mailcraft_engine::sample::seed_if_empty_at(&store, c.now, i64::from(c.offset)).unwrap();
    (root, files)
}

fn call(id: u64, name: &str, args: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}}).to_string()
}

/// The text a tool's result holds, and whether it's an error.
fn text(reply: &Value) -> (String, bool) {
    let r = &reply["result"];
    (r["content"][0]["text"].as_str().unwrap_or_default().to_string(), r["isError"] == true)
}

#[test]
fn the_mcp_server_reads_the_data_folder_without_mailcraft_open() {
    let (root, files) = sample("read");
    settings(&root, json!({"agents": true}));
    let mut server = Server::new(INFO, tools_with(&root, &files, &Mock::default()));
    let mut ask = |line: String| -> Value { serde_json::from_str(&server.handle_line(&line).unwrap_or_default()).unwrap_or(Value::Null) };
    let init = ask(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}}).to_string());
    assert_eq!(init["result"]["serverInfo"]["name"], "mailcraft", "{init}");
    let listed = ask(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}).to_string());
    let tools: Vec<&str> = listed["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for name in [
        "list_accounts",
        "search_mail",
        "read_message",
        "list_events",
        "everything_with",
        "execute_command",
        "list_commands",
        "inspect",
        "screenshot",
    ] {
        assert!(tools.contains(&name), "{name}: {tools:?}");
    }
    let (found, error) = text(&ask(call(3, "search_mail", json!({"query": "ambience"}))));
    assert!(!error && found.contains("Sound mix, version 3"), "{found}");
    assert!(!text(&ask(call(4, "list_events", json!({})))).1);
    // Only the open window runs a command, once the user allows it: said what to do.
    let (said, error) = text(&ask(call(5, "execute_command", json!({"command": "mail.flag"}))));
    assert!(error && said.contains("File › Options › AI agents"), "{said}");
    let (said, error) = text(&ask(call(6, "screenshot", json!({}))));
    assert!(error && said.contains("AI agents"), "{said}");
    assert!(text(&ask(call(7, "read_message", json!({"key": "nonsense"})))).1);
    // Arguments a tool doesn't have: refused before anything runs.
    let wrong = ask(call(8, "search_mail", json!({"query": "x", "nonsense": 1})));
    assert!(wrong.get("error").is_some() || text(&wrong).1, "{wrong}");
    let _ = std::fs::remove_dir_all(&root);
}

/// MailCraft's settings, `ui.json` in the data folder as the app writes it.
fn settings(root: &Path, prefs: Value) {
    std::fs::write(root.join("ui.json"), json!({"prefs": prefs}).to_string()).unwrap();
}

#[test]
fn agents_are_let_in_as_mailcrafts_settings_say() {
    let (root, files) = sample("consent");
    let mut tools = tools_with(&root, &files, &Mock::default());
    let refused = |tools: &mut MailTools| tools.run("list_accounts", &json!({})).unwrap_err();
    assert_eq!(refused(&mut tools), NOT_LET_IN, "no settings: nothing read");
    settings(&root, json!({"agents": false}));
    assert_eq!(refused(&mut tools), NOT_LET_IN);
    std::fs::write(root.join("ui.json"), "not json").unwrap();
    assert_eq!(refused(&mut tools), NOT_LET_IN, "unreadable: nothing read");
    settings(&root, json!({"agents": true}));
    assert!(tools.run("list_accounts", &json!({})).is_ok());
    // Which accounts are kept from agents can't be read: refused, not taken as none kept.
    settings(&root, json!({"agents": true, "agentsHidden": 5}));
    assert!(refused(&mut tools).contains("couldn't be read"));
    // Another setting this version can't read is no reason to refuse.
    settings(&root, json!({"agents": true, "density": {"from": "the future"}}));
    assert!(tools.run("list_accounts", &json!({})).is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

/// With MailCraft closed, an account the user keeps from agents stays kept: the settings are read
/// before each call.
#[test]
fn an_account_kept_from_agents_stays_kept_with_mailcraft_closed() {
    let (root, files) = sample("kept");
    settings(&root, json!({"agents": true, "agentsHidden": ["sample"]}));
    let mut tools = tools_with(&root, &files, &Mock::default());
    assert_eq!(tools.run("list_accounts", &json!({})).unwrap(), json!([]));
    assert_eq!(tools.run("search_mail", &json!({"query": "from:ana"})).unwrap()["found"], 0);
    assert!(tools.run("list_messages", &json!({"account": "sample"})).is_err());
    settings(&root, json!({"agents": true}));
    assert!(tools.run("search_mail", &json!({"query": "from:ana"})).unwrap()["found"].as_u64().unwrap() > 0);
    let _ = std::fs::remove_dir_all(&root);
}

/// An assistant stays connected all day: between its calls, the data folder is free for
/// MailCraft to open, as it does at its start.
#[test]
fn the_data_folder_is_let_go_after_each_call() {
    let (root, files) = sample("let-go");
    settings(&root, json!({"agents": true}));
    let mut tools = tools_with(&root, &files, &Mock::default());
    assert!(tools.run("search_mail", &json!({"query": "ambience"})).unwrap()["found"].as_u64().unwrap() > 0);
    // MailCraft's store, as it opens at its start, and the account's mail in it (a data file is
    // opened as it's first read). A data file being sealed as the call ended is let go of a
    // moment later, as after any `mailcraft-cli` command; never held until the next call.
    let opens = || {
        let app = Store::packed(&root, &files).unwrap();
        app.load_folders("sample").is_ok().then_some(app)
    };
    let mut app = opens();
    for _ in 0..100 {
        if app.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        app = opens();
    }
    let app = app.expect("MailCraft opens its mail after an agent's call");
    // And while MailCraft has it, a call says so, rather than reading under it.
    let said = tools.run("search_mail", &json!({"query": "ambience"})).unwrap_err();
    assert!(said.contains("MailCraft has its data folder open"), "{said}");
    drop(app);
    // Calls one after another, each opening the folder afresh.
    for _ in 0..5 {
        assert!(tools.run("list_messages", &json!({"limit": 1})).is_ok());
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// An organisation that turns AI agents off (issue #245) is followed with MailCraft closed too,
/// whatever the person's own setting says.
#[test]
fn an_organisation_turning_agents_off_is_followed_here() {
    let (root, files) = sample("org-off");
    settings(&root, json!({"agents": true}));
    let mut tools = tools_with(&root, &files, &Mock::default());
    let locked = json!({"settings": {"agents": {"value": false, "locked": true}}});
    tools.organisation = mailcraft_engine::policy::Organisation::from_sources(vec![("test".into(), locked, true)]);
    assert_eq!(tools.run("list_accounts", &json!({})).unwrap_err(), NOT_LET_IN);
    // A profile that leaves them on is read, and nothing of it written by a call that reads.
    let signature = json!({"signature": {"name": "Studio", "text": "{name}, Studio", "locked": true}});
    tools.organisation = mailcraft_engine::policy::Organisation::from_sources(vec![("test".into(), signature, true)]);
    let accounts = std::fs::read(root.join("accounts.json")).unwrap();
    assert!(tools.run("list_accounts", &json!({})).is_ok());
    assert_eq!(std::fs::read(root.join("accounts.json")).unwrap(), accounts, "the accounts' settings as they were");
    let _ = std::fs::remove_dir_all(&root);
}

/// Every tool listed has a schema it can be called with (an object, nothing else taken, what's
/// required among what's described), the reading ones marked so and the others not; and each tool
/// that changes something runs one of MailCraft's commands.
#[test]
fn every_tool_is_listed_with_a_schema_and_each_change_is_a_command() {
    let (root, files) = sample("listed");
    let mut tools = tools_with(&root, &files, &Mock::default());
    let listed = tools.list();
    let mut names: Vec<&str> = listed.iter().filter_map(|t| t["name"].as_str()).collect();
    for name in [
        "send_mail",
        "reply",
        "forward",
        "draft_mail",
        "move_messages",
        "copy_messages",
        "delete_messages",
        "archive_messages",
        "flag_messages",
        "mark_read",
        "categorize_messages",
        "create_rule",
        "create_event",
        "update_event",
        "delete_event",
        "respond_to_event",
        "create_contact",
        "update_contact",
        "create_task",
        "update_task",
        "complete_task",
        "create_note",
        "set_signature",
        "list_contacts",
        "list_notes",
        "list_rules",
        "list_categories",
        "list_signatures",
        "get_settings",
    ] {
        assert!(names.contains(&name), "{name}: {names:?}");
    }
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count, "each tool once");
    let registry = mailcraft_engine::cmd::registry();
    for t in &listed {
        let name = t["name"].as_str().unwrap();
        let schema = &t["inputSchema"];
        assert_eq!(schema["type"], "object", "{name}");
        assert_eq!(schema["additionalProperties"], false, "{name}");
        let props = schema["properties"].as_object().unwrap_or_else(|| panic!("{name}: no properties"));
        for r in schema["required"].as_array().into_iter().flatten() {
            assert!(props.contains_key(r.as_str().unwrap()), "{name}: {r} required but not described");
        }
        for (k, p) in props {
            assert!(p.get("type").is_some() || p.get("anyOf").is_some(), "{name}.{k}: no type");
        }
        assert!(t["description"].as_str().is_some_and(|d| d.len() > 30), "{name}: described");
        let action = mailcraft_engine::agents::agent_action(name);
        let read_only = t["annotations"]["readOnlyHint"] == true;
        assert_eq!(read_only, action.is_none() && !["execute_command"].contains(&name), "{name}: read only as it is");
        // The least it's called with: what's required, each of its type.
        let Some(a) = action else { continue };
        let mut args = serde_json::Map::new();
        for r in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let v = match props[r]["type"].as_str() {
                _ if props[r]["enum"].is_array() => props[r]["enum"][0].clone(),
                Some("array") => json!(["sample:1:1:INBOX"]),
                Some("object") => json!({}),
                Some("boolean") => json!(true),
                Some("integer") => json!(1),
                _ => json!("x"),
            };
            args.insert(r.into(), v);
        }
        let args = Value::Object(args);
        assert!(craft_mcp_server::check_arguments(&listed, name, &args).is_ok(), "{name}: {args}");
        let (command, params) = (a.command)(&args).unwrap();
        assert!(registry.get(command).is_some(), "{name}: no command `{command}`");
        assert!(params.is_object(), "{name}: {params}");
    }
    // Arguments are the commands' own: a reply to everyone is one, read and unread are two.
    let reply = mailcraft_engine::agents::agent_action("reply").unwrap();
    let (command, params) = (reply.command)(&json!({"key": "k", "body": "Thanks", "replyAll": true})).unwrap();
    assert_eq!((command, &params["mode"], params.get("replyAll")), ("mail.send", &json!("replyAll"), None));
    let read = mailcraft_engine::agents::agent_action("mark_read").unwrap();
    assert_eq!((read.command)(&json!({"keys": ["k"], "read": false})).unwrap().0, "mail.markUnread");
    let _ = std::fs::remove_dir_all(&root);
}

/// The new reading tools read with MailCraft closed, nothing started for them.
#[test]
fn contacts_notes_rules_signatures_and_settings_read_without_the_window() {
    let (root, files) = sample("reads");
    settings(&root, json!({"agents": true}));
    let mock = Mock::default();
    let mut tools = tools_with(&root, &files, &mock);
    for (tool, args) in [
        ("list_contacts", json!({})),
        ("list_contacts", json!({"query": "ana"})),
        ("list_notes", json!({})),
        ("list_rules", json!({})),
        ("list_categories", json!({})),
        ("list_signatures", json!({"account": "sample"})),
    ] {
        let read = tools.run(tool, &args);
        assert!(read.as_ref().is_ok_and(Value::is_array) || read.as_ref().is_ok_and(Value::is_object), "{tool}: {read:?}");
    }
    let s = tools.run("get_settings", &json!({})).unwrap();
    assert!(s["settings"].is_object() && s["settings"].as_object().unwrap().keys().all(|k| !k.starts_with("agents")), "{s}");
    assert!(tools.run("list_signatures", &json!({"account": "nobody"})).is_err());
    assert!(mock.starts.lock().unwrap().is_empty(), "nothing started to read");
    let _ = std::fs::remove_dir_all(&root);
}

/// With MailCraft closed, a change starts it only when its settings let agents ask to run
/// commands; refused otherwise, nothing started. A window that doesn't come is said, nothing ran.
#[test]
fn a_change_starts_the_window_only_when_agents_may_ask() {
    let (root, files) = sample("start");
    let mock = Mock::default();
    let mut tools = tools_with(&root, &files, &mock);
    let flag = json!({"keys": ["sample:1:1:INBOX"]});
    assert_eq!(tools.run("flag_messages", &flag).unwrap_err(), NOT_LET_IN);
    settings(&root, json!({"agents": true}));
    let said = tools.run("send_mail", &json!({"to": "a@example.com", "subject": "Hi", "body": "Hello"})).unwrap_err();
    assert!(said.contains("read only") && said.contains("ask to run commands"), "{said}");
    let said = tools.run("execute_command", &json!({"command": "mail.flag"})).unwrap_err();
    assert!(said.contains("read only"), "{said}");
    // Reads go on here.
    assert!(tools.run("search_mail", &json!({"query": "ambience"})).is_ok());
    assert!(mock.starts.lock().unwrap().is_empty(), "nothing started");
    // Let ask: started, and waited for; it didn't come.
    settings(&root, json!({"agents": true, "agentsRun": true}));
    let said = tools.run("flag_messages", &flag).unwrap_err();
    assert!(said.contains("was started") && said.contains("nothing ran"), "{said}");
    assert_eq!(*mock.starts.lock().unwrap(), vec![None], "once, on the data folder it was given");
    // Seeing the window needs it too, though it reads.
    assert!(tools.run("screenshot", &json!({})).is_err());
    assert_eq!(mock.starts.lock().unwrap().len(), 2);
    // Given --data, the window is started on it.
    tools.data = Some(root.clone());
    let _ = tools.run("inspect", &json!({}));
    assert_eq!(mock.starts.lock().unwrap().last(), Some(&Some(root.clone())));
    let _ = std::fs::remove_dir_all(&root);
}

/// What the stand-in window was asked, and the channel it listens on.
struct FakeWindow {
    asked: Arc<Mutex<Vec<Value>>>,
    stop: Arc<Mutex<Option<craft_control::server::Stop>>>,
}

struct FakeProtocol;

impl craft_control::server::Protocol for FakeProtocol {
    fn summary(&self, method: &str, _params: &Value) -> craft_control::server::Summary {
        let changes = method == "engine.execute";
        craft_control::server::Summary {
            what: format!("`{method}`"),
            effect: if changes { Effect::Changes } else { Effect::ReadsOnly },
            command: None,
            steps: None,
            long: changes,
        }
    }
    fn document(&self) -> &'static str {
        "mailbox"
    }
    fn change_event(&self) -> &'static str {
        "mailbox.changed"
    }
    fn revision_method(&self) -> &'static str {
        "mailbox.revision"
    }
    fn docs(&self) -> &'static str {
        "docs/mcp.md"
    }
    fn capabilities(&self) -> Value {
        json!({"methods": ["agents.read", "engine.execute"]})
    }
}

impl FakeWindow {
    fn new() -> FakeWindow {
        FakeWindow { asked: Arc::default(), stop: Arc::default() }
    }

    /// Stand up a window on `dir` as MailCraft does when it lets agents in: its control channel,
    /// the token and connection files; it answers every request, saying what it was asked.
    fn opener(&self, dir: PathBuf) -> Arc<dyn Fn() + Send + Sync> {
        let (asked, stop) = (self.asked.clone(), self.stop.clone());
        Arc::new(move || {
            let token = craft_control::server::new_token().unwrap();
            let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let token_file = dir.join(craft_control::agents::TOKEN_FILE);
            app().write_token_file(&token_file, &token).unwrap();
            let hub = Arc::new(craft_control::server::Hub::new(FakeProtocol, || {}, 1 << 20));
            let (tx, rx) = std::sync::mpsc::channel::<craft_control::ControlRequest>();
            *stop.lock().unwrap() = Some(hub.listen_stoppable(listener, token, tx, true).unwrap());
            let c = craft_control::agents::Connection::new(port, token_file, "MailCraft (test)");
            craft_control::agents::write_connection(&dir, &c).unwrap();
            let asked = asked.clone();
            std::thread::spawn(move || {
                for req in rx {
                    req.started.store(true, std::sync::atomic::Ordering::Release);
                    asked.lock().unwrap().push(json!({"method": req.method, "params": req.params}));
                    let _ = req.reply.send(json!({"ok": true, "result": {"done": req.params["command"]}}));
                }
            });
        })
    }
}

/// With MailCraft closed, a change starts it, waits for its window to let agents in, and is sent
/// there as the command it is, named as the assistant named itself: the window asks the user.
/// Started once: the next call finds it.
#[test]
fn a_change_starts_the_window_and_goes_through_it() {
    let (root, files) = sample("through");
    settings(&root, json!({"agents": true, "agentsRun": true}));
    let window = FakeWindow::new();
    let mock = Mock { window: Some(window.opener(root.clone())), ..Mock::default() };
    let mut tools = tools_with(&root, &files, &mock);
    tools.start_wait = Duration::from_secs(20);
    let mut server = Server::new(INFO, tools);
    let lines = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "claude-ai", "version": "1"}}}).to_string(),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string(),
        call(2, "move_messages", json!({"keys": ["sample:1:1:INBOX"], "folder": "role:archive"})),
        call(3, "reply", json!({"key": "sample:1:1:INBOX", "body": "Thanks!", "replyAll": true})),
        call(4, "delete_messages", json!({"keys": ["sample:1:2:INBOX"], "permanent": true})),
    ];
    let mut input = std::io::Cursor::new(lines.join("\n").into_bytes());
    let mut output = Vec::new();
    serve_lines(&mut server, &mut input, &mut output).unwrap();
    let replies: Vec<Value> = String::from_utf8(output).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 4, "{replies:?}");
    for r in &replies[1..] {
        assert!(!text(r).1, "{r}");
    }
    assert_eq!(mock.starts.lock().unwrap().len(), 1, "started once");
    let asked = window.asked.lock().unwrap().clone();
    let commands: Vec<(&str, &str)> = asked.iter().map(|a| (a["method"].as_str().unwrap(), a["params"]["command"].as_str().unwrap_or(""))).collect();
    assert_eq!(commands, [("engine.execute", "mail.move"), ("engine.execute", "mail.send"), ("engine.execute", "mail.delete")]);
    assert!(asked.iter().all(|a| a["params"]["agent"] == "Claude"), "{asked:?}");
    assert_eq!(asked[0]["params"]["params"], json!({"keys": ["sample:1:1:INBOX"], "folder": "role:archive"}));
    assert_eq!(asked[1]["params"]["params"]["mode"], "replyAll");
    assert_eq!(asked[2]["params"]["params"]["permanent"], true);
    // A read, the window open: asked of it.
    let mut tools = std::mem::replace(server.tools(), tools_with(&root, &files, &Mock::default()));
    assert!(tools.run("search_mail", &json!({"query": "x"})).is_ok());
    assert_eq!(window.asked.lock().unwrap().last().unwrap()["method"], "agents.read");
    if let Some(stop) = window.stop.lock().unwrap().take() {
        stop.stop();
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn assistants_are_named_shortly() {
    for (info, said) in [
        (json!({"name": "claude-ai", "version": "0.1"}), "Claude"),
        (json!({"name": "claude-code", "version": "2"}), "Claude Code"),
        (json!({"name": "cursor-vscode"}), "Cursor"),
        (json!({"name": "Visual Studio Code"}), "VS Code"),
        (json!({"name": "my-agent", "title": "My Agent"}), "My Agent"),
        (json!({"name": "x\u{7}y"}), "xy"),
        (json!({}), ""),
    ] {
        assert_eq!(client_name(&info), said, "{info}");
    }
}

/// The app is found beside this program: its own name without -cli, else the usual names.
#[test]
fn the_app_is_found_beside_the_cli() {
    let dir = std::env::temp_dir().join(format!("mailcraft-mcp-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ext = std::env::consts::EXE_SUFFIX;
    let cli = dir.join(format!("promail-cli{ext}"));
    std::fs::write(&cli, b"").unwrap();
    assert_eq!(Gui::beside(&cli), None);
    std::fs::write(dir.join(format!("mailcraft{ext}")), b"").unwrap();
    assert_eq!(Gui::beside(&cli), Some(dir.join(format!("mailcraft{ext}"))));
    std::fs::write(dir.join(format!("promail{ext}")), b"").unwrap();
    assert_eq!(Gui::beside(&cli), Some(dir.join(format!("promail{ext}"))));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Connect to Claude Desktop: MailCraft's entry put in its settings, everything else kept, the
/// old file kept beside; settings that can't be read are left as they are.
#[test]
fn claude_desktops_settings_get_mailcrafts_entry_and_keep_the_rest() {
    use mailcraft_engine::agents::setup;
    let dir = std::env::temp_dir().join(format!("mailcraft-mcp-claude-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let config = dir.join("Claude").join("claude_desktop_config.json");
    let cli = PathBuf::from(r"C:\Program Files\Promail\promail-cli.exe");
    // None yet: made.
    setup::connect_claude_desktop(&config, &cli).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
    assert_eq!(v, json!({"mcpServers": {"promail": {"command": cli.to_string_lossy(), "args": ["mcp"]}}}));
    assert!(setup::connected(&config, &cli));
    // Others' servers and settings kept; ours replaced, not doubled.
    let theirs = json!({"globalShortcut": "Ctrl+Space", "mcpServers": {"files": {"command": "npx", "args": ["-y", "server-files"]}, "promail": {"command": "old.exe", "args": ["mcp"]}}});
    std::fs::write(&config, serde_json::to_string_pretty(&theirs).unwrap()).unwrap();
    setup::connect_claude_desktop(&config, &cli).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&config).unwrap()).unwrap();
    assert_eq!(v["globalShortcut"], "Ctrl+Space");
    assert_eq!(v["mcpServers"]["files"], theirs["mcpServers"]["files"]);
    assert_eq!(v["mcpServers"]["promail"]["command"], cli.to_string_lossy().as_ref());
    assert_eq!(v["mcpServers"].as_object().unwrap().len(), 2);
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(config.with_extension("json.bak")).unwrap()).unwrap();
    assert_eq!(kept, theirs, "the file as it was, beside");
    // Not JSON, or mcpServers not an object: refused, the file as it was.
    for bad in ["{ not json", "[1, 2]", r#"{"mcpServers": 3}"#] {
        std::fs::write(&config, bad).unwrap();
        assert!(setup::connect_claude_desktop(&config, &cli).is_err(), "{bad}");
        assert_eq!(std::fs::read_to_string(&config).unwrap(), bad);
    }
    // What's copied for the others.
    let snippet: Value = serde_json::from_str(&setup::config_snippet(&cli)).unwrap();
    assert_eq!(snippet["mcpServers"]["promail"]["args"], json!(["mcp"]));
    assert_eq!(setup::claude_code_command(&cli), r#"claude mcp add promail -- "C:\Program Files\Promail\promail-cli.exe" mcp"#);
    let _ = std::fs::remove_dir_all(&dir);
}
