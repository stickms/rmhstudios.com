//! The few `Intl` formats, the clipboard and the share sheet of these screens. Natively, where a test has no page, each
//! says something plain that names what it was given.

#[cfg(target_arch = "wasm32")]
mod page {
    use js_sys::{Array, Date, Function, Object, Promise, Reflect, global};
    use std::cell::Cell;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;

    use kit::words::language;

    fn options(pairs: &[(&str, JsValue)]) -> Object {
        let all = Object::new();
        for (key, value) in pairs {
            let _ = Reflect::set(&all, &(*key).into(), value);
        }
        all
    }

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
    }

    /// One decimal, always.
    pub fn one_decimal(value: f64) -> String {
        let set = options(&[("minimumFractionDigits", 1.into()), ("maximumFractionDigits", 1.into())]);
        let format = js_sys::Intl::NumberFormat::new(&Array::of1(&language().into()), &set);
        let write: Function = format.format();
        write.call1(&format, &value.into()).ok().and_then(|text| text.as_string()).unwrap_or_default()
    }

    fn date_time(at: f64, set: &Object) -> String {
        let format = js_sys::Intl::DateTimeFormat::new(&Array::of1(&language().into()), set);
        let write: Function = format.format();
        write.call1(&format, &Date::new(&at.into())).ok().and_then(|text| text.as_string()).unwrap_or_default()
    }

    /// `{ day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }`.
    pub fn short_date(at: f64) -> String {
        date_time(
            at,
            &options(&[
                ("day", "numeric".into()),
                ("month", "short".into()),
                ("year", "numeric".into()),
                ("timeZone", "UTC".into()),
            ]),
        )
    }

    /// `{ hour: '2-digit', minute: '2-digit' }`, in the reader's zone.
    pub fn clock(at: f64) -> String {
        date_time(at, &options(&[("hour", "2-digit".into()), ("minute", "2-digit".into())]))
    }

    /// `Intl.ListFormat(language, { style: 'long', type: 'conjunction' })`.
    pub fn list(items: &[String]) -> Option<String> {
        let kind: Function = get(&get(&global(), "Intl"), "ListFormat").dyn_into().ok()?;
        let set = options(&[("style", "long".into()), ("type", "conjunction".into())]);
        let format = Reflect::construct(&kind, &Array::of2(&language().into(), &set)).ok()?;
        let write: Function = get(&format, "format").dyn_into().ok()?;
        let all: Array = items.iter().map(|i| JsValue::from_str(i)).collect();
        write.call1(&format, &all).ok()?.as_string()
    }

    pub fn date_parse(iso: &str) -> f64 {
        Date::parse(iso)
    }

    thread_local! {
        /// How the last copy ended: none yet, or whether it worked.
        static COPIED: Cell<Option<bool>> = const { Cell::new(None) };
    }

    /// Asks for the link to be put on the clipboard; [`copied`] says how it went.
    pub fn copy(text: &str) {
        COPIED.set(None);
        let clipboard = get(&get(&global(), "navigator"), "clipboard");
        let promise = get(&clipboard, "writeText")
            .dyn_into::<Function>()
            .ok()
            .and_then(|write| write.call1(&clipboard, &text.into()).ok())
            .and_then(|promise| promise.dyn_into::<Promise>().ok());
        let Some(promise) = promise else { return COPIED.set(Some(false)) };
        wasm_bindgen_futures::spawn_local(async move {
            COPIED.set(Some(JsFuture::from(promise).await.is_ok()));
        });
    }

    pub fn copied() -> Option<bool> {
        COPIED.get()
    }

    pub fn can_share() -> bool {
        get(&get(&global(), "navigator"), "share").is_function()
    }

    pub fn share(title: &str, url: &str) {
        let navigator = get(&global(), "navigator");
        let data = options(&[("title", title.into()), ("url", url.into())]);
        if let Ok(share) = get(&navigator, "share").dyn_into::<Function>()
            && let Ok(promise) = share.call1(&navigator, &data)
            && let Ok(promise) = promise.dyn_into::<Promise>()
        {
            // A sheet that is closed says no; nothing follows.
            wasm_bindgen_futures::spawn_local(async move {
                let _ = JsFuture::from(promise).await;
            });
        }
    }

    pub fn origin() -> String {
        get(&get(&global(), "location"), "origin").as_string().unwrap_or_default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn one_decimal(value: f64) -> String {
        format!("{value:.1}")
    }
    pub fn short_date(at: f64) -> String {
        crate::engine::sprint::generate::utc_date(at)
    }
    pub fn clock(_: f64) -> String {
        "00:00".to_owned()
    }
    pub fn list(_: &[String]) -> Option<String> {
        None
    }
    pub fn date_parse(iso: &str) -> f64 {
        crate::engine::content::practice::date_parse(iso)
    }
    pub fn copy(_: &str) {}
    pub fn copied() -> Option<bool> {
        Some(true)
    }
    pub fn can_share() -> bool {
        false
    }
    pub fn share(_: &str, _: &str) {}
    pub fn origin() -> String {
        String::new()
    }
}

pub use page::*;

/// Seconds, one decimal, from milliseconds.
pub fn seconds(ms: f64) -> String {
    one_decimal(ms / 1000.0)
}

/// The names joined as the language joins a list, each set as its own left-to-right run.
pub fn note_list(names: &[String]) -> String {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    crate::engine::learn::note_list::note_list(&names, list)
}
