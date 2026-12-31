//! The assistant's answers drawn as formatted text: the Markdown models write (headings, bold,
//! italics, lists, small tables, code, links) made into egui's labels, not shown as `**`, `#` or
//! `|`; and each `[[key]]` of a message a numbered link (`[1]`) that opens it.
//!
//! Only the little of Markdown chat answers use is read; anything else is shown as written.

use egui::{RichText, Ui};
use promail_engine::model::MessageKey;

use crate::theme::Tokens;

/// A run of text in a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Span {
    Text {
        text: String,
        bold: bool,
        italic: bool,
        code: bool,
    },
    /// A link to a web page: its words, its address.
    Link {
        text: String,
        url: String,
    },
    /// A message the model named: its number among the answer's (from 1).
    Message(usize),
}

/// A block of the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    Heading(u8, Vec<Span>),
    Paragraph(Vec<Span>),
    /// A list's item: how deep, its marker (`•`, `1.`), its words.
    Item {
        depth: usize,
        marker: String,
        spans: Vec<Span>,
    },
    Quote(Vec<Span>),
    Code(String),
    /// A table: its rows (the first its header), each cell's words.
    Table(Vec<Vec<Vec<Span>>>),
    Rule,
}

/// The answer read: its blocks, and the messages it names in the order of their numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Doc {
    pub(crate) blocks: Vec<Block>,
    pub(crate) messages: Vec<MessageKey>,
}

/// `text` read as Markdown.
pub(crate) fn parse(text: &str) -> Doc {
    let mut doc = Doc::default();
    let lines: Vec<&str> = text.lines().collect();
    let mut para: Vec<String> = Vec::new();
    let mut i = 0;
    let flush = |para: &mut Vec<String>, doc: &mut Doc| {
        if !para.is_empty() {
            let joined = para.join(" ");
            let spans = inline(&joined, &mut doc.messages);
            doc.blocks.push(Block::Paragraph(spans));
            para.clear();
        }
    };
    while i < lines.len() {
        let line = lines[i];
        let t = line.trim();
        if t.is_empty() {
            flush(&mut para, &mut doc);
            i += 1;
            continue;
        }
        // A code block, to its closing fence.
        if t.starts_with("```") {
            flush(&mut para, &mut doc);
            let mut code = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") {
                code.push(lines[i]);
                i += 1;
            }
            i += 1;
            doc.blocks.push(Block::Code(code.join("\n")));
            continue;
        }
        // A heading.
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            flush(&mut para, &mut doc);
            let level = u8::try_from(hashes).unwrap_or(6);
            doc.blocks.push(Block::Heading(level, inline(t[hashes..].trim().trim_end_matches('#').trim(), &mut doc.messages)));
            i += 1;
            continue;
        }
        // A rule.
        if t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_')) {
            flush(&mut para, &mut doc);
            doc.blocks.push(Block::Rule);
            i += 1;
            continue;
        }
        // A table: `| a | b |` lines, the second `|---|---|`.
        if t.starts_with('|') && lines.get(i + 1).is_some_and(|n| is_table_rule(n)) {
            flush(&mut para, &mut doc);
            let mut rows = vec![cells(t, &mut doc.messages)];
            i += 2;
            while i < lines.len() && lines[i].trim().starts_with('|') {
                rows.push(cells(lines[i].trim(), &mut doc.messages));
                i += 1;
            }
            doc.blocks.push(Block::Table(rows));
            continue;
        }
        // A list's item.
        if let Some((marker, rest)) = item(t) {
            flush(&mut para, &mut doc);
            let indent = line.len() - line.trim_start().len();
            doc.blocks.push(Block::Item { depth: indent / 2, marker, spans: inline(rest, &mut doc.messages) });
            i += 1;
            continue;
        }
        if let Some(q) = t.strip_prefix('>') {
            flush(&mut para, &mut doc);
            doc.blocks.push(Block::Quote(inline(q.trim(), &mut doc.messages)));
            i += 1;
            continue;
        }
        para.push(t.to_string());
        i += 1;
    }
    flush(&mut para, &mut doc);
    doc
}

fn is_table_rule(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn cells(line: &str, messages: &mut Vec<MessageKey>) -> Vec<Vec<Span>> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(|c| inline(c.trim(), messages)).collect()
}

/// A list item's marker and words: `- x`, `* x`, `• x`, `1. x`, `1) x`.
fn item(t: &str) -> Option<(String, &str)> {
    for m in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = t.strip_prefix(m) {
            return Some(("•".into(), rest.trim()));
        }
    }
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    if !digits.is_empty() && digits.len() <= 3 {
        let rest = &t[digits.len()..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some((format!("{digits}."), r.trim()));
        }
    }
    None
}

/// The runs of one line: `**bold**`, `*italic*`, `` `code` ``, `[words](url)`, `[[key]]`.
pub(crate) fn inline(text: &str, messages: &mut Vec<MessageKey>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let (mut bold, mut italic) = (false, false);
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut Vec<Span>, bold: bool, italic: bool| {
        if !buf.is_empty() {
            out.push(Span::Text { text: std::mem::take(buf), bold, italic, code: false });
        }
    };
    let chars: Vec<char> = text.chars().collect();
    let rest = |i: usize| chars[i..].iter().collect::<String>();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // A message: [[key]].
        if c == '[' && chars.get(i + 1) == Some(&'[') {
            let r = rest(i + 2);
            if let Some(end) = r.find("]]")
                && let Some(k) = MessageKey::from_id(r[..end].trim())
            {
                flush(&mut buf, &mut out, bold, italic);
                let n = messages.iter().position(|x| *x == k).unwrap_or_else(|| {
                    messages.push(k);
                    messages.len() - 1
                });
                out.push(Span::Message(n + 1));
                i += 2 + r[..end].chars().count() + 2;
                continue;
            }
        }
        // A link: [words](url).
        if c == '[' {
            let r = rest(i + 1);
            if let Some(close) = r.find("](") {
                let after = &r[close + 2..];
                if let Some(end) = after.find(')') {
                    let words = &r[..close];
                    let url = after[..end].trim();
                    if (url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:")) && !words.contains('[') {
                        flush(&mut buf, &mut out, bold, italic);
                        out.push(Span::Link { text: strip_marks(words), url: url.to_string() });
                        i += 1 + words.chars().count() + 2 + after[..end].chars().count() + 1;
                        continue;
                    }
                }
            }
        }
        // Code: `x`.
        if c == '`'
            && let Some(end) = chars[i + 1..].iter().position(|x| *x == '`')
        {
            flush(&mut buf, &mut out, bold, italic);
            let code: String = chars[i + 1..i + 1 + end].iter().collect();
            out.push(Span::Text { text: code, bold, italic, code: true });
            i += end + 2;
            continue;
        }
        // Bold: ** or __ (closing only if one is open, opening only if one closes it later).
        if (c == '*' || c == '_') && chars.get(i + 1) == Some(&c) {
            let pair: String = [c, c].iter().collect();
            if bold || rest(i + 2).contains(&pair) {
                flush(&mut buf, &mut out, bold, italic);
                bold = !bold;
                i += 2;
                continue;
            }
        }
        // Italic: *x* (not `_`: addresses have them).
        if c == '*' {
            let next = chars.get(i + 1).copied();
            let prev = i.checked_sub(1).map(|p| chars[p]);
            let opens = !italic && next.is_some_and(|n| !n.is_whitespace()) && rest(i + 1).contains('*');
            let closes = italic && prev.is_some_and(|p| !p.is_whitespace());
            if opens || closes {
                flush(&mut buf, &mut out, bold, italic);
                italic = !italic;
                i += 1;
                continue;
            }
        }
        buf.push(c);
        i += 1;
    }
    flush(&mut buf, &mut out, bold, italic);
    out
}

/// Words without Markdown's marks.
fn strip_marks(s: &str) -> String {
    s.replace("**", "").replace("__", "").replace('`', "")
}

/// The answer as plain text (what Copiar copies): no Markdown marks, each message `[n]`.
pub(crate) fn plain(doc: &Doc) -> String {
    let line = |spans: &[Span]| -> String {
        spans
            .iter()
            .map(|s| match s {
                Span::Text { text, .. } => text.clone(),
                Span::Link { text, url } if text != url => format!("{text} ({url})"),
                Span::Link { url, .. } => url.clone(),
                Span::Message(n) => format!("[{n}]"),
            })
            .collect()
    };
    let mut out: Vec<String> = Vec::new();
    for b in &doc.blocks {
        match b {
            Block::Heading(_, s) | Block::Paragraph(s) => out.push(line(s)),
            Block::Quote(s) => out.push(format!("> {}", line(s))),
            Block::Item { depth, marker, spans } => out.push(format!("{}{marker} {}", "  ".repeat(*depth), line(spans))),
            Block::Code(c) => out.push(c.clone()),
            Block::Table(rows) => out.extend(rows.iter().map(|r| r.iter().map(|c| line(c)).collect::<Vec<_>>().join("\t"))),
            Block::Rule => out.push(String::new()),
        }
    }
    out.join("\n")
}

/// Draw `doc`: a message's number clicked is the message (its number from 1) to open.
pub(crate) fn show(ui: &mut Ui, t: &Tokens, doc: &Doc, subjects: &dyn Fn(usize) -> String) -> Option<usize> {
    let mut opened = None;
    let body = ui.style().text_styles.get(&egui::TextStyle::Body).map_or(14.0, |f| f.size);
    for (bi, b) in doc.blocks.iter().enumerate() {
        if bi > 0 {
            ui.add_space(4.0);
        }
        match b {
            Block::Heading(level, spans) => {
                let size = body + if *level <= 2 { 3.0 } else { 1.5 };
                spans_row(ui, t, spans, Some(size), true, subjects, &mut opened);
            }
            Block::Paragraph(spans) => spans_row(ui, t, spans, None, false, subjects, &mut opened),
            Block::Item { depth, marker, spans } => {
                ui.horizontal(|ui| {
                    ui.add_space(4.0 + 14.0 * (*depth).min(4) as f32);
                    ui.label(RichText::new(marker.as_str()).color(t.dim));
                    ui.vertical(|ui| spans_row(ui, t, spans, None, false, subjects, &mut opened));
                });
            }
            Block::Quote(spans) => {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(3.0, body + 4.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 1.0, t.border);
                    ui.vertical(|ui| spans_row(ui, t, spans, None, false, subjects, &mut opened));
                });
            }
            Block::Code(code) => {
                egui::Frame::new().fill(t.hover).corner_radius(6).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(egui::Label::new(RichText::new(code.as_str()).monospace().color(t.text)).wrap().selectable(true));
                });
            }
            Block::Table(rows) => table(ui, t, rows, subjects, &mut opened),
            Block::Rule => {
                ui.separator();
            }
        }
    }
    opened
}

/// A table as rows of equal columns (the window draws its tables as rows).
fn table(ui: &mut Ui, t: &Tokens, rows: &[Vec<Vec<Span>>], subjects: &dyn Fn(usize) -> String, opened: &mut Option<usize>) {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let gap = 8.0;
    let width = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).max(40.0);
    egui::Frame::new().stroke(egui::Stroke::new(1.0, t.border)).corner_radius(6).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
        for (ri, row) in rows.iter().enumerate() {
            if ri == 1 {
                ui.separator();
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for ci in 0..cols {
                    let empty = Vec::new();
                    let cell = row.get(ci).unwrap_or(&empty);
                    ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
                        ui.set_width(width);
                        spans_row(ui, t, cell, None, ri == 0, subjects, opened);
                    });
                }
            });
        }
    });
}

/// One line of runs, wrapped: `size` and `strong` for a heading or a table's header.
fn spans_row(
    ui: &mut Ui,
    t: &Tokens,
    spans: &[Span],
    size: Option<f32>,
    strong: bool,
    subjects: &dyn Fn(usize) -> String,
    opened: &mut Option<usize>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for s in spans {
            match s {
                Span::Text { text, bold, italic, code } => {
                    let mut r = RichText::new(text.as_str()).color(t.text);
                    if let Some(size) = size {
                        r = r.size(size);
                    }
                    if *bold || strong {
                        r = r.strong();
                    }
                    if *italic {
                        r = r.italics();
                    }
                    if *code {
                        r = r.code();
                    }
                    ui.add(egui::Label::new(r).wrap().selectable(true));
                }
                Span::Link { text, url } => {
                    ui.hyperlink_to(RichText::new(text.as_str()).color(t.accent), url).on_hover_text(url.as_str());
                }
                Span::Message(n) => {
                    let b = egui::Button::new(RichText::new(format!("[{n}]")).color(t.accent).strong()).frame(false).small();
                    if ui.add(b).on_hover_text(crate::sayf!("Abrir: {}" => "Open: {}", subjects(*n))).clicked() {
                        *opened = Some(*n);
                    }
                }
            }
        }
    });
}
