//! Promail's own functions in the Home tab: Resumir, Traduzir and Ouvir on the message being read
//! ([`reading`]); Por responder, Anexos, Pagamentos and Newsletters, pages drawn in place of the
//! list and the message ([`pages`]); and the menu of the important people. What they find is the
//! engine's (`session/promail_inbox.rs`).
//!
//! The row of buttons, the pages and the reading pane don't all have the session to change, nor
//! the system's services: what they ask waits in a [`State`] kept in egui's memory, and
//! [`frame`], run every frame of the main window, does it.
//!
//! Promail's interface is Portuguese: its words here are written in Portuguese, not looked up in
//! the catalogs (as `promail.rs`).

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

use egui::{RichText, Sense, Ui, pos2, vec2};
use promail_engine::model::MessageKey;
use promail_engine::{Bill, BodyFacts, FoundFile, ListFilter, Newsletter, PaymentKind, Session, Waiting, body_facts};
use serde_json::{Value, json};

use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::{Action, Lane, Services, Work};

mod pages;
mod reading;

pub(crate) use reading::strips;

/// Work handed out at once: one done lets the next be read.
const AWAY: usize = 3;
/// How long after the last page is closed what they work on is let go of, in seconds: going from
/// one to a message and back finds it as it was.
const RESTS: f64 = 120.0;
/// How often what's found is put together again while more is.
const AGAIN: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Page {
    Waiting,
    Files,
    Payments,
    Newsletters,
}

/// What a page shows, as last put together.
#[derive(Default)]
struct Data {
    /// For which page and state of the look, and when.
    of: Option<(Page, u64)>,
    at: f64,
    on_me: Vec<Waiting>,
    on_them: Vec<Waiting>,
    files: Vec<FoundFile>,
    bills: Vec<Bill>,
    lists: Vec<Newsletter>,
}

/// What a page asks, done by [`frame`] with the session and the system's services.
enum Ask {
    Run(&'static str, Value),
    /// Shown in the reading pane, with a file of it.
    Open(MessageKey, Option<usize>),
    Reply(MessageKey),
    SaveFiles(Vec<(MessageKey, usize)>),
    Export(Vec<Bill>),
    Leave(Vec<String>),
}

/// Something asked twice before it's done.
struct Confirm {
    text: String,
    yes: &'static str,
    then: Ask,
}

#[derive(Default)]
struct State {
    page: Option<Page>,
    tab: usize,
    search: String,
    chosen: HashSet<(MessageKey, usize)>,
    data: Data,
    asks: Vec<Ask>,
    confirm: Option<Confirm>,
    /// The important person being typed in the menu.
    person: String,
    /// Sources read on the lane, on their way back to the session.
    read: Arc<Mutex<Vec<(MessageKey, BodyFacts)>>>,
    away: usize,
    /// When what the pages work on is let go of, once none is open.
    rest_at: Option<f64>,
    reading: reading::Reading,
}

fn state(ctx: &egui::Context) -> Arc<Mutex<State>> {
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with(egui::Id::unique("promail-funcoes"), || Arc::new(Mutex::new(State::default()))).clone())
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether one of the pages is over the list and the message (what the keys and the buttons
/// would do to a message out of sight isn't done).
pub(crate) fn page_open(ctx: &egui::Context) -> bool {
    lock(&state(ctx)).page.is_some()
}

#[cfg(test)]
pub(crate) fn open_page(ctx: &egui::Context, page: Page) {
    show_page(&mut lock(&state(ctx)), Some(page));
}

fn show_page(st: &mut State, page: Option<Page>) {
    st.page = page;
    st.tab = 0;
    st.search.clear();
    st.chosen.clear();
    st.confirm = None;
    st.data = Data::default();
}

/// The Home row's own buttons, in the order they stand.
pub(crate) const NAMES: [&str; 8] = ["Resumir", "Traduzir", "Ouvir", "Por responder", "Anexos", "Pagamentos", "Importantes", "Newsletters"];
const ICONS: [Icon; 8] = [Icon::Summary, Icon::Translate, Icon::Listen, Icon::Awaiting, Icon::Files, Icon::Payments, Icon::Vip, Icon::Newsletters];

const TIPS: [&str; 8] = [
    "Resumir a conversa em poucas linhas (IA)",
    "Traduzir a mensagem para português (IA)",
    "Ouvir a mensagem lida em voz alta",
    "Quem espera resposta sua, e de quem a espera",
    "Todos os ficheiros recebidos e enviados",
    "Faturas, prazos e IBAN encontrados nos e-mails",
    "As pessoas importantes: ver só o correio delas e ser sempre avisado",
    "As listas e a publicidade que recebe, e como sair delas",
];

/// Button `i` of [`NAMES`] ([`crate::promail_style::row_button`]).
pub(crate) fn button(ui: &mut Ui, s: &Session, t: &Tokens, i: usize, named: bool, acts: &mut Vec<Action>) {
    let (Some(icon), Some(label)) = (ICONS.get(i).copied(), NAMES.get(i).copied().map(crate::say)) else { return };
    let shared = state(ui.ctx());
    let mut st = lock(&shared);
    let page = match i {
        3 => Some(Page::Waiting),
        4 => Some(Page::Files),
        5 => Some(Page::Payments),
        7 => Some(Page::Newsletters),
        _ => None,
    };
    let read = s.reading.as_ref().filter(|r| r.parsed.is_some() && st.page.is_none() && s.compose.is_none()).map(|r| r.key.clone());
    let (enabled, on) = match (page, i) {
        (Some(p), _) => (true, st.page == Some(p)),
        (None, 6) => (true, s.filter == ListFilter::Vip),
        _ => (read.is_some(), read.as_ref().is_some_and(|k| st.reading.on(i, k))),
    };
    let r = crate::promail_style::row_button(ui, t, icon, label, named, i == 6, enabled, on);
    let r = r.on_hover_text(TIPS.get(i).copied().map(crate::say).unwrap_or_default());
    if i == 6 {
        egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| important_menu(ui, s, t, &mut st.person, acts));
    } else if r.clicked() {
        match (page, read) {
            (Some(p), _) => {
                let next = (st.page != Some(p)).then_some(p);
                show_page(&mut st, next);
            }
            (None, Some(key)) => st.reading.toggle(i, key),
            _ => {}
        }
    }
}

/// All eight in one menu, where not even their icons fit.
pub(crate) fn menu(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let r = crate::promail_style::row_button(ui, t, Icon::Sparkles, crate::say("Ferramentas do Promail"), false, true, true, page_open(ui.ctx()));
    let r = r.on_hover_text(crate::say("Resumir, traduzir, ouvir, por responder, anexos, pagamentos, importantes, newsletters"));
    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        for i in 0..NAMES.len() {
            button(ui, s, t, i, true, acts);
        }
    });
}

fn important_menu(ui: &mut Ui, s: &Session, t: &Tokens, person: &mut String, acts: &mut Vec<Action>) {
    use crate::promail_style::item;
    ui.set_width(290.0);
    ui.add_space(4.0);
    ui.label(RichText::new(crate::say("Pessoas importantes")).font(theme::semibold(crate::sizes::BODY)).color(t.text));
    ui.add_space(2.0);
    if s.vips().is_empty() {
        ui.label(
            RichText::new(crate::say("Ainda não escolheu ninguém. O correio destas pessoas fica marcado com uma estrela na lista."))
                .color(t.dim)
                .small(),
        );
    }
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        for v in s.vips() {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            let name = if v.name.trim().is_empty() { v.email.as_str() } else { v.name.as_str() };
            crate::widgets::named(
                ui,
                &resp,
                &crate::sayf!("Tirar {name} das pessoas importantes" => "Remove {name} from the important people"),
                true,
                None,
            );
            if resp.hovered() {
                ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), t.hover);
            }
            crate::photos::avatar(ui, s, pos2(r.left() + 17.0, r.center().y), 13.0, &v.email, &v.initials(), theme::avatar_color(&v.email, t.dark));
            let g = crate::widgets::one_line(ui, name, theme::regular(crate::sizes::BODY), t.text, r.width() - 78.0);
            ui.painter().galley(pos2(r.left() + 38.0, r.center().y - g.size().y / 2.0), g, t.text);
            icons::paint_star(ui.painter(), egui::Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(14.0, 14.0)), t.accent);
            if resp.on_hover_text(crate::sayf!("{} (clique para tirar)" => "{} (click to remove)", v.email)).clicked() {
                acts.push(Action::Run("people.important", json!({"email": v.email, "on": false})));
            }
        }
    });
    // Whoever the message selected is from, in one click.
    if let Some(m) = s.first_selected().filter(|m| !m.from.email.is_empty() && !s.is_vip(&m.from.email))
        && item(ui, t, Icon::PersonAdd, &crate::sayf!("Adicionar {}" => "Add {}", m.from.display()), "").clicked()
    {
        acts.push(Action::Run("people.important", json!({"email": m.from.email, "name": m.from.name, "on": true})));
    }
    ui.horizontal(|ui| {
        let r = ui.add(crate::widgets::line_edit(person).hint_text(crate::say("Adicionar pessoa: nome@empresa.com")).desired_width(210.0));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let good = promail_engine::model::addr::is_valid_email(person.trim());
        if crate::promail_ia::button(ui, t, crate::say("Adicionar"), false, good).clicked() || enter && good {
            acts.push(Action::Run("people.important", json!({"email": person.trim(), "on": true})));
            person.clear();
        }
    });
    ui.separator();
    let only = s.filter == ListFilter::Vip;
    ui.add_enabled_ui(!s.vips().is_empty(), |ui| {
        if item(ui, t, if only { Icon::Done } else { Icon::Funnel }, crate::say("Mostrar só estas pessoas"), "").clicked() {
            acts.push(Action::Run("list.filter", json!({"value": if only { "all" } else { "vip" }})));
            ui.close();
        }
    });
    let mut always = s.vips_always();
    if ui.checkbox(&mut always, crate::say("Avisar sempre, mesmo em pausa")).changed() {
        acts.push(Action::Run("people.important", json!({"always": always})));
    }
    ui.add_space(4.0);
}

/// The page open, in place of the list and the message; false with none.
pub(crate) fn show(s: &Session, t: &Tokens, ui: &mut Ui) -> bool {
    let shared = state(ui.ctx());
    let mut st = lock(&shared);
    let Some(page) = st.page else { return false };
    let id = egui::Id::unique(("promail-page", page, st.tab));
    crate::motion::arrive(ui, id, |ui| pages::show(s, t, ui, &mut st, page));
    true
}

/// Every frame of the main window: what was asked done, the mail looked through a little, the
/// voice carried on.
pub(crate) fn frame(
    s: &mut Session,
    services: &mut dyn Services,
    fonts: &crate::thumbs::Fonts,
    viewed: &mut Option<(MessageKey, usize)>,
    ctx: &egui::Context,
    acts: &mut Vec<Action>,
) {
    let shared = state(ctx);
    let mut st = lock(&shared);
    let st = &mut *st;
    if st.page.is_some() {
        // Something of the mail's asked for elsewhere (a folder, a message, one written), or
        // Escape: the page is over.
        let left = acts.iter().any(|a| match a {
            Action::Open(_) | Action::Search(_) => true,
            Action::Run(id, _) => ["folder.open", "mail.new", "list.open", "search", "view.module", "module."].iter().any(|x| id.starts_with(x)),
            _ => false,
        });
        let escape = st.confirm.is_none() && !ctx.text_edit_focused() && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if left || escape || s.compose.is_some() || s.module != promail_engine::Module::Mail || s.accounts.is_empty() {
            show_page(st, None);
        }
    }
    for ask in std::mem::take(&mut st.asks) {
        done(s, services, st, viewed, acts, ask);
    }
    if let Some(page) = st.page {
        look(s, services, fonts, st, ctx);
        let (now, rev) = (ctx.input(|i| i.time), s.look_state().revision);
        let d = &mut st.data;
        let new = d.of.is_none_or(|(p, _)| p != page);
        if new || d.of != Some((page, rev)) && (now - d.at >= AGAIN || !s.look_state().busy) {
            *d = Data { of: Some((page, rev)), at: now, ..Default::default() };
            match page {
                Page::Waiting => (d.on_me, d.on_them) = s.waiting(),
                Page::Files => d.files = s.all_files(),
                Page::Payments => d.bills = s.bills(),
                Page::Newsletters => d.lists = s.newsletters(),
            }
            ctx.request_repaint();
        }
        st.rest_at = Some(now + RESTS);
    } else if let Some(at) = st.rest_at {
        // What was still being read when the page closed isn't lost.
        take_back(s, st);
        let now = ctx.input(|i| i.time);
        if now >= at && s.look_rest() {
            st.rest_at = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - now).max(1.0)));
        }
    }
    st.reading.frame(s, services, ctx, acts);
}

/// The sources read on the lane since, handed to the session.
fn take_back(s: &mut Session, st: &mut State) {
    let back = std::mem::take(&mut *lock(&st.read));
    for (key, facts) in back {
        st.away = st.away.saturating_sub(1);
        s.look_read(key, facts);
    }
}

/// A few steps of looking through the mail: a frame's worth, the sources read on their lane.
fn look(s: &mut Session, services: &mut dyn Services, fonts: &crate::thumbs::Fonts, st: &mut State, ctx: &egui::Context) {
    take_back(s, st);
    s.look();
    let start = web_time::Instant::now();
    while s.look_state().busy && st.away < AWAY && start.elapsed().as_millis() < 6 {
        let Some(b) = s.look_step() else {
            if s.look_state().left == st.away {
                break;
            }
            continue;
        };
        st.away += 1;
        let (out, fonts, wake) = (st.read.clone(), fonts.clone(), ctx.clone());
        let run = Box::new(move || {
            // One that breaks a reader is read as saying nothing: the others go on.
            let facts = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                body_facts(&b.raw, b.mine, &|pdf| crate::look::pdf_text::pdf_text(pdf, &fonts))
            }));
            lock(&out).push((b.key, facts.unwrap_or_default()));
            crate::wake(&wake);
        });
        if let Err(work) = services.background(Lane::Looking, Work { run, cancelled: Arc::new(AtomicBool::new(false)), first: false }) {
            (work.run)();
        }
    }
    if s.look_state().busy {
        ctx.request_repaint_after(std::time::Duration::from_millis(if st.away >= AWAY { 200 } else { 16 }));
    }
}

fn done(s: &mut Session, services: &mut dyn Services, st: &mut State, viewed: &mut Option<(MessageKey, usize)>, acts: &mut Vec<Action>, ask: Ask) {
    let open = |s: &mut Session, st: &mut State, key: &MessageKey| match s.reveal_message(key) {
        Ok(_) => {
            show_page(st, None);
            true
        }
        Err(e) => {
            s.notice(e.to_string(), true);
            false
        }
    };
    match ask {
        Ask::Run(id, params) => acts.push(Action::Run(id, params)),
        Ask::Open(key, file) => {
            if open(s, st, &key) {
                *viewed = file.map(|i| (key, i));
            }
        }
        Ask::Reply(key) => {
            if open(s, st, &key) {
                acts.push(Action::Run("mail.reply", json!({})));
            }
        }
        Ask::SaveFiles(files) => {
            let Some(dir) = services.pick_folder() else { return };
            let files: Vec<Value> = files.iter().map(|(k, i)| json!({"key": k.to_id(), "index": i})).collect();
            match s.run("files.save", &json!({"dir": dir.to_string_lossy(), "files": files})) {
                Ok(_) => {
                    st.chosen.clear();
                    s.notice(crate::sayf!("{} em {}" => "{} in {}", pages::count(files.len(), crate::say("ficheiro guardado"), crate::say("ficheiros guardados")), dir.display()), false);
                }
                Err(e) => s.notice(e.to_string(), true),
            }
        }
        Ask::Export(bills) => {
            let Some(path) = services.save_path(crate::say("pagamentos.xlsx")) else { return };
            match std::fs::write(&path, s.bills_workbook(&bills)) {
                Ok(()) => s.notice(crate::sayf!("Pagamentos guardados em {}" => "Payments saved to {}", path.display()), false),
                Err(e) => s.notice(crate::sayf!("Não foi possível guardar {}: {e}" => "{} couldn't be saved: {e}", path.display()), true),
            }
        }
        Ask::Leave(ids) => {
            let one = ids.len() == 1;
            let mut failed = 0;
            for id in &ids {
                match s.run("newsletter.cancel", &json!({ "id": id })) {
                    Ok(v) => {
                        if let Some(page) = v.get("page").and_then(Value::as_str) {
                            acts.push(Action::OpenUrl(page.to_string()));
                        }
                    }
                    Err(e) if one => return s.notice(e.to_string(), true),
                    Err(_) => failed += 1,
                }
            }
            let asked = pages::count(ids.len() - failed, crate::say("cancelamento pedido"), crate::say("cancelamentos pedidos"));
            s.notice(
                if failed == 0 { asked } else { crate::sayf!("{asked}; {failed} não foi possível" => "{asked}; {failed} couldn't be done") },
                false,
            );
        }
    }
}

/// The total of what's still to pay, by currency.
fn totals(bills: &[Bill]) -> String {
    let mut sums: Vec<(&'static str, i64)> = Vec::new();
    for (c, cur) in bills.iter().filter(|b| b.state == PaymentKind::ToPay).filter_map(|b| b.payment.amount) {
        match sums.iter_mut().find(|(x, _)| *x == cur) {
            Some((_, n)) => *n = n.saturating_add(c),
            None => sums.push((cur, c)),
        }
    }
    sums.iter().map(|(cur, c)| pages::money(*c, cur)).collect::<Vec<_>>().join(" + ")
}
