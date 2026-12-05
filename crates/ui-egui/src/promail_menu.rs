//! Promail: the menu behind ☰ at the start of the top bar (as eM Client's), and the toolbar's AI
//! button, always in sight. Its words are Portuguese, as the rest of Promail's own.

use egui::{Sense, Ui, vec2};
use mailcraft_engine::Session;
use serde_json::json;

use crate::backstage::Page;
use crate::icons::{self, Icon};
use crate::theme::Tokens;
use crate::{Action, Dialog};

fn ai_settings_id() -> egui::Id {
    egui::Id::unique("promail-open-ai-settings")
}

/// Whether Options was opened to show the AI's settings (taken once, by the File page).
pub fn take_ai_settings(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(ai_settings_id())).unwrap_or(false)
}

fn open_ai_settings(ctx: &egui::Context, acts: &mut Vec<Action>) {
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

/// ☰ and its menu: new items, the accounts, Options, the AI, About, and closing Promail.
pub fn hamburger(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let ink = t.on_bar;
    let r = icon_button(ui, "Menu", ink, crate::widgets::bar_wash(t), |p, r, ink| {
        for dy in [-5.0, 0.0, 5.0] {
            let y = r.center().y + dy;
            p.line_segment([egui::pos2(r.center().x - 7.0, y), egui::pos2(r.center().x + 7.0, y)], egui::Stroke::new(1.6, ink));
        }
    });
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(240.0);
        if ui.button("✉  Novo e-mail").clicked() {
            acts.push(Action::Run("mail.new", json!({})));
            ui.close();
        }
        if ui.button("📅  Novo evento").clicked() {
            acts.push(Action::Dialog(Dialog::new_event(s, None)));
            ui.close();
        }
        if ui.button("👤  Novo contacto").clicked() {
            acts.push(Action::Dialog(Dialog::new_contact()));
            ui.close();
        }
        ui.separator();
        if ui.button("Contas e informações").clicked() {
            acts.push(Action::Backstage(Page::Info));
            ui.close();
        }
        if ui.button("Adicionar conta…").clicked() {
            acts.push(Action::Dialog(Dialog::add_account()));
            ui.close();
        }
        if ui.button("Abrir e exportar (.pst)").clicked() {
            acts.push(Action::Backstage(Page::Open));
            ui.close();
        }
        if ui.button("Enviar e receber tudo (F9)").clicked() {
            acts.push(Action::Run("mail.sync", json!({})));
            ui.close();
        }
        ui.separator();
        ui.menu_button("✨  Inteligência artificial", |ui| ai_items(ui, s, acts));
        if ui.button("⚙  Opções").clicked() {
            acts.push(Action::Backstage(Page::Options));
            ui.close();
        }
        let classic = s.prefs.classic_layout;
        if ui.button(if classic { "Aspeto moderno" } else { "Aspeto clássico" }).clicked() {
            acts.push(Action::Run("view.classicLayout", json!({"on": !classic})));
            ui.close();
        }
        ui.separator();
        if ui.button("Acerca do Promail e atualizações").clicked() {
            acts.push(Action::Backstage(Page::About));
            ui.close();
        }
        if ui.button("Sair").clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            ui.close();
        }
    });
}

/// The AI's items: asking, the mail merge and its settings (the first two set up first, when
/// the AI is off).
fn ai_items(ui: &mut Ui, s: &Session, acts: &mut Vec<Action>) {
    let on = s.prefs.ai.enabled;
    if ui.button("Assistente (Ctrl+Shift+I)").clicked() {
        if on {
            crate::promail_ia::open(ui.ctx(), crate::promail_ia::Window::Assistant);
        } else {
            open_ai_settings(ui.ctx(), acts);
        }
        ui.close();
    }
    if ui.button("Perguntar à IA").clicked() {
        if on {
            crate::promail_ia::open(ui.ctx(), crate::promail_ia::Window::Ask);
        } else {
            open_ai_settings(ui.ctx(), acts);
        }
        ui.close();
    }
    if ui.button("Envio em massa…").clicked() {
        if on {
            crate::promail_ia::open(ui.ctx(), crate::promail_ia::Window::Merge);
        } else {
            open_ai_settings(ui.ctx(), acts);
        }
        ui.close();
    }
    ui.separator();
    if ui.button(if on { "Definições da IA" } else { "Ativar a IA (colar a chave)…" }).clicked() {
        open_ai_settings(ui.ctx(), acts);
        ui.close();
    }
    if !on {
        ui.label(egui::RichText::new("Ligue a IA nas definições para a usar.").weak());
    }
}

/// The toolbar's AI button, ✨ IA with its menu.
pub fn ai_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let label = "IA";
    let font = crate::theme::regular(crate::sizes::BODY);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, t.text);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 44.0, 30.0), Sense::click());
    crate::widgets::named(ui, &resp, "Inteligência artificial", true, None);
    if resp.hovered() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), t.hover);
    }
    let star = egui::Rect::from_center_size(egui::pos2(r.left() + 14.0, r.center().y), vec2(16.0, 16.0));
    icons::paint(ui.painter(), star, Icon::Star, t.accent);
    ui.painter().galley(egui::pos2(r.left() + 26.0, r.center().y - galley.size().y / 2.0), galley, t.text);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(r.right() - 9.0, r.center().y), vec2(8.0, 8.0)), Icon::ChevronDown, t.dim);
    let resp = resp.on_hover_text("Inteligência artificial: o assistente, perguntar às suas mensagens, envio em massa, definições");
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(220.0);
        ai_items(ui, s, acts);
    });
}
