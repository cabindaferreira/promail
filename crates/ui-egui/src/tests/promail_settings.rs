//! UI tests: Promail's Settings in the modern layout (`panes/backstage/promail_settings.rs`):
//! opened from ☰, the quick settings' gear, Ctrl+, and the Settings tab; a page per category of
//! the sidebar; a search that finds single settings; and none of the old File page's names.

use crate::backstage::{Category, Page};

use super::*;

const SIZE: egui::Vec2 = egui::vec2(1400.0, 900.0);
/// Tall enough for a whole category's cards at once.
const TALL: egui::Vec2 = egui::vec2(1400.0, 6000.0);

fn modern(name: &str) -> MailApp {
    let (mut a, _) = app(name);
    a.session.prefs.classic_layout = false;
    a.session.prefs.plain_top_bar = true;
    a
}

/// What a frame draws, once the one before it has laid it out.
fn drawn(ctx: &egui::Context, a: &mut MailApp, size: egui::Vec2) -> Vec<String> {
    sized_frame(ctx, a, size, vec![]);
    drawn_strings(ctx, a, size)
}

/// The settings' own screen is up: its header and its sidebar, not the File page's rail.
fn settings_shown(ctx: &egui::Context, a: &mut MailApp) -> Vec<String> {
    assert!(a.ui.backstage.is_some(), "settings open");
    let texts = drawn(ctx, a, SIZE);
    assert!(texts.iter().any(|t| t == "Settings"), "its header: {texts:?}");
    for c in [Category::Accounts, Category::Appearance, Category::Privacy, Category::About] {
        assert!(texts.iter().any(|t| t == c.label()), "{c:?} in the sidebar: {texts:?}");
    }
    for gone in ["Back", "Open & Export", "Save attachments", "Options"] {
        assert!(!texts.iter().any(|t| t == gone), "no {gone}: {texts:?}");
    }
    texts
}

#[test]
fn settings_open_from_the_menu_the_gear_the_keys_and_the_tab() {
    let _size = super::windows::layout::Dressed::new(SIZE, "");
    let mut a = modern("promail-settings-open");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    for _ in 0..2 {
        sized_frame(&ctx, &mut a, SIZE, vec![]);
    }
    // ☰ › Definições.
    click_named(&ctx, &mut a, "Menu");
    sized_frame(&ctx, &mut a, SIZE, vec![]);
    click_named(&ctx, &mut a, "⚙  Definições (Ctrl+,)");
    settings_shown(&ctx, &mut a);
    assert_eq!(a.ui.backstage.as_ref().map(|b| b.category), Some(Category::General));
    click_named(&ctx, &mut a, "Close settings");
    assert!(a.ui.backstage.is_none(), "closed by its cross");
    // The quick settings' gear › Todas as definições.
    sized_frame(&ctx, &mut a, SIZE, vec![]);
    click_named(&ctx, &mut a, "Definições rápidas");
    sized_frame(&ctx, &mut a, SIZE, vec![]);
    click_named(&ctx, &mut a, "⚙  Todas as definições…");
    settings_shown(&ctx, &mut a);
    // Esc puts it away, as it did the File page.
    sized_frame(&ctx, &mut a, SIZE, vec![key(Key::Escape, Modifiers::NONE)]);
    sized_frame(&ctx, &mut a, SIZE, vec![]);
    assert!(a.ui.backstage.is_none(), "closed by Esc");
    // Ctrl+, from the mail.
    sized_frame(&ctx, &mut a, SIZE, vec![key(Key::Comma, Modifiers::COMMAND)]);
    settings_shown(&ctx, &mut a);
    a.ui.backstage = None;
    // The tab where Outlook's File was: Settings, at the accounts.
    sized_frame(&ctx, &mut a, SIZE, vec![]);
    click_named(&ctx, &mut a, "Settings");
    settings_shown(&ctx, &mut a);
    assert_eq!(a.ui.backstage.as_ref().map(|b| b.category), Some(Category::Accounts));
    // Asked for the AI's settings (the assistant's button, before it's set up): AI and agents.
    a.ui.backstage = None;
    sized_frame(&ctx, &mut a, SIZE, vec![]);
    click_named(&ctx, &mut a, "Assistente Promail: configurar a IA");
    sized_frame(&ctx, &mut a, SIZE, vec![]);
    assert_eq!(a.ui.backstage.as_ref().map(|b| b.category), Some(Category::Ai));
    // A small window: the sidebar narrower, the page still there.
    let small = egui::vec2(640.0, 480.0);
    sized_frame(&ctx, &mut a, small, vec![]);
    assert!(drawn_strings(&ctx, &mut a, small).iter().any(|t| t == Category::Ai.label()));
}

/// A setting of each category, shown on its page (and only there).
fn shows(c: Category) -> &'static str {
    match c {
        Category::Accounts => "Account settings",
        Category::General => "Dates",
        Category::Appearance => "Theme",
        Category::Notifications => "Show a desktop notification when new mail arrives",
        Category::Mail => "Reading pane",
        Category::Writing => "Check spelling as you type",
        Category::Calendar => "Work days",
        Category::Contacts => "Fotos dos remetentes da Internet",
        Category::Privacy => "Privacy",
        Category::Ai => "Inteligência artificial",
        Category::Chat => "Endereço do chat",
        Category::Data => "Open a mail file",
        Category::Updates => "Update MailCraft by itself",
        Category::About => "Histórico de versões",
    }
}

#[test]
fn each_category_of_the_sidebar_has_its_page() {
    let _size = super::windows::layout::Dressed::new(TALL, "");
    let mut a = modern("promail-settings-pages");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.act(crate::Action::Backstage(Page::Options));
    for c in Category::ALL {
        sized_frame(&ctx, &mut a, TALL, vec![]);
        click_named(&ctx, &mut a, c.label());
        assert_eq!(a.ui.backstage.as_ref().map(|b| b.category), Some(c));
        let texts = drawn(&ctx, &mut a, TALL);
        assert!(has(&texts, shows(c)), "{c:?} shows {}: {texts:?}", shows(c));
        for other in Category::ALL.into_iter().filter(|o| *o != c && shows(*o) != "Privacy" && shows(*o) != "Dates") {
            assert!(!texts.iter().any(|t| t == shows(other)), "{c:?} doesn't show {other:?}'s {}", shows(other));
        }
    }
    // The signature of each account, a button away.
    click_named(&ctx, &mut a, Category::Writing.label());
    sized_frame(&ctx, &mut a, TALL, vec![]);
    click_named(&ctx, &mut a, "Signature…");
    assert!(matches!(a.ui.dialog, Some(crate::Dialog::Signature(_))), "the signature editor");
}

#[test]
fn the_search_finds_single_settings_in_any_category() {
    let _size = super::windows::layout::Dressed::new(TALL, "");
    let mut a = modern("promail-settings-search");
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.act(crate::Action::Backstage(Page::Info));
    sized_frame(&ctx, &mut a, TALL, vec![]);
    // Typed in the sidebar's box.
    let at = named(&ctx, &mut a, TALL).into_iter().find(|n| n.role == egui::accesskit::Role::TextInput).and_then(|n| n.centre());
    click(&ctx, &mut a, at.expect("the search box"));
    sized_frame(&ctx, &mut a, TALL, vec![Event::Text("spelling".into())]);
    assert_eq!(a.ui.backstage.as_ref().map(|b| b.find.as_str()), Some("spelling"));
    let texts = drawn(&ctx, &mut a, TALL);
    assert!(has(&texts, "Check spelling as you type"), "the setting: {texts:?}");
    assert!(texts.iter().any(|t| t == Category::Writing.label()), "under its category's name: {texts:?}");
    assert!(!has(&texts, "Reading pane") && !has(&texts, "Compose messages in HTML"), "nothing else: {texts:?}");
    // A category's name finds the category; a click on it goes there.
    if let Some(b) = a.ui.backstage.as_mut() {
        b.find = "privacy".into();
    }
    sized_frame(&ctx, &mut a, TALL, vec![]);
    let nodes = named(&ctx, &mut a, TALL);
    let chips = nodes.iter().filter(|n| n.label.as_deref() == Some(Category::Privacy.label())).count();
    assert!(chips >= 2, "in the sidebar and as a result");
    if let Some(b) = a.ui.backstage.as_mut() {
        b.find = "zzzz nothing".into();
    }
    assert!(has(&drawn(&ctx, &mut a, TALL), "No setting matches that."));
}

/// Nothing in Settings is named as Outlook's File page was, nor says the old name: Outlook only
/// as the files it writes (.pst, .msg).
#[test]
fn settings_say_no_old_names() {
    let _size = super::windows::layout::Dressed::new(TALL, "");
    let mut a = modern("promail-settings-names");
    // As the desktop app has them: the data files' folder, starting at sign-in, kept running.
    a.ui.data_folder = Some((std::path::PathBuf::from("C:\\Users\\ana\\Documents\\Promail"), true));
    a.ui.at_sign_in = Some(false);
    a.ui.keeps_running = Some(crate::KeptOnClose::Hidden);
    a.session.prefs.close_to_tray = true;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    a.act(crate::Action::Backstage(Page::Info));
    let mut all = Vec::new();
    for c in Category::ALL {
        if let Some(b) = a.ui.backstage.as_mut() {
            b.category = c;
        }
        let texts = drawn(&ctx, &mut a, TALL);
        // Its own words (the header, the sidebar, the page's name and line, About) never
        // name the old app; the cards' do only as the build renames it (`promail/rebrand*.py`).
        let own: Vec<&String> = if c == Category::About {
            texts.iter().collect()
        } else {
            texts.iter().filter(|t| *t == "Settings" || *t == c.about() || Category::ALL.iter().any(|o| o.label() == t.as_str())).collect()
        };
        assert!(own.len() > Category::ALL.len(), "{c:?}: {own:?}");
        for t in own {
            assert!(!t.contains("MailCraft"), "{c:?}: the old name in {t:?}");
        }
        all.extend(texts);
    }
    let mut wrong: Vec<&String> = Vec::new();
    for t in &all {
        let old = ["Backstage", "Outlook Options", "Trust Center", "Open & Export", "Account information", "File page", "File ›", "Ficheiro"];
        let as_file = [".pst", ".msg", "data file", "Importar do Outlook", "ficheiros .pst"];
        if old.iter().any(|o| t.contains(o)) || (t.contains("Outlook") && !as_file.iter().any(|f| t.contains(f))) {
            wrong.push(t);
        }
    }
    wrong.dedup();
    assert!(wrong.is_empty(), "named as Outlook's: {wrong:#?}");
}
