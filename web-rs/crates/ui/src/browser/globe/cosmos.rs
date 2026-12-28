//! Opening the globe is a supernova and closing it a black hole at the dock (`components/shell/globe-cosmos.ts`, whose
//! timeline and cost globe-nav.css's parts share). Web Animations on transform, scale, rotate and opacity only; the
//! parts are made for the move and removed after it. Under Still there is neither.

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Animation, Element, HtmlElement};

use super::fixed;
use crate::browser::dom::{all, set_style};
use crate::browser::motion::{Play, animate, motion_still};
use crate::globe::cosmos::{BITS, FALL_MS, HOLE_LIFE_MS, MOTES, Rng, bit, home_angle, mote};

const PASTELS: [&str; 6] = [
    "var(--pastel-lilac)",
    "var(--pastel-rose)",
    "var(--pastel-peach)",
    "var(--pastel-sky)",
    "var(--pastel-mint)",
    "var(--pastel-cream)",
];
const OUT: &str = "cubic-bezier(0.1, 0.7, 0.2, 1)";
const IN: &str = "cubic-bezier(0.55, 0, 0.9, 0.4)";

fn part(parent: &Element, class: &str) -> Option<HtmlElement> {
    let el: HtmlElement = document().create_element("span").ok()?.unchecked_into();
    el.set_class_name(class);
    parent.append_child(&el).ok()?;
    Some(el)
}

fn remove_old(parent: &Element, selector: &str) {
    for old in all::<Element>(parent, selector) {
        old.remove();
    }
}

fn sky(class: &str) -> Option<HtmlElement> {
    let el: HtmlElement = document().create_element("span").ok()?.unchecked_into();
    el.set_class_name(class);
    let _ = el.set_attribute("aria-hidden", "true");
    Some(el)
}

/// The planet itself: the drawn body and the first paint under it.
fn planet(ball: &Element) -> Vec<HtmlElement> {
    all(ball, ":scope > canvas, :scope > .globe-nav__first")
}

fn seed(add: u32) -> Rng {
    Rng::new((js_sys::Date::now() as u64 & 0xffff) as u32 + add)
}

fn timed(ms: f64, delay: f64, easing: &'static str) -> Play {
    Play { ms, delay, easing, fill: "both", pseudo: None }
}

fn bit_part(sky: &Element, width: f64, height: f64, i: usize) -> Option<HtmlElement> {
    let el = part(sky, "globe-cosmos__bit")?;
    for (name, size) in [("width", width), ("height", height)] {
        let mut percent = fixed(size, 3);
        percent.push('%');
        set_style(&el, name, Some(&percent));
    }
    set_style(&el, "background", Some(PASTELS[i % PASTELS.len()]));
    Some(el)
}

/// `translate(calc(-50% + Xcqi), calc(-50% + Ycqi)) scale(S)`.
fn flung(x: f64, y: f64, scale: &str) -> String {
    ["translate(calc(-50% + ", &fixed(x, 3), "cqi), calc(-50% + ", &fixed(y, 3), "cqi)) scale(", scale, ")"].concat()
}

/// The planet gathers, then the blast throws it out past its size and it settles.
pub fn supernova(ball: &Element) {
    if motion_still() {
        return;
    }
    remove_old(ball, ".globe-cosmos");
    let Some(sky) = sky("globe-cosmos globe-cosmos--nova") else { return };
    if ball.append_child(&sky).is_err() {
        return;
    }
    let mut last = 0.0_f64;
    let mut play = |el: &Element, frames: &[&[(&str, &str)]], how: Play| {
        last = last.max(how.ms + how.delay);
        animate(el, frames, how);
    };
    if let Some(flash) = part(&sky, "globe-cosmos__flash") {
        play(
            &flash,
            &[
                &[("opacity", "0"), ("transform", "scale(0.15)")],
                &[("opacity", "1"), ("transform", "scale(0.75)"), ("offset", "0.22")],
                &[("opacity", "0"), ("transform", "scale(1.25)")],
            ],
            timed(1000.0, 140.0, OUT),
        );
    }
    for (class, to, delay, ms) in [
        ("globe-cosmos__shock", "scale(3.3)", 190.0, 900.0),
        ("globe-cosmos__shock globe-cosmos__shock--2", "scale(2.5)", 300.0, 1000.0),
    ] {
        if let Some(ring) = part(&sky, class) {
            play(
                &ring,
                &[
                    &[("opacity", "0"), ("transform", "scale(0.7)")],
                    &[("opacity", "0.95"), ("transform", "scale(1)"), ("offset", "0.12")],
                    &[("opacity", "0"), ("transform", to)],
                ],
                timed(ms, delay, OUT),
            );
        }
    }
    let mut rng = seed(7);
    for i in 0..BITS {
        let b = bit(&mut rng);
        let Some(el) = bit_part(&sky, b.size, b.size, i) else { continue };
        let near = flung(b.x * 0.18, b.y * 0.18, "1");
        let far = flung(b.x, b.y, "0.35");
        play(
            &el,
            &[
                &[("opacity", "0"), ("transform", "translate(-50%, -50%) scale(1)")],
                &[("opacity", "1"), ("transform", &near), ("offset", "0.1")],
                &[("opacity", "0"), ("transform", &far)],
            ],
            timed(b.ms, b.delay, OUT),
        );
    }
    for body in planet(ball) {
        animate(
            &body,
            &[
                &[("scale", "1"), ("opacity", "1")],
                &[("scale", "0.58"), ("opacity", "0.85"), ("offset", "0.2")],
                &[("scale", "1.07"), ("opacity", "1"), ("offset", "0.62")],
                &[("scale", "1"), ("opacity", "1")],
            ],
            Play { ms: 820.0, easing: "ease-in-out", ..Play::default() },
        );
    }
    set_timeout(move || sky.remove(), Duration::from_millis(last as u64 + 50));
}

/// A hole in progress, for an opening to stop.
pub struct Hole {
    root: HtmlElement,
    sky: HtmlElement,
    anims: Vec<Animation>,
    timers: [Option<TimeoutHandle>; 3],
}

impl Hole {
    pub fn cancel(self) {
        for timer in self.timers.into_iter().flatten() {
            timer.clear();
        }
        set_style(&self.root, "--globe-dur", None);
        set_style(&self.root, "--globe-ease", None);
        for anim in self.anims {
            anim.cancel();
        }
        self.sky.remove();
    }
}

/// The open ball's translate: its offset from the dock.
fn translate(ball: &Element) -> (f64, f64) {
    let transform = window()
        .get_computed_style(ball)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("transform").ok())
        .unwrap_or_default();
    // `matrix(a, b, c, d, e, f)`, or `none`.
    let values: Vec<f64> = transform
        .strip_prefix("matrix(")
        .unwrap_or_default()
        .trim_end_matches(')')
        .split(',')
        .map(js_sys::parse_float)
        .collect();
    match values[..] {
        [.., x, y] => (x, y),
        _ => (0.0, 0.0),
    }
}

/// The hole opens at the dock, and the open planet falls home into it, stretched along the line and thinned across it.
/// The hole closes on a point and the planet grows back out. Call before closing, while the ball still stands open.
pub fn black_hole(ball: &HtmlElement, root: &HtmlElement) -> Option<Hole> {
    if motion_still() {
        return None;
    }
    let (tx, ty) = translate(ball);
    let angle = home_angle(tx, ty);
    let (turn, back) = (fixed(angle, 3), fixed(-angle, 3));
    let along = |scale: &str| ["rotate(", &turn, "deg) scale(", scale, ") rotate(", &back, "deg)"].concat();

    // The hole stands where the ball rests: a sibling of the ball in the dock, on the ball's untransformed box.
    if let Some(dock) = ball.parent_element() {
        remove_old(&dock, ":scope > .globe-cosmos");
    }
    remove_old(ball, ".globe-cosmos");
    let sky = sky("globe-cosmos globe-cosmos--hole")?;
    set_style(&sky, "inset", Some("auto"));
    for (name, value) in [
        ("left", ball.offset_left()),
        ("top", ball.offset_top()),
        ("width", ball.offset_width()),
        ("height", ball.offset_height()),
    ] {
        let mut px = fixed(f64::from(value), 0);
        px.push_str("px");
        set_style(&sky, name, Some(&px));
    }
    ball.after_with_node_1(&sky).ok()?;

    let mut anims = Vec::with_capacity(MOTES + 8);
    let life = |easing| timed(HOLE_LIFE_MS, 0.0, easing);
    if let Some(disc) = part(&sky, "globe-cosmos__disc") {
        anims.push(animate(
            &disc,
            &[
                &[("opacity", "0"), ("rotate", "0deg"), ("scale", "0.2")],
                &[("opacity", "1"), ("rotate", "260deg"), ("scale", "1.2"), ("offset", "0.34")],
                &[("opacity", "1"), ("rotate", "560deg"), ("scale", "1"), ("offset", "0.62")],
                &[("opacity", "0"), ("rotate", "760deg"), ("scale", "0.04")],
            ],
            life("linear"),
        ));
    }
    if let Some(core) = part(&sky, "globe-cosmos__core") {
        anims.push(animate(
            &core,
            &[
                &[("scale", "0")],
                &[("scale", "0.95"), ("offset", "0.3")],
                &[("scale", "0.9"), ("offset", "0.64")],
                &[("scale", "0")],
            ],
            life("ease-in-out"),
        ));
    }
    let mut rng = seed(11);
    for i in 0..MOTES {
        let m = mote(&mut rng);
        let Some(el) = bit_part(&sky, m.width, m.height, i) else { continue };
        let at = |k: f64, scale| {
            let (x, y) = m.at(k);
            flung(x, y, scale)
        };
        anims.push(animate(
            &el,
            &[
                &[("opacity", "0"), ("transform", &at(0.0, "1"))],
                &[("opacity", "1"), ("transform", &at(0.35, "1")), ("offset", "0.3")],
                &[("opacity", "1"), ("transform", &at(0.8, "0.7")), ("offset", "0.8")],
                &[("opacity", "0"), ("transform", &at(1.0, "0.2"))],
            ],
            timed(m.ms, m.delay, IN),
        ));
    }

    // The ordinary close move, re-timed to accelerate into the hole. The pins ride the same variables.
    let mut fall = fixed(FALL_MS, 0);
    fall.push_str("ms");
    set_style(root, "--globe-dur", Some(&fall));
    set_style(root, "--globe-ease", Some(IN));
    let restore = {
        let root = root.clone();
        move || {
            set_style(&root, "--globe-dur", None);
            set_style(&root, "--globe-ease", None);
        }
    };

    let bodies = planet(ball);
    let falls: Vec<Animation> = bodies
        .iter()
        .map(|body| {
            animate(
                body,
                &[
                    &[("transform", &along("1, 1")), ("opacity", "1")],
                    &[("transform", &along("1.22, 0.86")), ("opacity", "1"), ("offset", "0.45")],
                    &[("transform", &along("1.9, 0.42")), ("opacity", "1"), ("offset", "0.82")],
                    &[("transform", &along("0.4, 0.04")), ("opacity", "0")],
                ],
                timed(FALL_MS, 0.0, IN),
            )
        })
        .collect();
    let pins = root.query_selector(".globe-nav__pins").ok().flatten().map(|pins| {
        animate(
            &pins,
            &[&[("scale", "1"), ("opacity", "1")], &[("scale", "0"), ("opacity", "0")]],
            timed(FALL_MS * 0.7, 0.0, IN),
        )
    });
    let held: Vec<Animation> = falls.iter().chain(&pins).cloned().collect();
    anims.extend(held.iter().cloned());

    // Out of the point again: once the hole has closed on it, the planet grows back on the dock.
    let regrow = move || {
        for anim in &held {
            anim.cancel();
        }
        for body in &bodies {
            animate(
                body,
                &[
                    &[("scale", "0.02"), ("rotate", "-120deg"), ("opacity", "0")],
                    &[("scale", "1.08"), ("rotate", "0deg"), ("opacity", "1"), ("offset", "0.7")],
                    &[("scale", "1"), ("rotate", "0deg"), ("opacity", "1")],
                ],
                Play { ms: 460.0, easing: OUT, ..Play::default() },
            );
        }
    };
    let done = {
        let sky = sky.clone();
        let anims = anims.clone();
        move || {
            for anim in &anims {
                anim.cancel();
            }
            sky.remove();
        }
    };
    let after = |then: Box<dyn FnOnce()>, ms: f64| set_timeout_with_handle(then, Duration::from_millis(ms as u64)).ok();
    let timers = [
        after(Box::new(restore), FALL_MS + 60.0),
        after(Box::new(regrow), HOLE_LIFE_MS * 0.8),
        after(Box::new(done), HOLE_LIFE_MS + 40.0),
    ];
    Some(Hole { root: root.clone(), sky, anims, timers })
}
