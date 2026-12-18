//! Promail: the Chat module's page (a messaging service's) in the main window. On Windows a
//! WebView2 child window (through `wry`) is laid over the module's pane: each frame the window
//! says where the pane is and whether the page may show (`MailApp::chat_web`: hidden under its
//! dialogs and menus, and in the other modules), and this follows it. The page keeps its cookies
//! (the sign-in) in `<data folder>\chat-web`. Only the chat's own site (and its sign-in's) opens
//! inside; any other link goes to the default browser. A small script in the page (`promail_chat::script_for`)
//! says how many rooms are unread and which messages come, handed to the window
//! (`MailApp::chat_web_said`).
//!
//! It costs nothing until Chat is first opened: someone who never does has no web view. From then
//! on it's made a little after Promail starts ([`AFTER_START`]), for the unread rooms and the
//! notifications, and while it's hidden it's told to keep little memory.
//!
//! Elsewhere there's no web view: the pane offers to open the chat in the browser
//! (`Desktop::chat_web_available`).

use std::path::PathBuf;

use promail_ui_egui::MailApp;

/// How long after the start the page of someone who uses Chat is opened behind (shown, at once):
/// the mail is there first.
#[cfg(windows)]
const AFTER_START: std::time::Duration = std::time::Duration::from_secs(12);

/// Promail: how long a messaging service's page (WhatsApp, Telegram…, the heavy ones: 200 to
/// 350 MB and several processes) is kept hidden before it's let go; opened again when Chat is.
/// The company's own chat stays, for its notifications. Ten minutes, two on a modest computer
/// (`promail_model::load`).
#[cfg(windows)]
fn service_kept_hidden() -> std::time::Duration {
    std::time::Duration::from_secs(promail_engine::model::load::knobs().chat_hidden_secs)
}

/// Whether `url` is one of the messaging services' (not a company's own chat).
#[cfg(windows)]
fn is_service(url: &str) -> bool {
    promail_engine::CHAT_SERVICES.iter().any(|s| s.url == url)
}

/// The web view, while there is one.
pub(crate) struct ChatWebView {
    /// Where the page keeps its cookies and storage.
    #[cfg_attr(not(windows), allow(dead_code))]
    dir: Option<PathBuf>,
    #[cfg(windows)]
    host: Option<imp::Host>,
    /// The address it couldn't be made for (not tried again until the address changes).
    #[cfg(windows)]
    failed_for: Option<String>,
    /// Chat was opened before on this computer (its folder is there).
    #[cfg(windows)]
    used: bool,
    #[cfg(windows)]
    started: std::time::Instant,
    /// Since when the page is hidden (`None`: shown, or none).
    #[cfg(windows)]
    hidden_since: Option<std::time::Instant>,
}

impl ChatWebView {
    /// The data folder `root`'s `chat-web` keeps the page's data.
    pub(crate) fn new(root: Option<PathBuf>) -> ChatWebView {
        let dir = root.map(|r| r.join("chat-web"));
        ChatWebView {
            #[cfg(windows)]
            used: dir.as_ref().is_some_and(|d| d.is_dir()),
            #[cfg(windows)]
            started: std::time::Instant::now(),
            dir,
            #[cfg(windows)]
            host: None,
            #[cfg(windows)]
            failed_for: None,
            #[cfg(windows)]
            hidden_since: None,
        }
    }

    /// After the window's frame: the page placed (made the first time), and what it said handed
    /// to the window.
    #[cfg(windows)]
    pub(crate) fn follow(&mut self, app: &mut MailApp, frame: &eframe::Frame, ctx: &egui::Context) {
        let want = app.chat_web();
        let Some(url) = want.url.clone() else {
            self.host = None;
            self.failed_for = None;
            return;
        };
        if self.host.as_ref().is_some_and(|h| h.url != url) {
            self.host = None;
        }
        if want.visible {
            self.hidden_since = None;
        } else if self.host.is_some() && is_service(&url) {
            // A service's page hidden for long is let go (its memory and processes).
            let since = *self.hidden_since.get_or_insert_with(std::time::Instant::now);
            let left = service_kept_hidden().saturating_sub(since.elapsed());
            if left.is_zero() {
                log::info!("chat: the hidden page was let go, for its memory");
                self.host = None;
                self.hidden_since = None;
                return;
            }
            ctx.request_repaint_after(left);
        }
        if self.host.is_none() && !want.visible {
            // Not asked for yet: never, or not before the mail is there; a service's page only
            // when Chat is opened.
            let left = AFTER_START.saturating_sub(self.started.elapsed());
            if !self.used || !left.is_zero() || is_service(&url) {
                if self.used {
                    ctx.request_repaint_after(left);
                }
                return;
            }
        }
        if self.host.is_none() && self.failed_for.as_deref() != Some(url.as_str()) {
            // A web view of the system's: a panic in it (a handle it didn't take) is caught, said,
            // and the pane offers the browser.
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| imp::Host::new(frame, &url, self.dir.clone(), &want, ctx.clone())));
            match made {
                Ok(Ok(h)) => {
                    self.host = Some(h);
                    self.used = true;
                    self.failed_for = None;
                    app.chat_web_failed(None);
                }
                Ok(Err(e)) => self.failed(app, &url, e),
                Err(_) => self.failed(app, &url, "the web view stopped unexpectedly".into()),
            }
        }
        if let Some(h) = &mut self.host {
            h.follow(&want);
        }
        self.drain(app, ctx);
    }

    #[cfg(windows)]
    fn failed(&mut self, app: &mut MailApp, url: &str, why: String) {
        log::warn!("chat: the web view couldn't be made: {why}");
        self.host = None;
        self.failed_for = Some(url.to_string());
        app.chat_web_failed(Some(why));
    }

    #[cfg(not(windows))]
    pub(crate) fn follow(&mut self, _app: &mut MailApp, _frame: &eframe::Frame, _ctx: &egui::Context) {}

    /// What the page said since, handed to the window (each frame, the window put away too), and
    /// the links it was asked to open, opened in the browser.
    #[cfg(windows)]
    pub(crate) fn drain(&mut self, app: &mut MailApp, ctx: &egui::Context) {
        let Some(h) = &self.host else { return };
        let (said, links) = h.take();
        if said.is_empty() && links.is_empty() {
            return;
        }
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(false));
        for s in said {
            app.chat_web_said(&s, focused);
        }
        for l in links {
            if let Err(e) = app.services.open_url(&l) {
                log::warn!("chat: a link couldn't be opened: {e}");
            }
        }
    }

    #[cfg(not(windows))]
    pub(crate) fn drain(&mut self, _app: &mut MailApp, _ctx: &egui::Context) {}

    /// Promail closes: the web view goes first (its window is a child of the main one).
    pub(crate) fn close(&mut self) {
        #[cfg(windows)]
        {
            self.host = None;
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use promail_engine::chat_opens_inside;
    use promail_ui_egui::promail_chat::{ChatWeb, script_for};
    use wry::dpi::{PhysicalPosition, PhysicalSize};
    use wry::raw_window_handle::HasWindowHandle;
    use wry::{MemoryUsageLevel, NewWindowResponse, Rect, Theme, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

    /// What the page's handlers left for the window (they run on this thread, as Windows
    /// delivers the web view's events).
    #[derive(Default)]
    struct Inbox {
        said: Vec<String>,
        links: Vec<String>,
        /// A page of the chat's own it asked to open in a new window (a service's sign-in): here.
        here: Option<String>,
    }

    /// The most kept between two frames (a page gone wrong can't fill the memory).
    const KEPT: usize = 200;

    pub(super) struct Host {
        view: WebView,
        /// Kept for as long as the view (its data folder).
        _context: WebContext,
        pub(super) url: String,
        inbox: Rc<RefCell<Inbox>>,
        visible: Option<bool>,
        rect: [i32; 4],
        dark: bool,
    }

    fn bounds(r: [i32; 4]) -> Rect {
        let [x, y, w, h] = r;
        Rect { position: PhysicalPosition::new(x, y).into(), size: PhysicalSize::new(w.max(1) as u32, h.max(1) as u32).into() }
    }

    fn theme(dark: bool) -> Theme {
        if dark { Theme::Dark } else { Theme::Light }
    }

    /// Hidden, the page keeps running (its rooms, its notifications) in little memory.
    fn memory(visible: bool) -> MemoryUsageLevel {
        if visible { MemoryUsageLevel::Normal } else { MemoryUsageLevel::Low }
    }

    impl Host {
        pub(super) fn new(
            parent: &impl HasWindowHandle,
            url: &str,
            dir: Option<PathBuf>,
            want: &ChatWeb,
            ctx: egui::Context,
        ) -> Result<Host, String> {
            if let Some(d) = &dir {
                let _ = std::fs::create_dir_all(d);
            }
            let inbox = Rc::new(RefCell::new(Inbox::default()));
            let mut context = WebContext::new(dir);
            let (ipc_inbox, ipc_ctx, ipc_site) = (Rc::clone(&inbox), ctx.clone(), url.to_string());
            let (nav_inbox, nav_ctx, nav_site) = (Rc::clone(&inbox), ctx.clone(), url.to_string());
            let (new_inbox, new_ctx, new_site) = (Rc::clone(&inbox), ctx, url.to_string());
            let view = WebViewBuilder::new_with_web_context(&mut context)
                .with_url(url)
                .with_bounds(bounds(want.rect))
                .with_visible(want.visible)
                .with_focused(false)
                .with_initialization_script(script_for(url))
                .with_theme(theme(want.dark))
                // Only the chat's own pages may speak to Promail.
                .with_ipc_handler(move |request: wry::http::Request<String>| {
                    if !chat_opens_inside(&request.uri().to_string(), &ipc_site) {
                        return;
                    }
                    let mut i = ipc_inbox.borrow_mut();
                    if i.said.len() < KEPT {
                        i.said.push(request.into_body());
                    }
                    ipc_ctx.request_repaint();
                })
                // The chat's site opens inside; anything else in the browser.
                .with_navigation_handler(move |to: String| {
                    if chat_opens_inside(&to, &nav_site) || to == "about:blank" {
                        return true;
                    }
                    if to.starts_with("https://") || to.starts_with("http://") || to.starts_with("mailto:") {
                        let mut i = nav_inbox.borrow_mut();
                        if i.links.len() < KEPT {
                            i.links.push(to);
                        }
                        nav_ctx.request_repaint();
                    }
                    false
                })
                // A link to open in a new window (Campfire's `target="_blank"`): the browser.
                .with_new_window_req_handler(move |to: String, _features| {
                    if chat_opens_inside(&to, &new_site) && !promail_engine::same_origin(&to, &new_site) {
                        new_inbox.borrow_mut().here = Some(to);
                        new_ctx.request_repaint();
                    } else if to.starts_with("https://") || to.starts_with("http://") || to.starts_with("mailto:") {
                        let mut i = new_inbox.borrow_mut();
                        if i.links.len() < KEPT {
                            i.links.push(to);
                        }
                        new_ctx.request_repaint();
                    }
                    NewWindowResponse::Deny
                })
                .build_as_child(parent)
                .map_err(|e| e.to_string())?;
            let _ = view.set_memory_usage_level(memory(want.visible));
            Ok(Host { view, _context: context, url: url.to_string(), inbox, visible: Some(want.visible), rect: want.rect, dark: want.dark })
        }

        /// The window's wishes for this frame, carried out where they changed.
        pub(super) fn follow(&mut self, want: &ChatWeb) {
            let here = self.inbox.borrow_mut().here.take();
            if let Some(to) = here
                && let Err(e) = self.view.load_url(&to)
            {
                log::warn!("chat: {e}");
            }
            if want.visible && want.rect != self.rect {
                self.rect = want.rect;
                if let Err(e) = self.view.set_bounds(bounds(want.rect)) {
                    log::warn!("chat: the page couldn't be placed: {e}");
                }
            }
            if self.visible != Some(want.visible) {
                self.visible = Some(want.visible);
                if let Err(e) = self.view.set_visible(want.visible) {
                    log::warn!("chat: the page couldn't be shown or hidden: {e}");
                }
                let _ = self.view.set_memory_usage_level(memory(want.visible));
                // Hidden: the keys go back to the window.
                if !want.visible {
                    let _ = self.view.focus_parent();
                }
            }
            if want.dark != self.dark {
                self.dark = want.dark;
                let _ = self.view.set_theme(theme(want.dark));
            }
            if let Some(to) = &want.navigate
                && chat_opens_inside(to, &self.url)
                && let Err(e) = self.view.load_url(to)
            {
                log::warn!("chat: {e}");
            }
            if want.reload
                && let Err(e) = self.view.reload()
            {
                log::warn!("chat: {e}");
            }
        }

        /// What the page said, and the links it asked to open, since the last call.
        pub(super) fn take(&self) -> (Vec<String>, Vec<String>) {
            let mut i = self.inbox.borrow_mut();
            (std::mem::take(&mut i.said), std::mem::take(&mut i.links))
        }
    }
}
