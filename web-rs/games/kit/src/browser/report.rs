//! What goes wrong is sent to `/api/client-error` (`lib/client-errors.ts`), and a game that stopped says so to its
//! player: the server put the words for it in `#play-broken`.

use std::cell::{Cell, RefCell};

use serde::Serialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{ErrorEvent, PromiseRejectionEvent};

use super::dom::{document, on, window};
use super::net::beacon;

/// Reports from one page, at most.
const MOST: u32 = 25;

thread_local! {
    static SENT: Cell<u32> = const { Cell::new(0) };
    static LAST: RefCell<String> = RefCell::default();
    static BROKEN: Cell<bool> = const { Cell::new(false) };
}

pub fn install(id: &'static str, name: &'static str) {
    std::panic::set_hook(Box::new(move |info| {
        let said = info.to_string();
        report(&said, None, &["game-boundary:", name].concat());
        BROKEN.set(true);
        broken();
    }));
    on(&window(), "error", |event| {
        let event: ErrorEvent = event.unchecked_into();
        // The trap that follows a panic says only `unreachable`.
        if !BROKEN.get() {
            report(&event.message(), stack(&event.error()), "window.onerror");
        }
    });
    on(&window(), "unhandledrejection", |event| {
        let reason = event.unchecked_into::<PromiseRejectionEvent>().reason();
        let message = reason.dyn_ref::<js_sys::Error>().map(|e| String::from(e.message()));
        report(&message.or_else(|| reason.as_string()).unwrap_or_default(), stack(&reason), "unhandledrejection");
    });
    mark(id);
}

/// For a check of the page: which game's script is running.
fn mark(id: &str) {
    if let Some(root) = document().get_element_by_id("play") {
        let _ = root.set_attribute("data-game", id);
    }
}

pub fn started() {
    if let Some(root) = document().get_element_by_id("play") {
        let _ = root.set_attribute("data-started", "");
    }
}

/// Puts what the server wrote for this moment in the game's place.
fn broken() {
    let words = document().get_element_by_id("play-broken").map(|words| words.inner_html());
    if let (Some(root), Some(words)) = (document().get_element_by_id("play"), words) {
        root.set_inner_html(&words);
    }
}

fn stack(error: &JsValue) -> Option<String> {
    js_sys::Reflect::get(error, &"stack".into()).ok()?.as_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    stack: Option<String>,
    source: &'a str,
    url: String,
    user_agent: String,
    ts: String,
}

fn clip(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

fn report(message: &str, stack: Option<String>, source: &str) {
    let message = if message.is_empty() { "Unknown client error" } else { message };
    if SENT.get() >= MOST || LAST.with_borrow(|last| last == message) {
        return;
    }
    SENT.set(SENT.get() + 1);
    LAST.replace(message.to_owned());
    let location = window().location();
    // The path alone: a query can hold what must not be logged.
    let url = [location.origin().unwrap_or_default(), location.pathname().unwrap_or_default()].concat();
    let agent = window().navigator().user_agent().unwrap_or_default();
    let body = Report {
        message: clip(message, 500),
        stack: stack.map(|stack| clip(&stack, 4000)),
        source,
        url: clip(&url, 500),
        user_agent: clip(&agent, 300),
        ts: js_sys::Date::new_0().to_iso_string().into(),
    };
    beacon("/api/client-error", &body);
}
