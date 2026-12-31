//! Promail's own words in two languages. What Promail added to the interface is written in
//! Portuguese in the code; where the interface isn't in Portuguese it's shown in English
//! ([`say`], from `words.tsv`; [`sayf!`](crate::sayf) for words with values in them).

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the interface is in Portuguese, for every thread.
static PORTUGUESE: AtomicBool = AtomicBool::new(true);

thread_local! {
    /// This thread's own, over [`PORTUGUESE`]: tests in other languages run beside the others.
    static HERE: Cell<Option<bool>> = const { Cell::new(None) };
}

/// The interface is (or isn't) in Portuguese.
pub fn set_portuguese(on: bool) {
    PORTUGUESE.store(on, Ordering::Relaxed);
}

/// The same for this thread only; `None`: as the others.
pub fn set_portuguese_here(on: Option<bool>) {
    HERE.set(on);
}

pub fn portuguese() -> bool {
    HERE.get().unwrap_or_else(|| PORTUGUESE.load(Ordering::Relaxed))
}

/// Each line of `words.tsv`: the Portuguese, a TAB, the English (`\n` a new line).
fn english() -> &'static HashMap<String, String> {
    static WORDS: OnceLock<HashMap<String, String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let read = |s: &str| s.replace("\\n", "\n");
        include_str!("words.tsv").lines().filter_map(|l| l.split_once('\t')).map(|(pt, en)| (read(pt), read(en))).collect()
    })
}

/// The English of `pt`, when it's one of Promail's own words.
pub fn in_english(pt: &str) -> Option<&'static str> {
    english().get(pt).map(String::as_str)
}

/// `pt`, or its English where the interface isn't in Portuguese.
pub fn say(pt: &str) -> &str {
    if portuguese() { pt } else { in_english(pt).unwrap_or(pt) }
}

/// `format!` with the Portuguese template or, where the interface isn't in Portuguese, the
/// English one: `sayf!("{n} contas" => "{n} accounts")`.
#[macro_export]
macro_rules! sayf {
    ($pt:literal => $en:literal $($args:tt)*) => {
        if $crate::words::portuguese() { format!($pt $($args)*) } else { format!($en $($args)*) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_in_both_languages() {
        let lines: Vec<&str> = include_str!("words.tsv").lines().collect();
        assert_eq!(english().len(), lines.len(), "a word twice, or a line without its TAB");
        for l in lines {
            let (pt, en) = l.split_once('\t').unwrap_or_default();
            assert!(!pt.is_empty() && !en.is_empty() && !en.contains('\t'), "{l}");
            assert_eq!(pt.ends_with('…'), en.ends_with('…'), "{l}");
            assert!(!en.contains(['ã', 'õ', 'ç', '«', '»']), "{l}");
        }
        set_portuguese_here(Some(false));
        let n = 2;
        assert_eq!((say("Por responder"), say("Zebra")), ("Awaiting reply", "Zebra"));
        assert_eq!(crate::sayf!("{n} de {}" => "{n} of {}", 3), "2 of 3");
        set_portuguese_here(Some(true));
        assert_eq!((say("Por responder"), crate::sayf!("{n} de {}" => "{n} of {}", 3)), ("Por responder", "2 de 3".to_string()));
        set_portuguese_here(None);
    }
}
