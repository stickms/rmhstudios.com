//! Words and figures for these two pages, written the same way by the server and the browser: `Intl`'s forms for the
//! site's nine languages (USD, latin digits), held to what Node writes by the tests below.

use std::collections::BTreeMap;

use site_ui::calc::html::esc;

/// The sentences a page's browser code writes: the server's translations, sent with the page.
#[derive(Clone, Default)]
pub struct Words(pub BTreeMap<String, String>);

impl Words {
    pub fn put(&mut self, key: &str, text: &str) {
        self.0.insert(key.to_owned(), text.to_owned());
    }

    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }

    pub fn fill(&self, key: &str, vars: &[(&str, &str)]) -> String {
        fill(self.get(key), vars)
    }

    /// Escaped, ready for markup.
    pub fn e(&self, key: &str) -> String {
        esc(self.get(key))
    }
}

/// `{{name}}` becomes the value given for `name`, once: what a value holds is never read again.
pub fn fill(text: &str, vars: &[(&str, &str)]) -> String {
    let mut parts = text.split("{{");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let known = part
            .split_once("}}")
            .and_then(|(name, rest)| vars.iter().find(|(var, _)| *var == name.trim()).map(|(_, value)| (value, rest)));
        match known {
            Some((value, rest)) => {
                out.push_str(value);
                out.push_str(rest);
            }
            None => {
                out.push_str("{{");
                out.push_str(part);
            }
        }
    }
    out
}

/// The digits of `v` (not negative) rounded half up to `max` places on its shortest decimal form, as `Intl` rounds,
/// with trailing zeros dropped down to `min`.
fn digits(v: f64, min: usize, max: usize) -> (String, String) {
    let text = format!("{v}");
    let (whole, frac) = text.split_once('.').unwrap_or((&text, ""));
    let mut all: Vec<u8> = whole.bytes().chain(frac.bytes().chain(std::iter::repeat(b'0')).take(max)).collect();
    if frac.as_bytes().get(max).is_some_and(|next| *next >= b'5') {
        let mut at = all.len();
        loop {
            if at == 0 {
                all.insert(0, b'1');
                break;
            }
            at -= 1;
            if all[at] == b'9' {
                all[at] = b'0';
            } else {
                all[at] += 1;
                break;
            }
        }
    }
    let cut = all.len() - max;
    let as_text = |d: &[u8]| d.iter().map(|b| char::from(*b)).collect::<String>();
    let mut frac = as_text(&all[cut..]);
    while frac.len() > min && frac.ends_with('0') {
        frac.pop();
    }
    (as_text(&all[..cut]), frac)
}

/// The figure with the language's marks, without a sign.
fn figure(lang: &str, v: f64, min: usize, max: usize) -> String {
    let (whole, frac) = digits(v.abs(), min, max);
    let (group, point) = match lang {
        "es" | "pt" => (".", ","),
        "fr" => ("\u{202f}", ","),
        "ru" => ("\u{a0}", ","),
        _ => (",", "."),
    };
    let together = lang == "es" && whole.len() < 5;
    let mut out = String::new();
    for (at, digit) in whole.char_indices() {
        let left = whole.len() - at;
        // Hindi groups three, then twos.
        let breaks =
            if lang == "hi" { left == 3 || (left > 3 && (left - 3).is_multiple_of(2)) } else { left.is_multiple_of(3) };
        if at > 0 && !together && breaks {
            out.push_str(group);
        }
        out.push(digit);
    }
    if !frac.is_empty() {
        out.push_str(point);
        out.push_str(&frac);
    }
    out
}

fn minus(lang: &str, v: f64, shown: &str) -> &'static str {
    let zero = !shown.bytes().any(|b| (b'1'..=b'9').contains(&b));
    if v >= 0.0 || zero {
        ""
    } else if lang == "ar" {
        "\u{200e}-"
    } else {
        "-"
    }
}

/// US dollars with `places` decimals.
pub fn money(lang: &str, v: f64, places: usize) -> String {
    let n = figure(lang, v, places, places);
    let s = minus(lang, v, &n);
    match lang {
        "zh" => format!("{s}US${n}"),
        "ar" => format!("\u{200f}{s}{n}\u{a0}US$"),
        "es" => format!("{s}{n}\u{a0}US$"),
        "fr" => format!("{s}{n}\u{a0}$US"),
        "pt" => format!("{s}US$\u{a0}{n}"),
        "ru" => format!("{s}{n}\u{a0}$"),
        _ => format!("{s}${n}"),
    }
}

/// At most one decimal.
pub fn number(lang: &str, v: f64) -> String {
    let n = figure(lang, v, 0, 1);
    [minus(lang, v, &n), &n].concat()
}

/// `v` percent, with its sign unless it is zero.
pub fn percent(lang: &str, v: f64) -> String {
    let n = figure(lang, v, 0, 1);
    let zero = !n.bytes().any(|b| (b'1'..=b'9').contains(&b));
    let sign = if zero {
        ""
    } else if v < 0.0 {
        "-"
    } else {
        "+"
    };
    match lang {
        "ar" if zero => format!("{n}\u{200e}%\u{200e}"),
        "ar" => format!("\u{200e}{sign}{n}\u{200e}%\u{200e}"),
        "es" | "fr" | "ru" => format!("{sign}{n}\u{a0}%"),
        _ => format!("{sign}{n}%"),
    }
}

/// `Intl.ListFormat`, long conjunction.
pub fn list(lang: &str, items: &[&str]) -> String {
    let Some((last, rest)) = items.split_last() else { return String::new() };
    if rest.is_empty() {
        return (*last).to_owned();
    }
    let (between, and) = match lang {
        "zh" => ("、", "和"),
        "ja" => ("、", "、"),
        "ar" => (" و", " و"),
        "hi" => (", ", if rest.len() > 1 { ", और " } else { " और " }),
        "es" => (", ", " y "),
        "fr" => (", ", " et "),
        "pt" => (", ", " e "),
        "ru" => (", ", " и "),
        _ => (", ", if rest.len() > 1 { ", and " } else { " and " }),
    };
    [&rest.join(between), and, last].concat()
}

/// `Number.prototype.toFixed` for one decimal: a tie goes up.
pub fn fixed1(v: f64) -> String {
    let quarter = v * 4.0;
    let tie = quarter.fract() == 0.0 && (quarter % 2.0).abs() == 1.0;
    if tie { format!("{:.1}", v + 0.01) } else { format!("{v:.1}") }
}

/// `Number(text)` for what a field or an address gives.
pub fn js_number(text: Option<&str>) -> f64 {
    match text.map(str::trim) {
        None => f64::NAN,
        Some("") => 0.0,
        Some(t) if t.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) => t.parse().unwrap_or(f64::NAN),
        Some(_) => f64::NAN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_is_intls() {
        let said = ["en", "zh", "ar", "hi", "es", "fr", "pt", "ru", "ja"].map(|l| money(l, 1234.5, 2));
        assert_eq!(
            said,
            [
                "$1,234.50",
                "US$1,234.50",
                "\u{200f}1,234.50\u{a0}US$",
                "$1,234.50",
                "1234,50\u{a0}US$",
                "1\u{202f}234,50\u{a0}$US",
                "US$\u{a0}1.234,50",
                "1\u{a0}234,50\u{a0}$",
                "$1,234.50"
            ]
        );
        assert_eq!(money("en", -1_234_567.0, 0), "-$1,234,567");
        assert_eq!(money("hi", 1_234_567.5, 2), "$12,34,567.50");
        assert_eq!(money("es", 1_234_567.5, 2), "1.234.567,50\u{a0}US$");
        assert_eq!(money("ar", -12.5, 2), "\u{200f}\u{200e}-12.50\u{a0}US$");
        assert_eq!((money("en", 999.995, 2), money("en", 100.5, 0)), ("$1,000.00".into(), "$101".into()));
    }

    #[test]
    fn figures_percents_and_lists_are_intls() {
        assert_eq!(number("en", 1_234_567.25), "1,234,567.3");
        assert_eq!((number("es", 12345.0), number("fr", 1234.0)), ("12.345".into(), "1\u{202f}234".into()));
        assert_eq!(
            (percent("en", -5.25), percent("en", 12.5), percent("en", 0.0)),
            ("-5.3%".into(), "+12.5%".into(), "0%".into())
        );
        assert_eq!(percent("fr", -5.3), "-5,3\u{a0}%");
        assert_eq!(percent("ar", 12.5), "\u{200e}+12.5\u{200e}%\u{200e}");
        assert_eq!(list("en", &["A", "B", "C"]), "A, B, and C");
        assert_eq!(list("hi", &["A", "B"]), "A और B");
        assert_eq!(list("ja", &["A", "B", "C"]), "A、B、C");
        assert_eq!((fixed1(1.25), fixed1(1.35), fixed1(180.0)), ("1.3".into(), "1.4".into(), "180.0".into()));
    }
}
