//! What only this game asks of the browser. In a test there is none of it, and these do nothing.

#[cfg(target_arch = "wasm32")]
mod on_a_page {
    use std::cell::RefCell;

    use js_sys::{Array, Function, Object, Reflect};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    fn get(on: &JsValue, name: &str) -> Option<JsValue> {
        let value = Reflect::get(on, &name.into()).ok()?;
        (!value.is_undefined() && !value.is_null()).then_some(value)
    }

    fn set(on: &JsValue, name: &str, value: &JsValue) {
        let _ = Reflect::set(on, &name.into(), value);
    }

    fn call(on: &JsValue, name: &str, with: &[&JsValue]) -> Option<JsValue> {
        let function: Function = get(on, name)?.dyn_into().ok()?;
        let with: Array = with.iter().map(|value| (*value).clone()).collect();
        function.apply(on, &with).ok()
    }

    fn global(name: &str) -> Option<JsValue> {
        get(&js_sys::global(), name)
    }

    fn make(class: &str, with: &[&JsValue]) -> Option<JsValue> {
        let class: Function = global(class)?.dyn_into().ok()?;
        let with: Array = with.iter().map(|value| (*value).clone()).collect();
        Reflect::construct(&class, &with).ok()
    }

    thread_local! {
        static TRACK: RefCell<String> = const { RefCell::new(String::new()) };
        static TRACK_ELEMENT: RefCell<Option<JsValue>> = const { RefCell::new(None) };
    }

    fn track() -> Option<JsValue> {
        TRACK_ELEMENT.with_borrow_mut(|had| {
            if had.is_none() {
                let audio = TRACK.with_borrow(|track| make("Audio", &[&track.as_str().into()]))?;
                set(&audio, "loop", &true.into());
                set(&audio, "preload", &"none".into());
                *had = Some(audio);
            }
            had.clone()
        })
    }

    /// Where the music is, told once as the game begins.
    pub fn music_source(address: String) {
        TRACK.set(address);
    }

    /// Plays, and says nothing when the browser will not have it.
    fn start(audio: &JsValue) {
        if let Some(started) = call(audio, "play", &[]).and_then(|p| p.dyn_into::<js_sys::Promise>().ok()) {
            // A refusal that nobody takes would be reported as the game's own failure.
            let quiet = Closure::once_into_js(|_: JsValue| {});
            call(&started, "catch", &[&quiet]);
        }
    }

    pub fn music_play(volume: f64) {
        let Some(audio) = track() else { return };
        set(&audio, "volume", &volume.into());
        set(&audio, "muted", &false.into());
        set(&audio, "currentTime", &0.into());
        start(&audio);
    }

    /// Inside a press: a phone lets a sound begin later only if it began in one.
    pub fn music_unlock() {
        let Some(audio) = track() else { return };
        if get(&audio, "paused").is_some_and(|paused| paused.is_truthy()) {
            set(&audio, "muted", &true.into());
            start(&audio);
            call(&audio, "pause", &[]);
        }
    }

    pub fn music_stop() {
        TRACK_ELEMENT.with_borrow(|had| {
            if let Some(audio) = had {
                call(audio, "pause", &[]);
            }
        });
    }

    pub fn music_volume(volume: f64) {
        TRACK_ELEMENT.with_borrow(|had| {
            if let Some(audio) = had {
                set(audio, "volume", &volume.into());
            }
        });
    }

    /// A finger and no mouse: a field that took the keyboard by itself would bring up half a screen of keys.
    pub fn coarse() -> bool {
        global("window")
            .and_then(|window| call(&window, "matchMedia", &[&"(hover: none) and (pointer: coarse)".into()]))
            .and_then(|query| get(&query, "matches"))
            .is_some_and(|matches| matches.is_truthy())
    }

    pub fn hour() -> i64 {
        let hour = js_sys::Date::new_0().get_hours() % 12;
        if hour == 0 { 12 } else { hour.into() }
    }

    /// `--kb-inset` on `<html>` is the software keyboard's height, so that the game ends where it begins
    /// (`hooks/useKeyboardInset`, `lib/keyboard-inset.ts`).
    pub fn watch_keyboard() {
        let Some(window) = global("window") else { return };
        let Some(viewport) = get(&window, "visualViewport") else { return };
        let Some(root) = get(&window, "document").and_then(|document| get(&document, "documentElement")) else {
            return;
        };
        let Some(style) = get(&root, "style") else { return };
        let heard = {
            let (viewport, root) = (viewport.clone(), root.clone());
            Closure::<dyn FnMut()>::new(move || {
                let number = |on: &JsValue, name: &str| get(on, name).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let covered =
                    number(&root, "clientHeight") - number(&viewport, "height") - number(&viewport, "offsetTop");
                // A pinch is no keyboard, and a toolbar's coming and going is less than this.
                let inset = if number(&viewport, "scale") > 1.01 || covered < 100.0 { 0.0 } else { covered.round() };
                if inset == 0.0 {
                    call(&style, "removeProperty", &[&"--kb-inset".into()]);
                } else {
                    let height = [
                        String::from(js_sys::Number::from(inset).to_string_with_radix(10).unwrap_or_default()),
                        "px".into(),
                    ];
                    call(&style, "setProperty", &[&"--kb-inset".into(), &height.concat().into()]);
                }
            })
            .into_js_value()
        };
        for name in ["resize", "scroll"] {
            call(&viewport, "addEventListener", &[&name.into(), &heard]);
        }
    }

    /// The system's own share sheet. False where there is none.
    pub fn can_share() -> bool {
        global("navigator").and_then(|navigator| get(&navigator, "share")).is_some()
    }

    pub fn share(title: &str, text: &str, url: &str) {
        let Some(navigator) = global("navigator") else { return };
        let data: JsValue = Object::new().into();
        for (name, value) in [("title", title), ("text", text), ("url", url)] {
            set(&data, name, &value.into());
        }
        call(&navigator, "share", &[&data]);
    }

    /// A time as the page's language writes it.
    pub fn date(iso: &str, time: bool) -> String {
        let options: JsValue = Object::new().into();
        set(&options, "dateStyle", &"medium".into());
        if time {
            set(&options, "timeStyle", &"short".into());
        }
        let when = js_sys::Date::new(&iso.into());
        let locales: JsValue = Array::of1(&kit::words::language().into()).into();
        get(&js_sys::global(), "Intl")
            .and_then(|intl| get(&intl, "DateTimeFormat"))
            .and_then(|class| class.dyn_into::<Function>().ok())
            .and_then(|class| Reflect::construct(&class, &Array::of2(&locales, &options)).ok())
            .and_then(|format| call(&format, "format", &[when.as_ref()]))
            .and_then(|said| said.as_string())
            .unwrap_or_default()
    }
}

#[cfg(target_arch = "wasm32")]
pub use on_a_page::*;

#[cfg(not(target_arch = "wasm32"))]
mod in_a_test {
    pub fn music_source(_: String) {}
    pub fn music_play(_: f64) {}
    pub fn music_unlock() {}
    pub fn music_stop() {}
    pub fn music_volume(_: f64) {}
    pub fn coarse() -> bool {
        false
    }
    pub fn hour() -> i64 {
        3
    }
    pub fn watch_keyboard() {}
    pub fn can_share() -> bool {
        false
    }
    pub fn share(_: &str, _: &str, _: &str) {}
    pub fn date(iso: &str, _: bool) -> String {
        iso.chars().take(10).collect()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use in_a_test::*;
