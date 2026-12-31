//! What only this game asks of the browser, and the kit has no word for. Outside a browser every question is answered
//! with nothing.

/// The three media questions of `hooks.ts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Media {
    /// Altar above, list below, and the document scrolls.
    pub stacked: bool,
    /// The rooms are a bar along the bottom.
    pub bar: bool,
    /// No height to spend: a phone held sideways.
    pub short: bool,
}

/// Left, top, width, height in the window.
pub type Rect = (f64, f64, f64, f64);

/// A file the player gave.
#[derive(Clone, Debug)]
pub enum Given {
    Text(String),
    TooBig,
    Unread,
}

#[cfg(target_arch = "wasm32")]
pub use real::*;

#[cfg(target_arch = "wasm32")]
mod real {
    use std::cell::{Cell, RefCell};

    use js_sys::{Array, Function, Object, Promise, Reflect};
    use kit::browser::wasm_bindgen::prelude::Closure;
    use kit::browser::wasm_bindgen::{JsCast, JsValue};
    use kit::browser::web_sys::{Blob, Element, Event, HtmlElement, HtmlInputElement};
    use kit::browser::{document, window};

    use super::{Given, Media, Rect};

    thread_local! {
        static COPIED: Cell<Option<bool>> = const { Cell::new(None) };
        static GIVEN: RefCell<Option<Given>> = const { RefCell::new(None) };
        static TURNED: Cell<Option<[f64; 4]>> = const { Cell::new(None) };
        static LISTENING: Cell<bool> = const { Cell::new(false) };
    }

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    }

    fn call(of: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
        let method = get(of, name).dyn_into::<Function>().ok()?;
        method.apply(of, &args.iter().collect::<Array>()).ok()
    }

    fn matches(query: &str) -> bool {
        call(&window(), "matchMedia", &[query.into()]).is_some_and(|list| get(&list, "matches").as_bool() == Some(true))
    }

    pub fn media() -> Media {
        Media {
            stacked: matches("(max-width: 33.99rem), (max-width: 61.99rem) and (min-height: 34.01rem)"),
            bar: matches("(max-width: 61.99rem)"),
            short: matches("(max-height: 34rem)"),
        }
    }

    fn found(selector: &str) -> Option<Element> {
        document().query_selector(selector).ok()?
    }

    pub fn rect(selector: &str) -> Option<Rect> {
        let at = found(selector)?.get_bounding_client_rect();
        Some((at.left(), at.top(), at.width(), at.height()))
    }

    pub fn scroll_y() -> f64 {
        get(&window(), "scrollY").as_f64().unwrap_or(0.0)
    }

    /// At once, whatever the sheet says of scrolling.
    pub fn scroll_top() {
        let to = Object::new();
        let _ = Reflect::set(&to, &"top".into(), &0.0.into());
        let _ = Reflect::set(&to, &"behavior".into(), &"instant".into());
        let _ = call(&window(), "scrollTo", &[to.into()]);
    }

    /// The `theme-color` the game adds for Safari's bars, in its own ground. None takes it away.
    pub fn theme_color(theme: Option<&str>) {
        if let Some(old) = found("meta[data-toj-theme]") {
            old.remove();
        }
        let Some(theme) = theme else { return };
        let Some(root) = found("#play .toj") else { return };
        let style = window().get_computed_style(&root).ok().flatten();
        let ground = style.and_then(|style| style.get_property_value("--toj-ground").ok()).unwrap_or_default();
        let Ok(meta) = document().create_element("meta") else { return };
        let _ = meta.set_attribute("name", "theme-color");
        let _ = meta.set_attribute("content", ground.trim());
        let _ = meta.set_attribute("data-toj-theme", theme);
        if let Ok(Some(head)) = document().query_selector("head") {
            let _ = head.append_child(&meta);
        }
    }

    pub fn click(selector: &str) {
        if let Some(found) = found(selector) {
            found.unchecked_into::<HtmlElement>().click();
        }
    }

    /// Puts `text` on the clipboard. `copied` says how it went.
    pub fn copy(text: &str) {
        let clipboard = get(&window().navigator(), "clipboard");
        let Some(promise) = call(&clipboard, "writeText", &[text.into()]) else { return COPIED.set(Some(false)) };
        then(&promise, |_| COPIED.set(Some(true)), |_| COPIED.set(Some(false)));
    }

    pub fn copied() -> Option<bool> {
        COPIED.take()
    }

    fn then(promise: &JsValue, yes: impl FnOnce(JsValue) + 'static, no: impl FnOnce(JsValue) + 'static) {
        let yes = Closure::once_into_js(yes);
        let no = Closure::once_into_js(no);
        let promise: &Promise = promise.unchecked_ref();
        let _ = call(promise, "then", &[yes, no]);
    }

    /// Hands the player `text` as a file.
    pub fn download(name: &str, text: &str) -> bool {
        let made = || {
            let parts = Array::of1(&text.into());
            let blob = Blob::new_with_str_sequence(&parts).ok()?;
            let urls = get(&window(), "URL");
            let url = call(&urls, "createObjectURL", &[blob.into()])?.as_string()?;
            let link = document().create_element("a").ok()?;
            link.set_attribute("href", &url).ok()?;
            link.set_attribute("download", name).ok()?;
            let body = found("body")?;
            body.append_child(&link).ok()?;
            link.unchecked_ref::<HtmlElement>().click();
            link.remove();
            let revoke = Closure::once_into_js(move || {
                let _ = call(&get(&window(), "URL"), "revokeObjectURL", &[url.into()]);
            });
            let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 4_000);
            Some(())
        };
        made().is_some()
    }

    /// Reads the file a field was given, and empties the field for the next one. `given` has it.
    pub fn read_file(selector: &str) {
        let Some(input) = found(selector).and_then(|el| el.dyn_into::<HtmlInputElement>().ok()) else { return };
        let file = get(&get(&input, "files"), "0");
        input.set_value("");
        if file.is_undefined() {
            return;
        }
        if get(&file, "size").as_f64().unwrap_or(0.0) > 2_000_000.0 {
            return GIVEN.set(Some(Given::TooBig));
        }
        let Some(promise) = call(&file, "text", &[]) else { return GIVEN.set(Some(Given::Unread)) };
        then(
            &promise,
            |text| GIVEN.set(Some(text.as_string().map_or(Given::Unread, Given::Text))),
            |_| GIVEN.set(Some(Given::Unread)),
        );
    }

    pub fn given() -> Option<Given> {
        GIVEN.take()
    }

    /// Whether moving the device is a way to look at things, and whether the platform asks first.
    pub fn orientation() -> (bool, bool) {
        let event = get(&window(), "DeviceOrientationEvent");
        let capable = !event.is_undefined() && matches("(pointer: coarse)");
        (capable, get(&event, "requestPermission").is_function())
    }

    /// Call it from the press itself: Safari asks only then. `tilt_granted` has the answer.
    pub fn ask_orientation() {
        let event = get(&window(), "DeviceOrientationEvent");
        match call(&event, "requestPermission", &[]) {
            Some(promise) => then(
                &promise,
                |answer| GRANTED.set(Some(answer.as_string().as_deref() == Some("granted"))),
                |_| GRANTED.set(Some(false)),
            ),
            None => GRANTED.set(Some(!get(&event, "requestPermission").is_function())),
        }
    }

    thread_local! {
        static GRANTED: Cell<Option<bool>> = const { Cell::new(None) };
    }

    pub fn granted() -> Option<bool> {
        GRANTED.take()
    }

    pub fn listen_orientation() {
        if LISTENING.replace(true) {
            return;
        }
        let heard = Closure::<dyn FnMut(Event)>::new(|event: Event| {
            let (Some(alpha), Some(beta), Some(gamma)) = (
                get(&event, "alpha").as_f64(),
                get(&event, "beta").as_f64(),
                get(&event, "gamma").as_f64(),
            ) else {
                return;
            };
            let screen = get(&get(&get(&window(), "screen"), "orientation"), "angle")
                .as_f64()
                .or_else(|| get(&window(), "orientation").as_f64())
                .unwrap_or(0.0);
            TURNED.set(Some([alpha, beta, gamma, screen]));
        })
        .into_js_value();
        let _ = window().add_event_listener_with_callback("deviceorientation", heard.unchecked_ref());
    }

    /// The newest sample since it was last asked: alpha, beta, gamma, and the screen's turn.
    pub fn turned() -> Option<[f64; 4]> {
        TURNED.take()
    }

    /// "3 days ago", in the page's language (`Intl.RelativeTimeFormat`).
    pub fn relative(count: f64, unit: &str) -> Option<String> {
        let intl = get(&js_sys::global(), "Intl");
        let maker = get(&intl, "RelativeTimeFormat").dyn_into::<Function>().ok()?;
        let options = Object::new();
        let _ = Reflect::set(&options, &"numeric".into(), &"auto".into());
        let args = Array::of2(&kit::words::language().into(), &options);
        let format = Reflect::construct(&maker, &args).ok()?;
        call(&format, "format", &[count.into(), unit.into()])?.as_string()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use none::*;

#[cfg(not(target_arch = "wasm32"))]
mod none {
    use super::{Given, Media, Rect};

    pub fn media() -> Media {
        Media::default()
    }
    pub fn rect(_: &str) -> Option<Rect> {
        None
    }
    pub fn scroll_y() -> f64 {
        0.0
    }
    pub fn scroll_top() {}
    pub fn theme_color(_: Option<&str>) {}
    pub fn click(_: &str) {}
    pub fn copy(_: &str) {}
    pub fn copied() -> Option<bool> {
        None
    }
    pub fn download(_: &str, _: &str) -> bool {
        true
    }
    pub fn read_file(_: &str) {}
    pub fn given() -> Option<Given> {
        None
    }
    pub fn orientation() -> (bool, bool) {
        (false, false)
    }
    pub fn ask_orientation() {}
    pub fn granted() -> Option<bool> {
        None
    }
    pub fn listen_orientation() {}
    pub fn turned() -> Option<[f64; 4]> {
        None
    }
    pub fn relative(count: f64, unit: &str) -> Option<String> {
        let ago = crate::engine::numbers::js_num(count.abs());
        let many = if count.abs() == 1.0 { "" } else { "s" };
        Some([&ago, " ", unit, many, " ago"].concat())
    }
}
