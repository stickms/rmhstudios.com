//! Numbers, money and dates as the reader writes them (`useLocaleFormat`, `lib/format-date.ts`). The server, which has
//! no `Intl`, writes money the English way and leaves a day blank; the browser draws the app again from the same data.

#[cfg(feature = "hydrate")]
mod browser {
    use js_sys::{Array, Date, Intl, Object, Reflect};
    use site_ui::i18n::Locale;

    fn options(pairs: &[(&str, wasm_bindgen::JsValue)]) -> Object {
        let object = Object::new();
        for (key, value) in pairs {
            let _ = Reflect::set(&object, &(*key).into(), value);
        }
        object
    }

    fn format(value: f64, pairs: &[(&str, wasm_bindgen::JsValue)]) -> String {
        let locales = Array::of1(&Locale::current().code.into());
        let format = Intl::NumberFormat::new(&locales, &options(pairs)).format();
        format
            .call1(&wasm_bindgen::JsValue::UNDEFINED, &value.into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default()
    }

    pub fn money(cents: f64) -> String {
        format(cents / 100.0, &[("style", "currency".into()), ("currency", "USD".into())])
    }
    pub fn number(value: f64) -> String {
        format(value, &[])
    }
    pub fn one_decimal(value: f64) -> String {
        format(value, &[("minimumFractionDigits", 1.into()), ("maximumFractionDigits", 1.into())])
    }
    pub fn two_digits(value: f64) -> String {
        format(value, &[("minimumIntegerDigits", 2.into())])
    }
    pub fn fixed(value: f64, digits: u8) -> String {
        js_sys::Number::from(value).to_fixed(digits).map(String::from).unwrap_or_default()
    }
    pub fn now_ms() -> f64 {
        Date::now()
    }

    fn part(date: &Date, fields: &[(&str, wasm_bindgen::JsValue)]) -> Array {
        let locales = Array::of1(&"en-US".into());
        Intl::DateTimeFormat::new(&locales, &options(fields)).format_to_parts(date)
    }

    fn get(parts: &Array, kind: &str) -> String {
        for item in parts.iter() {
            if Reflect::get(&item, &"type".into()).ok().and_then(|v| v.as_string()).as_deref() == Some(kind) {
                return Reflect::get(&item, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default();
            }
        }
        String::new()
    }

    fn clock(date: &Date) -> String {
        let locales = Array::of1(&"en-US".into());
        let fields = [("hour", "numeric".into()), ("minute", "2-digit".into()), ("hour12", true.into())];
        let format = Intl::DateTimeFormat::new(&locales, &options(&fields)).format();
        let said = format.call1(&wasm_bindgen::JsValue::UNDEFINED, date).ok().and_then(|v| v.as_string());
        said.unwrap_or_default().replace(['\u{202f}', '\u{a0}'], " ")
    }

    fn day_fields() -> [(&'static str, wasm_bindgen::JsValue); 3] {
        [("weekday", "short".into()), ("day", "numeric".into()), ("month", "short".into())]
    }

    /// "Thu 3:05 PM"
    pub fn weekday_time(iso: &str) -> String {
        let date = Date::new(&iso.into());
        if date.get_time().is_nan() {
            return String::new();
        }
        format!("{} {}", get(&part(&date, &day_fields()), "weekday"), clock(&date))
    }

    /// "Thu 3 Dec, 3:05 PM"
    pub fn weekday_date_time(iso: &str) -> String {
        let date = Date::new(&iso.into());
        if date.get_time().is_nan() {
            return String::new();
        }
        let p = part(&date, &day_fields());
        format!("{} {} {}, {}", get(&p, "weekday"), get(&p, "day"), get(&p, "month"), clock(&date))
    }
}

#[cfg(feature = "hydrate")]
pub use browser::*;

#[cfg(not(feature = "hydrate"))]
mod server {
    pub fn money(cents: f64) -> String {
        let all = cents.abs().round() as u64;
        let mut whole = (all / 100).to_string();
        let mut at = whole.len();
        while at > 3 {
            at -= 3;
            whole.insert(at, ',');
        }
        format!("{}${whole}.{:02}", if cents < 0.0 { "-" } else { "" }, all % 100)
    }
    pub fn number(value: f64) -> String {
        value.to_string()
    }
    pub fn one_decimal(value: f64) -> String {
        format!("{value:.1}")
    }
    pub fn two_digits(value: f64) -> String {
        format!("{value:02}")
    }
    pub fn fixed(value: f64, digits: u8) -> String {
        format!("{value:.*}", digits as usize)
    }
    pub fn now_ms() -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
    }
    pub fn weekday_time(_iso: &str) -> String {
        String::new()
    }
    pub fn weekday_date_time(_iso: &str) -> String {
        String::new()
    }
}

#[cfg(not(feature = "hydrate"))]
pub use server::*;

/// `formatDistance`.
pub fn distance(meters: Option<f64>) -> String {
    let Some(meters) = meters else { return "—".into() };
    let km = meters / 1000.0;
    if km < 1.0 {
        return format!("{} m", super::calc::round(meters));
    }
    format!("{} km", fixed(km, u8::from(km < 10.0)))
}

/// `formatUsd` of `lib/rideshare/geo.ts`: not localised.
pub fn usd(cents: f64) -> String {
    format!("${}", fixed(cents / 100.0, 2))
}
