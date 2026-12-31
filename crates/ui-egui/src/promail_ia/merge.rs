//! Envio em massa: one message for each person of a list pasted in (a line each, or a CSV with
//! a name and an address), its subject and text filled in for them (`{nome}`, `{primeiro_nome}`,
//! `{email}`), and personalised by the AI if asked. Each goes on its own, to that person alone
//! (no one sees the others' addresses), from the account chosen, one every few seconds, after the
//! user confirmed how many go. It can be stopped at any time; what went, went.

use std::collections::HashMap;

use egui::{RichText, Ui};
use promail_engine::model::EmailAddress;
use promail_engine::{Session, merge_fields, merge_people};

use super::{error, note, working, writer};
use crate::theme::Tokens;

/// Seconds between two messages (servers take a burst of mail for spam).
const GAP: f64 = 3.0;
/// The most people one merge goes to.
pub(crate) const MOST: usize = 500;

/// A merge on its way.
#[derive(Clone, Debug, Default)]
struct Run {
    account: String,
    people: Vec<EmailAddress>,
    subject: String,
    body: String,
    personalise: bool,
    instructions: String,
    /// The next person (an index of `people`).
    next: usize,
    /// When the next may go (egui's time).
    next_at: f64,
    /// The AI writing the next one's (its question's number), and what it wrote.
    waiting: Option<u64>,
    written: Option<Result<String, String>>,
    sent: usize,
    failed: Vec<String>,
    stopped: bool,
}

impl Run {
    fn done(&self) -> bool {
        self.stopped || self.next >= self.people.len()
    }
}

#[derive(Default)]
pub(crate) struct MergeState {
    pub open: bool,
    account: String,
    people_text: String,
    subject: String,
    body: String,
    personalise: bool,
    instructions: String,
    /// Whose message the preview shows.
    preview_at: usize,
    /// The AI's version of a person's message for the preview, by their address.
    previews: HashMap<String, Result<String, String>>,
    preview_asked: Option<(u64, String)>,
    confirming: bool,
    run: Option<Run>,
}

impl MergeState {
    pub(crate) fn busy(&self) -> bool {
        self.preview_asked.is_some() || self.run.as_ref().is_some_and(|r| !r.done())
    }

    pub(crate) fn answered(&mut self, id: u64, answer: Result<String, String>) {
        let answer = answer.map(|t| super::compose::clean(&t));
        if let Some((n, email)) = &self.preview_asked
            && *n == id
        {
            self.previews.insert(email.clone(), answer);
            self.preview_asked = None;
            return;
        }
        if let Some(r) = &mut self.run
            && r.waiting == Some(id)
        {
            r.waiting = None;
            r.written = Some(answer);
        }
    }
}

/// The question that personalises `body` (filled in already) for `to`.
pub(crate) fn personalise_question(to: &EmailAddress, body: &str, instructions: &str) -> String {
    let who = if to.name.trim().is_empty() { to.email.clone() } else { format!("{} <{}>", to.name.trim(), to.email) };
    let how = if instructions.trim().is_empty() {
        crate::say("Adapta ligeiramente a saudação e o texto a esta pessoa.").to_string()
    } else {
        instructions.trim().to_string()
    };
    crate::sayf!("Personaliza o e-mail seguinte para o destinatário {who}. Instruções: {how}\nMantém o propósito e todas as informações (datas, valores, endereços, links). Devolve só o corpo do e-mail.\n\nE-mail base:\n{body}" => "Personalise the following email for the recipient {who}. Instructions: {how}\nKeep its purpose, its language and all the information (dates, amounts, addresses, links). Return only the body of the email.\n\nBase email:\n{body}"
    )
}

/// The merge's next step, each frame: the next message asked of the AI, or sent, once its time
/// has come.
fn step(s: &mut Session, r: &mut Run, now: f64) {
    if r.done() || r.waiting.is_some() || now < r.next_at {
        return;
    }
    let Some(to) = r.people.get(r.next).cloned() else { return };
    let subject = merge_fields(&r.subject, &to.name, &to.email);
    let mut body = merge_fields(&r.body, &to.name, &to.email);
    if r.personalise {
        match r.written.take() {
            None => {
                match s.ask_ai(&writer(), &personalise_question(&to, &body, &r.instructions)) {
                    Ok(id) => r.waiting = Some(id),
                    Err(e) => {
                        r.failed.push(format!("{}: {e}", to.email));
                        r.stopped = true;
                    }
                }
                return;
            }
            Some(Ok(text)) => body = text,
            Some(Err(e)) => {
                r.failed.push(crate::sayf!("{}: a IA não escreveu a mensagem ({e})" => "{}: the AI didn't write the message ({e})", to.email));
                r.next += 1;
                return;
            }
        }
    }
    match s.send_merged(Some(&r.account), &to, &subject, &body) {
        Ok(_) => r.sent += 1,
        Err(e) => r.failed.push(format!("{}: {e}", to.email)),
    }
    r.next += 1;
    r.next_at = now + GAP;
}

pub(super) fn window(s: &mut Session, t: &Tokens, ctx: &egui::Context, m: &mut MergeState) {
    let now = ctx.input(|i| i.time);
    if let Some(r) = &mut m.run {
        step(s, r, now);
    }
    if !m.open {
        // Closed while it was sending: it stops.
        if let Some(r) = &mut m.run {
            r.stopped = true;
        }
        return;
    }
    let mut open = true;
    egui::Window::new(RichText::new(crate::say("Envio em massa")).strong())
        .id(egui::Id::unique("promail-ai-merge"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(640.0)
        .default_height(600.0)
        .frame(super::window_frame(t))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, true]).id_salt("promail-ai-merge-body").show(ui, |ui| body(s, t, ui, m, now));
        });
    m.open = open;
}

fn body(s: &mut Session, t: &Tokens, ui: &mut Ui, m: &mut MergeState, now: f64) {
    if let Some(r) = &mut m.run {
        progress(t, ui, r, now);
        if r.done() && ui.button(crate::say("Novo envio")).clicked() {
            m.run = None;
            m.confirming = false;
        }
        return;
    }
    // From which account.
    let senders: Vec<(String, String)> =
        s.accounts.iter().filter(|a| s.send_block(&a.config.id).is_none()).map(|a| (a.config.id.clone(), a.config.email.clone())).collect();
    if senders.is_empty() {
        error(ui, t, crate::say("Não há nenhuma conta que possa enviar correio."));
        return;
    }
    if !senders.iter().any(|(id, _)| *id == m.account) {
        let current = s.current_account().map(|a| a.config.id.clone()).unwrap_or_default();
        m.account = senders.iter().find(|(id, _)| *id == current).unwrap_or(&senders[0]).0.clone();
    }
    ui.horizontal(|ui| {
        ui.label(crate::say("De:"));
        let shown = senders.iter().find(|(id, _)| *id == m.account).map(|(_, e)| e.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt("promail-merge-from").selected_text(shown).width(280.0).show_ui(ui, |ui| {
            for (id, email) in &senders {
                ui.selectable_value(&mut m.account, id.clone(), email.as_str());
            }
        });
    });
    ui.add_space(6.0);
    ui.label(RichText::new(crate::say("Destinatários")).strong());
    note(ui, t, crate::say("Um por linha: «Nome <email>», só o endereço, ou linhas de um CSV/Excel com nome e e-mail (copiar e colar as colunas)."));
    ui.add(
        crate::widgets::text_area(&mut m.people_text)
            .hint_text(crate::say("Ana Lima, ana@exemplo.ao\nrui@exemplo.ao"))
            .desired_rows(5)
            .desired_width(f32::INFINITY),
    );
    let (people, skipped) = merge_people(&m.people_text);
    let too_many = people.len() > super::merge::MOST;
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::sayf!("{} destinatário(s)" => "{} recipient(s)", people.len())).color(if people.is_empty() {
            t.dim
        } else {
            t.ok
        }));
        if skipped > 0 {
            ui.label(
                RichText::new(crate::sayf!("· {skipped} linha(s) sem endereço ignorada(s)" => "· {skipped} line(s) without an address ignored"))
                    .color(t.warn),
            );
        }
    });
    if too_many {
        error(ui, t, &crate::sayf!("No máximo {MOST} destinatários por envio." => "At most {MOST} recipients per mailing."));
    }
    ui.add_space(6.0);
    ui.label(RichText::new(crate::say("Assunto")).strong());
    ui.add(crate::widgets::line_edit(&mut m.subject).hint_text(crate::say("Ex.: Convite para {primeiro_nome}")).desired_width(f32::INFINITY));
    ui.add_space(4.0);
    ui.label(RichText::new(crate::say("Mensagem")).strong());
    note(ui, t, crate::say("Campos: {nome}, {primeiro_nome}, {email}. A assinatura da conta e o aviso da organização são acrescentados."));
    ui.add(crate::widgets::text_area(&mut m.body).hint_text(crate::say("Olá {primeiro_nome},\n\n…")).desired_rows(7).desired_width(f32::INFINITY));
    ui.add_space(4.0);
    let ai_ok = s.ai_unavailable().is_none();
    ui.add_enabled_ui(ai_ok, |ui| {
        ui.checkbox(&mut m.personalise, crate::say("Personalizar cada mensagem com IA"));
    });
    if !ai_ok {
        note(ui, t, crate::say("Para personalizar com IA, indique a chave em Ficheiro › Opções › AI agents › Inteligência artificial."));
        m.personalise = false;
    }
    if m.personalise {
        ui.add(
            crate::widgets::text_area(&mut m.instructions)
                .hint_text(crate::say("Instruções para a IA (opcional). Ex.: menciona a empresa de cada pessoa pelo domínio do e-mail; tom caloroso"))
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
    }
    // The preview: one person's message, as it will go.
    if !people.is_empty() {
        ui.add_space(8.0);
        m.preview_at = m.preview_at.min(people.len() - 1);
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::say("Pré-visualização")).strong());
            if ui.small_button("◀").clicked() {
                m.preview_at = m.preview_at.saturating_sub(1);
            }
            ui.label(format!("{}/{}", m.preview_at + 1, people.len()));
            if ui.small_button("▶").clicked() {
                m.preview_at = (m.preview_at + 1).min(people.len() - 1);
            }
        });
        let to = &people[m.preview_at];
        let subject = merge_fields(&m.subject, &to.name, &to.email);
        let filled = merge_fields(&m.body, &to.name, &to.email);
        egui::Frame::new().fill(t.chrome).corner_radius(crate::sizes::SURFACE_RADIUS).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(crate::sayf!("Para: {to}" => "To: {to}")).color(t.dim));
            ui.label(RichText::new(crate::sayf!("Assunto: {subject}" => "Subject: {subject}")).color(t.dim));
            ui.separator();
            let shown = if m.personalise { m.previews.get(&to.email.to_lowercase()) } else { None };
            match shown {
                Some(Ok(text)) => {
                    ui.add(egui::Label::new(text.as_str()).wrap());
                }
                Some(Err(e)) => error(ui, t, e),
                None => {
                    ui.add(egui::Label::new(filled.as_str()).wrap());
                }
            }
        });
        if m.personalise {
            ui.horizontal(|ui| {
                let busy = m.preview_asked.is_some();
                if super::button(ui, t, crate::say("Ver versão da IA para esta pessoa"), false, !busy && !filled.trim().is_empty()).clicked() {
                    match s.ask_ai(&writer(), &personalise_question(to, &filled, &m.instructions)) {
                        Ok(id) => m.preview_asked = Some((id, to.email.to_lowercase())),
                        Err(e) => {
                            m.previews.insert(to.email.to_lowercase(), Err(e));
                        }
                    }
                }
                if busy {
                    ui.add(egui::Spinner::new().color(t.accent));
                }
            });
        }
    }
    ui.add_space(10.0);
    let ready = !people.is_empty() && !too_many && !m.subject.trim().is_empty() && !m.body.trim().is_empty();
    if !m.confirming {
        let label = crate::sayf!("Enviar {} mensagem(ns)…" => "Send {} message(s)…", people.len());
        if super::button(ui, t, &label, true, ready).clicked() {
            m.confirming = true;
        }
        if !ready {
            note(ui, t, crate::say("Preencha os destinatários, o assunto e a mensagem."));
        }
        return;
    }
    let from = senders.iter().find(|(id, _)| *id == m.account).map(|(_, e)| e.clone()).unwrap_or_default();
    egui::Frame::new().fill(t.warn.gamma_multiply(0.12)).corner_radius(crate::sizes::SURFACE_RADIUS).inner_margin(egui::Margin::same(10)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            let ai = if m.personalise { crate::say(", cada uma escrita pela IA") } else { "" };
            ui.label(
                RichText::new(crate::sayf!("Vão ser enviadas {} mensagens separadas a partir de {from}, uma para cada pessoa{ai}, uma a cada {GAP:.0} segundos. Confirma?" => "{} separate messages will be sent from {from}, one to each person{ai}, one every {GAP:.0} seconds. Go ahead?",
                    people.len()
                ))
                .strong(),
            );
            ui.horizontal(|ui| {
                if super::button(ui, t, &crate::sayf!("Sim, enviar {}" => "Yes, send {}", people.len()), true, ready).clicked() {
                    m.run = Some(Run {
                        account: m.account.clone(),
                        people: people.clone(),
                        subject: m.subject.clone(),
                        body: m.body.clone(),
                        personalise: m.personalise,
                        instructions: m.instructions.clone(),
                        next_at: now,
                        ..Default::default()
                    });
                    m.confirming = false;
                }
                if super::button(ui, t, crate::say("Cancelar"), false, true).clicked() {
                    m.confirming = false;
                }
            });
        },
    );
}

/// A merge on its way: how far it is, what failed, and Stop.
fn progress(t: &Tokens, ui: &mut Ui, r: &mut Run, now: f64) {
    let total = r.people.len().max(1);
    let gone = r.next.min(total);
    ui.label(RichText::new(crate::sayf!("Enviadas {} de {}" => "{} of {} sent", r.sent, r.people.len())).strong());
    ui.add(egui::ProgressBar::new(gone as f32 / total as f32).show_percentage());
    if !r.done() {
        if r.waiting.is_some() {
            let who = r.people.get(r.next).map(|p| p.email.as_str()).unwrap_or("");
            working(ui, t, &crate::sayf!("A IA está a escrever a mensagem para {who}…" => "The AI is writing the message to {who}…"));
        } else {
            let wait = (r.next_at - now).max(0.0);
            working(ui, t, &crate::sayf!("A enviar… próxima dentro de {wait:.0} s" => "Sending… next in {wait:.0} s"));
        }
        if super::button(ui, t, crate::say("Parar"), false, true).clicked() {
            r.stopped = true;
        }
    } else if r.stopped {
        ui.label(
            RichText::new(crate::sayf!("Parado: {} não enviada(s)." => "Stopped: {} not sent.", r.people.len() - r.next.min(r.people.len())))
                .color(t.warn),
        );
    } else {
        ui.label(RichText::new(crate::say("Concluído. As mensagens ficam em Itens enviados; as que falharem ficam na Caixa de saída.")).color(t.ok));
    }
    if !r.failed.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(crate::sayf!("Falharam {}:" => "{} failed:", r.failed.len())).color(t.danger));
        for f in &r.failed {
            error(ui, t, f);
        }
    }
}

#[cfg(test)]
mod tests {
    use promail_engine::model::Job;

    use super::*;

    /// One message a person, one every few seconds, each to them alone; Parar stops it.
    #[test]
    fn a_merge_goes_one_by_one_and_stops() {
        let (mut a, _dir) = crate::tests::app("promail-ai-merge");
        let s = &mut a.session;
        let account = s.accounts.first().map(|x| x.config.id.clone()).unwrap();
        let people = merge_people("Ana Lima, ana@example.org\nrui@example.org\nzoe@example.org").0;
        let mut r = Run { account, people, subject: "Convite {primeiro_nome}".into(), body: "Olá {nome}".into(), ..Default::default() };
        s.take_jobs();
        step(s, &mut r, 0.0);
        step(s, &mut r, 1.0);
        assert_eq!((r.sent, r.next), (1, 1), "{:?}", r.failed);
        step(s, &mut r, GAP);
        assert_eq!((r.sent, r.next), (2, 2), "{:?}", r.failed);
        r.stopped = true;
        step(s, &mut r, 100.0);
        assert_eq!(r.sent, 2);
        assert!(r.done());
        // The sample mailbox files each in Sent (no server); a server account's go as a job each.
        assert!(!s.take_jobs().iter().any(|j| matches!(j, Job::Send { recipients, .. } if recipients.len() != 1)));
    }

    /// Personalised: the AI is asked first, what it wrote goes; what it couldn't write, doesn't.
    #[test]
    fn a_personalised_merge_waits_for_the_ai() {
        let (mut a, _dir) = crate::tests::app("promail-ai-merge-ai");
        let s = &mut a.session;
        s.prefs.ai_key = true;
        let account = s.accounts.first().map(|x| x.config.id.clone()).unwrap();
        let people = merge_people("ana@example.org\nrui@example.org").0;
        let mut r = Run { account, people, subject: "Olá".into(), body: "Olá {email}".into(), personalise: true, ..Default::default() };
        step(s, &mut r, 0.0);
        let id = r.waiting.expect("asked the AI");
        let jobs = s.take_jobs();
        assert!(jobs.iter().any(|j| matches!(j, Job::Ai { ask, .. } if ask.turns[0].text.contains("Olá ana@example.org"))), "{jobs:?}");
        let mut m = MergeState { run: Some(r), ..Default::default() };
        m.answered(id, Ok("Cara Ana, olá.".into()));
        let mut r = m.run.take().unwrap();
        step(s, &mut r, 0.5);
        assert_eq!((r.sent, r.next), (1, 1), "{:?}", r.failed);
        step(s, &mut r, GAP + 1.0);
        assert!(r.waiting.is_some(), "asked again");
        r.waiting = None;
        r.written = Some(Err("limite".into()));
        step(s, &mut r, GAP + 2.0);
        assert_eq!((r.sent, r.next, r.failed.len()), (1, 2, 1));
        assert!(r.done());
    }
}
