//! Requests to the site's own API.

use serde::Serialize;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, Headers, RequestInit, Response};

use super::dom::window;
use crate::cx::Answer;

/// As long as the site's `api()` waits (`lib/http.ts`).
const TIMEOUT_MS: u32 = 15_000;

pub async fn ask(method: &str, path: &str, body: Option<String>) -> Answer {
    let first = once(method, path, body.as_deref()).await;
    // Reading twice harms nothing.
    let failed = method == "GET" && (first.status == 0 || first.status >= 500);
    if failed { once(method, path, None).await } else { first }
}

async fn once(method: &str, path: &str, body: Option<&str>) -> Answer {
    call(method, path, body).await.unwrap_or(Answer { status: 0, text: String::new() })
}

async fn call(method: &str, path: &str, body: Option<&str>) -> Result<Answer, JsValue> {
    let request = RequestInit::new();
    request.set_method(method);
    request.set_signal(Some(&AbortSignal::timeout_with_u32(TIMEOUT_MS)));
    if let Some(body) = body {
        let headers = Headers::new()?;
        headers.set("content-type", "application/json")?;
        request.set_headers(&headers);
        request.set_body(&body.into());
        // A save that is under way as the page is left still arrives. More than 64 KB may not be sent so.
        js_sys::Reflect::set(&request, &"keepalive".into(), &(body.len() < 60_000).into())?;
    }
    let answer: Response = JsFuture::from(window().fetch_with_str_and_init(path, &request)).await?.unchecked_into();
    let text = JsFuture::from(answer.text()?).await?.as_string().unwrap_or_default();
    Ok(Answer { status: answer.status(), text })
}

/// An answer that never came.
pub fn nobody() -> Answer {
    Answer { status: 0, text: String::new() }
}

/// A form with its files. No time limit: a large file takes as long as it takes.
pub async fn submit(method: &str, path: &str, data: &web_sys::FormData) -> Answer {
    let send = async {
        let request = RequestInit::new();
        request.set_method(method);
        request.set_body(data);
        let answer: Response = JsFuture::from(window().fetch_with_str_and_init(path, &request)).await?.unchecked_into();
        let text = JsFuture::from(answer.text()?).await?.as_string().unwrap_or_default();
        Ok::<_, JsValue>(Answer { status: answer.status(), text })
    };
    send.await.unwrap_or_else(|_| nobody())
}

/// Sends a report that outlives the page. Nothing is heard back.
pub fn beacon(path: &str, body: &impl Serialize) {
    let json = web_sys::BlobPropertyBag::new();
    json.set_type("application/json");
    let Some(text) = crate::json::write(body) else { return };
    let text = js_sys::Array::of1(&text.into());
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&text, &json) else { return };
    let _ = window().navigator().send_beacon_with_opt_blob(path, Some(&blob));
}

/// One try, with no time limit, for [`crate::Cx::send_once`].
pub async fn once_only(method: &str, path: &str, body: Option<String>, headers: &[(&str, String)]) -> Answer {
    let request = RequestInit::new();
    request.set_method(method);
    let sent: Result<Answer, JsValue> = async {
        let all = Headers::new()?;
        if let Some(body) = &body {
            all.set("content-type", "application/json")?;
            request.set_body(&body.as_str().into());
            js_sys::Reflect::set(&request, &"keepalive".into(), &(body.len() < 60_000).into())?;
        }
        for (name, value) in headers {
            all.set(name, value)?;
        }
        request.set_headers(&all);
        let answer: Response = JsFuture::from(window().fetch_with_str_and_init(path, &request)).await?.unchecked_into();
        let text = JsFuture::from(answer.text()?).await?.as_string().unwrap_or_default();
        Ok(Answer { status: answer.status(), text })
    }
    .await;
    sent.unwrap_or(Answer { status: 0, text: String::new() })
}
