//! What moves or is chosen on `/rebar-rutabaga/private-dining`: the room, the number of guests and the occasion lay the
//! page again from the `<template data-rpd-state>` of the choice; a section far from the window holds still; and on the
//! full motion tier the table tops boil slowly.

use std::cell::Cell;
use std::rc::Rc;

use brand::{document, every, observe, on, set_attr, within};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

// The same outlines as the server's, for the places the script adds.
use crate::organic::{Blob, Star, Torn, Wobble, blob_path, starburst_css, starburst_path, torn_rect_path, wobble_line};

const SVG_NS: &str = "http://www.w3.org/2000/svg";
const TOP_SPEED: f64 = 0.04;

fn first(root: &Element, selector: &str) -> Option<Element> {
    root.query_selector(selector).ok().flatten()
}

/// Writes words only when they differ, so a live region says only what changed.
fn say(root: &Element, selector: &str, words: &str) {
    if let Some(element) = first(root, selector)
        && element.text_content().as_deref() != Some(words)
    {
        element.set_text_content(Some(words));
    }
}

fn make(name: &str, attributes: &[(&str, &str)]) -> Option<Element> {
    let element = document().create_element_ns(Some(SVG_NS), name).ok()?;
    for (key, value) in attributes {
        set_attr(&element, key, Some(value));
    }
    Some(element)
}

fn html(name: &str, class: &str) -> Option<Element> {
    let element = document().create_element(name).ok()?;
    set_attr(&element, "class", Some(class));
    Some(element)
}

fn path(class: &str, d: &str) -> Option<Element> {
    make("path", &[("d", d), ("class", class)])
}

fn blob(seed: u32, cx: f64, cy: f64, r: f64, roughness: f64, spikes: f64, aspect: f64) -> String {
    blob_path(Blob { seed, cx, cy, r, roughness, spikes, aspect, points: 96, t: 0.0 })
}

fn line(seed: u32, from: (f64, f64), to: (f64, f64), amp: f64, step: f64) -> String {
    wobble_line(Wobble { seed, x1: from.0, y1: from.1, x2: to.0, y2: to.1, amp: Some(amp), step: Some(step), t: 0.0 })
}

fn glass(i: u32, side: &str) -> String {
    blob(4000 + i * 5, 38.0, if side == "-1" { -3.0 } else { 3.0 }, 5.5, 0.32, 0.12, 1.0)
}

/// One place setting.
fn place(i: u32, side: &str) -> Option<Element> {
    let group = make("g", &[("class", "rp-place")])?;
    let land = make("g", &[("class", "rpd-land")])?;
    let inner = make("g", &[("class", "rp-place-in")])?;
    let cutlery = line(4500 + i, (-28.0, -15.0), (-28.0, 15.0), 1.6, 2.0)
        + &line(4600 + i, (28.0, -17.0), (28.0, 17.0), 1.6, 2.0);
    for part in [
        path("rp-charger", &blob(3000 + i * 7, 0.0, 0.0, 17.7, 0.24, 0.08, 1.0)),
        path("rp-dish", &blob(3500 + i * 11, 0.0, 0.0, 11.5, 0.3, 0.06, 1.08)),
        path("rp-glass", &glass(i, side)),
        path("rp-cutlery", &cutlery),
    ] {
        let part = part?;
        let _ = inner.append_child(&part);
    }
    let _ = land.append_child(&inner);
    let _ = group.append_child(&land);
    Some(group)
}

fn candle(j: u32) -> Option<Element> {
    let group = make("g", &[("class", "rp-candle")])?;
    for part in [
        path("rp-halo", &blob(5000 + j * 3, 0.0, -2.0, 13.0, 0.34, 0.1, 1.0)),
        path("rp-flame", &blob(5100 + j * 3, 0.0, -2.0, 6.0, 0.3, 0.08, 0.6)),
        path("rpd-wick", &line(5200 + j, (0.0, 4.0), (0.0, -1.0), 0.6, 1.0)),
    ] {
        let part = part?;
        let _ = group.append_child(&part);
    }
    Some(group)
}

/// The places and candles of a choice. A setting already there keeps its element, so the stylesheet moves it.
fn lay(svg: &Element, places: &str, candles: &str, scale: &str) {
    let mut there = within(svg, ".rp-place").into_iter();
    let before = first(svg, ".rp-candle");
    for (spot, i) in places.split(';').zip(0_u32..) {
        let mut parts = spot.split(',');
        let (Some(x), Some(y), Some(side)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let element = match there.next() {
            Some(element) => {
                if let Some(cup) = first(&element, ".rp-glass") {
                    set_attr(&cup, "d", Some(&glass(i, side)));
                }
                element
            }
            None => {
                let Some(element) = place(i, side) else { continue };
                let _ = svg.insert_before(&element, before.as_ref().map(AsRef::as_ref));
                element
            }
        };
        let style = format!("transform:translate({x}px, {y}px) scale({scale});--i:{i}");
        set_attr(&element, "style", Some(&style));
    }
    there.for_each(|element| element.remove());

    let mut there = within(svg, ".rp-candle").into_iter();
    for (spot, j) in candles.split(';').zip(0_u32..) {
        let Some((x, y)) = spot.split_once(',') else { continue };
        let element = match there.next() {
            Some(element) => element,
            None => {
                let Some(element) = candle(j) else { continue };
                let _ = svg.append_child(&element);
                element
            }
        };
        set_attr(&element, "style", Some(&format!("transform:translate({x}px, {y}px);--i:{j}")));
    }
    there.for_each(|element| element.remove());
}

/// The mark and the stamp on the chosen room.
fn mark_rooms(root: &Element, mode: &str) {
    let laid = first(root, ".rp-opts").and_then(|e| e.get_attribute("data-laid")).unwrap_or_default();
    for (label, k) in within(root, ".rp-opt").into_iter().zip(0_u32..) {
        let chosen = first(&label, "input").and_then(|e| e.get_attribute("value")).as_deref() == Some(mode);
        set_attr(&label, "data-on", Some(if chosen { "true" } else { "false" }));
        let dot = first(&label, ".rpd-mark-dot");
        let stamp = first(&label, ".rpd-stamp");
        if !chosen {
            if let Some(dot) = dot {
                dot.remove();
            }
            if let Some(stamp) = stamp {
                stamp.remove();
            }
            continue;
        }
        if dot.is_none()
            && let Some(mark) = first(&label, ".rp-opt-mark")
        {
            let star = Star { seed: 70 + k, cx: 20.0, cy: 20.0, r: 9.0, rays: 9, inner: 0.5, ..Default::default() };
            if let Some(dot) = path("rpd-mark-dot", &starburst_path(star)) {
                let _ = mark.append_child(&dot);
            }
        }
        if stamp.is_none()
            && let Some(stamp) = html("span", "rp-opt-on rpd-stamp")
            && let Some(ring) = html("span", "rpd-stamp-ring")
            && let Some(words) = html("span", "rpd-stamp-words")
        {
            set_attr(&stamp, "aria-hidden", Some("true"));
            let star = Star { seed: 80 + k, rays: 22, inner: 0.86, jitter: 0.12, ..Default::default() };
            set_attr(&ring, "style", Some(&format!("clip-path:{}", starburst_css(star))));
            words.set_text_content(Some(&laid));
            let _ = stamp.append_child(&ring);
            let _ = stamp.append_child(&words);
            let body = first(&label, ".rp-opt-body");
            let _ = label.insert_before(&stamp, body.as_ref().map(AsRef::as_ref));
        }
    }
}

/// The fewest and most guests of a room (`data/dining.rs`).
fn limits(mode: &str) -> (i64, i64) {
    if mode == "patterns" { (6, 10) } else { (14, 22) }
}

/// Lays the page for a room and a number of guests.
fn show(root: &Element, mode: &str, guests: i64) {
    let Some(state) = first(root, &format!("template[data-rpd-state='{mode}-{guests}']")) else { return };
    let of = |name: &str| state.get_attribute(name).unwrap_or_default();
    let shop = mode == "patterns";
    if let Some(svg) = first(root, ".rp-scape") {
        set_attr(&svg, "viewBox", Some(if shop { "30 100 660 236" } else { "0 0 720 380" }));
        set_attr(&svg, "data-mode", Some(mode));
        set_attr(&svg, "aria-label", Some(&of("data-label")));
        // The shop's tables, the hall's, then the ruler under the long table.
        for (group, k) in within(&svg, ".rp-tables, .rp-ruler").into_iter().zip(0..) {
            set_attr(&group, "data-on", Some(if (k != 1) == shop { "true" } else { "false" }));
        }
        lay(&svg, &of("data-places"), &of("data-candles"), if shop { "1.15" } else { "0.62" });
    }
    let (min, max) = limits(mode);
    for button in within(root, ".rp-step-btn") {
        let off = match button.get_attribute("data-step").as_deref() {
            Some("-1") => guests <= min,
            _ => guests >= max,
        };
        set_attr(&button, "disabled", off.then_some(""));
    }
    let number = guests.to_string();
    say(root, ".rp-count bdi", &number);
    say(root, ".rp-out-k", &of("data-total-label"));
    say(root, ".rp-total bdi", &of("data-total"));
    say(root, ".rp-out-row bdi", &of("data-deposit"));
    say(root, ".rp-outputs > p:last-child > span:last-child", &of("data-rule"));
    if let Some(seat) = first(root, ".rpd-seat") {
        set_attr(&seat, "data-seating", Some(mode));
    }
    say(root, ".rpd-seat-body", &of("data-seat"));
    mark_rooms(root, mode);
    if let Some(card) = first(root, ".rpd-card") {
        set_attr(&card, "data-guests", Some(&number));
    }
    say(root, ".rpd-card-title", &of("data-card-title"));
    for times in within(root, ".rpd-card-times bdi") {
        times.set_text_content(Some(&format!("× {guests}")));
    }
    let facts = ["data-plates", "data-pours", "data-rounds", "data-menu", "data-wine", "data-juice"];
    for (value, name) in within(root, ".rpd-card-facts bdi").into_iter().zip(facts) {
        value.set_text_content(Some(&of(name)));
    }
    say(root, ".rpd-card-foot", &of("data-foot"));
    say(root, ".rpd-dep-share", &of("data-share"));
    if let Some(write) = first(root, "a.rpd-write") {
        set_attr(&write, "href", Some(&of("data-mailto")));
    }
}

fn occasion(root: &Element, chosen: &HtmlInputElement) {
    say(root, ".rpd-said-words", &chosen.get_attribute("data-toast").unwrap_or_default());
    say(root, ".rpd-said-who span:last-child", &chosen.get_attribute("data-who").unwrap_or_default());
    for label in within(root, ".rpd-occ-opt") {
        let on = first(&label, "input").is_some_and(|input| input.is_same_node(Some(chosen)));
        set_attr(&label, "data-on", Some(if on { "true" } else { "false" }));
        let Some(name) = first(&label, ".rpd-occ-name") else { continue };
        match first(&name, "span") {
            Some(tick) if !on => tick.remove(),
            None if on => {
                if let Ok(tick) = document().create_element("span") {
                    set_attr(&tick, "aria-hidden", Some("true"));
                    tick.set_text_content(Some("✓ "));
                    let _ = name.insert_before(&tick, name.first_child().as_ref());
                }
            }
            _ => {}
        }
    }
}

fn top_path(i: usize, t: f64) -> String {
    let torn = if i == 0 {
        Torn { seed: 6001, w: 5.4 * 118.0, h: 118.0, tear: Some(7.0), per_side: 70, t }
    } else {
        Torn { seed: 6100 + (i as u32 - 1) * 13, w: 150.0, h: 48.0, tear: Some(4.5), per_side: 42, t }
    };
    torn_rect_path(torn)
}

/// The table tops boil slowly on the full tier, twelve times a second, while the table can be seen.
fn boil(root: &Element, mode: Rc<Cell<&'static str>>) {
    let Some(svg) = first(root, ".rp-scape") else { return };
    let seen = Rc::new(Cell::new(false));
    observe(std::slice::from_ref(&svg), "120px", {
        let seen = seen.clone();
        move |_, on| seen.set(on)
    });
    let tops = within(&svg, ".rpd-top");
    let mut clock = 0.0;
    let mut boiled = false;
    let root = root.clone();
    every(83, move || {
        if brand::still() {
            if boiled {
                boiled = false;
                for (i, top) in tops.iter().enumerate() {
                    set_attr(top, "d", Some(&top_path(i, 0.0)));
                }
            }
            return;
        }
        let full = root.closest(".rr-root[data-rr-tier='full']").ok().flatten().is_some();
        if !full || !seen.get() || document().hidden() {
            return;
        }
        boiled = true;
        clock += 1.0 / 12.0;
        let shop = mode.get() == "patterns";
        for (i, top) in tops.iter().enumerate() {
            // Only the tables on show.
            if (i == 0) == shop {
                // Each table boils at its own offset.
                set_attr(top, "d", Some(&top_path(i, clock * TOP_SPEED + i as f64)));
            }
        }
    });
}

pub fn attach() {
    let Some(root) = brand::one(".rp-p-private") else { return };
    let mode = Rc::new(Cell::new("patterns"));
    let guests = Rc::new(Cell::new(8_i64));

    for input in within(&root, "input[name='rp-room']") {
        let input: HtmlInputElement = input.unchecked_into();
        let choose = {
            let (root, mode, guests, input) = (root.clone(), mode.clone(), guests.clone(), input.clone());
            move || {
                mode.set(if input.value() == "hall" { "hall" } else { "patterns" });
                let (min, max) = limits(mode.get());
                guests.set(guests.get().clamp(min, max));
                show(&root, mode.get(), guests.get());
            }
        };
        // A browser coming back to the page may have kept the other room chosen.
        if input.checked() && input.value() != mode.get() {
            choose();
        }
        on(&input, "change", move |_| choose());
    }
    for button in within(&root, ".rp-step-btn") {
        let step = if button.get_attribute("data-step").as_deref() == Some("-1") { -1 } else { 1 };
        let (root, mode, guests) = (root.clone(), mode.clone(), guests.clone());
        on(&button, "click", move |_| {
            let (min, max) = limits(mode.get());
            guests.set((guests.get() + step).clamp(min, max));
            show(&root, mode.get(), guests.get());
        });
    }
    for input in within(&root, "input[name='rpd-occasion']") {
        let input: HtmlInputElement = input.unchecked_into();
        if input.checked() {
            occasion(&root, &input);
        }
        let (root, chosen) = (root.clone(), input.clone());
        on(&input, "change", move |_| occasion(&root, &chosen));
    }
    // A section more than a screen away pauses its motion.
    observe(&within(&root, ".rpd-sec, .rpd-garland"), "100% 0px", |section, seen| {
        set_attr(&section, "data-idle", (!seen).then_some(""));
    });
    boil(&root, mode);
}
