//! The pages of the Home row: who's waiting for an answer, every file, what there is to pay, the
//! newsletters. Each is a heading, its tabs, and rows (or cards) with what can be done to them.

use egui::{Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use promail_engine::model::dates::{civil_from_days, today};
use promail_engine::model::{EmailAddress, Summary};
use promail_engine::{Bill, FoundFile, Newsletter, PaymentKind, Session, Waiting};
use serde_json::json;

use super::{Ask, Confirm, Page, State, totals};
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};
use crate::widgets;

const ROW: f32 = 54.0;
/// Days without an answer from which a row is told in red.
const LATE: i64 = 5;

/// "1 ficheiro", "3 ficheiros".
pub(super) fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// An amount in cents, as it's written in Angola: 1.250.000 Kz, 89,90 €.
pub(super) fn money(cents: i64, currency: &str) -> String {
    // 1.250.000,50 in Portuguese, 1,250,000.50 in English.
    let (thousands, point) = if promail_engine::model::words::portuguese() { ('.', ',') } else { (',', '.') };
    let whole = (cents / 100).to_string();
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(thousands);
        }
        out.push(c);
    }
    if cents % 100 != 0 {
        out.push_str(&format!("{point}{:02}", cents % 100));
    }
    format!(
        "{out} {}",
        match currency {
            "AOA" => "Kz",
            "EUR" => "€",
            c => c,
        }
    )
}

/// "hoje", "ontem", "16 out", with the year when it isn't this one.
pub(super) fn day(day: i64, now: i64) -> String {
    const MONTHS: [&str; 12] = ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"];
    match now - day {
        0 => return crate::say("hoje").into(),
        1 => return crate::say("ontem").into(),
        _ => {}
    }
    let (y, m, d) = civil_from_days(day);
    let month = usize::try_from(m).ok().and_then(|m| MONTHS.get(m.wrapping_sub(1))).copied().map(crate::say).unwrap_or_default();
    if y == civil_from_days(now).0 { format!("{d} {month}") } else { format!("{d} {month} {y}") }
}

fn due(day: i64, now: i64) -> String {
    match day - now {
        0 => crate::say("Vence hoje").into(),
        1 => crate::say("Vence amanhã").into(),
        n if n > 0 => crate::sayf!("Vence em {n} dias" => "Due in {n} days"),
        -1 => crate::say("Venceu ontem").into(),
        n => crate::sayf!("Venceu há {} dias" => "{} days overdue", -n),
    }
}

pub(super) fn show(s: &Session, t: &Tokens, ui: &mut Ui, st: &mut State, page: Page) {
    let look = s.look_state();
    egui::Frame::new().inner_margin(egui::Margin { left: 20, right: 20, top: 14, bottom: 0 }).show(ui, |ui| {
        let (title, about) = match page {
            Page::Waiting => (crate::say("Por responder"), crate::say("O Promail encontra sozinho o que ficou sem resposta")),
            Page::Files => (crate::say("Anexos"), crate::say("Todos os ficheiros recebidos e enviados")),
            Page::Payments => (crate::say("Pagamentos"), crate::say("Faturas e prazos encontrados nos e-mails")),
            Page::Newsletters => ("Newsletters", crate::say("Todas as listas e publicidade num só sítio")),
        };
        ui.horizontal(|ui| {
            ui.set_height(32.0);
            ui.label(RichText::new(title).font(theme::semibold(crate::sizes::SUBTITLE)).color(t.text));
            // On the right first: the words about the page have what's left.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::tiny_icon_button(ui, Icon::Close, "Close", t).clicked() {
                    st.asks.push(Ask::Run("list.filter", json!({"value": s.filter.code()})));
                    super::show_page(st, None);
                    return;
                }
                ui.add_space(4.0);
                actions(ui, t, st, page);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(about).color(t.dim)).truncate());
                });
            });
        });
        ui.add_space(8.0);
        tabs(ui, t, st, page);
        if let Some(c) = st.confirm.take() {
            st.confirm = ask_twice(ui, t, &mut st.asks, c);
        }
        if look.busy {
            let left = if look.left > 0 { crate::sayf!("A ler os e-mails: faltam {}…" => "Reading your emails: {} to go…", look.left) } else { crate::say("A ler os e-mails…").into() };
            ui.add_space(6.0);
            crate::promail_ia::working(ui, t, &left);
        }
        let d = std::mem::take(&mut st.data);
        egui::ScrollArea::vertical().id_salt(("promail-page", page, st.tab)).auto_shrink([false, false]).show(ui, |ui| {
            match page {
                Page::Waiting => waiting(s, t, ui, st, &d.on_me, &d.on_them, look.busy),
                Page::Files => files(s, t, ui, st, &d.files, look.busy),
                Page::Payments => payments(s, t, ui, st, &d.bills, look.busy),
                Page::Newsletters => newsletters(s, t, ui, st, &d.lists, look.busy),
            }
            if look.missing > 0 && page != Page::Waiting {
                ui.add_space(12.0);
                ui.label(
                    RichText::new(crate::sayf!("{} ainda não está neste computador, só no servidor: o que tem dentro não aparece aqui até ser descarregado." => "{} not on this computer yet, only on the server: what's inside doesn't appear here until downloaded.",
                        count(look.missing, crate::say("mensagem"), crate::say("mensagens"))
                    ))
                    .small()
                    .color(t.faint),
                );
            }
            ui.add_space(20.0);
            // The assistant's button floats over the corner: the last row is scrolled clear of it.
            ui.add_space(76.0);
        });
        if st.page == Some(page) && st.data.of.is_none() {
            st.data = d;
        }
    });
}

/// The page's own buttons, at its heading's end.
fn actions(ui: &mut Ui, t: &Tokens, st: &mut State, page: Page) {
    match page {
        Page::Waiting => {}
        Page::Files => {
            let n = st.chosen.len();
            let label = if n == 0 {
                crate::say("Guardar selecionados").to_string()
            } else {
                crate::sayf!("Guardar selecionados ({n})" => "Save selected ({n})")
            };
            if crate::promail_ia::button(ui, t, &label, n > 0, n > 0).clicked() {
                let mut files: Vec<_> = st.chosen.iter().cloned().collect();
                files.sort_by_key(|f| (f.0.to_id(), f.1));
                st.asks.push(Ask::SaveFiles(files));
            }
            ui.add(widgets::line_edit(&mut st.search).hint_text(crate::say("Procurar ficheiro ou pessoa")).desired_width(200.0));
        }
        Page::Payments => {
            let shown: Vec<Bill> = st.data.bills.clone();
            if crate::promail_ia::button(ui, t, crate::say("Exportar para Excel"), false, !shown.is_empty()).clicked() {
                st.asks.push(Ask::Export(shown));
            }
            let total = totals(&st.data.bills);
            if !total.is_empty() {
                ui.label(RichText::new(total).font(theme::semibold(crate::sizes::BODY)).color(t.text));
                ui.label(RichText::new(crate::say("Total por pagar:")).color(t.dim));
            }
        }
        Page::Newsletters => {
            // Those left without opening a page: many at once would open as many pages.
            let never: Vec<String> =
                st.data.lists.iter().filter(|n| n.left.is_none() && n.opened == 0 && by_itself(n)).map(|n| n.id.clone()).collect();
            if !never.is_empty() {
                let label = if never.len() == 1 {
                    crate::say("Cancelar a que nunca abre").to_string()
                } else {
                    crate::sayf!("Cancelar as {} que nunca abre" => "Cancel the {} you never open", never.len())
                };
                if crate::promail_ia::button(ui, t, &label, true, true).clicked() {
                    st.confirm = Some(Confirm {
                        text: crate::sayf!("Pedir para sair de {}? As mensagens que já recebeu ficam." => "Ask to leave {}? The messages you already have stay.", count(never.len(), crate::say("lista"), crate::say("listas"))),
                        yes: crate::say("Sim, cancelar"),
                        then: Ask::Leave(never),
                    });
                }
            }
        }
    }
}

/// A list is left by a request or a message, without a page to open.
fn by_itself(n: &Newsletter) -> bool {
    n.unsubscribe.as_deref().is_some_and(|u| n.one_click && u.starts_with("https://") || !u.to_ascii_lowercase().starts_with("http"))
}

fn ask_twice(ui: &mut Ui, t: &Tokens, asks: &mut Vec<Ask>, c: Confirm) -> Option<Confirm> {
    ui.add_space(8.0);
    let mut answer = None;
    egui::Frame::new().fill(t.accent_soft).corner_radius(crate::sizes::SURFACE_RADIUS).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new(&c.text).color(t.text));
            if crate::promail_ia::button(ui, t, c.yes, true, true).clicked() {
                answer = Some(true);
            }
            if crate::promail_ia::button(ui, t, crate::say("Não"), false, true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                answer = Some(false);
            }
        });
    });
    match answer {
        None => return Some(c),
        Some(true) => asks.push(c.then),
        Some(false) => {}
    }
    None
}

fn tabs(ui: &mut Ui, t: &Tokens, st: &mut State, page: Page) {
    let d = &st.data;
    let bills = |k: PaymentKind| d.bills.iter().filter(|b| b.state == k).count();
    let left = d.lists.iter().filter(|n| n.left.is_some()).count();
    let names: Vec<(&str, Option<usize>)> = match page {
        Page::Waiting => vec![(crate::say("Esperam por mim"), Some(d.on_me.len())), (crate::say("Espero resposta"), Some(d.on_them.len()))],
        Page::Files => vec![
            (crate::say("Todos"), None),
            ("PDF", None),
            (crate::say("Folhas de cálculo"), None),
            (crate::say("Documentos"), None),
            (crate::say("Imagens"), None),
        ],
        Page::Payments => {
            vec![
                (crate::say("Por pagar"), Some(bills(PaymentKind::ToPay))),
                (crate::say("Pagos"), Some(bills(PaymentKind::Paid))),
                (crate::say("Recebidos"), Some(bills(PaymentKind::Received))),
            ]
        }
        Page::Newsletters => vec![(crate::say("Ativas"), Some(d.lists.len() - left)), (crate::say("Canceladas"), Some(left))],
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (i, (name, n)) in names.into_iter().enumerate() {
            let on = st.tab == i;
            let text = n.filter(|n| *n > 0).map_or_else(|| name.to_string(), |n| format!("{name} ({n})"));
            let g = ui.painter().layout_no_wrap(text.clone(), theme::semibold(crate::sizes::BODY), if on { t.on_accent } else { t.dim });
            let (r, resp) = ui.allocate_exact_size(g.size() + vec2(20.0, 10.0), Sense::click());
            widgets::named(ui, &resp, &text, true, Some(on));
            if on || resp.hovered() {
                ui.painter().rect_filled(r, crate::promail_style::RADIUS, if on { t.accent } else { t.hover });
            }
            ui.painter().galley(r.center() - g.size() / 2.0, g, t.text);
            if resp.clicked() {
                st.tab = i;
            }
        }
    });
    ui.add_space(8.0);
    line(ui, t);
}

fn line(ui: &Ui, t: &Tokens) {
    let r = ui.available_rect_before_wrap();
    ui.painter().hline(r.x_range(), r.top(), Stroke::new(1.0, t.border));
}

fn nothing(ui: &mut Ui, t: &Tokens, busy: bool, what: &str) {
    if busy {
        return;
    }
    ui.add_space(48.0);
    ui.vertical_centered(|ui| ui.label(RichText::new(what).color(t.dim)));
}

/// A row: who (with their picture, or `icon`), what, something on the right of it (`side`, its
/// colour), and its buttons, the last at the end. Whether the row itself was clicked.
struct Row<'a> {
    who: &'a str,
    email: &'a str,
    initials: String,
    icon: Option<Icon>,
    what: &'a str,
    middle: (String, Color32),
    side: (String, Color32),
}

fn row(s: &Session, t: &Tokens, ui: &mut Ui, w: &Row<'_>, buttons: impl FnOnce(&mut Ui)) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if !ui.is_rect_visible(r) {
        return resp.clicked();
    }
    widgets::named(ui, &resp, &format!("{}, {}, {}, {}", w.who, w.what, w.middle.0, w.side.0), true, None);
    if resp.contains_pointer() {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), t.hover);
    }
    // The buttons first: the words have the room they leave.
    let mut end = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(6.0, 0.0))).layout(Layout::right_to_left(Align::Center)));
    end.spacing_mut().item_spacing.x = 8.0;
    buttons(&mut end);
    let right = end.min_rect().left() - 14.0;
    let p = ui.painter();
    let mid = r.center().y;
    match w.icon {
        Some(i) => icons::paint(p, Rect::from_center_size(pos2(r.left() + 20.0, mid), vec2(20.0, 20.0)), i, t.text),
        None => crate::photos::avatar(ui, s, pos2(r.left() + 22.0, mid), 16.0, w.email, &w.initials, theme::avatar_color(w.email, t.dark)),
    }
    let at = r.left() + 50.0;
    let room = (right - at).max(60.0);
    let wide = room > 420.0;
    let font = theme::regular(crate::sizes::BODY);
    let (mw, sw) = (if w.middle.0.is_empty() { 0.0 } else { 110.0 }, if w.side.0.is_empty() { 0.0 } else { 124.0 });
    let text = |text: &str, font: egui::FontId, color: Color32, x: f32, y: f32, w: f32| {
        let g = widgets::one_line(ui, text, font, color, w);
        p.galley(pos2(x, y - g.size().y / 2.0), g, color);
    };
    if wide {
        let name = (room * 0.26).clamp(110.0, 230.0);
        text(w.who, theme::semibold(crate::sizes::BODY), t.text, at, mid, name - 12.0);
        text(w.what, font.clone(), t.text, at + name, mid, room - name - mw - sw - 12.0);
        if mw > 0.0 {
            p.text(pos2(right - sw - 14.0, mid), Align2::RIGHT_CENTER, &w.middle.0, theme::semibold(crate::sizes::BODY), w.middle.1);
        }
        text(&w.side.0, font, w.side.1, right - sw, mid, sw);
    } else {
        // Two lines where one doesn't hold it all.
        let under = [w.middle.0.as_str(), w.side.0.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        text(&format!("{} · {}", w.who, w.what), theme::semibold(crate::sizes::BODY), t.text, at, mid - 9.0, room);
        text(&under, font, w.side.1, at, mid + 9.0, room);
    }
    p.hline(r.x_range(), r.bottom(), Stroke::new(1.0, t.border));
    resp.on_hover_text(w.email).clicked()
}

fn name(a: &EmailAddress) -> &str {
    if a.name.trim().is_empty() { &a.email } else { &a.name }
}

fn subject(m: &Summary) -> &str {
    if m.subject.trim().is_empty() { crate::say("(sem assunto)") } else { &m.subject }
}

fn waiting(s: &Session, t: &Tokens, ui: &mut Ui, st: &mut State, on_me: &[Waiting], on_them: &[Waiting], busy: bool) {
    let mine = st.tab == 0;
    let list = if mine { on_me } else { on_them };
    if list.is_empty() {
        return nothing(
            ui,
            t,
            busy,
            if mine {
                crate::say("Ninguém está à espera de uma resposta sua.")
            } else {
                crate::say("Não há nada enviado por si à espera de resposta.")
            },
        );
    }
    for w in list {
        let ago = match w.days {
            0 => crate::say("hoje").to_string(),
            1 => crate::say("há 1 dia").into(),
            n => crate::sayf!("há {n} dias" => "{n} days ago"),
        };
        let row_of = Row {
            who: name(&w.who),
            email: &w.who.email,
            initials: w.who.initials(),
            icon: None,
            what: subject(&w.message),
            middle: Default::default(),
            side: (ago, if w.days >= LATE { t.accent } else { t.dim }),
        };
        let key = &w.message.key;
        let asks = &mut st.asks;
        if row(s, t, ui, &row_of, |ui| {
            if crate::promail_ia::button(ui, t, crate::say("Dispensar"), false, true)
                .on_hover_text(crate::say("Não precisa de resposta: sai desta lista"))
                .clicked()
            {
                asks.push(Ask::Run("mail.notWaiting", json!({"key": key.to_id()})));
            }
            if mine && crate::promail_ia::button(ui, t, crate::say("Responder"), false, true).clicked() {
                asks.push(Ask::Reply(key.clone()));
            }
            if !mine
                && crate::promail_ia::button(ui, t, crate::say("Lembrar"), false, true)
                    .on_hover_text(crate::say("Prepara um lembrete, para rever e enviar"))
                    .clicked()
            {
                asks.push(Ask::Run("mail.remind", json!({"key": key.to_id()})));
            }
        }) {
            st.asks.push(Ask::Open(key.clone(), None));
        }
    }
}

/// Which tab a file is under, and how it's drawn.
fn kind(f: &FoundFile, t: &Tokens) -> (usize, Icon, Color32) {
    let ext = f.file.name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let mime = f.file.mime.to_ascii_lowercase();
    let c = |light: [u8; 3], dark: [u8; 3]| {
        let [r, g, b] = if t.dark { dark } else { light };
        Color32::from_rgb(r, g, b)
    };
    match ext.as_str() {
        "pdf" => (1, Icon::File, c([0xb9, 0x1c, 0x1c], [0xf8, 0x71, 0x71])),
        "xls" | "xlsx" | "xlsm" | "ods" | "csv" => (2, Icon::File, c([0x15, 0x80, 0x3d], [0x4a, 0xde, 0x80])),
        "doc" | "docx" | "odt" | "rtf" | "txt" | "ppt" | "pptx" | "odp" => (3, Icon::File, c([0x1d, 0x4e, 0xd8], [0x93, 0xc5, 0xfd])),
        _ if mime.starts_with("image/") => (4, Icon::Image, t.dim),
        _ if mime == "application/pdf" => (1, Icon::File, c([0xb9, 0x1c, 0x1c], [0xf8, 0x71, 0x71])),
        _ => (0, Icon::Attach, t.dim),
    }
}

fn files(s: &Session, t: &Tokens, ui: &mut Ui, st: &mut State, all: &[FoundFile], busy: bool) {
    let sought = st.search.trim().to_lowercase();
    let shown: Vec<&FoundFile> = all
        .iter()
        .filter(|f| st.tab == 0 || kind(f, t).0 == st.tab)
        .filter(|f| {
            let m = &f.message;
            sought.is_empty() || [&f.file.name, &m.from.name, &m.from.email, &m.subject].iter().any(|x| x.to_lowercase().contains(&sought))
        })
        .collect();
    if shown.is_empty() {
        return nothing(
            ui,
            t,
            busy,
            if sought.is_empty() {
                crate::say("Não há ficheiros deste tipo nos seus e-mails.")
            } else {
                crate::say("Nenhum ficheiro com esse nome ou dessa pessoa.")
            },
        );
    }
    ui.add_space(14.0);
    let now = today(&s.clock);
    let gap = 14.0;
    let across = ((ui.available_width() + gap) / (190.0 + gap)).floor().max(1.0);
    let width = ((ui.available_width() + gap) / across - gap).floor().min(240.0);
    let height = 158.0;
    ui.spacing_mut().item_spacing = vec2(gap, gap);
    for line in shown.chunks(across as usize) {
        let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // Thousands of files: only the cards in sight are drawn.
        if !ui.is_rect_visible(whole) {
            continue;
        }
        for (i, f) in line.iter().enumerate() {
            let r = Rect::from_min_size(whole.min + vec2(i as f32 * (width + gap), 0.0), vec2(width, height));
            card(t, ui, st, f, r, now);
        }
    }
}

fn card(t: &Tokens, ui: &mut Ui, st: &mut State, f: &FoundFile, r: Rect, now: i64) {
    let id = (f.message.key.clone(), f.file.index);
    let resp = ui.interact(r, ui.scope_id().with(("file", &id)), Sense::click());
    let from = if f.mine { crate::say("Enviado por si") } else { name(&f.message.from) };
    widgets::named(ui, &resp, &format!("{}, {from}", f.file.name), true, None);
    let chosen = st.chosen.contains(&id);
    let radius = crate::sizes::SURFACE_RADIUS;
    let top = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 86.0));
    let p = ui.painter();
    p.rect_filled(r, radius, if resp.contains_pointer() { t.hover } else { t.surface });
    p.rect_filled(top, egui::CornerRadius { nw: radius, ne: radius, sw: 0, se: 0 }, t.chrome);
    let edge = if chosen { Stroke::new(2.0, t.accent) } else { Stroke::new(1.0, t.border) };
    p.rect_stroke(r, radius, edge, egui::StrokeKind::Inside);
    let (_, icon, color) = kind(f, t);
    icons::paint(p, Rect::from_center_size(top.center(), vec2(34.0, 34.0)), icon, color);
    let when = day(f.message.when().div_euclid(86_400), now);
    let small = theme::regular(crate::sizes::CAPTION);
    for (text, font, color, y) in [
        (f.file.name.as_str(), theme::semibold(crate::sizes::BODY), t.text, 102.0),
        (from, small.clone(), t.dim, 122.0),
        (&format!("{when} · {}", widgets::human_size(f.file.size)), small, t.faint, 140.0),
    ] {
        let g = widgets::one_line(ui, text, font, color, r.width() - 22.0);
        p.galley(pos2(r.left() + 11.0, r.top() + y - g.size().y / 2.0), g, color);
    }
    // Its tick, over the card, which opens it.
    let tick = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(20.0, 20.0));
    let ticked = ui.interact(tick, ui.scope_id().with(("tick", &id)), Sense::click());
    widgets::named(ui, &ticked, &crate::sayf!("Selecionar {}" => "Select {}", f.file.name), true, Some(chosen));
    if chosen || resp.contains_pointer() || ticked.has_focus() {
        let p = ui.painter();
        p.rect(
            tick,
            4.0,
            if chosen { t.accent } else { t.surface },
            Stroke::new(1.0, if chosen { t.accent } else { t.dim }),
            egui::StrokeKind::Inside,
        );
        if chosen {
            icons::paint(p, tick.shrink(3.0), Icon::Done, t.on_accent);
        }
    }
    if ticked.clicked() {
        if !st.chosen.remove(&id) {
            st.chosen.insert(id);
        }
    } else if resp.on_hover_text(format!("{}\n{}", f.file.name, subject(&f.message))).clicked() {
        st.asks.push(Ask::Open(id.0, Some(id.1)));
    }
}

fn payments(s: &Session, t: &Tokens, ui: &mut Ui, st: &mut State, all: &[Bill], busy: bool) {
    let state = [PaymentKind::ToPay, PaymentKind::Paid, PaymentKind::Received].get(st.tab).copied().unwrap_or(PaymentKind::ToPay);
    let mut shown: Vec<&Bill> = all.iter().filter(|b| b.state == state).collect();
    if shown.is_empty() {
        return nothing(
            ui,
            t,
            busy,
            match state {
                PaymentKind::ToPay => crate::say("Não encontrei nada por pagar nos seus e-mails."),
                PaymentKind::Paid => crate::say("Ainda não há pagamentos marcados como pagos."),
                PaymentKind::Received => crate::say("Não encontrei comprovativos de pagamentos recebidos."),
            },
        );
    }
    let now = today(&s.clock);
    if state == PaymentKind::ToPay {
        // What's due first (what gives no date after, the newest first).
        shown.sort_by_key(|b| b.payment.due.unwrap_or(i64::MAX));
        for b in shown.iter().filter(|b| b.iban_was.is_some()) {
            ui.add_space(8.0);
            egui::Frame::new().fill(t.accent_soft).corner_radius(crate::sizes::SURFACE_RADIUS).inner_margin(egui::Margin::symmetric(12, 9)).show(
                ui,
                |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        icons::paint(ui.painter(), r, Icon::Warning, t.accent);
                        ui.label(RichText::new(crate::say("Aviso:")).font(theme::semibold(crate::sizes::BODY)).color(t.text));
                        ui.label(
                            RichText::new(crate::sayf!("o IBAN de {} mudou desde a última fatura. Confirme por telefone antes de pagar." => "{}'s IBAN has changed since the last invoice. Confirm by phone before paying.",
                                name(&b.message.from)
                            ))
                            .color(t.text),
                        );
                    });
                },
            );
        }
        ui.add_space(4.0);
    }
    for b in shown {
        let side = match (state, b.payment.due) {
            (PaymentKind::ToPay, Some(d)) => (due(d, now), if d - now <= 3 { t.accent } else { t.dim }),
            _ => (day(s.clock.local_day(b.message.when()), now), t.dim),
        };
        let row_of = Row {
            who: name(&b.message.from),
            email: &b.message.from.email,
            initials: String::new(),
            icon: Some(Icon::Payments),
            what: subject(&b.message),
            middle: (b.payment.amount.map_or_else(|| crate::say("sem valor").into(), |(c, cur)| money(c, cur)), t.text),
            side,
        };
        let asks = &mut st.asks;
        if row(s, t, ui, &row_of, |ui| {
            let more = widgets::icon_more(ui, "More actions", t);
            egui::Popup::menu(&more).show(|ui| {
                if ui.button(crate::say("Não é um pagamento")).on_hover_text(crate::say("Tira-o desta página")).clicked() {
                    asks.push(Ask::Run("payment.mark", json!({"id": b.id, "notAPayment": true})));
                    ui.close();
                }
            });
            match state {
                PaymentKind::ToPay => {
                    if crate::promail_ia::button(ui, t, crate::say("Marcar pago"), false, true).clicked() {
                        asks.push(Ask::Run("payment.mark", json!({"id": b.id, "paid": true})));
                    }
                    if let Some(iban) = b.payment.ibans.first()
                        && crate::promail_ia::button(ui, t, crate::say("Copiar IBAN"), false, true).on_hover_text(iban).clicked()
                    {
                        ui.ctx().copy_text(iban.clone());
                    }
                }
                PaymentKind::Paid => {
                    if crate::promail_ia::button(ui, t, crate::say("Ainda por pagar"), false, true).clicked() {
                        asks.push(Ask::Run("payment.mark", json!({"id": b.id, "paid": false})));
                    }
                }
                PaymentKind::Received => {}
            }
        }) {
            st.asks.push(Ask::Open(b.message.key.clone(), None));
        }
    }
    ui.add_space(10.0);
    ui.label(RichText::new(crate::say("Encontrado no texto dos e-mails e dos PDF. Uma fatura digitalizada (fotografia) pode não aparecer: confirme sempre os valores no documento.")).small().color(t.faint));
}

fn newsletters(s: &Session, t: &Tokens, ui: &mut Ui, st: &mut State, all: &[Newsletter], busy: bool) {
    let left = st.tab == 1;
    let shown: Vec<&Newsletter> = all.iter().filter(|n| n.left.is_some() == left).collect();
    if shown.is_empty() {
        return nothing(
            ui,
            t,
            busy,
            if left { crate::say("Ainda não cancelou nenhuma lista.") } else { crate::say("Não recebeu newsletters nos últimos três meses.") },
        );
    }
    let now = today(&s.clock);
    for n in shown {
        let often = match n.per_month.round() as i64 {
            0 | 1 => crate::say("1 por mês").to_string(),
            m => crate::sayf!("{m} por mês" => "{m} a month"),
        };
        let opens = match (n.opened, n.count) {
            (0, _) => crate::say("nunca abre").to_string(),
            (o, c) if o * 4 >= c * 3 => crate::say("abre quase sempre").into(),
            (o, c) => crate::sayf!("abre 1 em cada {}" => "1 in {} opened", (c as f32 / o as f32).round().max(2.0)),
        };
        let row_of = Row {
            who: name(&n.from),
            email: &n.from.email,
            initials: n.from.initials(),
            icon: None,
            what: subject(&n.newest),
            middle: (often, t.dim),
            side: match n.left {
                Some(at) => (crate::sayf!("cancelada {}" => "cancelled {}", day(s.clock.local_day(at), now)), t.dim),
                None => (opens, t.dim),
            },
        };
        let (asks, confirm) = (&mut st.asks, &mut st.confirm);
        if row(s, t, ui, &row_of, |ui| {
            if crate::promail_ia::button(ui, t, crate::say("Apagar todas"), false, true).clicked() {
                *confirm = Some(Confirm {
                    text: crate::sayf!("Apagar {} de {}? Vão para os Itens eliminados." => "Delete {} from {}? They go to Deleted Items.", count(n.count, crate::say("mensagem"), crate::say("mensagens")), name(&n.from)),
                    yes: crate::say("Sim, apagar"),
                    then: Ask::Run("newsletter.delete", json!({"id": n.id})),
                });
            }
            if left {
                if crate::promail_ia::button(ui, t, crate::say("Continua a chegar"), false, true)
                    .on_hover_text(crate::say("Volta às ativas, para cancelar outra vez"))
                    .clicked()
                {
                    asks.push(Ask::Run("newsletter.undoCancel", json!({"id": n.id})));
                }
            } else {
                let tip = match &n.unsubscribe {
                    None => crate::say("Esta lista não diz como sair dela"),
                    Some(_) if by_itself(n) => crate::say("Pede para sair desta lista"),
                    Some(_) => crate::say("Abre a página desta lista, para confirmar lá a saída"),
                };
                if crate::promail_ia::button(ui, t, crate::say("Cancelar"), false, n.unsubscribe.is_some())
                    .on_hover_text(tip)
                    .on_disabled_hover_text(tip)
                    .clicked()
                {
                    asks.push(Ask::Leave(vec![n.id.clone()]));
                }
            }
        }) {
            st.asks.push(Ask::Open(n.newest.key.clone(), None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_and_days_are_written_as_here() {
        assert_eq!(money(125_000_000, "AOA"), "1.250.000 Kz");
        assert_eq!(money(8_990, "EUR"), "89,90 €");
        assert_eq!(money(50, "USD"), "0,50 USD");
        let now = promail_engine::model::dates::days_from_civil(2026, 10, 14);
        assert_eq!((day(now, now), day(now - 1, now), day(now - 7, now)), ("hoje".into(), "ontem".into(), "7 out".into()));
        assert_eq!(day(now - 365, now), "14 out 2025");
        assert_eq!((due(now + 2, now), due(now, now), due(now - 3, now)), ("Vence em 2 dias".into(), "Vence hoje".into(), "Venceu há 3 dias".into()));
    }
}
