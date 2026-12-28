//! Registers the service worker, and the page's half of its offline outbox: a replay of queued writes on load and when
//! the connection comes back, for browsers with no Background Sync (`lib/sw-register.ts`, `lib/offline/outbox.ts`).

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{RegistrationOptions, ServiceWorkerRegistration};

use super::field;

pub fn attach() {
    if field(&window().navigator(), "serviceWorker").is_undefined() {
        return;
    }
    // Not inside a Discord Activity, whose rules do not allow it.
    let search = window().location().search().unwrap_or_default();
    if search.contains("frame_id=") && search.contains("instance_id=") {
        return;
    }
    // After the load, so it never competes with the first paint.
    if document().ready_state() == "complete" {
        register();
    } else {
        let _ = window_event_listener_untyped("load", |_| register());
    }
}

fn register() {
    let scope = RegistrationOptions::new();
    scope.set_scope("/");
    let registered = window().navigator().service_worker().register_with_options("/sw.js", &scope);
    leptos::task::spawn_local(async move {
        if let Err(error) = JsFuture::from(registered).await {
            leptos::logging::error!("[sw] registration failed: {error:?}");
            return;
        }
        tell(&["RMH_OUTBOX_STATUS", "RMH_OUTBOX_REPLAY"]).await;
        let _ = window_event_listener_untyped("online", |_| {
            leptos::task::spawn_local(tell(&["RMH_OUTBOX_REPLAY"]));
        });
    });
}

/// Says each of `types` to the worker that is running.
async fn tell(types: &'static [&'static str]) {
    let Ok(ready) = window().navigator().service_worker().ready() else { return };
    let Ok(registration) = JsFuture::from(ready).await else { return };
    let Some(worker) = registration.unchecked_into::<ServiceWorkerRegistration>().active() else { return };
    for kind in types {
        let message = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&message, &"type".into(), &(*kind).into());
        let _ = worker.post_message(&message);
    }
}
