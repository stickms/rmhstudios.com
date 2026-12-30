//! What moves and is chosen on a course page (`CoursePage.tsx`, `Specimen.tsx`): the bite, the breathing outline, the
//! bath dial filled by the scroll, and the month looked at again.

use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::Rc;

use brand::{all, document, every, observe, on, one, passive, set_attr, still, window, within};
use wasm_bindgen::prelude::*;
use web_sys::Element;

use super::menu::{seen, tier, tiers};
use crate::organic::{num, rng};

/// `lobedPath` of `specimen.ts`, round the origin: the sphere's outline at the phase `t`.
fn lobed_path(seed: u32, radius: f64, t: f64, n: u32, amp: f64) -> String {
    let mut r = rng(seed ^ 0x51ed);
    let oct = [(3.0, 0.036, 0.31), (5.0, 0.022, -0.23), (8.0, 0.013, 0.47), (13.0, 0.007, -0.61)]
        .map(|(k, a, v)| (k, a * amp, v, r.next() * PI * 2.0));
    let mut points = Vec::with_capacity(n as usize);
    for i in 0..n {
        let tooth = (r.next() * 2.0 - 1.0) * 0.004 * amp;
        let th = f64::from(i) / f64::from(n) * PI * 2.0;
        let f = oct.iter().fold(1.0 + tooth, |f, &(k, a, v, p)| f + a * (k * th + p + v * t).sin());
        points.push(format!("{} {}", num(th.cos() * radius * f, 100.0), num(th.sin() * radius * f, 100.0)));
    }
    format!("M{}Z", points.join("L"))
}

/// The breath: about one every five and a half seconds, redrawn 15 times a second while the sphere is on screen.
fn breathe(specimen: &Element) {
    let Some(skin) = within(specimen, ".rp-skin").into_iter().next() else { return };
    let Some(body) = skin.parent_element() else { return };
    let core = within(specimen, ".rp-core").into_iter().next();
    let Some(seed) = specimen.get_attribute("data-seed").and_then(|s| s.parse::<u32>().ok()) else { return };
    let radius = 400.0 * 0.62 / 2.0;
    let draw = {
        let (skin, core) = (skin.clone(), core.clone());
        move |t: f64, core_t: f64| {
            set_attr(&skin, "d", Some(&lobed_path(seed, radius, t, 160, 1.0)));
            if let Some(core) = &core {
                set_attr(core, "d", Some(&lobed_path(seed ^ 0x5bd1, radius - 4.0, core_t, 140, 1.1)));
            }
        }
    };
    {
        let (draw, body) = (draw.clone(), body.clone());
        tiers(move |tier| {
            if tier == "still" {
                draw(0.0, 0.0);
                set_attr(&body, "transform", None);
            }
        });
    }
    let on_screen = seen(specimen);
    let mut clock = 0.0_f64;
    every(66, move || {
        if !on_screen.get() || document().hidden() || tier() == "still" {
            return;
        }
        clock += 0.066;
        let t = clock * 0.55;
        draw(t, t + 0.4);
        set_attr(&body, "transform", Some(&format!("scale({:.4})", 1.0 + 0.018 * (clock * 1.14).sin())));
    });
}

fn bite() {
    let Some(button) = one(".rc-bite") else { return };
    let target = button.clone();
    on(&target, "click", move |_| {
        let bitten = button.get_attribute("aria-pressed").as_deref() != Some("true");
        let said = if bitten { "true" } else { "false" };
        set_attr(&button, "aria-pressed", Some(said));
        let word = button.get_attribute(if bitten { "data-back" } else { "data-bite" });
        for label in within(&button, ".rc-bite-label") {
            label.set_text_content(word.as_deref());
        }
        if let Some(note) = one(".rp-bite-note") {
            let words = note.get_attribute(if bitten { "data-bitten" } else { "data-intact" });
            note.set_text_content(words.as_deref());
        }
        for specimen in all(".rp-specimen") {
            set_attr(&specimen, "data-bitten", Some(said));
            for skin in within(&specimen, ".rp-skin") {
                set_attr(&skin, "stroke-dasharray", Some(if bitten { "86 14" } else { "100 0" }));
            }
        }
    });
}

/// m:ss
fn clock(seconds: f64) -> String {
    format!("{}:{:02}", (seconds / 60.0).floor(), (seconds % 60.0).round())
}

/// The dial fills as it is scrolled past, its clock counting the seconds up. Under Still it stays full.
fn dial() {
    let Some(dial) = one(".rp-ring") else { return };
    let sec: f64 = dial.get_attribute("data-sec").and_then(|s| s.parse().ok()).unwrap_or_default();
    if sec == 0.0 || still() {
        return;
    }
    let paint = {
        let dial = dial.clone();
        move |share: Option<f64>| {
            let p = share.unwrap_or_else(|| {
                let top = dial.get_bounding_client_rect().top();
                let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
                ((height - top) / (height * 0.75)).clamp(0.0, 1.0)
            });
            for ring in within(&dial, "path[pathLength]") {
                set_attr(&ring, "stroke-dashoffset", Some(&(1.0 - p).to_string()));
            }
            for label in within(&dial, ".rp-ring-n") {
                label.set_text_content(Some(&clock(sec * p)));
            }
        }
    };
    let visible = Rc::new(Cell::new(false));
    {
        let (visible, paint) = (visible.clone(), paint.clone());
        observe(std::slice::from_ref(&dial), "0px", move |_, on_screen| {
            visible.set(on_screen);
            if on_screen && !still() {
                paint(None);
            }
        });
    }
    {
        let paint = paint.clone();
        passive(&window(), "scroll", move |_| {
            if visible.get() && !still() {
                paint(None);
            }
        });
    }
    tiers(move |tier| {
        if tier == "still" {
            paint(Some(1.0));
        }
    });
}

/// The month in Stockholm, 1 to 12.
fn stockholm_month() -> Option<u32> {
    let options = js_sys::Object::new();
    for (key, value) in [("timeZone", "Europe/Stockholm"), ("month", "numeric")] {
        let _ = js_sys::Reflect::set(&options, &JsValue::from_str(key), &JsValue::from_str(value));
    }
    let now = js_sys::Date::new_0();
    String::from(now.to_locale_date_string("en-US", &options)).parse().ok()
}

/// The page may have been drawn, or left open, in another month.
fn season() {
    let Some(said) = one(".rc-now") else { return };
    let drawn = said.get_attribute("data-month").and_then(|m| m.parse::<u32>().ok());
    let Some(month) = stockholm_month() else { return };
    if drawn == Some(month) || !(1..=12).contains(&month) {
        return;
    }
    let at = month as usize - 1;
    if let Some(words) = said.get_attribute("data-seasons").and_then(|all| all.split('\n').nth(at).map(str::to_owned)) {
        said.set_text_content(Some(&words));
    }
    for (i, item) in all(".rc-months > li").iter().enumerate() {
        set_attr(item, "data-now", Some(if i == at { "true" } else { "false" }));
        if i == at {
            set_attr(&said, "data-in", item.get_attribute("data-on").as_deref());
        }
    }
}

pub fn attach() {
    let Some(page) = one(".rp-page.rc") else { return };
    let specimen = one(".rp-specimen");
    bite();
    dial();
    season();
    if let Some(specimen) = &specimen {
        breathe(specimen);
    }
    tiers(move |tier| {
        set_attr(&page, "data-tier", Some(tier));
        if let Some(specimen) = &specimen {
            set_attr(specimen, "data-tier", Some(tier));
        }
    });
}
