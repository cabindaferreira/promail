//! Promail: the welcome screen (no account yet), as eM Client greets: when the classic Outlook is
//! on this computer, the first choice is to bring over what it has (its accounts, with their
//! servers and the passwords it kept, and its data files), the other to add an account anew.
//!
//! Its words are Portuguese, as the rest of Promail's own (see `promail.rs`).

use std::collections::BTreeMap;

use egui::{Margin, RichText, Sense, Stroke, Ui, vec2};
use promail_engine::model::outlook::{Account, Found, Kind};

use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::{Action, Dialog};

/// How long what Outlook has is kept before it's read again.
const KEEP: f64 = 20.0;

/// The screen's state, kept in egui's memory: the step, and what's ticked (by address or path).
#[derive(Clone, Debug, Default)]
struct State {
    importing: bool,
    ticked: BTreeMap<String, bool>,
}

fn state_id() -> egui::Id {
    egui::Id::unique("promail-welcome")
}

/// What Outlook has here, read through `read` at most every [`KEEP`] seconds.
pub fn outlook(ctx: &egui::Context, read: impl FnOnce() -> Found) -> Found {
    let id = egui::Id::unique("promail-outlook-accounts");
    let now = ctx.input(|i| i.time);
    let kept: Option<(f64, Found)> = ctx.data(|d| d.get_temp(id));
    if let Some((at, found)) = kept
        && now - at < KEEP
    {
        return found;
    }
    let found = read();
    ctx.data_mut(|d| d.insert_temp(id, (now, found.clone())));
    found
}

/// The welcome screen: `found`, what Outlook has on this computer.
pub fn welcome(ui: &mut Ui, t: &Tokens, found: &Found, acts: &mut Vec<Action>) {
    let files = crate::promail::found(ui.ctx());
    let mut st: State = ui.ctx().data(|d| d.get_temp(state_id())).unwrap_or_default();
    let outlook_here = found.installed || !found.accounts.is_empty() || !files.is_empty();
    egui::ScrollArea::vertical().id_salt("promail-welcome-scroll").show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.08).max(24.0));
            ui.set_max_width(620.0);
            if st.importing && outlook_here {
                import_step(ui, t, found, &files, &mut st, acts);
            } else {
                st.importing = false;
                first_step(ui, t, found, &files, outlook_here, &mut st, acts);
            }
        });
    });
    ui.ctx().data_mut(|d| d.insert_temp(state_id(), st));
}

fn header(ui: &mut Ui, t: &Tokens, title: &str, sub: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
    crate::promail_logo::paint(ui.ctx(), ui.painter(), r, t.accent);
    ui.add_space(14.0);
    ui.label(RichText::new(title).font(theme::semibold(crate::sizes::TITLE)).color(t.text));
    ui.add_space(4.0);
    ui.label(RichText::new(sub).color(t.dim));
    ui.add_space(22.0);
}

fn first_step(ui: &mut Ui, t: &Tokens, found: &Found, files: &[crate::promail::Found], outlook_here: bool, st: &mut State, acts: &mut Vec<Action>) {
    header(ui, t, crate::say("Bem-vindo ao Promail"), crate::say("Vamos pôr o seu correio a funcionar. Como quer começar?"));
    if outlook_here {
        let n = found.accounts.len();
        let mut what = Vec::new();
        if n > 0 {
            let names: Vec<&str> = found.accounts.iter().take(3).map(|a| a.email.as_str()).collect();
            let more = if n > 3 { crate::sayf!(" e mais {}" => " and {} more", n - 3) } else { String::new() };
            what.push(format!("{} {} ({}{more})", n, if n == 1 { crate::say("conta") } else { crate::say("contas") }, names.join(", ")));
        }
        if !files.is_empty() {
            what.push(format!(
                "{} {}",
                files.len(),
                if files.len() == 1 { crate::say("ficheiro de dados") } else { crate::say("ficheiros de dados") }
            ));
        }
        let text = if what.is_empty() {
            crate::say("O Microsoft Outlook está instalado neste computador. Traga as suas contas e o seu correio com um clique.").to_string()
        } else {
            crate::sayf!("Encontrámos o Microsoft Outlook neste computador: {}. Traga tudo com um clique." => "We found Microsoft Outlook on this computer: {}. Bring everything over in one click.", what.join(crate::say(" e ")))
        };
        if choice(ui, t, Icon::Inbox, crate::say("Importar do Microsoft Outlook"), &text, true).clicked() {
            st.importing = true;
            st.ticked.clear();
        }
        ui.add_space(10.0);
    }
    if choice(
        ui,
        t,
        Icon::Plus,
        crate::say("Adicionar uma conta"),
        crate::say("Gmail, Outlook.com, Yahoo ou o e-mail da sua empresa (IMAP, POP ou Microsoft 365)."),
        !outlook_here,
    )
    .clicked()
    {
        acts.push(Action::Dialog(Dialog::add_account()));
    }
    ui.add_space(14.0);
    if ui.link(RichText::new(crate::say("Abrir um ficheiro de dados do Outlook (.pst)…")).color(t.dim)).clicked() {
        acts.push(Action::OpenDataFile);
    }
}

/// A choice on the welcome screen: a card with its icon, title and words, the whole card a button
/// (`main`: the one suggested, in the accent colour).
fn choice(ui: &mut Ui, t: &Tokens, icon: Icon, title: &str, text: &str, main: bool) -> egui::Response {
    let w = ui.available_width();
    let frame = egui::Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(if main { 2.0 } else { 1.0 }, if main { t.accent } else { t.border }))
        .corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 4))
        .inner_margin(Margin::same(18));
    let inner = frame.show(ui, |ui| {
        ui.set_width(w - 40.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 24.0, if main { t.accent } else { t.accent_soft });
            icons::paint(ui.painter(), icons::centered(r, 24.0), icon, if main { t.on_accent } else { t.accent });
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(title).font(theme::semibold(crate::sizes::BODY + 3.0)).color(t.text));
                ui.add(egui::Label::new(RichText::new(text).color(t.dim)).wrap());
            });
        });
    });
    let resp = ui.interact(inner.response.rect, ui.scope_id().with(("promail-choice", title)), Sense::click());
    crate::widgets::named(ui, &resp, title, true, None);
    if resp.hovered() {
        ui.painter().rect_stroke(
            inner.response.rect,
            f32::from(crate::sizes::SURFACE_RADIUS + 4),
            Stroke::new(2.0, t.accent),
            egui::StrokeKind::Inside,
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Whether something is ticked, its default the first time it's shown.
fn ticked<'a>(st: &'a mut State, key: &str, default: bool) -> &'a mut bool {
    st.ticked.entry(key.to_string()).or_insert(default)
}

fn import_step(ui: &mut Ui, t: &Tokens, found: &Found, files: &[crate::promail::Found], st: &mut State, acts: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        if ui.button(crate::say("‹ Voltar")).clicked() {
            st.importing = false;
        }
    });
    header(
        ui,
        t,
        crate::say("Importar do Microsoft Outlook"),
        crate::say("Escolha o que trazer. O Outlook não é alterado e pode continuar a usá-lo."),
    );
    // POP keeps the mail on this computer: its data files are the history, ticked for it.
    let pop = found.accounts.iter().any(|a| a.kind == Kind::Pop);
    let files_default = pop || found.accounts.is_empty();
    let card = |ui: &mut Ui, title: &str, add: &mut dyn FnMut(&mut Ui)| {
        egui::Frame::new()
            .fill(t.surface)
            .stroke(Stroke::new(1.0, t.border))
            .corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 4))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(title).font(theme::semibold(crate::sizes::BODY + 1.0)).color(t.text));
                ui.add_space(8.0);
                add(ui);
            });
        ui.add_space(12.0);
    };
    if !found.accounts.is_empty() {
        card(ui, crate::say("Contas"), &mut |ui| {
            for a in &found.accounts {
                let on = ticked(st, &a.email, true);
                account_row(ui, t, a, on);
            }
        });
    }
    if !files.is_empty() {
        card(ui, crate::say("Ficheiros de dados do Outlook (.pst)"), &mut |ui| {
            for f in files.iter().take(8) {
                let on = ticked(st, &f.path, files_default);
                ui.horizontal(|ui| {
                    ui.checkbox(on, "");
                    ui.label(RichText::new(&f.name).color(t.text).strong());
                    ui.label(RichText::new(crate::promail::size(f.bytes)).color(t.faint));
                });
            }
            ui.add_space(4.0);
            let note = if found.accounts.is_empty() {
                crate::say("O correio guardado nestes ficheiros é copiado para o Promail.")
            } else {
                crate::say(
                    "As contas IMAP e Microsoft 365 trazem o correio do servidor. Importe os ficheiros só para o correio antigo guardado neste computador.",
                )
            };
            ui.add(egui::Label::new(RichText::new(note).color(t.faint).size(crate::sizes::CAPTION)).wrap());
        });
    }
    if found.accounts.is_empty() && files.is_empty() {
        ui.label(RichText::new(crate::say("Não encontrámos contas nem ficheiros do Outlook para importar. Adicione a conta à mão.")).color(t.dim));
        ui.add_space(12.0);
    }
    let accounts: Vec<&Account> = found.accounts.iter().filter(|a| st.ticked.get(&a.email).copied().unwrap_or(true)).collect();
    let picked_files: Vec<&crate::promail::Found> =
        files.iter().take(8).filter(|f| st.ticked.get(&f.path).copied().unwrap_or(files_default)).collect();
    let n = accounts.len() + picked_files.len();
    ui.horizontal(|ui| {
        let label = if n == 0 { crate::say("Importar").to_string() } else { crate::sayf!("Importar ({n})" => "Import ({n})") };
        let button = egui::Button::new(RichText::new(label).color(t.on_accent).strong()).fill(t.accent).min_size(vec2(160.0, 36.0));
        if ui.add_enabled(n > 0, button).clicked() {
            for a in &accounts {
                acts.push(Action::Submit("account.add", a.add_params()));
            }
            for f in &picked_files {
                acts.push(Action::OpenDataFileAt(f.path.clone()));
            }
            st.importing = false;
        }
        ui.add_space(8.0);
        if ui.button(crate::say("Adicionar outra conta")).clicked() {
            acts.push(Action::Dialog(Dialog::add_account()));
        }
    });
}

fn account_row(ui: &mut Ui, t: &Tokens, a: &Account, on: &mut bool) {
    ui.horizontal(|ui| {
        ui.checkbox(on, "");
        let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
        let who = promail_engine::model::EmailAddress::new(a.name.clone(), a.email.clone());
        crate::widgets::avatar(ui, r.center(), 17.0, &who.initials(), theme::avatar_color(&a.email, t.dark));
        ui.vertical(|ui| {
            ui.label(RichText::new(&a.email).color(t.text).strong());
            let how = a.how();
            let pass = match (a.kind, a.password.is_some()) {
                (Kind::Microsoft, _) => crate::say("entra com a conta Microsoft"),
                (_, true) => crate::say("palavra-passe incluída"),
                (_, false) => crate::say("pede a palavra-passe ao ligar"),
            };
            ui.label(RichText::new(format!("{how} · {pass}")).color(if a.password.is_some() { t.ok } else { t.faint }).size(crate::sizes::CAPTION));
        });
    });
    ui.add_space(4.0);
}
