//! The account's copy of the saves: `engine::saves` over `/api/game-saves/balatro`, as `jsonTransport`
//! (`lib/game-saves/cloud-save.ts`) speaks it.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

use super::js::{self, call, get, object};
use crate::engine::saves::{self, CLOUD_ENDPOINT, SaveFile, Upload, Uploads};

/// How long a read may take before the game stops waiting for it.
const READ_TIMEOUT_MS: f64 = 8_000.0;
/// What a browser lets a request carry past the page's end.
const KEEPALIVE_MOST: usize = 60_000;

/// The save directory as it is now. None when it cannot be read whole: nothing is uploaded then.
pub type Reader = Rc<dyn Fn() -> Option<Vec<SaveFile>>>;

#[derive(Clone)]
pub struct CloudSaves(Rc<Inner>);

struct Inner {
    uploads: RefCell<Uploads>,
    timer: RefCell<Option<JsValue>>,
    too_large: Box<dyn Fn()>,
}

fn post(body: &str) -> Result<JsValue, JsValue> {
    let headers = object(&[("Content-Type", "application/json".into())]);
    // A larger body is refused outright with `keepalive`.
    let keep = body.len() < KEEPALIVE_MOST;
    let options =
        object(&[("method", "POST".into()), ("headers", headers), ("keepalive", keep.into()), ("body", body.into())]);
    call(&js::window(), "fetch", &[&CLOUD_ENDPOINT.into(), &options])
}

async fn write(body: String) -> bool {
    let Ok(asked) = post(&body) else { return false };
    js::wait(asked).await.is_ok_and(|answer| get(&answer, "ok").is_truthy())
}

fn beacon(body: &str) -> bool {
    let kind = object(&[("type", "application/json".into())]);
    let parts = js_sys::Array::of1(&body.into());
    let Ok(blob) = js::make("Blob", &[&parts, &kind]) else { return false };
    let navigator = js::path(&["navigator"]);
    call(&navigator, "sendBeacon", &[&CLOUD_ENDPOINT.into(), &blob]).is_ok_and(|taken| taken.is_truthy())
}

fn envelope(snapshot: &str) -> String {
    ["{\"saveData\":", snapshot, "}"].concat()
}

async fn answer() -> Result<String, JsValue> {
    let ctrl = js::make("AbortController", &[])?;
    let stop = ctrl.clone();
    let timer = js::after(READ_TIMEOUT_MS, move || drop(call(&stop, "abort", &[])));
    let read = async {
        let options = object(&[("signal", get(&ctrl, "signal"))]);
        let res = js::wait(call(&js::window(), "fetch", &[&CLOUD_ENDPOINT.into(), &options])?).await?;
        if !get(&res, "ok").is_truthy() {
            return Err(JsValue::NULL);
        }
        Ok(js::wait(call(&res, "text", &[])?).await?.as_string().unwrap_or_default())
    }
    .await;
    js::clear(&timer);
    read
}

impl CloudSaves {
    pub fn new(too_large: impl Fn() + 'static) -> Self {
        Self(Rc::new(Inner { uploads: RefCell::default(), timer: RefCell::default(), too_large: Box::new(too_large) }))
    }

    /// The account's snapshot, or None (none, signed out, offline).
    pub async fn read(&self) -> Option<Vec<SaveFile>> {
        saves::parse_answer(&answer().await.ok()?)
    }

    fn body(&self, read: &Reader) -> Option<String> {
        let files = read()?;
        let upload = self.0.uploads.borrow_mut().body(&files);
        match upload {
            Upload::Send(json) => Some(json),
            Upload::TooLarge { report } => {
                if report {
                    (self.0.too_large)();
                }
                None
            }
            Upload::Nothing => None,
        }
    }

    /// Queues an upload of the directory, throttled.
    pub fn schedule(&self, read: Reader) {
        if self.0.timer.borrow().is_some() {
            return;
        }
        let wait = self.0.uploads.borrow().wait(js::now());
        let cloud = self.clone();
        let timer = js::after(wait, move || {
            cloud.0.timer.replace(None);
            let Some(json) = cloud.body(&read) else { return };
            cloud.0.uploads.borrow_mut().last_sent = js::now();
            spawn_local(async move {
                if write(envelope(&json)).await {
                    cloud.0.uploads.borrow_mut().sent(json);
                }
            });
        });
        self.0.timer.replace(Some(timer));
    }

    /// Uploads now if anything changed (tab hidden, leaving).
    pub fn flush(&self, read: &Reader) {
        if let Some(timer) = self.0.timer.take() {
            js::clear(&timer);
        }
        let Some(json) = self.body(read) else { return };
        self.0.uploads.borrow_mut().last_sent = js::now();
        let body = envelope(&json);
        if beacon(&body) {
            self.0.uploads.borrow_mut().sent(json);
            return;
        }
        let Ok(asked) = post(&body) else { return };
        let cloud = self.clone();
        spawn_local(async move {
            // Marked as sent only once the site says so.
            if js::wait(asked).await.is_ok_and(|answer| get(&answer, "ok").is_truthy()) {
                cloud.0.uploads.borrow_mut().sent(json);
            }
        });
    }
}
