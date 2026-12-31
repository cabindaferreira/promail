//! Promail's Chat module: a messaging service (the company's Campfire, WhatsApp, Telegram…:
//! `Session::chat_url`) shown inside the window. The page itself is a web view of the system's (WebView2 on Windows) that the app
//! lays over the module's pane: each frame the pane says where it goes ([`ChatWeb`], asked for
//! with [`MailApp::chat_web`]) and whether it may show, since a web view is always drawn over the
//! window's own drawing — it's hidden while a dialog, a menu or another of the window's layers
//! would be under it. What the page says (unread rooms, messages come) comes back through
//! [`MailApp::chat_web_said`]. Where there is no web view (Linux, the browser, the tests), the
//! pane offers to open the chat in the browser.
//!
//! Its words are Portuguese, written here, as the rest of Promail's own.

use egui::{Rect, RichText, Sense, Ui, vec2};
use promail_engine::{CHAT_SERVICES, COMPANY_SERVICE, Module, Session};
use serde_json::json;

use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::{Action, MailApp, UiState, widgets};

/// What the Chat module keeps between frames.
#[derive(Default)]
pub struct ChatUi {
    /// The top bar's search, in Chat (Enter searches the chat's messages).
    pub(crate) query: String,
    /// Whether the app can show the page inside the window (set each frame from its services).
    pub(crate) embeds: bool,
    /// Where the page goes in this frame, in points (none: the pane isn't showing it).
    pub(crate) area: Option<Rect>,
    /// Why the app couldn't show the page inside the window (it's offered in the browser then).
    pub(crate) failed: Option<String>,
    /// An address within the chat to go to (a search), once.
    pub(crate) navigate: Option<String>,
    /// Load the page again, once.
    pub(crate) reload: bool,
    /// What the app was last asked ([`MailApp::chat_web`]).
    pub(crate) asked: ChatWeb,
}

/// What the app's web view should be in this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatWeb {
    /// The chat's address; none: there's no chat (no web view is wanted at all).
    pub url: Option<String>,
    /// Shown (else hidden, kept with its page and its session).
    pub visible: bool,
    /// Where, in the window's physical pixels: x, y, width, height.
    pub rect: [i32; 4],
    /// The window's theme is dark (the page follows it).
    pub dark: bool,
    /// An address within the chat to load now (once).
    pub navigate: Option<String>,
    /// Load the page again now (once).
    pub reload: bool,
}

/// Whether the page shows, and where in physical pixels: `area` the pane's room for it (in
/// points; none when Chat isn't shown), `dialog` a dialog or the File page is open, `over` the
/// rectangles of the window's own layers above the panes (menus, pop-ups, windows) this frame,
/// `ppp` the window's pixels per point. A web view is drawn over everything of the window's, so
/// it hides whenever something of the window's would be under it.
pub fn place(area: Option<Rect>, dialog: bool, over: &[Rect], ppp: f32) -> (bool, [i32; 4]) {
    let Some(a) = area else { return (false, [0; 4]) };
    let ppp = if ppp.is_finite() && ppp > 0.0 { ppp } else { 1.0 };
    let (x, y) = ((a.min.x * ppp).round(), (a.min.y * ppp).round());
    let (w, h) = ((a.max.x * ppp).round() - x, (a.max.y * ppp).round() - y);
    let rect = [x as i32, y as i32, w.max(0.0) as i32, h.max(0.0) as i32];
    let covered = dialog || over.iter().any(|r| r.intersects(a) && r.intersect(a).area() > 0.0);
    (!covered && rect[2] > 0 && rect[3] > 0, rect)
}

/// The rectangles of the window's own layers that sit above the panes now: windows, pop-ups and
/// menus (not tooltips: they come and go with the pointer, and the page would flicker).
fn layers_above(ctx: &egui::Context) -> Vec<Rect> {
    ctx.memory(|m| {
        m.areas()
            .visible_layer_ids()
            .into_iter()
            .filter(|l| matches!(l.order, egui::Order::Middle | egui::Order::Foreground | egui::Order::Debug))
            .filter_map(|l| m.area_rect(l.id))
            .collect()
    })
}

/// `text` written for a web address's query (`a b` → `a%20b`).
fn query_part(text: &str) -> String {
    let mut out = String::new();
    for b in text.trim().bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The address of the chat's search for `query` (Campfire's `/searches?q=`).
pub fn search_address(chat: &str, query: &str) -> String {
    format!("{}/searches?q={}", chat.trim_end_matches('/'), query_part(query))
}

impl MailApp {
    /// What the app's web view should be now; called once a frame after [`MailApp::ui`] (what's
    /// asked once, a search or a reload, is handed over once).
    pub fn chat_web(&mut self) -> ChatWeb {
        let mut w = self.ui.chat.asked.clone();
        w.navigate = self.ui.chat.navigate.take();
        w.reload = std::mem::take(&mut self.ui.chat.reload);
        w
    }

    /// The chat's page said `json` (its script's `window.ipc.postMessage`); `focused`: the
    /// window is the one in front. A message that comes while Chat is shown in front isn't
    /// announced.
    pub fn chat_web_said(&mut self, json: &str, focused: bool) {
        let seen = focused && self.session.module == Module::Chat && self.ui.chat.asked.visible;
        self.session.chat_page_said(json, seen);
    }

    /// The app couldn't show the page inside the window (`None`: it can again): the pane offers
    /// the browser, saying why.
    pub fn chat_web_failed(&mut self, why: Option<String>) {
        self.ui.chat.failed = why;
    }

    /// At the frame's end: where the page goes, now that every dialog and menu of the frame is
    /// known.
    pub(crate) fn place_chat_web(&mut self, ctx: &egui::Context) {
        let url = self.session.chat_url();
        let area = self.ui.chat.area.take().filter(|_| url.is_some() && self.session.module == Module::Chat);
        let dialog = self.ui.dialog.is_some() || self.ui.backstage.is_some();
        let over = if area.is_some() { layers_above(ctx) } else { Vec::new() };
        let (visible, rect) = place(area, dialog, &over, ctx.pixels_per_point());
        // Hidden, it stays where it was (nothing moves under a dialog).
        let rect = if visible || self.ui.chat.asked.rect == [0; 4] { rect } else { self.ui.chat.asked.rect };
        self.ui.chat.asked = ChatWeb { url, visible, rect, dark: self.ui.tokens.dark, navigate: None, reload: false };
    }
}

/// The main pane: the page's room (the app lays the page over it), else why there's none.
pub fn show(s: &Session, st: &mut UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let Some(url) = s.chat_url() else {
        return not_set_up(s, ui, &t, acts);
    };
    if !st.chat.embeds || st.chat.failed.is_some() {
        return in_browser(ui, &t, &url, st.chat.failed.as_deref(), acts);
    }
    let room = ui.available_rect_before_wrap();
    ui.allocate_rect(room, Sense::hover());
    // Under the page: seen while it opens, or while something of the window's is over it.
    ui.painter().text(
        room.center(),
        egui::Align2::CENTER_CENTER,
        crate::say("A abrir o chat…"),
        egui::FontId::proportional(crate::sizes::BODY),
        t.dim,
    );
    st.chat.area = Some(room);
}

/// No chat address: what to do.
fn not_set_up(s: &Session, ui: &mut Ui, t: &Tokens, acts: &mut Vec<Action>) {
    centered_card(ui, t, |ui| {
        big_icon(ui, t, Icon::Chat);
        headline(ui, t, crate::say("Ligar um serviço de mensagens"));
        if s.setting_locked("chat_url") {
            line(ui, t, crate::say("A sua empresa não usa o chat do Promail."));
            return;
        }
        line(
            ui,
            t,
            crate::say(
                "Escolha o serviço que já usa, ou o chat interno da sua empresa: abre aqui, dentro do Promail, com a sua conta. A palavra-passe é dada ao próprio serviço; o Promail não a vê nem a guarda.",
            ),
        );
        ui.add_space(10.0);
        services(s, ui, t, acts);
        ui.add_space(8.0);
        if ui.button(crate::say("O chat da minha empresa…")).clicked() {
            acts.push(Action::ChatSettings);
        }
    });
}

/// The services to choose from, one a row: the company's chat for its own mailboxes (no one
/// else is told of it), then those anyone may have an account with.
pub(crate) fn services(s: &Session, ui: &mut Ui, t: &Tokens, acts: &mut Vec<Action>) {
    let now = s.chat_url();
    let shown = s.chat_service_shown().map(|c| c.id);
    let company =
        s.has_company_chat().then_some((COMPANY_SERVICE, crate::say("Chat da empresa"), crate::say("Com o e-mail e a palavra-passe da empresa")));
    // The address given, by the organisation or the person: there to come back to.
    let given = (!s.prefs.chat_url.is_empty()).then_some(("", crate::say("O chat da sua empresa"), s.prefs.chat_url.as_str()));
    for (id, name, about) in given.into_iter().chain(company).chain(CHAT_SERVICES.iter().map(|c| (c.id, c.name, crate::say(c.about)))) {
        let on = if id == COMPANY_SERVICE {
            now.is_some() && shown.is_none() && (s.prefs.chat_url.is_empty() || s.prefs.chat_service == COMPANY_SERVICE)
        } else if id.is_empty() {
            now.is_some() && s.prefs.chat_service.is_empty()
        } else {
            shown == Some(id)
        };
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        let mut row =
            ui.new_child(egui::UiBuilder::new().id_salt(("chat-service", id)).max_rect(r).layout(crate::bidi::row_from_end(egui::Align::Center)));
        let label = if on { crate::say("Em uso") } else { crate::say("Ligar") };
        let b = row.add_enabled(!on, egui::Button::new(label).min_size(vec2(72.0, 28.0)));
        widgets::named(&row, &b, &format!("{label}: {name}"), !on, None);
        if b.clicked() {
            acts.push(Action::Run("chat.service", json!({"service": id})));
        }
        let reading = if crate::i18n::current().rtl() { egui::Align::Max } else { egui::Align::Min };
        row.with_layout(egui::Layout::top_down(reading), |ui| {
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(name).font(theme::semibold(crate::sizes::BODY)).color(t.text));
            ui.add(egui::Label::new(RichText::new(about).color(t.dim).size(crate::sizes::CAPTION)).truncate());
        });
    }
}

/// The page can't be shown inside the window: it opens in the browser.
fn in_browser(ui: &mut Ui, t: &Tokens, url: &str, failed: Option<&str>, acts: &mut Vec<Action>) {
    centered_card(ui, t, |ui| {
        big_icon(ui, t, Icon::Chat);
        headline(ui, t, "Chat");
        match failed {
            Some(why) => {
                line(
                    ui,
                    t,
                    crate::say(
                        "Não foi possível mostrar o chat dentro do Promail. No Windows, o chat precisa do Microsoft Edge WebView2 Runtime (vem com o Windows 11 e com o Edge atualizado).",
                    ),
                );
                ui.add_space(4.0);
                ui.label(RichText::new(why).color(t.faint).size(crate::sizes::CAPTION));
            }
            None => line(ui, t, crate::say("Neste computador o chat abre no navegador.")),
        }
        ui.add_space(4.0);
        ui.label(RichText::new(url).color(t.faint).size(crate::sizes::CAPTION));
        ui.add_space(12.0);
        if accent(ui, t, crate::say("Abrir no navegador")).clicked() {
            acts.push(Action::OpenUrl(url.to_string()));
        }
    });
}

fn accent(ui: &mut Ui, t: &Tokens, label: &str) -> egui::Response {
    ui.add(egui::Button::new(RichText::new(label).color(t.on_accent)).fill(t.accent).min_size(vec2(0.0, 30.0)))
}

fn headline(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.label(RichText::new(text).font(theme::semibold(crate::sizes::BODY + 3.0)).color(t.text));
    ui.add_space(6.0);
}

fn line(ui: &mut Ui, t: &Tokens, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).color(t.dim)).wrap());
}

fn big_icon(ui: &mut Ui, t: &Tokens, icon: Icon) {
    let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 32.0, t.accent_soft);
    icons::paint(ui.painter(), icons::centered(r, 30.0), icon, t.accent);
    ui.add_space(10.0);
}

/// A card in the middle of the pane, its lines centred.
fn centered_card(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical().id_salt("chat-card").auto_shrink(false).show(ui, |ui| {
        ui.add_space((ui.available_height() * 0.12).max(16.0));
        ui.vertical_centered(|ui| {
            let w = ui.available_width().min(460.0);
            egui::Frame::new().fill(t.surface).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 4)).inner_margin(egui::Margin::same(24)).show(
                ui,
                |ui| {
                    ui.set_width(w - 48.0);
                    ui.vertical_centered(add);
                },
            );
        });
    });
}

/// Chat's buttons on the ribbon: the page again, and the chat in the browser.
pub fn ribbon(s: &Session, st: &mut UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let url = s.chat_url();
    let inside = url.is_some() && st.chat.embeds && st.chat.failed.is_none();
    if widgets::tool_button(ui, Icon::Sync, "Refresh", &t, inside).clicked() {
        st.chat.reload = true;
    }
    widgets::group_sep(ui, &t);
    if widgets::tool_button(ui, Icon::Link, "Open in the browser", &t, url.is_some()).clicked()
        && let Some(url) = url
    {
        acts.push(Action::OpenUrl(url));
    }
    if !s.setting_locked("chat_url") {
        widgets::group_sep(ui, &t);
        // Promail's own words, in Portuguese whatever the language.
        let other = crate::say("Trocar de serviço");
        if widgets::tool_button(ui, Icon::Gear, widgets::Label::shown("Settings", other), &t, true).clicked() {
            acts.push(Action::ChatSettings);
        }
    }
}

/// The top bar's search in Chat, Enter pressed: the chat's own search, in the page.
pub(crate) fn search_entered(s: &Session, st: &mut UiState) {
    let q = st.chat.query.trim();
    if let Some(url) = s.chat_url()
        && s.chat_searches()
        && !q.is_empty()
    {
        st.chat.navigate = Some(search_address(&url, q));
    }
}

/// Unread chat rooms in the bell's menu: one line opening Chat.
pub fn bell_line(ui: &mut Ui, s: &Session, acts: &mut Vec<Action>) {
    if s.chat_url().is_none() {
        return;
    }
    let text = match s.chat_unread() {
        0 => crate::say("Chat: nada por ler").to_string(),
        1 => crate::say("Chat: 1 conversa por ler").to_string(),
        n => crate::sayf!("Chat: {n} conversas por ler" => "Chat: {n} unread conversations"),
    };
    if ui.add(egui::Button::new(text).frame(false).min_size(vec2(ui.available_width(), 24.0))).clicked() {
        acts.push(Action::Run("view.chat", json!({})));
        ui.close();
    }
}

/// The script put in the chat's page (on every page, before the page's own): tells Promail how
/// many rooms are unread and which messages come, and gives the page Promail's red. Small and
/// careful: nothing it does may break the page, and it only reads what Campfire's own markup
/// marks — the sidebar's rooms are links with `data-room-id`, `.unread` on those not read;
/// messages are `.message[data-message-id]` with `data-user-id` and `data-message-timestamp`;
/// the person's own id is in `<meta name="current-user-id">`. Campfire's colours are `--lch-*`
/// variables (its links and selections are `--lch-blue`), dark under `prefers-color-scheme`,
/// which the web view sets from Promail's theme. A page that isn't a Campfire (a company's
/// Mattermost, Rocket.Chat, Zulip…) has its unread count read from its title, as those of the
/// services are ([`TITLE_SCRIPT`]).
pub const PAGE_SCRIPT: &str = r#"(function () {
  if (window.__promail) return; window.__promail = true;
  var post = function (o) { try { window.ipc.postMessage(JSON.stringify(o)); } catch (e) {} };
  var css = ":root{--lch-blue:51.5% 0.205 26;--lch-blue-light:95% 0.025 20;--lch-blue-dark:82% 0.07 20}"
    + "@media (prefers-color-scheme: dark){:root{--lch-blue:68% 0.17 25;--lch-blue-light:30% 0.06 25;--lch-blue-dark:44% 0.09 25}}";
  var style = function () {
    if (!document.documentElement || document.getElementById("promail-style")) return;
    var s = document.createElement("style"); s.id = "promail-style"; s.textContent = css;
    document.documentElement.appendChild(s);
  };
  var text = function (el) { return el ? (el.textContent || "").replace(/\s+/g, " ").trim().slice(0, 200) : ""; };
  var me = function () { var m = document.querySelector('meta[name="current-user-id"]'); return m ? m.getAttribute("content") : null; };
  var last = -1, told = false;
  var count = function () {
    var campfire = !!me(), ids = {}, n = 0, title = document.title || "";
    if (campfire) {
      if (!told) { told = true; post({ t: "campfire" }); }
      document.querySelectorAll("a[data-room-id].unread").forEach(function (a) { ids[a.getAttribute("data-room-id")] = 1; });
      n = Object.keys(ids).length;
    } else {
      var m = /^\s*[(\[](\d{1,4})\+?[)\]]\s*/.exec(title);
      n = m ? Number(m[1]) : 0;
      if (last >= 0 && n > last) post({ t: "msg", room: title.slice(m[0].length), from: "", text: n === 1 ? "1 conversa por ler" : n + " conversas por ler" });
    }
    if (n !== last) { last = n; post({ t: "unread", n: n }); }
  };
  var started = Date.now();
  var seen = {};
  var message = function (el) {
    var id = el.getAttribute("data-message-id");
    if (!id || seen[id]) return; seen[id] = 1;
    var at = Number(el.getAttribute("data-message-timestamp") || 0);
    if (at && at < started - 5000) return;
    if (el.getAttribute("data-user-id") === me()) return;
    post({ t: "msg", room: document.title, from: text(el.querySelector(".message__author strong")), text: text(el.querySelector("[data-messages-target=body]")) });
  };
  var roomName = function (a) { return text(a.querySelector(".overflow-ellipsis, .direct__author")) || text(a); };
  var pending = false;
  var later = function () { if (pending) return; pending = true; setTimeout(function () { pending = false; count(); }, 300); };
  var watch = function () {
    style(); count();
    document.querySelectorAll(".message[data-message-id]").forEach(function (el) { seen[el.getAttribute("data-message-id")] = 1; });
    new MutationObserver(function (changes) {
      changes.forEach(function (c) {
        if (c.type === "attributes") {
          var a = c.target;
          if (a.matches && a.matches("a[data-room-id].unread") && (" " + (c.oldValue || "") + " ").indexOf(" unread ") < 0) {
            post({ t: "msg", room: roomName(a), from: "", text: "Nova mensagem em " + roomName(a) });
          }
        } else {
          c.addedNodes.forEach(function (n) {
            if (n.nodeType !== 1) return;
            if (n.matches(".message[data-message-id]")) message(n);
          });
        }
      });
      later();
    }).observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ["class"], attributeOldValue: true });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch); else watch();
  document.addEventListener("turbo:load", function () { style(); later(); });
})();"#;

/// The script put in the other services' pages ([`promail_engine::CHAT_SERVICES`]): only the
/// number of unread conversations they write in the page's title (`(3) WhatsApp`) is read,
/// nothing of the conversations. More of them than before is announced, saying how many.
pub const TITLE_SCRIPT: &str = r#"(function () {
  if (window.top !== window || window.__promail) return; window.__promail = true;
  var post = function (o) { try { window.ipc.postMessage(JSON.stringify(o)); } catch (e) {} };
  var last = -1;
  var look = function () {
    var title = document.title || "";
    var m = /^\s*\((\d{1,4})\+?\)\s*/.exec(title);
    var n = m ? Number(m[1]) : 0;
    if (n === last) return;
    if (last >= 0 && n > last) post({ t: "msg", room: title.slice(m[0].length), from: "", text: n === 1 ? "1 conversa por ler" : n + " conversas por ler" });
    last = n;
    post({ t: "unread", n: n });
  };
  setInterval(look, 2000);
})();"#;

/// The script for the page at `url`.
pub fn script_for(url: &str) -> &'static str {
    if CHAT_SERVICES.iter().any(|s| s.url == url) { TITLE_SCRIPT } else { PAGE_SCRIPT }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(egui::pos2(x, y), vec2(w, h))
    }

    #[test]
    fn the_page_goes_where_the_pane_is_in_pixels() {
        assert_eq!(place(Some(r(100.0, 80.0, 600.0, 400.0)), false, &[], 1.0), (true, [100, 80, 600, 400]));
        assert_eq!(place(Some(r(100.0, 80.0, 600.0, 400.0)), false, &[], 1.5), (true, [150, 120, 900, 600]));
        assert_eq!(place(Some(r(10.3, 10.3, 20.0, 20.0)), false, &[], 1.25), (true, [13, 13, 25, 25]));
    }

    #[test]
    fn the_page_hides_under_dialogs_menus_and_other_modules() {
        let area = Some(r(100.0, 80.0, 600.0, 400.0));
        assert!(!place(None, false, &[], 1.0).0, "Chat isn't shown");
        assert!(!place(area, true, &[], 1.0).0, "a dialog is open");
        assert!(!place(area, false, &[r(300.0, 200.0, 100.0, 100.0)], 1.0).0, "a menu over it");
        assert!(!place(area, false, &[r(0.0, 0.0, 120.0, 120.0)], 1.0).0, "a menu over its corner");
        assert!(place(area, false, &[r(0.0, 0.0, 90.0, 500.0)], 1.0).0, "a menu beside it");
        assert!(place(area, false, &[r(0.0, 0.0, 100.0, 80.0)], 1.0).0, "touching isn't over");
        assert!(!place(Some(r(0.0, 0.0, 0.0, 300.0)), false, &[], 1.0).0, "no room");
    }

    #[test]
    fn a_search_is_an_address_in_the_chat() {
        assert_eq!(search_address("https://talk.procenter.co.ao/", "olá mundo&x"), "https://talk.procenter.co.ao/searches?q=ol%C3%A1%20mundo%26x");
    }

    #[test]
    fn each_chat_has_its_script() {
        assert_eq!(script_for("https://talk.procenter.co.ao"), PAGE_SCRIPT);
        for c in &CHAT_SERVICES {
            assert_eq!(script_for(c.url), TITLE_SCRIPT, "{}", c.name);
        }
        assert!(!TITLE_SCRIPT.contains("querySelector"), "only the title is read");
    }

    #[test]
    fn the_script_posts_only_what_promail_reads() {
        assert!(PAGE_SCRIPT.contains(r#"t: "unread""#) && PAGE_SCRIPT.contains(r#"t: "msg""#));
        assert!(PAGE_SCRIPT.contains("window.ipc.postMessage"));
        assert!(!PAGE_SCRIPT.contains("eval(") && !PAGE_SCRIPT.contains("innerHTML"), "nothing of the page's is run or written as markup");
    }
}
