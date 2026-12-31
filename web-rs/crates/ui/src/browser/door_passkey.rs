//! Signing in with a passkey (`authClient.signIn.passkey`, `@better-auth/passkey`): the server's challenge, the
//! browser's ceremony, the answer back. It is offered in the email field's own list where the browser can do that, and
//! by the button.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::window;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, Element};

use super::door::{Login, Refused, ask, complain, post};
use super::{field, listen};
use crate::calc::door as rules;
use crate::i18n::use_t;

/// The request waiting in the field's list, so it can be called off.
#[derive(Default)]
pub struct Pending {
    abort: RefCell<Option<AbortController>>,
    watched: std::cell::Cell<bool>,
}

pub fn stop(login: &Login) {
    if let Some(abort) = login.passkey.abort.borrow_mut().take() {
        abort.abort();
    }
}

/// Waits for a passkey to be picked from the email field's list. Says nothing if it cannot.
pub fn offer(login: Rc<Login>) {
    let class = field(&window(), "PublicKeyCredential");
    let can = field(&class, "isConditionalMediationAvailable");
    let Ok(can) = can.dyn_into::<js_sys::Function>() else { return };
    let Ok(answer) = can.call0(&class) else { return };
    stop(&login);
    let Ok(abort) = AbortController::new() else { return };
    let signal = abort.signal();
    *login.passkey.abort.borrow_mut() = Some(abort);
    // A page that goes leaves no request open in the window.
    if !login.passkey.watched.replace(true) {
        let leaving = login.clone();
        listen(&window(), "pagehide", false, move |_| stop(&leaving));
    }
    spawn_local(async move {
        let can = JsFuture::from(js_sys::Promise::resolve(&answer)).await;
        if !can.is_ok_and(|can| can.is_truthy()) || signal.aborted() {
            return;
        }
        let Ok(options) = ask("GET", "/api/auth/passkey/generate-authenticate-options", None, None).await else {
            return;
        };
        if signal.aborted() {
            return;
        }
        // Called off, or nothing picked: nothing is said.
        let Some(response) = ceremony(&options, Some(&signal)).await else { return };
        match verify(response).await {
            Ok(()) => login.enter(),
            Err(refused) => {
                let failed = use_t("pages").s("passkey-error", "Passkey sign-in was cancelled or failed.");
                let id = if login.stage.has_attribute("data-email") { "sd-email-error" } else { "sd-start-error" };
                complain(&login.stage, id, &refused.words(failed));
            }
        }
    });
}

/// "Sign in with a passkey".
pub fn sign_in(login: Rc<Login>, on: Element) {
    if !login.take(Some(&on)) {
        return;
    }
    // One ceremony at a time.
    stop(&login);
    for id in ["sd-email-error", "sd-start-error"] {
        complain(&login.stage, id, "");
    }
    let t = use_t("pages");
    let label = on.query_selector("[data-label]").ok().flatten();
    let before = label.as_ref().and_then(|l| l.text_content()).unwrap_or_default();
    if let Some(label) = &label {
        label.set_text_content(Some(t.s("connecting", "Connecting…")));
    }
    spawn_local(async move {
        let failed = t.s("passkey-error", "Passkey sign-in was cancelled or failed.");
        let said: Result<(), String> = async {
            let options = ask("GET", "/api/auth/passkey/generate-authenticate-options", None, None)
                .await
                .map_err(|refused| refused.words(failed))?;
            let response = ceremony(&options, None).await.ok_or_else(|| failed.to_owned())?;
            verify(response).await.map_err(|refused| refused.words(failed))
        }
        .await;
        match said {
            Ok(()) => login.enter(),
            Err(message) => {
                if let Some(label) = &label {
                    label.set_text_content(Some(&before));
                }
                login.done();
                let id = if login.stage.has_attribute("data-email") { "sd-email-error" } else { "sd-start-error" };
                complain(&login.stage, id, &message);
                offer(login);
            }
        }
    });
}

async fn verify(response: Value) -> Result<(), Refused> {
    let said = post("/api/auth/passkey/verify-authentication", json!({ "response": response })).await?;
    if said["session"].is_object() { Ok(()) } else { Err(Refused { code: String::new(), message: None, lost: false }) }
}

fn set(object: &js_sys::Object, name: &str, value: &JsValue) {
    let _ = js_sys::Reflect::set(object, &name.into(), value);
}

fn bytes(text: &str) -> Option<js_sys::Uint8Array> {
    rules::from_base64url(text).map(|bytes| js_sys::Uint8Array::from(bytes.as_slice()))
}

fn text(buffer: &JsValue) -> Option<String> {
    if buffer.is_null() || buffer.is_undefined() {
        return None;
    }
    Some(rules::base64url(&js_sys::Uint8Array::new(buffer).to_vec()))
}

/// `navigator.credentials.get` on the server's options, and its answer as the server reads it
/// (`startAuthentication`, `@simplewebauthn/browser`). None when it was called off, refused or impossible.
async fn ceremony(options: &Value, waiting: Option<&web_sys::AbortSignal>) -> Option<Value> {
    let key: js_sys::Object = js_sys::JSON::parse(&options.to_string()).ok()?.dyn_into().ok()?;
    set(&key, "challenge", &bytes(options["challenge"].as_str()?)?.into());
    let allowed = js_sys::Array::new();
    for credential in options["allowCredentials"].as_array().into_iter().flatten() {
        let item: js_sys::Object = js_sys::JSON::parse(&credential.to_string()).ok()?.dyn_into().ok()?;
        set(&item, "id", &bytes(credential["id"].as_str()?)?.into());
        allowed.push(&item);
    }
    // In the field's list any passkey of this site may be picked.
    if waiting.is_some() {
        set(&key, "allowCredentials", &js_sys::Array::new());
    } else if allowed.length() > 0 {
        set(&key, "allowCredentials", &allowed);
    } else {
        set(&key, "allowCredentials", &JsValue::UNDEFINED);
    }
    let request = js_sys::Object::new();
    set(&request, "publicKey", &key);
    if let Some(signal) = waiting {
        set(&request, "mediation", &"conditional".into());
        set(&request, "signal", signal);
    }
    let credentials = field(&window().navigator(), "credentials");
    let get = field(&credentials, "get").dyn_into::<js_sys::Function>().ok()?;
    let promise: js_sys::Promise = get.call1(&credentials, &request).ok()?.dyn_into().ok()?;
    let got = JsFuture::from(promise).await.ok()?;
    let response = field(&got, "response");
    let id = field(&got, "id").as_string()?;
    let mut answer = json!({
        "id": id,
        "rawId": text(&field(&got, "rawId"))?,
        "type": field(&got, "type").as_string()?,
        "response": {
            "authenticatorData": text(&field(&response, "authenticatorData"))?,
            "clientDataJSON": text(&field(&response, "clientDataJSON"))?,
            "signature": text(&field(&response, "signature"))?,
        },
    });
    if let Some(handle) = text(&field(&response, "userHandle")) {
        answer["response"]["userHandle"] = handle.into();
    }
    if let Some(attachment) = field(&got, "authenticatorAttachment").as_string() {
        answer["authenticatorAttachment"] = attachment.into();
    }
    Some(answer)
}
