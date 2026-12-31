//! Dates, sizes and times as the reader's language writes them (`Intl`). Natively plain ones, for the tests.

/// `formatRelativeTime`: "3 days ago". `at` and `now` are milliseconds.
pub fn relative(at: f64, now: f64) -> String {
    let seconds = ((at - now) / 1000.0).round();
    let units: [(&str, f64); 5] =
        [("year", 31_536_000.0), ("month", 2_592_000.0), ("day", 86_400.0), ("hour", 3_600.0), ("minute", 60.0)];
    let (unit, size) = units.into_iter().find(|(_, size)| seconds.abs() >= *size).unwrap_or(("second", 1.0));
    say_relative((seconds / size).round(), unit)
}

#[cfg(target_arch = "wasm32")]
fn intl(kind: &str, options: &[(&str, wasm_bindgen::JsValue)]) -> Option<js_sys::Object> {
    use wasm_bindgen::{JsCast, JsValue};
    let of = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    let make: js_sys::Function = js_sys::Reflect::get(&of, &kind.into()).ok()?.dyn_into().ok()?;
    let set = js_sys::Object::new();
    for (name, value) in options {
        let _ = js_sys::Reflect::set(&set, &JsValue::from_str(name), value);
    }
    let args = js_sys::Array::of2(&kit::words::language().into(), &set);
    js_sys::Reflect::construct(&make, &args).ok().map(JsCast::unchecked_into)
}

#[cfg(target_arch = "wasm32")]
fn call(on: &js_sys::Object, method: &str, args: &js_sys::Array) -> Option<String> {
    use wasm_bindgen::JsCast;
    let method: js_sys::Function = js_sys::Reflect::get(on, &method.into()).ok()?.dyn_into().ok()?;
    js_sys::Reflect::apply(&method, on, args).ok()?.as_string()
}

#[cfg(target_arch = "wasm32")]
fn say_relative(n: f64, unit: &str) -> String {
    intl("RelativeTimeFormat", &[("numeric", "auto".into())])
        .and_then(|format| call(&format, "format", &js_sys::Array::of2(&n.into(), &unit.into())))
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn say_relative(n: f64, unit: &str) -> String {
    format!("{n} {unit}")
}

/// An ISO time in milliseconds.
pub fn parse(iso: &str) -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::parse(iso);
    #[cfg(not(target_arch = "wasm32"))]
    return iso.len() as f64;
}

/// A day and time (`dateStyle: 'medium', timeStyle: 'short'`), or a day alone, or a short one for a name.
#[derive(Clone, Copy)]
pub enum Date {
    Full,
    Day,
    Short,
}

pub fn date(iso: &str, how: Date) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let options: &[(&str, wasm_bindgen::JsValue)] = &match how {
            Date::Full => vec![("dateStyle", "medium".into()), ("timeStyle", "short".into())],
            Date::Day => vec![("dateStyle", "medium".into())],
            Date::Short => vec![
                ("day", "numeric".into()),
                ("month", "short".into()),
                ("hour", "numeric".into()),
                ("minute", "2-digit".into()),
            ],
        };
        let at = js_sys::Date::new(&iso.into());
        intl("DateTimeFormat", options)
            .and_then(|format| {
                use wasm_bindgen::JsCast;
                // `format` is a getter that gives a bound function.
                let say: js_sys::Function = js_sys::Reflect::get(&format, &"format".into()).ok()?.dyn_into().ok()?;
                say.call1(&format, &at).ok()?.as_string()
            })
            .unwrap_or_else(|| iso.to_owned())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = how;
        iso.to_owned()
    }
}

/// A number with at most `digits` after the point.
pub fn number(value: f64, digits: u32) -> String {
    #[cfg(target_arch = "wasm32")]
    if let Some(format) = intl("NumberFormat", &[("maximumFractionDigits", digits.into())])
        && let Ok(say) = js_sys::Reflect::get(&format, &"format".into())
        && let Some(say) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&say)
        && let Some(text) = say.call1(&format, &value.into()).ok().and_then(|v| v.as_string())
    {
        return text;
    }
    let scale = f64::from(10u32.pow(digits));
    kit::js::short((value * scale).round() / scale)
}

/// `formatProjectSize`.
pub fn size(bytes: f64) -> String {
    let mega = bytes >= 1_000_000.0;
    let value = if mega { bytes / 1_000_000.0 } else { (bytes / 1000.0).round().max(1.0) };
    #[cfg(target_arch = "wasm32")]
    {
        let options = [
            ("style", "unit".into()),
            ("unit", if mega { "megabyte".into() } else { "kilobyte".into() }),
            ("unitDisplay", "short".into()),
            ("maximumFractionDigits", u32::from(mega).into()),
        ];
        if let Some(format) = intl("NumberFormat", &options)
            && let Ok(say) = js_sys::Reflect::get(&format, &"format".into())
            && let Some(say) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Function>(&say)
            && let Some(text) = say.call1(&format, &value.into()).ok().and_then(|v| v.as_string())
        {
            return text;
        }
    }
    [number(value, u32::from(mega)).as_str(), if mega { " MB" } else { " kB" }].concat()
}

/// A number to so many places (`toFixed`), without the float formatter.
pub fn fixed(value: f64, places: u32) -> String {
    let scale = 10i64.pow(places);
    let all = (value.abs() * scale as f64).round() as i64;
    let sign = if value < 0.0 && all != 0 { "-" } else { "" };
    if places == 0 {
        return format!("{sign}{all}");
    }
    format!("{sign}{}.{:0width$}", all / scale, all % scale, width = places as usize)
}

/// `20 * log10(volume)` in dB, or `-∞`.
pub fn db(volume: f64) -> String {
    if volume > 0.0 { fixed(20.0 * volume.log10(), 1) } else { "-∞".into() }
}
