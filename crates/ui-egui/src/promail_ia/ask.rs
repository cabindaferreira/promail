//! Perguntar à IA: a question about the mail in the user's words. The model first makes it
//! searches (the search box's own words: `from:`, `subject:`, dates…), those are run over every
//! mailbox here, and what they find (who, when, the subject and the start of the text) goes to
//! the model with the question; its answer names the messages it used, each opened by a click.

use egui::{RichText, Ui};
use promail_engine::model::dates;
use promail_engine::{AiFound, Session};
use serde_json::json;

use super::{error, note, working};
use crate::Action;
use crate::theme::Tokens;

/// The most searches the model's are taken, and messages each gives.
const SEARCHES: usize = 3;
const EACH: usize = 15;
/// The most messages the model is told of, and the characters of each one's text.
const TOLD: usize = 20;
const TEXT_EACH: usize = 1200;

#[derive(Clone, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Idle,
    /// Waiting for the model's searches (the question's number).
    Searching(u64),
    /// Waiting for its answer.
    Answering(u64),
}

#[derive(Default)]
pub(crate) struct AskState {
    pub open: bool,
    pub(crate) question: String,
    stage: Stage,
    searches: Vec<String>,
    found: Vec<AiFound>,
    said: Option<Result<String, String>>,
}

impl AskState {
    pub(crate) fn busy(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// The number of the question it waits for.
    #[cfg(test)]
    pub(crate) fn stage_id(&self) -> Option<u64> {
        match self.stage {
            Stage::Searching(id) | Stage::Answering(id) => Some(id),
            Stage::Idle => None,
        }
    }

    /// An answer for this window: true when it was one of its questions'.
    pub(crate) fn answered(&mut self, s: &mut Session, id: u64, answer: &Result<String, String>) -> bool {
        match self.stage {
            Stage::Searching(n) if n == id => {
                self.searches = match answer {
                    Ok(text) => searches(text),
                    Err(_) => Vec::new(),
                };
                if self.searches.is_empty() {
                    self.searches = words(&self.question);
                }
                self.found = find(s, &self.searches);
                self.answer_with(s);
                true
            }
            Stage::Answering(n) if n == id => {
                self.stage = Stage::Idle;
                self.said = Some(answer.clone());
                true
            }
            _ => false,
        }
    }

    fn start(&mut self, s: &mut Session) {
        self.said = None;
        self.found.clear();
        self.searches.clear();
        let today = dates::day_string(dates::today(&s.clock));
        let system = if promail_engine::model::words::portuguese() {
            format!(
                "Transformas perguntas sobre o correio eletrónico do utilizador em pesquisas para a caixa de pesquisa do Promail. \
             Sintaxe: palavras (todas têm de aparecer), from:nome-ou-endereço, to:, subject:palavra, has:attachment, is:unread, is:flagged, \
             after:AAAA-MM-DD, before:AAAA-MM-DD, \"frase exata\", -palavra para excluir. Hoje é {today}. \
             Devolve de 1 a {SEARCHES} pesquisas alternativas, da mais precisa à mais larga, uma por linha, sem numeração nem explicações. \
             Usa poucas palavras-chave por pesquisa (as mais distintivas), e pensa em sinónimos em português e inglês."
            )
        } else {
            format!(
                "You turn questions about the user's email into searches for Promail's search box. \
                 Syntax: words (all must appear), from:name-or-address, to:, subject:word, has:attachment, is:unread, is:flagged, \
                 after:YYYY-MM-DD, before:YYYY-MM-DD, \"exact phrase\", -word to leave out. Today is {today}. \
                 Return 1 to {SEARCHES} alternative searches, from the most precise to the widest, one per line, no numbering or explanations. \
                 Use few keywords in each (the most distinctive), and think of synonyms in {} and English.",
                crate::i18n::in_english()
            )
        };
        match s.ask_ai(&system, self.question.trim()) {
            Ok(id) => self.stage = Stage::Searching(id),
            Err(e) => self.said = Some(Err(e)),
        }
    }

    /// The question asked again with what the searches found.
    fn answer_with(&mut self, s: &mut Session) {
        let system = if promail_engine::model::words::portuguese() {
            "És o assistente de correio do Promail. Respondes a perguntas sobre o correio do utilizador usando APENAS as mensagens fornecidas. \
             Cita as mensagens que usares pelo número entre parênteses retos, por exemplo [2]. Se as mensagens não chegarem para responder, diz isso \
             e sugere o que procurar. Nunca inventes. Responde em português de Portugal, de forma clara e concisa: primeiro a resposta, depois os detalhes; podes usar **negrito** e listas curtas, sem blocos de código.".to_string()
        } else {
            format!(
                "You are Promail's mail assistant. You answer questions about the user's email using ONLY the messages given. \
                 Cite the messages you use by their number in square brackets, for example [2]. If the messages aren't enough to answer, say so \
                 and suggest what to look for. Never make anything up. Answer in {}, clearly and concisely: the answer first, then the details; you may use **bold** and short lists, no code blocks.",
                crate::i18n::in_english()
            )
        };
        let mut context = String::new();
        if self.found.is_empty() {
            context.push_str(crate::say("(Nenhuma mensagem encontrada.)\n"));
        }
        for (i, f) in self.found.iter().enumerate() {
            let text = s.ai_message_text(&f.key, TEXT_EACH).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| f.preview.clone());
            context.push_str(&crate::sayf!("[{}] De: {} | Para: {} | Data: {} | Pasta: {} | Assunto: {}\n{}\n\n" => "[{}] From: {} | To: {} | Date: {} | Folder: {} | Subject: {}\n{}\n\n",
                i + 1,
                f.from,
                f.to,
                f.when,
                f.folder,
                f.subject,
                super::cut(&text, TEXT_EACH)
            ));
        }
        let question =
            crate::sayf!("Pergunta: {}\n\nMensagens encontradas:\n{context}" => "Question: {}\n\nMessages found:\n{context}", self.question.trim());
        match s.ask_ai(&system, &question) {
            Ok(id) => self.stage = Stage::Answering(id),
            Err(e) => {
                self.stage = Stage::Idle;
                self.said = Some(Err(e));
            }
        }
    }
}

/// The searches in the model's answer: a line each, without numbers, bullets or quotes around.
pub(crate) fn searches(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let l = line.trim().trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ')' | '-' | '*' | '•')).trim();
        let l = l.trim_matches('`').trim();
        let l = if l.len() > 1 && l.starts_with('\'') && l.ends_with('\'') { &l[1..l.len() - 1] } else { l };
        if l.is_empty() || l.len() > 200 || l.ends_with(':') {
            continue;
        }
        if !out.iter().any(|o| o.eq_ignore_ascii_case(l)) {
            out.push(l.to_string());
        }
        if out.len() == SEARCHES {
            break;
        }
    }
    out
}

/// The question's own longest words, each a search (when the model gave none).
pub(crate) fn words(question: &str) -> Vec<String> {
    let mut w: Vec<String> = question
        .split(|c: char| !c.is_alphanumeric() && c != '@' && c != '.')
        .map(|w| w.trim_matches('.').to_lowercase())
        .filter(|w| w.chars().count() > 4)
        .collect();
    w.sort_by_key(|x| std::cmp::Reverse(x.chars().count()));
    w.dedup();
    w.truncate(SEARCHES);
    w
}

/// What `searches` find in every mailbox: each message once, the newest first.
fn find(s: &mut Session, searches: &[String]) -> Vec<AiFound> {
    let mut all: Vec<AiFound> = Vec::new();
    for q in searches {
        for f in s.ai_search(q, EACH) {
            if !all.iter().any(|a| a.key == f.key) {
                all.push(f);
            }
        }
    }
    all.sort_by_key(|f| std::cmp::Reverse(f.date));
    all.truncate(TOLD);
    all
}

pub(super) fn window(s: &mut Session, t: &Tokens, ctx: &egui::Context, a: &mut AskState, acts: &mut Vec<Action>) {
    if !a.open {
        return;
    }
    let mut open = true;
    egui::Window::new(RichText::new(crate::say("Perguntar à IA")).strong())
        .id(egui::Id::unique("promail-ai-ask"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(580.0)
        .default_height(520.0)
        .frame(super::window_frame(t))
        .show(ctx, |ui| body(s, t, ui, a, acts));
    a.open = open;
}

fn body(s: &mut Session, t: &Tokens, ui: &mut Ui, a: &mut AskState, acts: &mut Vec<Action>) {
    if let Some(why) = s.ai_unavailable() {
        error(ui, t, why);
        return;
    }
    note(
        ui,
        t,
        crate::say(
            "Pergunte sobre o seu correio, por exemplo: «Quando é a reunião com o fornecedor?», «Que faturas recebi este mês?», «O que me pediu o Rui sobre o orçamento?»",
        ),
    );
    ui.add_space(4.0);
    let r =
        ui.add(crate::widgets::text_area(&mut a.question).hint_text(crate::say("Escreva a pergunta…")).desired_rows(2).desired_width(f32::INFINITY));
    let enter = r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && (i.modifiers.command || !i.modifiers.shift));
    ui.horizontal(|ui| {
        let can = !a.busy() && !a.question.trim().is_empty();
        if (super::button(ui, t, crate::say("Perguntar"), true, can).clicked() || enter) && can {
            // The Enter typed doesn't stay in the question.
            let q = a.question.trim_end_matches('\n').to_string();
            a.question = q;
            a.start(s);
        }
        note(ui, t, crate::say("Enter para perguntar · as mensagens encontradas são enviadas ao serviço de IA configurado"));
    });
    match a.stage {
        Stage::Searching(_) => working(ui, t, crate::say("A procurar no correio…")),
        Stage::Answering(_) => working(
            ui,
            t,
            &crate::sayf!("A ler {} mensagens e a preparar a resposta…" => "Reading {} messages and preparing the answer…", a.found.len()),
        ),
        Stage::Idle => {}
    }
    ui.add_space(6.0);
    egui::ScrollArea::vertical().auto_shrink([false, true]).id_salt("promail-ai-ask-said").show(ui, |ui| {
        match &a.said {
            Some(Ok(text)) => {
                // Drawn formatted, whatever marks the model used.
                let doc = super::markdown::parse(text);
                super::markdown::show(ui, t, &doc, &|_| String::new());
                ui.horizontal(|ui| {
                    if ui.small_button(crate::say("Copiar resposta")).clicked() {
                        ui.ctx().copy_text(super::markdown::plain(&doc));
                    }
                });
            }
            Some(Err(e)) => error(ui, t, e),
            None => {}
        }
        if !a.found.is_empty() && !matches!(a.stage, Stage::Searching(_)) {
            ui.add_space(8.0);
            // The searches the model asked for: under the pointer, not in the answer's way.
            let r =
                ui.label(RichText::new(crate::sayf!("Mensagens consultadas ({})" => "Messages consulted ({})", a.found.len())).strong().color(t.dim));
            if !a.searches.is_empty() {
                r.on_hover_text(crate::sayf!("Pesquisas: {}" => "Searches: {}", a.searches.join(" · ")));
            }
            for (i, f) in a.found.iter().enumerate() {
                let line = format!(
                    "[{}] {} — {} · {}",
                    i + 1,
                    if f.subject.is_empty() { crate::say("(sem assunto)") } else { f.subject.as_str() },
                    f.from,
                    f.when
                );
                if ui
                    .add(egui::Button::new(RichText::new(line).color(t.text)).frame(false).truncate())
                    .on_hover_text(crate::say("Abrir a mensagem"))
                    .clicked()
                {
                    acts.push(Action::Run("message.reveal", json!({"key": f.key.to_id()})));
                }
            }
        } else if a.said.is_some() && a.found.is_empty() && !a.busy() {
            note(ui, t, crate::say("Nenhuma mensagem encontrada nas pastas deste computador."));
        }
    });
}
