//! The comforts around the queue: the soft sounds (`chime.ts`), saving, the notification, the screen kept awake, and
//! the report of a failure nobody can explain.

use js_sys::{Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlElement;

use super::super::kit::{call, construct, get, global, object};
use super::{resolved, run};
use crate::browser::api;
use crate::browser::dom::set_attr;
use crate::calc::tool::pictures::formats::extension_of;

thread_local! {
    static AUDIO: std::cell::OnceCell<Option<JsValue>> = const { std::cell::OnceCell::new() };
}

/// Sine tones with a quiet octave, a slow attack, a long decay and a low-pass: done rises, a failure falls.
pub fn chime(failed: bool) {
    let Some(ctx) = AUDIO.with(|a| a.get_or_init(|| construct(&global("AudioContext")?, &[])).clone()) else { return };
    let notes: &[(f64, f64, f64, f64)] = if failed {
        &[(392.0, 0.0, 0.05, 0.9), (311.13, 0.16, 0.045, 1.2)]
    } else {
        &[(523.25, 0.0, 0.06, 1.1), (659.25, 0.12, 0.055, 1.1), (783.99, 0.24, 0.05, 1.4)]
    };
    let resumed = call(&ctx, "resume", &[]);
    leptos::task::spawn_local(async move {
        if resolved(resumed).await.is_none() {
            return;
        }
        let Some(out) = call(&ctx, "createBiquadFilter", &[]) else { return };
        set(&out, "type", "lowpass".into());
        set(&get(&out, "frequency"), "value", 2400.into());
        set(&get(&out, "Q"), "value", 0.5.into());
        let _ = call(&out, "connect", &[get(&ctx, "destination")]);
        let now = get(&ctx, "currentTime").as_f64().unwrap_or_default() + 0.02;
        for &(freq, at, peak, decay) in notes {
            let start = now + at;
            for (mult, level) in [(1.0, 1.0), (2.0, 0.18)] {
                let (Some(osc), Some(gain)) = (call(&ctx, "createOscillator", &[]), call(&ctx, "createGain", &[]))
                else {
                    return;
                };
                set(&osc, "type", "sine".into());
                set(&get(&osc, "frequency"), "value", (freq * mult).into());
                let volume = get(&gain, "gain");
                let _ = call(&volume, "setValueAtTime", &[0.0001.into(), start.into()]);
                let ramp = "exponentialRampToValueAtTime";
                let _ = call(&volume, ramp, &[(peak * level).into(), (start + 0.025).into()]);
                let _ = call(&volume, ramp, &[0.0001.into(), (start + decay).into()]);
                let _ = call(&osc, "connect", std::slice::from_ref(&gain));
                let _ = call(&gain, "connect", std::slice::from_ref(&out));
                let _ = call(&osc, "start", &[start.into()]);
                let _ = call(&osc, "stop", &[(start + decay + 0.05).into()]);
            }
        }
    });
}

fn set(target: &JsValue, name: &str, value: JsValue) {
    let _ = Reflect::set(target, &name.into(), &value);
}

/// Saves a result through a download link.
pub fn save(url: &str, name: &str) {
    let link = document().create_element("a").ok().and_then(|a| a.dyn_into::<HtmlElement>().ok());
    if let (Some(link), Some(body)) = (link, document().body()) {
        set_attr(&link, "href", Some(url));
        set_attr(&link, "download", Some(name));
        set_attr(&link, "rel", Some("noopener"));
        if body.append_child(&link).is_ok() {
            link.click();
            link.remove();
        }
    }
}

pub fn notify(title: &str, body: &str) {
    let Some(kind) = global("Notification") else { return };
    if get(&kind, "permission").as_string().as_deref() == Some("granted") {
        // Some browsers only notify from a service worker, and throw here.
        let _ = construct(&kind, &[title.into(), object(&[("body", body), ("tag", "rmh-filetools")])]);
    }
}

/// Asks to notify, if that is still open to ask.
pub async fn may_notify() -> bool {
    let Some(kind) = global("Notification") else { return false };
    let mut permission = get(&kind, "permission").as_string().unwrap_or_default();
    if permission == "default" {
        let asked = resolved(call(&kind, "requestPermission", &[])).await;
        permission = asked.and_then(|p| p.as_string()).unwrap_or_default();
    }
    permission == "granted"
}

/// Keeps the screen on while the queue runs, where the browser can.
pub async fn keep_awake() -> Option<JsValue> {
    let lock = get(&window().navigator(), "wakeLock");
    resolved(call(&lock, "request", &["screen".into()])).await
}

pub fn release(lock: Option<JsValue>) {
    if let Some(lock) = lock {
        let _ = call(&lock, "release", &[]);
    }
}

fn send(message: &str) {
    let body = Object::new();
    let location = window().location();
    let url = [location.origin().unwrap_or_default(), location.pathname().unwrap_or_default()].concat();
    for (key, value) in [("message", message), ("source", "toolbox:file-tools"), ("url", &url)] {
        set(&body, key, value.into());
    }
    set(&body, "userAgent", window().navigator().user_agent().unwrap_or_default().into());
    set(&body, "ts", js_sys::Date::new_0().to_iso_string().into());
    api::beacon("/api/client-error", &body);
}

/// A failure with no known cause is a bug to mend. The report names the formats and nothing else: never the file's
/// name, contents or the converter's log, because the tool promises that files stay on the device.
pub(super) fn report(failure: &run::Failed, spec: &run::Spec) {
    match failure.reason.as_str() {
        "unknown" => {
            let kind = if spec.sources.is_empty() { spec.kind.name() } else { "combine" };
            let ext: String = extension_of(&spec.file.name()).chars().take(8).collect();
            send(&format!("File tool failed: {kind} .{ext} to {}", spec.target));
        }
        // The browser's own words about the converter, which has not been given the file yet.
        "start-failed" => {
            send(&format!("Converter did not start: {}", failure.detail.chars().take(300).collect::<String>()))
        }
        _ => {}
    }
}
