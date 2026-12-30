//! The few calls of the platform that are made by name: they cost less than web-sys's types for them.

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array, Uint32Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub fn get(object: &JsValue, name: &str) -> JsValue {
    Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

pub fn set(object: &JsValue, name: &str, value: &JsValue) {
    let _ = Reflect::set(object, &name.into(), value);
}

pub fn object(pairs: &[(&str, JsValue)]) -> JsValue {
    let object = Object::new();
    for (name, value) in pairs {
        set(&object, name, value);
    }
    object.into()
}

pub fn call(target: &JsValue, method: &str, args: &[&JsValue]) -> Option<JsValue> {
    let function: Function = get(target, method).dyn_into().ok()?;
    function.apply(target, &args.iter().copied().collect::<Array>()).ok()
}

pub async fn settled(promise: Option<JsValue>) -> Option<JsValue> {
    JsFuture::from(promise?.dyn_into::<Promise>().ok()?).await.ok()
}

pub fn bytes(data: &[u8]) -> JsValue {
    Uint8Array::from(data).into()
}

pub fn words(data: &[u32]) -> JsValue {
    Uint32Array::from(data).into()
}

pub fn to_bytes(value: &JsValue) -> Vec<u8> {
    value.dyn_ref::<Uint8Array>().map(Uint8Array::to_vec).unwrap_or_default()
}

pub fn to_words(value: &JsValue) -> Vec<u32> {
    value.dyn_ref::<Uint32Array>().map(Uint32Array::to_vec).unwrap_or_default()
}
