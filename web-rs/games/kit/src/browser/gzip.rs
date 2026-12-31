//! `CompressionStream`, by name: a browser without it says None.

use js_sys::{Array, Function, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use super::dom::window;

fn call(of: &JsValue, name: &str, args: &Array) -> Option<JsValue> {
    let method: Function = Reflect::get(of, &name.into()).ok()?.dyn_into().ok()?;
    Reflect::apply(&method, of, args).ok()
}

fn make(name: &str, with: &JsValue) -> Option<JsValue> {
    let kind: Function = Reflect::get(&window(), &name.into()).ok()?.dyn_into().ok()?;
    Reflect::construct(&kind, &Array::of1(with)).ok()
}

/// `text` gzipped, as base64.
pub async fn base64(text: &str) -> Option<String> {
    let gzip = make("CompressionStream", &"gzip".into())?;
    let blob = make("Blob", &Array::of1(&text.into()))?;
    let stream = call(&blob, "stream", &Array::new())?;
    let packed = call(&stream, "pipeThrough", &Array::of1(&gzip))?;
    let response = make("Response", &packed)?;
    let buffer = call(&response, "arrayBuffer", &Array::new())?;
    let buffer = JsFuture::from(buffer.dyn_into::<js_sys::Promise>().ok()?).await.ok()?;
    // One character for each byte, which `btoa` takes.
    let bytes: String = Uint8Array::new(&buffer).to_vec().into_iter().map(char::from).collect();
    window().btoa(&bytes).ok()
}
