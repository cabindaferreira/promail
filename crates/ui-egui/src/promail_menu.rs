//! Promail: the menu behind ☰ at the start of the top bar (as eM Client's), and the toolbar's AI
//! button, always in sight. Its words are Portuguese, as the rest of Promail's own.

use egui::{Sense, Ui, vec2};
use promail_engine::Session;
use serde_json::json;

use crate::Icon;
use crate::backstage::Page;
use crate::promail_style::item;
use crate::theme::Tokens;
use crate::{Action, Dialog};

fn ai_settings_id() -> egui::Id {
    egui::Id::unique("promail-open-ai-settings")
}

/// Whether Settings was opened to show the AI's settings (taken once, by the settings page).
pub fn take_ai_settings(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(ai_settings_id())).unwrap_or(false)
}

pub(crate) fn open_ai_settings(ctx: &egui::Context, acts: &mut Vec<Action>) {
    ctx.data_mut(|d| d.insert_temp(ai_settings_id(), true));
    acts.push(Action::Backstage(Page::Options));
}

/// An icon button drawn on the top bar or the toolbar, `ink` its icon's colour.
fn icon_button(
    ui: &mut Ui,
    tip: &str,
    ink: egui::Color32,
    wash: egui::Color32,
    paint: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 30.0), Sense::click());
    crate::widgets::named(ui, &resp, tip, true, None);
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r.shrink(1.0), f32::from(crate::sizes::CONTROL_RADIUS), wash);
    }
    paint(ui.painter(), r, ink);
    resp.on_hover_text(tip)
}

/// ☰ and its menu: new items, the accounts, Settings, the AI, About, and closing Promail.
pub fn hamburger(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let ink = t.on_bar;
    let r = icon_button(ui, "Menu", ink, crate::widgets::bar_wash(t), |p, r, ink| {
        crate::icons::paint(p, crate::icons::centered(r, 18.0), Icon::Menu, ink);
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(240.0);
        if item(ui, t, Icon::NewMail, crate::say("Novo e-mail"), "Ctrl+N").clicked() {
            acts.push(Action::Run("mail.new", json!({})));
            ui.close();
        }
        if item(ui, t, Icon::Calendar, crate::say("Novo evento"), "").clicked() {
            acts.push(Action::Dialog(Dialog::new_event(s, None)));
            ui.close();
        }
        if item(ui, t, Icon::PersonAdd, crate::say("Novo contacto"), "").clicked() {
            acts.push(Action::Dialog(Dialog::new_contact()));
            ui.close();
        }
        ui.separator();
        if item(ui, t, Icon::Account, crate::say("Contas"), "").clicked() {
            acts.push(Action::Backstage(Page::Info));
            ui.close();
        }
        if item(ui, t, Icon::Plus, crate::say("Adicionar conta…"), "").clicked() {
            acts.push(Action::Dialog(Dialog::add_account()));
            ui.close();
        }
        if item(ui, t, Icon::Database, crate::say("Importar e exportar (.pst)"), "").clicked() {
            acts.push(Action::Backstage(Page::Open));
            ui.close();
        }
        if item(ui, t, Icon::Sync, crate::say("Enviar e receber tudo"), "F9").clicked() {
            acts.push(Action::Run("mail.sync", json!({})));
            ui.close();
        }
        ui.separator();
        ui.menu_button(crate::say("Inteligência artificial"), |ui| ai_items(ui, s, t, acts));
        if item(ui, t, Icon::Gear, crate::say("Definições"), "Ctrl+,").clicked() {
            acts.push(Action::Backstage(Page::Options));
            ui.close();
        }
        let classic = s.prefs.classic_layout;
        if item(ui, t, Icon::Layout, if classic { crate::say("Aspeto moderno") } else { crate::say("Aspeto clássico") }, "").clicked() {
            acts.push(Action::Run("view.classicLayout", json!({"on": !classic})));
            ui.close();
        }
        ui.separator();
        if item(ui, t, Icon::Update, crate::say("Acerca do Promail e atualizações"), "").clicked() {
            acts.push(Action::Backstage(Page::About));
            ui.close();
        }
        if item(ui, t, Icon::Close, crate::say("Sair"), "").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            ui.close();
        }
    });
}

/// ✨ at the top bar's end: the Promail Assistant (the AI's settings, while it isn't set up).
pub fn assistant_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let on = s.prefs.ai.enabled && s.prefs.ai_key;
    let tip = if on { crate::say("Assistente Promail (Ctrl+Shift+I)") } else { crate::say("Assistente Promail: configurar a IA") };
    let r = icon_button(ui, tip, t.on_bar, crate::widgets::bar_wash(t), |p, r, ink| {
        crate::icons::paint(p, crate::icons::centered(r, 18.0), Icon::Sparkles, ink);
    });
    if r.clicked() {
        if on {
            crate::promail_ia::open(ui.ctx(), crate::promail_ia::Window::Assistant);
        } else {
            open_ai_settings(ui.ctx(), acts);
        }
    }
}

/// The AI's items: asking, the mail merge and its settings (the first two set up first, when
/// the AI is off).
fn ai_items(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let on = s.prefs.ai.enabled;
    if item(ui, t, Icon::Sparkles, crate::say("Assistente"), "Ctrl+Shift+I").clicked() {
        if on {
            crate::promail_ia::open(ui.ctx(), crate::promail_ia::Window::Assistant);
        } else {
            open_ai_settings(ui.ctx(), acts);
        }
        ui.close();
    }
    if item(ui, t, Icon::Help, crate::say("Perguntar à IA"), "").clicked() {
        if on {
            crate::promail_ia::open(ui.ctx(), crate::promail_ia::Window::Ask);
        } else {
            open_ai_settings(ui.ctx(), acts);
        }
        ui.close();
    }
    if item(ui, t, Icon::Send, crate::say("Envio em massa…"), "").clicked() {
        if on {
            crate::promail_ia::open(ui.ctx(), crate::promail_ia::Window::Merge);
        } else {
            open_ai_settings(ui.ctx(), acts);
        }
        ui.close();
    }
    ui.separator();
    if item(ui, t, Icon::Gear, if on { crate::say("Definições da IA") } else { crate::say("Ativar a IA (colar a chave)…") }, "").clicked() {
        open_ai_settings(ui.ctx(), acts);
        ui.close();
    }
    if !on {
        ui.label(egui::RichText::new(crate::say("Ligue a IA nas definições para a usar.")).weak());
    }
}
