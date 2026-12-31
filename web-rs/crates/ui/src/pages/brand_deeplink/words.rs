//! What the build left open in a page: each `t()` of the React components, and the walk's headlines, which are cut into
//! words and letters as `Kinetic` (`clinic/ClinicPage.tsx`) cuts them.

use serde::Deserialize;

use crate::calc::html::esc;
use crate::i18n::T;

/// One `t()`: its key, its English and its values, which may hold marks of their own.
#[derive(Deserialize)]
pub struct Word {
    k: String,
    d: String,
    #[serde(default)]
    v: Vec<(String, String)>,
}

pub type Words = Vec<Word>;

/// `\u{E000}<n>\u{E001}` is the nth word; `\u{E002}<n>,<n>l\u{E003}` a headline of those words, `l` the lighter ones.
const WORD: char = '\u{E000}';
const WORD_END: char = '\u{E001}';
const HEADLINE: char = '\u{E002}';
const HEADLINE_END: char = '\u{E003}';

/// The nth word as it reads, not yet escaped.
fn said(at: usize, words: &[Word], t: T, deep: u8) -> String {
    let Some(word) = words.get(at) else { return String::new() };
    let mut out = t.own(&word.k).unwrap_or(&word.d).to_owned();
    for (name, value) in &word.v {
        let value = if deep < 3 { plain(value, words, t, deep + 1) } else { String::new() };
        out = out.replace(&["{{", name, "}}"].concat(), &value);
    }
    out
}

/// A value with its marks said.
fn plain(text: &str, words: &[Word], t: T, deep: u8) -> String {
    let mut parts = text.split(WORD);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (at, rest) = part.split_once(WORD_END).unwrap_or(("", part));
        if let Ok(at) = at.parse() {
            out.push_str(&said(at, words, t, deep));
        }
        out.push_str(rest);
    }
    out
}

/// Letters that join or stack are never cut apart: those words move as one.
fn whole(word: &str) -> bool {
    word.chars().any(|c| !matches!(c, ' '..='\u{24f}' | '\u{2000}'..='\u{206f}'))
}

fn headline(spec: &str, words: &[Word], t: T) -> String {
    let mut n = 0;
    let parts: Vec<String> = spec
        .split(',')
        .filter_map(|part| {
            let light = part.ends_with('l');
            let at: usize = part.trim_end_matches('l').parse().ok()?;
            let inner: Vec<String> = said(at, words, t, 0)
                .split_whitespace()
                .map(|word| {
                    let units: Vec<String> =
                        if whole(word) { vec![word.to_owned()] } else { word.chars().map(String::from).collect() };
                    let letters: String = units
                        .iter()
                        .map(|unit| {
                            let letter = format!("<span class=\"dlc-c\" style=\"--i:{n}\">{}</span>", esc(unit));
                            n += 1;
                            letter
                        })
                        .collect();
                    format!("<span class=\"dlc-w\" aria-hidden=\"true\">{letters}</span>")
                })
                .collect();
            let inner = inner.join(" ");
            Some(if light { format!("<span class=\"dlc-lt\">{inner}</span>") } else { inner })
        })
        .collect();
    parts.join(" ")
}

/// `html` with every mark filled.
pub fn expand(html: &str, words: &[Word], t: T) -> String {
    let mut out = String::with_capacity(html.len() + html.len() / 4);
    let mut rest = html;
    while let Some(at) = rest.find([WORD, HEADLINE]) {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let headed = rest.starts_with(HEADLINE);
        let end = if headed { HEADLINE_END } else { WORD_END };
        let Some((mark, after)) = rest[WORD.len_utf8()..].split_once(end) else { break };
        if headed {
            out.push_str(&headline(mark, words, t));
        } else if let Ok(at) = mark.parse() {
            out.push_str(&esc(&said(at, words, t, 0)));
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Locale;

    fn word(k: &str, d: &str, v: &[(&str, &str)]) -> Word {
        Word { k: k.into(), d: d.into(), v: v.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect() }
    }

    #[test]
    fn a_mark_is_filled_with_its_values_and_escaped() {
        let words = [word("a", "Back to <{{room}}>", &[("room", "\u{E000}1\u{E001}")]), word("b", "A & B", &[])];
        let t = Locale::ENGLISH.t("c-deeplink");
        assert_eq!(expand("<p>\u{E000}0\u{E001}</p>", &words, t), "<p>Back to &lt;A &amp; B&gt;</p>");
    }

    #[test]
    fn a_headline_counts_its_letters_across_its_parts() {
        let words = [word("a", "Hi all", &[]), word("b", "ok", &[])];
        let html = expand("\u{E002}0,1l\u{E003}", &words, Locale::ENGLISH.t("c-deeplink"));
        assert_eq!(html.matches("dlc-c").count(), 7);
        assert!(html.contains("--i:6\">k</span></span></span>"));
        assert!(html.contains("<span class=\"dlc-lt\">"));
    }
}
