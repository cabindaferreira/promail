//! JSON-RPC 2.0 over a pair of byte streams, one message a line, as `deltachat-rpc-server` speaks
//! it on its standard input and output (yerpc: `params` as a positional array). Calls are made
//! from any thread and wait for their own answer; a thread of its own reads the answers and hands
//! each to the call waiting for its `id`. Requests the other side makes (it makes none) and
//! notifications are ignored.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

/// How long a call waits for its answer by default.
pub const CALL_WAIT: Duration = Duration::from_secs(60);

/// Why a call has no answer.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RpcError {
    /// The other side ended (the program quit or was stopped).
    #[error("the chat program has stopped")]
    Closed,
    #[error("the chat program didn't answer in time")]
    Timeout,
    /// It answered with an error.
    #[error("{message}")]
    Server { code: i64, message: String },
    #[error("{0}")]
    Io(String),
}

type Reply = Result<Value, RpcError>;

/// The calls waiting for their answer, by id; `None` once the other side has ended.
type Waiting = Arc<Mutex<Option<HashMap<u64, Sender<Reply>>>>>;

/// A JSON-RPC connection.
pub struct Rpc {
    out: Mutex<Box<dyn Write + Send>>,
    waiting: Waiting,
    next: AtomicU64,
    closed: Arc<AtomicBool>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Rpc {
    /// Talk over `input` (the answers) and `output` (the requests). The thread reading the
    /// answers ends with `input`.
    pub fn start(input: impl Read + Send + 'static, output: impl Write + Send + 'static) -> std::io::Result<Arc<Rpc>> {
        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let closed = Arc::new(AtomicBool::new(false));
        let (w, c) = (waiting.clone(), closed.clone());
        std::thread::Builder::new().name("chat-rpc".into()).spawn(move || read_answers(input, &w, &c))?;
        Ok(Arc::new(Rpc { out: Mutex::new(Box::new(output)), waiting, next: AtomicU64::new(1), closed }))
    }

    /// Whether the other side has ended.
    pub fn closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }

    /// Call `method` with `params` (an array) and wait [`CALL_WAIT`] at most for its result.
    pub fn call(&self, method: &str, params: Value) -> Reply {
        self.call_for(method, params, Some(CALL_WAIT))
    }

    /// [`Rpc::call`], waiting `wait` at most (`None`: as long as it takes, for calls that wait
    /// for something to happen: the next event, signing in to a slow server).
    pub fn call_for(&self, method: &str, params: Value, wait: Option<Duration>) -> Reply {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        match lock(&self.waiting).as_mut() {
            Some(w) => {
                w.insert(id, tx);
            }
            None => return Err(RpcError::Closed),
        }
        let mut line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        line.push('\n');
        let sent = {
            let mut out = lock(&self.out);
            out.write_all(line.as_bytes()).and_then(|()| out.flush())
        };
        if let Err(e) = sent {
            self.forget(id);
            return Err(if self.closed() { RpcError::Closed } else { RpcError::Io(e.to_string()) });
        }
        let got = match wait {
            Some(d) => rx.recv_timeout(d).map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => RpcError::Timeout,
                mpsc::RecvTimeoutError::Disconnected => RpcError::Closed,
            }),
            None => rx.recv().map_err(|_| RpcError::Closed),
        };
        if got.is_err() {
            self.forget(id);
        }
        got?
    }

    fn forget(&self, id: u64) {
        if let Some(w) = lock(&self.waiting).as_mut() {
            w.remove(&id);
        }
    }
}

/// Read answers until `input` ends, each to the call waiting for it; then every call still
/// waiting is told the other side has ended.
fn read_answers(input: impl Read, waiting: &Waiting, closed: &AtomicBool) {
    let mut lines = BufReader::new(input);
    let mut line = String::new();
    loop {
        line.clear();
        match lines.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            if !line.trim().is_empty() {
                log::debug!("chat: a line that isn't JSON from the chat program");
            }
            continue;
        };
        // A request or notification of its own has a method: nothing answers it here.
        if v.get("method").is_some() {
            continue;
        }
        let Some(id) = v.get("id").and_then(Value::as_u64) else { continue };
        let reply = match v.get("error") {
            Some(e) if !e.is_null() => Err(RpcError::Server {
                code: e.get("code").and_then(Value::as_i64).unwrap_or(0),
                message: e.get("message").and_then(Value::as_str).unwrap_or("error").to_string(),
            }),
            _ => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
        };
        let tx = lock(waiting).as_mut().and_then(|w| w.remove(&id));
        if let Some(tx) = tx {
            let _ = tx.send(reply);
        }
    }
    closed.store(true, Ordering::Relaxed);
    // Dropping the senders wakes every call still waiting with `Closed`.
    lock(waiting).take();
}
