//! What islands share in the browser. Timers and window listeners are Leptos' own (`set_interval_with_handle`,
//! `window_event_listener`).

pub mod ago;
mod altimeter;
pub mod api;
pub mod avatar;
pub mod calm;
pub mod chrome;
pub mod cookie;
mod credits;
pub mod device_data;
pub mod dom;
mod drawer;
mod games;
mod glide;
pub mod globe;
pub mod globe_home;
pub mod grow_panel;
pub mod inbox;
pub mod lazy;
mod margin;
pub mod menu;
pub mod motion;
mod out;
mod overlays;
mod post;
mod reading;
mod report;
mod rum;
mod scrollbars;
mod scrolled;
mod scrolled_to;
pub mod session;
mod sign_out_row;
pub mod slide;
mod spotlight;
pub mod stem;
pub mod storage;
mod sw;
mod swap_reveal;
pub mod tab_badge;
mod tools;

use std::cell::OnceCell;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Event, EventTarget, VisibilityState};

use crate::i18n::{Catalog, Locale};

/// Reads the page's language before any island asks for it.
pub fn start() {
    report::install();
    page_locale();
    leptos::mount::hydrate_islands();
}

/// The member the page is drawn for, named on the shell by the server. None for a signed-out reader.
pub fn member() -> Option<String> {
    document().query_selector(".site-shell[data-member]").ok().flatten()?.get_attribute("data-member")
}

/// Runs what a page does besides its islands, once they are all in place: each part finds the elements it works on, and
/// does nothing on a page without them.
pub fn attach() {
    ago::attach();
    avatar::attach();
    stem::attach();
    globe::attach();
    if let Some(member) = member() {
        session::keep(member);
        tab_badge::attach();
    }
    altimeter::attach();
    margin::attach();
    scrolled_to::attach();
    sign_out_row::attach();
    scrolled::attach();
    spotlight::attach();
    scrollbars::attach();
    swap_reveal::attach();
    rum::attach();
    sw::attach();
    cookie::attach();
    parts();
    // For when nothing else is going on; a page is whole without them.
    when_idle(|| fetch(lazy::overlays()));
}

/// What only some pages need, on a page that has something for it to work on.
fn parts() {
    let page = document();
    let has = |selector: &str| page.query_selector(selector).is_ok_and(|found| found.is_some());
    if has(post::CARD) {
        fetch(lazy::posts());
    }
    if window().location().pathname().is_ok_and(|path| path.starts_with("/news/")) {
        fetch(lazy::reading());
    }
    if has(".steam") {
        fetch(lazy::games());
    }
    if has("[data-toolbox]") {
        fetch(lazy::tools());
    }
    if has(".credits[data-slot=credits]") {
        fetch(lazy::credits());
    }
    if has(".hv-stage") {
        fetch(lazy::drawer());
    }
    if window().location().pathname().as_deref() == Ok("/out") {
        fetch(lazy::out());
    }
}

/// Fetches a part and starts it. One that cannot be fetched leaves the page as the server drew it.
fn fetch(part: impl Future + 'static) {
    leptos::task::spawn_local(async move {
        let _ = part.await;
    });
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

/// Listens for as long as the page lasts. [`dom::on`] is for one that goes.
pub fn listen(target: &EventTarget, name: &str, capture: bool, heard: impl FnMut(Event) + 'static) {
    let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
    let _ = target.add_event_listener_with_callback_and_bool(name, heard.unchecked_ref(), capture);
}

/// A property of an object web-sys has no type for, `undefined` when there is none.
pub fn field(object: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}
