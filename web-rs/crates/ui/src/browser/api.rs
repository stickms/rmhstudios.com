//! Calls to the site's own API.

use std::pin::Pin;

use std::fmt;

use leptos::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, RequestInit, Response};

use crate::i18n::Locale;

/// As long as `api()` waits (`lib/http.ts`).
const TIMEOUT_MS: u32 = 15_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ApiError {
    /// The answer's status, or 0 when there was none.
    pub status: u16,
    /// What the server said, when it gave any words: in the reader's language where it is one of the site's sentences.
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
    read(&twice(path).await?)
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
    let mut body: Value = serde_json::from_str(&text).unwrap_or_default();
    if !answer.ok()
        && method != "GET"
        && let Some(words) = in_words(&body).await
    {
        body["error"] = words.into();
    }
    Ok(Raw { status: answer.status(), body })
}

/// The sentence of a refusal that carries one of the site's codes, in the language of the page (`useRefusalText`). None
/// when the server's own words are it: they are in English, and give a day in its own time.
async fn in_words(said: &Value) -> Option<String> {
    // The site's code is under `refusal` when `code` belongs to another layer (`refusalBeside`).
    let code = said["refusal"].as_str().or_else(|| said["code"].as_str())?;
    if !code.contains(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let lang = Locale::current().code;
    // A refusal names its numbers beside its code, or under `detail`.
    let given = |name: &str| [&said[name], &said["detail"][name]].into_iter().find(|value| !value.is_null());
    let until = given("endsAt").and_then(Value::as_str);
    if lang == "en" && until.is_none() {
        return None;
    }
    let asked = web_sys::UrlSearchParams::new().ok()?;
    for (name, value) in [("lang", lang), ("code", code), ("said", said["error"].as_str().unwrap_or_default())] {
        asked.append(name, value);
    }
    for name in ["count", "max", "limit", "remaining", "minutes", "days"] {
        match given(name) {
            Some(Value::String(value)) => asked.append(name, value),
            Some(Value::Number(value)) => asked.append(name, &value.to_string()),
            _ => {}
        }
    }
    if let Some(day) = until.and_then(|at| moment(at, lang)) {
        asked.append("endsAt", &day);
    }
    let path = [crate::REFUSAL, "?", &String::from(asked.to_string())].concat();
    // The reader waits for these words: not for long.
    let words = Box::pin(text("GET", &path, None, 3_000)).await.ok()?;
    (!words.is_empty()).then_some(words)
}

/// A moment as the reader writes it, where the reader is (`formatDateTime`).
pub(super) fn moment(at: &str, lang: &str) -> Option<String> {
    let at = js_sys::Date::new(&at.into());
    if at.get_time().is_nan() {
        return None;
    }
    let options = js_sys::Object::new();
    for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    Some(at.to_locale_string(lang, &options).into())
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
    twice(&path).await
}

/// A `GET`, asked again when nobody answered.
fn twice(path: &str) -> Asked<'_> {
    Box::pin(async move {
        match ask("GET", path, None, TIMEOUT_MS).await {
            Err(error) if error.status == 0 || error.status >= 500 => ask("GET", path, None, TIMEOUT_MS).await,
            answer => answer,
        }
    })
}

async fn call<T: DeserializeOwned>(
    method: &str,
    path: &str,
    body: Option<String>,
    timeout: u32,
) -> Result<T, ApiError> {
    read(&ask(method, path, body, timeout).await?)
}

fn read<T: DeserializeOwned>(text: &str) -> Result<T, ApiError> {
    // An endpoint with nothing to say answers 204, or an empty body.
    let text = if text.is_empty() { "null" } else { text };
    serde_json::from_str(text).map_err(|e| ApiError { status: 200, message: Some(e.to_string()) })
}

/// Behind a pointer: every kind of answer has its own `get`, and each had all of `text` in it.
type Asked<'a> = Pin<Box<dyn Future<Output = Result<String, ApiError>> + 'a>>;

fn ask<'a>(method: &'a str, path: &'a str, body: Option<String>, timeout: u32) -> Asked<'a> {
    Box::pin(text(method, path, body, timeout))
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
        let said: Value = serde_json::from_str(&text).unwrap_or_default();
        let words = if method == "GET" { None } else { in_words(&said).await };
        // The sign-in library says `message`.
        let own = || said["error"].as_str().or_else(|| said["message"].as_str()).map(str::to_owned);
        return Err(ApiError { status, message: words.or_else(own) });
    }
    Ok(text)
}
