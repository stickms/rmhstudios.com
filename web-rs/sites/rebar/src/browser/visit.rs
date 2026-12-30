//! What moves on `/rebar-rutabaga/visit`: the sign, the Stockholm clock, the sunset and the season kept current, the
//! sections' motion at rest only while they are on screen, and the chevrons marching to the door.

#[path = "../data/hours.rs"]
#[allow(dead_code)]
mod hours;
#[path = "../data/visit_sun.rs"]
#[allow(dead_code)]
mod visit_sun;
#[path = "../data/visit_way.rs"]
#[allow(dead_code)]
mod visit_way;

use wasm_bindgen::prelude::*;
use web_sys::Element;

use super::kitchen::{on_motion_change, tier};
use hours::{Status, clock_text, day_of_week, status_at, stockholm_now};
use visit_sun::{SIGN_WORDS, Season, coming_sunset, season_at, sign_for, sunset_tonight};

pub fn attach() {
    let Some(root) = brand::one(".rp-p-visit") else { return };
    brand::observe(&brand::within(&root, ".rv-sec"), "80px", |section, seen| {
        brand::set_attr(&section, "data-live", seen.then_some("true"));
    });
    march(&root);
    show(&root);
    brand::every(30_000, move || show(&root));
}

fn first(root: &Element, selector: &str) -> Option<Element> {
    root.query_selector(selector).ok().flatten()
}

fn say(element: Option<Element>, words: &str) {
    if let Some(element) = element
        && element.text_content().as_deref() != Some(words)
    {
        element.set_text_content(Some(words));
    }
}

/// The sign, the clock, the sunset and the season for the reader's clock, in the words the server left.
fn show(root: &Element) {
    let now = js_sys::Date::now() as i64;
    let attr = |element: &Element, name: &str| element.get_attribute(name).unwrap_or_default();
    let words = attr(root, "data-words");
    let words: Vec<&str> = words.split('\u{1f}').collect();
    let days = attr(root, "data-days");

    let status = status_at(now);
    let sign = sign_for(status);
    let fill = |name: &str, time: Option<u32>| {
        let at = SIGN_WORDS.iter().position(|w| *w == name);
        let mut out = at.and_then(|i| words.get(i)).map_or_else(String::new, |w| (*w).to_owned());
        if let Some(day) = sign.day {
            out = out.replace("{{day}}", days.split('|').nth(day_of_week(day) as usize).unwrap_or(""));
        }
        if let Some(min) = time {
            out = out.replace("{{time}}", &clock_text(min));
        }
        out
    };
    say(first(root, ".rv-sign-main"), &fill(sign.main, sign.main_time));
    say(first(root, ".rv-sign-sub"), &fill(sign.sub, sign.sub_time));
    let lit = matches!(status, Status::Doors { .. } | Status::Seating { .. });
    if let Some(lamp) = first(root, ".rv-lamp") {
        brand::set_attr(&lamp, "data-lit", Some(if lit { "true" } else { "false" }));
    }
    let clock = attr(root, "data-clock").replace("{{time}}", &clock_text(stockholm_now(now).min));
    say(first(root, ".rv-sign .rv-stamp"), &clock);

    let sunset = sunset_tonight(now);
    say(first(root, ".rv-sunset"), &sunset.map_or_else(|| "—".to_owned(), |s| clock_text(s.min)));
    if let (Some(s), Some(tonight)) = (sunset, first(root, ".rv-tonight")) {
        let line = attr(&tonight, if s.before_doors >= 0 { "data-before" } else { "data-after" });
        say(first(&tonight, ".rv-sun-l"), &line.replace("{{n}}", &s.before_doors.abs().to_string()));
    }

    let season = season_at(now);
    for (balloon, s) in brand::within(root, ".rv-balloon").into_iter().zip(Season::ALL) {
        let current = s == season;
        brand::set_attr(&balloon, "data-now", Some(if current { "true" } else { "false" }));
        let badge = first(&balloon, ".rv-now");
        match badge {
            Some(badge) if !current => badge.remove(),
            None if current => {
                if let (Some(heading), Ok(badge)) =
                    (first(&balloon, ".rv-balloon-h"), brand::document().create_element("span"))
                {
                    badge.set_class_name("rv-now");
                    badge.set_text_content(Some(&attr(root, "data-now-word")));
                    let _ = heading.append_child(&badge);
                }
            }
            _ => {}
        }
        let time = coming_sunset(now, s).map_or_else(String::new, |x| clock_text(x.min));
        say(first(&balloon, ".rv-balloon-sun"), &attr(&balloon, "data-line").replace("{{time}}", &time));
    }
}

// ── the chevrons ─────────────────────────────────────────────────────────

/// The route from the side street to the door, in plan units. `pages/visit.rs` has the same.
const ROUTE: [(f64, f64); 11] = [
    (671.0, 46.0),
    (667.0, 140.0),
    (673.0, 240.0),
    (668.0, 340.0),
    (664.0, 438.0),
    (612.0, 452.0),
    (540.0, 446.0),
    (470.0, 454.0),
    (416.0, 448.0),
    (409.0, 400.0),
    (414.0, 342.0),
];
const CHEV_GAP: f64 = 34.0;
/// Route units a second the chevrons march.
const CHEV_SPEED: f64 = 26.0;

struct Segment {
    at: f64,
    len: f64,
    deg: f64,
    a: (f64, f64),
    b: (f64, f64),
}

fn segments() -> Vec<Segment> {
    let mut at = 0.0;
    ROUTE
        .windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            let deg = (b.1 - a.1).atan2(b.0 - a.0) * 180.0 / std::f64::consts::PI;
            let segment = Segment { at, len, deg, a, b };
            at += len;
            segment
        })
        .collect()
}

fn keyframe(x: f64, y: f64, deg: f64, offset: f64) -> js_sys::Object {
    let frame = js_sys::Object::new();
    let transform = format!("translate({x:.2}px, {y:.2}px) rotate({deg:.2}deg)");
    let _ = js_sys::Reflect::set(&frame, &"offset".into(), &offset.into());
    let _ = js_sys::Reflect::set(&frame, &"transform".into(), &transform.into());
    frame
}

/// Chevron `i`'s walk: from its place to the next chevron's, turning sharply at any corner on the way.
fn keyframes(segments: &[Segment], i: usize) -> js_sys::Array {
    let from = i as f64 * CHEV_GAP;
    let to = from + CHEV_GAP;
    let frames = js_sys::Array::new();
    let place = |s: f64, offset: f64| {
        let Some(seg) = segments.iter().find(|g| s <= g.at + g.len).or_else(|| segments.last()) else { return };
        let f = ((s - seg.at) / seg.len).min(1.0);
        let x = seg.a.0 + (seg.b.0 - seg.a.0) * f;
        let y = seg.a.1 + (seg.b.1 - seg.a.1) * f;
        frames.push(&keyframe(x, y, seg.deg, offset));
    };
    place(from, 0.0);
    for pair in segments.windows(2) {
        let (last, next) = (&pair[0], &pair[1]);
        if next.at <= from || next.at >= to {
            continue;
        }
        let offset = (next.at - from) / CHEV_GAP;
        frames.push(&keyframe(next.a.0, next.a.1, last.deg, offset));
        frames.push(&keyframe(next.a.0, next.a.1, next.deg, offset));
    }
    place(to, 1.0);
    frames
}

/// `element.animate(frames, { duration, iterations: Infinity, easing: 'linear' })`, and the animation it made.
fn animate(element: &Element, frames: &js_sys::Array) -> Option<JsValue> {
    let options = js_sys::Object::new();
    let set = |key: &str, value: JsValue| {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value);
    };
    set("duration", (CHEV_GAP / CHEV_SPEED * 1000.0).into());
    set("iterations", f64::INFINITY.into());
    set("easing", "linear".into());
    let run: js_sys::Function = js_sys::Reflect::get(element, &"animate".into()).ok()?.dyn_into().ok()?;
    run.call2(element, frames, &options).ok()
}

fn cancel(animation: &JsValue) {
    let found = js_sys::Reflect::get(animation, &"cancel".into()).ok();
    if let Some(run) = found.and_then(|f| f.dyn_into::<js_sys::Function>().ok()) {
        let _ = run.call0(animation);
    }
}

/// The chevrons march on the compositor on the full tier: one looping animation each. Lite and Still keep them where
/// they stand.
fn march(root: &Element) {
    let chevrons = brand::within(root, ".rv-march .rv-chev");
    let mut running: Vec<JsValue> = Vec::new();
    let mut apply = move || {
        running.drain(..).for_each(|animation| cancel(&animation));
        if tier() != "full" {
            return;
        }
        let segments = segments();
        running.extend(chevrons.iter().enumerate().filter_map(|(i, c)| animate(c, &keyframes(&segments, i))));
    };
    apply();
    on_motion_change(apply);
}
