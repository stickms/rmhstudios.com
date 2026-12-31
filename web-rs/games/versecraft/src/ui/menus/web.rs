//! What these screens ask of the browser that the kit has no word for: the clipboard and dates. Outside a browser a
//! copy is refused and a date is its number.

#[cfg(target_arch = "wasm32")]
pub use real::*;

#[cfg(target_arch = "wasm32")]
mod real {
    use std::cell::Cell;

    use kit::browser::wasm_bindgen::prelude::Closure;
    use kit::browser::wasm_bindgen::{JsCast, JsValue};
    use kit::browser::web_sys::js_sys::{Array, Date, Function, Reflect};
    use kit::browser::window;

    thread_local! {
        static COPIED: Cell<Option<bool>> = const { Cell::new(None) };
    }

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    }

    fn call(of: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
        let method = get(of, name).dyn_into::<Function>().ok()?;
        method.apply(of, &args.iter().collect::<Array>()).ok()
    }

    /// Puts `text` on the clipboard. Call it from the press itself; [`copied`] says how it went.
    pub fn copy(text: &str) {
        COPIED.set(None);
        let clipboard = get(&window().navigator(), "clipboard");
        let Some(promise) = call(&clipboard, "writeText", &[text.into()]) else { return COPIED.set(Some(false)) };
        let yes = Closure::once_into_js(|_: JsValue| COPIED.set(Some(true)));
        let no = Closure::once_into_js(|_: JsValue| COPIED.set(Some(false)));
        let _ = call(&promise, "then", &[yes, no]);
    }

    pub fn copied() -> Option<bool> {
        COPIED.take()
    }

    fn written(ms: f64, method: &str, language: Option<&str>) -> String {
        let date = Date::new(&JsValue::from_f64(ms));
        let args: Vec<JsValue> = language.map(JsValue::from_str).into_iter().collect();
        call(&date, method, &args).and_then(|out| out.as_string()).unwrap_or_default()
    }

    /// `toLocaleString()`, in the browser's own language.
    pub fn stamp(ms: f64) -> String {
        written(ms, "toLocaleString", None)
    }

    /// The date in the page's language.
    pub fn date(ms: f64) -> String {
        written(ms, "toLocaleDateString", Some(kit::words::language()))
    }

    /// Date and time in the page's language.
    pub fn date_time(ms: f64) -> String {
        written(ms, "toLocaleString", Some(kit::words::language()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use none::*;

#[cfg(not(target_arch = "wasm32"))]
mod none {
    use crate::engine::json::number;

    pub fn copy(_: &str) {}
    pub fn copied() -> Option<bool> {
        Some(false)
    }
    pub fn stamp(ms: f64) -> String {
        number(ms)
    }
    pub fn date(ms: f64) -> String {
        number(ms)
    }
    pub fn date_time(ms: f64) -> String {
        number(ms)
    }
}
