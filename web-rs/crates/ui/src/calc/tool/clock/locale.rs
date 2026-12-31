//! The locales and kinds of the locale showcase (`lib/toolbox/locale-format.ts`). The formatting itself is `Intl`'s.

use crate::calc::html::esc;

pub const LOCALES: [&str; 25] = [
    "en-US", "en-GB", "de-DE", "fr-FR", "es-ES", "es-MX", "it-IT", "pt-BR", "nl-NL", "sv-SE", "pl-PL", "tr-TR",
    "ru-RU", "uk-UA", "ar-EG", "he-IL", "hi-IN", "bn-BD", "th-TH", "vi-VN", "id-ID", "ja-JP", "ko-KR", "zh-CN",
    "zh-TW",
];

pub const KINDS: [&str; 10] =
    ["number", "currency", "percent", "compact", "date-long", "date-short", "time", "relative", "list", "plural"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Takes {
    Number,
    Date,
    List,
}

/// What a kind is written from.
pub fn takes(kind: &str) -> Takes {
    match kind {
        "date-long" | "date-short" | "time" => Takes::Date,
        "list" => Takes::List,
        _ => Takes::Number,
    }
}

pub fn items(text: &str) -> Vec<&str> {
    text.split(',').map(str::trim).filter(|item| !item.is_empty()).collect()
}

/// One locale's line of the table.
pub fn row(locale: &str, name: &str, out: &str) -> String {
    format!(
        r#"<tr><th scope="row"><span class="block">{}</span><span class="t-meta" dir="ltr">{locale}</span></th><td dir="auto">{}</td></tr>"#,
        esc(name),
        esc(out)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_items() {
        assert_eq!(takes("date-short"), Takes::Date);
        assert_eq!(takes("list"), Takes::List);
        assert_eq!(takes("plural"), Takes::Number);
        assert_eq!(items(" a, ,b,c "), ["a", "b", "c"]);
        assert!(items(" , ").is_empty());
        assert!(row("de-DE", "<x>", "1").contains("&lt;x&gt;"));
    }
}
