//! Promail's own look ("Vermelho Procenter"): what's on filled in the app's colour, its icons in
//! red (`look/icons.rs`), and menus whose rows have an icon and their keys.

use egui::{Color32, Rect, Sense, Ui, pos2, vec2};

use crate::Icon;
use crate::theme::{self, Tokens};

/// The corners of what's filled: a tab shown, the module on view, the New button.
pub const RADIUS: f32 = 6.0;

/// The fill behind what's on, on a bar of colour `bar`, and the ink over it.
pub fn on_colors(t: &Tokens, bar: Color32) -> (Color32, Color32) {
    if bar == t.accent || bar == t.bar && t.bar != t.chrome { (t.on_bar, t.accent) } else { (t.accent, t.on_accent) }
}

/// A menu's row: its icon, its words and its keys, filled in the app's colour under the pointer.
pub fn item(ui: &mut Ui, t: &Tokens, icon: Icon, label: &str, keys: &str) -> egui::Response {
    let width = ui.available_width().clamp(248.0, 300.0);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    crate::widgets::named(ui, &resp, label, true, None);
    let on = resp.hovered() || resp.has_focus();
    if on {
        ui.painter().rect_filled(r, f32::from(crate::sizes::CONTROL_RADIUS), t.accent);
    }
    let (ink, dim) = if on { (t.on_accent, t.on_accent) } else { (t.text, t.faint) };
    crate::icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(17.0, 17.0)), icon, ink);
    let p = ui.painter();
    let keys = p.layout_no_wrap(keys.to_string(), theme::regular(crate::sizes::CAPTION), dim);
    let label = crate::widgets::one_line(ui, label, theme::regular(crate::sizes::BODY), ink, width - 54.0 - keys.size().x);
    ui.painter().galley(pos2(r.right() - 8.0 - keys.size().x, r.center().y - keys.size().y / 2.0), keys, dim);
    ui.painter().galley(pos2(r.left() + 38.0, r.center().y - label.size().y / 2.0), label, ink);
    resp
}

/// A button of the Home row: its icon and, where there's room, its name; filled while `on`.
/// `menu`: a ▾ after it. As wide as [`button_width`] says.
pub fn row_button(ui: &mut Ui, t: &Tokens, icon: Icon, label: &str, named: bool, menu: bool, enabled: bool, on: bool) -> egui::Response {
    let (fill, over) = (t.accent, t.on_accent);
    let ink = if on {
        over
    } else if enabled {
        t.text
    } else {
        t.faint
    };
    let galley = named.then(|| ui.painter().layout_no_wrap(label.to_string(), theme::regular(crate::sizes::BODY), ink));
    let width = button_width(galley.as_ref().map(|g| g.size().x), menu);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(width, 30.0), sense);
    crate::widgets::named(ui, &resp, label, enabled, on.then_some(true));
    if on {
        ui.painter().rect_filled(r.shrink2(vec2(0.0, 1.0)), RADIUS, fill);
    } else if enabled && (resp.hovered() || resp.has_focus()) {
        ui.painter().rect_filled(r.shrink2(vec2(0.0, 1.0)), RADIUS, t.hover);
    }
    let x = if galley.is_some() || menu { r.left() + 16.0 } else { r.center().x };
    crate::icons::paint(ui.painter(), Rect::from_center_size(pos2(x, r.center().y), vec2(17.0, 17.0)), icon, ink);
    if let Some(g) = galley {
        ui.painter().galley(pos2(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, ink);
    }
    if menu {
        crate::icons::paint(ui.painter(), Rect::from_center_size(pos2(r.right() - 9.0, r.center().y), vec2(9.0, 9.0)), Icon::ChevronDown, ink);
    }
    resp
}

/// How wide [`row_button`] is with its name `name` wide (`None`: without it).
pub fn button_width(name: Option<f32>, menu: bool) -> f32 {
    name.map_or(32.0, |w| w + 37.0) + if menu { 11.0 } else { 0.0 }
}
