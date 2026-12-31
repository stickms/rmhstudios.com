//! The programs of others the reader hosts (pdf.js, epub-ts, IndexedDB) have no types here: they are asked by name.

use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub type Res<T = JsValue> = Result<T, JsValue>;

pub fn get(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// `a.b.c`
pub fn path(object: &JsValue, names: &str) -> JsValue {
    names.split('.').fold(object.clone(), |at, name| get(&at, name))
}

pub fn set(object: &JsValue, name: &str, value: impl Into<JsValue>) {
    let _ = Reflect::set(object, &name.into(), &value.into());
}

/// An object of these fields.
pub fn object(fields: &[(&str, JsValue)]) -> JsValue {
    let object: JsValue = Object::new().into();
    for (name, value) in fields {
        set(&object, name, value.clone());
    }
    object
}

pub fn string(object: &JsValue, name: &str) -> String {
    get(object, name).as_string().unwrap_or_default()
}

pub fn number(object: &JsValue, name: &str) -> f64 {
    get(object, name).as_f64().unwrap_or_default()
}

pub fn call(object: &JsValue, name: &str, args: &[JsValue]) -> Res {
    let method: Function = get(object, name).dyn_into()?;
    Reflect::apply(&method, object, &args.iter().collect::<Array>())
}

pub fn construct(class: &JsValue, args: &[JsValue]) -> Res {
    Reflect::construct(class.unchecked_ref::<Function>(), &args.iter().collect::<Array>())
}

/// A promise's answer; anything else is its own.
pub async fn wait(value: JsValue) -> Res {
    match value.dyn_into::<Promise>() {
        Ok(promise) => JsFuture::from(promise).await,
        Err(value) => Ok(value),
    }
}

pub async fn call_wait(object: &JsValue, name: &str, args: &[JsValue]) -> Res {
    wait(call(object, name, args)?).await
}

/// A function of one value for as long as the page lasts.
pub fn function(run: impl FnMut(JsValue) -> JsValue + 'static) -> JsValue {
    Closure::<dyn FnMut(JsValue) -> JsValue>::new(run).into_js_value()
}

/// A promise, and what keeps it.
pub fn gate() -> (Promise, Function) {
    let mut kept = None;
    let promise = Promise::new(&mut |resolve, _| kept = Some(resolve));
    (promise, kept.unwrap_or_default_function())
}

trait OrNothing {
    fn unwrap_or_default_function(self) -> Function;
}

impl OrNothing for Option<Function> {
    fn unwrap_or_default_function(self) -> Function {
        self.unwrap_or_else(|| Function::new_no_args(""))
    }
}

/// Waits this many milliseconds.
pub async fn sleep(ms: i32) {
    let (promise, done) = gate();
    let _ = leptos::prelude::window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    let _ = JsFuture::from(promise).await;
}

/// Waits for the next frame.
pub async fn frame() {
    let (promise, done) = gate();
    let _ = leptos::prelude::window().request_animation_frame(&done);
    let _ = JsFuture::from(promise).await;
}

pub fn now() -> f64 {
    js_sys::Date::now()
}
