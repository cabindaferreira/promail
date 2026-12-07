//! Promail: the controls after the search box on the top bar, as modern mail apps keep them
//! there: the theme (light or dark in one click), how tightly the lists sit, help (keyboard
//! shortcuts, the guide, what's new), and the account (its picture, whether it's connected,
//! working offline, the other accounts). Its words are Portuguese, as the rest of Promail's own.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use mailcraft_engine::Session;
use serde_json::json;

use crate::backstage::Page;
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
    let tip = if dark { "Mudar para o tema claro" } else { "Mudar para o tema escuro" };
    let icon = if dark { crate::Icon::Sun } else { crate::Icon::Moon };
    let r = round_button(ui, tip, t, |p, r, ink| crate::icons::paint(p, crate::icons::centered(r, 17.0), icon, ink));
    if r.clicked() {
        acts.push(Action::SetDark(Some(!dark)));
    }
    r.context_menu(|ui| {
        ui.set_min_width(180.0);
        menu_title(ui, "TEMA");
        for (v, label) in [(None, "Igual ao sistema"), (Some(false), "Claro"), (Some(true), "Escuro")] {
            if choice(ui, chosen == v, label) {
                acts.push(Action::SetDark(v));
                ui.close();
            }
        }
    });
}

/// How tightly the message list and the folders sit.
pub fn density_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let r = round_button(ui, "Densidade: lista compacta ou confortável", t, |p, r, ink| {
        // Three rounded rows, the middle one shorter: a list.
        let c = r.center();
        let w = 1.8;
        for (dy, half) in [(-4.5, 6.5), (0.0, 4.5), (4.5, 6.5)] {
            let y = c.y + dy;
            p.line_segment([pos2(c.x - 6.5, y), pos2(c.x - 6.5 + 2.0 * half, y)], Stroke::new(w, ink));
            p.circle_filled(pos2(c.x - 6.5, y), w / 2.0, ink);
            p.circle_filled(pos2(c.x - 6.5 + 2.0 * half, y), w / 2.0, ink);
        }
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(230.0);
        menu_title(ui, "LISTA DE MENSAGENS");
        for (compact, label) in [(false, "Confortável (com pré-visualização)"), (true, "Compacta (mais mensagens)")] {
            if choice(ui, s.prefs.compact == compact, label) {
                acts.push(Action::Run("view.compact", json!({"on": compact})));
                ui.close();
            }
        }
        ui.separator();
        menu_title(ui, "PASTAS");
        use mailcraft_engine::FolderDensity as D;
        for (d, label) in [(D::Spacious, "Espaçosas"), (D::Medium, "Médias"), (D::Compact, "Compactas")] {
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
    let r = round_button(ui, "Ajuda e atalhos de teclado", t, |p, r, ink| {
        p.circle_stroke(r.center(), 7.5, Stroke::new(1.7, ink));
        p.text(r.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, "?", FontId::proportional(12.5), ink);
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(230.0);
        if ui.button("⌨  Atalhos de teclado").clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(shortcuts_id(), true));
            ui.close();
        }
        if ui.button("📖  Guia do Promail").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab("https://github.com/cabindaferreira/promail#readme"));
            ui.close();
        }
        if ui.button("🆕  Novidades e atualizações").clicked() {
            acts.push(Action::Backstage(Page::About));
            ui.close();
        }
        ui.separator();
        if ui.button("💬  Comunicar um problema").clicked() {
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
    egui::Window::new("Atalhos de teclado").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(
        ctx,
        |ui| {
            ui.set_min_width(420.0);
            for (group, keys) in SHORTCUTS {
                ui.add_space(6.0);
                ui.label(RichText::new(*group).strong().color(t.accent));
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
                        ui.label(RichText::new(*what).color(t.text));
                    });
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Pode mudar os atalhos no ficheiro keymap.json (Opções › Avançadas).").small().weak());
        },
    );
    if !open {
        ctx.data_mut(|d| d.remove_temp::<bool>(shortcuts_id()));
    }
}

/// The colour of how an account is: connected, on its way, waiting for its password, offline.
fn status_colour(s: &Session, status: &mailcraft_engine::model::SyncStatus, t: &Tokens) -> (Color32, &'static str) {
    use mailcraft_engine::model::SyncStatus as S;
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
        let d = c + vec2(rad * 0.72, rad * 0.72);
        p.circle_filled(d, rad * 0.36, ring);
        p.circle_filled(d, rad * 0.25, colour);
    }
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
    let tip = format!("{} · {}", first.config.email, worst.1);
    let on_red = t.on_bar == Color32::WHITE;
    let (fill, ink) = if on_red { (Color32::WHITE, t.accent) } else { (t.accent, t.on_accent) };
    let (r, resp) = ui.allocate_exact_size(vec2(34.0, 30.0), Sense::click());
    crate::widgets::named(ui, &resp, &tip, true, None);
    if resp.hovered() || resp.has_focus() {
        ui.painter().circle_filled(r.center(), 15.5, crate::widgets::bar_wash(t));
    }
    avatar(ui.painter(), r.center(), 12.0, &letters, fill, ink, Some((worst.0, t.bar)));
    let resp = resp.on_hover_text(&tip);
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(280.0);
        for (i, a) in s.accounts.iter().enumerate() {
            let (colour, said) = status_colour(s, &a.status, t);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                avatar(ui.painter(), r.center(), 16.0, &initials(&a.config.name, &a.config.email), t.accent, t.on_accent, Some((colour, ui.visuals().panel_fill)));
                ui.vertical(|ui| {
                    let name = if a.config.name.trim().is_empty() { a.config.email.as_str() } else { a.config.name.as_str() };
                    ui.label(RichText::new(name).strong().color(t.text));
                    ui.label(RichText::new(&a.config.email).small().color(t.dim));
                    ui.label(RichText::new(said).small().color(colour));
                });
            });
            if i + 1 < s.accounts.len() {
                ui.add_space(2.0);
            }
        }
        ui.separator();
        let offline = s.prefs.work_offline;
        if choice(ui, offline, "Trabalhar offline") {
            acts.push(Action::Run("mail.workOffline", json!({"on": !offline})));
            ui.close();
        }
        if ui.button("➕  Adicionar conta…").clicked() {
            acts.push(Action::Dialog(Dialog::add_account()));
            ui.close();
        }
        if ui.button("👤  Contas e informações").clicked() {
            acts.push(Action::Backstage(Page::Info));
            ui.close();
        }
        if ui.button("⚙  Opções").clicked() {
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
