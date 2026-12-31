//! Options' Inteligência artificial card (Promail): the AI on or off, who answers (OpenAI,
//! Anthropic, Gemini or a service compatible with OpenAI's), the model, the key (kept in the
//! system's keychain, never shown again), a test, and the AI's windows. Its words are Portuguese,
//! as `crate::promail_ia`'s.

use promail_engine::model::ai::AiProvider;

use super::*;
use crate::promail_ia::{self as ia, lock};

/// What's typed in the card's boxes before it's kept: the model, the address, the key.
#[derive(Clone, Default)]
struct Typed {
    /// The provider the boxes were filled for: another one empties them.
    provider: Option<AiProvider>,
    model: Option<String>,
    base_url: Option<String>,
    key: String,
}

fn typed_id() -> egui::Id {
    egui::Id::unique("promail-ai-options-typed")
}

pub(in crate::panes::backstage) fn card_ai(s: &Session, t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    let ai = &s.prefs.ai;
    let locked = s.setting_locked("ai");
    let about = crate::say(
        "Escrever, melhorar e traduzir e-mails, perguntar sobre o seu correio e envio em massa personalizado, com o serviço de IA que escolher. Só é contactado quando pede algo.",
    );
    super::card(ui, t, crate::say("Inteligência artificial"), Some(about), |ui| {
        let mut typed: Typed = ui.data(|d| d.get_temp(typed_id())).unwrap_or_default();
        let label = crate::say("Usar a inteligência artificial");
        setting_held(locked, ui, t, true, label, Some(crate::say("Desligada, não aparece em lado nenhum do Promail")), |ui| {
            let mut on = ai.enabled;
            if widgets::switch(ui, t, &mut on, label).changed() {
                acts.push(Action::Run("ai.settings", json!({"enabled": on})));
            }
        });
        if !ai.enabled {
            return;
        }
        setting_held(locked, ui, t, false, crate::say("Serviço"), Some(crate::say("Quem responde: a chave é a desse serviço")), |ui| {
            egui::ComboBox::from_id_salt("promail-ai-provider").selected_text(ai.provider.label()).width(220.0).show_ui(ui, |ui| {
                for p in AiProvider::ALL {
                    if ui.selectable_label(p == ai.provider, p.label()).clicked() && p != ai.provider {
                        let code = serde_json::to_value(p).unwrap_or_default();
                        acts.push(Action::Run("ai.settings", json!({"provider": code})));
                    }
                }
            });
        });
        if ai.provider == AiProvider::Compatible || !ai.base_url.is_empty() {
            let about =
                crate::say("O endereço da API (ex.: https://openrouter.ai/api/v1, https://api.groq.com/openai/v1, https://api.deepseek.com/v1)");
            setting_held(locked, ui, t, false, crate::say("Endereço"), Some(about), |ui| {
                let text = typed.base_url.get_or_insert_with(|| ai.base_url.clone());
                let r = ui.add(widgets::line_edit(text).desired_width(300.0).hint_text("https://…/v1"));
                if r.lost_focus() && text.trim() != ai.base_url {
                    acts.push(Action::Run("ai.settings", json!({"baseUrl": text.trim()})));
                }
            });
        }
        // Switched (here or elsewhere): the boxes show this provider's, not the last one's (its
        // model, filled in the same frame as the switch, was kept for the new provider).
        if typed.provider != Some(ai.provider) {
            typed.provider = Some(ai.provider);
            typed.model = None;
            typed.base_url = None;
        }
        let hint = ai.provider.default_model();
        let about =
            if hint.is_empty() { crate::say("O nome do modelo no serviço").to_string() } else { crate::sayf!("Vazio: {hint}" => "Empty: {hint}") };
        setting_held(locked, ui, t, false, crate::say("Modelo"), Some(&about), |ui| {
            let text = typed.model.get_or_insert_with(|| ai.model.clone());
            let r = ui.add(widgets::line_edit(text).desired_width(220.0).hint_text(hint));
            if r.lost_focus() && text.trim() != ai.model {
                acts.push(Action::Run("ai.settings", json!({"model": text.trim()})));
            }
        });
        let b = ia::bus(ui.ctx());
        let kept = s.prefs.ai_key;
        let page = ai.provider.key_page();
        let about = match (kept, page.is_empty()) {
            (true, _) => crate::say("Guardada no cofre de credenciais do Windows. Cole outra para a substituir").to_string(),
            (false, false) => {
                crate::sayf!("Crie uma em {page}. Fica guardada no cofre de credenciais do Windows" => "Create one at {page}. It's kept in Windows Credential Manager")
            }
            (false, true) => crate::say("A chave do serviço. Fica guardada no cofre de credenciais do Windows").to_string(),
        };
        setting(ui, t, false, if kept { crate::say("Chave da API ✔") } else { crate::say("Chave da API") }, Some(&about), |ui| {
            ui.horizontal(|ui| {
                ui.add(widgets::line_edit(&mut typed.key).password(true).desired_width(220.0).hint_text(crate::say("Cole a chave aqui")));
                let some = !typed.key.trim().is_empty();
                if ia::button(ui, t, crate::say("Guardar"), true, some).clicked() {
                    lock(&b).key_to_keep = Some(std::mem::take(&mut typed.key).trim().to_string());
                }
                if kept && ia::button(ui, t, crate::say("Esquecer"), false, true).clicked() {
                    lock(&b).key_to_keep = Some(String::new());
                }
            });
        });
        setting(ui, t, false, crate::say("Testar a ligação"), Some(crate::say("Faz uma pergunta curta ao serviço com estas definições")), |ui| {
            let mut bus = lock(&b);
            ui.horizontal(|ui| {
                let busy = bus.test_id.is_some() || bus.test.is_some();
                if ia::button(ui, t, crate::say("Testar ligação"), false, kept && !busy).clicked() {
                    bus.test = Some(ai.clone());
                    bus.test_said = None;
                }
                if busy {
                    ui.add(egui::Spinner::new().color(t.accent));
                }
            });
            match &bus.test_said {
                Some(Ok(_)) => {
                    ui.label(RichText::new(crate::say("Ligação a funcionar ✔")).color(t.ok));
                }
                Some(Err(e)) => ia::error(ui, t, e),
                None => {}
            }
        });
        setting(
            ui,
            t,
            false,
            crate::say("Ferramentas"),
            Some(crate::say("Também com Ctrl+Shift+I (assistente), o botão ✨ IA e o botão IA ao escrever")),
            |ui| {
                ui.horizontal(|ui| {
                    if ia::button(ui, t, crate::say("Assistente…"), false, true).clicked() {
                        ia::open(ui.ctx(), ia::Window::Assistant);
                    }
                    if ia::button(ui, t, crate::say("Perguntar à IA…"), false, true).clicked() {
                        ia::open(ui.ctx(), ia::Window::Ask);
                    }
                    if ia::button(ui, t, crate::say("Envio em massa…"), false, !s.accounts.is_empty()).clicked() {
                        ia::open(ui.ctx(), ia::Window::Merge);
                    }
                });
            },
        );
        ui.data_mut(|d| d.insert_temp(typed_id(), typed));
    });
}
