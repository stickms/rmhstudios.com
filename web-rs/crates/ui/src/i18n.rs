//! Translations. The catalogs are the site's own (`locales/`), read once at start and kept for the life of the process,
//! so a translated string is a `&'static str` and drawing one copies nothing until it is written out.
//!
//! The English is in the call, as in React: `t.s("privacy-title", "Privacy Policy")`. English pages read no catalog.
//! `scripts/web-rs/__tests__/web-rs.test.ts` holds each call to the English catalog, so keep key and text literal.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt::Display;

#[cfg(not(feature = "hydrate"))]
use leptos::prelude::*;

use crate::dates::DayWords;

/// The namespaces the ported pages read. `scripts/web-rs/bridge.ts` ships exactly these.
pub const NAMESPACES_JSON: &str = include_str!("../namespaces.json");

/// Each namespace the islands read, with its keys (`build.rs`).
#[cfg(feature = "ssr")]
static ISLAND_WORDS: &[(&str, &[&str])] = include!(concat!(env!("OUT_DIR"), "/island_words.rs"));

/// Languages with an address of their own (`/es/privacy`), in the order `lib/i18n/url-locale.ts` lists them.
pub const URL_LOCALES: [&str; 8] = ["zh", "ar", "hi", "es", "fr", "pt", "ru", "ja"];

/// Every page with an address per language (`lib/i18n/localized-paths.ts`), those React still draws included, because
/// links to them carry the language too. Titles under `/games/` are in it as well, on the
/// server: only it has the list of them.
const LOCALIZED: [&str; 7] = ["/", "/games", "/library", "/privacy", "/terms", "/cookies", "/copyright"];

pub fn is_localized(path: &str) -> bool {
    #[cfg(feature = "ssr")]
    if crate::pages::games::is_localized(path) {
        return true;
    }
    LOCALIZED.contains(&path)
}

/// `/es/privacy`, and `/es` for the home page.
pub fn with_locale(code: &str, path: &str) -> String {
    if path == "/" { format!("/{code}") } else { format!("/{code}{path}") }
}

/// `LOCALES` and `LOCALE_LABELS` of `lib/i18n/config.ts`.
pub const LOCALES: [(&str, &str); 9] = [
    ("en", "English"),
    ("zh", "中文"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
    ("es", "Español"),
    ("fr", "Français"),
    ("pt", "Português"),
    ("ru", "Русский"),
    ("ja", "日本語"),
];

pub type Catalog = HashMap<String, HashMap<String, String>>;

/// The language a page is drawn in.
#[derive(Clone, Copy)]
pub struct Locale {
    pub code: &'static str,
    catalog: Option<&'static Catalog>,
    days: Option<&'static DayWords>,
}

impl Locale {
    pub const ENGLISH: Locale = Locale { code: "en", catalog: None, days: None };

    pub fn new(code: &'static str, catalog: &'static Catalog) -> Self {
        Self { code, catalog: Some(catalog), days: None }
    }

    pub fn with_days(self, days: Option<&'static DayWords>) -> Self {
        Self { days, ..self }
    }

    pub fn days(self) -> Option<&'static DayWords> {
        self.days
    }

    /// The page's language: what the server was asked to draw, or in the browser what the page says it was drawn in.
    pub fn current() -> Self {
        #[cfg(feature = "hydrate")]
        return crate::browser::page_locale();
        #[cfg(not(feature = "hydrate"))]
        expect_context::<Locale>()
    }

    /// `lib/i18n/config.ts` `dirFor`.
    pub fn dir(self) -> &'static str {
        if matches!(self.code, "ar" | "fa" | "ur" | "he") { "rtl" } else { "ltr" }
    }

    /// The translations the page's islands use, as `#rmh-words` holds them. None in English.
    #[cfg(feature = "ssr")]
    pub fn island_words(self) -> Option<String> {
        let catalog = self.catalog?;
        let words: HashMap<_, HashMap<_, _>> = ISLAND_WORDS
            .iter()
            .filter_map(|(namespace, keys)| {
                let of_key = |word: &str| {
                    let base = |word: &str| keys.contains(&word);
                    base(word) || word.rsplit_once('_').is_some_and(|(key, _plural)| base(key))
                };
                Some((*namespace, catalog.get(*namespace)?.iter().filter(|(key, _)| of_key(key)).collect()))
            })
            .collect();
        serde_json::to_string(&words).ok()
    }

    /// [`Self::island_words`] and the whole of one namespace, for a page whose own browser code says it.
    #[cfg(feature = "ssr")]
    pub fn words_with(self, namespace: &str) -> Option<String> {
        let mut words: serde_json::Value = serde_json::from_str(&self.island_words()?).ok()?;
        words[namespace] = serde_json::to_value(self.catalog?.get(namespace)?).ok()?;
        serde_json::to_string(&words).ok()
    }

    pub fn t(self, namespace: &str) -> T {
        T { code: self.code, strings: self.catalog.and_then(|c| c.get(namespace)) }
    }
}

/// One namespace's strings in the page's language.
#[derive(Clone, Copy)]
pub struct T {
    code: &'static str,
    strings: Option<&'static HashMap<String, String>>,
}

pub fn use_t(namespace: &str) -> T {
    Locale::current().t(namespace)
}

impl T {
    /// The catalog's word for `key`, for English that comes from the build and not from the code.
    pub fn own(self, key: &str) -> Option<&'static str> {
        self.strings?.get(key).map(String::as_str).filter(|s| !s.is_empty())
    }

    pub fn s(self, key: &str, english: &'static str) -> &'static str {
        self.own(key).unwrap_or(english)
    }

    /// `{{name}}` in the text is replaced by the value given for `name`.
    pub fn with(self, key: &str, english: &'static str, vars: &[(&str, &dyn Display)]) -> Cow<'static, str> {
        fill(self.s(key, english), vars)
    }

    /// A counted phrase: the form the language's plural rules pick for `count`, which fills `{{count}}`.
    pub fn count(self, key: &str, one: &'static str, other: &'static str, count: usize) -> Cow<'static, str> {
        let own = self.strings.and_then(|_| {
            self.own(&format!("{key}_{}", plural(self.code, count)))
                .or_else(|| self.own(&format!("{key}_other")))
                .or_else(|| self.own(key))
        });
        fill(own.unwrap_or(if count == 1 { one } else { other }), &[("count", &count)])
    }
}

/// The CLDR category of `count` things in a language.
#[cfg(feature = "ssr")]
fn plural(code: &str, count: usize) -> &'static str {
    use icu_plurals::{PluralCategory, PluralRules};
    let rules = code.parse::<icu_locale_core::Locale>().ok().and_then(|l| PluralRules::try_new_cardinal(l.into()).ok());
    match rules.map(|r| r.category_for(count)) {
        Some(PluralCategory::Zero) => "zero",
        Some(PluralCategory::One) => "one",
        Some(PluralCategory::Two) => "two",
        Some(PluralCategory::Few) => "few",
        Some(PluralCategory::Many) => "many",
        _ => "other",
    }
}

#[cfg(not(feature = "ssr"))]
fn plural(code: &str, count: usize) -> String {
    let languages = js_sys::Array::of1(&code.into());
    js_sys::Intl::PluralRules::new(&languages, &js_sys::Object::new()).select(count as f64).into()
}

fn fill(text: &'static str, vars: &[(&str, &dyn Display)]) -> Cow<'static, str> {
    let mut parts = text.split("{{");
    let first = parts.next().unwrap_or_default();
    if first.len() == text.len() {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    out.push_str(first);
    for part in parts {
        let known = part
            .split_once("}}")
            .and_then(|(name, rest)| vars.iter().find(|(var, _)| *var == name.trim()).map(|(_, value)| (value, rest)));
        match known {
            Some((value, rest)) => {
                out.push_str(&value.to_string());
                out.push_str(rest);
            }
            None => {
                out.push_str("{{");
                out.push_str(part);
            }
        }
    }
    Cow::Owned(out)
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;

    fn locale(code: &'static str, strings: &[(&str, &str)]) -> Locale {
        let ns = strings.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Locale::new(code, Box::leak(Box::new(HashMap::from([("ns".to_string(), ns)]))))
    }

    #[test]
    fn english_is_the_call() {
        let t = Locale::ENGLISH.t("ns");
        assert_eq!(t.s("a", "Hello"), "Hello");
        assert_eq!(t.with("a", "By {{name}}, {{ name }} {{gone}}", &[("name", &"Ada")]), "By Ada, Ada {{gone}}");
        assert_eq!(t.count("n", "{{count}} day", "{{count}} days", 1), "1 day");
        assert_eq!(t.count("n", "{{count}} day", "{{count}} days", 0), "0 days");
    }

    #[test]
    fn a_missing_or_empty_translation_is_english() {
        let t = locale("es", &[("a", "Hola"), ("b", "")]).t("ns");
        assert_eq!((t.s("a", "Hello"), t.s("b", "Bye"), t.s("c", "Yes")), ("Hola", "Bye", "Yes"));
        assert_eq!(locale("es", &[]).t("other").s("a", "Hello"), "Hello");
    }

    #[test]
    fn a_count_takes_the_languages_own_form() {
        let t = locale("ru", &[("n_one", "{{count}} день"), ("n_few", "{{count}} дня"), ("n_many", "{{count}} дней")])
            .t("ns");
        let say = |n| t.count("n", "{{count}} day", "{{count}} days", n).into_owned();
        assert_eq!([say(1), say(3), say(5), say(21)], ["1 день", "3 дня", "5 дней", "21 день"]);
    }
}
