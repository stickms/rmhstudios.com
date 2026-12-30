//! What only a browser can do. Each is nothing on the server, so that a component can call it from a handler or an
//! effect and still be drawn there.

use std::future::Future;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// A request that was refused (`status`) or got no answer (0), with the server's words when it gave any.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Failure {
    pub status: u16,
    pub message: Option<String>,
}

impl Failure {
    pub fn signed_out(&self) -> bool {
        matches!(self.status, 401 | 403)
    }
}

pub fn spawn(work: impl Future<Output = ()> + 'static) {
    #[cfg(feature = "hydrate")]
    leptos::task::spawn_local(work);
    #[cfg(not(feature = "hydrate"))]
    drop(work);
}

#[cfg(feature = "hydrate")]
fn failure(error: site_ui::browser::api::ApiError) -> Failure {
    Failure { status: error.status, message: error.message }
}

/// `GET`, as JSON.
pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, Failure> {
    #[cfg(feature = "hydrate")]
    return site_ui::browser::api::get(path).await.map_err(failure);
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = path;
        Err(Failure::default())
    }
}

/// `POST`, `PUT`, `PATCH` or `DELETE` with a JSON body.
pub async fn send<T: DeserializeOwned>(method: &str, path: &str, body: &impl Serialize) -> Result<T, Failure> {
    #[cfg(feature = "hydrate")]
    return site_ui::browser::api::send(method, path, body).await.map_err(failure);
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (method, path, body);
        Err(Failure::default())
    }
}

/// The same with nothing to say.
pub async fn act<T: DeserializeOwned>(method: &str, path: &str) -> Result<T, Failure> {
    #[cfg(feature = "hydrate")]
    return site_ui::browser::api::act(method, path).await.map_err(failure);
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (method, path);
        Err(Failure::default())
    }
}

/// `POST` waited for `ms`: an answer a model writes.
pub async fn post_within<T: DeserializeOwned>(path: &str, body: &impl Serialize, ms: u32) -> Result<T, Failure> {
    #[cfg(feature = "hydrate")]
    return site_ui::browser::api::post_within(path, body, ms).await.map_err(failure);
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (path, body, ms);
        Err(Failure::default())
    }
}

pub fn stored(key: &str) -> Option<String> {
    #[cfg(feature = "hydrate")]
    return web_sys::window()?.local_storage().ok()??.get_item(key).ok()?;
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = key;
        None
    }
}

/// Keeps `value` under `key`, or takes it away. Says whether the device took it.
pub fn store(key: &str, value: Option<&str>) -> bool {
    #[cfg(feature = "hydrate")]
    {
        let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()?) else { return false };
        match value {
            Some(value) => storage.set_item(key, value).is_ok(),
            None => storage.remove_item(key).is_ok(),
        }
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (key, value);
        false
    }
}

pub fn media(query: &str) -> bool {
    #[cfg(feature = "hydrate")]
    return web_sys::window().and_then(|w| w.match_media(query).ok()?).is_some_and(|m| m.matches());
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = query;
        false
    }
}

/// Calls `then` with whether `query` matches, now and at each change, for as long as the page is on.
pub fn watch_media(query: &str, then: impl Fn(bool) + 'static) {
    #[cfg(feature = "hydrate")]
    {
        let Some(list) = web_sys::window().and_then(|w| w.match_media(query).ok()?) else { return };
        then(list.matches());
        let changed = list.clone();
        let listener = site_ui::browser::dom::on(&list, "change", move |_| then(changed.matches()));
        std::mem::forget(listener);
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (query, then);
    }
}

/// Writes `path` (with its query) into the address bar, as a new entry or in place of this one.
pub fn set_url(path: &str, push: bool) {
    #[cfg(feature = "hydrate")]
    {
        let Some(history) = web_sys::window().and_then(|w| w.history().ok()) else { return };
        let empty = wasm_bindgen::JsValue::NULL;
        let _ = match push {
            true => history.push_state_with_url(&empty, "", Some(path)),
            false => history.replace_state_with_url(&empty, "", Some(path)),
        };
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (path, push);
    }
}

/// The path and query the address bar holds.
pub fn url() -> Option<(String, String)> {
    #[cfg(feature = "hydrate")]
    {
        let location = web_sys::window()?.location();
        let search = location.search().ok()?;
        Some((location.pathname().ok()?, search.trim_start_matches('?').to_owned()))
    }
    #[cfg(not(feature = "hydrate"))]
    None
}

/// Loads another page.
pub fn go(path: &str) {
    #[cfg(feature = "hydrate")]
    if let Some(window) = web_sys::window() {
        let _ = window.location().assign(path);
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = path;
    }
}

/// Runs `then` once, `ms` from now.
pub fn later(ms: u32, then: impl FnOnce() + 'static) {
    #[cfg(feature = "hydrate")]
    leptos::prelude::set_timeout(then, std::time::Duration::from_millis(ms.into()));
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (ms, then);
    }
}

/// Milliseconds since 1970 by the reader's clock in the browser, by the server's there.
pub fn now() -> f64 {
    #[cfg(feature = "hydrate")]
    return js_sys::Date::now();
    #[cfg(not(feature = "hydrate"))]
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or_default();
}

/// A word at the edge of the screen (the site's toast).
pub fn toast(message: impl Into<String>, failed: bool) {
    #[cfg(feature = "hydrate")]
    {
        use site_ui::islands::toast;
        let _ = if failed { toast::error(message) } else { toast::success(message) };
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (message.into(), failed);
    }
}

/// The site's confirm dialog. No on the server.
pub async fn confirm(title: String, description: Option<String>, confirm_label: Option<String>, danger: bool) -> bool {
    #[cfg(feature = "hydrate")]
    {
        use site_ui::islands::dialogs::{Confirm, confirm};
        return confirm(Confirm { title, description, confirm_label, danger, ..Confirm::default() }).await;
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (title, description, confirm_label, danger);
        false
    }
}

/// The site's one-field dialog: what they typed, or None.
pub async fn prompt(title: String, label: Option<String>, initial: String) -> Option<String> {
    #[cfg(feature = "hydrate")]
    {
        use site_ui::islands::dialogs::{Prompt, prompt};
        return prompt(Prompt { title, label, initial_value: initial, ..Prompt::default() }).await;
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (title, label, initial);
        None
    }
}

/// `text` in the clipboard. Says whether it went.
pub async fn copy(text: String) -> bool {
    #[cfg(feature = "hydrate")]
    {
        let Some(window) = web_sys::window() else { return false };
        let clipboard = js_sys::Reflect::get(&window.navigator(), &"clipboard".into()).ok();
        let Some(clipboard) = clipboard.filter(|c| !c.is_undefined()) else { return false };
        let write = js_sys::Reflect::get(&clipboard, &"writeText".into()).ok();
        use wasm_bindgen::JsCast;
        let Some(write) = write.and_then(|w| w.dyn_into::<js_sys::Function>().ok()) else { return false };
        let Ok(done) = write.call1(&clipboard, &text.into()) else { return false };
        wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(done)).await.is_ok()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = text;
        false
    }
}

/// A way to take one request back ([`post_abortable`]).
#[derive(Clone, Default)]
pub struct Cancel {
    #[cfg(feature = "hydrate")]
    controller: Option<web_sys::AbortController>,
}

impl Cancel {
    pub fn new() -> Self {
        Self {
            #[cfg(feature = "hydrate")]
            controller: web_sys::AbortController::new().ok(),
        }
    }

    pub fn abort(&self) {
        #[cfg(feature = "hydrate")]
        if let Some(controller) = &self.controller {
            controller.abort();
        }
    }
}

/// A refusal with its code, which names what kind it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refused {
    pub status: u16,
    pub code: Option<String>,
    pub message: Option<String>,
}

/// `POST` of an answer a model writes, waited for `ms` and taken back by `cancel`: the server stops its work when the
/// member leaves.
pub async fn post_abortable<T: DeserializeOwned>(
    path: &str,
    body: &impl Serialize,
    ms: u32,
    cancel: &Cancel,
) -> Result<T, Refused> {
    #[cfg(feature = "hydrate")]
    {
        let body = serde_json::to_string(body).map_err(|_| Refused::default())?;
        let timer = cancel.clone();
        later(ms, move || timer.abort());
        let signal = cancel.controller.as_ref().map(web_sys::AbortController::signal);
        let (status, text) = fetch_text("POST", path, Some(body), signal).await.ok_or_else(Refused::default)?;
        if (200..300).contains(&status) {
            return serde_json::from_str(&text).map_err(|_| Refused { status, ..Refused::default() });
        }
        let said: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let code = said["code"].as_str().map(str::to_owned);
        let own = said["error"].as_str().map(str::to_owned);
        let lang = site_ui::i18n::Locale::current().code;
        let mut message = own.clone();
        // The sentence of the code in the reader's language, as `useRefusalText` gives it.
        if lang != "en"
            && let Some(code) = &code
            && let Ok(asked) = web_sys::UrlSearchParams::new()
        {
            asked.append("lang", lang);
            asked.append("code", code);
            asked.append("said", own.as_deref().unwrap_or_default());
            let at = [site_ui::REFUSAL, "?", &String::from(asked.to_string())].concat();
            if let Some((200, words)) = fetch_text("GET", &at, None, None).await
                && !words.is_empty()
            {
                message = Some(words);
            }
        }
        Err(Refused { status, code, message })
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (path, body, ms, cancel);
        Err(Refused::default())
    }
}

#[cfg(feature = "hydrate")]
async fn fetch_text(
    method: &str,
    path: &str,
    body: Option<String>,
    signal: Option<web_sys::AbortSignal>,
) -> Option<(u16, String)> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let request = web_sys::RequestInit::new();
    request.set_method(method);
    request.set_signal(signal.as_ref());
    if let Some(body) = body {
        let headers = web_sys::Headers::new().ok()?;
        headers.set("content-type", "application/json").ok()?;
        request.set_headers(&headers);
        request.set_body(&body.into());
    }
    let answer = JsFuture::from(web_sys::window()?.fetch_with_str_and_init(path, &request)).await.ok()?;
    let answer: web_sys::Response = answer.unchecked_into();
    let text = JsFuture::from(answer.text().ok()?).await.ok()?.as_string()?;
    Some((answer.status(), text))
}
