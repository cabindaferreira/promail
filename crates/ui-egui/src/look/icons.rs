//! Icons, on a 16-unit grid: Phosphor's (https://phosphoricons.com, MIT licence), rounded strokes,
//! in the app's colour. Their lines are in `icons_phosphor.rs`, made by promail/icons/gen.py.

use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2, pos2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    NewMail,
    Delete,
    Archive,
    Junk,
    Reply,
    ReplyAll,
    Forward,
    Move,
    Read,
    Unread,
    Flag,
    Sync,
    Inbox,
    Sent,
    Drafts,
    Folder,
    Search,
    Attach,
    Gear,
    Sun,
    Moon,
    Close,
    ChevronDown,
    ChevronUp,
    /// The calendar's views: a day, five days, a week, a month, the schedule (each told apart; one
    /// glyph stood for all five).
    ViewDay,
    ViewWorkWeek,
    ViewWeek,
    ViewMonth,
    ViewSchedule,
    /// A list (People's list view; it had a phone).
    ViewList,
    /// A password shown (an eye), and hidden (the eye struck through): its field's toggle.
    Eye,
    EyeOff,
    /// High importance (an exclamation mark) and low (an arrow down): a task's or a message's
    /// priority (a star and a "!" glyph stood for it).
    Priority,
    LowPriority,
    /// Each for one thing (a clock, a person, a pencil and a star each stood for several): a
    /// reminder's bell; a meeting's length (an hourglass); Show as (a time block, part taken);
    /// changing something (a pencil on a line; the Drafts folder keeps the pencil alone); saving
    /// (a disk); a signature (a pen's line on a rule); a person added; a download (an arrow down
    /// onto a line: an update fetched, which had the Send / Receive arrows).
    Bell,
    Timer,
    Availability,
    Edit,
    Save,
    Signature,
    /// My templates (issue #327): a page, and a piece of it to put in again.
    Template,
    PersonAdd,
    Download,
    /// Work going on in the background (the Activity button): a pulse, as a heart monitor's line.
    Activity,
    ChevronRight,
    ChevronLeft,
    Star,
    Image,
    File,
    Send,
    Plus,
    Layout,
    Person,
    Warning,
    Outbox,
    Pin,
    Clock,
    Tag,
    Print,
    Back,
    Info,
    Funnel,
    Calendar,
    People,
    Phone,
    Location,
    /// A window with an arrow leaving it (pop out), and the reverse (pop in).
    PopOut,
    PopIn,
    /// The message editor's ribbon.
    ListBullet,
    ListNumber,
    AlignLeft,
    AlignCenter,
    AlignRight,
    IndentMore,
    IndentLess,
    Link,
    ClearFormat,
    AddressBook,
    /// A sticky note (Notes).
    Note,
    /// A box with a tick, and lines beside it (Tasks).
    Task,
    /// Two chevrons running ahead (Quick Steps: several things in one go).
    Steps,
    /// Three lines, and an arrow leading off from them (Rules: mail sorted as it comes).
    Rules,
    /// A padlock (encrypted mail).
    Lock,
    /// A rosette with a tick (signed mail).
    Seal,
    /// A tick on its own (a follow-up marked complete).
    Done,
    /// A smiling face (reactions).
    Smile,
    /// Two speech bubbles, one behind the other (messages grouped by conversation).
    Conversation,
    /// A box with lines of text in it (a line of each message shown in the list).
    Preview,
    /// Rows packed close (a compact list).
    Compact,
    /// An arrow up beside an arrow down (the order a list is sorted in).
    Sort,
    /// Angle brackets around a slash (a message's source).
    Source,
    /// Two rows of squares (the classic ribbon's big buttons).
    Ribbon,
    /// Three lines: the menu.
    Menu,
    /// A question mark in a circle: help.
    Help,
    /// Sparkles: the Assistant (AI).
    Sparkles,
    /// Sliders: how tightly lists sit.
    Density,
    /// A painter's palette: how the window looks.
    Palette,
    /// A shield with a tick: privacy and security.
    Shield,
    /// A stack of disks: data kept, imported and exported.
    Database,
    /// A person in a circle: an account.
    Account,
    /// An arrow up in a circle: updates.
    Update,
    /// Promail's Chat.
    Chat,
    /// A chat message read (two ticks).
    CheckCheck,
    /// Promail's own functions in the Home tab: a conversation summed up, a message translated,
    /// read aloud, those waiting for an answer, every file received, payments, the important
    /// people, newsletters.
    Summary,
    Translate,
    Listen,
    Awaiting,
    Files,
    Payments,
    Vip,
    Newsletters,
    /// What's read aloud, stopped for a while and going again.
    Pause,
    Play,
    /// A bank account (a payment's IBAN).
    Bank,
}

struct Pen {
    r: Rect,
    s: Stroke,
    flip: bool,
}

impl Pen {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        let x = if self.flip { 16.0 - x } else { x };
        pos2(self.r.min.x + x / 16.0 * self.r.width(), self.r.min.y + y / 16.0 * self.r.height())
    }
}

/// Glyphs that point along the text: mirrored in a right-to-left interface.
fn along_the_text(icon: Icon) -> bool {
    matches!(icon, Icon::Back | Icon::Reply | Icon::ReplyAll | Icon::Forward)
}

/// Signs of the window itself (close, a menu's arrow, a tick): in the text's colour, as drawn.
fn plain(icon: Icon) -> bool {
    matches!(
        icon,
        Icon::Close
            | Icon::Plus
            | Icon::Menu
            | Icon::ChevronDown
            | Icon::ChevronUp
            | Icon::ChevronLeft
            | Icon::ChevronRight
            | Icon::Done
            | Icon::CheckCheck
            | Icon::Sort
    )
}

/// The colour an icon asked for in `color` is drawn in: one in the text's own colours takes the
/// app's (Promail's icons are red); one in any other (white on a filled button, faint where
/// there's nothing to do, a category's) keeps it.
fn ink(p: &Painter, icon: Icon, color: Color32) -> Color32 {
    if plain(icon) {
        return color;
    }
    match crate::theme::Tokens::drawn(p.ctx()) {
        Some(t) if color == t.text || color == t.dim => t.accent,
        _ => color,
    }
}

/// `icon` in `rect`, in `color` ([`ink`]): its strokes with round ends and corners.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let color = ink(p, icon, color);
    // Phosphor leaves a margin round its drawings: drawn a little larger, they fill the room.
    let rect = Rect::from_center_size(rect.center(), rect.size() * 1.15);
    let w = (rect.width() / 16.0).clamp(1.2, 3.0);
    let flip = along_the_text(icon) && crate::i18n::current().rtl();
    let pen = Pen { r: rect, s: Stroke::new(w, color), flip };
    let (strokes, dots) = super::icons_phosphor::drawing(icon);
    for &(pts, closed, corners) in strokes {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| pen.pt(x, y)).collect();
        for &(x, y) in corners {
            p.circle_filled(pen.pt(x, y), w / 2.0, color);
        }
        if closed {
            p.add(egui::Shape::closed_line(v, pen.s));
        } else {
            p.add(egui::Shape::line(v, pen.s));
        }
    }
    for &(x, y, r) in dots {
        p.circle_filled(pen.pt(x, y), (r / 16.0 * rect.width()).max(0.9), color);
    }
}

/// The star filled in: an important person's, in the list and their menu.
pub fn paint_star(p: &Painter, rect: Rect, color: Color32) {
    let (strokes, _) = super::icons_phosphor::drawing(Icon::Star);
    let mut mesh = egui::Mesh::default();
    // Every point of a star is seen from its middle: a fan from there fills it.
    mesh.colored_vertex(rect.center(), color);
    for (x, y) in strokes.iter().flat_map(|s| s.0) {
        mesh.colored_vertex(rect.min + Vec2::new(x / 16.0 * rect.width(), y / 16.0 * rect.height()), color);
    }
    let n = u32::try_from(mesh.vertices.len()).unwrap_or(1);
    for i in 1..n {
        mesh.add_triangle(0, i, if i + 1 == n { 1 } else { i + 1 });
    }
    p.add(egui::Shape::mesh(mesh));
    paint(p, rect, Icon::Star, color);
}

/// An icon-sized rect centred in `rect`.
pub fn centered(rect: Rect, size: f32) -> Rect {
    Rect::from_center_size(rect.center(), Vec2::splat(size))
}

#[cfg(test)]
mod tests {
    use super::{Icon, paint};

    /// Back (Undo's too), Reply, Reply all and Forward point the other way in a right-to-left
    /// interface (Arabic, Hebrew), where back is to the right; they pointed the English way there.
    /// Other glyphs, chevrons too, are drawn as they are.
    #[test]
    fn arrows_along_the_text_point_its_way() {
        fn drawn(icon: Icon, lang: &str) -> Vec<egui::Pos2> {
            crate::i18n::set_current(crate::i18n::Lang::from_code(lang).unwrap_or(crate::i18n::Lang::EN));
            let ctx = egui::Context::default();
            let square = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(16.0, 16.0));
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| paint(ui.painter(), square, icon, egui::Color32::WHITE));
            out.textures_delta.clear();
            let mut points = Vec::new();
            for s in &out.shapes {
                match &s.shape {
                    egui::Shape::Path(p) => points.extend(p.points.iter().copied()),
                    egui::Shape::Circle(c) => points.push(c.center),
                    _ => {}
                }
            }
            points
        }
        for icon in [Icon::Back, Icon::Reply, Icon::ReplyAll, Icon::Forward, Icon::Search, Icon::Send, Icon::ChevronLeft] {
            let (ltr, rtl) = (drawn(icon, "en"), drawn(icon, "he"));
            let mirrored = matches!(icon, Icon::Back | Icon::Reply | Icon::ReplyAll | Icon::Forward);
            assert!(!ltr.is_empty() && ltr.len() == rtl.len(), "{icon:?}");
            for (a, b) in ltr.iter().zip(&rtl) {
                let x = if mirrored { 16.0 - a.x } else { a.x };
                assert!((b.x - x).abs() < 0.01 && (b.y - a.y).abs() < 0.01, "{icon:?}: {a:?} drawn at {b:?} right to left");
            }
        }
        crate::i18n::set_current(crate::i18n::Lang::EN);
    }

    /// Audit S8: each glyph stands for one thing. These are the meanings the audit found sharing
    /// a glyph with others (a clock for a reminder, a meeting's length and Show as; a pencil for
    /// Save draft, Signature and Edit; a person for Bcc and Add to contacts; a star for About and
    /// Priority; one grid for every calendar view; a bulleted list for Sort by beside List): none of them may go back to that glyph.
    #[test]
    fn a_glyph_stands_for_one_thing() {
        const NOT: [(&str, &[&str]); 8] = [
            ("Clock", &["Reminder", "Show as", "Meeting length"]),
            ("Drafts", &["Save draft", "Signature", "Edit", "Open"]),
            ("Person", &["Bcc", "Add to contacts", "New contact"]),
            ("Star", &["About", "Priority"]),
            ("Layout", &["Day", "Work week", "Week", "Month", "Schedule", "Cards"]),
            ("Phone", &["List"]),
            ("Sync", &["Download"]),
            ("ListBullet", &["Sort by", "Arrange by"]),
        ];
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if p.is_dir() && name != "tests" {
                    walk(&p, out);
                } else if name.ends_with(".rs") && name != "tests.rs" && name != "icons.rs" {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        assert!(files.len() > 100, "the window's code found: {}", files.len());
        // `Icon::Clock` itself, not `Icon::ClockSomething`.
        let uses =
            |line: &str, icon: &str| line.split(&format!("Icon::{icon}")).skip(1).any(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()));
        let mut shared = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            for (i, line) in text.lines().enumerate() {
                for (icon, meanings) in NOT {
                    if uses(line, icon) && meanings.iter().any(|m| line.contains(&format!("\"{m}\""))) {
                        shared.push(format!("{}:{}: {}", f.display(), i + 1, line.trim()));
                    }
                }
            }
        }
        assert!(shared.is_empty(), "a glyph standing for something it doesn't show:\n{}", shared.join("\n"));
    }
}
