//! Promail: a PDF's words, for what's looked for in a bill attached to a message (its amount, its
//! IBAN, its due date). Read by the reader that draws its pages; a scanned one has none.
//!
//! Attachments are hostile input: sizes are capped and the reader runs behind a panic guard.

use std::sync::Arc;

use hayro::hayro_interpret::font::{FontData, FontQuery, Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::kurbo::{Affine, BezPath, Point, Rect};
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, SoftMask, TransformExt,
    interpret_page,
};
use hayro::hayro_syntax::Pdf;

use super::thumbs::Fonts;

const MAX_PDF: usize = 8 << 20;
const PAGES: usize = 4;
const GLYPHS: usize = 60_000;

/// A glyph's words, where it starts and ends, and how tall its letters are.
struct Placed {
    text: String,
    y: f64,
    x: f64,
    end: f64,
    size: f64,
}

#[derive(Default)]
struct Words(Vec<Placed>);

impl<'a> Device<'a> for Words {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for g in run.glyphs() {
            if self.0.len() >= GLYPHS {
                return;
            }
            let glyph: &Glyph<'a> = g;
            let text = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => continue,
            };
            // Glyphs are a thousand units to the letter's height.
            let wide = match glyph {
                Glyph::Outline(o) => o.advance_width(),
                Glyph::Type3(_) => None,
            };
            let at: Affine = props.transform * g.transform();
            let (a, b) = (at * Point::new(0.0, 0.0), at * Point::new(f64::from(wide.unwrap_or(500.0)), 0.0));
            let up = at * Point::new(0.0, 1000.0);
            let size = (up.y - a.y).abs().max((up.x - a.x).abs());
            if [a.x, a.y, b.x, size].iter().all(|n| n.is_finite()) {
                self.0.push(Placed { text, y: a.y, x: a.x, end: b.x.max(a.x), size });
            }
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

impl Words {
    /// Line by line, as it's read on the page.
    fn lines(mut self) -> String {
        self.0.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut out = String::new();
        let mut rest = self.0.into_iter().peekable();
        while let Some(first) = rest.next() {
            let (y, size) = (first.y, first.size);
            let mut line = vec![first];
            while let Some(g) = rest.next_if(|g| (g.y - y).abs() <= (size.min(g.size) * 0.4).max(0.5)) {
                line.push(g);
            }
            line.sort_by(|a, b| a.x.total_cmp(&b.x));
            let mut end: Option<f64> = None;
            for g in line {
                // The same drawn twice, a hair apart, is how some make it bold.
                if end.is_some_and(|e| g.x > e + g.size * 0.15) && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(&g.text);
                end = Some(g.end);
            }
            out.push('\n');
        }
        out
    }
}

/// The words of a PDF's first pages; `None` when it can't be read.
pub fn pdf_text(data: &[u8], fonts: &Fonts) -> Option<String> {
    if data.len() > MAX_PDF || !data.windows(5).take(1024).any(|w| w == b"%PDF-") {
        return None;
    }
    let regular: Option<FontData> = fonts.0.clone().map(|f| f as FontData);
    let settings = InterpreterSettings { font_resolver: Arc::new(move |_: &FontQuery| regular.clone().map(|f| (f, 0))), ..Default::default() };
    let data = Arc::new(data.to_vec());
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let pdf = Pdf::new(data).ok()?;
        let mut out = String::new();
        for page in pdf.pages().iter().take(PAGES) {
            let (w, h) = page.render_dimensions();
            let cache = InterpreterCache::new();
            let bbox = Rect::new(0.0, 0.0, f64::from(w), f64::from(h));
            let mut ctx = Context::new(page.initial_transform(true).to_kurbo(), bbox, &cache, page.xref(), settings.clone());
            let mut words = Words::default();
            interpret_page(page, &mut ctx, &mut words);
            out.push_str(&words.lines());
        }
        Some(out)
    }))
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-page PDF drawn by `content`, its font /F the standard Helvetica.
    fn page(content: &str) -> Vec<u8> {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 300] /Contents 4 0 R /Resources << /Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> >> >> >>".into(),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut at = Vec::new();
        for (i, o) in objects.iter().enumerate() {
            at.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).into_bytes());
        }
        let xref = out.len();
        out.extend(b"xref\n0 5\n0000000000 65535 f \n");
        for a in at {
            out.extend(format!("{a:010} 00000 n \n").into_bytes());
        }
        out.extend(format!("trailer << /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").into_bytes());
        out
    }

    #[test]
    fn a_pdf_is_read_line_by_line() {
        // The amount drawn before its words, at the line's other end.
        let pdf = page(
            "BT /F 12 Tf 250 200 Td (385.000,00 Kz) Tj ET BT /F 12 Tf 20 200 Td (Total a) Tj 50 0 Td (pagar:) Tj ET BT /F 12 Tf 20 240 Td (Fatura 4471) Tj ET",
        );
        let font = egui::FontDefinitions::default().font_data.get("Ubuntu-Light").map(|f| Arc::new((*f.font).as_ref().to_vec()));
        let text = pdf_text(&pdf, &(font, None)).unwrap();
        assert_eq!(text.lines().collect::<Vec<_>>(), ["Fatura 4471", "Total a pagar: 385.000,00 Kz"]);
        assert_eq!(pdf_text(b"not a pdf", &Fonts::default()), None);
        assert!(pdf_text(b"%PDF-1.4 broken", &Fonts::default()).is_none_or(|t| t.is_empty()));
    }
}
