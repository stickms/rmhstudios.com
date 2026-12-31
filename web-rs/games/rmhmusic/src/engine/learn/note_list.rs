//! `learn/note-list.ts`: note names read inside a sentence, each a left-to-right run.

pub fn isolate_ltr(name: &str) -> String {
    format!("\u{2066}{name}\u{2069}")
}

/// The names joined by `join` (the page's `Intl.ListFormat` for the reader's language), each isolated.
pub fn note_list(names: &[&str], join: impl FnOnce(&[String]) -> Option<String>) -> String {
    let items: Vec<String> = names.iter().map(|n| isolate_ltr(n)).collect();
    join(&items).unwrap_or_else(|| items.join(", "))
}
