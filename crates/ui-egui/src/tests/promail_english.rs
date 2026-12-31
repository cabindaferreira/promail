//! In a language other than Portuguese nothing of Promail's own is left in Portuguese (its words
//! are written in Portuguese in the code: [`crate::say`]).

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::*;
use crate::backstage::{Category, Page};
use promail_engine::model::words;

const SIZE: egui::Vec2 = egui::vec2(1500.0, 900.0);
const TALL: egui::Vec2 = egui::vec2(1400.0, 6000.0);

thread_local! {
    /// All that was drawn and told to a screen reader, while it's kept.
    static KEPT: RefCell<Option<BTreeSet<String>>> = const { RefCell::new(None) };
}

/// Called with what each frame of the tests put out.
pub(super) fn keep(out: &egui::FullOutput) {
    KEPT.with_borrow_mut(|k| {
        let Some(k) = k else { return };
        k.extend(texts_in(&out.shapes).into_iter().map(|d| d.text));
        for (_, n) in out.platform_output.accesskit_update.iter().flat_map(|u| &u.nodes) {
            k.extend(n.label().map(str::to_string));
            k.extend(n.placeholder().map(str::to_string));
        }
    });
}

/// English while it lives, on this thread.
struct English;

impl English {
    fn new() -> English {
        words::set_portuguese_here(Some(false));
        KEPT.set(Some(BTreeSet::new()));
        English
    }
}

impl Drop for English {
    fn drop(&mut self) {
        words::set_portuguese_here(None);
        KEPT.set(None);
    }
}

/// Whether `s` reads as Portuguese: a word only Portuguese writes so, or one of Promail's own
/// words as the code has them.
fn portuguese(s: &str) -> bool {
    const WORDS: [&str; 33] = [
        "não",
        "uma",
        "para",
        "por",
        "mensagem",
        "mensagens",
        "conta",
        "contas",
        "assinatura",
        "correio",
        "caixa",
        "ficheiro",
        "ficheiros",
        "definições",
        "abrir",
        "fechar",
        "guardar",
        "enviar",
        "responder",
        "pessoa",
        "hoje",
        "ontem",
        "nenhuma",
        "nenhum",
        "escolher",
        "escolha",
        "anexos",
        "imagem",
        "da",
        "dos",
        "das",
        "ou",
        "sem",
    ];
    words::in_english(s).is_some_and(|en| en != s)
        || s.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| WORDS.contains(&w) || w.contains("ção") || w.contains("ções"))
}

/// What was kept and reads as Portuguese, but the names of languages.
fn left() -> Vec<String> {
    KEPT.with_borrow(|k| k.iter().flatten().filter(|s| portuguese(s)).cloned().collect())
}

fn modern(name: &str) -> (MailApp, egui::Context) {
    let (mut a, _) = app(name);
    a.session.prefs.classic_layout = false;
    a.session.prefs.plain_top_bar = true;
    a.session.prefs.ai.enabled = true;
    a.session.prefs.ai_key = true;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    (a, ctx)
}

fn settle(ctx: &egui::Context, a: &mut MailApp, size: egui::Vec2) {
    for _ in 0..6 {
        sized_frame(ctx, a, size, vec![]);
    }
}

#[test]
fn the_window_its_pages_and_menus_are_in_english() {
    let _english = English::new();
    let _size = super::windows::layout::Dressed::new(SIZE, "");
    let (mut a, ctx) = modern("english-window");
    settle(&ctx, &mut a, SIZE);
    let first = a.session.list[0].key.clone();
    a.run("list.open", json!({"key": first.to_id()}));
    settle(&ctx, &mut a, SIZE);
    // Each page, by its button and away again by it.
    for page in ["Awaiting reply", "Attachments", "Payments", "Newsletters"] {
        click_named(&ctx, &mut a, page);
        settle(&ctx, &mut a, SIZE);
        click_named(&ctx, &mut a, page);
        settle(&ctx, &mut a, SIZE);
    }
    // What's over the message.
    for strip in ["Summarise", "Translate", "Listen"] {
        click_named(&ctx, &mut a, strip);
        settle(&ctx, &mut a, SIZE);
        click_named(&ctx, &mut a, strip);
        settle(&ctx, &mut a, SIZE);
    }
    // The menus.
    for menu in ["Menu", "Important", "Quick settings", "Help and keyboard shortcuts"] {
        click_named(&ctx, &mut a, menu);
        settle(&ctx, &mut a, SIZE);
        sized_frame(&ctx, &mut a, SIZE, vec![key(Key::Escape, Modifiers::NONE)]);
        settle(&ctx, &mut a, SIZE);
    }
    // Writing, with the AI's strip.
    a.run("mail.reply", json!({}));
    settle(&ctx, &mut a, SIZE);
    click_named(&ctx, &mut a, "Write with AI");
    settle(&ctx, &mut a, SIZE);
    a.run("compose.discard", json!({}));
    // The assistant.
    sized_frame(&ctx, &mut a, SIZE, vec![key(Key::I, Modifiers::COMMAND | Modifiers::SHIFT)]);
    settle(&ctx, &mut a, SIZE);
    let texts = KEPT.with_borrow(|k| k.iter().flatten().cloned().collect::<Vec<_>>());
    for said in ["Awaiting reply", "Payments", "Exit", "Reply all"] {
        assert!(texts.iter().any(|t| t == said), "{said} was seen");
    }
    assert!(left().is_empty(), "in Portuguese: {:#?}", left());
}

#[test]
fn the_settings_are_in_english() {
    let _english = English::new();
    let _size = super::windows::layout::Dressed::new(TALL, "");
    let (mut a, ctx) = modern("english-settings");
    a.act(crate::Action::Backstage(Page::Options));
    for c in Category::ALL {
        sized_frame(&ctx, &mut a, TALL, vec![]);
        click_named(&ctx, &mut a, c.label());
        settle(&ctx, &mut a, TALL);
    }
    // The signatures' window, and its templates.
    click_named(&ctx, &mut a, Category::Writing.label());
    sized_frame(&ctx, &mut a, TALL, vec![]);
    click_named(&ctx, &mut a, "Signature…");
    settle(&ctx, &mut a, SIZE);
    click_named(&ctx, &mut a, "Templates…");
    settle(&ctx, &mut a, SIZE);
    let names = ["Português (Brasil)", "Português (Portugal)"];
    let left: Vec<String> = left().into_iter().filter(|s| !names.contains(&s.as_str())).collect();
    assert!(left.is_empty(), "in Portuguese: {left:#?}");
}

/// The whole tour of the interface (`tests::tour`): dialogs, the classic look, the calendar…
#[test]
fn the_tour_is_in_english() {
    let _english = English::new();
    super::tour();
    let left = left();
    assert!(left.is_empty(), "in Portuguese: {left:#?}");
}

/// The welcome, with and without Outlook here.
#[test]
fn the_welcome_is_in_english() {
    use promail_engine::model::outlook::{Account, Found, Kind};
    let _english = English::new();
    let ctx = egui::Context::default();
    let account = |kind, password: Option<&str>| Account {
        email: format!("{kind:?}@studio.example").to_lowercase(),
        name: "Ann".into(),
        kind,
        password: password.map(str::to_string),
        profile: "Outlook".into(),
        username: String::new(),
        incoming: None,
        smtp: None,
    };
    let here = Found { installed: true, accounts: vec![account(Kind::Imap, Some("x")), account(Kind::Pop, None), account(Kind::Microsoft, None)] };
    for found in [Found::default(), Found { installed: true, ..Default::default() }, here] {
        for _ in 0..3 {
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                let t = crate::theme::Tokens::of(ui);
                crate::promail_import::welcome(ui, &t, &found, &mut Vec::new());
            });
            keep(&out);
            out.textures_delta.clear();
        }
    }
    assert!(KEPT.with_borrow(|k| k.iter().flatten().any(|s| s == "Welcome to Promail")));
    assert!(left().is_empty(), "in Portuguese: {:#?}", left());
}

/// Every Portuguese text in the interface's code goes through [`crate::say`] or `sayf!`: what a
/// tour doesn't come to (errors, notices) too.
#[test]
fn no_portuguese_is_written_without_its_english() {
    // Told apart by their letters: what's written here without one of them the tours find.
    let marked = |s: &str| s.contains(['ã', 'õ', 'ç', 'á', 'é', 'í', 'ó', 'ú', 'â', 'ê', 'ô', '«']);
    // What the AI is told (there in English beside), names, and what's looked for in mail.
    let known = |s: &str| {
        let ai = ["És ", "Resumes ", "Transformas ", "Esta mensagem e os seus anexos"];
        let names = [
            "Français",
            "Português (Brasil)",
            "Português (Portugal)",
            "Türkçe",
            "Română",
            "João C. Ferreira",
            "Logótipo",
            "não",
            "https://p.example/café/",
        ];
        ai.iter().any(|a| s.starts_with(a)) || names.contains(&s)
    };
    let mut wrong = Vec::new();
    for source in crate::i18n::tests::ui_sources() {
        let code = source.split("\n#[cfg(test)]\nmod tests {").next().unwrap_or_default();
        let mut lines: Vec<&str> = code.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
        lines.retain(|l| marked(l));
        for l in lines {
            for (i, s) in l.split('"').enumerate().filter(|(i, s)| i % 2 == 1 && marked(s)) {
                let before = l.split('"').take(i).collect::<String>();
                let said = words::in_english(&s.replace("\\n", "\n")).is_some() || before.trim_end().ends_with("sayf!(");
                // (A template on a line of its own has its English after it.)
                if !said && !known(s) && !l.contains("\" =>") {
                    wrong.push(s.to_string());
                }
            }
        }
    }
    assert!(wrong.is_empty(), "without its English: {wrong:#?}");
}
