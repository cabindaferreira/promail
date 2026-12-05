//! Promail: the menu behind ☰ at the start of the top bar (as eM Client's), and the toolbar's AI
//! button, always in sight. Its words are Portuguese, as the rest of Promail's own.

use egui::{Sense, Ui, vec2};
use mailcraft_engine::Session;
use serde_json::json;

use crate::backstage::Page;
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

/// ✨ at the top bar's end: the Promail Assistant (the AI's settings, while it isn't set up).
pub fn assistant_button(ui: &mut Ui, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let on = s.prefs.ai.enabled && s.prefs.ai_key;
    let tip = if on { "Assistente Promail (Ctrl+Shift+I)" } else { "Assistente Promail: configurar a IA" };
    let r = icon_button(ui, tip, t.on_bar, crate::widgets::bar_wash(t), |p, r, ink| {
        // Two four-pointed sparkles, a big one and a small one.
        // A star isn't convex: two thin diamonds, upright and across.
        let star = |c: egui::Pos2, big: f32, thin: f32| {
            for (a, b) in [(vec2(0.0, big), vec2(thin, 0.0)), (vec2(big, 0.0), vec2(0.0, thin))] {
                p.add(egui::Shape::convex_polygon(vec![c - a, c + b, c + a, c - b], ink, egui::Stroke::NONE));
            }
        };
        star(r.center() + vec2(-2.0, 1.5), 8.0, 1.8);
        star(r.center() + vec2(6.5, -6.0), 3.6, 0.9);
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
