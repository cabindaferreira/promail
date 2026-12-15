//! Promail: people's photos from the internet ([`crate::web_photos`]), looked for on threads of
//! the pool's own: never behind an account's sync, whether or not its mail is connected, and
//! without signing in an account that looks for mail only when asked. An on-premises Exchange
//! account's own server is still asked first, on its thread, when it runs
//! (`account/directory.rs`); it hands over here when the server has none.

use std::path::PathBuf;
use std::sync::OnceLock;

use super::*;
use crate::web_photos::{Answer, Disk, Finder};

/// How many people are looked for at once: a slow site doesn't hold up the others.
const THREADS: usize = 3;

/// One person to look for.
struct Ask {
    account: String,
    email: String,
    /// Working offline: only what's kept on disk.
    offline: bool,
}

/// The threads that look for photos on the internet, started when first asked.
#[derive(Clone)]
pub(super) struct WebPhotos {
    tx: Arc<Mutex<Option<Sender<Ask>>>>,
    /// Where what was found is kept (`<data>/photos`).
    dir: PathBuf,
    sink: Sink,
}

impl WebPhotos {
    pub(super) fn new(sink: Sink, dir: PathBuf) -> WebPhotos {
        WebPhotos { tx: Arc::default(), dir, sink }
    }

    /// Look for `email`'s photo; answered by [`Event::Photo`] (`account` as asked).
    pub(super) fn ask(&self, account: String, email: String, offline: bool) {
        let mut tx = lock(&self.tx);
        if tx.is_none() {
            match self.start() {
                Ok(t) => *tx = Some(t),
                Err(e) => {
                    drop(tx);
                    return self.sink.emit(Event::Photo { account, email, photo: None, error: Some(e.to_string()), logo: false });
                }
            }
        }
        let sent = tx.as_ref().map(|t| t.send(Ask { account, email, offline }));
        if let Some(Err(mpsc::SendError(a))) = sent {
            // Its threads ended (each panicked): started again next time.
            *tx = None;
            drop(tx);
            self.sink.emit(Event::Photo { account: a.account, email: a.email, photo: None, error: Some("photos: stopped".into()), logo: false });
        }
    }

    fn start(&self) -> std::io::Result<Sender<Ask>> {
        let (tx, rx) = mpsc::channel::<Ask>();
        let rx = Arc::new(Mutex::new(rx));
        let finder: Arc<OnceLock<Finder>> = Arc::default();
        let mut started = 0;
        let mut failed = None;
        // Promail: fewer on a modest computer.
        for _ in 0..THREADS.min(mailcraft_model::load::knobs().photo_threads.max(1)) {
            let (rx, finder, sink, dir) = (rx.clone(), finder.clone(), self.sink.clone(), self.dir.clone());
            match routing::spawn("mail-photos", move || work(&rx, &finder, &sink, dir)) {
                Ok(()) => started += 1,
                Err(e) => failed = Some(e),
            }
        }
        match failed {
            Some(e) if started == 0 => Err(e),
            _ => Ok(tx),
        }
    }
}

/// A thread's work: each person asked, one after the other, till the pool goes.
fn work(rx: &Mutex<Receiver<Ask>>, finder: &OnceLock<Finder>, sink: &Sink, dir: PathBuf) {
    // On this thread, not the window's: what's on disk is looked through (and pruned) first.
    let finder = finder.get_or_init(|| Finder::new(Some(Disk::new(dir))));
    loop {
        let Ok(Ask { account, email, offline }) = lock(rx).recv() else { return };
        let mut get = crate::web_photos::get_public;
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| finder.find(&email, offline, &mut get)))
            .unwrap_or_else(|_| Answer::Failed("looking for the photo failed unexpectedly".into()));
        let (photo, logo, error) = match answer {
            Answer::Person(p) => (Some(p), false, None),
            Answer::Logo(p) => (Some(p), true, None),
            Answer::None => (None, false, None),
            Answer::Failed(e) => (None, false, Some(e)),
        };
        sink.emit(Event::Photo { account, email, photo, error, logo });
    }
}
