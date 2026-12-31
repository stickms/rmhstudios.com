//! How the tabs write numbers, days and lists. The browser has `Intl`; the server writes them as English does (the
//! browser redraws the page in its language as soon as it mounts).

use site_ui::dates::{Day, Moment};
#[cfg(feature = "hydrate")]
use site_ui::i18n::Locale;

/// `n` with at most `digits` after the point.
pub fn decimal(n: f64, digits: u32) -> String {
    #[cfg(feature = "hydrate")]
    {
        intl_number(n, &[("maximumFractionDigits", digits.into())])
    }
    #[cfg(not(feature = "hydrate"))]
    {
        group(n, digits)
    }
}

pub fn number(n: f64) -> String {
    decimal(n, 3)
}

/// A fraction of one as a percent.
pub fn percent(fraction: f64, digits: u32) -> String {
    #[cfg(feature = "hydrate")]
    {
        intl_number(fraction, &[("style", "percent".into()), ("maximumFractionDigits", digits.into())])
    }
    #[cfg(not(feature = "hydrate"))]
    {
        format!("{}%", group(fraction * 100.0, digits))
    }
}

pub fn usd(n: f64) -> String {
    #[cfg(feature = "hydrate")]
    {
        let options =
            [("style", "currency".into()), ("currency", "USD".into()), ("maximumFractionDigits", 0_u32.into())];
        intl_number(n, &options)
    }
    #[cfg(not(feature = "hydrate"))]
    {
        format!("${}", group(n, 0))
    }
}

#[cfg(feature = "hydrate")]
fn intl_number(n: f64, options: &[(&str, wasm_bindgen::JsValue)]) -> String {
    let object = js_sys::Object::new();
    for (name, value) in options {
        let _ = js_sys::Reflect::set(&object, &(*name).into(), value);
    }
    let locales = js_sys::Array::of1(&Locale::current().code.into());
    let format = js_sys::Intl::NumberFormat::new(&locales, &object).format();
    format.call1(&wasm_bindgen::JsValue::NULL, &n.into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

#[cfg_attr(feature = "hydrate", allow(dead_code))]
fn group(n: f64, digits: u32) -> String {
    let mut text = format!("{:.*}", digits as usize, n);
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_owned();
    }
    let (sign, text) = text.strip_prefix('-').map_or(("", text.as_str()), |rest| ("-", rest));
    let (whole, part) = text.split_once('.').map_or((text, None), |(w, p)| (w, Some(p)));
    let mut out = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if let Some(part) = part {
        out.push('.');
        out.push_str(part);
    }
    out
}

/// A `YYYY-MM-DD` (or an ISO instant), as a UTC day.
pub fn day(text: &str, form: Day) -> String {
    let moment = match text.len() {
        7 => Moment::read(&format!("{text}-01T00:00:00Z")),
        10 => Moment::read(&format!("{text}T00:00:00Z")),
        _ => Moment::read(text),
    };
    moment.map_or_else(|| text.to_owned(), |m| crate::ui::when::written(m, form))
}

/// `2026–2027` in a left-to-right isolate (`cycleLabelIsolated`).
pub fn cycle(year: i32) -> String {
    format!("\u{2066}{}\u{2013}{year}\u{2069}", year - 1)
}

/// `Intl.ListFormat`: `unit` is `a, b` and `conjunction` is `a, b, and c`.
pub fn list(items: &[String], conjunction: bool) -> String {
    #[cfg(feature = "hydrate")]
    if let Some(said) = intl_list(items, conjunction) {
        return said;
    }
    match items {
        [a, b] if conjunction => format!("{a} and {b}"),
        [head @ .., last] if conjunction && !head.is_empty() => format!("{}, and {last}", head.join(", ")),
        _ => items.join(", "),
    }
}

#[cfg(feature = "hydrate")]
fn intl_list(items: &[String], conjunction: bool) -> Option<String> {
    use wasm_bindgen::{JsCast, JsValue};
    let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    let maker = js_sys::Reflect::get(&intl, &"ListFormat".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
    let options = js_sys::Object::new();
    let (kind, style) = if conjunction { ("conjunction", "long") } else { ("unit", "short") };
    let _ = js_sys::Reflect::set(&options, &"type".into(), &kind.into());
    let _ = js_sys::Reflect::set(&options, &"style".into(), &style.into());
    let args = js_sys::Array::of2(&js_sys::Array::of1(&Locale::current().code.into()), &options);
    let format = js_sys::Reflect::construct(&maker, &args).ok()?;
    let run = js_sys::Reflect::get(&format, &"format".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
    let items: js_sys::Array = items.iter().map(|i| JsValue::from_str(i)).collect();
    run.call1(&format, &items).ok()?.as_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_numbers() {
        assert_eq!(group(1234567.0, 0), "1,234,567");
        assert_eq!(group(3.5, 3), "3.5");
        assert_eq!(group(-12.0, 1), "-12");
        assert_eq!(cycle(2027), "\u{2066}2026\u{2013}2027\u{2069}");
    }
}
