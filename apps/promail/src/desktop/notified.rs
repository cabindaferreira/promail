//! New mail announced, and the notification clicked (issue #273): what it was about, kept for the
//! window's next frame, and the window woken for it (minimized or in the notification area, it
//! draws none by itself).
//!
//! Windows: a toast of Promail's own carries a `promail:` link that reaches this Promail
//! (`platform/toast/link.rs`), so one clicked in the notification centre comes back through a
//! launch, as a link opened does; without one (a portable copy, or one installed before the
//! installer registered the link), its click while it shows. Linux
//! and the BSDs: the notification's default action, a click on it, while the notification server
//! keeps it (its list of them too). macOS: a click, in Notification Center too, until it's
//! cleared.

use std::sync::{Arc, Mutex, PoisonError};

use promail_engine::model::MessageKey;

/// How this Promail announces mail: portable (Windows: nothing written to the registry), and
/// on which data folder it runs (a notification's link starts the Promail on that one). Only
/// Windows' toasts carry a link.
#[derive(Clone, Debug, Default)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct Sending {
    pub(crate) portable: bool,
    pub(crate) root: Option<std::path::PathBuf>,
}

pub(crate) use crate::platform::Chime;

/// Show a notification, `opens` the message a click shows, with `chime`'s sound; on the calling
/// thread (the notification service can be slow), which waits for the click where that's how it
/// comes.
#[cfg(windows)]
pub(crate) fn send(title: &str, body: &str, opens: Option<MessageKey>, clicks: &Clicks, sending: &Sending, chime: Chime) {
    send_toast(&Said { lines: &[title, body], ..Said::default() }, opens, clicks, sending, chime);
}

/// Promail: new mail's, with its first words, the mailbox it came to and, about one message,
/// buttons to answer it and mark it read.
#[cfg(windows)]
pub(crate) fn send_mail(note: &promail_ui_egui::promail_notify::MailNote, clicks: &Clicks, sending: &Sending) {
    let lines = [note.title.as_str(), note.subject.as_str(), note.preview.as_str()];
    let said = Said { lines: &lines, mailbox: &note.mailbox, buttons: note.one, photo: note.photo.as_deref() };
    send_toast(&said, note.opens.clone(), clicks, sending, chime(note));
}

/// The sound a new mail notification plays.
fn chime(note: &promail_ui_egui::promail_notify::MailNote) -> Chime {
    if !note.sound {
        return Chime::Silent;
    }
    crate::platform::tones::named(&note.tone).map_or(Chime::NewMail, Chime::Tone)
}

/// What a toast shows.
#[cfg(windows)]
#[derive(Default)]
struct Said<'a> {
    lines: &'a [&'a str],
    mailbox: &'a str,
    /// It's about one message: with buttons.
    buttons: bool,
    /// The mailbox's picture, a PNG.
    photo: Option<&'a [u8]>,
}

#[cfg(not(windows))]
pub(crate) fn send_mail(note: &promail_ui_egui::promail_notify::MailNote, clicks: &Clicks, sending: &Sending) {
    send(&note.title, &note.body(), note.opens.clone(), clicks, sending, chime(note));
}

#[cfg(windows)]
fn send_toast(said: &Said<'_>, opens: Option<MessageKey>, clicks: &Clicks, sending: &Sending, chime: Chime) {
    use crate::platform::toast;
    use promail_engine::model::app_link::{Button, button_link, show_link};
    use promail_ui_egui::i18n::t;
    // Windows names a toast after its app id, and shows one only for an id it knows. A portable
    // copy writes nothing to the registry: it uses an installed Promail's, else PowerShell's.
    let ours = if sending.portable { toast::installed() } else { toast::registered() };
    let app_id = if ours { toast::APP_ID } else { toast::POWERSHELL };
    let reaches = !sending.portable && sending.root.as_deref().is_some_and(toast::link_ready);
    log::info!(
        "notification shown as {}, {}",
        if ours { "Promail" } else { "PowerShell" },
        if reaches { "a click starting its link" } else { "its click waited for" }
    );
    // A button is a link: none where links don't reach this Promail.
    let buttons = match &opens {
        Some(key) if reaches && said.buttons => {
            vec![
                (t("Open").to_string(), show_link(Some(key))),
                (t("Reply").to_string(), button_link(Button::Reply, key)),
                (t("Mark as read").to_string(), button_link(Button::Read, key)),
            ]
        }
        _ => Vec::new(),
    };
    let toast = toast::Toast {
        lines: said.lines,
        under: said.mailbox,
        photo: said.photo.and_then(toast::picture),
        link: reaches.then(|| show_link(opens.as_ref())),
        buttons,
        sound: toast::for_toast(chime),
    };
    match toast::show(app_id, &toast) {
        Ok(true) => {
            log::info!("notification clicked");
            clicks.clicked(opens);
        }
        Ok(false) => {}
        Err(e) => log::warn!("notification: {e}"),
    }
}

/// The most notifications waited on for a click at once: each holds a thread until it's clicked
/// or gone, which on macOS is when it's cleared from Notification Center. One past them is shown
/// all the same, its click not followed.
#[cfg(not(windows))]
const WAITING_MAX: usize = 32;

/// [`send`] on Linux, the BSDs and macOS: notify-rust's notification, its click waited for.
#[cfg(not(windows))]
pub(crate) fn send(title: &str, body: &str, opens: Option<MessageKey>, clicks: &Clicks, _sending: &Sending, chime: Chime) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static WAITING: AtomicUsize = AtomicUsize::new(0);
    let mut n = notify_rust::Notification::new();
    n.summary(title).body(body).appname("Promail");
    // A click on the notification is its default action (the freedesktop spec); on a Mac it's
    // reported by itself, and an action would be a button.
    #[cfg(not(target_os = "macos"))]
    n.action("default", promail_ui_egui::i18n::t("Open"));
    // The freedesktop sound theme's new mail sound or its alarm; a Mac's own sound for either.
    match chime {
        Chime::Silent => {}
        _ if cfg!(target_os = "macos") => {
            n.sound_name("default");
        }
        Chime::NewMail | Chime::Tone(_) => {
            n.sound_name("message-new-email");
        }
        Chime::Reminder => {
            n.sound_name("alarm-clock-elapsed");
        }
    }
    match n.show() {
        Ok(shown) => {
            if WAITING.fetch_add(1, Ordering::SeqCst) >= WAITING_MAX {
                WAITING.fetch_sub(1, Ordering::SeqCst);
                log::info!("notification: {WAITING_MAX} already wait for a click; this one's isn't followed");
                // Dropped, on a Mac it goes out by itself.
                return;
            }
            shown.wait_for_action(|action| {
                if action == "default" {
                    log::info!("notification clicked");
                    clicks.clicked(opens);
                }
            });
            WAITING.fetch_sub(1, Ordering::SeqCst);
        }
        Err(e) => log::warn!("notification: {e}"),
    }
}

/// The click waiting for the window, and the window to wake.
#[derive(Clone, Default)]
pub(crate) struct Clicks {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Default)]
struct Inner {
    /// Clicked: the message it was about (`None`: nothing in particular).
    clicked: Option<Option<MessageKey>>,
    wake: Option<egui::Context>,
}

impl Clicks {
    /// Clicks that wake `ctx`'s window.
    pub(crate) fn waking(ctx: &egui::Context) -> Clicks {
        let c = Clicks::default();
        c.inner.lock().unwrap_or_else(PoisonError::into_inner).wake = Some(ctx.clone());
        c
    }

    /// A notification about `opens` clicked: kept (the latest), the window woken.
    pub(crate) fn clicked(&self, opens: Option<MessageKey>) {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.clicked = Some(opens);
        if let Some(ctx) = &inner.wake {
            promail_ui_egui::wake(ctx);
        }
    }

    /// The click since last asked, if any.
    pub(crate) fn take(&self) -> Option<Option<MessageKey>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner).clicked.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click is kept until it's taken, once; the latest of two before then.
    #[test]
    fn a_click_is_taken_once() {
        let c = Clicks::default();
        assert_eq!(c.take(), None);
        let key = |uid| MessageKey { account: "a".into(), folder: "INBOX".into(), validity: 1, uid };
        c.clicked(Some(key(1)));
        c.clone().clicked(Some(key(2)));
        assert_eq!(c.take(), Some(Some(key(2))));
        assert_eq!(c.take(), None);
        c.clicked(None);
        assert_eq!(c.take(), Some(None));
    }
}
