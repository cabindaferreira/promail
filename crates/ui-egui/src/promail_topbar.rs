//! Promail: the controls after the search box on the top bar, as modern mail apps keep them
//! there: the theme (light or dark in one click), how tightly the lists sit, help (keyboard
//! shortcuts, the guide, what's new), and the account (its picture, whether it's connected,
//! working offline, the other accounts). Its words are Portuguese, as the rest of Promail's own.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use promail_engine::Session;
use serde_json::json;

use crate::Icon;
use crate::backstage::Page;
use crate::promail_style::item;
use crate::theme::Tokens;
use crate::{Action, Dialog};

/// One of the bar's round buttons: 32 wide, a soft round wash under the pointer.
fn round_button(ui: &mut Ui, tip: &str, t: &Tokens, paint: impl FnOnce(&Painter, Rect, Color32)) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 30.0), Sense::click());
    crate::widgets::named(ui, &resp, tip, true, None);
    if resp.hovered() || resp.has_focus() {
        ui.painter().circle_filled(r.center(), 14.0, crate::widgets::bar_wash(t));
    }
    paint(ui.painter(), r, t.on_bar);
    resp.on_hover_text(tip)
}

/// A menu's heading: small, grey, with room above it.
fn menu_title(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).small().strong().weak());
}

/// A choice in a menu with a tick when it's the one in use.
fn choice(ui: &mut Ui, on: bool, label: &str) -> bool {
    let text = if on { format!("✓  {label}") } else { format!("     {label}") };
    ui.add(egui::Button::new(text).frame(false).min_size(vec2(ui.available_width(), 24.0))).clicked()
}

/// Sun or moon: the theme the other way in one click (the system's, light and dark in its menu
/// with a right click, as View › Theme has them).
pub fn theme_button(ui: &mut Ui, chosen: Option<bool>, t: &Tokens, acts: &mut Vec<Action>) {
    let dark = t.dark;
    let tip = if dark { crate::say("Mudar para o tema claro") } else { crate::say("Mudar para o tema escuro") };
    let icon = if dark { Icon::Sun } else { Icon::Moon };
    let r = round_button(ui, tip, t, |p, r, ink| crate::icons::paint(p, crate::icons::centered(r, 17.0), icon, ink));
    if r.clicked() {
        acts.push(Action::SetDark(Some(!dark)));
    }
    r.context_menu(|ui| {
        ui.set_min_width(180.0);
        menu_title(ui, "TEMA");
        for (v, label) in [(None, crate::say("Igual ao sistema")), (Some(false), crate::say("Claro")), (Some(true), crate::say("Escuro"))] {
            if choice(ui, chosen == v, label) {
                acts.push(Action::SetDark(v));
                ui.close();
            }
        }
    });
}

/// Notes, beside the theme: shown with a click, and Mail again with another (washed while
/// they're the ones shown).
pub fn notes_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let on = s.module == promail_engine::Module::Notes;
    let tip = if on { crate::say("Voltar ao correio") } else { tl!("Notes") };
    let r = round_button(ui, tip, t, |p, r, ink| {
        if on {
            p.circle_filled(r.center(), 14.0, crate::widgets::bar_wash(t));
        }
        crate::icons::paint(p, crate::icons::centered(r, 17.0), Icon::Note, ink);
    });
    if r.clicked() {
        acts.push(Action::Run("view.module", json!({"name": if on { "mail" } else { "notes" }})));
    }
}

/// How tightly the message list and the folders sit.
pub fn density_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let r = round_button(ui, crate::say("Densidade: lista compacta ou confortável"), t, |p, r, ink| {
        crate::icons::paint(p, crate::icons::centered(r, 17.0), Icon::Density, ink);
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(230.0);
        menu_title(ui, crate::say("LISTA DE MENSAGENS"));
        for (compact, label) in [(false, crate::say("Confortável (com pré-visualização)")), (true, crate::say("Compacta (mais mensagens)"))] {
            if choice(ui, s.prefs.compact == compact, label) {
                acts.push(Action::Run("view.compact", json!({"on": compact})));
                ui.close();
            }
        }
        ui.separator();
        menu_title(ui, crate::say("PASTAS"));
        use promail_engine::FolderDensity as D;
        for (d, label) in [(D::Spacious, crate::say("Espaçosas")), (D::Medium, crate::say("Médias")), (D::Compact, crate::say("Compactas"))] {
            if choice(ui, s.prefs.folder_density == d, label) {
                acts.push(Action::Run("view.folderDensity", json!({"value": d.code()})));
                ui.close();
            }
        }
    });
}

fn shortcuts_id() -> egui::Id {
    egui::Id::unique("promail-shortcuts-open")
}

/// "?": the keyboard shortcuts, the guide, what's new, telling of a problem.
pub fn help_button(ui: &mut Ui, t: &Tokens, acts: &mut Vec<Action>) {
    let r = round_button(ui, crate::say("Ajuda e atalhos de teclado"), t, |p, r, ink| {
        crate::icons::paint(p, crate::icons::centered(r, 18.0), Icon::Help, ink);
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(230.0);
        if item(ui, t, Icon::Compact, crate::say("Atalhos de teclado"), "").clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(shortcuts_id(), true));
            ui.close();
        }
        if item(ui, t, Icon::Help, crate::say("Guia do Promail"), "").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/cabindaferreira/promail#readme"));
            ui.close();
        }
        if item(ui, t, Icon::Update, crate::say("Novidades e atualizações"), "").clicked() {
            acts.push(Action::Backstage(Page::About));
            ui.close();
        }
        ui.separator();
        if item(ui, t, Icon::Activity, tl!("Send diagnostics…"), "").clicked() {
            acts.push(Action::SendDiagnostics);
            ui.close();
        }
        if item(ui, t, Icon::Chat, crate::say("Comunicar um problema"), "").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/cabindaferreira/promail/issues/new"));
            ui.close();
        }
    });
}

/// The keys most used, by what they do. Each pair is the key (Windows' names) and what it does.
const SHORTCUTS: &[(&str, &[(&str, &str)])] = &[
    (
        "Mensagens",
        &[
            ("Ctrl+N", "Novo e-mail"),
            ("Ctrl+R", "Responder"),
            ("Ctrl+Shift+R", "Responder a todos"),
            ("Ctrl+F", "Reencaminhar"),
            ("Ctrl+Enter", "Enviar (ao escrever)"),
            ("Delete", "Eliminar"),
            ("Ctrl+Q / Ctrl+U", "Marcar como lida / não lida"),
            ("Insert", "Sinalizar"),
        ],
    ),
    (
        "Navegar",
        &[
            ("Ctrl+E", "Pesquisar"),
            ("Ctrl+1 … Ctrl+5", "Correio, Calendário, Contactos, Tarefas, Notas"),
            ("F6", "Passar ao painel seguinte"),
            ("Alt", "Mostrar as letras de acesso dos botões"),
        ],
    ),
    (
        "Geral",
        &[
            ("F9", "Enviar e receber tudo"),
            ("Ctrl+Z", "Anular a última ação"),
            ("Ctrl+Shift+I", "Assistente Promail"),
            ("Ctrl+,", "Definições"),
            ("Ctrl+F1", "Mostrar ou ocultar os botões"),
        ],
    ),
];

/// The shortcuts' window, while it's open.
pub fn shortcuts_window(ctx: &egui::Context, t: &Tokens) {
    let mut open = ctx.data(|d| d.get_temp::<bool>(shortcuts_id())).unwrap_or(false);
    if !open {
        return;
    }
    egui::Window::new(crate::say("Atalhos de teclado"))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            for (group, keys) in SHORTCUTS {
                ui.add_space(6.0);
                ui.label(RichText::new(crate::say(group)).strong().color(t.accent));
                for (key, what) in *keys {
                    ui.horizontal(|ui| {
                        // The keys in a column of their own, 150 wide.
                        ui.allocate_ui_with_layout(vec2(150.0, 22.0), crate::bidi::row_from_start(egui::Align::Center), |ui| {
                            ui.set_min_width(150.0);
                            egui::Frame::new()
                                .fill(t.chrome)
                                .stroke(Stroke::new(1.0, t.border))
                                .corner_radius(6)
                                .inner_margin(egui::Margin::symmetric(7, 2))
                                .show(ui, |ui| ui.label(RichText::new(*key).monospace().color(t.text)));
                        });
                        ui.label(RichText::new(crate::say(what)).color(t.text));
                    });
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new(crate::say("Pode mudar os atalhos no ficheiro keymap.json, na pasta de dados do Promail.")).small().weak());
        });
    if !open {
        ctx.data_mut(|d| d.remove_temp::<bool>(shortcuts_id()));
    }
}

/// The colour of how an account is: connected, on its way, waiting for its password, offline.
fn status_colour(s: &Session, status: &promail_engine::model::SyncStatus, t: &Tokens) -> (Color32, &'static str) {
    use promail_engine::model::SyncStatus as S;
    if s.prefs.work_offline {
        return (Color32::from_rgb(150, 150, 158), "A trabalhar offline");
    }
    match status {
        S::Online { .. } => (Color32::from_rgb(46, 160, 67), "Ligado e atualizado"),
        S::Connecting | S::Syncing { .. } => (Color32::from_rgb(232, 160, 32), "A sincronizar…"),
        S::NeedsPassword { .. } => (t.danger, "Precisa da palavra-passe"),
        S::Offline => (Color32::from_rgb(150, 150, 158), "Sem ligação"),
        #[allow(unreachable_patterns)]
        _ => (t.warn, "Com problemas"),
    }
}

/// Up to two letters of a name (or of the address before the @).
pub fn initials(name: &str, email: &str) -> String {
    let source = if name.trim().is_empty() { email.split('@').next().unwrap_or("") } else { name };
    let words: Vec<&str> = source.split(|c: char| c.is_whitespace() || c == '.' || c == '_' || c == '-').filter(|w| !w.is_empty()).collect();
    let mut out = String::new();
    match words.as_slice() {
        [] => out.push('?'),
        [one] => out.extend(one.chars().take(2)),
        [first, .., last] => {
            out.extend(first.chars().take(1));
            out.extend(last.chars().take(1));
        }
    }
    out.to_uppercase()
}

/// A round picture with the initials and, at its corner, how the account is.
fn avatar(p: &Painter, c: Pos2, rad: f32, letters: &str, fill: Color32, ink: Color32, dot: Option<(Color32, Color32)>) {
    p.circle_filled(c, rad, fill);
    p.text(c + vec2(0.0, 0.5), Align2::CENTER_CENTER, letters, FontId::proportional(rad * 0.78), ink);
    if let Some((colour, ring)) = dot {
        status_dot(p, c, rad, colour, ring);
    }
}

/// How the account is, a dot at the corner of its picture (`rad` across from `c`).
fn status_dot(p: &Painter, c: Pos2, rad: f32, colour: Color32, ring: Color32) {
    let d = c + vec2(rad * 0.72, rad * 0.72);
    p.circle_filled(d, rad * 0.36, ring);
    p.circle_filled(d, rad * 0.25, colour);
}

/// The account's picture at the bar's end, and its menu: the accounts and how each is, working
/// offline, adding one, the accounts' page and Options.
pub fn account_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let Some(first) = s.accounts.first() else { return };
    let letters = initials(&first.config.name, &first.config.email);
    // The worst of the accounts' states is the one shown.
    let worst = s
        .accounts
        .iter()
        .map(|a| status_colour(s, &a.status, t))
        .max_by_key(|(_, said)| match *said {
            "Precisa da palavra-passe" => 4,
            "Sem ligação" | "Com problemas" => 3,
            "A sincronizar…" => 2,
            "A trabalhar offline" => 1,
            _ => 0,
        })
        .unwrap_or((t.ok, ""));
    let tip = format!("{} · {}", first.config.email, crate::say(worst.1));
    let on_red = t.on_bar == Color32::WHITE;
    let (fill, ink) = if on_red { (Color32::WHITE, t.accent) } else { (t.accent, t.on_accent) };
    let (r, resp) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
    crate::widgets::named(ui, &resp, &tip, true, None);
    if resp.hovered() || resp.has_focus() {
        ui.painter().circle_filled(r.center(), 15.5, crate::widgets::bar_wash(t));
    }
    // Promail: the account's own picture where it has one (chosen, or its address's photo).
    if matches!(crate::promail_avatar::account_avatar_source(s, &first.config), crate::promail_avatar::AccountAvatar::Initials { .. }) {
        avatar(ui.painter(), r.center(), 12.0, &letters, fill, ink, Some((worst.0, t.bar)));
    } else {
        ui.painter().circle_filled(r.center(), 13.0, fill);
        crate::promail_avatar::paint_account_avatar(ui, s, &first.config, r.center(), 12.0);
        status_dot(ui.painter(), r.center(), 12.0, worst.0, t.bar);
    }
    let resp = resp.on_hover_text(&tip);
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(280.0);
        for (i, a) in s.accounts.iter().enumerate() {
            let (colour, said) = status_colour(s, &a.status, t);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                crate::promail_avatar::paint_account_avatar(ui, s, &a.config, r.center(), 16.0);
                status_dot(ui.painter(), r.center(), 16.0, colour, ui.visuals().panel_fill);
                ui.vertical(|ui| {
                    let name = if a.config.name.trim().is_empty() { a.config.email.as_str() } else { a.config.name.as_str() };
                    ui.label(RichText::new(name).strong().color(t.text));
                    ui.label(RichText::new(&a.config.email).small().color(t.dim));
                    ui.label(RichText::new(crate::say(said)).small().color(colour));
                });
            });
            if i + 1 < s.accounts.len() {
                ui.add_space(2.0);
            }
        }
        ui.separator();
        let offline = s.prefs.work_offline;
        if choice(ui, offline, crate::say("Trabalhar offline")) {
            acts.push(Action::Run("mail.workOffline", json!({"on": !offline})));
            ui.close();
        }
        if item(ui, t, Icon::Plus, crate::say("Adicionar conta…"), "").clicked() {
            acts.push(Action::Dialog(Dialog::add_account()));
            ui.close();
        }
        if item(ui, t, Icon::Account, crate::say("Contas"), "").clicked() {
            acts.push(Action::Backstage(Page::Info));
            ui.close();
        }
        if item(ui, t, Icon::Gear, crate::say("Definições"), "Ctrl+,").clicked() {
            acts.push(Action::Backstage(Page::Options));
            ui.close();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::initials;

    #[test]
    fn initials_from_a_name_or_an_address() {
        assert_eq!(initials("João C. Ferreira", ""), "JF");
        assert_eq!(initials("Riley", ""), "RI");
        assert_eq!(initials("", "comercial.luanda@procenter.co.ao"), "CL");
        assert_eq!(initials("", ""), "?");
    }
}

/// A count on a button's corner (new mail, reminders due): white on the accent, or the accent on
/// white on Promail's red bar.
fn badge(p: &Painter, r: Rect, n: usize, t: &Tokens) {
    if n == 0 {
        return;
    }
    let text = if n > 99 { "99+".to_string() } else { n.to_string() };
    let on_red = t.on_bar == Color32::WHITE;
    let (fill, ink) = if on_red { (Color32::WHITE, t.accent) } else { (t.accent, t.on_accent) };
    let font = FontId::proportional(9.5);
    let w = (text.chars().count() as f32 * 5.6 + 6.0).max(14.0);
    let at = Rect::from_center_size(pos2(r.center().x + 8.0, r.center().y - 7.0), vec2(w, 14.0));
    p.rect_filled(at, 7.0, fill);
    p.text(at.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, text, font, ink);
}

/// What New says: in a narrow window "Novo" alone.
fn new_label(s: &Session, short: bool) -> &'static str {
    match (short, matches!(s.module, promail_engine::Module::Calendar)) {
        (true, _) => crate::say("Novo"),
        (false, true) => crate::say("Novo evento"),
        (false, false) => crate::say("Novo e-mail"),
    }
}

/// How wide [`new_button`] is.
pub fn new_button_width(ui: &Ui, s: &Session, short: bool) -> f32 {
    ui.painter().layout_no_wrap(new_label(s, short).to_string(), FontId::proportional(13.0), Color32::BLACK).size().x + 16.0 + 26.0
}

/// "+ Novo" after the logo: a new message from anywhere (an event in the Calendar).
pub fn new_button(ui: &mut Ui, s: &Session, t: &Tokens, short: bool, acts: &mut Vec<Action>) {
    let calendar = matches!(s.module, promail_engine::Module::Calendar);
    let label = new_label(s, short);
    let tip = if calendar { crate::say("Novo evento (Ctrl+N)") } else { crate::say("Novo e-mail (Ctrl+N)") };
    let on_red = t.on_bar == Color32::WHITE;
    let (fill, ink) = if on_red { (Color32::WHITE, t.accent) } else { (t.accent, t.on_accent) };
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, ink);
    let size = vec2(galley.size().x + 16.0 + 26.0, 28.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    crate::widgets::named(ui, &resp, tip, true, None);
    let fill = if resp.hovered() { fill.gamma_multiply(0.9) } else { fill };
    let p = ui.painter();
    p.rect_filled(r, crate::promail_style::RADIUS, fill);
    let icon = Rect::from_center_size(pos2(r.min.x + 17.0, r.center().y), vec2(15.0, 15.0));
    crate::icons::paint(p, icon, if calendar { Icon::Calendar } else { Icon::NewMail }, ink);
    p.galley(pos2(r.min.x + 30.0, r.center().y - galley.size().y / 2.0), galley, ink);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.on_hover_text(tip).clicked() {
        if calendar {
            acts.push(Action::Dialog(crate::Dialog::new_event(s, None)));
        } else {
            acts.push(Action::Run("mail.new", json!({})));
        }
    }
}

/// The bell: the reminders due and the mail not read yet in the inboxes.
pub fn notifications_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let due = s.due_reminders(s.clock.now);
    let unread = s.inbox_unread() as usize;
    let chats = s.chat_unread() as usize;
    let tip = crate::sayf!("Notificações: {} lembrete(s), {} por ler" => "Notifications: {} reminder(s), {} unread", due.len(), unread + chats);
    let r = round_button(ui, &tip, t, |p, r, ink| {
        crate::icons::paint(p, crate::icons::centered(r, 17.0), Icon::Bell, ink);
        if s.notifications_quiet() {
            // "Não incomodar" or quiet hours: a line through the bell.
            let c = r.center();
            p.line_segment([pos2(c.x - 8.0, c.y - 8.0), pos2(c.x + 8.0, c.y + 8.0)], egui::Stroke::new(1.6, ink));
        }
        badge(p, r, due.len() + unread.min(99) + chats.min(99), t);
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_width(320.0);
        menu_title(ui, crate::say("NOTIFICAÇÕES"));
        let inbox = s.accounts.iter().find_map(|a| a.folder(promail_engine::model::FolderRole::Inbox).map(|f| (a.config.id.clone(), f.path.clone())));
        let mail = if unread == 0 {
            crate::say("Nenhuma mensagem por ler").to_string()
        } else if unread == 1 {
            crate::say("1 mensagem por ler").to_string()
        } else {
            crate::sayf!("{unread} mensagens por ler" => "{unread} unread messages")
        };
        if item(ui, t, Icon::Unread, &mail, "").clicked() {
            if let Some((account, folder)) = inbox {
                acts.push(Action::Run("view.module", json!({"value": "mail"})));
                acts.push(Action::Run("folder.open", json!({"account": account, "folder": folder})));
            }
            ui.close();
        }
        crate::promail_notify::bell_mail(ui, s, t, acts);
        crate::promail_chat::bell_line(ui, s, acts);
        ui.separator();
        menu_title(ui, crate::say("LEMBRETES"));
        if due.is_empty() {
            ui.label(RichText::new(crate::say("Sem lembretes de momento")).weak());
        }
        for d in due.iter().take(8) {
            let when = if d.all_day { crate::say("Todo o dia").to_string() } else { crate::panes::calendar::hm(d.start, s) };
            let what = if d.summary.trim().is_empty() { crate::say("(sem título)") } else { d.summary.trim() };
            if item(ui, t, if d.task { Icon::Task } else { Icon::Bell }, &format!("{when} · {what}"), "").clicked() {
                if let Some(dlg) = crate::Dialog::open_item(s, &d.uid, d.occurrence) {
                    acts.push(Action::Dialog(dlg));
                }
                ui.close();
            }
        }
        ui.separator();
        crate::promail_notify::pause_menu(ui, s, t, acts);
        if item(ui, t, Icon::Gear, crate::say("Definições de notificações"), "").clicked() {
            acts.push(Action::NotificationSettings);
            ui.close();
        }
    });
}

/// The calendar: what's on today, the next events first; opening the Calendar.
pub fn agenda_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let today = promail_engine::model::dates::today(&s.clock);
    let now = s.clock.now;
    let items: Vec<promail_engine::AgendaItem> = s
        .todo_appointments(s.local_midnight(today), s.local_midnight(today + 1))
        .into_iter()
        .filter(|it| !it.task && !it.busy_only && it.status != "CANCELLED")
        .collect();
    let left = items.iter().filter(|it| it.end > now).count();
    let tip = if left == 0 {
        crate::say("Agenda de hoje: nada mais hoje").to_string()
    } else {
        crate::sayf!("Agenda de hoje: {left} evento(s)" => "Today's calendar: {left} event(s)")
    };
    let r = round_button(ui, &tip, t, |p, r, ink| {
        crate::icons::paint(p, crate::icons::centered(r, 17.0), Icon::Calendar, ink);
        badge(p, r, left, t);
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(280.0);
        menu_title(ui, crate::say("HOJE"));
        if items.is_empty() {
            ui.label(RichText::new(crate::say("Nada marcado para hoje")).weak());
        }
        for it in items.iter().take(10) {
            let when = if it.all_day { crate::say("Todo o dia").to_string() } else { crate::panes::calendar::hm(it.start, s) };
            let what = if it.summary.trim().is_empty() { crate::say("(sem título)") } else { it.summary.trim() };
            let past = it.end <= now;
            let mut text = RichText::new(format!("{when}   {what}"));
            if past {
                text = text.weak();
            }
            if ui.add(egui::Button::new(text).frame(false).min_size(vec2(ui.available_width(), 24.0))).clicked() {
                if let Some(dlg) = crate::Dialog::open_item(s, &it.uid, it.occurrence) {
                    acts.push(Action::Dialog(dlg));
                }
                ui.close();
            }
        }
        ui.separator();
        if item(ui, t, Icon::Calendar, crate::say("Abrir o calendário"), "").clicked() {
            acts.push(Action::Run("view.module", json!({"value": "calendar"})));
            ui.close();
        }
        if item(ui, t, Icon::Plus, crate::say("Novo evento"), "").clicked() {
            acts.push(Action::Dialog(crate::Dialog::new_event(s, None)));
            ui.close();
        }
    });
}

/// The gear: the settings changed most (the reading pane, the language, the signature), and
/// all of Settings.
pub fn quick_settings_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let r = round_button(ui, crate::say("Definições rápidas"), t, |p, r, ink| {
        crate::icons::paint(p, crate::icons::centered(r, 17.0), Icon::Gear, ink)
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(250.0);
        menu_title(ui, crate::say("ASPETO"));
        let classic = s.prefs.classic_layout;
        for (on, label) in [(false, crate::say("Moderno")), (true, crate::say("Clássico (estilo Outlook)"))] {
            if choice(ui, classic == on, label) && classic != on {
                acts.push(Action::Run("view.classicLayout", json!({"on": on})));
                ui.close();
            }
        }
        ui.separator();
        menu_title(ui, crate::say("PAINEL DE LEITURA"));
        use promail_engine::ReadingPane as P;
        for (v, code, label) in
            [(P::Right, "right", crate::say("À direita")), (P::Bottom, "bottom", crate::say("Em baixo")), (P::Off, "off", crate::say("Desligado"))]
        {
            if choice(ui, s.prefs.reading_pane == v, label) {
                acts.push(Action::Run("view.readingPane", json!({"value": code})));
                ui.close();
            }
        }
        ui.separator();
        menu_title(ui, crate::say("IDIOMA"));
        let locked = s.org.language.as_ref().is_some_and(|g| g.locked);
        let current = crate::i18n::current().code();
        ui.add_enabled_ui(!locked, |ui| {
            for code in ["pt-pt", "en"] {
                if let Some(l) = crate::i18n::Lang::from_code(code)
                    && choice(ui, current == l.code(), l.name())
                {
                    acts.push(Action::SetLanguage(l.code().into()));
                    ui.close();
                }
            }
        });
        ui.separator();
        if let Some(a) = s.accounts.first()
            && item(ui, t, Icon::Signature, crate::say("Assinatura de e-mail…"), "").clicked()
        {
            acts.push(Action::EditSignature { account: a.config.id.clone(), insert: false });
            ui.close();
        }
        if item(ui, t, Icon::Gear, crate::say("Todas as definições…"), "Ctrl+,").clicked() {
            acts.push(Action::Backstage(Page::Options));
            ui.close();
        }
    });
}

/// The classic bar's way back to the modern look (the modern one has it under the gear and ☰).
pub fn layout_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let classic = s.prefs.classic_layout;
    let tip = if classic { tl!("Use the modern look") } else { tl!("Use the classic look") };
    if crate::widgets::bar_icon_button(ui, Icon::Layout, tip, t).clicked() {
        acts.push(Action::Run("view.classicLayout", json!({"on": !classic})));
    }
}
