//! Dates, numbers and lists as the page's language writes them (`Intl`). In a test they are left as they are.

#[cfg(not(target_arch = "wasm32"))]
use crate::engine;

#[cfg(target_arch = "wasm32")]
mod real {
    use js_sys::{Array, Date, Intl, Object, Reflect};
    use wasm_bindgen::{JsCast, JsValue};

    fn options(pairs: &[(&str, JsValue)]) -> Object {
        let object = Object::new();
        for (name, value) in pairs {
            let _ = Reflect::set(&object, &(*name).into(), value);
        }
        object
    }

    fn language() -> Array {
        Array::of1(&kit::words::language().into())
    }

    fn format(format: js_sys::Function, value: &JsValue) -> String {
        format.call1(&JsValue::NULL, value).ok().and_then(|said| said.as_string()).unwrap_or_default()
    }

    pub fn date(instant: &str, time: bool, utc: bool) -> String {
        let mut pairs = vec![("dateStyle", JsValue::from("medium"))];
        if time {
            pairs.push(("timeStyle", "short".into()));
        }
        if utc {
            pairs.push(("timeZone", "UTC".into()));
        }
        let date = Date::new(&instant.into());
        if date.get_time().is_nan() {
            return instant.into();
        }
        let fmt = Intl::DateTimeFormat::new(&language(), &options(&pairs));
        format(fmt.format(), &date)
    }

    pub fn number(value: f64, signed: bool) -> String {
        let mut pairs = vec![("maximumFractionDigits", JsValue::from(1))];
        if signed {
            pairs.push(("signDisplay", "exceptZero".into()));
        }
        let fmt = Intl::NumberFormat::new(&language(), &options(&pairs));
        format(fmt.format(), &value.into())
    }

    pub fn list(all: &[&str]) -> String {
        let made = options(&[("style", "long".into()), ("type", "conjunction".into())]);
        let joined: Array = all.iter().map(|name| JsValue::from(*name)).collect();
        let intl: JsValue = Reflect::get(&js_sys::global(), &"Intl".into()).unwrap_or_default();
        let call = || -> Option<String> {
            let class: js_sys::Function = Reflect::get(&intl, &"ListFormat".into()).ok()?.dyn_into().ok()?;
            let format = Reflect::construct(&class, &Array::of2(&language(), &made)).ok()?;
            let method: js_sys::Function = Reflect::get(&format, &"format".into()).ok()?.dyn_into().ok()?;
            method.call1(&format, &joined).ok()?.as_string()
        };
        call().unwrap_or_else(|| all.join(", "))
    }

    pub fn zone() -> String {
        let fmt = Intl::DateTimeFormat::new(&Array::new(), &Object::new());
        let zone = Reflect::get(&fmt.resolved_options(), &"timeZone".into()).ok().and_then(|zone| zone.as_string());
        zone.filter(|zone| !zone.is_empty()).unwrap_or_else(|| "UTC".into())
    }
}

#[cfg(target_arch = "wasm32")]
pub use real::{date, list, number, zone};

#[cfg(not(target_arch = "wasm32"))]
pub fn date(instant: &str, _time: bool, _utc: bool) -> String {
    instant.into()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn number(value: f64, signed: bool) -> String {
    let said = engine::num(engine::round1(value));
    if signed && value > 0.0 { ["+", &said].concat() } else { said }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn zone() -> String {
    "UTC".into()
}

/// `encodeURIComponent`, for an id in an address.
pub fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push('%');
            for nibble in [byte >> 4, byte & 15] {
                out.push(char::from_digit(u32::from(nibble), 16).unwrap_or('0').to_ascii_uppercase());
            }
        }
    }
    out
}

/// A percent-encoded part of an address, read.
pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let pair = text.get(i + 1..i + 3).and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match pair.filter(|_| bytes[i] == b'%') {
            Some(byte) => (out.push(byte), i += 3),
            None => (out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] }), i += 1),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

