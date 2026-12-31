//! Promail: About's own parts: who made Promail (his name a link to his LinkedIn), Updates (found,
//! downloaded and installed inside Promail) and what each version brought, from `promail/NOTAS-VERSAO.md` (the release notes, built in).
//!
//! Its words are Portuguese, as the rest of Promail's own.

use egui::{Margin, RichText, Stroke, Ui};

use crate::icons::Icon;
use crate::theme::{self, Tokens};
use crate::{Action, UpdateCheckSaid, UpdateState};

const NOTES: &str = include_str!("../../../promail/NOTAS-VERSAO.md");
/// The latest versions' in English, where the interface isn't in Portuguese.
const NOTES_EN: &str = include_str!("../../../promail/RELEASE-NOTES.en.md");
const DEVELOPER: &str = "João C. Ferreira";
const LINKEDIN: &str = "https://www.linkedin.com/in/cabindaferreira/";

/// One version's notes: its number and its lines (each a point, or a point under one).
#[derive(Debug, PartialEq)]
pub struct Version<'a> {
    pub number: &'a str,
    pub points: Vec<(bool, String)>,
}

/// The versions in the notes, newest first: each `## Novidades da X` up to the next heading.
pub fn versions(notes: &str) -> Vec<Version<'_>> {
    let mut out: Vec<Version> = Vec::new();
    let mut inside = false;
    for line in notes.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            inside = false;
            if let Some(n) = h.trim().strip_prefix("Novidades da ").or_else(|| h.trim().strip_prefix("What's new in ")) {
                out.push(Version { number: n.trim(), points: Vec::new() });
                inside = true;
            }
            continue;
        }
        let Some(v) = out.last_mut().filter(|_| inside) else { continue };
        let under = line.starts_with("  ");
        if let Some(p) = line.trim_start().strip_prefix("- ") {
            v.points.push((under, plain(p)));
        }
    }
    out
}

/// Markdown's marks taken out (`**bold**`, `` `code` ``).
fn plain(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

/// A card of About's: its frame.
pub fn frame(t: &Tokens, ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 2))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

/// A card's title.
pub fn title(t: &Tokens, ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::semibold(crate::sizes::BODY + 1.0)).color(t.text));
    ui.add_space(8.0);
}

/// Who made Promail: his name a link to his LinkedIn.
pub fn developer(t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(RichText::new(crate::say("Desenvolvido por")).color(t.dim));
        let link = ui.link(RichText::new(DEVELOPER).color(t.accent).strong());
        crate::widgets::named(ui, &link, DEVELOPER, true, None);
        if link.on_hover_text(crate::say("Abrir o perfil no LinkedIn")).clicked() {
            acts.push(Action::OpenUrl(LINKEDIN.into()));
        }
    });
    ui.label(RichText::new("Procenter, Angola").color(t.faint).size(crate::sizes::CAPTION));
}

/// The Updates card, against About's top right: look for a newer version, which downloads in
/// Promail (its progress shown), then Restart and update. A build that doesn't update itself
/// (a developer's) is offered the release's page, as before.
pub fn updates(
    t: &Tokens,
    (update, said, engine): (&UpdateState, &UpdateCheckSaid, &promail_engine::UpdateCheck),
    ui: &mut Ui,
    acts: &mut Vec<Action>,
) {
    use promail_engine::UpdateCheck;
    frame(t, ui, |ui| {
        title(t, ui, crate::say("Atualizações"));
        match update {
            UpdateState::Downloading { version, done, total } => {
                ui.label(RichText::new(crate::sayf!("A descarregar o Promail {version}…" => "Downloading Promail {version}…")).color(t.text));
                ui.add_space(4.0);
                let part = if *total > 0 { (*done as f32 / *total as f32).clamp(0.0, 1.0) } else { 0.0 };
                ui.add(egui::ProgressBar::new(part).desired_width(ui.available_width()).fill(t.accent).show_percentage());
                ui.label(RichText::new(crate::say("Pode continuar a usar o Promail.")).color(t.dim).size(crate::sizes::CAPTION));
            }
            UpdateState::Ready { version, asks } => {
                ui.add(
                    egui::Label::new(
                        RichText::new(crate::sayf!("O Promail {version} está pronto a instalar." => "Promail {version} is ready to install."))
                            .color(t.text)
                            .strong(),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                if crate::widgets::accent_button(
                    ui,
                    Icon::Sync,
                    crate::widgets::Label::shown("Restart now", crate::say("Reiniciar e atualizar")),
                    t,
                    true,
                )
                .clicked()
                {
                    acts.push(Action::RestartToUpdate);
                }
                let mut note = crate::say("O Promail fecha, instala-se e volta a abrir. Se preferir, instala-se quando o fechar.").to_string();
                if let Some(a) = asks.say() {
                    note.push(' ');
                    note.push_str(a);
                }
                ui.add(egui::Label::new(RichText::new(note).color(t.dim).size(crate::sizes::CAPTION)).wrap());
            }
            UpdateState::None => {
                let checking = *said == UpdateCheckSaid::Checking || *engine == UpdateCheck::Checking;
                if crate::widgets::accent_button(
                    ui,
                    Icon::Sync,
                    crate::widgets::Label::shown("Check for updates", crate::say("Procurar atualizações")),
                    t,
                    !checking,
                )
                .clicked()
                {
                    acts.push(Action::CheckUpdatesNow);
                }
                ui.add_space(4.0);
                match (said, engine) {
                    (UpdateCheckSaid::Checking, _) | (_, UpdateCheck::Checking) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(crate::say("A procurar…")).color(t.dim));
                        });
                    }
                    (UpdateCheckSaid::UpToDate, _) | (_, UpdateCheck::UpToDate(_)) => {
                        ui.label(RichText::new(crate::say("✔ Tem a versão mais recente.")).color(t.dim));
                    }
                    (UpdateCheckSaid::Failed(e), _) | (_, UpdateCheck::Failed(e)) => {
                        ui.add(
                            egui::Label::new(RichText::new(crate::sayf!("Não foi possível procurar: {e}" => "Couldn't check: {e}")).color(t.danger))
                                .wrap(),
                        );
                    }
                    (_, UpdateCheck::Available(r)) => {
                        let name = r.tag.trim_start_matches("promail-").trim_start_matches('v').to_string();
                        ui.label(
                            RichText::new(crate::sayf!("Há uma versão nova: {name}." => "There's a new version: {name}.")).color(t.text).strong(),
                        );
                        if ui.link(crate::say("Abrir a página da versão")).on_hover_text(&r.page).clicked() {
                            acts.push(Action::OpenUrl(r.page.clone()));
                        }
                    }
                    _ => {
                        ui.label(
                            RichText::new(crate::sayf!("Versão instalada: {}" => "Installed version: {}", env!("CARGO_PKG_VERSION"))).color(t.dim),
                        );
                    }
                }
            }
        }
    });
}

/// The versions' history, this one open.
pub fn history(t: &Tokens, ui: &mut Ui) {
    let current = env!("CARGO_PKG_VERSION");
    for v in versions(if promail_engine::model::words::portuguese() { NOTES } else { NOTES_EN }) {
        let this = v.number == current;
        let title = if this {
            crate::sayf!("Versão {} (esta)" => "Version {} (this one)", v.number)
        } else {
            crate::sayf!("Versão {}" => "Version {}", v.number)
        };
        egui::CollapsingHeader::new(RichText::new(title).color(t.text).strong()).id_salt(("promail-version", v.number)).default_open(this).show(
            ui,
            |ui| {
                for (under, p) in &v.points {
                    ui.horizontal_top(|ui| {
                        ui.add_space(if *under { 18.0 } else { 0.0 });
                        ui.label(RichText::new(if *under { "◦" } else { "•" }).color(t.dim));
                        ui.add(egui::Label::new(RichText::new(p).color(t.text)).wrap());
                    });
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_version_has_its_points_newest_first() {
        let v = versions(NOTES);
        assert!(v.len() >= 12, "{}", v.len());
        assert_eq!(v.last().map(|v| v.number), Some("1.0.0"));
        assert!(v.iter().all(|v| !v.points.is_empty()), "{v:?}");
        assert!(v.iter().all(|v| v.points.iter().all(|(_, p)| !p.contains("**"))));
        // The version being built is in the history.
        assert!(v.iter().any(|v| v.number == env!("CARGO_PKG_VERSION")) || env!("CARGO_PKG_VERSION").starts_with("0."));
        let small = versions("## Novidades da 2.0\n\n- **Um**\n  - dois\n\n## Descarregar\n- não\n");
        assert_eq!(small, vec![Version { number: "2.0", points: vec![(false, "Um".into()), (true, "dois".into())] }]);
    }
}
