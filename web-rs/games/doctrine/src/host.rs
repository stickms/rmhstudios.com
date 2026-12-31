//! What only the browser knows or does, beyond what the kit carries out: the reader's time zone and calendar, dates in
//! their language, the share sheet, and the language they pick. In a test these are fixed or written
//! down.

#[cfg(target_arch = "wasm32")]
mod on {
    use kit::browser::wasm_bindgen::{JsCast, JsValue};
    use kit::browser::{document, window};

    fn call(on: &JsValue, name: &str, args: &[&JsValue]) -> Option<JsValue> {
        let function: js_sys::Function = js_sys::Reflect::get(on, &name.into()).ok()?.dyn_into().ok()?;
        match args {
            [one] => function.call1(on, one).ok(),
            _ => function.call0(on).ok(),
        }
    }

    fn object(key: &str, value: &str) -> js_sys::Object {
        let object = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&object, &key.into(), &value.into());
        object
    }

    fn intl(name: &str) -> Option<JsValue> {
        let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
        js_sys::Reflect::get(&intl, &name.into()).ok()
    }

    pub fn zone() -> String {
        let options = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
        let zone = js_sys::Reflect::get(&options.resolved_options(), &"timeZone".into()).ok();
        zone.and_then(|zone| zone.as_string()).filter(|zone| !zone.is_empty()).unwrap_or_else(|| "UTC".into())
    }

    pub fn zones() -> Vec<String> {
        let all = js_sys::Reflect::get(&js_sys::global(), &"Intl".into())
            .ok()
            .and_then(|intl| call(&intl, "supportedValuesOf", &[&"timeZone".into()]));
        all.map(|all| js_sys::Array::from(&all).iter().filter_map(|zone| zone.as_string()).collect())
            .unwrap_or_default()
    }

    pub fn today(clock: f64) -> i64 {
        let now = js_sys::Date::new(&clock.into());
        crate::engine::days_of(
            i64::from(now.get_full_year()),
            i64::from(now.get_month()) + 1,
            i64::from(now.get_date()),
        )
    }

    pub fn date(ms: f64, medium: bool) -> String {
        let languages = js_sys::Array::of1(&kit::words::language().into());
        let options = if medium { object("dateStyle", "medium") } else { js_sys::Object::new() };
        let format = intl("DateTimeFormat").and_then(|class| {
            let class: js_sys::Function = class.dyn_into().ok()?;
            js_sys::Reflect::construct(&class, &js_sys::Array::of2(&languages, &options)).ok()
        });
        let text = format.and_then(|format| {
            let function: js_sys::Function = js_sys::Reflect::get(&format, &"format".into()).ok()?.dyn_into().ok()?;
            function.call1(&format, &js_sys::Date::new(&ms.into())).ok()?.as_string()
        });
        text.unwrap_or_default()
    }

    pub fn share(text: &str) {
        let navigator: JsValue = window().navigator().into();
        if call(&navigator, "share", &[&object("text", text)]).is_none()
            && let Ok(clipboard) = js_sys::Reflect::get(&navigator, &"clipboard".into())
        {
            call(&clipboard, "writeText", &[&text.into()]);
        }
    }

    /// `writeLocaleCookie` (`stores/localeStore.ts`), and the page again in that language.
    pub fn speak(language: &str) {
        let cookie = ["rmh-lang=", language, "; path=/; max-age=31536000; samesite=lax"].concat();
        let _ = js_sys::Reflect::set(&document(), &"cookie".into(), &cookie.into());
        let _ = window().location().reload();
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod on {
    use std::cell::RefCell;

    thread_local! {
        /// What a test reads back: `share …`, `speak …`.
        static DONE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn note(what: &str, text: &str) {
        DONE.with_borrow_mut(|done| done.push([what, text].join(" ")));
    }

    pub fn done() -> Vec<String> {
        DONE.take()
    }

    pub fn zone() -> String {
        "UTC".into()
    }

    pub fn zones() -> Vec<String> {
        ["America/New_York", "Europe/Paris", "UTC"].map(String::from).to_vec()
    }

    pub fn today(clock: f64) -> i64 {
        (clock / 86_400_000.0).floor() as i64
    }

    pub fn date(ms: f64, medium: bool) -> String {
        let (year, month, day) = crate::engine::date_of(today(ms));
        let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        if medium { format!("{} {day}, {year}", names[(month - 1) as usize]) } else { format!("{month}/{day}/{year}") }
    }

    pub fn share(text: &str) {
        note("share", text);
    }

    pub fn speak(language: &str) {
        note("speak", language);
    }
}

pub use on::*;
