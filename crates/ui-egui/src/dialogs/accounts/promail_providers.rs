//! Promail: whose email an account being added is (the company's, Gmail, Outlook or Microsoft
//! 365, Yahoo, iCloud), picked first: its servers are filled in and it's signed in to the way
//! that provider wants, in the browser where this copy can, else with an app password, said how
//! to make step by step. Promail's own words, in Portuguese.

use super::*;

/// Whose email it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailProvider {
    Company,
    Google,
    Microsoft,
    Yahoo,
    ICloud,
}

impl MailProvider {
    const ALL: [MailProvider; 5] = [MailProvider::Company, MailProvider::Google, MailProvider::Microsoft, MailProvider::Yahoo, MailProvider::ICloud];

    fn name(self) -> &'static str {
        match self {
            MailProvider::Company => crate::say("Empresa ou outro"),
            MailProvider::Google => "Gmail",
            MailProvider::Microsoft => "Outlook / Microsoft 365",
            MailProvider::Yahoo => "Yahoo",
            MailProvider::ICloud => "iCloud",
        }
    }

    /// The provider of the servers filled in (a domain of one's own can be at Google's too).
    fn of(f: &AccountForm) -> MailProvider {
        let host = f.imap_host.trim().to_ascii_lowercase();
        if f.kind == AccountKind::Graph || promail_engine::model::microsoft_consumer(&f.email) {
            MailProvider::Microsoft
        } else if !f.kind.imap_or_pop() {
            MailProvider::Company
        } else if promail_engine::model::google_mail(&f.email, &host) {
            MailProvider::Google
        } else if host == "imap.mail.yahoo.com" {
            MailProvider::Yahoo
        } else if host == "imap.mail.me.com" {
            MailProvider::ICloud
        } else {
            MailProvider::Company
        }
    }

    /// An address at the provider, to guess its servers from.
    fn example(self) -> Option<&'static str> {
        match self {
            MailProvider::Google => Some("a@gmail.com"),
            MailProvider::Yahoo => Some("a@yahoo.com"),
            MailProvider::ICloud => Some("a@icloud.com"),
            MailProvider::Company | MailProvider::Microsoft => None,
        }
    }

    /// Fill the form in for it. Its servers stay whatever address is typed then: a company's own
    /// domain can be at Google or Microsoft.
    fn choose(self, f: &mut AccountForm) {
        f.kind = if self == MailProvider::Microsoft { AccountKind::Graph } else { AccountKind::Imap };
        (f.username, f.found_for, f.found_source, f.error) = (String::new(), None, None, None);
        (f.found_caldav, f.found_carddav) = (String::new(), String::new());
        f.with_password = false;
        f.servers_edited = self.example().is_some();
        if let Some(example) = self.example() {
            let typed = std::mem::replace(&mut f.email, example.into());
            f.guess();
            f.email = typed;
        } else {
            f.guess();
        }
    }
}

/// "Que e-mail quer ligar?": the providers, the one filled in lit. Microsoft's only where this
/// copy can sign in with it: it takes no passwords, so it couldn't be added.
pub(super) fn picker(ui: &mut Ui, f: &mut AccountForm, s: &Session) {
    let microsoft = s.oauth_available.iter().any(|p| p == "microsoft");
    ui.label(RichText::new(crate::say("Que e-mail quer ligar?")).small());
    let now = MailProvider::of(f);
    ui.horizontal_wrapped(|ui| {
        for p in MailProvider::ALL.into_iter().filter(|p| *p != MailProvider::Microsoft || microsoft) {
            if ui.add(egui::Button::new(p.name()).selected(p == now)).clicked() && p != now {
                p.choose(f);
            }
        }
    });
    ui.add_space(8.0);
}

/// Whether the account is signed in to with Google in the browser: this copy can, and an app
/// password wasn't asked for instead.
pub(super) fn google_in_browser(f: &AccountForm, s: &Session) -> bool {
    !f.with_password && f.kind == AccountKind::Imap && MailProvider::of(f) == MailProvider::Google && s.oauth_available.iter().any(|p| p == "google")
}

/// Under the fields: how to sign in, for a provider that wants an app password.
pub(super) fn how_to_sign_in(ui: &mut Ui, f: &mut AccountForm, s: &Session, t: &Tokens, acts: &mut Vec<Action>) {
    let small = |text: &str| RichText::new(text).small().color(t.dim);
    if google_in_browser(f, s) {
        ui.add_space(6.0);
        ui.label(small(crate::say("A página da Google abre no navegador. O Promail não vê nem guarda a sua palavra-passe.")));
        if ui.link(RichText::new(crate::say("Prefiro usar uma palavra-passe de aplicação")).small().color(t.accent)).clicked() {
            f.with_password = true;
        }
        return;
    }
    let (steps, page): ([&str; 3], &str) = match MailProvider::of(f) {
        MailProvider::Google => (
            [
                crate::say("1. Na sua conta Google, ligue a verificação em dois passos."),
                crate::say("2. Crie uma palavra-passe de aplicação com o nome Promail."),
                crate::say("3. Copie as 16 letras e cole-as em Palavra-passe, aqui em cima."),
            ],
            // Its own link is beside Google's hint already.
            "",
        ),
        MailProvider::Yahoo => (
            [
                crate::say("1. O Yahoo não aceita a palavra-passe normal: abra a segurança da sua conta Yahoo."),
                crate::say("2. Escolha criar uma palavra-passe de aplicação, com o nome Promail."),
                crate::say("3. Copie-a e cole-a em Palavra-passe, aqui em cima."),
            ],
            "https://login.yahoo.com/account/security",
        ),
        MailProvider::ICloud => (
            [
                crate::say("1. O iCloud não aceita a palavra-passe normal: abra a sua conta Apple."),
                crate::say("2. Em Início de sessão e segurança, crie uma palavra-passe específica para apps."),
                crate::say("3. Copie-a e cole-a em Palavra-passe, aqui em cima."),
            ],
            "https://account.apple.com/account/manage",
        ),
        MailProvider::Company | MailProvider::Microsoft => return,
    };
    ui.add_space(6.0);
    for step in steps {
        ui.add(egui::Label::new(small(step)).wrap());
    }
    if !page.is_empty() && ui.link(RichText::new(crate::say("Abrir a página da conta")).small().color(t.accent)).clicked() {
        acts.push(Action::OpenUrl(page.into()));
    }
}
