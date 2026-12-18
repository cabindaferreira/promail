//! UI tests: Promail's welcome screen offers what the classic Outlook has on this computer first.

use promail_engine::model::Security;
use promail_engine::model::outlook::{Account, Found, Kind, Server};

use super::*;

const SIZE: egui::Vec2 = egui::vec2(1280.0, 900.0);

/// The desktop as on a PC with Outlook and one IMAP account in it.
struct OutlookHere;

impl crate::Services for OutlookHere {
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
    fn outlook(&self) -> Found {
        let server = |port| Server { host: "mail.procenter.co.ao".into(), port, security: Security::Tls };
        Found {
            installed: true,
            accounts: vec![Account {
                profile: "Outlook".into(),
                kind: Kind::Imap,
                name: "Eduardo Romeu".into(),
                email: "eduardo@procenter.co.ao".into(),
                username: "eduardo@procenter.co.ao".into(),
                incoming: Some(server(993)),
                smtp: Some(server(465)),
                password: Some("segredo".into()),
            }],
        }
    }
}

fn names(ctx: &egui::Context, a: &mut MailApp) -> Vec<String> {
    for _ in 0..2 {
        sized_frame(ctx, a, SIZE, vec![]);
    }
    named(ctx, a, SIZE).into_iter().filter(|n| n.rect.is_some()).filter_map(|n| n.name().map(str::to_string)).collect()
}

/// Outlook found: importing from it comes first, adding an account second; the import lists its
/// account with its servers and kept password, and makes it a Promail account in one click.
#[test]
fn outlook_comes_first_and_its_account_comes_over() {
    let (mut a, _) = app("promail-welcome");
    a.session.accounts.clear();
    a.session.prefs.classic_layout = false;
    a.services = Box::new(OutlookHere);
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let shown = names(&ctx, &mut a);
    let at = |s: &str| shown.iter().position(|n| n == s).unwrap_or_else(|| panic!("no {s}: {shown:?}"));
    assert!(at("Importar do Microsoft Outlook") < at("Adicionar uma conta"), "Outlook first");
    click_named(&ctx, &mut a, "Importar do Microsoft Outlook");
    let drawn = {
        for _ in 0..2 {
            sized_frame(&ctx, &mut a, SIZE, vec![]);
        }
        drawn_strings(&ctx, &mut a, SIZE)
    };
    assert!(drawn.iter().any(|d| d == "eduardo@procenter.co.ao"), "{drawn:?}");
    assert!(drawn.iter().any(|d| d.contains("IMAP · mail.procenter.co.ao · palavra-passe incluída")), "{drawn:?}");
    click_named(&ctx, &mut a, "Importar (1)");
    let made = a.session.accounts.first().map(|x| &x.config).expect("the account");
    assert_eq!(
        (made.email.as_str(), made.imap.host.as_str(), made.imap.port, made.smtp.port),
        ("eduardo@procenter.co.ao", "mail.procenter.co.ao", 993, 465)
    );
    assert_eq!(made.name, "Eduardo Romeu");
}

/// No Outlook here: adding an account is the choice, with a data file a link away.
#[test]
fn without_outlook_adding_an_account_is_the_choice() {
    let (mut a, _) = app("promail-welcome-none");
    a.session.accounts.clear();
    a.session.prefs.classic_layout = false;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let shown = names(&ctx, &mut a);
    assert!(shown.iter().any(|n| n == "Adicionar uma conta") && !shown.iter().any(|n| n == "Importar do Microsoft Outlook"), "{shown:?}");
    click_named(&ctx, &mut a, "Adicionar uma conta");
    assert!(matches!(a.ui.dialog, Some(crate::Dialog::AddAccount(_))), "{:?}", a.ui.dialog.is_some());
}
