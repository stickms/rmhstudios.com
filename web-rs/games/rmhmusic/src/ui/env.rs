//! The few things of the page a screen's state cannot say: read and set through script's own objects, and nothing at all
//! natively, where a test has no page.

#[cfg(target_arch = "wasm32")]
mod page {
    use js_sys::{Array, Function, Reflect, global};
    use wasm_bindgen::{JsCast, JsValue};

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    }

    fn call(of: &JsValue, name: &str, args: &[&JsValue]) -> JsValue {
        let Ok(function) = get(of, name).dyn_into::<Function>() else { return JsValue::UNDEFINED };
        let list: Array = args.iter().map(|a| (*a).clone()).collect();
        Reflect::apply(&function, of, &list).unwrap_or(JsValue::UNDEFINED)
    }

    fn document() -> JsValue {
        get(&global(), "document")
    }

    fn find(selector: &str) -> JsValue {
        call(&document(), "querySelector", &[&selector.into()])
    }

    pub fn system_dark() -> bool {
        let query = call(&global(), "matchMedia", &[&"(prefers-color-scheme: dark)".into()]);
        get(&query, "matches").as_bool().unwrap_or(false)
    }

    pub fn has_midi() -> bool {
        get(&get(&global(), "navigator"), "requestMIDIAccess").is_function()
    }

    /// What the site's pre-paint script does for a stored choice: the attribute the palette keys on, the ground and the
    /// colour scheme.
    pub fn paint(dark: bool) {
        let root = get(&document(), "documentElement");
        call(&root, "setAttribute", &[&"data-app-dark".into(), &if dark { "1" } else { "0" }.into()]);
        let style = get(&root, "style");
        let ground = if dark { "#0f182b" } else { "#f6f0e1" };
        let _ = Reflect::set(&style, &"backgroundColor".into(), &ground.into());
        let _ = Reflect::set(&style, &"colorScheme".into(), &if dark { "dark" } else { "light" }.into());
    }

    /// Scrolls the box `outer` so that `inner`, a child of it, is at its top.
    pub fn scroll_to(outer: &str, inner: &str) {
        let (outer, inner) = (find(outer), find(inner));
        if outer.is_null() || inner.is_null() {
            return;
        }
        let top = |el: &JsValue| get(&call(el, "getBoundingClientRect", &[]), "top").as_f64().unwrap_or(0.0);
        let at = |name: &str| get(&outer, name).as_f64().unwrap_or(0.0);
        let to = top(&inner) - top(&outer) + at("scrollTop");
        let most = at("scrollHeight") - at("clientHeight");
        let _ = Reflect::set(&outer, &"scrollTop".into(), &(to - 8.0).min(most).max(0.0).into());
    }

    /// Whether the keyboard is on a tab.
    pub fn on_tab() -> bool {
        get(&document(), "activeElement").is_object()
            && call(&get(&document(), "activeElement"), "getAttribute", &[&"role".into()]).as_string().as_deref()
                == Some("tab")
    }

    /// Moves the keyboard from its tab by an arrow, Home or End. Says what a press of the tab it arrived on does.
    pub fn move_tab(key: &str) -> Option<String> {
        let here = get(&document(), "activeElement");
        let list = call(&here, "closest", &[&"[role=tablist]".into()]);
        if list.is_null() || list.is_undefined() {
            return None;
        }
        let tabs = call(&list, "querySelectorAll", &[&"[role=tab]:not([disabled])".into()]);
        let count = get(&tabs, "length").as_f64().unwrap_or(0.0) as u32;
        let tab = |i: u32| Reflect::get_u32(&tabs, i).unwrap_or(JsValue::UNDEFINED);
        let at = (0..count).find(|&i| tab(i) == here)?;
        let next = match key {
            "ArrowRight" | "ArrowDown" => (at + 1) % count,
            "ArrowLeft" | "ArrowUp" => (at + count - 1) % count,
            "Home" => 0,
            _ => count - 1,
        };
        if next == at {
            return None;
        }
        call(&tab(next), "focus", &[]);
        call(&tab(next), "getAttribute", &[&"data-do".into()]).as_string()
    }

    pub fn width(selector: &str) -> Option<f64> {
        get(&find(selector), "clientWidth").as_f64()
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn system_dark() -> bool {
        false
    }
    pub fn has_midi() -> bool {
        true
    }
    pub fn paint(_: bool) {}
    pub fn on_tab() -> bool {
        false
    }
    pub fn move_tab(_: &str) -> Option<String> {
        None
    }
    pub fn scroll_to(_: &str, _: &str) {}
    pub fn width(_: &str) -> Option<f64> {
        None
    }
}

pub use page::*;
