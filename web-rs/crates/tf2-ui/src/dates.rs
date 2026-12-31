//! Days and times as the page's language writes them (`lib/core/format.ts`).

/// The day of an ISO date from the API: `formatDate`.
pub fn day_of(iso: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    return day(js_sys::Date::parse(iso));
    #[cfg(not(target_arch = "wasm32"))]
    iso.get(..10).unwrap_or_default().to_owned()
}

/// The day of a time in milliseconds.
#[cfg(target_arch = "wasm32")]
pub fn day(ms: f64) -> String {
    let date = js_sys::Date::new(&ms.into());
    date.to_locale_date_string(kit::words::language(), &js_sys::Object::new()).into()
}

/// The day and the hour of a time in milliseconds.
#[cfg(target_arch = "wasm32")]
pub fn moment(ms: f64) -> String {
    let date = js_sys::Date::new(&ms.into());
    date.to_locale_string(kit::words::language(), &js_sys::Object::new()).into()
}

/// The hour and minute of a time in milliseconds.
#[cfg(target_arch = "wasm32")]
pub fn hour(ms: f64) -> String {
    let options = js_sys::Object::new();
    for part in ["hour", "minute"] {
        let _ = js_sys::Reflect::set(&options, &part.into(), &"2-digit".into());
    }
    js_sys::Date::new(&ms.into()).to_locale_time_string_with_options(kit::words::language(), &options).into()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn hour(ms: f64) -> String {
    let minutes = (ms / 60_000.0).floor() % 1440.0;
    format!("{:02}:{:02}", (minutes / 60.0).floor(), minutes % 60.0)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn day(ms: f64) -> String {
    format!("day {}", (ms / 86_400_000.0).floor())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn moment(ms: f64) -> String {
    format!("{}, minute {}", day(ms), (ms / 60_000.0).floor() % 1440.0)
}
