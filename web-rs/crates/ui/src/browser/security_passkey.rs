//! Making a passkey (`authClient.passkey.addPasskey`, which is `@simplewebauthn/browser`): the server's options, with
//! their base64url turned to bytes, go to `navigator.credentials.create`, and what comes back goes to the server as
//! base64url again. Done by hand rather than with `parseCreationOptionsFromJSON`, which older browsers have not.

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

use super::field;

/// What the authenticator would not do, in the library's words where it has its own.
pub struct Declined {
    pub message: Option<String>,
}

pub fn supported() -> bool {
    !field(&window_value(), "PublicKeyCredential").is_undefined()
}

fn window_value() -> JsValue {
    web_sys::window().map_or(JsValue::UNDEFINED, JsValue::from)
}

fn bytes(text: &str) -> Option<Uint8Array> {
    let mut plain = text.replace('-', "+").replace('_', "/");
    while !plain.len().is_multiple_of(4) {
        plain.push('=');
    }
    let raw = web_sys::window()?.atob(&plain).ok()?;
    let data: Vec<u8> = raw.chars().map(|c| c as u8).collect();
    Some(Uint8Array::from(data.as_slice()))
}

fn url64(buffer: &JsValue) -> String {
    const SET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let data = Uint8Array::new(buffer).to_vec();
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(char::from(SET[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    out
}

fn put(object: &JsValue, name: &str, value: &JsValue) {
    let _ = Reflect::set(object, &name.into(), value);
}

/// The options as the browser wants them.
fn creation(options: &Value) -> Option<JsValue> {
    let made = js_sys::JSON::parse(&options.to_string()).ok()?;
    put(&made, "challenge", &bytes(options["challenge"].as_str()?)?.into());
    put(&field(&made, "user"), "id", &bytes(options["user"]["id"].as_str()?)?.into());
    let excluded = field(&made, "excludeCredentials");
    if let Some(list) = excluded.dyn_ref::<Array>() {
        for (at, item) in list.iter().enumerate() {
            put(&item, "id", &bytes(options["excludeCredentials"][at]["id"].as_str()?)?.into());
        }
    }
    let asked = Object::new();
    put(&asked, "publicKey", &made);
    Some(asked.into())
}

/// Calls `object.name()`, if it has one.
fn call(object: &JsValue, name: &str) -> Option<JsValue> {
    field(object, name).dyn_ref::<Function>()?.call0(object).ok()
}

/// The registration as `verify-registration` reads it, without the client extension results, as React sends it.
fn answer(made: &JsValue) -> Value {
    let response = field(made, "response");
    let text = |value: JsValue| value.as_string();
    let buffer = |value: &JsValue| if value.is_object() { Some(url64(value)) } else { None };
    let transports: Vec<String> = call(&response, "getTransports")
        .and_then(|list| list.dyn_into::<Array>().ok())
        .map(|list| list.iter().filter_map(|item| item.as_string()).collect())
        .unwrap_or_default();
    let mut body = json!({
        "id": text(field(made, "id")),
        "rawId": buffer(&field(made, "rawId")),
        "type": text(field(made, "type")),
        "response": {
            "attestationObject": buffer(&field(&response, "attestationObject")),
            "clientDataJSON": buffer(&field(&response, "clientDataJSON")),
            "transports": transports,
        },
    });
    if let Some(n) = call(&response, "getPublicKeyAlgorithm").and_then(|n| n.as_f64()) {
        body["response"]["publicKeyAlgorithm"] = json!(n as i64);
    }
    for (name, getter) in [("publicKey", "getPublicKey"), ("authenticatorData", "getAuthenticatorData")] {
        if let Some(value) = call(&response, getter).and_then(|v| buffer(&v)) {
            body["response"][name] = json!(value);
        }
    }
    if let Some(attachment) = text(field(made, "authenticatorAttachment")) {
        body["authenticatorAttachment"] = json!(attachment);
    }
    body
}

/// Asks the authenticator for a new key for these options.
pub async fn create(options: &Value) -> Result<Value, Declined> {
    let failed = || Declined { message: None };
    let asked = creation(options).ok_or_else(failed)?;
    let navigator = field(&window_value(), "navigator");
    let credentials = field(&navigator, "credentials");
    let create = field(&credentials, "create").dyn_into::<Function>().map_err(|_| failed())?;
    let promise = create.call1(&credentials, &asked).ok().and_then(|p| p.dyn_into::<Promise>().ok());
    match JsFuture::from(promise.ok_or_else(failed)?).await {
        Ok(made) => Ok(answer(&made)),
        Err(error) => {
            let message = match field(&error, "name").as_string().as_deref() {
                Some("InvalidStateError") => Some("Previously registered".to_owned()),
                Some("AbortError") => Some("Registration cancelled".to_owned()),
                _ => field(&error, "message").as_string().filter(|m| !m.is_empty()),
            };
            Err(Declined { message })
        }
    }
}
