//! The phone's accelerometer, for swing-to-bowl. The kit has no such event and only this game wants it, so the listener
//! is here: it keeps what `devicemotion` says until the next frame takes it.

use super::swing::Sample;

#[cfg(target_arch = "wasm32")]
pub use web::{listen, swingable, take};

#[cfg(target_arch = "wasm32")]
mod web {
    use std::cell::{Cell, RefCell};

    use js_sys::{Function, Promise, Reflect};
    use kit::browser::wasm_bindgen::prelude::Closure;
    use kit::browser::wasm_bindgen::{JsCast, JsValue};
    use kit::browser::web_sys::Event;
    use kit::browser::{now, window};

    use super::Sample;

    thread_local! {
        static HEARD: RefCell<Vec<Sample>> = const { RefCell::new(Vec::new()) };
        static LISTENING: Cell<bool> = const { Cell::new(false) };
    }

    fn get(of: &JsValue, name: &str) -> JsValue {
        Reflect::get(of, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    }

    /// `motionCapableDevice`: orientation events, and a finger for a pointer.
    pub fn swingable() -> bool {
        // By name: the kit's web-sys has no `matchMedia`, and this is its one use.
        let query = get(&window(), "matchMedia")
            .dyn_ref::<Function>()
            .and_then(|ask| ask.call1(&window(), &JsValue::from_str("(pointer: coarse)")).ok())
            .unwrap_or(JsValue::UNDEFINED);
        let coarse = !query.is_undefined() && get(&query, "matches").as_bool() == Some(true);
        coarse && !get(&window(), "DeviceOrientationEvent").is_undefined()
    }

    /// Call it from the press itself: Safari asks only then.
    pub fn listen() {
        let request = get(&get(&window(), "DeviceMotionEvent"), "requestPermission");
        let Some(request) = request.dyn_ref::<Function>() else { return attach() };
        let Ok(promise) = request.call0(&get(&window(), "DeviceMotionEvent")) else { return };
        let granted = Closure::once_into_js(|answer: JsValue| {
            if answer.as_string().as_deref() == Some("granted") {
                attach();
            }
        });
        // `then` by name: the promise's own method wants a typed closure.
        if let Some(then) = get(&promise, "then").dyn_ref::<Function>() {
            let _ = then.call1(&promise.unchecked_into::<Promise>(), &granted);
        }
    }

    fn attach() {
        if LISTENING.replace(true) {
            return;
        }
        let heard = Closure::<dyn FnMut(Event)>::new(|event: Event| {
            // `acceleration` has gravity taken out, where there is one.
            let clean = get(&event, "acceleration");
            let gravity_free = !clean.is_null() && !clean.is_undefined() && get(&clean, "x").as_f64().is_some();
            let raw = if gravity_free { clean } else { get(&event, "accelerationIncludingGravity") };
            if raw.is_null() || raw.is_undefined() {
                return;
            }
            let (Some(x), Some(y), Some(z)) =
                (get(&raw, "x").as_f64(), get(&raw, "y").as_f64(), get(&raw, "z").as_f64())
            else {
                return;
            };
            let rotation = get(&event, "rotationRate");
            let twist = if rotation.is_object() { get(&rotation, "alpha").as_f64().unwrap_or(0.0) } else { 0.0 };
            HEARD.with_borrow_mut(|heard| {
                if heard.len() < 120 {
                    heard.push(Sample { x, y, z, gravity_free, twist, t: now() });
                }
            });
        })
        .into_js_value();
        let _ = window().add_event_listener_with_callback("devicemotion", heard.unchecked_ref());
    }

    /// What came since the last frame.
    pub fn take() -> Vec<Sample> {
        HEARD.take()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn swingable() -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
pub fn listen() {}

#[cfg(not(target_arch = "wasm32"))]
pub fn take() -> Vec<Sample> {
    Vec::new()
}
