//! The few things of the page the device needs. A [`Timer`] and a [`Listener`] end when they are dropped.

use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

pub fn window() -> web_sys::Window {
    web_sys::window().expect("a window")
}

pub fn document() -> web_sys::Document {
    window().document().expect("a document")
}

pub fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

/// `object.name`, undefined when there is none.
pub fn get(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
}

pub struct Timer {
    id: i32,
    every: bool,
    _run: Closure<dyn FnMut()>,
}

impl Timer {
    pub fn new(ms: f64, run: impl FnMut() + 'static) -> Self {
        Self::set(ms, false, run)
    }

    pub fn every(ms: f64, run: impl FnMut() + 'static) -> Self {
        Self::set(ms, true, run)
    }

    fn set(ms: f64, every: bool, run: impl FnMut() + 'static) -> Self {
        let run = Closure::<dyn FnMut()>::new(run);
        let f: &Function = run.as_ref().unchecked_ref();
        let ms = ms.max(0.0).round() as i32;
        let id = if every {
            window().set_interval_with_callback_and_timeout_and_arguments_0(f, ms)
        } else {
            window().set_timeout_with_callback_and_timeout_and_arguments_0(f, ms)
        };
        Self { id: id.unwrap_or_default(), every, _run: run }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if self.every {
            window().clear_interval_with_handle(self.id);
        } else {
            window().clear_timeout_with_handle(self.id);
        }
    }
}

pub struct Listener {
    on: web_sys::EventTarget,
    name: &'static str,
    run: Closure<dyn FnMut(web_sys::Event)>,
}

impl Listener {
    pub fn new(on: &web_sys::EventTarget, name: &'static str, run: impl FnMut(web_sys::Event) + 'static) -> Self {
        let run = Closure::<dyn FnMut(web_sys::Event)>::new(run);
        let _ = on.add_event_listener_with_callback(name, run.as_ref().unchecked_ref());
        Self { on: on.clone(), name, run }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.on.remove_event_listener_with_callback(self.name, self.run.as_ref().unchecked_ref());
    }
}

fn after(ms: i32) -> Promise {
    Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    })
}

pub async fn sleep(ms: i32) {
    let _ = JsFuture::from(after(ms)).await;
}

/// What a promise answered, or none when it took longer than `ms`.
pub async fn within(promise: Promise, ms: i32) -> Option<Result<JsValue, JsValue>> {
    // Wrapped, so that a late answer and the timer cannot be mistaken for each other.
    let late = JsValue::from(js_sys::Object::new());
    let mark = late.clone();
    let timer = Promise::new(&mut |done, _| {
        let mark = mark.clone();
        let tell = Closure::once_into_js(move || {
            let _ = done.call1(&JsValue::NULL, &mark);
        });
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(tell.unchecked_ref(), ms);
    });
    match JsFuture::from(Promise::race(&js_sys::Array::of2(&promise, &timer))).await {
        Ok(value) if value == late => None,
        other => Some(other),
    }
}
