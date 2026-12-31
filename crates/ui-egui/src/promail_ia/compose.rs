//! The IA button of a message being written, and its strip under the ribbon: write from a
//! request, improve, make formal or shorter, correct, translate the selection (or the text above
//! the signature), or suggest a reply to the message answered. What it writes is shown in the
//! strip, to put in the message (in place of what it was made from) or leave.

use std::ops::Range;

use egui::{RichText, Sense, Ui, vec2};
use promail_engine::Compose;
use promail_engine::mime::rich::PICTURE;

use super::{bus, lock, writer};
use crate::icons::{self, Icon};
use crate::theme::Tokens;

/// What the AI is asked to do with the message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    #[default]
    Write,
    Reply,
    Improve,
    Formal,
    Shorter,
    Spelling,
    Translate,
}

impl Kind {
    fn title(self) -> &'static str {
        match self {
            Kind::Write => crate::say("Escrever com IA"),
            Kind::Reply => crate::say("Sugerir resposta"),
            Kind::Improve => crate::say("Melhorar o texto"),
            Kind::Formal => crate::say("Tornar mais formal"),
            Kind::Shorter => crate::say("Tornar mais curto"),
            Kind::Spelling => crate::say("Corrigir ortografia"),
            Kind::Translate => crate::say("Traduzir"),
        }
    }

    /// It works on text already written (and replaces it).
    fn rewrites(self) -> bool {
        !matches!(self, Kind::Write | Kind::Reply)
    }

    /// The user says something before it's asked.
    fn needs_words(self) -> bool {
        matches!(self, Kind::Write)
    }
}

/// The languages offered to translate to.
pub(crate) const LANGUAGES: [&str; 6] = ["inglês", "português", "francês", "espanhol", "alemão", "italiano"];

/// The strip of one message being written.
#[derive(Clone, Debug, Default)]
pub(crate) struct ComposeAi {
    pub open: bool,
    pub kind: Kind,
    /// What the user asks (Escrever), or adds (Sugerir resposta).
    pub prompt: String,
    pub language: String,
    pub busy: bool,
    pub said: Option<Result<String, String>>,
    /// What the answer takes the place of (characters of the text), and the text as it was
    /// asked: written in since, the answer goes at the cursor instead.
    pub range: Range<usize>,
    pub body_then: String,
}

impl ComposeAi {
    pub(crate) fn answered(&mut self, a: Result<String, String>) {
        self.busy = false;
        self.said = Some(a.map(|t| clean(&t)));
    }
}

/// An answer as text for the message: no markdown emphasis or headings, no "Assunto:" line.
pub(crate) fn clean(s: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (i, line) in s.trim().lines().enumerate() {
        let l = line.trim_start();
        if i == 0 && (l.to_lowercase().starts_with("assunto:") || l.to_lowercase().starts_with("subject:")) {
            continue;
        }
        let l = l.trim_start_matches('#').trim_start();
        let indent = &line[..line.len() - line.trim_start().len()];
        let mut out = format!("{indent}{l}").replace("**", "").replace("__", "");
        if let Some(rest) = out.strip_prefix("* ") {
            out = format!("• {rest}");
        }
        lines.push(out);
    }
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    lines.join("\n").trim_end().to_string()
}

/// Where the user's own words of the message end (characters): before the signature, or the
/// original quoted under a reply.
pub(crate) fn own_end(c: &Compose) -> usize {
    let chars = |b: usize| c.body.get(..b).map_or(0, |s| s.chars().count());
    let mut end = c.signature_at().unwrap_or(c.body.len());
    let mut at = 0;
    for line in c.body.split_inclusive('\n') {
        if at >= end {
            break;
        }
        let l = line.trim_start();
        if at > 0 && (l.starts_with('>') || l.starts_with("-----") || l.starts_with("________________")) {
            end = end.min(at);
            break;
        }
        at += line.len();
    }
    // The signature's `-- ` line and blank lines above it stay.
    let own = c.body.get(..end).unwrap_or("");
    chars(own.trim_end().len())
}

fn text_of(c: &Compose, r: &Range<usize>) -> String {
    c.body.chars().skip(r.start).take(r.end.saturating_sub(r.start)).filter(|ch| *ch != PICTURE).collect()
}

/// The message answered, as text (what the model writes a reply to).
fn original(c: &Compose) -> String {
    if let Some(q) = &c.quote {
        return super::cut(&q.parsed.text, 8000);
    }
    let own = own_end(c);
    let rest: String = c.body.chars().skip(own).collect();
    super::cut(&rest, 8000)
}

/// The question for `kind`, from what the strip holds; `None` with nothing to work on.
fn question(c: &Compose, a: &ComposeAi, text: &str) -> Option<String> {
    let subject = if c.subject.trim().is_empty() {
        String::new()
    } else {
        crate::sayf!("Assunto do e-mail: {}\n\n" => "Email subject: {}\n\n", c.subject.trim())
    };
    let q = match a.kind {
        Kind::Write => {
            let wish = a.prompt.trim();
            if wish.is_empty() {
                return None;
            }
            let context = if text.trim().is_empty() {
                String::new()
            } else {
                crate::sayf!("\n\nTexto já escrito na mensagem (para contexto):\n{text}" => "\n\nText already in the message (for context):\n{text}")
            };
            let answered = if c.mode.is_some() {
                crate::sayf!("\n\nMensagem a que se responde:\n{}" => "\n\nMessage being replied to:\n{}", original(c))
            } else {
                String::new()
            };
            crate::sayf!("{subject}Escreve o corpo de um e-mail conforme este pedido: {wish}{context}{answered}" => "{subject}Write the body of an email following this request: {wish}{context}{answered}")
        }
        Kind::Reply => {
            let orig = original(c);
            if orig.trim().is_empty() {
                return None;
            }
            let wish = if a.prompt.trim().is_empty() {
                String::new()
            } else {
                crate::sayf!("Indicações para a resposta: {}\n\n" => "Instructions for the reply: {}\n\n", a.prompt.trim())
            };
            crate::sayf!("{subject}{wish}Escreve uma resposta adequada ao e-mail seguinte (só o corpo da resposta):\n\n{orig}" => "{subject}{wish}Write a suitable reply to the following email, in the language it's written in (only the body of the reply):\n\n{orig}")
        }
        _ if text.trim().is_empty() => return None,
        Kind::Improve => {
            crate::sayf!("Melhora o texto seguinte (clareza, fluidez, gramática), mantendo o sentido, a língua e a estrutura de parágrafos:\n\n{text}" => "Improve the following text (clarity, flow, grammar), keeping its meaning, language and paragraphs:\n\n{text}")
        }
        Kind::Formal => {
            crate::sayf!("Reescreve o texto seguinte num registo mais formal e profissional, mantendo o sentido e a língua:\n\n{text}" => "Rewrite the following text in a more formal, professional register, keeping its meaning and language:\n\n{text}")
        }
        Kind::Shorter => {
            crate::sayf!("Reescreve o texto seguinte de forma mais curta e direta, mantendo o essencial e a língua:\n\n{text}" => "Rewrite the following text shorter and more directly, keeping the essentials and the language:\n\n{text}")
        }
        Kind::Spelling => {
            crate::sayf!("Corrige apenas os erros de ortografia, gramática e pontuação do texto seguinte, sem mudar mais nada (nem o estilo nem a língua):\n\n{text}" => "Correct only the spelling, grammar and punctuation mistakes in the following text, changing nothing else (neither style nor language):\n\n{text}"
            )
        }
        Kind::Translate => {
            let to = if a.language.is_empty() { crate::say("inglês") } else { a.language.as_str() };
            crate::sayf!("Traduz o texto seguinte para {to}, mantendo o tom e os parágrafos:\n\n{text}" => "Translate the following text into {to}, keeping the tone and the paragraphs:\n\n{text}")
        }
    };
    Some(q)
}

/// The IA button of the message's ribbon: a menu of what the AI does, each opening the strip.
/// Not there while the AI is off.
pub(crate) fn compose_button(ui: &mut Ui, t: &Tokens, c: &Compose, sel: &Range<usize>, compact: bool, acts: &mut Vec<crate::Action>) {
    // Always shown (also with the AI off: then it says how to turn it on), so it's found.
    // An id of its own: an id made from its place in the row was another button's (More's) when
    // the row changed, and that one's menu opened as this one's.
    // In a narrow pane only "IA" (its full name stays its accessible name and tip).
    let label = if compact { crate::say("IA") } else { crate::say("Escrever com IA") };
    let (rect, _) = ui.allocate_exact_size(vec2(if compact { 54.0 } else { 118.0 }, 30.0), Sense::hover());
    let enabled = ui.is_enabled() && !c.sending;
    let resp = ui.interact(rect, ui.make_persistent_id(("promail-ai-button", c.id)), if enabled { Sense::click() } else { Sense::hover() });
    let resp = resp.on_hover_text(crate::say("Inteligência artificial: escrever o e-mail, sugerir a resposta, melhorar, traduzir"));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, crate::say("Escrever com IA")));
    let inner = rect.shrink2(vec2(0.0, 1.0));
    ui.painter().rect_filled(inner, 6.0, if enabled && resp.hovered() { t.hover } else { t.accent.gamma_multiply(0.10) });
    icons::paint(
        ui.painter(),
        icons::centered(egui::Rect::from_min_size(inner.min + vec2(4.0, 0.0), vec2(22.0, inner.height())), 16.0),
        Icon::Sparkles,
        if enabled { t.accent } else { t.faint },
    );
    ui.painter().text(
        egui::pos2(inner.min.x + 28.0, inner.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        crate::theme::semibold(crate::sizes::BODY),
        if enabled { t.text } else { t.faint },
    );
    if enabled {
        egui::Popup::menu(&resp).show(|ui| compose_menu(ui, t, c, sel, acts));
    }
}

/// The IA menu of message `c`: the request to write, the reply, and the rewrites. With the AI
/// off, a line saying so and the way to its settings.
fn compose_menu(ui: &mut Ui, t: &Tokens, c: &Compose, sel: &Range<usize>, acts: &mut Vec<crate::Action>) {
    let b = bus(ui.ctx());
    if !lock(&b).enabled {
        ui.label(RichText::new(crate::say("A IA ainda não está ligada.")).strong());
        ui.label(
            RichText::new(crate::say(
                "Cole a chave de um fornecedor (Gemini, OpenAI, Claude, DeepSeek…)\nnas definições para escrever e responder com IA.",
            ))
            .small()
            .color(t.dim),
        );
        if ui.button(crate::say("Ligar a IA…")).clicked() {
            crate::promail_menu::open_ai_settings(ui.ctx(), acts);
            ui.close();
        }
        return;
    }
    let mut chosen: Option<(Kind, String)> = None;
    // Answering: the suggested reply first.
    if c.mode.is_some() && ui.button(Kind::Reply.title()).clicked() {
        chosen = Some((Kind::Reply, String::new()));
    }
    if ui.button(Kind::Write.title()).clicked() {
        chosen = Some((Kind::Write, String::new()));
    }
    ui.separator();
    let what = if sel.is_empty() { crate::say("(todo o texto)") } else { crate::say("(a seleção)") };
    ui.label(RichText::new(what).small().color(t.dim));
    for k in [Kind::Improve, Kind::Formal, Kind::Shorter, Kind::Spelling] {
        if ui.button(k.title()).clicked() {
            chosen = Some((k, String::new()));
        }
    }
    ui.menu_button(crate::say("Traduzir para"), |ui| {
        for l in LANGUAGES.map(crate::say) {
            if ui.button(l).clicked() {
                chosen = Some((Kind::Translate, l.to_string()));
            }
        }
    });
    let Some((kind, language)) = chosen else { return };
    ui.close();
    let mut bus = lock(&b);
    let a = bus.composes.entry(c.id).or_default();
    *a = ComposeAi { open: true, kind, language, ..Default::default() };
    // What it works on: the selection, or the user's own words; what it writes goes there.
    a.range = if sel.is_empty() && kind.rewrites() { 0..own_end(c) } else { sel.clone() };
    // Asked at once when there's nothing more to say.
    if !kind.needs_words() && kind != Kind::Reply {
        ask(&mut bus, c);
    }
}

/// Send the strip's question of message `c` to the session (through the bus).
fn ask(bus: &mut super::Bus, c: &Compose) {
    let Some(a) = bus.composes.get_mut(&c.id) else { return };
    let text = text_of(c, &a.range);
    match question(c, a, &text) {
        Some(q) => {
            a.busy = true;
            a.said = None;
            a.body_then = c.body.clone();
            bus.compose_asks.push((c.id, writer(), q));
        }
        None => {
            a.said = Some(Err(if a.kind.needs_words() {
                crate::say("Escreva primeiro o que quer que a IA escreva.").into()
            } else {
                crate::say("Não há texto para trabalhar: escreva ou selecione algum.").into()
            }))
        }
    }
}

/// The message `id`, a reply just opened, is written in Portuguese and sent in `language`: its
/// strip waits for the words to translate.
pub(crate) fn translate_later(ctx: &egui::Context, id: u64, language: &str) {
    lock(&bus(ctx)).composes.insert(id, ComposeAi { open: true, kind: Kind::Translate, language: language.to_string(), ..Default::default() });
}

/// The strip under the ribbon while the AI works for message `c`: what it was asked, what it
/// wrote, and the buttons to put it in or leave. What to put in, and where (characters of the
/// text, the cursor's when the text changed since), when the user puts it in.
pub(crate) fn compose_strip(ui: &mut Ui, t: &Tokens, c: &Compose, sel: &Range<usize>) -> Option<(Range<usize>, String)> {
    let b = bus(ui.ctx());
    let mut bus = lock(&b);
    if !bus.enabled || !bus.composes.get(&c.id).is_some_and(|a| a.open) {
        return None;
    }
    let mut put: Option<(Range<usize>, String)> = None;
    let mut asked = false;
    let mut close = false;
    if let Some(a) = bus.composes.get_mut(&c.id) {
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(t.surface)
            .stroke(egui::Stroke::new(1.0, t.accent_soft))
            .corner_radius(crate::sizes::SURFACE_RADIUS)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let title = if a.kind == Kind::Translate {
                        crate::sayf!("Traduzir para {}" => "Translate into {}", a.language)
                    } else {
                        a.kind.title().to_string()
                    };
                    ui.label(RichText::new(title).strong().color(t.accent));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if crate::widgets::tiny_icon_button(ui, crate::icons::Icon::Close, "Close", t).clicked() {
                            close = true;
                        }
                    });
                });
                if matches!(a.kind, Kind::Write | Kind::Reply) {
                    let hint = if a.kind == Kind::Write {
                        crate::say("O que quer escrever? Ex.: pedir uma reunião na sexta para rever o orçamento")
                    } else {
                        crate::say("Opcional: o que deve dizer a resposta (aceitar, recusar, pedir mais dados…)")
                    };
                    let r = ui.add(crate::widgets::text_area(&mut a.prompt).hint_text(hint).desired_rows(2).desired_width(f32::INFINITY));
                    let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.command);
                    ui.horizontal(|ui| {
                        if (super::button(ui, t, crate::say("Gerar"), true, !a.busy).clicked() || enter) && !a.busy {
                            asked = true;
                        }
                        super::note(ui, t, crate::say("Ctrl+Enter para gerar"));
                    });
                }
                // A reply to a message that was translated: written first, then put in its language.
                if a.kind == Kind::Translate && !a.busy && a.said.is_none() {
                    ui.horizontal_wrapped(|ui| {
                        super::note(ui, t, crate::say("Escreva a resposta em português. Quando acabar:"));
                        if super::button(ui, t, &crate::sayf!("Traduzir para {}" => "Translate into {}", a.language), true, own_end(c) > 0).clicked()
                        {
                            a.range = 0..own_end(c);
                            asked = true;
                        }
                    });
                }
                if a.busy {
                    super::working(ui, t, crate::say("A IA está a escrever…"));
                }
                match &a.said {
                    Some(Ok(text)) => {
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().max_height(220.0).id_salt(("promail-ai-said", c.id)).show(ui, |ui| {
                            ui.add(egui::Label::new(RichText::new(text.as_str()).color(t.text)).wrap().selectable(true));
                        });
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let replaces = a.kind.rewrites() || !a.range.is_empty();
                            let label = if replaces { crate::say("Substituir o texto") } else { crate::say("Inserir na mensagem") };
                            if super::button(ui, t, label, true, true).clicked() {
                                let n = c.body.chars().count();
                                let range = if c.body == a.body_then && a.range.end <= n { a.range.clone() } else { sel.clone() };
                                put = Some((range, text.clone()));
                            }
                            if super::button(ui, t, crate::say("Gerar de novo"), false, !a.busy).clicked() {
                                asked = true;
                            }
                            if super::button(ui, t, crate::say("Copiar"), false, true).clicked() {
                                ui.ctx().copy_text(text.clone());
                            }
                        });
                        super::note(ui, t, crate::say("Reveja sempre o texto antes de enviar."));
                    }
                    Some(Err(e)) => super::error(ui, t, e),
                    None => {}
                }
            });
    }
    if asked {
        ask(&mut bus, c);
    }
    if close || put.is_some() {
        bus.composes.remove(&c.id);
    }
    put
}
