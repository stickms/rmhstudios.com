//! Dates and shares as the page's language writes them. Without a browser, plain figures.

use daily::seed::Day;

/// The names of `Intl.DateTimeFormat`, of a day.
#[derive(Clone, Copy)]
pub enum Said {
    /// `December 2026`.
    Month,
    /// `Mon`.
    Weekday,
    /// `Monday`.
    WeekdayLong,
    /// `December 30`.
    Day,
}

pub fn date(day: Day, said: Said) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let fields: &[(&str, &str)] = match said {
            Said::Month => &[("month", "long"), ("year", "numeric")],
            Said::Weekday => &[("weekday", "short")],
            Said::WeekdayLong => &[("weekday", "long")],
            Said::Day => &[("day", "numeric"), ("month", "long")],
        };
        let options = js_sys::Object::new();
        for (name, value) in fields.iter().chain(&[("timeZone", "UTC")]) {
            let _ = js_sys::Reflect::set(&options, &(*name).into(), &(*value).into());
        }
        let at = js_sys::Date::new(&((day.number() * 86_400_000 + 43_200_000) as f64).into());
        at.to_locale_date_string(kit::words::language(), &options).into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    match said {
        Said::Month => day.key()[..7].to_owned(),
        Said::Weekday | Said::WeekdayLong => {
            ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][day.weekday() as usize].to_owned()
        }
        Said::Day => day.key(),
    }
}

/// A share of one, in whole percents.
pub fn percent(share: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"style".into(), &"percent".into());
        let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &0.into());
        let locales = js_sys::Array::of1(&kit::words::language().into());
        let format = js_sys::Intl::NumberFormat::new(&locales, &options).format();
        format.call1(&wasm_null(), &share.into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        [&kit::js::round(share * 100.0).to_string(), "%"].concat()
    }
}

#[cfg(target_arch = "wasm32")]
fn wasm_null() -> js_sys::wasm_bindgen::JsValue {
    js_sys::wasm_bindgen::JsValue::NULL
}

/// The first day of the week, 0 for Sunday (`firstDayOfWeek`). Monday where the browser does not say.
pub fn first_day_of_week() -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        use js_sys::wasm_bindgen::{JsCast, JsValue};
        let found = || -> Option<u32> {
            let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
            let locale: js_sys::Function = js_sys::Reflect::get(&intl, &"Locale".into()).ok()?.dyn_into().ok()?;
            let args = js_sys::Array::of1(&kit::words::language().into());
            let loc: JsValue = js_sys::Reflect::construct(&locale, &args).ok()?;
            let get = js_sys::Reflect::get(&loc, &"getWeekInfo".into()).ok()?;
            let info = match get.dyn_ref::<js_sys::Function>() {
                Some(get) => get.call0(&loc).ok()?,
                None => js_sys::Reflect::get(&loc, &"weekInfo".into()).ok()?,
            };
            let first = js_sys::Reflect::get(&info, &"firstDay".into()).ok()?.as_f64()?;
            (1.0..=7.0).contains(&first).then_some(first as u32 % 7)
        };
        found().unwrap_or(1)
    }
    #[cfg(not(target_arch = "wasm32"))]
    1
}
