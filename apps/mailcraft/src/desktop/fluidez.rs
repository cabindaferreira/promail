//! Promail: keeping the window quick on a modest computer.
//!
//! - **Pacing.** A window drawn by the processor (WARP, or a card without DirectX 12) pays for
//!   every frame with all its cores; a mouse moving over it asked for a frame at each move, and
//!   the frames kept the processor busy, the mail's threads and the user's other programs
//!   waiting. Frames that only follow the pointer, or a timer, are paced ([`Pace`]): at most one
//!   each [`SOFTWARE_GAP`] (or [`LOW_GAP`] on a Low profile with a card); the moves in between
//!   are taken together in the next frame. A key, a click or text is never held.
//! - **The memory of a window put away** ([`Trim`]): on a Low profile, Windows is told it may
//!   take back the memory Promail isn't using while it's minimized or in the notification area,
//!   for the programs in front.
//! - **A watch on the window's thread** ([`watch`]): a frame stuck for over a second says in the
//!   log where (`slow: the window was stuck…`), as it goes and as it ends, for Help › Send
//!   diagnostics.

use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// The least time between paced frames of a window drawn by the processor (15 a second).
pub const SOFTWARE_GAP: Duration = Duration::from_millis(66);
/// And on a Low profile with a graphics card (30 a second).
pub const LOW_GAP: Duration = Duration::from_millis(33);

/// Whether a frame's input can wait: only the pointer moving (or nothing: a timer, a wake).
pub fn can_wait(events: &[egui::Event]) -> bool {
    events.iter().all(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_) | egui::Event::WindowFocused(_)))
}

/// Pacing of the frames that can wait.
#[derive(Default)]
pub struct Pace {
    last: Option<Instant>,
}

impl Pace {
    /// How long this frame waits before it's drawn: `gap` since the last, when it can wait.
    pub fn wait_for(&mut self, now: Instant, gap: Option<Duration>, can_wait: bool) -> Duration {
        let wait = match (gap, self.last, can_wait) {
            (Some(gap), Some(last), true) => gap.saturating_sub(now.saturating_duration_since(last)),
            _ => Duration::ZERO,
        };
        self.last = Some(now + wait);
        wait
    }

    /// Before a frame: waits as [`Pace::wait_for`] says.
    pub fn before_frame(&mut self, ctx: &egui::Context, gap: Option<Duration>) {
        let can = ctx.input(|i| can_wait(&i.events));
        let wait = self.wait_for(Instant::now(), gap, can);
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }
}

/// The gap for the window as it's drawn: by the processor, or on a Low profile.
pub fn gap(software: bool, low: bool) -> Option<Duration> {
    if software {
        Some(SOFTWARE_GAP)
    } else if low {
        Some(LOW_GAP)
    } else {
        None
    }
}

/// The memory of a window put away, given back once each time it's put away.
#[derive(Default)]
pub struct Trim {
    done: bool,
}

impl Trim {
    pub fn follow(&mut self, away: bool, low: bool) {
        if !away {
            self.done = false;
            return;
        }
        if self.done || !low {
            return;
        }
        self.done = true;
        give_back_memory();
    }
}

#[cfg(windows)]
fn give_back_memory() {
    match winsafe::HPROCESS::GetCurrentProcess().EmptyWorkingSet() {
        Ok(()) => log::info!("memory: given back to Windows while the window is put away"),
        Err(e) => log::warn!("memory: not given back: {e}"),
    }
}

#[cfg(not(windows))]
fn give_back_memory() {}

/// The watch on the window's thread.
pub mod watch {
    use super::*;

    /// Where the window's thread is: 0 nowhere watched.
    static PHASE: AtomicU8 = AtomicU8::new(0);
    /// When it went there, in ms since [`START`] (0: not there).
    static SINCE: AtomicU64 = AtomicU64::new(0);
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

    /// The places named.
    pub const PHASES: [&str; 5] = ["", "waiting for the window's state", "the mail's logic", "drawing the window", "the chat's page"];
    pub const LOCK: u8 = 1;
    pub const LOGIC: u8 = 2;
    pub const UI: u8 = 3;
    pub const CHAT: u8 = 4;

    /// How long the thread may stay in one place before it's said.
    pub const STUCK: Duration = Duration::from_millis(1000);

    fn now_ms() -> u64 {
        START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
    }

    /// The thread goes to `phase`.
    pub fn enter(phase: u8) {
        PHASE.store(phase, Ordering::Relaxed);
        SINCE.store(now_ms(), Ordering::Relaxed);
    }

    /// The thread leaves what it was in; one that was stuck says for how long.
    pub fn leave() {
        let since = SINCE.swap(0, Ordering::Relaxed);
        if since > 0 {
            let took = now_ms().saturating_sub(since);
            if took >= STUCK.as_millis() as u64 {
                let phase = PHASES.get(PHASE.load(Ordering::Relaxed) as usize).copied().unwrap_or("");
                log::warn!("slow: the window was stuck {took} ms in {phase}");
            }
        }
    }

    /// The watcher: says a stuck thread as it's stuck (a window that never comes back still
    /// leaves a line), once for each time.
    pub fn start() {
        let _ = START.get_or_init(Instant::now);
        let spawned = std::thread::Builder::new().name("window-watch".into()).spawn(|| {
            let mut said = 0;
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let since = SINCE.load(Ordering::Relaxed);
                if since == 0 || since == said {
                    continue;
                }
                let stuck = now_ms().saturating_sub(since);
                if stuck >= 3 * STUCK.as_millis() as u64 {
                    said = since;
                    let phase = PHASES.get(PHASE.load(Ordering::Relaxed) as usize).copied().unwrap_or("");
                    log::warn!("slow: the window is stuck for {stuck} ms so far in {phase}");
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("window-watch: not started: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_frames_that_can_wait_are_paced() {
        let mut p = Pace::default();
        let t = Instant::now();
        let gap = Some(SOFTWARE_GAP);
        assert_eq!(p.wait_for(t, gap, true), Duration::ZERO, "the first frame");
        assert_eq!(p.wait_for(t + Duration::from_millis(16), gap, true), Duration::from_millis(50));
        assert_eq!(p.wait_for(t + Duration::from_millis(70), gap, false), Duration::ZERO, "a key is never held");
        assert_eq!(p.wait_for(t + Duration::from_millis(500), gap, true), Duration::ZERO, "long after");
        assert_eq!(p.wait_for(t + Duration::from_millis(501), None, true), Duration::ZERO, "a quick computer");
    }

    #[test]
    fn what_can_wait() {
        assert!(can_wait(&[]));
        assert!(can_wait(&[egui::Event::PointerMoved(egui::pos2(1.0, 1.0))]));
        assert!(!can_wait(&[egui::Event::PointerMoved(egui::pos2(1.0, 1.0)), egui::Event::Text("a".into())]));
        assert!(!can_wait(&[egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE
        }]));
        assert_eq!(gap(true, false), Some(SOFTWARE_GAP));
        assert_eq!(gap(false, true), Some(LOW_GAP));
        assert_eq!(gap(false, false), None);
    }
}
