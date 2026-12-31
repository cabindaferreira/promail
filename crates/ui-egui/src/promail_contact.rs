//! Promail: the person a message is with, beside it. At rest it's a narrow strip of icons at the
//! window's end: their picture, writing to them, finding everything with them, adding them to the
//! contacts, and the other messages with them in the list on view (all, and those with
//! attachments), counted, each opening its list. Their picture, or the toolbar's button, opens
//! the strip into a small card with their name and address; it never opens by itself.
//!
//! Its words are Portuguese, as the rest of Promail's own (see `promail.rs`).

use egui::{Margin, RichText, Sense, Ui, vec2};
use promail_engine::Session;
use promail_engine::model::{EmailAddress, Summary, dates};
use serde_json::json;

use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::{Action, Dialog};

/// The strip's width, and the card's it opens into.
const STRIP: f32 = 44.0;
const WIDTH: f32 = 216.0;
/// The messages listed at most.
const SHOWN: usize = 8;

fn open_id() -> egui::Id {
    egui::Id::unique("promail-contact-open")
}

/// Whether only the strip of icons is shown.
pub fn closed(ctx: &egui::Context) -> bool {
    !ctx.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false)
}

/// The card folded into its strip (`on`), or opened.
pub fn set_closed(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(open_id(), !on));
    ctx.request_repaint();
}

/// Whether an address is one of the accounts'.
fn mine(s: &Session, email: &str) -> bool {
    s.accounts.iter().any(|a| a.config.email.eq_ignore_ascii_case(email.trim()))
}

/// Who the message is with: its sender, or for mail sent from here its first recipient.
pub fn person_of(s: &Session, m: &Summary) -> Option<EmailAddress> {
    let who = if mine(s, &m.from.email) { m.to.first().or(m.cc.first()) } else { Some(&m.from) };
    who.filter(|a| !a.email.trim().is_empty()).cloned()
}

/// Whether a message is with `email` (from them, or to or copied to them).
pub fn with(m: &Summary, email: &str) -> bool {
    let is = |a: &EmailAddress| a.email.eq_ignore_ascii_case(email);
    is(&m.from) || m.to.iter().any(is) || m.cc.iter().any(is)
}

/// The strip or the card, at the window's end beside the message, when one is open and there's
/// room for it beside the `least` the list and the message need.
pub fn panel(s: &Session, t: &Tokens, ui: &mut Ui, least: f32, busy: bool, acts: &mut Vec<Action>) {
    let ctx = ui.ctx().clone();
    let room = ui.available_width() - least;
    let Some((m, person)) = s.first_selected().and_then(|m| Some((m, person_of(s, m)?))) else { return };
    if s.prefs.classic_layout || busy || room < STRIP {
        return;
    }
    let wide = !closed(&ctx) && room >= WIDTH;
    let grown = ctx.animate_bool_with_time(egui::Id::unique("promail-contact-slide"), wide, crate::motion::NORMAL);
    // The other messages with them in the list on view, newest first.
    let mut others: Vec<&Summary> = s.list.iter().map(|o| &**o).filter(|o| o.key != m.key && with(o, &person.email)).collect();
    others.sort_by_key(|o| std::cmp::Reverse(o.when()));
    let rtl = crate::i18n::current().rtl();
    let side = if rtl { egui::Panel::left("promail-contact") } else { egui::Panel::right("promail-contact") };
    side.resizable(false).exact_size(STRIP + (WIDTH - STRIP) * grown).show_separator_line(false).frame(egui::Frame::new().fill(t.chrome)).show(
        ui,
        |ui| {
            let r = ui.max_rect();
            if !wide {
                let x = if rtl { r.left() } else { r.right() - STRIP };
                let at = egui::Rect::from_min_size(egui::pos2(x, r.top()), vec2(STRIP, r.height()));
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(at.shrink2(vec2(4.0, 6.0))));
                strip(s, t, &mut inner, &person, &others, acts);
                return;
            }
            // Laid out at its whole width from the start: it grows, its words don't wrap anew.
            let x = if rtl { r.right() - WIDTH } else { r.left() };
            let whole = egui::Rect::from_min_size(egui::pos2(x, r.top()), vec2(WIDTH, r.height()));
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(whole - Margin { left: 4, right: 8, top: 4, bottom: 8 }));
            inner.set_clip_rect(r.intersect(ui.clip_rect()));
            inner.multiply_opacity(grown);
            egui::ScrollArea::vertical().id_salt("promail-contact-scroll").show(&mut inner, |ui| {
                ui.set_width(ui.available_width());
                body(s, t, ui, &person, &others, acts);
            });
        },
    );
}

/// Their name in the address book, else as the message gives it.
fn name_of(s: &Session, person: &EmailAddress) -> String {
    let known = s.contact_by_address(&person.email).map(|c| c.name.trim()).filter(|n| !n.is_empty());
    known.map_or_else(|| person.display().to_string(), str::to_string)
}

/// What the address book has on them, a line each: their post and company, their telephones.
fn known(s: &Session, person: &EmailAddress) -> Vec<String> {
    let Some(c) = s.contact_by_address(&person.email) else { return Vec::new() };
    let job = [c.title.trim(), c.org.trim()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    std::iter::once(job).chain(c.phones.iter().take(2).map(|p| p.value.trim().to_string())).filter(|l| !l.is_empty()).collect()
}

/// What can be done with them, as `(name, icon)`: writing, finding all of it, adding them.
fn deeds(s: &Session, person: &EmailAddress) -> Vec<(&'static str, Icon)> {
    let mut all = vec![
        (crate::say("Escrever-lhe"), Icon::NewMail),
        (crate::say("Tudo com esta pessoa: mensagens, ficheiros e reuniões, em todas as caixas"), Icon::Search),
    ];
    if s.contact_by_address(&person.email).is_none() {
        all.push((crate::say("Adicionar aos contactos"), Icon::PersonAdd));
    }
    all
}

fn does(icon: Icon, person: &EmailAddress, acts: &mut Vec<Action>) {
    acts.push(match icon {
        Icon::NewMail => Action::Run("mail.new", json!({"to": person.email})),
        Icon::Search => Action::Person(person.email.clone()),
        _ => Action::Dialog(Dialog::contact_from(person)),
    });
}

/// The strip: an icon for each thing, its name on hover.
fn strip(s: &Session, t: &Tokens, ui: &mut Ui, person: &EmailAddress, others: &[&Summary], acts: &mut Vec<Action>) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    crate::widgets::named(ui, &resp, crate::say("Abrir o cartão do contacto"), true, None);
    if resp.hovered() || resp.has_focus() {
        ui.painter().circle_filled(r.center(), 18.0, t.hover);
    }
    crate::photos::avatar(ui, s, r.center(), 15.0, &person.email, &person.initials(), theme::avatar_color(&person.email, t.dark));
    let tip = std::iter::once(name_of(s, person)).chain([person.email.clone()]).chain(known(s, person)).collect::<Vec<_>>().join("\n");
    if resp.on_hover_text(tip).clicked() {
        set_closed(ui.ctx(), false);
    }
    line(ui, t);
    for (tip, icon) in deeds(s, person) {
        if strip_button(ui, t, icon, tip, 0).clicked() {
            does(icon, person, acts);
        }
    }
    let attached: Vec<&Summary> = others.iter().copied().filter(|m| m.has_attachments).collect();
    if others.is_empty() {
        return;
    }
    line(ui, t);
    for (tip, icon, items) in [(crate::say("Mensagens recentes"), Icon::Inbox, others), (crate::say("Com anexos"), Icon::Attach, &attached[..])] {
        if items.is_empty() {
            continue;
        }
        let r = strip_button(ui, t, icon, tip, items.len());
        egui::Popup::menu(&r).show(|ui| {
            ui.set_width(270.0);
            ui.label(RichText::new(tip).font(theme::semibold(crate::sizes::BODY)).color(t.text));
            ui.add_space(2.0);
            for m in items.iter().take(SHOWN) {
                row(ui, t, m, s, acts);
            }
        });
    }
}

/// A short line between the strip's groups.
fn line(ui: &mut Ui, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(vec2(36.0, 7.0), Sense::hover());
    ui.painter().hline(r.center().x - 10.0..=r.center().x + 10.0, r.center().y, egui::Stroke::new(1.0, t.border));
}

/// One of the strip's icons, with how many there are of what it opens.
fn strip_button(ui: &mut Ui, t: &Tokens, icon: Icon, tip: &str, count: usize) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(36.0, 34.0), Sense::click());
    let name = if count > 0 { format!("{tip} ({count})") } else { tip.to_string() };
    crate::widgets::named(ui, &resp, &name, true, None);
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), t.hover);
    }
    icons::paint(ui.painter(), icons::centered(r, 17.0), icon, if resp.hovered() { t.accent } else { t.dim });
    if count > 0 {
        let text = if count > 99 { "99+".to_string() } else { count.to_string() };
        let g = ui.painter().layout_no_wrap(text, theme::semibold(crate::sizes::CAPTION - 1.5), t.text);
        let at = egui::Rect::from_center_size(r.center() + vec2(9.0, -8.0), vec2((g.size().x + 6.0).max(14.0), 14.0));
        ui.painter().rect_filled(at, 7.0, t.accent_soft);
        ui.painter().galley(at.center() - g.size() / 2.0, g, t.text);
    }
    resp.on_hover_text(name)
}

/// The card: who they are in one line of picture and words, what can be done as icons, and the
/// messages with them, all or only those with attachments.
fn body(s: &Session, t: &Tokens, ui: &mut Ui, person: &EmailAddress, others: &[&Summary], acts: &mut Vec<Action>) {
    egui::Frame::new().fill(t.surface).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 2)).inner_margin(Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(8.0, 3.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::hover());
            crate::photos::avatar(ui, s, r.center(), 18.0, &person.email, &person.initials(), theme::avatar_color(&person.email, t.dark));
            let w = (ui.available_width() - 30.0).max(20.0);
            let (r, resp) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
            let name = name_of(s, person);
            let g = crate::widgets::one_line(ui, &name, theme::semibold(crate::sizes::BODY), t.text, w);
            ui.painter().galley(r.left_top() + vec2(0.0, 1.0), g, t.text);
            let g = crate::widgets::one_line(ui, &person.email, theme::regular(crate::sizes::CAPTION), t.dim, w);
            ui.painter().galley(r.left_top() + vec2(0.0, 19.0), g, t.dim);
            resp.on_hover_text(format!("{name}\n{}", person.email));
            let fold = if crate::i18n::current().rtl() { Icon::ChevronLeft } else { Icon::ChevronRight };
            if small_button(ui, t, fold, crate::say("Recolher o cartão do contacto"), 22.0).clicked() {
                set_closed(ui.ctx(), true);
            }
        });
        for l in known(s, person) {
            ui.add(egui::Label::new(RichText::new(l).color(t.dim).size(crate::sizes::CAPTION)).truncate());
        }
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (tip, icon) in deeds(s, person) {
                if small_button(ui, t, icon, tip, 32.0).clicked() {
                    does(icon, person, acts);
                }
            }
        });
    });
    if others.is_empty() {
        return;
    }
    ui.add_space(8.0);
    let attached: Vec<&Summary> = others.iter().copied().filter(|m| m.has_attachments).collect();
    egui::Frame::new().fill(t.surface).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 2)).inner_margin(Margin::same(6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let id = egui::Id::unique("promail-contact-attached");
        let mut only = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) && !attached.is_empty();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (tip, icon, n, on) in
                [(crate::say("Mensagens recentes"), Icon::Inbox, others.len(), false), (crate::say("Com anexos"), Icon::Attach, attached.len(), true)]
            {
                if n > 0 && tab(ui, t, icon, tip, n, only == on).clicked() {
                    only = on;
                    ui.data_mut(|d| d.insert_temp(id, on));
                }
            }
        });
        ui.add_space(2.0);
        for m in if only { &attached[..] } else { others }.iter().take(SHOWN) {
            row(ui, t, m, s, acts);
        }
    });
}

/// Which messages the card lists: an icon and how many.
fn tab(ui: &mut Ui, t: &Tokens, icon: Icon, tip: &str, n: usize, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(52.0, 28.0), Sense::click());
    let name = format!("{tip} ({n})");
    crate::widgets::named(ui, &resp, &name, true, Some(on));
    if on || resp.hovered() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), if on { t.accent_soft } else { t.hover });
    }
    let ink = if on { t.text } else { t.dim };
    icons::paint(ui.painter(), icons::centered(egui::Rect::from_center_size(r.center() - vec2(10.0, 0.0), vec2(16.0, 16.0)), 15.0), icon, ink);
    ui.painter().text(r.center() + vec2(4.0, 0.0), egui::Align2::LEFT_CENTER, n, theme::semibold(crate::sizes::CAPTION), ink);
    resp.on_hover_text(name)
}

/// A message on one line: its subject, and when; opened by a click.
fn row(ui: &mut Ui, t: &Tokens, m: &Summary, s: &Session, acts: &mut Vec<Action>) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), t.hover_row);
    }
    let date = ui.painter().layout_no_wrap(
        crate::i18n::date(&dates::day_short(s.clock.local_day(m.when()), &s.clock)),
        theme::regular(crate::sizes::CAPTION),
        t.dim,
    );
    let subject = if m.subject.trim().is_empty() { crate::say("(sem assunto)") } else { m.subject.trim() };
    let ink = if m.flags.seen { t.text } else { t.accent };
    let font = if m.flags.seen { theme::regular(crate::sizes::BODY - 1.0) } else { theme::semibold(crate::sizes::BODY - 1.0) };
    crate::widgets::named(ui, &resp, subject, true, None);
    let left = (w - 12.0 - date.size().x - 8.0).max(20.0);
    let words = crate::widgets::one_line(ui, subject, font, ink, left);
    ui.painter().galley(egui::pos2(r.left() + 6.0, r.center().y - words.size().y / 2.0), words, ink);
    ui.painter().galley(egui::pos2(r.right() - 6.0 - date.size().x, r.center().y - date.size().y / 2.0), date, t.dim);
    if resp.on_hover_text(subject).clicked() {
        acts.push(Action::Open(m.key.clone()));
    }
}

/// A round button with an icon, `size` across, named for a screen reader and on hover.
fn small_button(ui: &mut Ui, t: &Tokens, icon: Icon, tip: &str, size: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    crate::widgets::named(ui, &resp, tip, true, None);
    let fill = if resp.hovered() { t.accent_soft } else { t.hover };
    ui.painter().circle_filled(r.center(), size / 2.0, fill);
    icons::paint(ui.painter(), icons::centered(r, size * 0.45), icon, if size < 30.0 { t.dim } else { t.accent });
    resp.on_hover_text(tip)
}

/// The toolbar's button opening the card or folding it.
pub fn toolbar_toggle(ui: &mut Ui, t: &Tokens, away: bool) {
    // Under a page of Promail's there's no card to open or fold.
    let shut = closed(ui.ctx()) || away;
    let tip = if shut { crate::say("Mostrar o painel do contacto") } else { crate::say("Fechar o painel do contacto") };
    let (r, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    crate::widgets::named(ui, &resp, tip, !away, Some(!shut));
    if resp.hovered() && !away || !shut {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), if shut { t.hover } else { t.accent });
    }
    icons::paint(
        ui.painter(),
        icons::centered(r, 18.0),
        Icon::Person,
        if away {
            t.faint
        } else if shut {
            t.dim
        } else {
            t.on_accent
        },
    );
    if resp.on_hover_text(tip).clicked() && !away {
        set_closed(ui.ctx(), !shut);
    }
}
