//! Payments as an Excel workbook: one sheet, written by hand (a zip of a few small XML files,
//! stored uncompressed), so nothing more is built for it.

use promail_model::dates::{Clock, days_from_civil};

use super::{Bill, PaymentKind};

enum Cell {
    Text(String),
    /// With a style of the workbook's: 1 the heading, 2 money, 3 a date.
    Number(f64, u8),
    Heading(&'static str),
    Empty,
}

pub(super) fn workbook(bills: &[Bill], clock: &Clock) -> Vec<u8> {
    let mut rows = vec![
        [
            crate::say("Fornecedor"),
            crate::say("Endereço"),
            crate::say("Assunto"),
            crate::say("Recebido em"),
            crate::say("Valor"),
            crate::say("Moeda"),
            crate::say("Vencimento"),
            "IBAN",
            crate::say("Estado"),
        ]
        .map(Cell::Heading)
        .to_vec_(),
    ];
    // Excel counts days from 30/12/1899.
    let excel = |day: i64| Cell::Number((day - days_from_civil(1899, 12, 30)) as f64, 3);
    for b in bills {
        let state = match b.state {
            PaymentKind::ToPay => crate::say("Por pagar"),
            PaymentKind::Paid => crate::say("Pago"),
            PaymentKind::Received => crate::say("Recebido"),
        };
        rows.push(vec![
            Cell::Text(b.message.from.display().to_string()),
            Cell::Text(b.message.from.email.clone()),
            Cell::Text(b.message.subject.clone()),
            excel(clock.local_day(b.message.when())),
            b.payment.amount.map_or(Cell::Empty, |(c, _)| Cell::Number(c as f64 / 100.0, 2)),
            b.payment.amount.map_or(Cell::Empty, |(_, cur)| Cell::Text(cur.into())),
            b.payment.due.map_or(Cell::Empty, excel),
            Cell::Text(b.payment.ibans.join(" / ")),
            Cell::Text(state.into()),
        ]);
    }
    let mut sheet = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cols><col min="1" max="2" width="30" customWidth="1"/><col min="3" max="3" width="44" customWidth="1"/><col min="4" max="7" width="15" customWidth="1"/><col min="8" max="8" width="32" customWidth="1"/><col min="9" max="9" width="12" customWidth="1"/></cols><sheetData>"#,
    );
    for (r, row) in rows.iter().enumerate() {
        sheet.push_str(&format!("<row r=\"{}\">", r + 1));
        for (c, cell) in row.iter().enumerate() {
            let at = format!("{}{}", char::from(b'A' + u8::try_from(c).unwrap_or(0)), r + 1);
            match cell {
                Cell::Text(t) => sheet.push_str(&format!("<c r=\"{at}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", xml(t))),
                Cell::Heading(t) => sheet.push_str(&format!("<c r=\"{at}\" s=\"1\" t=\"inlineStr\"><is><t>{t}</t></is></c>")),
                Cell::Number(n, s) => sheet.push_str(&format!("<c r=\"{at}\" s=\"{s}\"><v>{n}</v></c>")),
                Cell::Empty => {}
            }
        }
        sheet.push_str("</row>");
    }
    sheet.push_str("</sheetData></worksheet>");
    const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let part = |s: &str| format!("{HEAD}{s}").into_bytes();
    zip(&[
        (
            "[Content_Types].xml",
            part(
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#,
            ),
        ),
        (
            "_rels/.rels",
            part(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
            ),
        ),
        (
            "xl/workbook.xml",
            part(
                r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Pagamentos" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            part(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
            ),
        ),
        (
            "xl/styles.xml",
            part(
                r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts count="1"><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/></numFmts><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs><cellXfs count="4"><xf/><xf fontId="1" applyFont="1"/><xf numFmtId="4" applyNumberFormat="1"/><xf numFmtId="164" applyNumberFormat="1"/></cellXfs></styleSheet>"#,
            ),
        ),
        ("xl/worksheets/sheet1.xml", sheet.into_bytes()),
    ])
}

trait Row {
    fn to_vec_(self) -> Vec<Cell>;
}
impl<const N: usize> Row for [Cell; N] {
    fn to_vec_(self) -> Vec<Cell> {
        self.into_iter().collect()
    }
}

/// `s` in XML: escaped, without the characters it can't hold.
fn xml(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".into(),
            '>' => "&gt;".into(),
            c => c.to_string(),
        })
        .collect()
}

/// A zip of `files`, stored.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut directory: Vec<u8> = Vec::new();
    for (name, data) in files {
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let at = u32::try_from(out.len()).unwrap_or(u32::MAX);
        let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
        // What the file's own heading and the directory's entry share: version 2.0, stored,
        // 1/1/1980, the checksum, the sizes, the name's length, no extra field.
        let mut common: Vec<u8> = vec![20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0];
        common.extend(crc.sum().to_le_bytes());
        common.extend(size.to_le_bytes());
        common.extend(size.to_le_bytes());
        common.extend(u16::try_from(name.len()).unwrap_or(0).to_le_bytes());
        common.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(data);
        directory.extend(b"PK\x01\x02\x14\x00");
        directory.extend(&common);
        directory.extend([0; 10]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (at, len) = (u32::try_from(out.len()).unwrap_or(u32::MAX), u32::try_from(directory.len()).unwrap_or(u32::MAX));
    let n = u16::try_from(files.len()).unwrap_or(0).to_le_bytes();
    out.extend(directory);
    out.extend(b"PK\x05\x06\x00\x00\x00\x00");
    out.extend(n);
    out.extend(n);
    out.extend(len.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}
