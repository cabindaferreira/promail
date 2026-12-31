//! Promail (Procenter): the Outlook data files (.pst) on this computer, found where Outlook keeps
//! them, to bring in with one click: on the welcome screen and in File › Open & Export.
//!
//! Promail's interface is Portuguese only (the organisation profile locks the language), so its
//! own words are written here in Portuguese rather than added to every catalog.

use std::path::{Path, PathBuf};
use std::time::Duration;

use egui::{RichText, Ui};

use crate::Action;
use crate::theme::Tokens;

/// A data file found on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub path: String,
    pub name: String,
    pub bytes: u64,
}

/// How long a look at the disk is kept before looking again.
const KEEP: Duration = Duration::from_secs(20);
/// How deep under each place to look (Outlook Files holds the files; some PCs keep them a
/// folder further down).
const DEPTH: usize = 2;

/// Where Outlook keeps its data files on Windows: Documents\Outlook Files (also when Documents is
/// in OneDrive), and %LOCALAPPDATA%\Microsoft\Outlook (where old versions put them).
pub fn places() -> Vec<PathBuf> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
    let mut out = Vec::new();
    for root in [var("USERPROFILE"), var("HOME")].into_iter().flatten() {
        out.push(root.join("Documents").join("Outlook Files"));
        out.push(root.join(crate::say("Documentos")).join("Outlook Files"));
        out.push(root.join("Documents").join(crate::say("Ficheiros do Outlook")));
    }
    for one in [var("OneDrive"), var("OneDriveCommercial"), var("OneDriveConsumer")].into_iter().flatten() {
        out.push(one.join("Documents").join("Outlook Files"));
        out.push(one.join(crate::say("Documentos")).join("Outlook Files"));
    }
    if let Some(local) = var("LOCALAPPDATA") {
        out.push(local.join("Microsoft").join("Outlook"));
    }
    out.sort();
    out.dedup();
    out
}

/// The `.pst` files under `places` (each found once, the largest first: the whole history).
pub fn scan(places: &[PathBuf]) -> Vec<Found> {
    fn walk(dir: &Path, depth: usize, out: &mut Vec<Found>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let path = e.path();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                if depth > 0 {
                    walk(&path, depth - 1, out);
                }
            } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("pst")) && meta.len() > 0 {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                out.push(Found { path: path.to_string_lossy().into_owned(), name, bytes: meta.len() });
            }
        }
    }
    let mut out = Vec::new();
    for p in places {
        walk(p, DEPTH, &mut out);
    }
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    out.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path));
    out
}

/// What's on this computer now, looked at again every [`KEEP`] (kept in egui's memory, so the
/// disk isn't read on every frame). Never in the browser: it reads no file by its path.
pub fn found(ctx: &egui::Context) -> Vec<Found> {
    if cfg!(target_arch = "wasm32") {
        return Vec::new();
    }
    let id = egui::Id::unique("promail-outlook-found");
    let now = ctx.input(|i| i.time);
    let kept: Option<(f64, Vec<Found>)> = ctx.data(|d| d.get_temp(id));
    if let Some((at, list)) = kept
        && now - at < KEEP.as_secs_f64()
    {
        return list;
    }
    let list = scan(&places());
    ctx.data_mut(|d| d.insert_temp(id, (now, list.clone())));
    list
}

/// The name an address reads as: `eduardo.romeu@procenter.co.ao` → "Eduardo Romeu",
/// `loja.lobito@…` → "Loja Lobito". Empty until there's something before the @.
pub fn name_from_email(email: &str) -> String {
    let local = email.trim().split('@').next().unwrap_or("");
    local
        .split(['.', '_', '-'])
        .filter(|w| !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit()))
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A size as people read it: "850 MB", "2,4 GB".
pub fn size(bytes: u64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    let mb = bytes as f64 / MB;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else if mb >= 1.0 {
        format!("{} MB", mb.round() as u64)
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}

/// The files found, each with its own Importar button; nothing when none is found. `open` names
/// the data files already open as mailboxes (their path, file name or name without ending), which say so instead of offering it again.
pub fn outlook_list(ui: &mut Ui, t: &Tokens, open: &[String], acts: &mut Vec<Action>) {
    let files = found(ui.ctx());
    if files.is_empty() {
        return;
    }
    ui.add_space(14.0);
    let lead = if files.len() == 1 {
        crate::say("Encontrámos um ficheiro do Outlook neste computador. Importe-o para trazer todo o histórico:")
    } else {
        crate::say("Encontrámos ficheiros do Outlook neste computador. Importe-os para trazer todo o histórico:")
    };
    ui.label(RichText::new(lead).color(t.dim));
    ui.add_space(6.0);
    for f in files.iter().take(8) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&f.name).color(t.text).strong());
            ui.label(RichText::new(size(f.bytes)).color(t.faint));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let stem = f.name.rsplit_once('.').map_or(f.name.as_str(), |(s, _)| s);
                let done = open.iter().any(|p| p.eq_ignore_ascii_case(&f.path) || p.eq_ignore_ascii_case(&f.name) || p.eq_ignore_ascii_case(stem));
                if done {
                    ui.label(RichText::new(crate::say("Já importado")).color(t.ok));
                } else if ui.button(crate::say("Importar")).on_hover_text(&f.path).clicked() {
                    acts.push(Action::OpenDataFileAt(f.path.clone()));
                }
            });
        });
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(crate::say("O Outlook pode continuar aberto. A importação corre em segundo plano e pode demorar nos ficheiros grandes."))
            .color(t.faint)
            .size(crate::sizes::CAPTION),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_outlook_files_largest_first() {
        let dir = std::env::temp_dir().join(format!("promail-pst-{}", std::process::id()));
        let files = dir.join("Outlook Files");
        std::fs::create_dir_all(files.join("Arquivo")).unwrap();
        std::fs::write(files.join("pequeno.pst"), [1u8; 10]).unwrap();
        std::fs::write(files.join("Arquivo").join("grande.PST"), [1u8; 100]).unwrap();
        std::fs::write(files.join("vazio.pst"), []).unwrap();
        std::fs::write(files.join("cache.ost"), [1u8; 500]).unwrap();
        let found = scan(&[files.clone(), files.clone()]);
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["grande.PST", "pequeno.pst"], "only .pst with something in them, each once, largest first");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn names_follow_the_address() {
        assert_eq!(name_from_email("eduardo.romeu@procenter.co.ao"), "Eduardo Romeu");
        assert_eq!(name_from_email("LOJA.lobito@procenter.co.ao"), "Loja Lobito");
        assert_eq!(name_from_email("i.t@braleza.com"), "I T");
        assert_eq!(name_from_email("geral2@tercasa.ao"), "Geral2");
        assert_eq!(name_from_email("@x"), "");
    }

    #[test]
    fn sizes_read_as_people_say_them() {
        assert_eq!(size(500), "1 KB");
        assert_eq!(size(850 * 1024 * 1024), "850 MB");
        assert_eq!(size(2_576_980_378), "2,4 GB");
    }
}
