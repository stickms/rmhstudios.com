//! A post looked up through the site's API, and its files fetched with progress, retries and a way to stop
//! (`use-social-posts.ts`, `lib/toolbox/convert/download.ts`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Array, Uint8Array};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::File;

use super::super::kit::{call, construct, get, global};
use crate::browser::api;
use crate::calc::tool::downloader::{self as rules, Post};

/// Stops whatever fetch holds it.
#[derive(Default)]
pub struct Stop {
    stopped: Cell<bool>,
    attempt: RefCell<Option<JsValue>>,
}

impl Stop {
    pub fn stop(&self) {
        self.stopped.set(true);
        if let Some(attempt) = self.attempt.borrow().as_ref() {
            let _ = call(attempt, "abort", &[]);
        }
    }

    pub fn stopped(&self) -> bool {
        self.stopped.get()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    /// The connection failed every time.
    Connection,
    /// The address is no longer good: the post was opened over an hour ago.
    Gone,
    Stopped,
}

async fn resolved(value: Option<JsValue>) -> Option<JsValue> {
    let promise: js_sys::Promise = value?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

async fn pause(ms: u64) {
    let promise = js_sys::Promise::new(&mut |done, _| {
        set_timeout(move || drop(done.call0(&JsValue::NULL)), std::time::Duration::from_millis(ms));
    });
    let _ = JsFuture::from(promise).await;
}

const STALL_MS: u64 = 30_000;
const RETRIES: [u64; 2] = [800, 3000];

/// Aborts `attempt` if nothing has arrived by the time it goes off.
fn stall(attempt: &JsValue) -> Option<TimeoutHandle> {
    let attempt = attempt.clone();
    set_timeout_with_handle(
        move || drop(call(&attempt, "abort", &[])),
        std::time::Duration::from_millis(STALL_MS),
    )
    .ok()
}

/// One try: the file in pieces.
async fn attempt(url: &str, again: bool, stop: &Stop, progress: &dyn Fn(f64, f64)) -> Result<Array, Lost> {
    let lost = Lost::Connection;
    let controller = global("AbortController").and_then(|c| construct(&c, &[])).ok_or(lost)?;
    *stop.attempt.borrow_mut() = Some(controller.clone());
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"signal".into(), &get(&controller, "signal"));
    // A further try skips the browser's cache, in case what it kept is the problem.
    let cache = if again { "reload" } else { "default" };
    let _ = js_sys::Reflect::set(&options, &"cache".into(), &cache.into());
    let mut timer = stall(&controller);
    let clear = |timer: &mut Option<TimeoutHandle>| {
        if let Some(timer) = timer.take() {
            timer.clear();
        }
    };
    let read = async {
        let window: JsValue = window().into();
        let answer = resolved(call(&window, "fetch", &[url.into(), options.into()])).await.ok_or(lost)?;
        let status = get(&answer, "status").as_f64().unwrap_or_default();
        if status == 404.0 || status == 410.0 {
            return Err(Lost::Gone);
        }
        if get(&answer, "ok").as_bool() != Some(true) {
            return Err(lost);
        }
        let headers = get(&answer, "headers");
        let header = |name: &str| call(&headers, "get", &[name.into()]).and_then(|v| v.as_string());
        // The length of a compressed answer counts compressed bytes, and the reader counts the unpacked ones.
        let total = match header("content-encoding") {
            Some(_) => 0.0,
            None => header("content-length").and_then(|n| n.parse().ok()).unwrap_or(0.0),
        };
        let reader = call(&get(&answer, "body"), "getReader", &[]).ok_or(lost)?;
        let chunks = Array::new();
        let mut loaded = 0.0;
        loop {
            let next = resolved(call(&reader, "read", &[])).await.ok_or(lost)?;
            if get(&next, "done").as_bool() == Some(true) {
                return Ok(chunks);
            }
            clear(&mut timer);
            timer = stall(&controller);
            let value: Uint8Array = get(&next, "value").dyn_into().map_err(|_| lost)?;
            loaded += f64::from(value.length());
            chunks.push(&value);
            progress(loaded, total);
        }
    }
    .await;
    clear(&mut timer);
    stop.attempt.borrow_mut().take();
    read
}

/// The first bytes of a file in pieces: enough to say what it is.
fn head(chunks: &Array) -> Vec<u8> {
    let mut head = Vec::new();
    for chunk in chunks.iter() {
        let chunk: Uint8Array = chunk.unchecked_into();
        head.extend(chunk.subarray(0, chunk.length().min(16)).to_vec());
        if head.len() >= 16 {
            break;
        }
    }
    head
}

/// The file at one of this site's signed media addresses, named by what its bytes are.
pub async fn media(
    url: &str,
    stem: &str,
    sound: bool,
    stop: &Stop,
    progress: &dyn Fn(f64, f64),
) -> Result<File, Lost> {
    let mut at = 0;
    let chunks = loop {
        if stop.stopped() {
            return Err(Lost::Stopped);
        }
        match attempt(url, at > 0, stop, progress).await {
            Ok(chunks) => break chunks,
            Err(_) if stop.stopped() => return Err(Lost::Stopped),
            Err(Lost::Connection) => {
                let Some(delay) = RETRIES.get(at) else { return Err(Lost::Connection) };
                pause(*delay).await;
                at += 1;
            }
            Err(lost) => return Err(lost),
        }
    };
    let (ext, mime) = rules::media_type(&head(&chunks), sound);
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"type".into(), &mime.into());
    global("File")
        .and_then(|ctor| construct(&ctor, &[chunks.into(), format!("{stem}.{ext}").into(), options.into()]))
        .and_then(|file| file.dyn_into().ok())
        .ok_or(Lost::Connection)
}

async fn post(path: &str, body: serde_json::Value) -> Result<serde_json::Value, String> {
    let body = JsValue::from_str(&body.to_string());
    let answer = api::raw("POST", path, Some(body), &[("content-type", "application/json")], Some(30_000)).await;
    let answer = answer.map_err(|_| "connection".to_owned())?;
    if answer.ok() {
        return Ok(answer.body);
    }
    Err(match answer.status {
        429 => "busy".to_owned(),
        _ => answer.body["reason"].as_str().unwrap_or("refused").to_owned(),
    })
}

/// What a public post holds. The error is why not (`LookupFailure`).
pub async fn lookup(url: &str) -> Result<Post, String> {
    let body = post("/api/toolbox/social", serde_json::json!({ "url": url })).await?;
    serde_json::from_value(body).map_err(|_| "refused".to_owned())
}

/// This site's addresses for Instagram files the visitor's own browser found: only the addresses are sent.
pub async fn sign(urls: &[String]) -> Result<Vec<String>, String> {
    let body = post("/api/toolbox/social/files", serde_json::json!({ "urls": urls })).await?;
    serde_json::from_value(body["urls"].clone()).map_err(|_| "refused".to_owned())
}

pub type Token = Rc<Stop>;
