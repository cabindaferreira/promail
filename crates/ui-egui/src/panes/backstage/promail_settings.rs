//! Promail's Settings, in its modern layout: a header with the way back to the mail, a sidebar
//! of categories (each an icon and a name) under a search that finds single settings, and the
//! category's cards. The cards are the ones the classic layout's File page draws (Info's, Open &
//! Export's, Options' and About's), set out by subject instead of by Outlook's pages.
//!
//! A part of the settings added later goes in by naming its card in [`cards`] (searched, a
//! setting at a time) or in [`page`] (drawn as it is).

use super::options::{Card, agents, calendar, general, inbox, mail, promail_ia, safety};
use super::*;

/// The categories of Settings, top to bottom in the sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    Accounts,
    General,
    Appearance,
    Notifications,
    Mail,
    Writing,
    Calendar,
    Contacts,
    Privacy,
    Ai,
    Chat,
    Data,
    Updates,
    About,
}

impl Category {
    pub const ALL: [Category; 14] = [
        Category::Accounts,
        Category::General,
        Category::Appearance,
        Category::Notifications,
        Category::Mail,
        Category::Writing,
        Category::Calendar,
        Category::Contacts,
        Category::Privacy,
        Category::Ai,
        Category::Chat,
        Category::Data,
        Category::Updates,
        Category::About,
    ];

    /// Its name, in the interface's language.
    pub fn label(self) -> &'static str {
        match self {
            Category::Accounts => tl!("Accounts"),
            Category::General => tl!("General"),
            Category::Appearance => tl!("Appearance"),
            Category::Notifications => tl!("Notifications"),
            Category::Mail => tl!("Mail"),
            Category::Writing => tl!("Writing and signatures"),
            Category::Calendar => tl!("Calendar"),
            Category::Contacts => tl!("Contacts"),
            Category::Privacy => tl!("Privacy and safety"),
            Category::Ai => tl!("AI and agents"),
            Category::Chat => tl!("Chat"),
            Category::Data => tl!("Data"),
            Category::Updates => tl!("Updates"),
            Category::About => tl!("About Promail"),
        }
    }

    /// The line under its name at the top of its page.
    pub(crate) fn about(self) -> &'static str {
        match self {
            Category::Accounts => tl!("Your email accounts: sign-in, servers, automatic replies, storage, rules and security"),
            Category::General => tl!("Dates and time, language, and how the app starts and closes"),
            Category::Appearance => tl!("Theme, colours, text size and layout"),
            Category::Notifications => tl!("How new mail is announced"),
            Category::Mail => tl!("Reading, the message list, the Inbox and checking for new mail"),
            Category::Writing => tl!("Writing messages, spelling, fonts and signatures"),
            Category::Calendar => tl!("Work week and hours, reminders and online meetings"),
            Category::Contacts => tl!("How the people you write to are shown"),
            Category::Privacy => tl!("Pictures from the web, links, blocked and safe senders"),
            Category::Ai => tl!("The built-in assistant and the AI apps that can use your mail"),
            // Promail's own words (Portuguese, as the Chat module's).
            Category::Chat => crate::say("O serviço de mensagens do módulo Chat"),
            Category::Data => tl!("Backups, importing and exporting, data files and where they are kept"),
            Category::Updates => tl!("New versions of Promail, found and installed for you"),
            Category::About => "",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Category::Accounts => Icon::Account,
            Category::General => Icon::Gear,
            Category::Appearance => Icon::Palette,
            Category::Notifications => Icon::Bell,
            Category::Mail => Icon::Unread,
            Category::Writing => Icon::Signature,
            Category::Calendar => Icon::Calendar,
            Category::Contacts => Icon::AddressBook,
            Category::Privacy => Icon::Shield,
            Category::Ai => Icon::Sparkles,
            Category::Chat => Icon::Chat,
            Category::Data => Icon::Database,
            Category::Updates => Icon::Update,
            Category::About => Icon::Info,
        }
    }

    /// Whether a line sets it apart from the one before it in the sidebar (the account; the app;
    /// what's written and kept; safety and AI; data and the app itself).
    fn starts_group(self) -> bool {
        matches!(self, Category::General | Category::Mail | Category::Privacy | Category::Data)
    }

    /// Where a page of the classic File page, and a part of its Options, are here.
    pub fn of(page: Page, section: Section) -> Category {
        match page {
            Page::Info => Category::Accounts,
            Page::Open => Category::Data,
            Page::About => Category::About,
            Page::Options => match section {
                Section::General => Category::General,
                Section::Mail => Category::Mail,
                Section::Calendar => Category::Calendar,
                Section::DataFiles => Category::Data,
                Section::Safety => Category::Privacy,
                Section::Agents => Category::Ai,
            },
        }
    }
}

/// The cards of a category that are settings, searched a setting at a time.
fn cards(c: Category) -> &'static [Card] {
    match c {
        Category::General => &[general::general, performance],
        Category::Appearance => &[general::appearance, general::transitions],
        Category::Notifications => &[|s, st, ui, acts| inbox::notifications(s, &st.tokens, ui, acts)],
        Category::Mail => &[
            |s, st, ui, acts| mail::reading(s, &st.tokens, ui, acts),
            |s, st, ui, acts| inbox::inbox(s, &st.tokens, ui, acts),
            |s, st, ui, acts| mail::checking(s, &st.tokens, ui, acts),
            |s, st, ui, acts| mail::kept(s, &st.tokens, ui, acts),
        ],
        Category::Writing => &[|s, st, ui, acts| mail::writing(s, &st.tokens, ui, acts), signatures],
        Category::Calendar => &[|s, st, ui, acts| calendar::calendar(s, &st.tokens, ui, acts), super::meetings::meetings],
        Category::Contacts => &[general::photos],
        Category::Privacy => &[
            |s, st, ui, acts| safety::safety(s, &st.tokens, ui, acts),
            |s, st, ui, acts| safety::senders(s, &st.tokens, ui, acts),
            |s, st, ui, acts| safety::privacy(s, &st.tokens, ui, acts),
        ],
        Category::Ai => &[|s, st, ui, acts| promail_ia::card_ai(s, &st.tokens, ui, acts), |s, st, ui, acts| agents::agents(s, &st.tokens, ui, acts)],
        Category::Chat => &[chat],
        Category::Data => &[general::data_files],
        Category::Updates => &[general::updates],
        Category::Accounts | Category::About => &[],
    }
}

/// The messaging service the Chat module opens, or an address of one's own: the organisation's
/// when it set one, locked when it locked it. Promail's own words, in Portuguese. Typed in, it's kept when the field is
/// left or Enter is pressed.
pub(super) fn chat(s: &Session, st: &UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let locked = s.setting_locked("chat_url");
    let about = crate::say("O endereço da página dele: Mattermost, Rocket.Chat, Zulip, Nextcloud Talk, Campfire ou outro que se use no navegador.");
    let said = if locked { format!("{about} · {}", tl!("Set by your organisation")) } else { about.to_string() };
    if !locked {
        card(
            ui,
            &t,
            crate::say("Serviço de mensagens"),
            Some(crate::say("Abre no módulo Chat, com a sua conta. O Promail não vê as conversas nem a palavra-passe")),
            |ui| {
                crate::promail_chat::services(s, ui, &t, acts);
            },
        );
    }
    card(ui, &t, crate::say("O chat da sua empresa"), Some(crate::say("Cada empresa usa o chat interno que preferir")), |ui| {
        options::setting(ui, &t, true, crate::say("Endereço do chat"), Some(&said), |ui| {
            let id = egui::Id::unique("promail-chat-url-edit");
            let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| s.prefs.chat_url.clone());
            let r = ui.add_enabled(!locked, crate::widgets::line_edit(&mut text).desired_width(280.0).hint_text("https://…"));
            let done = r.lost_focus() && text.trim() != s.prefs.chat_url;
            if r.has_focus() || r.changed() {
                ui.data_mut(|d| d.insert_temp(id, text.clone()));
            } else {
                ui.data_mut(|d| d.remove::<String>(id));
            }
            if done {
                acts.push(Action::Run("chat.url", json!({"url": text.trim()})));
            }
        });
    });
}

/// How much of the computer Promail takes: by what the computer has (recommended), or chosen;
/// what was found of the computer said under it. Promail's own words, in Portuguese.
pub(super) fn performance(s: &Session, st: &UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let locked = s.setting_locked("performance");
    let now = promail_engine::model::load::Tier::parse(&s.prefs.performance).map_or("auto", |t| t.code());
    let found = match s.machine() {
        Some(m) => crate::sayf!("{}: modo {}" => "{}: {} mode", m.said(), m.tier().name()),
        None => crate::say("Capacidade do PC ainda não detetada").to_string(),
    };
    let about = if locked { format!("{found} · {}", tl!("Set by your organisation")) } else { found };
    card(
        ui,
        &t,
        crate::say("Desempenho"),
        Some(crate::say("Quanto do PC o Promail usa: em PCs modestos gasta menos memória e processador, para não atrasar os outros programas")),
        |ui| {
            options::setting(ui, &t, true, crate::say("Desempenho"), Some(&about), |ui| {
                let choices = [
                    ("auto", crate::say("Automático (recomendado)")),
                    ("low", crate::say("Leve")),
                    ("normal", "Normal"),
                    ("high", crate::say("Máximo")),
                ];
                let shown = choices.iter().find(|(c, _)| *c == now).map_or(choices[0].1, |(_, l)| *l);
                ui.add_enabled_ui(!locked, |ui| {
                    egui::ComboBox::from_id_salt("promail-performance").selected_text(shown).show_ui(ui, |ui| {
                        for (code, label) in choices {
                            if ui.selectable_label(code == now, label).clicked() && code != now {
                                acts.push(Action::Run("view.performance", json!({"value": code})));
                            }
                        }
                    });
                });
            });
            // What draws the window: from the next start.
            let drawn = if s.prefs.renderer.is_empty() { "auto" } else { s.prefs.renderer.as_str() };
            options::setting(
                ui,
                &t,
                false,
                crate::say("Desenho da janela"),
                Some(crate::say("Aplica-se quando o Promail for aberto de novo")),
                |ui| {
                    let choices = [
                        ("auto", crate::say("Automático (recomendado)")),
                        ("dx12", crate::say("Placa gráfica (DirectX 12)")),
                        ("cpu", crate::say("Processador (sem placa, rápido)")),
                        ("gl", crate::say("Placa gráfica antiga (OpenGL)")),
                        ("warp", crate::say("Processador pelo Windows (WARP, lento)")),
                    ];
                    let shown = choices.iter().find(|(c, _)| *c == drawn).map_or(choices[0].1, |(_, l)| *l);
                    egui::ComboBox::from_id_salt("promail-renderer").selected_text(shown).show_ui(ui, |ui| {
                        for (code, label) in choices {
                            if ui.selectable_label(code == drawn, label).clicked() && code != drawn {
                                acts.push(Action::Run("view.renderer", json!({"value": code})));
                            }
                        }
                    });
                },
            );
        },
    );
}

/// Each account's signature, a button away (the editor has the templates).
fn signatures(s: &Session, st: &UiState, ui: &mut Ui, acts: &mut Vec<Action>) {
    let t = st.tokens;
    // A company's together, each saying the one it uses.
    let sending = crate::dialogs::sending_accounts(s);
    if sending.is_empty() {
        return;
    }
    card(ui, &t, tl!("Signatures"), Some(tl!("Each account has its own, added to the messages it sends")), |ui| {
        for (i, (id, email, uses)) in sending.iter().enumerate() {
            options::setting(ui, &t, i == 0, email, Some(&crate::sayf!("Em uso: {uses}" => "In use: {uses}")), |ui| {
                if ui.button(tl!("Signature…")).clicked() {
                    acts.push(Action::EditSignature { account: id.clone(), insert: false });
                }
            });
        }
    });
}

/// The sidebar's width: room for the longest name, within what the window leaves.
fn side_width(ui: &Ui, t: &Tokens) -> f32 {
    let longest = Category::ALL
        .iter()
        .map(|c| ui.painter().layout_no_wrap(c.label().to_string(), theme::semibold(crate::sizes::BODY), t.text).size().x)
        .fold(0.0, f32::max);
    let most = (ui.available_width() * 0.34).clamp(200.0, 300.0);
    (longest.ceil() + 70.0).clamp(200.0, most)
}

/// Settings: drawn in place of the panes. Whether it was closed.
pub(super) fn show(s: &Session, st: &mut UiState, ui: &mut Ui, b: &mut Backstage, acts: &mut Vec<Action>) -> bool {
    let t = st.tokens;
    // Asked for at a page or a part of the classic Options (a menu, a link, the File tab): the
    // category it's in.
    let asked = (b.page, b.section);
    if b.synced != Some(asked) {
        b.category = Category::of(b.page, b.section);
        b.synced = Some(asked);
    }
    let mut close = false;
    egui::Panel::top("promail-settings-head")
        .exact_size(56.0)
        .show_separator_line(true)
        .frame(egui::Frame::new().fill(t.surface).inner_margin(Margin::symmetric(20, 0)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                crate::promail_logo::paint(ui.ctx(), ui.painter(), r, t.accent);
                ui.add_space(8.0);
                ui.label(RichText::new(tl!("Settings")).font(theme::semibold(crate::sizes::SUBTITLE)).color(t.text));
                ui.with_layout(crate::bidi::row_from_end(egui::Align::Center), |ui| {
                    if close_button(ui, &t).clicked() {
                        close = true;
                    }
                });
            });
        });
    let width = side_width(ui, &t);
    let side = if crate::i18n::current().rtl() { egui::Panel::right("promail-settings-side") } else { egui::Panel::left("promail-settings-side") };
    side.exact_size(width).show_separator_line(true).frame(egui::Frame::new().fill(t.surface).inner_margin(Margin::symmetric(12, 14))).show(
        ui,
        |ui| {
            search_box(ui, &t, &mut b.find);
            ui.add_space(12.0);
            egui::ScrollArea::vertical().id_salt("promail-settings-side").auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let searching = !b.find.trim().is_empty();
                for c in Category::ALL {
                    if c.starts_group() {
                        ui.add_space(6.0);
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                        ui.painter().hline(r.x_range().shrink(8.0), r.center().y, egui::Stroke::new(1.0, t.border));
                        ui.add_space(6.0);
                    }
                    if side_row(ui, &t, c, !searching && b.category == c).clicked() {
                        b.category = c;
                        b.find.clear();
                    }
                }
            });
        },
    );
    egui::CentralPanel::default().frame(egui::Frame::new().fill(t.bg)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink(false).id_salt(("promail-settings", b.category as u8)).show(ui, |ui| {
            // A column at most this wide, in the middle of the room there is.
            let room = ui.available_width();
            let wide = (room - 64.0).clamp(280.0, 820.0);
            let margin = ((room - wide) / 2.0).max(16.0);
            ui.add_space(24.0);
            ui.horizontal_top(|ui| {
                ui.add_space(margin);
                ui.vertical(|ui| {
                    ui.set_max_width(wide);
                    ui.set_width(wide);
                    if b.find.trim().is_empty() {
                        let id = egui::Id::unique(("promail-settings-page", b.category as u8));
                        crate::motion::arrive(ui, id, |ui| page(s, st, ui, b, acts));
                    } else {
                        found(s, st, ui, b, acts);
                    }
                });
            });
            ui.add_space(32.0);
        });
    });
    close
}

/// A category's page: its name and what it holds, then its cards.
fn page(s: &Session, st: &mut UiState, ui: &mut Ui, b: &mut Backstage, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let c = b.category;
    if c != Category::About {
        page_title(ui, &t, c.label(), c.about());
    }
    match c {
        Category::Accounts => info::account_cards(s, &t, st.has_files, ui, b, acts),
        Category::Data => {
            open_cards(s, &t, ui, b, acts);
            general::data_files(s, st, ui, acts);
        }
        Category::Updates => {
            crate::promail_about::frame(&t, ui, |ui| {
                crate::promail_about::updates(&t, (&st.update, &st.update_said, &s.update), ui, acts);
            });
            ui.add_space(14.0);
            general::updates(s, st, ui, acts);
        }
        Category::About => {
            // The organisation's logo (issue #245), made a texture once.
            if st.org_logo_tex.is_none()
                && let Some(img) = &st.org_logo
            {
                st.org_logo_tex = Some(ui.ctx().load_texture("organisation-logo", img.clone(), egui::TextureOptions::LINEAR));
            }
            about(s, &t, (&st.update, &st.update_said, st.org_logo_tex.as_ref()), ui, acts);
        }
        _ => {
            for card in cards(c) {
                card(s, st, ui, acts);
            }
            // What AI agents asked lately, whichever account (issue #255).
            if c == Category::Ai {
                options::agents_log(s, &t, &st.agents, ui);
            }
        }
    }
}

/// A page's name and the line about it.
fn page_title(ui: &mut Ui, t: &Tokens, name: &str, about: &str) {
    ui.label(RichText::new(name).font(theme::semibold(crate::sizes::TITLE)).color(t.text));
    if !about.is_empty() {
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(about).color(t.dim)).wrap());
    }
    ui.add_space(18.0);
}

/// A search: the categories it names, then each card with a setting it finds (only those), under
/// the name of the category it's in.
fn found(s: &Session, st: &mut UiState, ui: &mut Ui, b: &mut Backstage, acts: &mut Vec<Action>) {
    let t = st.tokens;
    let typed = b.find.trim().to_string();
    let query = typed.to_lowercase();
    page_title(ui, &t, &tf!("Results for “{query}”", query = typed), "");
    let named: Vec<Category> = Category::ALL.into_iter().filter(|c| c.label().to_lowercase().contains(&query)).collect();
    if !named.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for c in named.iter().copied() {
                if chip(ui, &t, c).clicked() {
                    b.category = c;
                    b.find.clear();
                }
            }
        });
        ui.add_space(16.0);
    }
    ui.data_mut(|d| d.insert_temp(options::find_id(), query.clone()));
    let mut any = !named.is_empty();
    for c in Category::ALL {
        let mut said = false;
        for card in cards(c) {
            // Counted in a pass that draws nothing first.
            ui.data_mut(|d| d.insert_temp(options::found_id(), 0usize));
            // (A child of its own: a scope would keep the room of what isn't found.)
            let mut unseen = ui.new_child(egui::UiBuilder::new().id_salt("counted").invisible().sizing_pass());
            card(s, st, &mut unseen, &mut Vec::new());
            if ui.data(|d| d.get_temp::<usize>(options::found_id())).unwrap_or(0) == 0 {
                continue;
            }
            any = true;
            if !said {
                said = true;
                if where_link(ui, &t, c).clicked() {
                    b.category = c;
                    b.find.clear();
                }
                ui.add_space(4.0);
            }
            card(s, st, ui, acts);
        }
    }
    ui.data_mut(|d| d.remove::<String>(options::find_id()));
    if !any {
        ui.label(RichText::new(tl!("No setting matches that.")).color(t.dim));
    }
}

/// The search at the top of the sidebar: a rounded box with a magnifier, and a way to clear it.
fn search_box(ui: &mut Ui, t: &Tokens, find: &mut String) {
    egui::Frame::new()
        .fill(t.bg)
        .stroke(egui::Stroke::new(1.0, t.border))
        .corner_radius(crate::sizes::SURFACE_RADIUS)
        .inner_margin(Margin { left: 8, right: 6, top: 3, bottom: 3 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icons::paint(ui.painter(), r, Icon::Search, t.dim);
                let clear = !find.is_empty();
                let room = ui.available_width() - if clear { 24.0 } else { 0.0 };
                let edit = widgets::line_edit(find).frame(egui::Frame::NONE).hint_text(tl!("Find a setting")).desired_width(room);
                ui.add(edit).on_hover_text(tl!("Find a setting"));
                if clear {
                    let (r, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
                    widgets::named(ui, &resp, tl!("Clear"), true, None);
                    if resp.hovered() {
                        ui.painter().circle_filled(r.center(), 10.0, t.hover_row);
                    }
                    icons::paint(ui.painter(), icons::centered(r, 12.0), Icon::Close, t.dim);
                    if resp.clicked() {
                        find.clear();
                    }
                }
            });
        });
}

/// A category in the sidebar: its icon and name, the one shown on a soft pill in the accent.
fn side_row(ui: &mut Ui, t: &Tokens, c: Category, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click());
    let label = c.label();
    widgets::named(ui, &resp, label, true, Some(on));
    if on || resp.hovered() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::SURFACE_RADIUS), if on { t.accent_soft } else { t.hover_row });
    }
    let m = crate::bidi::Mirror::new(r);
    let icon = m.rect(egui::Rect::from_center_size(r.left_center() + vec2(20.0, 0.0), vec2(18.0, 18.0)));
    icons::paint(ui.painter(), icon, c.icon(), if on { t.accent } else { t.dim });
    let font = if on { theme::semibold(crate::sizes::BODY) } else { theme::regular(crate::sizes::BODY) };
    let at = r.left() + 42.0;
    let galley = widgets::one_line(ui, label, font, t.text, r.right() - 8.0 - at);
    let elided = galley.elided;
    let x = m.start(at, galley.size().x);
    ui.painter().galley(egui::pos2(x, r.center().y - galley.size().y / 2.0), galley, t.text);
    if elided { resp.on_hover_text(label) } else { resp }
}

/// A category a search names, as a pill to go to it.
fn chip(ui: &mut Ui, t: &Tokens, c: Category) -> egui::Response {
    let label = c.label();
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::regular(crate::sizes::BODY), t.text);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 44.0, 32.0), Sense::click());
    widgets::named(ui, &resp, label, true, None);
    let fill = if resp.hovered() { t.accent_soft } else { t.surface };
    ui.painter().rect(r, 16.0, fill, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let m = crate::bidi::Mirror::new(r);
    icons::paint(ui.painter(), m.rect(egui::Rect::from_center_size(r.left_center() + vec2(18.0, 0.0), vec2(16.0, 16.0))), c.icon(), t.accent);
    let x = m.start(r.left() + 32.0, galley.size().x);
    ui.painter().galley(egui::pos2(x, r.center().y - galley.size().y / 2.0), galley, t.text);
    resp
}

/// Over the cards a search found: the category they're in, a click away.
fn where_link(ui: &mut Ui, t: &Tokens, c: Category) -> egui::Response {
    let label = c.label();
    let galley = ui.painter().layout_no_wrap(label.to_string(), theme::semibold(crate::sizes::CAPTION), t.dim);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, 20.0), Sense::click());
    widgets::named(ui, &resp, label, true, None);
    let ink = if resp.hovered() { t.accent } else { t.dim };
    let m = crate::bidi::Mirror::new(r);
    icons::paint(ui.painter(), m.rect(egui::Rect::from_center_size(r.left_center() + vec2(8.0, 0.0), vec2(14.0, 14.0))), c.icon(), ink);
    let x = m.start(r.left() + 22.0, galley.size().x);
    ui.painter().galley(egui::pos2(x, r.center().y - galley.size().y / 2.0), galley, ink);
    resp
}

/// The header's way back to the mail: a round button with a cross.
fn close_button(ui: &mut Ui, t: &Tokens) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    widgets::named(ui, &resp, tl!("Close settings"), true, None);
    if resp.hovered() || resp.has_focus() {
        ui.painter().circle_filled(r.center(), 16.0, t.hover_row);
    }
    icons::paint(ui.painter(), icons::centered(r, 18.0), Icon::Close, t.text);
    resp.on_hover_text(tl!("Close settings"))
}
