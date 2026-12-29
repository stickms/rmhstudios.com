//! What a refused request says, in the reader's language.
//!
//! The site's API refuses in English beside a code (`lib/errors/codes.ts`). React carries all the sentences to the
//! browser for the day one is needed. Here the browser asks for the one it needs (`browser/api.rs`).

use std::collections::HashMap;

use serde::Deserialize;
use site_ui::i18n::{Locale, T};

/// One code's sentence: where it is in the catalogs, and its English.
#[derive(Deserialize)]
pub struct Refusal {
    /// `namespace:key`.
    i18n: String,
    text: String,
    /// The sentence when the refusal names a day. The English of such a code is written for each request.
    #[serde(default, rename = "withDate")]
    with_date: Option<Dated>,
}

#[derive(Deserialize)]
struct Dated {
    i18n: String,
    text: String,
}

/// What a sentence may be given (`PARAM_NAMES` in `lib/errors/refusal.ts`).
const GIVEN: [&str; 7] = ["endsAt", "count", "max", "limit", "remaining", "minutes", "days"];
/// As long as one may be.
const LONGEST: usize = 64;

/// The text of a template between its `{{name}}`s.
fn between(template: &str) -> Vec<&str> {
    template
        .split("{{")
        .enumerate()
        .map(|(i, part)| if i == 0 { part } else { part.split_once("}}").map_or("", |(_, after)| after) })
        .collect()
}

/// Whether `english` is `template` with something in place of each `{{name}}`. Codes are not unique on the wire: a
/// code over any other words belongs to somebody else, and the reader gets those words.
fn is_of(template: &str, english: &str) -> bool {
    let parts = between(template);
    let [first, middle @ .., last] = parts.as_slice() else { return template == english };
    let Some(mut rest) = english.strip_prefix(first) else { return false };
    for part in middle {
        let Some(at) = rest.find(part).filter(|at| *at > 0) else { return false };
        rest = &rest[at + part.len()..];
    }
    rest.len() > last.len() && rest.ends_with(last)
}

/// The sentence for `code`, sent with the words `said` and with what `given` finds by name.
pub fn sentence(
    all: &HashMap<String, Refusal>,
    locale: Locale,
    code: &str,
    said: &str,
    given: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    // Wire spellings older than the codes.
    let refusal = all.get(code).or_else(|| all.get(&code.to_ascii_uppercase()))?;
    if refusal.with_date.is_none() && !is_of(&refusal.text, said) {
        return None;
    }
    let given: Vec<(&str, String)> =
        GIVEN.iter().filter_map(|name| Some((*name, given(name).filter(|value| value.len() <= LONGEST)?))).collect();
    let day = given.iter().find(|(name, _)| *name == "endsAt").map(|(_, day)| day.clone());
    let (i18n, english) = match (&refusal.with_date, &day) {
        (Some(dated), Some(_)) => (&dated.i18n, &dated.text),
        _ => (&refusal.i18n, &refusal.text),
    };
    let (namespace, key) = i18n.split_once(':')?;
    let words: T = locale.t(namespace);
    let mut words = words.own(key).unwrap_or(english).to_owned();
    for (name, value) in given.into_iter().chain(day.map(|day| ("date", day))) {
        words = words.replace(&["{{", name, "}}"].concat(), &value);
    }
    // One that still asks for something was sent without it: the server's own words have it.
    (!words.contains("{{")).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> HashMap<String, Refusal> {
        serde_json::from_str(
            r#"{
                "NOT_FOUND": { "i18n": "errors:notFound", "text": "That doesn't exist (or was removed)" },
                "FULL": { "i18n": "errors:full", "text": "You can keep up to {{max}} of them" },
                "COMMUNITY_BANNED": {
                    "i18n": "community-bans:open", "text": "Banned until it is lifted.",
                    "withDate": { "i18n": "community-bans:until", "text": "Banned until {{date}}." }
                }
            }"#,
        )
        .unwrap()
    }

    fn spanish() -> Locale {
        let words = [
            ("errors", vec![("notFound", "Eso no existe"), ("full", "Puedes guardar hasta {{max}}")]),
            ("community-bans", vec![("until", "Expulsado hasta el {{date}}.")]),
        ];
        let catalog = words
            .into_iter()
            .map(|(name, words)| {
                (name.to_owned(), words.into_iter().map(|(k, v)| (k.to_owned(), v.to_owned())).collect())
            })
            .collect();
        Locale::new("es", Box::leak(Box::new(catalog)))
    }

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn a_code_is_said_in_the_readers_language() {
        let words = sentence(&all(), spanish(), "NOT_FOUND", "That doesn't exist (or was removed)", none);
        assert_eq!(words.as_deref(), Some("Eso no existe"));
        let max = |name: &str| (name == "max").then(|| "5".to_owned());
        let words = sentence(&all(), spanish(), "FULL", "You can keep up to 5 of them", max);
        assert_eq!(words.as_deref(), Some("Puedes guardar hasta 5"));
    }

    #[test]
    fn a_code_over_other_words_is_somebody_elses() {
        assert_eq!(sentence(&all(), spanish(), "NOT_FOUND", "Tournament not found", none), None);
        assert_eq!(sentence(&all(), spanish(), "FULL", "You can keep up to  of them", none), None);
        assert_eq!(sentence(&all(), spanish(), "OWN_QUIZ", "This is your quiz", none), None);
    }

    #[test]
    fn a_sentence_without_what_it_needs_is_left_to_the_server() {
        assert_eq!(sentence(&all(), spanish(), "FULL", "You can keep up to 5 of them", none), None);
        let long = |name: &str| (name == "max").then(|| "5".repeat(65));
        assert_eq!(sentence(&all(), spanish(), "FULL", "You can keep up to 5 of them", long), None);
    }

    #[test]
    fn a_day_is_the_readers_whatever_the_server_wrote() {
        let day = |name: &str| (name == "endsAt").then(|| "3 ene 2027, 10:00".to_owned());
        let words = sentence(&all(), spanish(), "community_banned", "Banned until 2027-01-03 09:00 UTC.", day);
        assert_eq!(words.as_deref(), Some("Expulsado hasta el 3 ene 2027, 10:00."));
        let words = sentence(&all(), Locale::ENGLISH, "community_banned", "Banned until 2027-01-03 09:00 UTC.", none);
        assert_eq!(words.as_deref(), Some("Banned until it is lifted."));
    }
}
