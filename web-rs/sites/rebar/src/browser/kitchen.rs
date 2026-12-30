//! What moves or is chosen on `/rebar-rutabaga/kitchen`: the live pass, the lit ticket, the map's hover, the rails'
//! stepped print and their bars bending with the scroll (the React page's SVG path, which its boil worker stands in
//! for where it can).

#[path = "../data/kitchen_pass.rs"]
#[allow(dead_code)]
pub(super) mod kitchen_pass;

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{Element, MutationObserver, MutationObserverInit};

use crate::organic::{Wobble, wobble_line};
use kitchen_pass::{Docket, LEAVES_PASS_MIN, SEATING_MIN, Ymd, clock_text, days, next_docket, pass_board};

/// `useMotionTier`: `still` under the Still setting, `lite` on a weak machine or Data Saver, `full` otherwise.
pub(super) fn tier() -> &'static str {
    if brand::still() {
        "still"
    } else if low_end() {
        "lite"
    } else {
        "full"
    }
}

/// `isLowEndCapability` (`lib/low-end.ts`).
fn low_end() -> bool {
    let get = |of: &JsValue, key: &str| js_sys::Reflect::get(of, &key.into()).unwrap_or(JsValue::UNDEFINED);
    let navigator = get(&brand::window(), "navigator");
    let connection = get(&navigator, "connection");
    if connection.is_object() {
        let kind = get(&connection, "effectiveType").as_string();
        if get(&connection, "saveData").is_truthy() || matches!(kind.as_deref(), Some("2g" | "slow-2g")) {
            return true;
        }
    }
    if get(&navigator, "deviceMemory").as_f64().is_some_and(|gb| gb < 4.0) {
        return true;
    }
    if get(&navigator, "hardwareConcurrency").as_f64().is_some_and(|cores| cores > 0.0 && cores <= 2.0) {
        return true;
    }
    let found = brand::window().local_storage().ok().flatten();
    let at = found.and_then(|s| s.get_item("rmh-soft-render").ok().flatten()).and_then(|v| v.parse::<f64>().ok());
    at.is_some_and(|at| at > 0.0 && js_sys::Date::now() - at < 43_200_000.0)
}

/// Calls `run` when the reader turns Still on or off.
pub(super) fn on_motion_change(mut run: impl FnMut() + 'static) {
    let changed = Closure::<dyn FnMut()>::new(move || run());
    let Ok(observer) = MutationObserver::new(changed.as_ref().unchecked_ref()) else { return };
    let options = MutationObserverInit::new();
    options.set_attributes(true);
    options.set_attribute_filter(&js_sys::Array::of1(&"data-jelly-motion".into()));
    let _ = observer.observe_with_options(&brand::html(), &options);
    changed.forget();
}

pub fn attach() {
    let Some(root) = brand::one(".rp-p-kitchen") else { return };
    pass(root.clone());
    lights(root);
    hot();
    step_print();
    rails();
}

// ── the live pass ────────────────────────────────────────────────────────

fn word(root: &Element, name: &str) -> String {
    root.get_attribute(&format!("data-w-{name}")).unwrap_or_default()
}

fn say(root: &Element, name: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(word(root, name), |out, (var, value)| out.replace(&format!("{{{{{var}}}}}"), value))
}

/// Weekday, day and month, in the page's language.
fn day_name(date: Ymd) -> String {
    let lang = brand::html().get_attribute("lang").filter(|l| !l.is_empty()).unwrap_or_else(|| "en".to_owned());
    let options = js_sys::Object::new();
    for (key, value) in [("weekday", "long"), ("day", "numeric"), ("month", "long"), ("timeZone", "UTC")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::of1(&lang.into()), &options).format();
    let at = js_sys::Date::new(&JsValue::from_f64((days(date) * 86_400_000 + 43_200_000) as f64));
    format.call1(&JsValue::UNDEFINED, &at).ok().and_then(|said| said.as_string()).unwrap_or_default()
}

fn docket_line(root: &Element, d: Docket) -> String {
    match d {
        Docket::Pass { leaves } => say(root, "now", &[("time", &clock_text(leaves))]),
        Docket::Gone { left, ago } => say(root, "gone", &[("time", &clock_text(left)), ("n", &ago.to_string())]),
        Docket::Due { leaves, in_min } => {
            say(root, "due", &[("time", &clock_text(leaves)), ("n", &in_min.to_string())])
        }
        Docket::Later { leaves, day, today, seating } => {
            let time = clock_text(leaves);
            if today {
                say(root, if seating == 0 { "tonight1" } else { "tonight2" }, &[("time", &time)])
            } else {
                say(root, "next", &[("day", &day_name(day)), ("time", &time)])
            }
        }
    }
}

fn show_board(root: &Element) {
    let board = pass_board(js_sys::Date::now() as i64);
    let time = clock_text(board.now);
    let at = match board.dockets[0] {
        Docket::Later { leaves, .. } => clock_text(leaves),
        _ => String::new(),
    };
    let line = if !board.live && board.today {
        say(root, "cold", &[("time", &time), ("at", &at)])
    } else if !board.live {
        say(root, "closed", &[("time", &time), ("at", &at), ("day", &day_name(board.day))])
    } else if let Some(i) = board.on_pass {
        say(root, "pass", &[("time", &time), ("no", &(i + 1).to_string())])
    } else if let Some(n) = next_docket(&board) {
        let in_min = match board.dockets[n] {
            Docket::Due { in_min, .. } => in_min,
            _ => 0,
        };
        say(root, "boarddue", &[("time", &time), ("no", &(n + 1).to_string()), ("n", &in_min.to_string())])
    } else {
        say(root, "done", &[("time", &time)])
    };
    // A live region says a text again each time it is written, so only a change is.
    if let Some(at) = brand::one(".rk-board-line") {
        if at.text_content().as_deref() != Some(&line) {
            at.set_text_content(Some(&line));
        }
    }
    for (at, docket) in brand::all(".rk-pass").iter().zip(board.dockets) {
        brand::set_attr(at, "data-pass", Some(docket.kind()));
        at.set_text_content(Some(&docket_line(root, docket)));
    }
}

fn pass(root: Element) {
    show_board(&root);
    brand::every(30_000, move || show_board(&root));
}

// ── the lit ticket and the map ───────────────────────────────────────────

fn light(root: &Element, active: Option<usize>) {
    let minutes = active.map_or(SEATING_MIN, |i| LEAVES_PASS_MIN[i]);
    if let Some(digits) = brand::one(".rk-led-digits bdi") {
        digits.set_text_content(Some(&format!("{}:{:02}", minutes / 60, minutes % 60)));
    }
    if let Some(label) = brand::one(".rk-led-label") {
        label.set_text_content(Some(&word(root, if active.is_some() { "leaves" } else { "seating" })));
    }
    for selector in [".rk-tick", ".rk-dkt-course"] {
        for (i, at) in brand::all(selector).iter().enumerate() {
            brand::set_attr(at, "data-on", Some(if active == Some(i) { "true" } else { "false" }));
        }
    }
}

fn lights(root: Element) {
    for link in brand::all("[data-lights]") {
        let Some(i) = link.get_attribute("data-lights").and_then(|v| v.parse::<usize>().ok()) else { continue };
        for (event, active) in [("mouseenter", Some(i)), ("mouseleave", None), ("focus", Some(i)), ("blur", None)] {
            let root = root.clone();
            brand::on(&link, event, move |_| light(&root, active));
        }
    }
}

/// A supplier's dot and row light each other.
fn hot() {
    let dots = brand::all(".rk-map-p");
    let rows = brand::all(".rk-dtable-sup tbody tr");
    let all: Rc<Vec<(Element, Element)>> = Rc::new(dots.into_iter().zip(rows).collect());
    for (i, (dot, row)) in all.iter().enumerate() {
        for at in [dot, row] {
            for (event, on) in [("mouseenter", true), ("mouseleave", false)] {
                let all = all.clone();
                brand::on(at, event, move |_| {
                    for (k, (dot, row)) in all.iter().enumerate() {
                        let value = if on && k == i { "true" } else { "false" };
                        brand::set_attr(dot, "data-hot", Some(value));
                        brand::set_attr(row, "data-hot", Some(value));
                    }
                });
            }
        }
    }
}

// ── the rails ────────────────────────────────────────────────────────────

/// Each rail prints its dockets when it comes into view. Armed here only, and never under Still.
fn step_print() {
    if brand::still() {
        return;
    }
    let rails = brand::all("[data-rail]");
    for rail in &rails {
        brand::set_attr(rail, "data-armed", Some("true"));
    }
    brand::observe(&rails, "0px 0px -12% 0px", |rail, seen| {
        if seen {
            brand::set_attr(&rail, "data-printed", Some("true"));
        }
    });
}

struct Bar {
    svg: Element,
    seed: u32,
    seen: bool,
}

#[derive(Default)]
struct Feel {
    bars: Vec<Bar>,
    /// Scroll speed, pixels a second, smoothed.
    v: f64,
    y: f64,
    at: f64,
    /// Seconds the boil has run.
    clock: f64,
    last: f64,
    waiting: bool,
}

fn bar_d(seed: u32, t: f64, bend: f64) -> String {
    wobble_line(Wobble {
        seed,
        x1: 0.0,
        y1: 20.0,
        x2: 1000.0,
        y2: 20.0,
        amp: Some(5.0 + bend),
        step: Some(20.0),
        t,
    })
}

fn draw_bar(bar: &Bar, t: f64, bend: f64) {
    if let Ok(Some(path)) = bar.svg.query_selector("path") {
        brand::set_attr(&path, "d", Some(&bar_d(bar.seed, t, bend)));
    }
}

/// Asks for the next drawing, if any bar can be seen: every frame while bent, else 24 times a second.
fn schedule(feel: &Rc<RefCell<Feel>>) {
    let bent = {
        let mut s = feel.borrow_mut();
        if s.waiting || brand::document().hidden() || tier() != "full" || !s.bars.iter().any(|b| b.seen) {
            return;
        }
        s.waiting = true;
        s.v.abs() / 160.0 > 0.05
    };
    let feel = feel.clone();
    let run = move || {
        brand::frame(move |now| {
            {
                let mut s = feel.borrow_mut();
                s.waiting = false;
                let now = now / 1000.0;
                let dt = if s.last > 0.0 { (now - s.last).min(0.1) } else { 0.0 };
                s.last = now;
                s.clock += dt;
                let bend = (s.v.abs() / 160.0).min(14.0);
                for bar in s.bars.iter().filter(|b| b.seen) {
                    draw_bar(bar, s.clock * 0.08, bend);
                }
            }
            schedule(&feel);
        });
    };
    if bent {
        run();
    } else {
        brand::later(38, run);
    }
}

fn rails() {
    let svgs = brand::all(".rp-p-kitchen svg.rk-bar");
    if svgs.is_empty() {
        return;
    }
    let feel = Rc::new(RefCell::new(Feel {
        bars: svgs
            .iter()
            .map(|svg| Bar {
                svg: svg.clone(),
                seed: svg.get_attribute("data-seed").and_then(|v| v.parse().ok()).unwrap_or(400),
                seen: false,
            })
            .collect(),
        y: brand::window().scroll_y().unwrap_or_default(),
        ..Feel::default()
    }));
    let seen = feel.clone();
    brand::observe(&svgs, "120px", move |svg, on| {
        if let Some(bar) = seen.borrow_mut().bars.iter_mut().find(|b| b.svg == svg) {
            bar.seen = on;
        }
        schedule(&seen);
    });
    let scrolled = feel.clone();
    brand::passive(&brand::window(), "scroll", move |_| {
        {
            let mut s = scrolled.borrow_mut();
            let now = js_sys::Date::now();
            let y = brand::window().scroll_y().unwrap_or_default();
            let v = (y - s.y) / (now - s.at).max(16.0) * 1000.0;
            s.v = s.v * 0.7 + v * 0.3;
            s.y = y;
            s.at = now;
        }
        schedule(&scrolled);
    });
    let decaying = feel.clone();
    brand::every(120, move || {
        let mut s = decaying.borrow_mut();
        if js_sys::Date::now() - s.at > 120.0 {
            s.v *= 0.6;
        }
    });
    let shown = feel.clone();
    brand::on(&brand::document(), "visibilitychange", move |_| schedule(&shown));
    on_motion_change(move || {
        if brand::still() {
            for bar in &feel.borrow().bars {
                draw_bar(bar, 0.0, 0.0);
            }
        }
        schedule(&feel);
    });
}
