//! Promail: About's own part, who made Promail (his name a link to his LinkedIn) and what each
//! version brought, from `promail/NOTAS-VERSAO.md` (the release notes, built in).
//!
//! Its words are Portuguese, as the rest of Promail's own.

use egui::{Margin, RichText, Stroke, Ui};

use crate::Action;
use crate::theme::{self, Tokens};

const NOTES: &str = include_str!("../../../promail/NOTAS-VERSAO.md");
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
            if let Some(n) = h.trim().strip_prefix("Novidades da ") {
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

fn card(ui: &mut Ui, t: &Tokens, add: impl FnOnce(&mut Ui)) {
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

/// The developer, and the versions' history (this one open).
pub fn show(t: &Tokens, ui: &mut Ui, acts: &mut Vec<Action>) {
    card(ui, t, |ui| {
        ui.label(RichText::new("Desenvolvedor").font(theme::semibold(crate::sizes::BODY + 1.0)).color(t.text));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Desenvolvido por").color(t.dim));
            let link = ui.link(RichText::new(DEVELOPER).color(t.accent).strong());
            crate::widgets::named(ui, &link, DEVELOPER, true, None);
            if link.on_hover_text("Abrir o perfil no LinkedIn").clicked() {
                acts.push(Action::OpenUrl(LINKEDIN.into()));
            }
        });
        ui.label(RichText::new("Promail · Procenter, Angola").color(t.faint).size(crate::sizes::CAPTION));
    });
    ui.add_space(12.0);
    card(ui, t, |ui| {
        ui.label(RichText::new("Histórico de versões").font(theme::semibold(crate::sizes::BODY + 1.0)).color(t.text));
        ui.add_space(6.0);
        let current = env!("CARGO_PKG_VERSION");
        for v in versions(NOTES) {
            let this = v.number == current;
            let title = if this { format!("Versão {} (esta)", v.number) } else { format!("Versão {}", v.number) };
            egui::CollapsingHeader::new(RichText::new(title).color(t.text).strong())
                .id_salt(("promail-version", v.number))
                .default_open(this)
                .show(ui, |ui| {
                    for (under, p) in &v.points {
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(if *under { 18.0 } else { 0.0 });
                            ui.label(RichText::new(if *under { "◦" } else { "•" }).color(t.dim));
                            ui.add(egui::Label::new(RichText::new(p).color(t.text)).wrap());
                        });
                    }
                });
        }
    });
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
