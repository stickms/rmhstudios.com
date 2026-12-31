//! A page's template made into its markup: the bar, the menu and the footer around `<main>`, in the reader's language.
//!
//! The templates hold what the React pages render in English, already escaped. Three marks are left in them:
//! - `\u{E000}key\u{E001}English\u{E003}name=value\u{E002}`: a translated string, with what fills its `{{name}}`s
//!   (a value may itself be a translated string);
//! - `\u{E010}href\u{E011}` in a link's class and `\u{E012}href\u{E011}` among its attributes: what TanStack's `<Link>`
//!   adds to a link to the page, or to the part of the site, that is open;
//! - `\u{E013}...\u{E014}`: words that are part of an address, percent-encoded once filled.

use crate::i18n::{T, use_t};

const TOP: &str = include_str!("html/_top.html");
const BOTTOM: &str = include_str!("html/_bottom.html");

/// Everything inside `.tmc-root`, for the page at `path` whose `<main>` is `main`.
pub(super) fn whole(main: &str, path: &str) -> String {
    let t = use_t("c-rmhtech");
    let mut out = String::with_capacity(TOP.len() + main.len() + BOTTOM.len());
    for part in [TOP, main, BOTTOM] {
        fill(&mut out, part, t, path);
    }
    out
}

fn active(path: &str, href: &str) -> bool {
    path.strip_prefix(href).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn fill(out: &mut String, template: &str, t: T, path: &str) {
    let mut rest = template;
    while let Some(at) = rest.find(['\u{E000}', '\u{E010}', '\u{E012}', '\u{E013}']) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix('\u{E000}') {
            rest = word(out, after, t);
            continue;
        }
        if let Some(after) = rest.strip_prefix('\u{E013}') {
            let (words, after) = after.split_once('\u{E014}').unwrap_or((after, ""));
            let mut filled = String::new();
            fill(&mut filled, words, t, path);
            encode(out, &unescaped(&filled));
            rest = after;
            continue;
        }
        let class = rest.starts_with('\u{E010}');
        let after = &rest['\u{E010}'.len_utf8()..];
        let (href, after) = after.split_once('\u{E011}').unwrap_or((after, ""));
        if active(path, href) {
            out.push_str(if class { " active" } else { " data-status=\"active\" aria-current=\"page\"" });
        }
        rest = after;
    }
    out.push_str(rest);
}

/// One string, from just past its opening mark. Returns what follows its closing mark.
fn word<'a>(out: &mut String, template: &'a str, t: T) -> &'a str {
    let (key, mut rest) = template.split_once('\u{E001}').unwrap_or((template, ""));
    let (english, at) = run(rest);
    rest = &rest[at..];
    let mut values: Vec<(&str, String)> = Vec::new();
    while let Some(after) = rest.strip_prefix('\u{E003}') {
        let (name, mut after) = after.split_once('=').unwrap_or((after, ""));
        let mut value = String::new();
        loop {
            let (text, at) = run(after);
            value.push_str(text);
            after = &after[at..];
            match after.strip_prefix('\u{E000}') {
                Some(inner) => after = word(&mut value, inner, t),
                None => break,
            }
        }
        values.push((name, value));
        rest = after;
    }
    let own = t.own(key).map(escaped);
    let mut text = own.as_deref().unwrap_or(english);
    while let Some((before, after)) = text.split_once("{{") {
        out.push_str(before);
        let Some((name, after)) = after.split_once("}}") else {
            text = after;
            break;
        };
        if let Some((_, value)) = values.iter().find(|(n, _)| *n == name.trim()) {
            out.push_str(value);
        }
        text = after;
    }
    out.push_str(text);
    rest.strip_prefix('\u{E002}').unwrap_or(rest)
}

/// The plain text up to the next mark.
fn run(text: &str) -> (&str, usize) {
    let at = text.find(['\u{E000}', '\u{E002}', '\u{E003}']).unwrap_or(text.len());
    (&text[..at], at)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#x27;")
}

fn unescaped(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&amp;", "&")
}

/// As `encodeURIComponent` does.
fn encode(out: &mut String, text: &str) {
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Locale;

    fn english(template: &str, path: &str) -> String {
        let mut out = String::new();
        fill(&mut out, template, Locale::ENGLISH.t("c-rmhtech"), path);
        out
    }

    #[test]
    fn fills_words_and_their_values() {
        let marked = "<p>\u{E000}k\u{E001}{{year}}: {{place}}\u{E003}year=1972\u{E003}place=\u{E000}p\u{E001}Here\u{E002}\u{E002}.</p>";
        assert_eq!(english(marked, "/"), "<p>1972: Here.</p>");
    }

    #[test]
    fn marks_the_links_to_the_open_page() {
        let marked = "<a class=\"x\u{E010}/a/models\u{E011}\"\u{E012}/a/models\u{E011}>";
        assert_eq!(
            english(marked, "/a/models/lif"),
            "<a class=\"x active\" data-status=\"active\" aria-current=\"page\">"
        );
        assert_eq!(english(marked, "/a/modelsx"), "<a class=\"x\">");
    }

    #[test]
    fn words_in_an_address_are_encoded() {
        let marked = "mailto:a?s=\u{E013}\u{E000}k\u{E001}A & B, C\u{E002}\u{E014}";
        assert_eq!(english(marked, "/"), "mailto:a?s=A%20%26%20B%2C%20C");
    }

    #[test]
    fn every_template_is_filled_to_the_end() {
        for part in [TOP, BOTTOM, include_str!("html/home.html"), include_str!("html/simulations.html")] {
            let out = english(part, "/adaptive-intelligence");
            assert!(!out.contains(['\u{E000}', '\u{E001}', '\u{E002}', '\u{E003}']) && !out.contains("{{"));
        }
    }
}
