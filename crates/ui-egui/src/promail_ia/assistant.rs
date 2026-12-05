//! Assistente Promail: a chat with the model in which it acts on the user's mail (the engine's
//! [`Assistant`] runs the loop and decides what it may do). Each tool it used shows as a short
//! line (`🔎 Pesquisei…`, `📁 Movi…`), with the messages it was about to open and Anular where
//! the app can put it back; what leaves the computer or can't be undone shows as a card to
//! approve or refuse. The conversation stays while the window does.

use egui::{RichText, Ui};
use mailcraft_engine::model::MessageKey;
use mailcraft_engine::{Approval, Assistant, ChatEntry, Session};
use serde_json::json;

use super::{error, note, working};
use crate::Action;
use crate::theme::Tokens;

#[derive(Default)]
pub(crate) struct AssistState {
    pub(crate) open: bool,
    pub(crate) input: String,
    pub(crate) chat: Assistant,
    /// Why Anular couldn't (shown under the chat until the next thing done).
    said: Option<String>,
}

impl AssistState {
    pub(crate) fn busy(&self) -> bool {
        self.chat.busy()
    }
}

/// What a click in the window asked for, done once it's drawn.
enum Do {
    Send,
    Approve(bool),
    Undo(usize),
    Stop,
    Clear,
    Open(MessageKey),
}

/// The chat's words with each `[[key]]` made `[n]`, and the messages so named, in order.
pub(crate) fn refs(text: &str) -> (String, Vec<MessageKey>) {
    let mut out = String::with_capacity(text.len());
    let mut keys: Vec<MessageKey> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("[[") {
        let Some(j) = rest[i + 2..].find("]]") else { break };
        let inner = rest[i + 2..i + 2 + j].trim();
        out.push_str(&rest[..i]);
        match MessageKey::from_id(inner) {
            Some(k) => {
                let n = keys.iter().position(|x| *x == k).unwrap_or_else(|| {
                    keys.push(k);
                    keys.len() - 1
                });
                out.push_str(&format!("[{}]", n + 1));
            }
            None => out.push_str(&rest[i..i + 2 + j + 2]),
        }
        rest = &rest[i + 2 + j + 2..];
    }
    out.push_str(rest);
    (out, keys)
}

pub(super) fn window(s: &mut Session, t: &Tokens, ctx: &egui::Context, a: &mut AssistState, acts: &mut Vec<Action>) {
    a.chat.poll(s);
    if !a.open {
        return;
    }
    let mut open = true;
    let mut todo: Vec<Do> = Vec::new();
    // A chat floating over the window's bottom right, above its button.
    let screen = ctx.content_rect();
    let above = super::LAUNCHER_MARGIN * 2.0 + 54.0;
    let height = (screen.height() - above - 70.0).clamp(300.0, 620.0);
    let width = (screen.width() - 2.0 * super::LAUNCHER_MARGIN).clamp(300.0, 420.0);
    egui::Window::new(RichText::new("Assistente Promail").strong())
        .id(egui::Id::unique("promail-ai-assistant"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-super::LAUNCHER_MARGIN, -above))
        .fixed_size(egui::vec2(width, height))
        .frame(super::window_frame(t))
        .show(ctx, |ui| body(s, t, ui, a, &mut todo));
    a.open = open;
    for d in todo {
        match d {
            Do::Send => {
                let text = a.input.trim().to_string();
                if !text.is_empty() && !a.chat.busy() {
                    a.input.clear();
                    a.said = None;
                    a.chat.say(s, &text);
                }
            }
            Do::Approve(yes) => a.chat.approve(s, yes),
            Do::Undo(i) => a.said = a.chat.undo(s, i).err(),
            Do::Stop => a.chat.stop(),
            Do::Clear => {
                a.chat.clear();
                a.said = None;
            }
            Do::Open(k) => acts.push(Action::Run("message.reveal", json!({"key": k.to_id()}))),
        }
    }
}

fn body(s: &Session, t: &Tokens, ui: &mut Ui, a: &mut AssistState, todo: &mut Vec<Do>) {
    if let Some(why) = s.ai_unavailable() {
        error(ui, t, why);
        return;
    }
    let input_height = 110.0;
    egui::ScrollArea::vertical()
        .id_salt("promail-ai-assistant-chat")
        .auto_shrink([false, false])
        .max_height((ui.available_height() - input_height).max(120.0))
        .stick_to_bottom(true)
        .show(ui, |ui| {
            let a = &*a;
            if a.chat.entries.is_empty() {
                note(
                    ui,
                    t,
                    "Peça o que quiser ao seu correio, por exemplo: «Arquiva as newsletters desta semana», «Responde ao Rui a confirmar a reunião», «Que faturas recebi em novembro? Dá-me uma tabela», «Adiciona o remetente desta mensagem aos contactos», «Marca uma reunião com a Ana na quinta às 10h».",
                );
                note(ui, t, "O assistente prepara as mensagens para as rever e enviar; envios, convites e o que não se pode anular pedem a sua aprovação. As opções do programa ficam sempre consigo.");
            }
            for (i, e) in a.chat.entries.iter().enumerate() {
                entry(s, t, ui, a, i, e, todo);
                ui.add_space(6.0);
            }
            if a.chat.waiting.is_some() {
                working(ui, t, "A pensar…");
            }
            if let Some(e) = &a.said {
                error(ui, t, e);
            }
        });
    ui.separator();
    input(t, ui, a, todo);
}

fn entry(s: &Session, t: &Tokens, ui: &mut Ui, a: &AssistState, i: usize, e: &ChatEntry, todo: &mut Vec<Do>) {
    match e {
        ChatEntry::User(text) => {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                egui::Frame::new().fill(t.hover).corner_radius(8).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() * 0.85);
                    ui.add(egui::Label::new(RichText::new(text.as_str()).color(t.text)).wrap().selectable(true));
                });
            });
        }
        ChatEntry::Reply(text) => {
            let (shown, keys) = refs(text);
            ui.add(egui::Label::new(RichText::new(shown.as_str()).color(t.text)).wrap().selectable(true));
            for (n, k) in keys.iter().enumerate() {
                let subject = a.chat.subjects.get(&k.to_id()).map_or("mensagem", String::as_str);
                link(ui, t, &format!("[{}] {subject}", n + 1), k, todo);
            }
            if ui.small_button("Copiar").on_hover_text("Copiar a resposta").clicked() {
                ui.ctx().copy_text(shown);
            }
        }
        ChatEntry::Step { step, undone } => {
            ui.horizontal_wrapped(|ui| {
                let text = if *undone { format!("{} (anulado)", step.text) } else { step.text.clone() };
                ui.label(RichText::new(text).color(t.dim));
                if a.chat.can_undo(s, i) && ui.small_button("Anular").clicked() {
                    todo.push(Do::Undo(i));
                }
            });
            for (subject, k) in &step.refs {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    link(ui, t, if subject.is_empty() { "(sem assunto)" } else { subject }, k, todo);
                });
            }
        }
        ChatEntry::Ask { what, detail, state } => {
            egui::Frame::new().stroke(egui::Stroke::new(1.5, t.accent)).corner_radius(8).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Precisa da sua aprovação").small().color(t.accent));
                ui.add(egui::Label::new(RichText::new(what.as_str()).strong().color(t.text)).wrap());
                for d in detail {
                    ui.add(egui::Label::new(RichText::new(d.as_str()).small().color(t.dim)).wrap());
                }
                ui.add_space(4.0);
                match state {
                    Approval::Waiting => {
                        ui.horizontal(|ui| {
                            if super::button(ui, t, "Aprovar", true, true).clicked() {
                                todo.push(Do::Approve(true));
                            }
                            if super::button(ui, t, "Recusar", false, true).clicked() {
                                todo.push(Do::Approve(false));
                            }
                        });
                    }
                    Approval::Approved => note(ui, t, "Aprovado."),
                    Approval::Refused => note(ui, t, "Recusado."),
                }
            });
        }
        ChatEntry::Note(text) => error(ui, t, text),
    }
}

/// A message to open, by what's shown of it.
fn link(ui: &mut Ui, t: &Tokens, label: &str, k: &MessageKey, todo: &mut Vec<Do>) {
    let r = ui.add(egui::Button::new(RichText::new(format!("↗ {label}")).color(t.accent).small()).frame(false).truncate());
    if r.on_hover_text("Abrir a mensagem").clicked() {
        todo.push(Do::Open(k.clone()));
    }
}

fn input(t: &Tokens, ui: &mut Ui, a: &mut AssistState, todo: &mut Vec<Do>) {
    let busy = a.chat.busy();
    let r = ui.add(
        crate::widgets::text_area(&mut a.input)
            .hint_text(if a.chat.asking() { "Aprove ou recuse o pedido acima…" } else { "Escreva o que quer que o assistente faça…" })
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
    if enter {
        // The Enter typed doesn't stay in what's said.
        let said = a.input.trim_end_matches('\n').to_string();
        a.input = said;
    }
    ui.horizontal(|ui| {
        let can = !busy && !a.input.trim().is_empty();
        if (super::button(ui, t, "Enviar", true, can).clicked() || enter) && can {
            todo.push(Do::Send);
        }
        if busy && super::button(ui, t, "Parar", false, true).clicked() {
            todo.push(Do::Stop);
        }
        if !a.chat.entries.is_empty() && super::button(ui, t, "Nova conversa", false, !busy).clicked() {
            todo.push(Do::Clear);
        }
        note(ui, t, "Enter para enviar · Shift+Enter muda de linha · só o serviço de IA configurado recebe o que for preciso");
    });
}
