//! Dates and numbers as the browser writes them in the page's language. A test has plain ones.

#[cfg(target_arch = "wasm32")]
mod on {
    use js_sys::{Array, Date, Function, Intl, Object, Reflect};
    use kit::browser::wasm_bindgen::{JsCast, JsValue};

    fn options(pairs: &[(&str, &str)]) -> Object {
        let object = Object::new();
        for (key, value) in pairs {
            let _ = Reflect::set(&object, &(*key).into(), &(*value).into());
        }
        object
    }

    fn locales(language: &str) -> Array {
        if language.is_empty() { Array::new() } else { Array::of1(&language.into()) }
    }

    fn date(language: &str, value: &JsValue, pairs: &[(&str, &str)]) -> String {
        let format = Intl::DateTimeFormat::new(&locales(language), &options(pairs)).format();
        format.call1(&JsValue::UNDEFINED, &Date::new(value)).ok().and_then(|v| v.as_string()).unwrap_or_default()
    }

    /// The party's time, in the reader's zone.
    pub fn party_time(iso: &str, language: &str) -> String {
        date(language, &iso.into(), &[("dateStyle", "full"), ("timeStyle", "short")])
    }

    /// "Mar 4" of a `YYYY-MM-DD` day.
    pub fn day(day: &str, language: &str) -> String {
        let at = [day, "T00:00:00Z"].concat();
        date(language, &at.into(), &[("month", "short"), ("day", "numeric"), ("timeZone", "UTC")])
    }

    /// "Mar 4" of an instant, in the reader's own language.
    pub fn short(ms: f64) -> String {
        date("", &ms.into(), &[("month", "short"), ("day", "numeric")])
    }

    /// `Date.parse`; NaN for what is none.
    pub fn parse(iso: &str) -> f64 {
        Date::parse(iso)
    }

    /// A `datetime-local` value, which is in the reader's zone, as a UTC instant.
    pub fn utc(local: &str) -> Option<String> {
        let at = Date::new(&local.into());
        (!at.get_time().is_nan()).then(|| String::from(at.to_iso_string()))
    }

    /// `toLocalInputValue`: an instant as a `datetime-local` field holds it, in the reader's zone.
    pub fn local_input(iso: &str) -> String {
        let at = Date::new(&iso.into());
        let shifted = Date::new(&(at.get_time() - at.get_timezone_offset() * 60_000.0).into());
        if shifted.get_time().is_nan() {
            return String::new();
        }
        String::from(shifted.to_iso_string()).chars().take(16).collect()
    }

    /// "in 2 hours", "tomorrow".
    pub fn relative(value: f64, unit: &str, language: &str) -> String {
        let make = || -> Option<String> {
            let intl = Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
            let kind: Function = Reflect::get(&intl, &"RelativeTimeFormat".into()).ok()?.dyn_into().ok()?;
            let args = Array::of2(&locales(language), &options(&[("numeric", "auto")]));
            let formatter = Reflect::construct(&kind, &args).ok()?;
            let format: Function = Reflect::get(&formatter, &"format".into()).ok()?.dyn_into().ok()?;
            format.call2(&formatter, &value.into(), &unit.into()).ok()?.as_string()
        };
        make().unwrap_or_default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod on {
    pub fn party_time(iso: &str, _language: &str) -> String {
        iso.into()
    }
    pub fn day(day: &str, _language: &str) -> String {
        day.into()
    }
    pub fn short(ms: f64) -> String {
        format!("{ms}")
    }
    /// A test's dates are milliseconds written out.
    pub fn parse(iso: &str) -> f64 {
        iso.parse().unwrap_or(f64::NAN)
    }
    pub fn utc(local: &str) -> Option<String> {
        (!local.is_empty()).then(|| [local, ":00.000Z"].concat())
    }
    pub fn relative(value: f64, unit: &str, _language: &str) -> String {
        format!("{value} {unit}")
    }
    /// A test's zone is UTC and its dates milliseconds.
    pub fn local_input(iso: &str) -> String {
        iso.into()
    }
}

pub use on::*;

/// `relativeStart` of `lib/rmhtube/parties.ts`.
pub fn relative_start(start: f64, now: f64) -> (f64, &'static str) {
    const MINUTE: f64 = 60_000.0;
    const HOUR: f64 = 60.0 * MINUTE;
    const DAY: f64 = 24.0 * HOUR;
    let diff = start - now;
    let abs = diff.abs();
    let sign = if diff < 0.0 { -1.0 } else { 1.0 };
    let round = |v: f64| (v + 0.5).floor();
    if abs < HOUR {
        (sign * round(abs / MINUTE).max(1.0), "minute")
    } else if abs < DAY {
        (sign * round(abs / HOUR), "hour")
    } else {
        (sign * round(abs / DAY), "day")
    }
}

/// `formatRelativeTime` of `lib/rmhtube/utils.ts`: English, as React's.
pub fn since(at: f64, now: f64) -> String {
    let seconds = ((now - at) / 1000.0).floor();
    if seconds < 10.0 {
        return "just now".into();
    }
    if seconds < 60.0 {
        return format!("{seconds}s");
    }
    let minutes = (seconds / 60.0).floor();
    if minutes < 60.0 {
        return format!("{minutes}m");
    }
    let hours = (minutes / 60.0).floor();
    if hours < 24.0 {
        return format!("{hours}h");
    }
    short(at)
}
