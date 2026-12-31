//! What moves or is chosen on `/rebar-rutabaga`: the boil of the blobs, the stretch with the scroll, the almanac's
//! clock, the trolley over the rail, and the live hall (`panorama.rs`).

mod panorama;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use brand::{document, every, html, on, one, set_attr, window, within};
use wasm_bindgen::JsCast;
use web_sys::{Element, IntersectionObserver};

use super::shell::organic::{Blob, blob_path};
use super::shell::{self, Tier, hours, intl, on_tier, tier, watcher};

#[path = "../data/home_almanac.rs"]
#[allow(dead_code)]
mod home_almanac;

use home_almanac::{Tonight, daylight_at, moon_at, season_at, tonight_at};
use hours::{Closure, DOORS_MIN, SEATING_START_MIN, Ymd, clock_text, day_of_week, stockholm_now};

/* ── the almanac ── */

fn filled(text: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(text.to_string(), |text, (name, value)| text.replace(&format!("{{{{{name}}}}}"), value))
}

/// Replaces the words of an element, leaving what is in it besides text (a glyph before, a note's mark after).
fn say(element: &Element, words: &str) {
    let nodes = element.child_nodes();
    let nodes: Vec<web_sys::Node> = (0..nodes.length()).filter_map(|i| nodes.item(i)).collect();
    // text, and the comments the server puts between two texts
    let mut at: Option<web_sys::Node> = None;
    let mut old = Vec::new();
    for node in nodes {
        if node.dyn_ref::<Element>().is_some() {
            if !old.is_empty() {
                at = Some(node);
                break;
            }
        } else {
            old.push(node);
        }
    }
    let span: web_sys::Node = match document().create_element("span") {
        Ok(span) => span.into(),
        Err(_) => return,
    };
    // (a text node of the new words, made without asking web-sys for `createTextNode`)
    span.set_text_content(Some(words));
    let Some(text) = span.first_child() else { return };
    let _ = element.insert_before(&text, at.as_ref());
    for node in old {
        let _ = element.remove_child(&node);
    }
}

fn almanac() {
    let Some(aside) = one(".ix-almanac") else { return };
    let tick = move || {
        let now = js_sys::Date::now() as i64;
        let lang = html().get_attribute("lang").unwrap_or_default();
        let lang = lang.split('-').next().unwrap_or("en").to_string();
        let word = |name: &str| aside.get_attribute(&format!("data-w-{name}")).unwrap_or_default();
        let date = |day: Ymd| intl::day_name_plain(&lang, day_of_week(day), day.d, day.m);
        let slip = |selector: &str| within(&aside, selector).into_iter().next();
        if let Some(element) = slip(".ix-alm-date") {
            element.set_text_content(Some(&date(stockholm_now(now).date())));
        }
        let [d1, d2] = DOORS_MIN.map(clock_text);
        let [s1, s2] = SEATING_START_MIN.map(clock_text);
        let closed = |why: &str, next: Ymd| {
            let next = date(next);
            ("◇", format!("{} {}", word(why), filled(&word("next"), &[("next", &next), ("d1", &d1)])))
        };
        let (glyph, line) = match tonight_at(now) {
            Tonight::Service(phase) => {
                let head = filled(&word("open"), &[("d1", &d1), ("d2", &d2), ("s1", &s1), ("s2", &s2)]);
                ("◆", format!("{head} {}", word(phase)))
            }
            Tonight::Private(next) => closed("private", next),
            Tonight::Closed(reason, next) => closed(
                match reason {
                    Some(Closure::Winter) => "winter-shut",
                    Some(Closure::July) => "july-shut",
                    Some(Closure::Midsummer) => "midsummer-shut",
                    None => "weekday-shut",
                },
                next,
            ),
        };
        if let Some(element) = slip(".ix-stamp p") {
            if let Some(mark) = within(&element, ".ix-glyph").first() {
                mark.set_text_content(Some(&format!("{glyph} ")));
            }
            say(&element, &line);
        }
        let season = season_at(now);
        if let Some(element) = slip(".ix-slip-b p") {
            let key = if season.days_to_next == 0 { "season-today" } else { "season-line" };
            let line = filled(
                &word(key),
                &[
                    ("season", &word(season.season)),
                    ("days", &season.days_to_next.to_string()),
                    ("next", &word(season.next)),
                ],
            );
            say(&element, &line);
        }
        let (minutes, change) = daylight_at(now);
        if let Some(element) = slip(".ix-slip-c p") {
            let line = filled(
                &word("daylight-line"),
                &[("h", &(minutes / 60).to_string()), ("m", &(minutes % 60).to_string())],
            );
            let more = match change {
                c if c > 0 => filled(&word("daylight-more"), &[("n", &c.to_string())]),
                c if c < 0 => filled(&word("daylight-less"), &[("n", &(-c).to_string())]),
                _ => word("daylight-same"),
            };
            say(&element, &format!("{line} {more}"));
        }
        let moon = moon_at(now);
        if let Some(element) = slip(".ix-slip-d p") {
            let line = filled(&word("moon-line"), &[("lit", &moon.lit.to_string()), ("phase", &word(moon.phase))]);
            say(&element, &line);
        }
    };
    tick();
    every(60_000, tick);
}

/* ── the boil and the stretch (`useCabinetMotion`) ── */

struct Morph {
    path: Element,
    /// The drawn element whose visibility decides whether the path boils.
    host: Element,
    seed: u32,
    r: f64,
    rough: f64,
    spikes: f64,
    speed: f64,
}

fn morph(path: Element) -> Option<Morph> {
    let data = path.get_attribute("data-blob")?;
    let mut parts = data.split(' ').map(str::parse::<f64>);
    let mut next = || parts.next()?.ok();
    let (seed, r, rough, spikes, speed) = (next()? as u32, next()?, next()?, next()?, next()?);
    let host = path.closest("svg").ok().flatten().unwrap_or_else(|| path.clone());
    Some(Morph { path, host, seed, r, rough, spikes, speed })
}

#[derive(Default)]
struct Cabinet {
    /// Indices of the morphs whose hosts are on screen.
    shown: HashSet<usize>,
    stretch: Vec<Element>,
    scroll_y: f64,
    v: f64,
    said: f64,
    boil_at: f64,
    turn: usize,
}

fn style_var(element: &Element, name: &str, value: Option<&str>) {
    let value_of: &wasm_bindgen::JsValue = element.as_ref();
    let style = shell::get(value_of, "style");
    match value {
        Some(value) => shell::call(&style, "setProperty", &[name.into(), value.into()]),
        None => shell::call(&style, "removeProperty", &[name.into()]),
    };
}

fn unstretch(element: &Element) {
    style_var(element, "--ix-v", None);
    style_var(element, "--ix-va", None);
}

fn cabinet(page: Element) {
    let morphs: Rc<Vec<Morph>> = Rc::new(within(&page, "[data-blob]").into_iter().filter_map(morph).collect());
    let state: Rc<RefCell<Cabinet>> = Rc::new(RefCell::new(Cabinet { boil_at: -1.0, ..Cabinet::default() }));
    let observer: Rc<RefCell<Option<IntersectionObserver>>> = Rc::default();

    // Only what is on screen is rewritten: the outlines that boil and the layers that stretch.
    let (watched, shared, listed, root) = (observer, state.clone(), morphs.clone(), page.clone());
    on_tier(move |tier| {
        if let Some(old) = watched.borrow_mut().take() {
            old.disconnect();
        }
        {
            let mut state = shared.borrow_mut();
            state.shown.clear();
            for element in state.stretch.drain(..) {
                unstretch(&element);
            }
        }
        if tier != Tier::Full {
            return;
        }
        let (shared, hosts) = (shared.clone(), listed.clone());
        let Some(io) = watcher("120px", move |element, seen| {
            let mut state = shared.borrow_mut();
            for (at, morph) in hosts.iter().enumerate() {
                if morph.host == element {
                    if seen {
                        state.shown.insert(at);
                    } else {
                        state.shown.remove(&at);
                    }
                }
            }
            if !element.class_list().contains("ix-stretch") {
                return;
            }
            let at = state.stretch.iter().position(|e| *e == element);
            match (seen, at) {
                (true, None) => state.stretch.push(element),
                (false, at) => {
                    if let Some(at) = at {
                        state.stretch.remove(at);
                    }
                    unstretch(&element);
                }
                _ => {}
            }
        }) else {
            return;
        };
        for morph in listed.iter() {
            io.observe(&morph.host);
        }
        for element in within(&root, ".ix-stretch") {
            if !listed.iter().any(|m| m.host == element) {
                io.observe(&element);
            }
        }
        *watched.borrow_mut() = Some(io);
    });

    let still = state.clone();
    shell::live_loop(
        &page,
        Some(10.0),
        true,
        move || {
            for element in &still.borrow().stretch {
                unstretch(element);
            }
        },
        move |seconds, dt| {
            if tier() != Tier::Full {
                return false;
            }
            let mut s = state.borrow_mut();
            // scroll speed, smoothed: a brisk flick reads about 1
            let y = window().scroll_y().unwrap_or(0.0);
            let raw = if dt > 0.0 { (y - s.scroll_y) / dt / 2400.0 } else { 0.0 };
            s.scroll_y = y;
            s.v += (raw.clamp(-1.0, 1.0) - s.v) * (dt * 6.0).min(1.0);
            if s.v.abs() < 0.004 {
                s.v = 0.0;
            }
            if (s.v - s.said).abs() > 0.02 || (s.v == 0.0 && s.said != 0.0) {
                s.said = s.v;
                let v = format!("{:.2}", s.v);
                let va = format!("{:.2}", s.v.abs());
                for element in &s.stretch {
                    style_var(element, "--ix-v", Some(&v));
                    style_var(element, "--ix-va", Some(&va));
                }
            }
            let settling = s.v != 0.0 || s.said != 0.0;
            // boil ten times a second (React has a worker for it), two outlines a tick taking turns, and not mid-flick
            if (seconds - s.boil_at < 0.75 / 10.0 && seconds >= s.boil_at) || s.v.abs() > 0.01 {
                return settling;
            }
            s.boil_at = seconds;
            let mut due: Vec<usize> = s.shown.iter().copied().collect();
            due.sort_unstable();
            for i in 0..due.len().min(2) {
                let m = &morphs[due[(s.turn + i) % due.len()]];
                let d = blob_path(Blob {
                    seed: m.seed,
                    cx: 50.0,
                    cy: 50.0,
                    r: m.r,
                    roughness: m.rough,
                    spikes: m.spikes,
                    t: seconds * m.speed,
                    ..Default::default()
                });
                set_attr(&m.path, "d", Some(&d));
            }
            s.turn = (s.turn + 2) % due.len().max(1);
            settling
        },
    );
}

/// The trolley rides to the course under the pointer or the focus.
fn rail() {
    let Some(track) = one(".ix-rail-track") else { return };
    let at = Rc::new(Cell::new(3_usize));
    for (i, hang) in within(&track, ".ix-hang").into_iter().enumerate() {
        for name in ["mouseenter", "focusin"] {
            let (track, at) = (track.clone(), at.clone());
            on(&hang, name, move |_| {
                if at.replace(i) != i {
                    style_var(&track, "--at", Some(&i.to_string()));
                }
            });
        }
    }
}

pub fn attach() {
    let Some(page) = one(".rp-p-index") else { return };
    almanac();
    rail();
    cabinet(page);
    panorama::attach();
}
