//! Dates and numbers as the reader's language writes them (`Intl` in the browser). The tests have them plain.

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};

#[cfg(target_arch = "wasm32")]
fn options(pairs: &[(&str, &str)]) -> js_sys::Object {
    let object = js_sys::Object::new();
    for (name, value) in pairs {
        let _ = js_sys::Reflect::set(&object, &(*name).into(), &(*value).into());
    }
    object
}

#[cfg(target_arch = "wasm32")]
fn format(ms: f64, pairs: &[(&str, &str)]) -> String {
    let languages = js_sys::Array::of1(&kit::words::language().into());
    let format = js_sys::Intl::DateTimeFormat::new(&languages, &options(pairs));
    let date = js_sys::Date::new(&ms.into());
    format.format().call1(&JsValue::NULL, &date).ok().and_then(|text| text.as_string()).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn format(ms: f64, _: &[(&str, &str)]) -> String {
    crate::engine::date::utc(ms)
}

fn midnight(key: &str) -> f64 {
    crate::engine::date::parse(key).map_or(0.0, |days| days as f64 * 86_400_000.0)
}

/// A day key, in UTC so that it stays that day.
fn day(key: &str, pairs: &[(&str, &str)]) -> String {
    let mut all = pairs.to_vec();
    all.push(("timeZone", "UTC"));
    format(midnight(key), &all)
}

/// `Mon 5`
pub fn weekday_day(key: &str) -> String {
    day(key, &[("weekday", "short"), ("day", "numeric")])
}

pub fn medium_date(key: &str) -> String {
    day(key, &[("dateStyle", "medium")])
}

pub fn short_date(key: &str) -> String {
    day(key, &[("month", "short"), ("day", "numeric")])
}

pub fn long_day(key: &str) -> String {
    day(key, &[("weekday", "long"), ("month", "short"), ("day", "numeric")])
}

/// An instant's date and time in the device's zone.
pub fn date_of(ms: f64) -> String {
    format(ms, &[("dateStyle", "medium")])
}

pub fn time_of(ms: f64) -> String {
    format(ms, &[("timeStyle", "short")])
}

/// When a study slot begins.
pub fn slot(ms: f64) -> String {
    format(ms, &[("weekday", "short"), ("hour", "numeric"), ("minute", "2-digit")])
}

/// `formatClockTime`, with the reader's 12 or 24 hours.
pub fn clock(ms: f64, hour12: Option<bool>) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let languages = js_sys::Array::of1(&kit::words::language().into());
        let wanted = options(&[("hour", "numeric"), ("minute", "2-digit")]);
        if let Some(hour12) = hour12 {
            let _ = js_sys::Reflect::set(&wanted, &"hour12".into(), &hour12.into());
        }
        let format = js_sys::Intl::DateTimeFormat::new(&languages, &wanted);
        let date = js_sys::Date::new(&ms.into());
        format.format().call1(&JsValue::NULL, &date).ok().and_then(|text| text.as_string()).unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = hour12;
        crate::engine::date::utc(ms)
    }
}

/// An ISO time as milliseconds.
pub fn parse_time(iso: &str) -> f64 {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::parse(iso);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (day, rest) = iso.split_once('T').unwrap_or((iso, "00:00:00"));
        let mut parts = rest.trim_end_matches('Z').split(':').map(|p| p.parse::<f64>().unwrap_or(0.0));
        let mut next = || parts.next().unwrap_or(0.0);
        let (h, m, s) = (next(), next(), next());
        midnight(day) + h * 3_600_000.0 + m * 60_000.0 + s * 1000.0
    }
}

/// An instant as `toISOString` writes it.
pub fn iso(ms: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::new(&ms.into()).to_iso_string().into();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let s = (ms / 1000.0).floor() as i64;
        let (h, m, s) = (s.rem_euclid(86_400) / 3600, s.rem_euclid(3600) / 60, s.rem_euclid(60));
        format!("{}T{h:02}:{m:02}:{s:02}.000Z", crate::engine::date::utc(ms))
    }
}

/// Today where the reader is.
pub fn today(now: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let date = js_sys::Date::new(&now.into());
        let two = |n: u32| [if n < 10 { "0" } else { "" }, &n.to_string()].concat();
        [date.get_full_year().to_string(), two(date.get_month() + 1), two(date.get_date())].join("-")
    }
    #[cfg(not(target_arch = "wasm32"))]
    crate::engine::date::utc(now)
}

/// The device's IANA zone.
pub fn time_zone() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let resolved = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
        js_sys::Reflect::get(&resolved.resolved_options(), &"timeZone".into()).ok()?.as_string()
    }
    #[cfg(not(target_arch = "wasm32"))]
    Some("UTC".to_owned())
}

/// The week's first day as `getUTCDay()` numbers; Monday where the browser cannot say.
pub fn first_day_of_week() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        let get = |on: &JsValue, name: &str| js_sys::Reflect::get(on, &name.into()).ok();
        let found = (|| {
            let locale = get(&get(&js_sys::global(), "Intl")?, "Locale")?;
            let args = js_sys::Array::of1(&kit::words::language().into());
            let locale: js_sys::Function = locale.dyn_into().ok()?;
            let locale = js_sys::Reflect::construct(&locale, &args).ok()?;
            let info = match get(&locale, "getWeekInfo")?.dyn_into::<js_sys::Function>() {
                Ok(ask) => ask.call0(&locale).ok()?,
                Err(_) => get(&locale, "weekInfo")?,
            };
            get(&info, "firstDay")?.as_f64()
        })();
        match found {
            Some(day) if (1.0..=7.0).contains(&day) => day as i64 % 7,
            _ => 1,
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    1
}

fn unit(value: i64, name: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let languages = js_sys::Array::of1(&kit::words::language().into());
        let format = js_sys::Intl::NumberFormat::new(
            &languages,
            &options(&[("style", "unit"), ("unit", name), ("unitDisplay", "short")]),
        );
        format
            .format()
            .call1(&JsValue::NULL, &(value as f64).into())
            .ok()
            .and_then(|t| t.as_string())
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    [value.to_string().as_str(), " ", if name == "hour" { "hr" } else { "min" }].concat()
}

/// A duration in minutes (`formatMinutes`).
pub fn minutes(total: f64) -> String {
    let (hours, mins) = crate::engine::history::hours_and_minutes(total);
    let mut parts = Vec::new();
    if hours > 0 {
        parts.push(unit(hours, "hour"));
    }
    if mins > 0 || hours == 0 {
        parts.push(unit(mins, "minute"));
    }
    parts.join(" ")
}

/// "Ana, Bo, and Cy".
pub fn names(all: &[&str]) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let made = (|| {
            let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
            let list = js_sys::Reflect::get(&intl, &"ListFormat".into()).ok()?;
            let args = js_sys::Array::of2(
                &kit::words::language().into(),
                &options(&[("style", "long"), ("type", "conjunction")]),
            );
            let list: js_sys::Function = list.dyn_into().ok()?;
            let list = js_sys::Reflect::construct(&list, &args).ok()?;
            let say: js_sys::Function = js_sys::Reflect::get(&list, &"format".into()).ok()?.dyn_into().ok()?;
            let names: js_sys::Array = all.iter().map(|name| JsValue::from_str(name)).collect();
            say.call1(&list, &names).ok()?.as_string()
        })();
        made.unwrap_or_else(|| all.join(", "))
    }
    #[cfg(not(target_arch = "wasm32"))]
    all.join(", ")
}

/// `formatRelativeTime` (`lib/utils.ts`), English as it is there.
pub fn since(then: f64, now: f64) -> String {
    let seconds = ((now - then) / 1000.0).floor() as i64;
    match seconds {
        ..10 => "just now".to_owned(),
        10..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86_400 => format!("{}h", seconds / 3600),
        _ => format(then, &[("month", "short"), ("day", "numeric")]),
    }
}
