//! What the server wrote in English and `Intl` writes in the reader's language: money, figures and moments.

use js_sys::{Array, Function, Object, Reflect};
use site_ui::browser::{dom, field};
use site_ui::i18n::Locale;
use wasm_bindgen::JsValue;
use web_sys::Element;

/// An attribute that holds a number, the limits it is written with, and whether it is a percentage.
type Kind = (&'static str, &'static [(&'static str, i32)], bool);

fn options(of: &[(&str, JsValue)]) -> Object {
    let options = Object::new();
    for (key, value) in of {
        let _ = Reflect::set(&options, &(*key).into(), value);
    }
    options
}

fn formatter(locale: &str, of: &[(&str, JsValue)]) -> js_sys::Intl::NumberFormat {
    js_sys::Intl::NumberFormat::new(&Array::of1(&locale.into()), &options(of))
}

fn number(format: &js_sys::Intl::NumberFormat, n: f64) -> Option<String> {
    let run: Function = format.format();
    run.call1(format, &n.into()).ok()?.as_string()
}

/// `currencyDigits`.
pub fn digits(currency: &str) -> u32 {
    let format = formatter("en", &[("style", "currency".into()), ("currency", currency.into())]);
    let places = field(&format.resolved_options(), "maximumFractionDigits").as_f64();
    places.map_or(2, |n| n as u32)
}

/// Writes again everything under `root` that says how to.
pub fn localize(root: &Element) {
    let lang = Locale::current().code;
    for element in dom::all::<Element>(root, "[data-money]") {
        let given = element.get_attribute("data-money").and_then(|v| v.parse::<f64>().ok());
        let (Some(amount), Some(currency)) = (given, element.get_attribute("data-currency")) else { continue };
        let places = digits(&currency);
        let major = element.get_attribute("data-units").is_some();
        let amount = if major { amount } else { amount / 10_f64.powi(places as i32) };
        let format = formatter(
            lang,
            &[("style", "currency".into()), ("currency", currency.into()), ("maximumFractionDigits", places.into())],
        );
        if let Some(text) = number(&format, amount) {
            element.set_text_content(Some(&text));
        }
    }
    let kinds: [Kind; 3] = [
        ("data-number", &[], false),
        ("data-percent", &[("maximumFractionDigits", 0)], true),
        ("data-decimal", &[("maximumFractionDigits", 1)], false),
    ];
    for (name, limits, percent) in kinds {
        let mut given: Vec<(&str, JsValue)> = limits.iter().map(|(k, v)| (*k, (*v).into())).collect();
        if percent {
            given.push(("style", "percent".into()));
        }
        let format = formatter(lang, &given);
        for element in dom::all::<Element>(root, &format!("[{name}]")) {
            let value = element.get_attribute(name).and_then(|v| v.parse::<f64>().ok());
            if let Some(text) = value.and_then(|v| number(&format, v)) {
                element.set_text_content(Some(&text));
            }
        }
    }
    for element in dom::all::<Element>(root, "time[data-datetime]") {
        if let Some(at) = element.get_attribute("data-datetime") {
            element.set_text_content(Some(&moment(&at)));
        }
    }
    for element in dom::all::<Element>(root, "[data-at][data-say-label]") {
        let at = element.get_attribute("data-at").unwrap_or_default();
        let label = element.get_attribute("data-say-label").unwrap_or_default().replace("{{date}}", &moment(&at));
        let _ = element.set_attribute("aria-label", &label);
    }
}

/// `toLocaleString`, where the reader is.
fn moment(at: &str) -> String {
    js_sys::Date::new(&at.into()).to_locale_string(Locale::current().code, &Object::new()).into()
}

/// The plural category of `n` in the page's language.
pub fn category(n: f64) -> String {
    let lang = Array::of1(&Locale::current().code.into());
    js_sys::Intl::PluralRules::new(&lang, &Object::new()).select(n).into()
}
