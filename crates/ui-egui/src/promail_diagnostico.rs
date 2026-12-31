//! Promail: Help › Send diagnostics. A new message to the organisation's support address
//! (`supportEmail` in its profile; none: To left empty) with what IT needs to tell why this copy
//! is slow or misbehaves: its version, the system, how much mail it keeps, its data folder's
//! size, how long its frames take and the log's last `slow:` lines. Never a message's content
//! or subject, anyone's address, nor a password: only counts and timings, and any address a log
//! line might name is taken out. The person sees the message before sending it.

use std::path::Path;
use std::time::Duration;

use promail_engine::Session;
use serde_json::json;

use crate::MailApp;

/// How many frames' times are kept.
const FRAMES_KEPT: usize = 600;
/// How many of the log's `slow:` lines are put in.
const SLOW_LINES: usize = 50;
/// The longest a log line is put in.
const LINE_MAX: usize = 300;
/// The most files counted for the data folder's size (a guess past it).
const FILES_MAX: usize = 200_000;
/// A frame this long is counted as slow (as the log says of it).
const SLOW_FRAME: Duration = Duration::from_millis(400);

/// How long the window's last frames took.
#[derive(Debug, Default)]
pub struct FrameTimes {
    last: std::collections::VecDeque<Duration>,
    count: u64,
    slow: u64,
}

impl FrameTimes {
    pub fn add(&mut self, took: Duration) {
        if self.last.len() == FRAMES_KEPT {
            self.last.pop_front();
        }
        self.last.push_back(took);
        self.count += 1;
        if took >= SLOW_FRAME {
            self.slow += 1;
        }
    }

    /// The median, the 99th percentile and the longest of the frames kept.
    fn summary(&self) -> Option<(Duration, Duration, Duration)> {
        let mut t: Vec<Duration> = self.last.iter().copied().collect();
        t.sort();
        let at = |p: usize| t.get(t.len().saturating_sub(1) * p / 100).copied().unwrap_or_default();
        (!t.is_empty()).then(|| (at(50), at(99), t.last().copied().unwrap_or_default()))
    }
}

/// What the message says, from what can be found out here.
pub struct Facts<'a> {
    pub version: &'a str,
    /// The log's text, when it could be read.
    pub log: Option<&'a str>,
    /// The data folder's size in bytes and whether it's a guess (too many files to count).
    pub data_size: Option<(u64, bool)>,
    pub frames: &'a FrameTimes,
    /// What the performance profile is and why (Settings › General).
    pub performance: Option<String>,
}

/// The message's subject.
pub fn subject(version: &str) -> String {
    crate::sayf!("Diagnóstico do Promail {version}" => "Promail diagnostics {version}")
}

/// The message's text: counts and timings only.
pub fn body(s: &Session, f: &Facts) -> String {
    let mut out = String::new();
    let mut line = |l: String| {
        out.push_str(&l);
        out.push('\n');
    };
    line(crate::say("Diagnóstico do Promail").into());
    line(crate::say("(Sem conteúdo de mensagens, assuntos, endereços nem palavras-passe.)").into());
    line(String::new());
    line(crate::sayf!("Versão: {}" => "Version: {}", f.version));
    line(crate::sayf!("Sistema: {} ({})" => "System: {} ({})", std::env::consts::OS, std::env::consts::ARCH));
    let folders: usize = s.accounts.iter().map(|a| a.folders.len()).sum();
    let messages: u64 = s.accounts.iter().flat_map(|a| &a.folders).map(|f| u64::from(f.total)).sum();
    line(crate::sayf!("Contas: {}" => "Accounts: {}", s.accounts.len()));
    line(crate::sayf!("Pastas: {folders}" => "Folders: {folders}"));
    line(crate::sayf!("Mensagens guardadas no PC: {messages}" => "Messages kept on the PC: {messages}"));
    line(crate::sayf!("Pastas em memória: {} ({} resumos)" => "Folders in memory: {} ({} summaries)", s.cached_folders().0, s.cached_folders().1));
    line(match f.data_size {
        Some((bytes, guess)) => {
            crate::sayf!("Tamanho da pasta de dados: {}{}" => "Size of the data folder: {}{}", size(bytes), if guess { crate::say(" (pelo menos)") } else { "" })
        }
        None => crate::say("Tamanho da pasta de dados: desconhecido").into(),
    });
    if let Some(p) = &f.performance {
        line(crate::sayf!("Desempenho: {p}" => "Performance: {p}"));
    }
    match f.frames.summary() {
        Some((p50, p99, max)) => line(
            crate::sayf!("Fotogramas ({} nesta sessão, {} lentos): mediana {} ms, p99 {} ms, máximo {} ms (últimos {})" => "Frames ({} this session, {} slow): median {} ms, p99 {} ms, maximum {} ms (last {})",
                f.frames.count,
                f.frames.slow,
                p50.as_millis(),
                p99.as_millis(),
                max.as_millis(),
                f.frames.last.len()
            ),
        ),
        None => line(crate::say("Fotogramas: ainda sem medições").into()),
    }
    line(String::new());
    match f.log {
        Some(log) => {
            let slow = slow_lines(log);
            line(crate::sayf!("Últimas linhas «slow:» do registo ({}):" => "Last “slow:” lines of the log ({}):", slow.len()));
            if slow.is_empty() {
                line(crate::say("(nenhuma)").into());
            }
            for l in slow {
                line(l);
            }
        }
        None => line(crate::say("Registo: não foi possível lê-lo.").into()),
    }
    out
}

/// The log's last `slow:` lines, each cut short and with any address in it taken out.
pub fn slow_lines(log: &str) -> Vec<String> {
    let mut lines: Vec<String> = log.lines().rev().filter(|l| l.contains("slow:")).take(SLOW_LINES).map(scrubbed).collect();
    lines.reverse();
    lines
}

/// A log line with anything that looks like an address (a word with `@` in it) replaced.
fn scrubbed(l: &str) -> String {
    let words: Vec<&str> = l.split(' ').map(|w| if w.contains('@') { crate::say("[endereço]") } else { w }).collect();
    words.join(" ").chars().filter(|c| !c.is_control()).take(LINE_MAX).collect()
}

/// A size as people read it.
fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{bytes} B") } else { format!("{v:.1} {}", UNITS[u]) }
}

/// The size of what's in `dir`, and whether there were too many files to count them all.
pub fn folder_size(dir: &Path) -> Option<(u64, bool)> {
    let mut stack = vec![dir.to_path_buf()];
    let (mut total, mut files) = (0u64, 0usize);
    std::fs::metadata(dir).ok()?;
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            files += 1;
            if files > FILES_MAX {
                return Some((total, true));
            }
            match e.metadata() {
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => total = total.saturating_add(m.len()),
                Err(_) => {}
            }
        }
    }
    Some((total, false))
}

impl MailApp {
    /// Help › Send diagnostics: the message opened, to be looked at and sent by the person.
    pub(crate) fn send_diagnostics(&mut self) {
        let version = env!("CARGO_PKG_VERSION");
        let log = self.services.log_file().and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned());
        let data_size = self.services.data_folder().and_then(|(d, _)| folder_size(&d));
        let performance = self.session.performance_said();
        let facts = Facts { version, log: log.as_deref(), data_size, frames: &self.ui.frame_times, performance };
        let text = body(&self.session, &facts);
        let to = self.session.org.support_email.clone().unwrap_or_default();
        if self.answer("mail.new", json!({"to": to})).is_some() {
            self.run("compose.update", json!({"subject": subject(version), "body": text}));
        }
    }
}
