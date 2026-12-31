//! What runs beside the messages, in the browser: the fast digits (the odometer, the two dials, the score's line),
//! which are written into the page without drawing it anew; the stream of new lines; and whether the device is slow.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::Reflect;
use kit::browser::wasm_bindgen::prelude::Closure;
use kit::browser::wasm_bindgen::{JsCast, JsValue};
use kit::browser::{after, document, kept, now, on, window};
use kit::cx::Send;
use web_sys::{Element, EventSource, MessageEvent, VisibilityState};

use super::{Msg, books, words};
use crate::engine::credit::{self, Inputs};
use crate::engine::debt::n;

pub fn start(send: Send<Msg>) {
    send(Msg::LowEnd(low_end()));
    connect(send.clone(), Rc::new(Cell::new(0)));
    tick(send);
}

fn get(on: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(on, &name.into()).ok().filter(|v| !v.is_undefined() && !v.is_null())
}

/// `lib/low-end.ts`, `isLowEndCapability`.
fn low_end() -> bool {
    let navigator: JsValue = window().navigator().into();
    let connection = get(&navigator, "connection");
    let saving = connection.as_ref().and_then(|c| get(c, "saveData")).and_then(|v| v.as_bool()) == Some(true);
    let slow = connection.and_then(|c| get(&c, "effectiveType")).and_then(|v| v.as_string());
    let soft = kept("rmh-soft-render").and_then(|at| at.parse::<u64>().ok());
    let soft = soft.is_some_and(|at| at > 0 && js_sys::Date::now() - (at as f64) < 12.0 * 3_600_000.0);
    let number = |name: &str| get(&navigator, name).and_then(|v| v.as_f64()).filter(|v| *v > 0.0);
    saving
        || matches!(slow.as_deref(), Some("2g" | "slow-2g"))
        || soft
        || number("deviceMemory").is_some_and(|gb| gb < 4.0)
        || number("hardwareConcurrency").is_some_and(|cores| cores <= 2.0)
}

/// Whether the reader has pressed anything: before that a sound is not quiet but saved up.
fn pressed() -> bool {
    let navigator: JsValue = window().navigator().into();
    get(&navigator, "userActivation").and_then(|a| get(&a, "hasBeenActive")).and_then(|v| v.as_bool()) != Some(false)
}

/// The stream of lines, dialled again with a wait that doubles to thirty seconds.
fn connect(send: Send<Msg>, retries: Rc<Cell<u32>>) {
    let Ok(source) = EventSource::new("/api/kaikai-debt/stream") else { return };
    let tell = send.clone();
    let heard = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        if let Some(data) = event.data().as_string() {
            tell(Msg::Heard(data, pressed()));
        }
    });
    let _ = source.add_event_listener_with_callback("entry.added", heard.into_js_value().unchecked_ref());
    let again = retries.clone();
    on(&source, "open", move |_| again.set(0));
    let closing = source.clone();
    on(&source, "error", move |_| {
        closing.close();
        let delay = (1_000.0 * f64::from(2_u32.saturating_pow(retries.get().min(5)))).min(30_000.0);
        retries.set(retries.get() + 1);
        let (send, retries) = (send.clone(), retries.clone());
        after(delay, move || connect(send, retries));
    });
}

fn on_screen(el: &Element) -> bool {
    let at = el.get_bounding_client_rect();
    let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
    at.bottom() >= 0.0 && at.top() <= height
}

fn write(within: &Element, selector: &str, text: &str) {
    if let Ok(Some(found)) = within.query_selector(selector) {
        // The one text node is kept, so that the page stays what the view says it is.
        match found.first_child() {
            Some(node) => node.set_node_value(Some(text)),
            None => found.set_text_content(Some(text)),
        }
    }
}

fn numbers(el: &Element, attribute: &str) -> Vec<f64> {
    el.get_attribute(attribute).and_then(|text| kit::json::read(&text)).unwrap_or_default()
}

fn inputs(data: &[f64]) -> Inputs {
    Inputs { basis: data[0], member_count: data[1], oldest_ms: data[2], categories: data[3] }
}

/// Every 70 ms while the tab is looked at, whatever of the three is on screen.
fn tick(send: Send<Msg>) {
    let previous: Rc<RefCell<[f64; 2]>> = Rc::default();
    let last = Rc::new(Cell::new([0.0_f64; 2]));
    let paint = Closure::<dyn FnMut()>::new(move || {
        let page = document();
        if page.visibility_state() != VisibilityState::Visible {
            return;
        }
        let at = js_sys::Date::now();
        let [mut velocity_at, mut summary_at] = last.get();
        if let Some(counter) = page.get_element_by_id("kd-counter").filter(on_screen) {
            let data = numbers(&counter, "data-values");
            if let [basis, initial] = data[..] {
                let (whole, micro) = words::odometer(basis, at);
                write(&counter, "#kd-dollars", &whole);
                if !micro.is_empty() {
                    write(&counter, "#kd-micro", &micro);
                }
                if now() - velocity_at > 1_000.0 {
                    velocity_at = now();
                    let (line, spoken) = words::counter(basis, initial, at);
                    write(&counter, "#kd-velocity", &line);
                    write(&counter, "#kd-spoken", &spoken);
                }
            }
        }
        for (i, id) in ["kd-dial-hero", "kd-dial-panel"].into_iter().enumerate() {
            let Some(dial) = page.get_element_by_id(id).filter(on_screen) else { continue };
            let data = numbers(&dial, "data-dial");
            if data.len() != 6 || data[5] != 0.0 {
                continue;
            }
            let of = inputs(&data);
            let score = credit::score(&of, at, data[4]);
            let before = previous.borrow()[i];
            let delta = if before == 0.0 { 0.0 } else { score - before };
            previous.borrow_mut()[i] = score;
            write(&dial, "[data-score]", &(score.round() as i64).to_string());
            let sign = if delta >= 0.0 { "+" } else { "−" };
            write(&dial, "[data-delta]", &[sign, &crate::engine::debt::fixed(delta.abs(), 1)].concat());
            if let Ok(Some(needle)) = dial.query_selector("[data-needle]") {
                let _ = needle.set_attribute("transform", &["rotate(", &n(books::angle(score)), " 100 100)"].concat());
            }
            let band = credit::band(score);
            if dial.get_attribute("data-band").as_deref() != Some(band) {
                let _ = dial.set_attribute("data-band", band);
            }
            if let Ok(Some(arcs)) = dial.query_selector(".kd-dial") {
                let _ = arcs.set_attribute("data-band", band);
            }
        }
        if let Some(tape) = page.get_element_by_id("kd-tape").filter(on_screen) {
            let data = numbers(&tape, "data-tape");
            if data.len() == 7 && data[5] == 0.0 {
                let (line, area) = books::tape(&inputs(&data), at, data[6], data[4]);
                for (selector, path) in [("[data-line]", &line), ("[data-area]", &area)] {
                    if let Ok(Some(found)) = tape.query_selector(selector) {
                        let _ = found.set_attribute("d", path);
                    }
                }
                if now() - summary_at > 1_000.0 {
                    summary_at = now();
                    send(Msg::Summary(at));
                }
            }
        }
        last.set([velocity_at, summary_at]);
    });
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(
        paint.into_js_value().unchecked_ref(),
        credit::TICK_MS as i32,
    );
}
