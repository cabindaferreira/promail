//! What one message's source says that its summary doesn't: its files, the way out of its mailing
//! list, and what there is to pay (an amount, an IBAN, a due date). Read off the window's thread;
//! nothing here touches the session.

use promail_mime as mime;
use promail_model::dates::days_from_civil;
use serde::{Deserialize, Deserializer, Serialize};

/// A PDF's text, read by who has a PDF reader (the window); `None`: it can't be read.
pub type PdfText<'a> = &'a dyn Fn(&[u8]) -> Option<String>;

/// The most PDFs of one message read for a payment, and the largest.
const PDFS_READ: usize = 3;
const PDF_MAX: usize = 8 << 20;
/// How much of a text is looked through.
const TEXT_MAX: usize = 60_000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyFacts {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileFact>,
    /// The mailing list's way out, and whether it takes a request made without a page (RFC 8058).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsubscribe: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_click: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment: Option<Payment>,
}

/// A file a message carries (its pictures shown in the text aside).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileFact {
    pub index: usize,
    pub name: String,
    pub mime: String,
    pub size: usize,
}

/// What a message about money is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentKind {
    /// An invoice, a bill, a reminder of one.
    ToPay,
    /// A receipt: it was paid already.
    Paid,
    /// Someone's proof that they paid.
    Received,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payment {
    pub kind: PaymentKind,
    /// In cents, and the currency's code.
    #[serde(deserialize_with = "amount_kept")]
    pub amount: Option<(i64, &'static str)>,
    /// Valid ones, without spaces.
    pub ibans: Vec<String>,
    /// The day it's due (days since 1970).
    pub due: Option<i64>,
}

/// An amount written down, its currency one of those known.
fn amount_kept<'de, D: Deserializer<'de>>(d: D) -> Result<Option<(i64, &'static str)>, D::Error> {
    let kept = Option::<(i64, String)>::deserialize(d)?;
    Ok(kept.and_then(|(cents, code)| CURRENCIES.iter().find(|(_, c)| *c == code).map(|(_, c)| (cents, *c))))
}

/// Read a message's source. `mine`: sent from here (what's to pay in it is someone else's).
pub fn body_facts(raw: &[u8], mine: bool, pdf: PdfText<'_>) -> BodyFacts {
    let Some(p) = mime::parse(raw) else { return BodyFacts::default() };
    let files: Vec<FileFact> = p
        .attachments
        .iter()
        .filter(|a| !a.inline)
        .map(|a| FileFact { index: a.index, name: a.name.clone(), mime: a.mime.clone(), size: a.size })
        .collect();
    let payment = if mine || p.bulk && p.unsubscribe.is_some() && files.is_empty() { None } else { payment(raw, &p, &files, pdf) };
    BodyFacts { files, one_click: p.unsubscribe.is_some() && one_click(raw), unsubscribe: p.unsubscribe, payment }
}

/// `List-Unsubscribe-Post: List-Unsubscribe=One-Click` in the header.
fn one_click(raw: &[u8]) -> bool {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").or_else(|| raw.windows(2).position(|w| w == b"\n\n")).unwrap_or(raw.len());
    let head = String::from_utf8_lossy(raw.get(..end).unwrap_or_default()).to_ascii_lowercase();
    head.lines().any(|l| l.strip_prefix("list-unsubscribe-post:").is_some_and(|v| v.replace(' ', "").contains("list-unsubscribe=one-click")))
}

/// Lowercase without accents, so "Factura", "FATURA" and "vencimento" are found as written.
pub fn plain(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '\u{a0}' | '\u{202f}' | '\u{2009}' | '\t' => ' ',
            c => c,
        })
        .collect()
}

const BILL: [&str; 14] = [
    "fatura",
    "factura",
    "invoice",
    "nota de debito",
    "aviso de cobranca",
    "pagamento pendente",
    "pagamento em atraso",
    "valor em divida",
    "proforma",
    "pro-forma",
    "pro forma",
    "amount due",
    "a pagar",
    "pagamento da quota",
];
const RECEIPT: [&str; 9] = [
    "fatura-recibo",
    "factura-recibo",
    "fatura recibo",
    "factura recibo",
    "recibo de pagamento",
    "recebemos o seu pagamento",
    "pagamento recebido",
    "payment received",
    "payment receipt",
];
const PROOF: [&str; 7] = [
    "comprovativo de transferencia",
    "comprovativo de pagamento",
    "comprovativo do pagamento",
    "comprovativo de deposito",
    "comprovativo da transferencia",
    "proof of payment",
    "comprovante de pagamento",
];

/// Whether words say it's about something to pay, paid or received.
pub(super) fn kind_of(plain: &str) -> Option<PaymentKind> {
    let has = |list: &[&str]| list.iter().any(|w| has_word(plain, w));
    if has(&PROOF) {
        Some(PaymentKind::Received)
    } else if has(&RECEIPT) {
        Some(PaymentKind::Paid)
    } else if has(&BILL) {
        Some(PaymentKind::ToPay)
    } else if has_word(plain, "comprovativo") {
        Some(PaymentKind::Received)
    } else if has_word(plain, "recibo") {
        Some(PaymentKind::Paid)
    } else {
        None
    }
}

/// `word` in `text` where a word starts ("fatura" and "faturas", not "manufatura").
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| !text.get(..i).and_then(|b| b.chars().next_back()).is_some_and(char::is_alphanumeric))
}

fn payment(raw: &[u8], p: &mime::Parsed, files: &[FileFact], pdf: PdfText<'_>) -> Option<Payment> {
    let own = own_text(&p.text);
    // What it is, from what says it soonest: the subject, the files' names, then the text.
    let names = files.iter().map(|f| f.name.replace(['_', '-', '.'], " ")).collect::<Vec<_>>().join("\n");
    let kind = [p.subject.as_str(), names.as_str(), own.as_str()].iter().find_map(|t| kind_of(&plain(t)))?;
    let mut found = Found::default();
    found.read(&p.subject);
    found.read(&own);
    // Its PDFs, the ones named as a bill first.
    let mut pdfs: Vec<&FileFact> =
        files.iter().filter(|f| f.size <= PDF_MAX && (f.mime == "application/pdf" || f.name.to_lowercase().ends_with(".pdf"))).collect();
    pdfs.sort_by_key(|f| kind_of(&plain(&f.name.replace(['_', '-', '.'], " "))).is_none());
    for f in pdfs.into_iter().take(PDFS_READ) {
        if let Some(text) = mime::attachment_data(raw, f.index).and_then(|d| pdf(&d)) {
            found.read(&text);
        }
    }
    let pay = Payment { kind, amount: found.amount(), ibans: found.ibans, due: found.due };
    // Words alone (someone asking for an invoice) aren't a payment.
    (pay.amount.is_some() || !pay.ibans.is_empty() && pay.kind == PaymentKind::ToPay).then_some(pay)
}

/// The message's own words, without what it quotes.
fn own_text(text: &str) -> String {
    let mut out = String::new();
    for l in text.lines() {
        let t = l.trim_start();
        if t.starts_with("-----Original") || t.starts_with("-----Mensagem original") || t.starts_with("________________") {
            break;
        }
        if t.starts_with('>') {
            continue;
        }
        out.push_str(l);
        out.push('\n');
        if out.len() > TEXT_MAX {
            break;
        }
    }
    out
}

#[derive(Default)]
struct Found {
    /// How sure each amount is the total, and it.
    amounts: Vec<(u8, i64, &'static str)>,
    ibans: Vec<String>,
    due: Option<i64>,
}

impl Found {
    /// The total: the amount said surest to be it, the largest of those.
    fn amount(&self) -> Option<(i64, &'static str)> {
        self.amounts.iter().max_by_key(|(sure, cents, _)| (*sure, *cents)).map(|(_, c, cur)| (*c, *cur))
    }

    fn read(&mut self, text: &str) {
        let mut before = String::new();
        for line in text.lines().filter(|l| !l.trim().is_empty()).take(4000) {
            let line: String = line.chars().take(600).collect();
            let low = plain(&line);
            for i in ibans_in(&line) {
                if !self.ibans.contains(&i) && self.ibans.len() < 6 {
                    self.ibans.push(i);
                }
            }
            // A label on a line of its own, its figure on the next (a PDF's columns).
            let bare = !low.chars().any(|c| c.is_ascii_alphabetic() && !"kzsaoeurdn$".contains(c));
            let label = if bare { format!("{before} {low}") } else { low.clone() };
            let sure = sureness(&label);
            for (cents, cur) in amounts_in(&low) {
                if self.amounts.len() < 400 {
                    self.amounts.push((sure, cents, cur));
                }
            }
            if self.due.is_none() {
                self.due = due_in(&label);
            }
            before = low;
        }
    }
}

/// How sure a line's amount is what's to pay.
fn sureness(plain: &str) -> u8 {
    let any = |l: &[&str]| l.iter().any(|w| plain.contains(w));
    // A part of it, or something else counted.
    if any(&["subtotal", "sub-total", "sub total", "iva", "imposto", "retencao", "desconto", "saldo anterior", "troco"])
        && !any(&["a pagar", "com iva", "iva incl"])
    {
        return 0;
    }
    if any(&["a pagar", "amount due", "balance due", "total geral", "total da fatura", "total da factura", "total do documento", "valor em divida"]) {
        3
    } else if any(&["total"]) {
        2
    } else {
        u8::from(any(&["valor", "montante", "importancia", "quantia", "amount"]))
    }
}

/// The currencies known, as they're written (lowercase, longest first).
const CURRENCIES: [(&str, &str); 11] = [
    ("kwanzas", "AOA"),
    ("kwanza", "AOA"),
    ("euros", "EUR"),
    ("aoa", "AOA"),
    ("akz", "AOA"),
    ("kzs", "AOA"),
    ("eur", "EUR"),
    ("usd", "USD"),
    ("kz", "AOA"),
    ("€", "EUR"),
    ("$", "USD"),
];

/// Every amount with its currency beside it, in `line` ([`plain`]).
fn amounts_in(line: &str) -> Vec<(i64, &'static str)> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    while let Some(c) = chars.get(i) {
        if !c.is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = i;
        // Digits, and one separator between two of them (a space only before three).
        loop {
            match chars.get(end) {
                Some(d) if d.is_ascii_digit() => end += 1,
                Some('.' | ',' | '\'') if chars.get(end + 1).is_some_and(char::is_ascii_digit) => end += 1,
                Some(' ')
                    if (1..=3).all(|n| chars.get(end + n).is_some_and(char::is_ascii_digit))
                        && !chars.get(end + 4).is_some_and(char::is_ascii_digit) =>
                {
                    end += 1
                }
                _ => break,
            }
        }
        i = end;
        let number: String = chars.get(start..end).unwrap_or_default().iter().collect();
        let after: String = chars.get(end..(end + 10).min(chars.len())).unwrap_or_default().iter().collect();
        let before: String = chars.get(start.saturating_sub(10)..start).unwrap_or_default().iter().collect();
        let Some(cur) = currency_after(&after).or_else(|| currency_before(&before)) else { continue };
        if let Some(cents) = cents(&number).filter(|c| *c > 0) {
            out.push((cents, cur));
        }
    }
    out
}

fn currency_after(s: &str) -> Option<&'static str> {
    let s = s.trim_start();
    CURRENCIES.iter().find(|(w, _)| s.strip_prefix(w).is_some_and(|r| !r.starts_with(char::is_alphanumeric))).map(|c| c.1)
}

fn currency_before(s: &str) -> Option<&'static str> {
    let s = s.trim_end().trim_end_matches([':', '.']).trim_end();
    CURRENCIES.iter().find(|(w, _)| s.strip_suffix(w).is_some_and(|r| !r.ends_with(char::is_alphanumeric))).map(|c| c.1)
}

/// `1.250.000,00`, `1,250,000.00`, `45 000`, `120.5`: in cents.
fn cents(n: &str) -> Option<i64> {
    let last = n.rfind(['.', ',']);
    let (whole, part) = match last {
        // One or two digits after the last separator are cents; three are thousands (unless the
        // other separator is there too, as in 1.234,567, which isn't money).
        Some(i) if (1..=2).contains(&(n.len() - i - 1)) => (n.get(..i)?, n.get(i + 1..)?),
        _ => (n, ""),
    };
    let digits: String = whole.chars().filter(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 13 {
        return None;
    }
    let part: i64 = match part.len() {
        0 => 0,
        1 => part.parse::<i64>().ok()? * 10,
        _ => part.parse().ok()?,
    };
    Some(digits.parse::<i64>().ok()? * 100 + part)
}

/// How long the IBANs of the countries looked for are.
const IBAN_LEN: [(&str, usize); 17] = [
    ("AO", 25),
    ("PT", 25),
    ("CV", 25),
    ("MZ", 25),
    ("ST", 25),
    ("GW", 25),
    ("ES", 24),
    ("FR", 27),
    ("DE", 22),
    ("GB", 22),
    ("BR", 29),
    ("BE", 16),
    ("NL", 18),
    ("IT", 27),
    ("CH", 21),
    ("LU", 20),
    ("IE", 22),
];

/// Every valid IBAN written in `line`, with spaces, dots or none.
fn ibans_in(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    for i in 0..chars.len() {
        if i > 0 && chars.get(i - 1).is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }
        let at = |n: usize| chars.get(i + n).map(char::to_ascii_uppercase);
        let country: String = [at(0), at(1)].into_iter().flatten().collect();
        let Some((_, len)) = IBAN_LEN.iter().find(|(c, _)| *c == country) else { continue };
        let mut iban = String::new();
        let mut j = i;
        while iban.len() < *len {
            match chars.get(j) {
                Some(c) if c.is_ascii_alphanumeric() => iban.push(c.to_ascii_uppercase()),
                Some(' ' | '\u{a0}' | '.' | '-') if chars.get(j + 1).is_some_and(|c| c.is_ascii_alphanumeric()) => {}
                _ => break,
            }
            j += 1;
        }
        if iban.len() == *len && valid_iban(&iban) && !out.contains(&iban) {
            out.push(iban);
        }
    }
    out
}

/// The check digits of ISO 13616 (mod 97 of the whole, moved round, is 1).
pub fn valid_iban(iban: &str) -> bool {
    if iban.len() < 15 || !iban.is_ascii() {
        return false;
    }
    let (head, rest) = iban.split_at(4);
    let mut n: u32 = 0;
    for c in rest.chars().chain(head.chars()) {
        let Some(v) = c.to_digit(36) else { return false };
        n = (n * if v > 9 { 100 } else { 10 } + v) % 97;
    }
    n == 1
}

/// The date a line gives for paying, when it speaks of one.
fn due_in(plain: &str) -> Option<i64> {
    const WORDS: [&str; 9] =
        ["vencimento", "vence", "data limite", "pagar ate", "pagamento ate", "liquidar ate", "due date", "due by", "prazo de pagamento"];
    let at = WORDS.iter().filter_map(|w| plain.find(w).map(|i| i + w.len())).min()?;
    first_date(plain.get(at..)?)
}

const MONTHS: [&str; 12] =
    ["janeiro", "fevereiro", "marco", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"];

/// The first date in `s` ([`plain`]): 15/01/2027, 15-1-2027, 2027-01-15, 15 de janeiro de 2027.
fn first_date(s: &str) -> Option<i64> {
    let words: Vec<&str> = s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).take(24).collect();
    let num = |w: Option<&&str>| w.and_then(|w| w.parse::<i64>().ok());
    let day = |y: i64, m: i64, d: i64| {
        let y = if (0..100).contains(&y) { y + 2000 } else { y };
        let (m, d) = (u32::try_from(m).ok()?, u32::try_from(d).ok()?);
        ((2000..2100).contains(&y) && (1..=12).contains(&m) && d >= 1 && i64::from(d) <= promail_model::dates::month_len(y, m))
            .then(|| days_from_civil(y, m, d))
    };
    (0..words.len()).find_map(|i| {
        let a = num(words.get(i))?;
        if let Some(m) = words.get(i + 1..i + 5).or_else(|| words.get(i + 1..)).and_then(|r| {
            let r: Vec<&&str> = r.iter().filter(|w| **w != "de").collect();
            let m = MONTHS.iter().position(|m| r.first().is_some_and(|w| w.len() >= 3 && m.starts_with(**w)))?;
            Some((i64::try_from(m).ok()? + 1, num(r.get(1).copied())?))
        }) {
            return day(m.1, m.0, a);
        }
        let (b, c) = (num(words.get(i + 1))?, num(words.get(i + 2))?);
        if a >= 2000 { day(a, b, c) } else { day(c, b, a) }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_read_as_they_are_written() {
        for (s, want) in [
            ("total a pagar: 1.250.000,00 kz", Some((125_000_000, "AOA"))),
            ("aoa 45 000,50", Some((4_500_050, "AOA"))),
            ("total: 1,250.75 usd", Some((125_075, "USD"))),
            ("€ 120", Some((12_000, "EUR"))),
            ("kz: 98.500", Some((9_850_000, "AOA"))),
            ("350.000 kwanzas", Some((35_000_000, "AOA"))),
            ("ligue para 923 456 789", None),
            ("encomenda 4471 de 2026", None),
            ("10 kzx", None),
        ] {
            assert_eq!(amounts_in(s).first().copied(), want, "{s}");
        }
    }

    #[test]
    fn ibans_are_checked() {
        // Made up, with the right check digits.
        let ao = with_check("AO", "004000001234567810155");
        let spaced: String = ao.chars().enumerate().flat_map(|(i, c)| if i > 0 && i % 4 == 0 { vec![' ', c] } else { vec![c] }).collect();
        assert_eq!(ibans_in(&format!("IBAN: {spaced} (BAI)")), std::slice::from_ref(&ao));
        assert_eq!(ibans_in(&ao), std::slice::from_ref(&ao));
        let mut wrong = ao.clone();
        wrong.replace_range(10..11, if ao.get(10..11) == Some("1") { "2" } else { "1" });
        assert!(ibans_in(&wrong).is_empty(), "a digit changed");
    }

    /// `country`'s IBAN of `rest`, its check digits worked out.
    fn with_check(country: &str, rest: &str) -> String {
        (2..99).map(|n| format!("{country}{n:02}{rest}")).find(|i| valid_iban(i)).unwrap()
    }

    #[test]
    fn due_dates_are_read() {
        let d = days_from_civil(2027, 1, 15);
        for s in [
            "vencimento: 15/01/2027",
            "vence a 15-1-2027",
            "data de vencimento 2027-01-15",
            "pagar ate 15 de janeiro de 2027",
            "vencimento 15 jan 2027",
        ] {
            assert_eq!(due_in(s), Some(d), "{s}");
        }
        assert_eq!(due_in("emitida em 15/01/2027"), None);
        assert_eq!(due_in("vencimento: 45/13/2027"), None);
    }

    fn mail(subject: &str, body: &str) -> Vec<u8> {
        format!("From: Fornecedor <contas@fornecedor.example>\r\nTo: a@b.example\r\nSubject: {subject}\r\nMessage-ID: <1@x>\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n")
            .into_bytes()
    }

    #[test]
    fn a_bill_a_receipt_and_a_proof_are_told_apart() {
        let read = |s: &str, b: &str| body_facts(&mail(s, b), false, &|_| None).payment;
        let bill =
            read("Fatura FT 2026/118", "Subtotal: 100.000,00 Kz\nIVA: 14.000,00 Kz\nTotal a pagar: 114.000,00 Kz\nVencimento: 10/01/2027").unwrap();
        assert_eq!((bill.kind, bill.amount, bill.due), (PaymentKind::ToPay, Some((11_400_000, "AOA")), Some(days_from_civil(2027, 1, 10))));
        assert_eq!(read("Recibo de pagamento", "Total: 5.000,00 Kz").unwrap().kind, PaymentKind::Paid);
        assert_eq!(read("Comprovativo de transferência", "Montante: 80.000,00 Kz").unwrap().kind, PaymentKind::Received);
        assert!(read("Reunião", "A sala custa 5.000,00 Kz").is_none(), "money alone isn't a bill");
        assert!(read("Pedido de fatura", "Pode enviar a fatura?").is_none(), "nor is asking for one");
        assert!(body_facts(&mail("Fatura", "Total: 5.000,00 Kz"), true, &|_| None).payment.is_none(), "sent from here");
        // A label over its figure, as a PDF's columns come.
        assert_eq!(read("Fatura", "Total a pagar\n7.500,00 Kz\nOutro\n9.000,00 Kz").unwrap().amount, Some((750_000, "AOA")));
    }

    #[test]
    fn a_list_that_takes_one_click_is_told() {
        let m =
            |post: &str| format!("From: a@b.example\r\nSubject: x\r\nList-Unsubscribe: <https://b.example/u/1>\r\n{post}\r\nolá\r\n").into_bytes();
        let yes = body_facts(&m("List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n"), false, &|_| None);
        assert!(yes.one_click && yes.unsubscribe.as_deref() == Some("https://b.example/u/1"), "{yes:?}");
        assert!(!body_facts(&m(""), false, &|_| None).one_click);
    }
}
