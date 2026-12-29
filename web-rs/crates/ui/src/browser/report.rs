//! Uncaught errors, unhandled rejections and panics, sent to `/api/client-error` (`lib/client-errors.ts`).

use std::cell::{Cell, RefCell};

use js_sys::{JsString, Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};

use super::{api, field};
use crate::calc::report::{Limit, scrub_path};

thread_local! {
    static LIMIT: RefCell<Limit> = RefCell::default();
    static PANICKED: Cell<bool> = const { Cell::new(false) };
    static RECENT: RefCell<Vec<String>> = RefCell::default();
}

pub fn install() {
    // A panic says where it was, and is reported so: the trap that follows says only `unreachable`.
    std::panic::set_hook(Box::new(|info| {
        let said = info.to_string();
        leptos::logging::error!("{said}");
        report(&JsValue::UNDEFINED, &said, "panic");
        PANICKED.set(true);
    }));
    // The listeners last as long as the page.
    let _ = window_event_listener_untyped("error", |event| {
        let message = field(&event, "message").as_string().unwrap_or_default();
        if !(PANICKED.get() && message.contains("unreachable")) {
            report(&field(&event, "error"), &message, "window.onerror");
        }
    });
    let _ = window_event_listener_untyped("unhandledrejection", |event| {
        report(&field(&event, "reason"), "", "unhandledrejection");
    });
}

/// This tab's last few messages, oldest first, which the feedback form offers to send.
pub fn recent() -> Vec<String> {
    RECENT.with_borrow(Clone::clone)
}

/// `thrown` is what was thrown, and `said` the words to use when it was nothing.
fn report(thrown: &JsValue, said: &str, source: &str) {
    let error = thrown.dyn_ref::<js_sys::Error>().cloned().unwrap_or_else(|| {
        let nothing = thrown.is_undefined() || thrown.is_null();
        let words = thrown.as_string().or_else(|| (nothing && !said.is_empty()).then(|| said.to_owned()));
        js_sys::Error::new(words.as_deref().unwrap_or("Unknown client error"))
    });
    let mut message = String::from(error.message());
    if message.is_empty() {
        message = "Unknown client error".to_owned();
    }
    let message = clip(&JsString::from(message), 500);
    RECENT.with_borrow_mut(|recent| {
        recent.push(String::from(&clip(&message, 200)));
        if recent.len() > 3 {
            recent.remove(0);
        }
    });
    let allowed = LIMIT.with(|limit| {
        limit.try_borrow_mut().is_ok_and(|mut l| l.allows(&String::from(&message), source, js_sys::Date::now()))
    });
    if !allowed {
        return;
    }
    let body = Object::new();
    let set = |key: &str, value: &JsValue| {
        let _ = Reflect::set(&body, &key.into(), value);
    };
    set("message", &message);
    if let Some(stack) = field(&error, "stack").as_string().filter(|s| !s.is_empty()) {
        set("stack", &clip(&stack.into(), 4000));
    }
    set("source", &source.into());
    // No query string or fragment, and no credential path segment: a reset token or invite code must not be logged.
    let location = window().location();
    let url = [location.origin().unwrap_or_default(), scrub_path(&location.pathname().unwrap_or_default())].concat();
    set("url", &clip(&url.into(), 500));
    set("userAgent", &clip(&window().navigator().user_agent().unwrap_or_default().into(), 300));
    set("ts", &js_sys::Date::new_0().to_iso_string());
    api::beacon("/api/client-error", &body);
}

/// The server counts as script does, in UTF-16.
fn clip(text: &JsString, most: u32) -> JsString {
    text.slice(0, most)
}
