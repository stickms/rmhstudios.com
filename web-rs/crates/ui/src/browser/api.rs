//! Calls to the site's own API.

use std::fmt;

use leptos::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, RequestInit, Response};

/// As long as `api()` waits (`lib/http.ts`).
const TIMEOUT_MS: u32 = 15_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    /// The answer's status, or 0 when there was none.
    pub status: u16,
    /// The server's own words, when it gave any.
    pub message: Option<String>,
}

impl ApiError {
    pub fn signed_out(&self) -> bool {
        matches!(self.status, 401 | 403)
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.status, self.message.as_deref().unwrap_or("no message"))
    }
}

/// Sends a report that outlives the page. Nothing is heard back.
pub fn beacon(path: &str, body: &js_sys::Object) {
    let Ok(text) = js_sys::JSON::stringify(body) else { return };
    let json = web_sys::BlobPropertyBag::new();
    json.set_type("application/json");
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&js_sys::Array::of1(&text), &json) else { return };
    let _ = window().navigator().send_beacon_with_opt_blob(path, Some(&blob));
}

/// `GET`, asked once more if the first try got no answer or a server error.
pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, ApiError> {
    match call("GET", path, None, TIMEOUT_MS).await {
        Err(error) if error.status == 0 || error.status >= 500 => call("GET", path, None, TIMEOUT_MS).await,
        answer => answer,
    }
}

/// `POST`, `PUT`, `PATCH` or `DELETE` with a JSON body, asked once.
pub async fn send<T: DeserializeOwned>(method: &str, path: &str, body: &impl Serialize) -> Result<T, ApiError> {
    let body = serde_json::to_string(body).map_err(|e| ApiError { status: 0, message: Some(e.to_string()) })?;
    call(method, path, Some(body), TIMEOUT_MS).await
}

/// `PUT` or `DELETE` with nothing to say.
pub async fn act<T: DeserializeOwned>(method: &str, path: &str) -> Result<T, ApiError> {
    call(method, path, None, TIMEOUT_MS).await
}

/// `POST` with a JSON body, waited for `ms`: an answer a model writes.
pub async fn post_within<T: DeserializeOwned>(path: &str, body: &impl Serialize, ms: u32) -> Result<T, ApiError> {
    let body = serde_json::to_string(body).map_err(|e| ApiError { status: 0, message: Some(e.to_string()) })?;
    call("POST", path, Some(body), ms).await
}

/// An answer whatever its status, for a caller that reads it itself.
pub struct Raw {
    pub status: u16,
    /// `null` when there was none or it is not JSON.
    pub body: serde_json::Value,
}

impl Raw {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// One request with any body and headers, asked once. With no `timeout` it is waited for as long as it takes.
pub async fn raw(
    method: &str,
    path: &str,
    body: Option<JsValue>,
    headers: &[(&str, &str)],
    timeout: Option<u32>,
) -> Result<Raw, ApiError> {
    let lost = |error: JsValue| ApiError { status: 0, message: Some(format!("{error:?}")) };
    let request = RequestInit::new();
    request.set_method(method);
    if let Some(ms) = timeout {
        request.set_signal(Some(&AbortSignal::timeout_with_u32(ms)));
    }
    if !headers.is_empty() {
        let sent = web_sys::Headers::new().map_err(lost)?;
        for (name, value) in headers {
            sent.set(name, value).map_err(lost)?;
        }
        request.set_headers(&sent);
    }
    if let Some(body) = body {
        request.set_body(&body);
    }
    let answer = JsFuture::from(window().fetch_with_str_and_init(path, &request)).await.map_err(lost)?;
    let answer: Response = answer.unchecked_into();
    let text = JsFuture::from(answer.text().map_err(lost)?).await.map_err(lost)?.as_string().unwrap_or_default();
    Ok(Raw { status: answer.status(), body: serde_json::from_str(&text).unwrap_or_default() })
}

/// A part of a page (`pages::PARTS`) as the server draws it, in the language of this page's address. Asked once more if
/// the first try got no answer.
pub async fn part(path: &str) -> Result<String, ApiError> {
    let at = window().location().pathname().unwrap_or_default();
    let code = at.split('/').nth(1).filter(|code| crate::i18n::URL_LOCALES.contains(code));
    let path = match code {
        Some(code) => [path, if path.contains('?') { "&lang=" } else { "?lang=" }, code].concat(),
        None => path.to_owned(),
    };
    match text("GET", &path, None, TIMEOUT_MS).await {
        Err(error) if error.status == 0 || error.status >= 500 => text("GET", &path, None, TIMEOUT_MS).await,
        answer => answer,
    }
}

async fn call<T: DeserializeOwned>(
    method: &str,
    path: &str,
    body: Option<String>,
    timeout: u32,
) -> Result<T, ApiError> {
    let text = text(method, path, body, timeout).await?;
    // An endpoint with nothing to say answers 204, or an empty body.
    let text = if text.is_empty() { "null" } else { &text };
    serde_json::from_str(text).map_err(|e| ApiError { status: 200, message: Some(e.to_string()) })
}

async fn text(method: &str, path: &str, body: Option<String>, timeout: u32) -> Result<String, ApiError> {
    let lost = |error: JsValue| ApiError { status: 0, message: Some(format!("{error:?}")) };
    let request = RequestInit::new();
    request.set_method(method);
    request.set_signal(Some(&AbortSignal::timeout_with_u32(timeout)));
    if let Some(body) = body {
        let headers = web_sys::Headers::new().map_err(lost)?;
        headers.set("content-type", "application/json").map_err(lost)?;
        request.set_headers(&headers);
        request.set_body(&body.into());
    }
    let answer = JsFuture::from(window().fetch_with_str_and_init(path, &request)).await.map_err(lost)?;
    let answer: Response = answer.unchecked_into();
    let text = JsFuture::from(answer.text().map_err(lost)?).await.map_err(lost)?.as_string().unwrap_or_default();
    let status = answer.status();
    if !answer.ok() {
        let said = serde_json::from_str::<serde_json::Value>(&text).ok();
        let message = said.as_ref().and_then(|v| v.get("error")?.as_str()).map(str::to_owned);
        return Err(ApiError { status, message });
    }
    Ok(text)
}
