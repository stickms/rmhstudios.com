//! Core Web Vitals, sent to `/api/rum` as `lib/rum.ts` sends them, counted as `web-vitals` 6 counts them (with its
//! attribution), from `PerformanceObserver` itself.

use std::cell::{Cell, RefCell};

use js_sys::{Array, Function, Object, Reflect};
use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, PageTransitionEvent, PerformanceObserver};

use super::{api, field, listen, visible};
use crate::calc::vitals::{Event, Interactions, Shifts, rating, width_bucket};

#[derive(Clone, Copy)]
enum Name {
    Lcp,
    Cls,
    Inp,
    Fcp,
    Ttfb,
}

const NAMES: [(&str, f64, f64); 5] = [
    ("LCP", 2500.0, 4000.0),
    ("CLS", 0.1, 0.25),
    ("INP", 200.0, 500.0),
    ("FCP", 1800.0, 3000.0),
    ("TTFB", 800.0, 1800.0),
];

/// One metric as it stands: a new one after a restore from the back/forward cache.
#[derive(Default)]
struct Metric {
    id: String,
    restored: bool,
    /// What was last sent.
    sent: Cell<Option<f64>>,
}

#[derive(Default)]
struct Seen {
    lcp: Option<(f64, f64, String, Option<String>)>,
    lcp_done: bool,
    shifts: Shifts,
    cls: f64,
    shifted: Option<String>,
    /// CLS is only counted on a page that has painted.
    painted: bool,
    inp: Interactions,
    /// Interactions so far, estimated from their ids where the browser does not count them.
    ids: Option<(f64, f64)>,
    base: f64,
    frames: Vec<JsValue>,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
    static METRICS: RefCell<[Metric; 5]> = RefCell::default();
    static HIDDEN_AT: Cell<f64> = const { Cell::new(f64::INFINITY) };
}

fn set(object: &Object, key: &str, value: impl Into<JsValue>) {
    let _ = Reflect::set(object, &key.into(), &value.into());
}

fn num(of: &JsValue, name: &str) -> f64 {
    field(of, name).as_f64().unwrap_or_default()
}

fn performance() -> JsValue {
    field(&window(), "performance")
}

fn entries_by_type(kind: &str) -> Array {
    let performance = performance();
    field(&performance, "getEntriesByType")
        .dyn_into::<Function>()
        .ok()
        .and_then(|f| f.call1(&performance, &kind.into()).ok())
        .map_or_else(Array::new, JsCast::unchecked_into)
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn navigation() -> Option<JsValue> {
    let entry = entries_by_type("navigation").get(0);
    let start = num(&entry, "responseStart");
    (start > 0.0 && start < now()).then_some(entry)
}

fn activation_start() -> f64 {
    navigation().map_or(0.0, |n| num(&n, "activationStart"))
}

/// Calls `heard` with each batch of entries, the past ones included. None if the browser has no such entries.
fn observe(kind: &'static str, threshold: Option<f64>, heard: impl Fn(Array) + 'static) -> Option<PerformanceObserver> {
    let supported: Array = field(&field(&window(), "PerformanceObserver"), "supportedEntryTypes").dyn_into().ok()?;
    if !supported.includes(&kind.into(), 0) {
        return None;
    }
    let heard = Closure::<dyn FnMut(JsValue)>::new(move |list: JsValue| {
        if let Ok(get) = field(&list, "getEntries").dyn_into::<Function>()
            && let Ok(entries) = get.call0(&list)
        {
            heard(entries.unchecked_into());
        }
    });
    let observer = PerformanceObserver::new(heard.into_js_value().unchecked_ref()).ok()?;
    let options = Object::new();
    set(&options, "type", kind);
    set(&options, "buffered", true);
    if let Some(threshold) = threshold {
        set(&options, "durationThreshold", threshold);
    }
    observer.observe(options.unchecked_ref());
    Some(observer)
}

fn renew(restored: bool) {
    let id = || {
        let random = (js_sys::Math::random() * (9e12 - 1.0)).floor() + 1e12;
        ["v6-", &(js_sys::Date::now() as u64).to_string(), "-", &(random as u64).to_string()].concat()
    };
    METRICS.with_borrow_mut(|all| *all = std::array::from_fn(|_| Metric { id: id(), restored, sent: Cell::new(None) }));
}

/// Sends a metric's value if it has changed since it was last sent.
fn report(name: Name, value: f64, details: Object) {
    let (word, good, poor) = NAMES[name as usize];
    let Some((id, restored)) = METRICS.with_borrow(|all| {
        let metric = &all[name as usize];
        (metric.sent.replace(Some(value)) != Some(value)).then(|| (metric.id.clone(), metric.restored))
    }) else {
        return;
    };
    let kind = if restored {
        "back-forward-cache".to_owned()
    } else if activation_start() > 0.0 {
        "prerender".to_owned()
    } else if field(&document(), "wasDiscarded").is_truthy() {
        "restore".to_owned()
    } else {
        let kind = navigation().and_then(|n| field(&n, "type").as_string());
        kind.map_or_else(|| "navigate".to_owned(), |t| t.replace('_', "-"))
    };
    send(word, value, rating(value, good, poor), &id, &kind, &details);
}

fn send(name: &str, value: f64, rated: &str, id: &str, kind: &str, details: &Object) {
    let body = Object::new();
    set(&body, "name", name);
    set(&body, "value", (value * 1000.0).round() / 1000.0);
    set(&body, "rating", rated);
    set(&body, "id", id);
    set(&body, "navigationType", kind);
    let path: js_sys::JsString = window().location().pathname().unwrap_or_default().into();
    set(&body, "path", path.slice(0, 200));
    set(&body, "ts", js_sys::Date::new_0().to_iso_string());
    if let Some(trace) = trace_id() {
        set(&body, "traceId", trace);
    }
    device(&body);
    let body = Object::assign(&body, details);
    api::beacon("/api/rum", &body);
}

/// The server's id for this page's navigation, which only `Server-Timing` hands back.
fn trace_id() -> Option<String> {
    let timing: Array = field(&navigation()?, "serverTiming").dyn_into().ok()?;
    let trace = timing.iter().find(|t| field(t, "name").as_string().as_deref() == Some("trace"))?;
    field(&trace, "description")
        .as_string()
        .filter(|d| d.len() == 32 && d.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// What sort of device, in few enough values that a sample names no one.
fn device(body: &Object) {
    let window = window();
    let width = window.inner_width().ok().and_then(|w| w.as_f64()).unwrap_or_default();
    if width > 0.0 {
        set(body, "vw", width_bucket(width));
        // By the pointer first: a narrow desktop window still has a desktop's power.
        let form = if !super::motion::media("(pointer: coarse)") {
            "desktop"
        } else if width < 768.0 {
            "mobile"
        } else {
            "tablet"
        };
        set(body, "formFactor", form);
    }
    let ratio = window.device_pixel_ratio();
    if ratio > 0.0 {
        set(body, "dpr", ratio.round().clamp(1.0, 3.0));
    }
    let navigator = window.navigator();
    let memory = num(&navigator, "deviceMemory");
    if memory > 0.0 {
        set(body, "mem", memory);
    }
    let cores = num(&navigator, "hardwareConcurrency");
    if cores > 0.0 {
        set(body, "cores", cores.round().min(16.0));
    }
    let connection = field(&navigator, "connection");
    if !connection.is_undefined() {
        if let Some(net) = field(&connection, "effectiveType").as_string() {
            set(body, "net", net);
        }
        if field(&connection, "saveData") == JsValue::TRUE {
            set(body, "saveData", true);
        }
    }
    let inlined = document().query_selector("script[data-rmh-css-cookie]").ok().flatten().is_some();
    set(body, "css", if inlined { "inline" } else { "link" });
}

/// The element's path, as `web-vitals` names it: up to 100 characters, from the nearest id.
fn selector(node: &JsValue) -> Option<String> {
    let mut node = node.clone().dyn_into::<Element>().ok();
    let mut out = String::new();
    while let Some(element) = node {
        // Not `element.id()`: in a form with a field named "id" that is the field, not a string, and reading it traps.
        let id = element.get_attribute("id").unwrap_or_default();
        let part = if id.is_empty() {
            let classes = element.class_list();
            let names = Array::new();
            for name in (0..classes.length()).filter_map(|at| classes.item(at)) {
                names.push(&name.into());
            }
            names.sort();
            names.unshift(&element.local_name().into());
            names.join(".").into()
        } else {
            ["#", &id].concat()
        };
        if out.len() + part.len() > 99 {
            return Some(if out.is_empty() { part } else { out });
        }
        out = if out.is_empty() { part } else { [&part, ">", &out].concat() };
        if !id.is_empty() {
            break;
        }
        node = element.parent_element();
    }
    (!out.is_empty()).then_some(out)
}

fn clipped(details: &Object, key: &str, text: Option<&str>, most: u32) {
    if let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) {
        set(details, key, js_sys::JsString::from(text).slice(0, most));
    }
}

fn millis(details: &Object, key: &str, value: f64) {
    set(details, key, value.round().max(0.0));
}

fn send_ttfb() {
    let Some(entry) = navigation() else { return };
    report(Name::Ttfb, (num(&entry, "responseStart") - activation_start()).max(0.0), Object::new());
}

fn take_lcp(entries: Array) {
    let entry = entries.get(entries.length().saturating_sub(1));
    let start = num(&entry, "startTime");
    if entry.is_undefined() || start >= HIDDEN_AT.get() {
        return;
    }
    let element = field(&entry, "element");
    let name = selector(&element)
        .or_else(|| field(&entry, "id").as_string().filter(|id| !id.is_empty()).map(|id| ["#", &id].concat()));
    let url = field(&entry, "url").as_string().filter(|u| !u.is_empty());
    let value = (start - activation_start()).max(0.0);
    SEEN.with_borrow_mut(|s| s.lcp = Some((value, start, name.unwrap_or_default(), url)));
}

fn send_lcp() {
    let Some((value, painted, element, url)) = SEEN.with_borrow(|s| s.lcp.clone()) else { return };
    let details = Object::new();
    clipped(&details, "element", Some(&element), 120);
    let (mut ttfb, mut delay, mut load, mut render) = (0.0, 0.0, 0.0, value);
    if let Some(page) = navigation() {
        let from = num(&page, "activationStart");
        ttfb = (num(&page, "responseStart") - from).max(0.0);
        let resource = url.and_then(|url| {
            let all = entries_by_type("resource");
            (0..all.length()).rev().map(|at| all.get(at)).find(|r| {
                let asked = num(r, "requestStart");
                let asked = if asked > 0.0 { asked } else { num(r, "startTime") };
                field(r, "name").as_string().as_deref() == Some(&url) && asked <= painted
            })
        });
        let (mut asked, mut ended) = (0.0, 0.0);
        if let Some(r) = resource {
            let start = num(&r, "requestStart");
            asked = (if start > 0.0 { start } else { num(&r, "startTime") }) - from;
            ended = num(&r, "responseEnd") - from;
        }
        let asked = f64::max(ttfb, asked);
        let ended = value.min(asked.max(ended));
        (delay, load, render) = (asked - ttfb, ended - asked, value - ended);
    }
    millis(&details, "ttfb", ttfb);
    millis(&details, "resourceLoadDelay", delay);
    millis(&details, "resourceLoadDuration", load);
    millis(&details, "elementRenderDelay", render);
    report(Name::Lcp, value, details);
}

fn take_shifts(entries: Array) {
    for entry in entries.iter() {
        if field(&entry, "hadRecentInput").is_truthy() {
            continue;
        }
        let (start, value) = (num(&entry, "startTime"), num(&entry, "value"));
        let largest = SEEN.with_borrow_mut(|s| s.shifts.add(start, value));
        let moved = largest.then(|| {
            let sources: Array = field(&entry, "sources").dyn_into().ok()?;
            let element = sources.iter().map(|s| field(&s, "node")).find(|n| n.has_type::<Element>())?;
            selector(&element)
        });
        SEEN.with_borrow_mut(|s| {
            if let Some(moved) = moved.flatten() {
                s.shifts.moved = Some(moved);
            }
            if s.shifts.sum > s.cls {
                s.cls = s.shifts.sum;
                s.shifted = s.shifts.moved.clone();
            }
        });
    }
}

fn send_cls() {
    let Some((value, shifted)) = SEEN.with_borrow(|s| s.painted.then(|| (s.cls, s.shifted.clone()))) else { return };
    let details = Object::new();
    clipped(&details, "shifted", shifted.as_deref(), 120);
    report(Name::Cls, value, details);
}

fn interaction_count() -> f64 {
    let counted = field(&performance(), "interactionCount").as_f64();
    counted.unwrap_or_else(|| SEEN.with_borrow(|s| s.ids.map_or(0.0, |(low, high)| (high - low) / 7.0 + 1.0)))
}

fn take_events(entries: Array) {
    for entry in entries.iter() {
        let event = Event {
            id: num(&entry, "interactionId"),
            start: num(&entry, "startTime"),
            duration: num(&entry, "duration"),
            processing_start: num(&entry, "processingStart"),
            processing_end: num(&entry, "processingEnd"),
            key: field(&entry, "name").as_string().is_some_and(|n| n.starts_with("key")),
        };
        SEEN.with_borrow_mut(|s| {
            if let Some(interaction) = s.inp.add(&event)
                && interaction.target.is_none()
            {
                interaction.target = selector(&field(&entry, "target"))
                    .or_else(|| field(&entry, "targetSelector").as_string().filter(|t| !t.is_empty()));
            }
        });
    }
}

/// The script the long animation frames blame: the one that ran longest during the interaction.
fn blamed(frames: &[JsValue], from: f64, to: f64) -> Option<String> {
    let mut first = None;
    let mut longest = (0.0, None);
    for frame in frames {
        let start = num(frame, "startTime");
        if start + num(frame, "duration") < from || start > to {
            continue;
        }
        let Ok(scripts) = field(frame, "scripts").dyn_into::<Array>() else { continue };
        for script in scripts.iter() {
            let source = || field(&script, "sourceURL").as_string();
            first = first.or_else(source);
            let ran = num(&script, "startTime") + num(&script, "duration") - from.max(num(&script, "startTime"));
            if ran > longest.0 {
                longest = (ran, source());
            }
        }
    }
    longest.1.filter(|s| !s.is_empty()).or(first)
}

fn send_inp() {
    let count = interaction_count();
    let found = SEEN.with_borrow(|s| {
        let count = count - s.base;
        let Some(worst) = s.inp.p98(count) else {
            // A restored page that was used and had nothing slow reports the least there is.
            let restored = METRICS.with_borrow(|all| all[Name::Inp as usize].restored);
            return (restored && count > 0.0).then_some((8.0, [0.0, 0.0, 8.0], None, None));
        };
        let phases = s.inp.phases(worst)?;
        let script = blamed(&s.frames, worst.start, worst.start + phases[0] + phases[1]);
        Some((worst.duration, phases, worst.target.clone(), script))
    });
    let Some((value, [input, processing, presentation], target, script)) = found else { return };
    let details = Object::new();
    millis(&details, "inputDelay", input);
    millis(&details, "processingDuration", processing);
    millis(&details, "presentationDelay", presentation);
    clipped(&details, "target", target.as_deref(), 120);
    clipped(&details, "script", script.as_deref(), 200);
    report(Name::Inp, value, details);
}

/// Whether a back/forward navigation came from the cache, and if not, what kept it out (Chromium only, for hits and
/// misses alike, so that the rate is of one population).
fn bfcache() {
    let kind = field(&field(&window(), "PerformanceNavigationTiming"), "prototype");
    if !Reflect::has(&kind, &"notRestoredReasons".into()).unwrap_or(false) {
        return;
    }
    let _ = window_event_listener_untyped("pageshow", |event| {
        if event.unchecked_into::<PageTransitionEvent>().persisted() {
            send("BFCACHE", 1.0, "good", "restored", "back-forward", &Object::new());
        }
    });
    let page = entries_by_type("navigation").get(0);
    if field(&page, "type").as_string().as_deref() != Some("back_forward") {
        return;
    }
    let listed: Array = field(&field(&page, "notRestoredReasons"), "reasons").dyn_into().unwrap_or_default();
    let reasons = Array::new();
    for reason in listed.iter().filter_map(|r| r.as_string().or_else(|| field(&r, "reason").as_string())) {
        let reason = JsValue::from(reason);
        if !reasons.includes(&reason, 0) {
            reasons.push(&reason);
        }
    }
    reasons.sort();
    let details = Object::new();
    let reasons = String::from(reasons.join(","));
    clipped(&details, "reasons", Some(if reasons.is_empty() { "unknown" } else { &reasons }), 200);
    send("BFCACHE", 0.0, "poor", "not-restored", "back-forward", &details);
}

/// Runs `then` once two frames have been drawn.
fn after_paint(then: impl FnOnce() + 'static) {
    request_animation_frame(move || request_animation_frame(then));
}

pub fn attach() {
    bfcache();
    renew(false);
    let hidden = entries_by_type("visibility-state").iter().find(|e| {
        field(e, "name").as_string().as_deref() == Some("hidden") && num(e, "startTime") >= activation_start()
    });
    let first = hidden.map(|e| num(&e, "startTime"));
    HIDDEN_AT.set(first.unwrap_or(if visible() { f64::INFINITY } else { 0.0 }));

    observe("paint", None, |entries| {
        for entry in entries.iter() {
            let start = num(&entry, "startTime");
            if field(&entry, "name").as_string().as_deref() == Some("first-contentful-paint") && start < HIDDEN_AT.get()
            {
                SEEN.with_borrow_mut(|s| s.painted = true);
                report(Name::Fcp, (start - activation_start()).max(0.0), Object::new());
            }
        }
    });
    let shifts = observe("layout-shift", None, take_shifts);
    let lcp = observe("largest-contentful-paint", None, take_lcp);
    let interactions =
        Reflect::has(&field(&field(&window(), "PerformanceEventTiming"), "prototype"), &"interactionId".into())
            .unwrap_or(false);
    let events = interactions
        .then(|| {
            if field(&performance(), "interactionCount").is_undefined() {
                observe("event", Some(0.0), |entries| {
                    SEEN.with_borrow_mut(|s| {
                        for id in entries.iter().map(|e| num(&e, "interactionId")).filter(|id| *id > 0.0) {
                            let (low, high) = s.ids.unwrap_or((id, id));
                            s.ids = Some((low.min(id), high.max(id)));
                        }
                    });
                });
            }
            observe("long-animation-frame", None, |entries| {
                SEEN.with_borrow_mut(|s| {
                    s.frames.extend(entries.iter());
                    // Those of the candidate, and enough of the latest.
                    let worst: Vec<f64> = s.inp.longest.iter().map(|i| i.start).collect();
                    let keep = s.frames.len().saturating_sub(10);
                    let mut at = 0;
                    s.frames.retain(|frame| {
                        at += 1;
                        let start = num(frame, "startTime");
                        let end = start + num(frame, "duration");
                        at > keep || worst.iter().any(|w| (start..=end).contains(w))
                    });
                });
            });
            observe("first-input", None, take_events);
            observe("event", Some(40.0), take_events)
        })
        .flatten();

    let lcp_final = {
        let lcp = lcp.clone();
        move || {
            if !SEEN.with_borrow_mut(|s| std::mem::replace(&mut s.lcp_done, true)) {
                if let Some(observer) = &lcp {
                    take_lcp(observer.take_records().unchecked_into());
                    observer.disconnect();
                }
                send_lcp();
            }
        }
    };
    // LCP is over at the first key or click.
    for kind in ["keydown", "click"] {
        let lcp_final = lcp_final.clone();
        listen(&window(), kind, true, move |event| {
            if event.is_trusted() {
                let lcp_final = lcp_final.clone();
                super::when_idle(move || lcp_final.clone()());
            }
        });
    }
    listen(&document(), "visibilitychange", true, move |event| {
        if visible() {
            return;
        }
        if HIDDEN_AT.get().is_infinite() {
            HIDDEN_AT.set(event.time_stamp());
        }
        lcp_final();
        if let Some(observer) = &shifts {
            take_shifts(observer.take_records().unchecked_into());
        }
        send_cls();
        if let Some(observer) = &events {
            take_events(observer.take_records().unchecked_into());
            send_inp();
        }
    });

    if document().ready_state() == "complete" {
        set_timeout(send_ttfb, std::time::Duration::ZERO);
    } else {
        let _ = window_event_listener_untyped("load", |_| set_timeout(send_ttfb, std::time::Duration::ZERO));
    }

    listen(&window(), "pageshow", true, |event| {
        let at = event.time_stamp();
        if !event.unchecked_into::<PageTransitionEvent>().persisted() {
            return;
        }
        renew(true);
        HIDDEN_AT.set(if visible() { f64::INFINITY } else { 0.0 });
        let count = interaction_count();
        SEEN.with_borrow_mut(|s| {
            s.shifts = Shifts::default();
            (s.cls, s.shifted) = (0.0, None);
            s.inp = Interactions::default();
            s.base = count;
        });
        report(Name::Ttfb, 0.0, Object::new());
        after_paint(move || {
            report(Name::Fcp, now() - at, Object::new());
            report(Name::Lcp, now() - at, Object::new());
        });
    });
}
