//! What only a browser has: the local time, the window's height, the address's hash, what the tab keeps, the ground
//! behind the page, and how long the reader has been still. In a test each has a plain answer.

/// Year, month (1–12), day, hour, minute, second and weekday (0 is Sunday), where the reader is. UTC in a test.
pub fn local(ms: f64) -> [i64; 7] {
    #[cfg(target_arch = "wasm32")]
    {
        let d = js_sys::Date::new(&ms.into());
        [
            d.get_full_year().into(),
            i64::from(d.get_month()) + 1,
            d.get_date().into(),
            d.get_hours().into(),
            d.get_minutes().into(),
            d.get_seconds().into(),
            d.get_day().into(),
        ]
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let secs = (ms / 1000.0) as i64;
        let days = secs.div_euclid(86_400);
        let (y, m, d) = crate::engine::date::civil(days);
        let s = secs.rem_euclid(86_400);
        [y, m, d, s / 3600, s / 60 % 60, s % 60, crate::engine::date::weekday(days) as i64]
    }
}

pub fn today(ms: f64) -> String {
    let [y, m, d, ..] = local(ms);
    crate::engine::date::format(crate::engine::date::days_of(y, m, d))
}

/// A date or a time as the page's language writes it: `options` are `Intl.DateTimeFormat`'s, as name and value.
pub fn date_text(ms: f64, options: &[(&str, &str)]) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let with = js_sys::Object::new();
        for (name, value) in options {
            let _ = js_sys::Reflect::set(&with, &(*name).into(), &(*value).into());
        }
        let language = js_sys::Array::of1(&kit::words::language().into());
        let format = js_sys::Intl::DateTimeFormat::new(&language, &with).format();
        format
            .call1(&wasm_bindgen::JsValue::NULL, &js_sys::Date::new(&ms.into()))
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let [y, m, d, h, min, ..] = local(ms);
        if options.iter().any(|(name, _)| *name == "hour") { format!("{h}:{min:02}") } else { format!("{m}/{d}/{y}") }
    }
}

pub fn time_zone() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let language = js_sys::Array::new();
        let options = js_sys::Intl::DateTimeFormat::new(&language, &js_sys::Object::new()).resolved_options();
        js_sys::Reflect::get(&options, &"timeZone".into())
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_else(|| "UTC".to_owned())
    }
    #[cfg(not(target_arch = "wasm32"))]
    "UTC".to_owned()
}

pub fn height() -> Option<f64> {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::window().inner_height().ok()?.as_f64();
    #[cfg(not(target_arch = "wasm32"))]
    None
}

pub fn hash() -> String {
    #[cfg(target_arch = "wasm32")]
    return kit::browser::window().location().hash().unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    String::new()
}

/// `sessionStorage`. A test has none unless the start's storage has `session:<key>`.
pub fn session(start: &kit::Start, key: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = start;
        kit::browser::window().session_storage().ok()??.get_item(key).ok()?
    }
    #[cfg(not(target_arch = "wasm32"))]
    start.read(&["session:", key].concat())
}

pub fn keep_session(key: &str, value: Option<&str>) {
    #[cfg(target_arch = "wasm32")]
    if let Ok(Some(storage)) = kit::browser::window().session_storage() {
        let _ = match value {
            Some(value) => storage.set_item(key, value),
            None => storage.remove_item(key),
        };
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (key, value);
}

pub fn reduced_motion() -> bool {
    #[cfg(target_arch = "wasm32")]
    return matches!(
        kit::browser::window().match_media("(prefers-reduced-motion: reduce)"),
        Ok(Some(list)) if list.matches()
    );
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Hands the reader a file: a link with its contents in the address, pressed for them.
pub fn download(name: &str, address: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        if let Ok(link) = kit::browser::document().create_element("a") {
            let _ = link.set_attribute("href", address);
            let _ = link.set_attribute("download", name);
            link.unchecked_into::<web_sys::HtmlElement>().click();
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (name, address);
}

pub fn print() {
    #[cfg(target_arch = "wasm32")]
    let _ = kit::browser::window().print();
}

/// The document behind the desktop, as `paintDocumentGround` has it.
pub fn ground(night: bool) {
    let colour = if night { "#04102a" } else { "#bfe6ff" };
    #[cfg(target_arch = "wasm32")]
    if let Some(root) = kit::browser::document().document_element() {
        let _ = root.set_attribute("style", &["background-color:", colour].concat());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = colour;
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static STIRRED: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

#[cfg(target_arch = "wasm32")]
thread_local! {
    static CAPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether Caps Lock was on at the last key. No in a test.
pub fn caps_lock() -> bool {
    #[cfg(target_arch = "wasm32")]
    return CAPS.get();
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Notes each movement, key and wheel, for the screensaver.
pub fn watch_hands() {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        for kind in ["keydown", "keyup"] {
            let heard = wasm_bindgen::prelude::Closure::<dyn FnMut(web_sys::Event)>::new(|event: web_sys::Event| {
                let state = js_sys::Reflect::get(&event, &"getModifierState".into()).ok();
                if let Some(state) = state.and_then(|f| f.dyn_into::<js_sys::Function>().ok()) {
                    CAPS.set(state.call1(&event, &"CapsLock".into()).is_ok_and(|on| on.is_truthy()));
                }
            });
            let _ = kit::browser::window().add_event_listener_with_callback_and_bool(
                kind,
                heard.into_js_value().unchecked_ref(),
                true,
            );
        }
        for kind in ["pointermove", "pointerdown", "keydown", "wheel"] {
            let heard = wasm_bindgen::prelude::Closure::<dyn FnMut()>::new(|| STIRRED.set(js_sys::Date::now()));
            let _ =
                kit::browser::window().add_event_listener_with_callback(kind, heard.into_js_value().unchecked_ref());
        }
    }
}

/// When the reader last moved, as `Date.now()`; 0 when not known.
pub fn stirred() -> f64 {
    #[cfg(target_arch = "wasm32")]
    return STIRRED.get();
    #[cfg(not(target_arch = "wasm32"))]
    0.0
}
