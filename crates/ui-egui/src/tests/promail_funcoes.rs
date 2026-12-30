//! UI tests: Promail's own functions in the Home row (`promail_funcoes`).

use std::sync::{Arc, Mutex};

use super::*;
use crate::Services;
use crate::promail_funcoes::{NAMES, Page, open_page, page_open};

fn modern(name: &str) -> MailApp {
    let (mut a, _) = app(name);
    a.session.prefs.classic_layout = false;
    a.session.prefs.plain_top_bar = true;
    a
}

fn settle(ctx: &egui::Context, a: &mut MailApp, size: egui::Vec2) {
    for _ in 0..12 {
        sized_frame(ctx, a, size, vec![]);
    }
}

fn shown(ctx: &egui::Context, a: &mut MailApp, size: egui::Vec2) -> Vec<String> {
    named(ctx, a, size).into_iter().filter(|n| n.rect.is_some()).filter_map(|n| n.name().map(str::to_string)).collect()
}

const WIDE: egui::Vec2 = egui::vec2(1600.0, 900.0);

/// At any width the row keeps to the window, one line, every button there (or in the menu).
#[test]
fn the_row_fits_any_window() {
    let mut a = modern("funcoes-row");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    for w in [2200.0, 1920.0, 1600.0, 1366.0, 1280.0, 1100.0, 900.0, 760.0] {
        let size = egui::vec2(w, 800.0);
        settle(&ctx, &mut a, size);
        let nodes = named(&ctx, &mut a, size);
        let at = |n: &str| nodes.iter().filter(|x| x.name() == Some(n)).filter_map(|x| x.rect).find(|r| r.bottom() < 130.0);
        for n in ["Reply", "Delete", "Filter"] {
            let r = at(n).unwrap_or_else(|| panic!("{n} at {w}"));
            assert!(r.left() >= 0.0 && r.right() <= w && r.height() <= 32.0, "{n} at {w}: {r:?}");
        }
        let folded = at("Ferramentas do Promail").is_some();
        for n in NAMES {
            assert_ne!(at(n).is_some(), folded, "{n} at {w}");
        }
        assert!(!folded || w < 1000.0, "folded at {w}");
    }
}

/// Each page opens from its button in place of the list, and closes by the same button, Escape,
/// its cross, or a folder; under it no key deletes the message out of sight.
#[test]
fn pages_open_and_close() {
    let mut a = modern("funcoes-pages");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    settle(&ctx, &mut a, WIDE);
    let first = a.session.list[0].key.clone();
    a.run("list.open", json!({"key": first.to_id()}));
    settle(&ctx, &mut a, WIDE);
    for (n, about) in [("Por responder", "Esperam por mim"), ("Anexos", "Folhas de cálculo"), ("Pagamentos", "Por pagar"), ("Newsletters", "Ativas")]
    {
        click_named(&ctx, &mut a, n);
        settle(&ctx, &mut a, WIDE);
        assert!(shown(&ctx, &mut a, WIDE).iter().any(|x| x.starts_with(about)), "{n}");
        click_named(&ctx, &mut a, n);
        settle(&ctx, &mut a, WIDE);
        assert!(!page_open(&ctx), "{n} again closes it");
    }
    let before = a.session.list.len();
    open_page(&ctx, Page::Payments);
    settle(&ctx, &mut a, WIDE);
    sized_frame(&ctx, &mut a, WIDE, vec![key(Key::Delete, Modifiers::NONE)]);
    settle(&ctx, &mut a, WIDE);
    assert_eq!(a.session.list.len(), before, "nothing deleted out of sight");
    sized_frame(&ctx, &mut a, WIDE, vec![key(Key::Escape, Modifiers::NONE)]);
    assert!(!page_open(&ctx), "Escape");
    open_page(&ctx, Page::Files);
    settle(&ctx, &mut a, WIDE);
    click_named(&ctx, &mut a, "Drafts");
    settle(&ctx, &mut a, WIDE);
    assert!(!page_open(&ctx), "a folder");
}

/// A file's card opens its message with the file shown.
#[test]
fn a_file_opens_its_message() {
    let mut a = modern("funcoes-file");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    open_page(&ctx, Page::Files);
    settle(&ctx, &mut a, WIDE);
    let files = a.session.all_files();
    assert!(!files.is_empty(), "the sample has files");
    let f = files[0].clone();
    let all = shown(&ctx, &mut a, WIDE);
    let card = all.iter().find(|x| x.starts_with(&f.file.name)).cloned().unwrap_or_else(|| panic!("{} among {all:?}", f.file.name));
    click_named(&ctx, &mut a, &card);
    settle(&ctx, &mut a, WIDE);
    assert!(!page_open(&ctx));
    assert_eq!(a.session.reading.as_ref().map(|r| r.key.clone()), Some(f.message.key.clone()));
}

/// A voice that says when it's told to have ended.
#[derive(Default)]
pub(super) struct Voice {
    said: Arc<Mutex<Vec<String>>>,
    ended: Arc<std::sync::atomic::AtomicBool>,
}

impl Services for Voice {
    fn clock(&self) -> (i64, i32) {
        (NOW, 0)
    }
    fn pick_files(&mut self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    fn save_path(&mut self, _: &str) -> Option<std::path::PathBuf> {
        None
    }
    fn open_path(&mut self, _: &std::path::Path) -> Result<(), String> {
        Ok(())
    }
    fn speak(&mut self, text: &str, lang: &str, _: f32) -> Result<(), String> {
        self.said.lock().unwrap().push(format!("{lang}: {text}"));
        self.ended.store(false, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
    fn speech(&mut self) -> crate::Speech {
        if self.ended.load(std::sync::atomic::Ordering::SeqCst) { crate::Speech::Ended } else { crate::Speech::Speaking }
    }
    fn stop_speaking(&mut self) {
        self.said.lock().unwrap().push("(silêncio)".into());
    }
}

#[test]
fn a_message_is_read_sentence_by_sentence() {
    let mut a = modern("funcoes-voice");
    let voice = Voice::default();
    let (said, ended) = (voice.said.clone(), voice.ended.clone());
    a.services = Box::new(voice);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    settle(&ctx, &mut a, WIDE);
    let first = a.session.list[0].key.clone();
    a.run("list.open", json!({"key": first.to_id()}));
    settle(&ctx, &mut a, WIDE);
    click_named(&ctx, &mut a, "Ouvir");
    settle(&ctx, &mut a, WIDE);
    let count = |s: &Arc<Mutex<Vec<String>>>| s.lock().unwrap().iter().filter(|x| x.starts_with("en: ")).count();
    assert_eq!(count(&said), 1, "one at a time, in its own language: {:?}", said.lock().unwrap());
    ended.store(true, std::sync::atomic::Ordering::SeqCst);
    settle(&ctx, &mut a, WIDE);
    assert_eq!(count(&said), 2, "the next as it ends");
    click_named(&ctx, &mut a, "Pausa");
    settle(&ctx, &mut a, WIDE);
    assert_eq!(said.lock().unwrap().last().map(String::as_str), Some("(silêncio)"));
    click_named(&ctx, &mut a, "Continuar");
    settle(&ctx, &mut a, WIDE);
    assert_eq!(count(&said), 3, "the same again from its start");
    // Another message: silence.
    let second = a.session.list[1].key.clone();
    a.run("list.open", json!({"key": second.to_id()}));
    settle(&ctx, &mut a, WIDE);
    assert_eq!(said.lock().unwrap().last().map(String::as_str), Some("(silêncio)"));
}

/// Without the AI set up, asking for a summary says so and offers to turn it on; nothing is sent.
#[test]
fn a_summary_needs_the_ai_and_shows_its_answer() {
    let mut a = modern("funcoes-ai");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    settle(&ctx, &mut a, WIDE);
    let first = a.session.list[0].key.clone();
    a.run("list.open", json!({"key": first.to_id()}));
    settle(&ctx, &mut a, WIDE);
    let ask = |j: &promail_engine::model::job::Job| matches!(j, promail_engine::model::job::Job::Ai { .. });
    click_named(&ctx, &mut a, "Resumir");
    settle(&ctx, &mut a, WIDE);
    assert!(shown(&ctx, &mut a, WIDE).iter().any(|x| x == "Ligar a IA…"));
    assert!(!a.session.take_jobs().iter().any(ask), "nothing sent");
    click_named(&ctx, &mut a, "Resumir");
    a.session.prefs.ai.enabled = true;
    a.session.prefs.ai_key = true;
    settle(&ctx, &mut a, WIDE);
    let answer = |a: &mut MailApp, ctx: &egui::Context, name: &str, said: &str| {
        a.session.take_jobs();
        click_named(ctx, a, name);
        // (The app hands jobs to its backend: the number is the last the session gave.)
        settle(ctx, a, WIDE);
        let id = crate::promail_ia::lock(&crate::promail_ia::bus(ctx)).others.iter().copied().max().expect("asked");
        a.session.apply(promail_engine::model::job::Event::AiAnswer { id, answer: Ok(said.into()) });
        settle(ctx, a, WIDE);
    };
    answer(&mut a, &ctx, "Resumir", "Há reunião na quinta.\nPEDEM-LHE: levar os valores");
    let all = shown(&ctx, &mut a, WIDE);
    assert!(all.iter().any(|x| x == "levar os valores") && all.iter().any(|x| x == "Criar tarefa"), "{all:?}");
    answer(&mut a, &ctx, "Traduzir", "LINGUA: inglês\n\nOlá, vemo-nos na quinta.");
    let all = shown(&ctx, &mut a, WIDE);
    assert!(all.iter().any(|x| x == "Traduzido de inglês para português") && all.iter().any(|x| x.contains("vemo-nos na quinta")), "{all:?}");
    // A reply to it waits, written in Portuguese, to be put in its language.
    click_named(&ctx, &mut a, "Responder em português, enviar em inglês");
    settle(&ctx, &mut a, WIDE);
    assert!(a.session.compose.is_some());
    assert!(shown(&ctx, &mut a, WIDE).iter().any(|x| x == "Traduzir para inglês"));
}
