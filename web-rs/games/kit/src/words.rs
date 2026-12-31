//! Translations, as the site's pages read them (`web-rs/crates/ui/src/i18n.rs`): the English is in the call and the
//! page carries the game's namespaces in any other language (`#play-words`).

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fmt::Display;

pub type Catalogs = BTreeMap<String, BTreeMap<String, String>>;

thread_local! {
    static LANGUAGE: Cell<(&'static str, Option<&'static Catalogs>)> = const { Cell::new(("en", None)) };
}

/// The page's language and words, for as long as the page lasts.
pub fn provide(code: String, words: Option<Catalogs>) {
    let words = words.map(|words| &*Box::leak(Box::new(words)));
    LANGUAGE.set((Box::leak(code.into_boxed_str()), words));
}

pub fn language() -> &'static str {
    LANGUAGE.get().0
}

/// One namespace in the page's language.
#[derive(Clone, Copy)]
pub struct T(Option<&'static BTreeMap<String, String>>);

pub fn use_t(namespace: &str) -> T {
    T(LANGUAGE.get().1.and_then(|words| words.get(namespace)))
}

impl T {
    pub fn own(self, key: &str) -> Option<&'static str> {
        self.0?.get(key).map(String::as_str).filter(|word| !word.is_empty())
    }

    pub fn s(self, key: &str, english: &'static str) -> &'static str {
        self.own(key).unwrap_or(english)
    }

    /// The word for a key made from an id, whose English is in a table.
    pub fn of<'a>(self, key: &str, english: &'a str) -> &'a str {
        self.own(key).unwrap_or(english)
    }

    /// `{{name}}` in the text is replaced by the value given for `name`. A `count` among them picks the plural, as
    /// i18next's does.
    pub fn with(self, key: &str, english: &'static str, vars: &[(&str, &dyn Display)]) -> Cow<'static, str> {
        let count = vars.iter().find(|(name, _)| *name == "count").and_then(|(_, n)| n.to_string().parse().ok());
        if let Some(own) = count.and_then(|n| self.counted(key, n)) {
            return fill(own, vars);
        }
        fill(self.s(key, english), vars)
    }

    fn counted(self, key: &str, count: i64) -> Option<&'static str> {
        self.0?;
        self.own(&[key, "_", &plural(count)].concat()).or_else(|| self.own(&[key, "_other"].concat()))
    }

    /// A counted phrase: the form the language's plural rules pick for `count`, which fills `{{count}}`.
    pub fn count(self, key: &str, one: &'static str, other: &'static str, count: i64) -> Cow<'static, str> {
        let own = self.counted(key, count).or_else(|| self.own(key));
        fill(own.unwrap_or(if count == 1 { one } else { other }), &[("count", &count)])
    }
}

fn fill(text: &'static str, vars: &[(&str, &dyn Display)]) -> Cow<'static, str> {
    if !text.contains("{{") {
        return Cow::Borrowed(text);
    }
    let mut parts = text.split("{{");
    let mut out = parts.next().unwrap_or_default().to_owned();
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

#[cfg(target_arch = "wasm32")]
fn plural(count: i64) -> String {
    let languages = js_sys::Array::of1(&language().into());
    js_sys::Intl::PluralRules::new(&languages, &js_sys::Object::new()).select(count as f64).into()
}

#[cfg(not(target_arch = "wasm32"))]
fn plural(count: i64) -> String {
    if count == 1 { "one" } else { "other" }.to_owned()
}

/// The day of an ISO time as the page's language writes it (`formatDate`); in a test, the day as it was written.
#[cfg(target_arch = "wasm32")]
pub fn date(written: &str) -> String {
    let when = js_sys::Date::new(&written.into());
    when.to_locale_date_string(language(), &js_sys::Object::new()).into()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn date(written: &str) -> String {
    written.get(..10).unwrap_or(written).to_owned()
}

/// A whole number as the page's language writes it (`formatNumber`).
#[cfg(target_arch = "wasm32")]
pub fn number(value: f64) -> String {
    js_sys::Number::from(value).to_locale_string(language()).into()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn number(value: f64) -> String {
    let digits = (value.abs() as i64).to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if value < 0.0 { ["-", &out].concat() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_the_call_and_a_catalog_goes_before_it() {
        let t = use_t("ns");
        assert_eq!(t.with("a", "By {{name}} {{gone}}", &[("name", &"Ada")]), "By Ada {{gone}}");
        assert_eq!(t.count("n", "{{count}} day", "{{count}} days", 2), "2 days");
        let words = [("ns".to_owned(), [("a".to_owned(), "Hola".to_owned()), ("b".to_owned(), String::new())].into())];
        provide("es".into(), Some(words.into()));
        let t = use_t("ns");
        assert_eq!([t.s("a", "Hello"), t.s("b", "Bye"), t.of("c", "Yes")], ["Hola", "Bye", "Yes"]);
        provide("en".into(), None);
    }

    #[test]
    fn numbers_have_their_commas() {
        assert_eq!([number(0.0), number(1234.0), number(-1234567.0)], ["0", "1,234", "-1,234,567"]);
    }
}
