//! Times as the reader's browser writes them. A test has no browser: there they are in UTC, plainly.

#[cfg(target_arch = "wasm32")]
mod written {
    fn format(ms: f64, locale: &str, options: &[(&str, &str)]) -> String {
        let all = js_sys::Object::new();
        for (name, value) in options {
            let value: js_sys::wasm_bindgen::JsValue = if *value == "false" { false.into() } else { (*value).into() };
            let _ = js_sys::Reflect::set(&all, &(*name).into(), &value);
        }
        let locales = js_sys::Array::new();
        if !locale.is_empty() {
            locales.push(&locale.into());
        }
        let date = js_sys::Date::new(&ms.into());
        // `toLocaleString` throws on a date that is none.
        if date.get_time().is_nan() {
            return "–".to_owned();
        }
        let format = js_sys::Intl::DateTimeFormat::new(&locales, &all).format();
        format.call1(&js_sys::wasm_bindgen::JsValue::NULL, &date).ok().and_then(|s| s.as_string()).unwrap_or_default()
    }

    const CLOCK: [(&str, &str); 4] =
        [("hour", "2-digit"), ("minute", "2-digit"), ("second", "2-digit"), ("hour12", "false")];

    /// `toLocaleTimeString([], { hour12: false })`.
    pub fn time(ms: f64) -> String {
        format(ms, "", &[("hour", "numeric"), ("minute", "2-digit"), ("second", "2-digit"), ("hour12", "false")])
    }

    pub fn date(ms: f64) -> String {
        format(ms, "", &[("year", "numeric"), ("month", "short"), ("day", "numeric")])
    }

    /// A trade card's day and minute.
    pub fn minute(ms: f64) -> String {
        format(
            ms,
            "",
            &[("month", "short"), ("day", "numeric"), ("hour", "2-digit"), ("minute", "2-digit"), ("hour12", "false")],
        )
    }

    pub fn axis(ms: f64, seconds: bool) -> String {
        let locale = kit::words::language();
        if seconds {
            return format(ms, locale, &CLOCK);
        }
        let at = js_sys::Date::new(&ms.into());
        if at.get_hours() == 0 && at.get_minutes() == 0 {
            format(ms, locale, &[("month", "short"), ("day", "numeric")])
        } else {
            format(ms, locale, &[("hour", "2-digit"), ("minute", "2-digit"), ("hour12", "false")])
        }
    }

    pub fn full(ms: f64, seconds: bool) -> String {
        let style = if seconds { "medium" } else { "short" };
        format(ms, kit::words::language(), &[("dateStyle", "medium"), ("timeStyle", style)])
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod written {
    pub fn time(ms: f64) -> String {
        let s = (ms / 1000.0).floor() as i64;
        let day = s.rem_euclid(86_400);
        format!("{:02}:{:02}:{:02}", day / 3600, day / 60 % 60, day % 60)
    }

    pub fn date(ms: f64) -> String {
        format!("day {}", (ms / 86_400_000.0).floor() as i64)
    }

    pub fn minute(ms: f64) -> String {
        [date(ms), time(ms)[..5].to_owned()].join(" ")
    }
}

#[cfg(target_arch = "wasm32")]
pub use written::{axis, full};
pub use written::{date, minute, time};
