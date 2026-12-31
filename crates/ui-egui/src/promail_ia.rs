//! Promail's built-in AI in the window: its settings (File › Options › AI agents, the card
//! "Inteligência artificial"), the IA button of a message being written, the "Assistente Promail"
//! (a chat in which the model acts on the mail, [`assistant`]), "Perguntar à IA" (a
//! question about the mail, answered from what a search of every mailbox finds) and "Envio em
//! massa" (one message for each person of a list, filled in, personalised by the AI if asked).
//!
//! Nothing is asked of a provider until the user has given a key and asks for something; what's
//! made is always shown to be accepted or left, never sent by itself (a mail merge goes only once
//! the user confirmed how many it sends).
//!
//! The parts of the window that draw these (Options, a message's ribbon, the main window) don't
//! all have the session in hand: what they ask goes on a [`Bus`] kept in egui's memory, and
//! [`frame`], run every frame of the main window with the session, takes it to the session and
//! hands back the answers. The key typed passes through the bus to the keychain and nowhere else.
//!
//! Promail's interface is Portuguese: its words here are written in Portuguese, not looked up in
//! the catalogs (as `promail.rs`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use egui::{Color32, RichText, Ui};
use promail_engine::Session;
use promail_engine::model::ai::AiSettings;

use crate::Action;
use crate::theme::Tokens;

mod ask;
mod assistant;
mod compose;
mod markdown;
mod merge;

pub(crate) use compose::{ComposeAi, clean as clean_text, compose_button, compose_strip, translate_later};

/// The windows of their own the AI has in the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// Assistente Promail (Ctrl+Shift+I, the toolbar's ✨ IA).
    Assistant,
    /// Perguntar à IA.
    Ask,
    /// Envio em massa.
    Merge,
}

/// Open one of the AI's windows (for a toolbar or menu of the main window to call).
pub fn open(ctx: &egui::Context, w: Window) {
    let b = bus(ctx);
    let mut b = lock(&b);
    match w {
        Window::Assistant => b.assistant.open = true,
        Window::Ask => b.ask.open = true,
        Window::Merge => b.merge.open = true,
    }
}

/// Whether the assistant's chat is open.
#[cfg(test)]
pub(crate) fn assistant_open(ctx: &egui::Context) -> bool {
    lock(&bus(ctx)).assistant.open
}

/// What the parts of the window asked, and the answers come back, between frames.
#[derive(Default)]
pub(crate) struct Bus {
    /// The AI is on (as the main window last saw the settings).
    pub(crate) enabled: bool,
    /// A key to keep in the keychain (empty: forget the one kept).
    pub(crate) key_to_keep: Option<String>,
    /// Test these settings.
    pub(crate) test: Option<AiSettings>,
    pub(crate) test_id: Option<u64>,
    pub(crate) test_said: Option<Result<String, String>>,
    /// The IA strip of each message being written, by its id.
    composes: HashMap<u64, ComposeAi>,
    /// Questions asked for a message being written, waiting to go to the session.
    compose_asks: Vec<(u64, String, String)>,
    /// Questions gone, by the session's number: whose message they're for.
    compose_ids: HashMap<u64, u64>,
    /// Questions of Promail's other functions (`promail_funcoes`), and their answers by number.
    pub(crate) others: std::collections::HashSet<u64>,
    pub(crate) said: HashMap<u64, Result<String, String>>,
    ask: ask::AskState,
    assistant: assistant::AssistState,
    merge: merge::MergeState,
}

fn bus_id() -> egui::Id {
    egui::Id::unique("promail-ai-bus")
}

pub(crate) fn bus(ctx: &egui::Context) -> Arc<Mutex<Bus>> {
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with(bus_id(), || Arc::new(Mutex::new(Bus::default()))).clone())
}

pub(crate) fn lock(b: &Arc<Mutex<Bus>>) -> MutexGuard<'_, Bus> {
    b.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the model is told it is when it writes mail.
pub(crate) fn writer() -> String {
    if promail_engine::model::words::portuguese() {
        return "És um assistente de escrita de e-mails integrado no Promail. Escreve em português de Portugal, salvo se o texto ou o pedido estiver noutra língua. Tom profissional e cordial. Devolve APENAS o texto pedido: sem comentários, sem explicações, sem linha de assunto, sem formatação markdown (nada de **, # ou listas com *), e sem assinatura no fim (o Promail acrescenta-a).".into();
    }
    format!(
        "You are an email writing assistant built into Promail. Write in {}, unless the text or the request is in another language. Professional, friendly tone. Return ONLY the text asked for: no comments, no explanations, no subject line, no markdown (no **, # or lists with *), and no signature at the end (Promail adds it).",
        crate::i18n::in_english()
    )
}

/// Every frame of the main window: what the window's parts asked taken to the session, the
/// answers come back handed to them, and the AI's windows drawn. Ctrl+Shift+I opens the
/// Assistente Promail.
pub(crate) fn frame(s: &mut Session, t: &Tokens, ctx: &egui::Context, acts: &mut Vec<Action>) {
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::I)) && s.prefs.ai.enabled {
        open(ctx, Window::Assistant);
    }
    let b = bus(ctx);
    let mut b = lock(&b);
    b.enabled = s.prefs.ai.enabled;
    if let Some(key) = b.key_to_keep.take() {
        s.set_ai_key(&key);
        b.test_said = None;
    }
    if let Some(settings) = b.test.take() {
        match s.test_ai(settings) {
            Ok(id) => b.test_id = Some(id),
            Err(e) => b.test_said = Some(Err(e)),
        }
    }
    for (compose, system, question) in std::mem::take(&mut b.compose_asks) {
        match s.ask_ai(&system, &question) {
            Ok(id) => {
                b.compose_ids.insert(id, compose);
            }
            Err(e) => {
                if let Some(c) = b.composes.get_mut(&compose) {
                    c.answered(Err(e));
                }
            }
        }
    }
    let mut waiting = b.test_id.is_some() || !b.compose_ids.is_empty() || !b.others.is_empty();
    for (id, answer) in s.take_ai_answers() {
        if b.test_id == Some(id) {
            b.test_id = None;
            b.test_said = Some(answer);
        } else if let Some(compose) = b.compose_ids.remove(&id) {
            if let Some(c) = b.composes.get_mut(&compose) {
                c.answered(answer);
            }
        } else if b.others.remove(&id) {
            b.said.insert(id, answer);
        } else if !b.ask.answered(s, id, &answer) {
            b.merge.answered(id, answer);
        }
    }
    // The strips of messages no longer being written go.
    let open: Vec<u64> = s.compose.iter().chain(s.composes.iter()).map(|c| c.id).collect();
    b.composes.retain(|id, _| open.contains(id));
    let Bus { ask, merge, assistant, .. } = &mut *b;
    if !s.prefs.ai.enabled {
        ask.open = false;
        merge.open = false;
        assistant.open = false;
    }
    // The assistant is a chat at the window's bottom right, behind a round button there; the
    // button only once the AI is set up (on, and a key given).
    let ready = s.ai_unavailable().is_none();
    if !ready {
        assistant.open = false;
    }
    let hidden = ctx.data(|d| d.get_temp::<bool>(launcher_hidden_id())).unwrap_or(false);
    if ready && !hidden && launcher(ctx, t, assistant.open, assistant.busy()) {
        assistant.open = !assistant.open;
    }
    assistant::window(s, t, ctx, assistant, acts);
    ask::window(s, t, ctx, ask, acts);
    merge::window(s, t, ctx, merge);
    waiting |= ask.busy() || merge.busy() || assistant.busy();
    if waiting {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

/// Set (in the context's data) for a frame whose round button would be under a web page laid
/// over the window (the Chat module's): it isn't drawn then (the top bar's ✨ opens the assistant).
pub(crate) fn launcher_hidden_id() -> egui::Id {
    egui::Id::unique("promail-ai-launcher-hidden")
}

/// The round button at the window's bottom right that opens (and closes) the assistant's chat:
/// whether it was clicked.
fn launcher(ctx: &egui::Context, t: &Tokens, open: bool, busy: bool) -> bool {
    let size = 54.0;
    egui::Area::new(egui::Id::unique("promail-ai-launcher"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-LAUNCHER_MARGIN, -LAUNCHER_MARGIN))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
            let tip = if open {
                crate::say("Fechar o Assistente Promail")
            } else {
                crate::say("Assistente Promail: peça à IA o que quiser fazer no seu correio")
            };
            crate::widgets::named(ui, &resp, crate::say("Assistente Promail"), true, Some(open));
            let p = ui.painter();
            p.circle_filled(r.center() + egui::vec2(0.0, 2.0), size / 2.0, egui::Color32::from_black_alpha(40));
            let fill = if resp.hovered() { t.accent.gamma_multiply(0.88) } else { t.accent };
            p.circle_filled(r.center(), size / 2.0, fill);
            if open {
                crate::icons::paint(p, crate::icons::centered(r, 20.0), crate::icons::Icon::Close, t.on_accent);
            } else {
                crate::promail_logo::paint(ui.ctx(), p, egui::Rect::from_center_size(r.center(), egui::vec2(24.0, 28.0)), t.on_accent);
                // A spark at its corner: the AI.
                let spark = r.right_top() + egui::vec2(-12.0, 12.0);
                p.circle_filled(spark, 9.0, t.surface);
                crate::icons::paint(p, egui::Rect::from_center_size(spark, egui::vec2(12.0, 12.0)), crate::icons::Icon::Sparkles, t.accent);
            }
            if busy {
                p.circle_stroke(r.center(), size / 2.0 + 3.0, egui::Stroke::new(2.0, t.accent_soft));
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            resp.on_hover_text(tip).clicked()
        })
        .inner
}

/// How far the assistant's button sits from the window's bottom right corner.
pub(crate) const LAUNCHER_MARGIN: f32 = 20.0;

/// A button of the AI's own, its words as written (not looked up).
pub(crate) fn button(ui: &mut Ui, t: &Tokens, label: &str, main: bool, enabled: bool) -> egui::Response {
    let text = if main && enabled { RichText::new(label).color(t.on_accent) } else { RichText::new(label) };
    let mut b = egui::Button::new(text).min_size(egui::vec2(0.0, 28.0));
    if main && enabled {
        b = b.fill(t.accent);
    }
    ui.add_enabled(enabled, b)
}

/// A line that says something went wrong.
pub(crate) fn error(ui: &mut Ui, t: &Tokens, e: &str) {
    ui.add(egui::Label::new(RichText::new(e).color(t.danger)).wrap());
}

/// A line under something, dim.
pub(crate) fn note(ui: &mut Ui, t: &Tokens, s: &str) {
    ui.add(egui::Label::new(RichText::new(s).color(t.dim).small()).wrap());
}

/// The AI at work: a spinner and what it's doing.
pub(crate) fn working(ui: &mut Ui, t: &Tokens, what: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().color(t.accent));
        ui.label(RichText::new(what).color(t.dim));
    });
}

/// A window of the AI's own over the main window.
pub(crate) fn window_frame(t: &Tokens) -> egui::Frame {
    egui::Frame::window(&egui::Style::default())
        .fill(t.surface)
        .stroke(egui::Stroke::new(1.0, t.border))
        .corner_radius(crate::sizes::SURFACE_RADIUS)
        .inner_margin(egui::Margin::same(16))
        .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(60) })
}

/// The answer cut short for a model's context, at a character.
pub(crate) fn cut(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests;
