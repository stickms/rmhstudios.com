//! What islands share in the browser. Timers and window listeners are Leptos' own (`set_interval_with_handle`,
//! `window_event_listener`).

pub mod api;
pub mod inbox;

use std::cell::OnceCell;
use std::time::Duration;

use leptos::prelude::*;
use web_sys::VisibilityState;

use crate::i18n::{Catalog, Locale};

/// Reads the page's language before any island asks for it.
pub fn start() {
    console_error();
    page_locale();
    leptos::mount::hydrate_islands();
}

/// A panic says where it was, in the console, instead of `unreachable executed`.
fn console_error() {
    std::panic::set_hook(Box::new(|info| leptos::logging::error!("{info}")));
}

/// The language the page was drawn in, with the translations its islands use (`#rmh-words`, written by the server).
pub fn page_locale() -> Locale {
    thread_local!(static LOCALE: OnceCell<Locale> = const { OnceCell::new() });
    LOCALE.with(|locale| {
        *locale.get_or_init(|| {
            let read = || {
                let page = document();
                let code: &'static str = Box::leak(page.document_element()?.get_attribute("lang")?.into_boxed_str());
                let words = page.get_element_by_id("rmh-words")?.text_content()?;
                let catalog: &'static Catalog = Box::leak(Box::new(serde_json::from_str(&words).ok()?));
                Some(Locale::new(code, catalog))
            };
            read().unwrap_or(Locale::ENGLISH)
        })
    })
}

pub fn visible() -> bool {
    document().visibility_state() == VisibilityState::Visible
}

/// Runs `then` when the browser has nothing better to do, for work that must not hold up the page.
pub fn when_idle(then: impl Fn() + 'static) {
    // Not in every Safari.
    if js_sys::Reflect::has(&window(), &"requestIdleCallback".into()).unwrap_or(false) {
        request_idle_callback(then);
    } else {
        set_timeout(then, Duration::from_millis(200));
    }
}
