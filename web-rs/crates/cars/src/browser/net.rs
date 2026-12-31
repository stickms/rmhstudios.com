//! Calls to `/api/rideshare/**`, and the toasts that say how they went.

use serde::de::DeserializeOwned;
use serde_json::Value;
use site_ui::browser::api;
use site_ui::islands::toast;

/// A read, asked once (`retries: 0`). The error is the status, 0 for no answer, and what was said.
pub async fn read<T: DeserializeOwned>(path: &str) -> Result<T, (u16, Value)> {
    let answer = api::raw("GET", path, None, &[], Some(15_000)).await.map_err(|_| (0, Value::Null))?;
    if !answer.ok() {
        return Err((answer.status, answer.body));
    }
    let status = answer.status;
    serde_json::from_value(answer.body).map_err(|_| (status, Value::Null))
}

/// A write. The error is the status and the refusal in the reader's language, where there is one.
pub async fn write(method: &str, path: &str, body: Value) -> Result<(), (u16, Option<String>)> {
    match api::send::<Value>(method, path, &body).await {
        Ok(_) => Ok(()),
        // With no answer the message is the browser's own, which is not for the reader.
        Err(error) => Err((error.status, error.message.filter(|_| error.status > 0))),
    }
}

/// `toast.error(refusalText.maybe(e) || fallback)`.
pub fn refused(said: Option<String>, fallback: &'static str) {
    toast::error(said.unwrap_or_else(|| fallback.to_owned()));
}

pub fn encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

pub fn run(work: impl Future<Output = ()> + 'static) {
    leptos::task::spawn_local(work);
}
