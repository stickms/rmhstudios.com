//! Numbers, days and lengths in the page's language, as the React pages ask `Intl` for them. In a test there is no
//! `Intl`, and each says something plain that names what it was given.

use kit::words;

/// The options of a day or time format.
#[derive(Clone, Copy)]
pub enum Style {
    /// `{ weekday: 'short', day: 'numeric' }`
    Weekday,
    /// `{ dateStyle: 'medium' }`
    Medium,
    /// `{ month: 'short', day: 'numeric' }`
    Short,
    /// `{ dateStyle: 'medium', timeStyle: 'short' }`, in the reader's own zone.
    DateTime,
}

/// A number as `Intl.NumberFormat(locale)` writes it.
pub fn num(n: i64) -> String {
    words::number(n as f64)
}

#[cfg(target_arch = "wasm32")]
mod intl {
    use super::Style;
    use js_sys::{Array, Date, Function, Object, Reflect};
    use kit::words::language;
    use wasm_bindgen::{JsCast, JsValue};

    fn options(pairs: &[(&str, &str)]) -> Object {
        let all = Object::new();
        for (key, value) in pairs {
            let _ = Reflect::set(&all, &(*key).into(), &(*value).into());
        }
        all
    }

    fn formatted(style: Style, at: &JsValue, utc: bool) -> String {
        let mut pairs: Vec<(&str, &str)> = match style {
            Style::Weekday => vec![("weekday", "short"), ("day", "numeric")],
            Style::Medium => vec![("dateStyle", "medium")],
            Style::Short => vec![("month", "short"), ("day", "numeric")],
            Style::DateTime => vec![("dateStyle", "medium"), ("timeStyle", "short")],
        };
        if utc {
            pairs.push(("timeZone", "UTC"));
        }
        let format = js_sys::Intl::DateTimeFormat::new(&Array::of1(&language().into()), &options(&pairs));
        let write: Function = format.format();
        write.call1(&format, &Date::new(at)).ok().and_then(|text| text.as_string()).unwrap_or_default()
    }

    /// A day key, read as that day everywhere.
    pub fn day(key: &str, style: Style) -> String {
        formatted(style, &[key, "T00:00:00Z"].concat().into(), true)
    }

    /// An ISO time, in the reader's zone.
    pub fn time(iso: &str, style: Style) -> String {
        formatted(style, &iso.into(), false)
    }

    fn unit(value: i64, unit: &str) -> String {
        let format = js_sys::Intl::NumberFormat::new(
            &Array::of1(&language().into()),
            &options(&[("style", "unit"), ("unit", unit), ("unitDisplay", "short")]),
        );
        let write: Function = format.format();
        write.call1(&format, &(value as f64).into()).ok().and_then(|text| text.as_string()).unwrap_or_default()
    }

    pub fn minutes_unit(value: i64) -> String {
        unit(value, "minute")
    }
    pub fn hours_unit(value: i64) -> String {
        unit(value, "hour")
    }
    pub fn seconds_unit(value: i64) -> String {
        unit(value, "second")
    }

    /// `deviceTimeZone`.
    pub fn time_zone() -> Option<String> {
        let format = js_sys::Intl::DateTimeFormat::new(&Array::new(), &Object::new());
        Reflect::get(&format.resolved_options(), &"timeZone".into()).ok()?.as_string()
    }

    /// `firstDayOfWeek`: the locale's, 0 for Sunday; Monday when it cannot be asked.
    pub fn first_day() -> i64 {
        let ask = || {
            let intl = Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
            let kind: Function = Reflect::get(&intl, &"Locale".into()).ok()?.dyn_into().ok()?;
            let locale = Reflect::construct(&kind, &Array::of1(&language().into())).ok()?;
            let info = match Reflect::get(&locale, &"getWeekInfo".into()).ok()?.dyn_into::<Function>() {
                Ok(get) => get.call0(&locale).ok()?,
                Err(_) => Reflect::get(&locale, &"weekInfo".into()).ok()?,
            };
            Reflect::get(&info, &"firstDay".into()).ok()?.as_f64()
        };
        match ask() {
            Some(day) if (1.0..=7.0).contains(&day) => day as i64 % 7,
            _ => 1,
        }
    }

    /// Today's key in the reader's zone.
    pub fn today() -> String {
        let now = Date::new_0();
        format!("{:04}-{:02}-{:02}", now.get_full_year(), now.get_month() + 1, now.get_date())
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod intl {
    use super::Style;

    pub fn day(key: &str, _style: Style) -> String {
        key.to_owned()
    }
    pub fn time(iso: &str, _style: Style) -> String {
        iso.to_owned()
    }
    pub fn minutes_unit(value: i64) -> String {
        format!("{value} min")
    }
    pub fn hours_unit(value: i64) -> String {
        format!("{value} hr")
    }
    pub fn seconds_unit(value: i64) -> String {
        format!("{value} sec")
    }
    pub fn time_zone() -> Option<String> {
        None
    }
    pub fn first_day() -> i64 {
        1
    }
    pub fn today() -> String {
        "2026-12-30".to_owned()
    }
}

pub use intl::{day, first_day, time, time_zone, today};

/// `formatMinutes` (`lib/rmhstudy/history.ts`).
pub fn minutes(total: i64) -> String {
    let (hours, mins) = (total.max(0) / 60, total.max(0) % 60);
    let mut parts = Vec::new();
    if hours > 0 {
        parts.push(intl::hours_unit(hours));
    }
    if mins > 0 || hours == 0 {
        parts.push(intl::minutes_unit(mins));
    }
    parts.join(" ")
}

/// `formatDuration`: seconds under a minute, minutes and hours above.
pub fn duration(ms: f64) -> String {
    if ms >= 60_000.0 {
        return minutes((ms / 60_000.0 + 0.5).floor() as i64);
    }
    intl::seconds_unit(((ms / 1000.0 + 0.5).floor() as i64).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_round_as_the_page_does() {
        assert_eq!([minutes(0), minutes(60), minutes(95)], ["0 min", "1 hr", "1 hr 35 min"]);
        assert_eq!([duration(200.0), duration(1500.0), duration(90_000.0)], ["1 sec", "2 sec", "2 min"]);
    }
}
