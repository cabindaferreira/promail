//! `mailcraft-cli mcp` (issue #255): MailCraft's MCP server, newline-delimited JSON-RPC on stdin
//! and stdout (the Craft apps' `craft-mcp-server`), for AI assistants on this computer (Claude
//! Desktop, Claude Code…).
//!
//! Before each tool call it looks for the MailCraft that has the same data folder open and lets
//! agents in (File › Options › AI agents): its control channel's connection file and token in
//! the data folder (`craft-control`'s agents). There it reads the mail, calendar, tasks and
//! people as the window has them, runs a command once the user allowed it in the window, and sees
//! the window. With no such MailCraft, and agents let in by its settings, it reads the data
//! folder itself for that one call, as `mailcraft-cli` does, with the user's settings (the
//! accounts kept from agents among them), and lets go of it after: an assistant stays connected
//! all day, and MailCraft opening meanwhile finds its mail free and takes the next call.
//!
//! What changes anything (sending, replying, moving, deleting, an event, a contact, a setting…:
//! the typed tools of [`mailcraft_engine::agents::AGENT_ACTIONS`] and `execute_command`) runs only
//! in the window, once the user allowed it there; so does what shows the window (`inspect`,
//! `screenshot`). With no window open, MailCraft is started for it ([`Launcher`]: minimized, the
//! app beside this program, on the same data folder), and the call goes on once its window lets
//! agents in; the question then brings the window forward. Reading never starts it. Logs go to
//! stderr; stdout carries the protocol alone.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use craft_control::Effect;
use craft_control::agents::find_window;
use craft_control::client::{CallError, Connection, Request, Waits};
use craft_mcp_server::{Info, Server, Tools, text_result};
use mailcraft_engine::store::Store;
use mailcraft_engine::{Prefs, Session};
use serde_json::{Value, json};

const INFO: Info = Info { name: "mailcraft", title: "MailCraft", version: env!("CARGO_PKG_VERSION"), max_line: 4 << 20 };

/// How long a command waits for the user's answer in the window: a minute past the ten minutes
/// the window waits for it, so the window's own answer (refused, unanswered) comes back.
const ANSWER_WAIT: Duration = Duration::from_secs(660);
/// The largest settings file read.
const SETTINGS_MAX: u64 = 64 << 20;
/// How long the data folder is waited for when it looks open elsewhere, and how often it's tried.
const OPEN_WAIT: Duration = Duration::from_secs(2);
const OPEN_POLL: Duration = Duration::from_millis(100);

/// Said when MailCraft's settings don't let agents in.
const NOT_LET_IN: &str =
    "MailCraft doesn't let AI agents in: the user turns that on in MailCraft, File › Options › AI agents › Let AI agents use MailCraft";

fn app() -> craft_control::auth::App {
    craft_control::auth::App {
        name: "MailCraft",
        data_dir: || None,
        env: |name| std::env::var_os(format!("MAILCRAFT_{name}")),
        utc: |secs| secs.to_string(),
        default_port: 0,
    }
}

/// MailCraft's settings in `root` (`ui.json`), as JSON; nothing when there are none to read.
fn saved_settings(root: &Path) -> Value {
    let path = root.join("ui.json");
    let read = std::fs::metadata(&path).ok().filter(|m| m.len() < SETTINGS_MAX).and_then(|_| std::fs::read(&path).ok());
    read.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

/// MailCraft's settings in `root`, when they let agents in. Which accounts are kept from them
/// must be read: settings that don't say are refused, never taken as none kept.
fn agents_prefs(root: &Path) -> Result<Prefs, String> {
    let saved = saved_settings(root);
    let saved = saved.get("prefs").filter(|p| p.get("agents").and_then(Value::as_bool) == Some(true)).ok_or(NOT_LET_IN)?;
    match Prefs::from_saved(saved) {
        Some((p, unread)) if !unread.iter().any(|n| n.starts_with("agents")) => Ok(p),
        _ => Err("MailCraft's settings for AI agents couldn't be read: the user sets them again in File › Options › AI agents".into()),
    }
}

/// The tools only the open window has.
const WINDOW_TOOLS: [&str; 4] = ["execute_command", "list_commands", "inspect", "screenshot"];

/// How long a window started for an agent is waited for, until it lets agents in.
const START_WAIT: Duration = Duration::from_secs(60);
/// How often it's looked for meanwhile.
const START_POLL: Duration = Duration::from_millis(250);
/// How long it's still looked for once what was started ended (it handed over to a MailCraft
/// already running, which may yet let agents in).
const ENDED_GRACE: Duration = Duration::from_secs(5);

/// Starts MailCraft's window for a call that needs it.
pub(crate) trait Launcher {
    /// Start it on the data folder (`data`: given to it as `--data`, as this program was).
    fn start(&mut self, data: Option<&Path>) -> Result<(), String>;
    /// Whether what it started has ended already.
    fn ended(&mut self) -> bool;
}

/// The app beside this program: `promail.exe` beside `promail-cli.exe` (`mailcraft` beside
/// `mailcraft-cli` as built), started minimized and on its own, its output nowhere (this
/// program's standard output is the protocol's).
pub(crate) struct Gui {
    child: Option<std::process::Child>,
}

impl Gui {
    pub(crate) fn new() -> Gui {
        Gui { child: None }
    }

    /// The app beside `cli` (this program): its own name without `-cli`, else the usual names.
    pub(crate) fn beside(cli: &Path) -> Option<PathBuf> {
        let dir = cli.parent()?;
        let ext = std::env::consts::EXE_SUFFIX;
        let stem = cli.file_stem()?.to_string_lossy().into_owned();
        let own = stem.strip_suffix("-cli").map(str::to_string);
        own.into_iter()
            .chain(["promail".to_string(), "mailcraft".to_string()])
            .map(|n| dir.join(format!("{n}{ext}")))
            .find(|p| p.is_file() && p != cli)
    }
}

impl Launcher for Gui {
    fn start(&mut self, data: Option<&Path>) -> Result<(), String> {
        let cli = std::env::current_exe().map_err(|e| format!("MailCraft couldn't be found: {e}"))?;
        let exe = Gui::beside(&cli)
            .ok_or_else(|| format!("MailCraft isn't beside {}: open it, and let AI agents in (File › Options › AI agents)", cli.display()))?;
        let mut c = std::process::Command::new(&exe);
        c.arg("--minimized");
        if let Some(d) = data {
            c.arg("--data").arg(d);
        }
        c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if let Some(dir) = exe.parent() {
            c.current_dir(dir);
        }
        // Its own process, not the assistant's: it stays open when the assistant closes.
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        #[cfg(windows)]
        let spawned = {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
            // Out of the assistant's job, where it may leave (else it closes with the assistant).
            c.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_BREAKAWAY_FROM_JOB);
            c.spawn().or_else(|_| {
                c.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
                c.spawn()
            })
        };
        #[cfg(not(windows))]
        let spawned = c.spawn();
        let child = spawned.map_err(|e| format!("MailCraft ({}) couldn't be started: {e}", exe.display()))?;
        eprintln!("mcp: started MailCraft ({}) for an agent's call", exe.display());
        self.child = Some(child);
        Ok(())
    }

    fn ended(&mut self) -> bool {
        self.child.as_mut().is_some_and(|c| c.try_wait().ok().flatten().is_some())
    }
}

/// The assistant's name as it said it at `initialize`, put shortly for the user (it's shown in
/// MailCraft's window as it asks about a command).
fn client_name(info: &Value) -> String {
    let name = info.get("name").and_then(Value::as_str).unwrap_or_default();
    let title = info.get("title").and_then(Value::as_str).filter(|t| !t.trim().is_empty());
    let lower = name.to_ascii_lowercase();
    let known = if lower.contains("claude-code") || lower.contains("claude code") {
        Some("Claude Code")
    } else if lower.starts_with("claude") {
        Some("Claude")
    } else if lower.contains("cursor") {
        Some("Cursor")
    } else if lower.contains("visual studio code") || lower.contains("vscode") {
        Some("VS Code")
    } else {
        None
    };
    let said = known.map(str::to_string).or_else(|| title.map(str::to_string)).unwrap_or_else(|| name.to_string());
    said.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string()
}

/// The open window's control channel, kept while it's the same window: port, token, process.
struct WindowLink {
    key: (u16, String, u32),
    connection: Connection,
}

/// MailCraft's tools: what the engine reads ([`mailcraft_engine::agents`]), and the window's.
struct MailTools {
    root: PathBuf,
    files: PathBuf,
    window: Option<WindowLink>,
    /// The organisation's profile (issue #245), read once: its locks hold here too.
    organisation: mailcraft_engine::policy::Organisation,
    /// The data folder given as `--data`, given to a window started for a call.
    data: Option<PathBuf>,
    /// Starts the window for a call that needs it.
    launcher: Box<dyn Launcher>,
    /// When it last started one, not to start another while that one comes up.
    started: Option<Instant>,
    /// How long a window started is waited for ([`START_WAIT`]).
    start_wait: Duration,
    /// The assistant, as it named itself ([`client_name`]).
    client: String,
}

impl MailTools {
    fn new(root: PathBuf, files: PathBuf) -> MailTools {
        MailTools {
            root,
            files,
            window: None,
            organisation: mailcraft_engine::policy::Organisation::default(),
            data: None,
            launcher: Box::new(Gui::new()),
            started: None,
            start_wait: START_WAIT,
            client: String::new(),
        }
    }

    /// Start MailCraft's window for the call `tool` (`changes`: it changes something), and wait
    /// until it lets agents in: not when its settings don't let them in, or let them read only
    /// and the call changes something. Started a moment ago already, it's waited for again.
    fn start_window(&mut self, tool: &str, changes: bool) -> Result<(), String> {
        let prefs = agents_prefs(&self.root)?;
        if changes && !prefs.agents_run {
            return Err("MailCraft lets AI agents read only: the user lets them ask to run commands in File › Options › AI agents › Let AI agents ask to run commands".into());
        }
        if self.started.is_none_or(|at| at.elapsed() >= self.start_wait) {
            self.launcher.start(self.data.as_deref())?;
            self.started = Some(Instant::now());
        }
        let since = Instant::now();
        let mut ended: Option<Instant> = None;
        loop {
            if self.find_window()?.is_some() {
                return Ok(());
            }
            if ended.is_none() && self.launcher.ended() {
                ended = Some(Instant::now());
            }
            if since.elapsed() >= self.start_wait || ended.is_some_and(|e| e.elapsed() >= ENDED_GRACE) {
                self.started = None;
                return Err(format!(
                    "{tool} needs MailCraft's window: it was started, but didn't let AI agents in within {} s. The user opens MailCraft and checks File › Options › AI agents, then this can be tried again; nothing ran",
                    self.start_wait.as_secs()
                ));
            }
            std::thread::sleep(START_POLL);
        }
    }

    /// The MailCraft that has this data folder open and lets agents in now, if one does: its
    /// control channel, made afresh when the window changed.
    fn find_window(&mut self) -> Result<Option<&mut Connection>, String> {
        let Some(w) = find_window(&self.root, "MailCraft")? else {
            self.window = None;
            return Ok(None);
        };
        let key = (w.port, w.token.clone(), w.pid);
        if self.window.as_ref().is_none_or(|l| l.key != key) {
            let mut connection = Connection::new(app(), &w.addr(), Some(&w.token)).with_document("mailbox");
            connection.set_waits(Waits { pending: ANSWER_WAIT, ..Waits::default() });
            self.window = Some(WindowLink { key, connection });
        }
        Ok(self.window.as_mut().map(|l| &mut l.connection))
    }

    /// Ask the open window `method` with `params`.
    fn ask_window(c: &mut Connection, method: &str, params: Value) -> Result<Value, String> {
        let changes = method == "engine.execute";
        let what = match params.get("command").and_then(Value::as_str) {
            Some(cmd) if changes => format!("`{method}` ({cmd})"),
            _ => format!("`{method}`"),
        };
        // A change is never sent twice: the window may have run it.
        let request =
            Request { method: method.into(), params, what, effect: if changes { Effect::Changes } else { Effect::ReadsOnly }, once: changes };
        c.call(request).map_err(|e| match e {
            // The library's own words name a way of starting a Craft app that MailCraft doesn't have.
            CallError::NotRunning(_) => "MailCraft closed, or stopped letting AI agents in, before this call: nothing ran".into(),
            CallError::Lost(_) => "MailCraft stopped answering during this call (it closed, or AI agents were turned off), after running it or not: look before trying a change again".into(),
            other => other.message().to_string(),
        })
    }

    /// Read the data folder here, for this one call: MailCraft isn't open on it with agents let in.
    fn here(&self, tool: &str, args: &Value) -> Result<Value, String> {
        let prefs = agents_prefs(&self.root)?;
        let (store, mut s) = self.open_here()?;
        s.prefs = prefs;
        // AI agents turned off by the organisation stay off, whatever the person's setting. Only
        // that is looked at: its profile put into the session would put in its signatures, and
        // write the accounts' settings, in a call that only reads.
        let domains: Vec<String> = s.accounts.iter().map(|a| mailcraft_engine::policy::domain_of(&a.config.email)).collect();
        let locked_off = self.organisation.effective(&domains).settings.get("agents").is_some_and(|g| g.locked && g.value == Value::Bool(false));
        if !s.prefs.agents || locked_off {
            return Err(NOT_LET_IN.into());
        }
        let read = s.agent_read(tool, args);
        // The session and the store close here: the files are MailCraft's again.
        drop((s, store));
        read
    }

    /// The data folder opened here, every account's mail with it: an account whose mail can't be
    /// read fails the call, rather than reading as if it had none. A store closed a moment ago may
    /// still be letting go of a data file (one being sealed as it closed), which looks like
    /// MailCraft having it: a moment's wait before saying so.
    fn open_here(&self) -> Result<(Store, Session), String> {
        let open_there =
            "MailCraft has its data folder open but isn't letting AI agents in at the moment: the user turns that on in File › Options › AI agents";
        let mut waited = Duration::ZERO;
        loop {
            // The session reads each account's folders as it opens, and one it couldn't read it
            // takes as having none: what the store has now must be what the session took, or
            // it's opened again. (`Err(None)`: not read whole yet, for no reason said.)
            let opened = Store::open_packed(&self.root, &self.files).map_err(Some).and_then(|store| {
                let s = Session::open(Some(store.clone()), crate::clock());
                for a in &s.accounts {
                    let folders = store.load_folders(&a.config.id).map_err(Some)?;
                    if folders.len() != a.folders.len() {
                        return Err(None);
                    }
                }
                Ok((store, s))
            });
            match opened {
                Ok(here) => return Ok(here),
                Err(_) if waited < OPEN_WAIT => {
                    std::thread::sleep(OPEN_POLL);
                    waited += OPEN_POLL;
                }
                Err(Some(e)) if e.is_open_elsewhere() => return Err(open_there.into()),
                Err(Some(e)) => return Err(e.to_string()),
                Err(None) => return Err(open_there.into()),
            }
        }
    }

    fn run(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let action = mailcraft_engine::agents::agent_action(name);
        if self.find_window()?.is_none() {
            if action.is_none() && !WINDOW_TOOLS.contains(&name) {
                return self.here(name, args);
            }
            self.start_window(name, action.is_some() || name == "execute_command")?;
        }
        let agent = self.client.clone();
        let w = self.window.as_mut().map(|l| &mut l.connection).ok_or("MailCraft closed before this call: nothing ran")?;
        if let Some(a) = action {
            let (command, params) = (a.command)(args)?;
            return Self::ask_window(w, "engine.execute", json!({"command": command, "params": params, "agent": agent}));
        }
        match name {
            "execute_command" => {
                let params = args.get("params").cloned().unwrap_or_else(|| json!({}));
                Self::ask_window(w, "engine.execute", json!({"command": text("command"), "params": params, "agent": agent}))
            }
            "list_commands" => Self::ask_window(w, "engine.commands", json!({"search": text("search")})),
            "inspect" => Self::ask_window(w, "ui.inspect", json!({})),
            "screenshot" => Self::ask_window(w, "ui.screenshot", json!({})),
            tool => Self::ask_window(w, "agents.read", json!({"tool": tool, "args": args})),
        }
    }
}

impl Tools for MailTools {
    fn instructions(&self) -> String {
        "MailCraft is the user's mail, calendar, tasks, contacts and notes. Read with list_accounts, list_messages, \
         search_mail, read_message, list_events, list_tasks, list_contacts, list_notes, list_rules, list_categories, \
         list_signatures, get_settings, find_people and everything_with: they change nothing (a message read isn't marked \
         read) and work with MailCraft closed. Change things with send_mail, reply, forward, draft_mail, move_messages, \
         delete_messages, flag_messages, mark_read, create_event, respond_to_event, create_contact, create_task, \
         set_signature and the others; anything else MailCraft does is a command (list_commands, then execute_command). \
         Every change is asked about in MailCraft's window first, which is opened for it if it's closed: the call waits \
         for the user's answer (up to ten minutes), and Deny is an answer to respect, not to work around. Say what you \
         are about to do before asking. inspect says what its window shows, screenshot shows it. Accounts the user keeps \
         from agents are left out of everything."
            .into()
    }

    fn list(&mut self) -> Vec<Value> {
        let mut tools = mailcraft_engine::agents::agent_tool_list();
        tools.extend(mailcraft_engine::agents::agent_action_list());
        let read = |name: &str, title: &str, desc: &str, schema: Value| {
            json!({"name": name, "title": title, "description": desc, "inputSchema": schema,
                   "annotations": {"title": title, "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}})
        };
        let none = json!({"type": "object", "properties": {}, "additionalProperties": false});
        tools.push(json!({
            "name": "execute_command",
            "title": "Run a MailCraft command",
            "description": "Run one of MailCraft's commands (list_commands has them, each with its params) in its open window: sending, replying, moving, flagging, answering an invitation, making an event or a task… The user is asked in MailCraft's window first, unless they always allow that command: the call waits for their answer.",
            "inputSchema": {"type": "object", "properties": {
                "command": {"type": "string", "description": "The command's id (`mail.flag`, `event.create`…)."},
                "params": {"type": "object", "description": "Its params, as list_commands describes them."}
            }, "required": ["command"], "additionalProperties": false},
            "annotations": {"title": "Run a MailCraft command", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": true},
        }));
        tools.push(read(
            "list_commands",
            "MailCraft's commands",
            "Every command MailCraft has (those whose id, label or place has `search`): id, label, where it is in the window, its params, whether it can run now, and whether agents run it without the user being asked.",
            json!({"type": "object", "properties": {"search": {"type": "string", "description": "Words of the id, label or place."}}, "additionalProperties": false}),
        ));
        tools.push(read(
            "inspect",
            "What MailCraft shows",
            "What MailCraft's window shows now: Mail, Calendar, People, Tasks or Notes, the folder, the search, what's selected and open, the message being written, a dialog, and the commands waiting for the user.",
            none.clone(),
        ));
        tools.push(read("screenshot", "Picture of MailCraft", "A picture of MailCraft's window as it is now (PNG).", none));
        tools
    }

    fn call(&mut self, name: &str, args: &Value) -> Value {
        match self.run(name, args) {
            Ok(v) if name == "screenshot" => match v.get("png").and_then(Value::as_str) {
                Some(png) => json!({"content": [
                    {"type": "image", "data": png, "mimeType": "image/png"},
                    {"type": "text", "text": format!("MailCraft's window, {}×{}", v["width"], v["height"])},
                ]}),
                None => text_result("the window sent no picture", true),
            },
            Ok(v) => text_result(serde_json::to_string_pretty(&v).unwrap_or_default(), false),
            Err(e) => text_result(e, true),
        }
    }
}

/// Serve MCP on stdin and stdout until the client closes them (`data`: the data folder given as
/// `--data`, for a window started for a call).
pub(crate) fn serve(root: PathBuf, files: PathBuf, data: Option<PathBuf>) -> Result<(), String> {
    let mut tools = MailTools::new(root, files);
    tools.organisation = crate::organisation();
    tools.data = data;
    let mut server = Server::new(INFO, tools);
    let stdin = std::io::stdin();
    let served = serve_lines(&mut server, &mut stdin.lock(), &mut std::io::stdout().lock());
    let _ = std::io::stdout().flush();
    served.map_err(|e| e.to_string())
}

/// As [`Server::serve`], the assistant's name taken from its `initialize` on the way.
fn serve_lines(server: &mut Server<MailTools>, input: &mut impl std::io::BufRead, output: &mut impl Write) -> std::io::Result<()> {
    while let Some(incoming) = craft_mcp_server::read_message(input, INFO.max_line)? {
        let reply = match incoming {
            craft_mcp_server::Incoming::Line(line) => {
                note_client(server, &line);
                server.handle_line(&line)
            }
            craft_mcp_server::Incoming::Refused(reply) => Some(reply),
        };
        if let Some(reply) = reply {
            output.write_all(reply.as_bytes())?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// The assistant's name, from an `initialize` line.
fn note_client(server: &mut Server<MailTools>, line: &str) {
    if line.len() > 64 << 10 || !line.contains("\"initialize\"") {
        return;
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else { return };
    if v["method"] == "initialize" {
        server.tools().client = client_name(&v["params"]["clientInfo"]);
    }
}

#[cfg(test)]
mod tests;
