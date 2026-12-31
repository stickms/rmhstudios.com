//! The idle takeover (`features/mjify/idle/`): after a visitor has been still, the page is captured and its pieces move
//! until they make a picture; scrolling moshes it and any other input gives the page back. What is here is in the main
//! file and only waits: the takeover is a part of its own (`run.rs` and what it uses), fetched once the visitor has been
//! still long enough and the checks pass. The capture itself is the React app's (`features/mjify/idle/widget.ts`), named
//! by the server on the body.

mod engine;
mod gl;
mod mosh;
pub mod run;
mod runner;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlInputElement, HtmlMediaElement, HtmlTextAreaElement};

use crate::calc::idle::{self, checks, routes};

/// Any of these ends the idle period and, if a takeover is running, returns the page.
const ACTIVITY: [&str; 13] = [
    "pointermove",
    "pointerdown",
    "pointerup",
    "keydown",
    "keyup",
    "wheel",
    "touchstart",
    "touchmove",
    "input",
    "compositionupdate",
    "focusin",
    // The window itself gaining focus; focusin covers elements but not the window.
    "focus",
    "scroll",
];

/// The visitor's last input, kept from the start of the page.
pub struct Watch {
    pub last: Cell<f64>,
    /// The last event was a move the browser made up under a still cursor.
    pub synthetic: Cell<bool>,
    screen: Cell<(i32, i32)>,
    /// The takeover's part has taken the watch over, with its own timer.
    handed: Cell<bool>,
    /// The script the capture is in.
    pub capture: String,
}

pub fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

pub fn attach() {
    let Some(capture) = super::dom::body().and_then(|body| body.get_attribute("data-idle-capture")) else { return };
    let path = window().location().pathname().unwrap_or_default();
    let in_shell = document().query_selector(".site-shell").ok().flatten().is_some();
    if !routes::allowed(routes::without_locale(&path), in_shell) {
        return;
    }
    let watch = Rc::new(Watch {
        last: Cell::new(now()),
        synthetic: Cell::new(false),
        screen: Cell::new((i32::MIN, i32::MIN)),
        handed: Cell::new(false),
        capture,
    });
    for name in ACTIVITY {
        let watch = watch.clone();
        super::listen(&window(), name, true, move |event| heard(&watch, &event));
    }
    // A page that comes back from being kept starts its idle period over (`run.rs` does, once it has the watch).
    let again = watch.clone();
    super::listen(&window(), "pageshow", false, move |_| {
        again.last.set(now());
        if !again.handed.get() {
            wait(again.clone(), idle::PREP_AT_MS);
        }
    });
    wait(watch, idle::PREP_AT_MS);
}

fn heard(watch: &Watch, event: &Event) {
    let synthetic = event.type_() == "pointermove" && {
        let at = event.dyn_ref::<web_sys::PointerEvent>().map(|e| (e.screen_x(), e.screen_y()));
        at.is_some_and(|at| watch.screen.replace(at) == at)
    };
    watch.synthetic.set(synthetic);
    if !synthetic {
        watch.last.set(now());
    }
}

fn wait(watch: Rc<Watch>, ms: f64) {
    set_timeout(move || fire(watch), Duration::from_millis(ms.max(0.0).ceil() as u64));
}

fn fire(watch: Rc<Watch>) {
    if watch.handed.get() {
        return;
    }
    let idle_for = now() - watch.last.get();
    if idle_for < idle::PREP_AT_MS {
        return wait(watch, idle::PREP_AT_MS - idle_for);
    }
    if !allowed_by_pref() || !preconditions() {
        watch.last.set(now());
        return wait(watch, idle::PREP_AT_MS);
    }
    watch.handed.set(true);
    super::fetch(super::lazy::idle(watch));
}

fn allowed_by_pref() -> bool {
    let pref = super::storage::read(idle::PREF_KEY);
    checks::allowed_by_pref(pref.as_deref(), super::field(&window().navigator(), "webdriver") == JsValue::TRUE)
}

/// A playing film or sound, other than a silent one looping behind the page with no controls.
fn media_playing() -> bool {
    let Ok(found) = document().query_selector_all("video, audio") else { return false };
    (0..found.length()).filter_map(|i| found.get(i)).any(|node| {
        let media: HtmlMediaElement = node.unchecked_into();
        let scenery = media.tag_name() == "VIDEO" && media.muted() && media.loop_() && !media.controls();
        !media.paused() && !media.ended() && !scenery
    })
}

fn typing() -> bool {
    let Some(element) = document().active_element() else { return false };
    let tag = element.tag_name().to_uppercase();
    let kind = element.dyn_ref::<HtmlInputElement>().map(HtmlInputElement::type_).unwrap_or_default();
    let editable = super::field(&element, "isContentEditable") == JsValue::TRUE;
    let length = if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value().len()
    } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.value().len()
    } else {
        element.text_content().unwrap_or_default().len()
    };
    let focused = checks::Focused { tag: &tag, kind: &kind, editable, length };
    checks::typing(&focused, super::motion::media("(pointer: coarse)"))
}

fn viewport() -> (Option<Element>, i32, i32) {
    let root = document().document_element();
    let (w, h) = root.as_ref().map_or((0, 0), |r| (r.client_width(), r.client_height()));
    (root, w, h)
}

fn low_end_or_saving() -> bool {
    let navigator = window().navigator();
    let connection = super::field(&navigator, "connection");
    let of = |name: &str| if connection.is_object() { super::field(&connection, name) } else { JsValue::UNDEFINED };
    let save_data = of("saveData") == JsValue::TRUE;
    let effective = of("effectiveType").as_string();
    // The browser's own conversion (`Number(s)`), not `str::parse`: that puts 15 KB of float parsing in the main file.
    let stored = super::storage::read("rmh-soft-render");
    let stamp = stored.map_or(0.0, |s| JsValue::from_str(&s).unchecked_into_f64());
    let machine = checks::Machine {
        save_data,
        effective_type: effective.as_deref(),
        soft_render: stamp > 0.0 && js_sys::Date::now() - stamp < 12.0 * 60.0 * 60.0 * 1000.0,
        memory_gb: super::field(&navigator, "deviceMemory").as_f64(),
        cores: super::field(&navigator, "hardwareConcurrency").as_f64(),
    };
    let setting = super::storage::read("rmh-data-saver");
    checks::low_end(&machine)
        || checks::less_data(setting.as_deref(), save_data, super::motion::media("(prefers-reduced-data: reduce)"))
}

/// Every condition, evaluated now. Cheap checks come first.
pub fn preconditions() -> bool {
    let (root, width, height) = viewport();
    let Some(root) = root else { return false };
    let speech = super::field(&window(), "speechSynthesis");
    let session = super::field(&window().navigator(), "mediaSession");
    super::visible()
        && super::field(&document(), "fullscreenElement").is_falsy()
        && !media_playing()
        && !(speech.is_object() && super::field(&speech, "speaking") == JsValue::TRUE)
        && !(session.is_object() && super::field(&session, "playbackState").as_string().as_deref() == Some("playing"))
        && !typing()
        && width.min(height) >= idle::MIN_VIEWPORT
        && !super::motion::motion_still()
        && !low_end_or_saving()
        // A fixed layer touching a landscape iOS Safari bar tints it.
        && !(root.class_list().contains("ios-webkit") && height <= width)
}
