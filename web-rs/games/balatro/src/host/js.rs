//! Script's objects, reached by name: what `web-sys` has no type for (Emscripten's module, IndexedDB results) and what
//! is not worth a feature of it.

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub fn window() -> JsValue {
    js_sys::global().into()
}

pub fn get(of: &JsValue, name: &str) -> JsValue {
    Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// `window.a.b`.
pub fn path(names: &[&str]) -> JsValue {
    names.iter().fold(window(), |at, name| get(&at, name))
}

pub fn set(on: &JsValue, name: &str, value: &JsValue) {
    let _ = Reflect::set(on, &name.into(), value);
}

/// `of.name(...args)`, its `this` kept. What is not a function is an error.
pub fn call(of: &JsValue, name: &str, args: &[&JsValue]) -> Result<JsValue, JsValue> {
    let function: Function = get(of, name).dyn_into()?;
    let list = Array::new();
    for arg in args {
        list.push(arg);
    }
    function.apply(of, &list)
}

/// `new window.Name(...args)`.
pub fn make(name: &str, args: &[&JsValue]) -> Result<JsValue, JsValue> {
    let list = Array::new();
    for arg in args {
        list.push(arg);
    }
    Reflect::construct(get(&window(), name).unchecked_ref::<Function>(), &list)
}

pub fn object(fields: &[(&str, JsValue)]) -> JsValue {
    let object = Object::new();
    for (name, value) in fields {
        set(&object, name, value);
    }
    object.into()
}

pub async fn wait(promise: JsValue) -> Result<JsValue, JsValue> {
    JsFuture::from(promise.dyn_into::<Promise>()?).await
}

/// A closure that lives as long as the page.
pub fn func0(f: impl FnMut() + 'static) -> JsValue {
    Closure::<dyn FnMut()>::new(f).into_js_value()
}

pub fn func1(f: impl FnMut(JsValue) + 'static) -> JsValue {
    Closure::<dyn FnMut(JsValue)>::new(f).into_js_value()
}

pub fn func2(f: impl FnMut(JsValue, JsValue) + 'static) -> JsValue {
    Closure::<dyn FnMut(JsValue, JsValue)>::new(f).into_js_value()
}

/// Hears an event until the returned function is called.
pub fn listen(target: &JsValue, kind: &'static str, heard: impl FnMut(JsValue) + 'static) -> impl FnOnce() + 'static {
    let heard = func1(heard);
    let options = object(&[("passive", false.into())]);
    let _ = call(target, "addEventListener", &[&kind.into(), &heard, &options]);
    let target = target.clone();
    move || drop(call(&target, "removeEventListener", &[&kind.into(), &heard]))
}

pub fn after(ms: f64, then: impl FnOnce() + 'static) -> JsValue {
    let then = Closure::once_into_js(then);
    call(&window(), "setTimeout", &[&then, &ms.into()]).unwrap_or_default()
}

pub fn every(ms: f64, then: impl FnMut() + 'static) -> JsValue {
    call(&window(), "setInterval", &[&func0(then), &ms.into()]).unwrap_or_default()
}

pub fn clear(timer: &JsValue) {
    // Timers and intervals share one list of numbers.
    let _ = call(&window(), "clearTimeout", &[timer]);
}

pub fn animation_frame(then: &JsValue) -> JsValue {
    call(&window(), "requestAnimationFrame", &[then]).unwrap_or_default()
}

pub fn now() -> f64 {
    js_sys::Date::now()
}

pub fn hidden() -> bool {
    path(&["document", "visibilityState"]).as_string().is_some_and(|state| state == "hidden")
}

pub fn element(id_or_selector: &str) -> Option<web_sys::Element> {
    web_sys::window()?.document()?.query_selector(id_or_selector).ok()?
}

pub fn warn(line: &str) {
    let _ = call(&path(&["console"]), "warn", &[&line.into()]);
}

pub fn text_of(bytes: &Uint8Array) -> String {
    String::from_utf8_lossy(&bytes.to_vec()).into_owned()
}

/// A value an error carried, as words.
pub fn said(error: &JsValue) -> String {
    error.as_string().unwrap_or_else(|| get(error, "message").as_string().unwrap_or_default())
}
