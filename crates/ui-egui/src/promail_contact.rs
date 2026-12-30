//! Promail: the person a message is with (as eM Client's contact sidebar). As a message is opened,
//! a pane slides in at the window's end, and goes again by itself; it shows who it's from (or, for mail you sent, who it went to): their
//! picture or initials, name and address, what the address book knows of them, and the other
//! messages with them in the list on view, those with attachments apart; one click writes to them,
//! finds everything with them in every mailbox, or adds them to the contacts.
//!
//! Its words are Portuguese, as the rest of Promail's own (see `promail.rs`).

use egui::{Margin, RichText, Sense, Ui, vec2};
use promail_engine::Session;
use promail_engine::model::{EmailAddress, Summary, dates};
use serde_json::json;

use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::{Action, Dialog};

/// The pane's width, and the least room it leaves the list and the message.
const WIDTH: f32 = 270.0;
/// The messages listed in each part at most.
const SHOWN: usize = 8;

/// How long the pane stays once nobody's on it, in seconds: opened with a message, and once the
/// pointer has been on it and left.
const STAYS: f64 = 6.0;
const LEAVES: f64 = 1.2;

/// The pane, from one frame to the next.
#[derive(Clone, Default)]
struct Shown {
    /// Turned off with its button or its ×: it doesn't open by itself until turned on again.
    off: bool,
    /// The message it opened for, so it opens once for each.
    of: Option<promail_engine::model::MessageKey>,
    /// When it goes by itself (`None`: it's away).
    until: Option<f64>,
}

fn shown(ctx: &egui::Context) -> Shown {
    ctx.data(|d| d.get_temp(egui::Id::unique("promail-contact-shown"))).unwrap_or_default()
}

fn keep(ctx: &egui::Context, v: Shown) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("promail-contact-shown"), v));
}

/// Whether the pane is away (gone by itself, or turned off).
pub fn closed(ctx: &egui::Context) -> bool {
    shown(ctx).until.is_none()
}

/// The pane put away for good (`on`), or opened now and by itself from now on.
pub fn set_closed(ctx: &egui::Context, on: bool) {
    let until = (!on).then(|| ctx.input(|i| i.time) + STAYS);
    keep(ctx, Shown { off: on, until, ..shown(ctx) });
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

/// The pane, at the window's end beside the message, when one is open and there's room for it
/// beside the `least` the list and the message need. It slides in when another message is opened,
/// the message making room for it, and goes by itself: a few seconds after, or soon after the
/// pointer leaves it; not while the pointer's on it, nor with a button down (what's being
/// selected or clicked would move).
pub fn panel(s: &Session, t: &Tokens, ui: &mut Ui, least: f32, busy: bool, acts: &mut Vec<Action>) {
    let ctx = ui.ctx().clone();
    let room = ui.available_rect_before_wrap();
    let mut st = shown(&ctx);
    let was = (st.of.clone(), st.until);
    let now = ctx.input(|i| i.time);
    let open = s.first_selected().and_then(|m| Some((m, person_of(s, m)?)));
    let fits = !s.prefs.classic_layout && !busy && room.width() - least >= WIDTH;
    let Some((m, person)) = open.filter(|_| fits) else {
        if st.until.take().is_some() {
            keep(&ctx, st);
        }
        return;
    };
    if st.of.as_ref() != Some(&m.key) {
        st.of = Some(m.key.clone());
        st.until = (!st.off).then_some(now + STAYS);
    }
    if st.until.is_some_and(|u| now >= u) {
        st.until = None;
    }
    let slid = ctx.animate_bool_with_time(egui::Id::unique("promail-contact-slide"), st.until.is_some(), crate::motion::NORMAL);
    if slid > 0.0 {
        let rtl = crate::i18n::current().rtl();
        let side = if rtl { egui::Panel::left("promail-contact") } else { egui::Panel::right("promail-contact") };
        let shown_at = side
            .resizable(false)
            .exact_size((WIDTH * slid).max(1.0))
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(t.chrome))
            .show(ui, |ui| {
                // Laid out at its whole width from the start: it slides, its words don't wrap anew.
                let strip = ui.max_rect();
                let left = if rtl { strip.right() - WIDTH } else { strip.left() };
                let whole = egui::Rect::from_min_size(egui::pos2(left, strip.top()), vec2(WIDTH, strip.height()));
                let within = Margin { left: 6, right: 12, top: 4, bottom: 8 };
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(whole - within));
                inner.set_clip_rect(strip.intersect(ui.clip_rect()));
                inner.multiply_opacity(slid);
                egui::ScrollArea::vertical().id_salt("promail-contact-scroll").show(&mut inner, |ui| {
                    ui.set_width(ui.available_width());
                    body(s, t, ui, m, &person, acts);
                });
            })
            .response
            .rect;
        // Its × turned it off as it was drawn.
        if shown(&ctx).off && !st.off {
            st.off = true;
            st.until = None;
        }
        let (at, down) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
        if let Some(until) = st.until {
            if at.is_some_and(|p| shown_at.contains(p)) {
                st.until = Some(now + LEAVES);
            } else if down {
                st.until = Some(until.max(now + LEAVES));
            }
        }
    }
    if let Some(u) = st.until {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((u - now).max(0.02)));
    }
    if was != (st.of.clone(), st.until) || shown(&ctx).off != st.off {
        keep(&ctx, st);
    }
}

fn body(s: &Session, t: &Tokens, ui: &mut Ui, open: &Summary, person: &EmailAddress, acts: &mut Vec<Action>) {
    let card = s.contact_by_address(&person.email);
    // The person: a card of its own.
    egui::Frame::new().fill(t.surface).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 2)).inner_margin(Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add_space(ui.available_width() - 24.0);
            if round_button(ui, t, Icon::Close, "Fechar o painel do contacto", 24.0).clicked() {
                set_closed(ui.ctx(), true);
            }
        });
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            crate::photos::avatar(ui, s, r.center(), 32.0, &person.email, &person.initials(), theme::avatar_color(&person.email, t.dark));
            ui.add_space(8.0);
            let name = card.map(|c| c.name.trim()).filter(|n| !n.is_empty()).unwrap_or_else(|| person.display());
            ui.label(RichText::new(name).font(theme::semibold(crate::sizes::BODY + 2.0)).color(t.text));
            ui.label(RichText::new(&person.email).color(t.dim).size(crate::sizes::CAPTION));
            if let Some(c) = card {
                let job = [c.title.trim(), c.org.trim()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                if !job.is_empty() {
                    ui.label(RichText::new(job).color(t.dim).size(crate::sizes::CAPTION));
                }
                for p in c.phones.iter().take(2) {
                    ui.label(RichText::new(format!("☎ {}", p.value)).color(t.dim).size(crate::sizes::CAPTION));
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                // Centred: the buttons' row as wide as they are.
                let n = if card.is_none() { 3.0 } else { 2.0 };
                ui.add_space(((ui.available_width() - n * 40.0 - (n - 1.0) * 6.0) / 2.0).max(0.0));
                if round_button(ui, t, Icon::NewMail, "Escrever-lhe", 40.0).clicked() {
                    acts.push(Action::Run("mail.new", json!({"to": person.email})));
                }
                if round_button(ui, t, Icon::Search, "Tudo com esta pessoa: mensagens, ficheiros e reuniões, em todas as caixas", 40.0).clicked() {
                    acts.push(Action::Person(person.email.clone()));
                }
                if card.is_none() && round_button(ui, t, Icon::People, "Adicionar aos contactos", 40.0).clicked() {
                    acts.push(Action::Dialog(Dialog::contact_from(person)));
                }
            });
        });
    });
    ui.add_space(10.0);
    // The other messages with them in the list on view, newest first.
    let mut others: Vec<&Summary> = s.list.iter().map(|m| &**m).filter(|m| m.key != open.key && with(m, &person.email)).collect();
    others.sort_by_key(|m| std::cmp::Reverse(m.when()));
    part(ui, t, "Mensagens recentes", others.iter().take(SHOWN).copied(), s, acts);
    let attached: Vec<&Summary> = others.iter().filter(|m| m.has_attachments).take(SHOWN).copied().collect();
    if !attached.is_empty() {
        ui.add_space(10.0);
        part(ui, t, "Com anexos", attached.into_iter(), s, acts);
    }
}

/// A part of the pane: its heading and its messages, each opened by a click.
fn part<'a>(ui: &mut Ui, t: &Tokens, heading: &str, items: impl Iterator<Item = &'a Summary>, s: &Session, acts: &mut Vec<Action>) {
    egui::Frame::new().fill(t.surface).corner_radius(f32::from(crate::sizes::SURFACE_RADIUS + 2)).inner_margin(Margin::symmetric(6, 10)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(heading).font(theme::semibold(crate::sizes::BODY)).color(t.text));
            });
            ui.add_space(4.0);
            let mut any = false;
            for m in items {
                any = true;
                row(ui, t, m, s, acts);
            }
            if !any {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Nenhuma outra mensagem nesta pasta.").color(t.faint).size(crate::sizes::CAPTION));
                });
            }
        },
    );
}

fn row(ui: &mut Ui, t: &Tokens, m: &Summary, s: &Session, acts: &mut Vec<Action>) {
    let w = ui.available_width();
    let (r, resp) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), t.hover_row);
    }
    let x = r.left() + 6.0;
    let icon_w = if m.has_attachments { 16.0 } else { 0.0 };
    let date = dates::when_text(m.when(), &s.clock);
    let date_g = ui.painter().layout_no_wrap(date, theme::regular(crate::sizes::CAPTION), t.faint);
    let subject = if m.subject.trim().is_empty() { "(sem assunto)" } else { m.subject.trim() };
    let ink = if m.flags.seen { t.text } else { t.accent };
    let font = if m.flags.seen { theme::regular(crate::sizes::BODY - 1.0) } else { theme::semibold(crate::sizes::BODY - 1.0) };
    crate::widgets::named(ui, &resp, subject, true, None);
    let sub_g = crate::widgets::one_line(ui, subject, font, ink, w - 12.0 - icon_w);
    ui.painter().galley(egui::pos2(x, r.top() + 4.0), sub_g, ink);
    ui.painter().galley(egui::pos2(x, r.top() + 22.0), date_g, t.faint);
    if m.has_attachments {
        icons::paint(ui.painter(), egui::Rect::from_min_size(egui::pos2(r.right() - 18.0, r.top() + 6.0), vec2(12.0, 12.0)), Icon::Attach, t.dim);
    }
    if resp.on_hover_text(subject).clicked() {
        acts.push(Action::Open(m.key.clone()));
    }
}

/// A round button with an icon, `size` across, named for a screen reader and on hover.
fn round_button(ui: &mut Ui, t: &Tokens, icon: Icon, tip: &str, size: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    crate::widgets::named(ui, &resp, tip, true, None);
    let fill = if resp.hovered() { t.accent_soft } else { t.hover };
    ui.painter().circle_filled(r.center(), size / 2.0, fill);
    icons::paint(ui.painter(), icons::centered(r, size * 0.45), icon, if size < 30.0 { t.dim } else { t.accent });
    resp.on_hover_text(tip)
}

/// The toolbar's button showing or closing the pane.
pub fn toolbar_toggle(ui: &mut Ui, t: &Tokens, away: bool) {
    // Under a page of Promail's there's no pane to show or put away.
    let shut = closed(ui.ctx()) || away;
    let tip = if shut { "Mostrar o painel do contacto" } else { "Fechar o painel do contacto" };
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
