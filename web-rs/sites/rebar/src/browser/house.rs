//! What moves or is chosen on `/rebar-rutabaga/house`: the ride along the rail where the browser has no scroll
//! timelines, the arrow buttons and keys, the loads that swing and flutter with the scroll, the years that lean into
//! it, and the slider over the two halls. The colour fields' morph is the stylesheet's.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use web_sys::{
    Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent, ScrollBehavior, ScrollToOptions,
};

use super::kitchen::{on_motion_change, tier};

const PIN: &str = "(min-width: 900px)";
/// The bays of the rail: the number of stops the ride makes.
const BAYS: f64 = 15.0;
/// Spring constants of the swinging plate: stiffness and damping, per second; the largest swing in degrees.
const SWING_K: f64 = 38.0;
const SWING_C: f64 = 5.5;
const SWING_MAX: f64 = 7.0;

#[derive(Clone)]
struct Ride {
    tall: HtmlElement,
    stage: HtmlElement,
    track: Element,
}

fn scroll_y() -> f64 {
    brand::window().scroll_y().unwrap_or(0.0)
}

fn style_of(element: &Element, name: &str) -> String {
    brand::window()
        .get_computed_style(element)
        .ok()
        .flatten()
        .and_then(|style| style.get_property_value(name).ok())
        .unwrap_or_default()
}

fn pinned() -> bool {
    brand::matches(PIN) && !brand::still()
}

impl Ride {
    /// Where the ride starts and how long it is, in page pixels.
    fn range(&self) -> (f64, f64) {
        let top = self.tall.get_bounding_client_rect().top() + scroll_y();
        let nav = style_of(&self.stage, "inset-block-start").trim_end_matches("px").parse::<f64>().unwrap_or(0.0);
        (top - nav, f64::from(self.tall.offset_height() - self.stage.offset_height()).max(1.0))
    }

    fn bays(&self) -> Vec<Element> {
        brand::within(&self.track, ".rp-bay")
    }

    /// The distance of a bay along the track over the distance the track can move.
    fn bay_progress(&self, bay: &Element) -> f64 {
        let Some(bays) = self.track.first_element_child() else { return 0.0 };
        let (b, l) = (bay.get_bounding_client_rect(), bays.get_bounding_client_rect());
        let from =
            if style_of(&self.track, "direction") == "rtl" { l.right() - b.right() } else { b.left() - l.left() };
        let max = f64::from(bays.scroll_width() - self.track.client_width());
        if max > 0.0 { (from / max).clamp(0.0, 1.0) } else { 0.0 }
    }

    fn scroll_to(&self, bay: &Element, smooth: bool) {
        let (start, length) = self.range();
        // The ride holds still on each bay between its two keyframes, so aim for the middle of the hold.
        let along = self
            .bays()
            .iter()
            .position(|b| b == bay)
            .map_or_else(|| self.bay_progress(bay), |i| i as f64 / (BAYS - 1.0));
        let to = ScrollToOptions::new();
        to.set_top(start + along * length);
        to.set_behavior(if smooth && !brand::still() { ScrollBehavior::Smooth } else { ScrollBehavior::Auto });
        brand::window().scroll_to_with_scroll_to_options(&to);
    }

    fn step(&self, direction: i32) {
        let (start, length) = self.range();
        let at = ((scroll_y() - start) / length * (BAYS - 1.0)).round();
        let next = (at + f64::from(direction)).clamp(0.0, BAYS - 1.0) as usize;
        if let Some(bay) = self.bays().get(next) {
            self.scroll_to(bay, true);
        }
    }
}

pub fn attach() {
    let Some(root) = brand::one(".rp-p-house") else { return };
    let part = |selector: &str| brand::within(&root, selector).into_iter().next();
    let html_part = |selector: &str| part(selector).and_then(|e| e.dyn_into::<HtmlElement>().ok());
    wipe(&root);
    let (Some(tall), Some(stage), Some(track)) = (html_part(".rp-tall"), html_part(".rp-stage"), part(".rp-track"))
    else {
        return;
    };
    let ride = Ride { tall, stage, track };
    controls(&root, &ride);
    drive(&ride);
    swing(&root, &ride);
}

/// The hall's slider.
fn wipe(root: &Element) {
    let Some(input) = brand::within(root, ".rp-wipe input").into_iter().next() else { return };
    let Ok(input) = input.dyn_into::<HtmlInputElement>() else { return };
    let Some(picture) = brand::within(root, ".rp-wipe-img").into_iter().next() else { return };
    let Ok(picture) = picture.dyn_into::<HtmlElement>() else { return };
    let words = input.get_attribute("data-value").unwrap_or_default();
    let slider = input.clone();
    brand::on(&input, "input", move |_| {
        let at = slider.value().parse::<i32>().unwrap_or(50);
        let _ = picture.style().set_property("--wipe", &format!("{at}%"));
        brand::set_attr(&slider, "aria-valuetext", Some(&words.replace("{{pct}}", &(100 - at).to_string())));
    });
}

/// The arrow buttons, the Left and Right keys, and bringing a focused bay along.
fn controls(root: &Element, ride: &Ride) {
    for (button, direction) in brand::within(root, ".rp-controls .rp-ctl").into_iter().zip([-1, 1]) {
        let ride = ride.clone();
        brand::on(&button, "click", move |_| ride.step(direction));
    }
    let r = ride.clone();
    brand::on(&ride.track, "keydown", move |event: Event| {
        let own = event.target().is_some_and(|t| t.dyn_ref::<Element>() == Some(&r.track));
        let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
        if !own || !pinned() {
            return;
        }
        let forward = if style_of(&r.track, "direction") == "rtl" { -1 } else { 1 };
        match key.key().as_str() {
            "ArrowRight" => r.step(forward),
            "ArrowLeft" => r.step(-forward),
            _ => return,
        }
        event.prevent_default();
    });
    // Tabbing to a control in a bay the ride has not reached brings that bay along.
    let r = ride.clone();
    brand::on(&ride.track, "focusin", move |event: Event| {
        if !pinned() {
            return;
        }
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let Some(bay) = target.and_then(|t| t.closest(".rp-bay").ok().flatten()) else { return };
        let Some(i) = r.bays().iter().position(|b| *b == bay) else { return };
        let (start, length) = r.range();
        let at = (scroll_y() - start) / length;
        if (at - i as f64 / (BAYS - 1.0)).abs() > 0.5 / (BAYS - 1.0) {
            r.scroll_to(&bay, false);
        }
    });
}

/// The ride without scroll timelines: a passive scroll listener sets the paused keyframes' delay (the track, the
/// flood, the pile, the progress line).
fn drive(ride: &Ride) {
    if web_sys::css::supports("animation-timeline: view()").unwrap_or(false) {
        return;
    }
    let mut driven: Vec<HtmlElement> = Vec::new();
    let first = ride.track.first_element_child();
    let parts = first
        .into_iter()
        .chain([Element::from(ride.stage.clone())])
        .chain(brand::within(&ride.stage, ".rp-prog > span"))
        .chain(brand::within(&ride.stage, ".rph-pile > span"));
    driven.extend(parts.filter_map(|e| e.dyn_into::<HtmlElement>().ok()));
    let r = ride.clone();
    let run = Rc::new(move || {
        if !pinned() {
            return;
        }
        let (start, length) = r.range();
        let along = ((scroll_y() - start) / length).clamp(0.0, 1.0);
        for element in &driven {
            let _ = element.style().set_property("animation-delay", &format!("{}s", -along));
        }
    });
    brand::set_attr(&ride.stage, "data-ride", Some("js"));
    run();
    brand::passive(&brand::window(), "scroll", move |_| run());
}

/// One plate's spring and the loop's clock.
#[derive(Default)]
struct Swing {
    angle: f64,
    velocity: f64,
    /// The smoothed scroll speed, in pixels a second.
    speed: f64,
    last_y: Option<f64>,
    lean: f64,
    shown: String,
    clock: f64,
    last: Option<f64>,
    frame: bool,
    on_screen: bool,
    settling: bool,
    scroll_until: f64,
}

struct Loads {
    loads: Vec<HtmlElement>,
    plates: Vec<HtmlElement>,
    years: Vec<HtmlElement>,
}

fn now_ms() -> f64 {
    brand::window().performance().map_or_else(js_sys::Date::now, |p| p.now())
}

/// The paper flutter of plate `i` at clock `t` seconds while the page scrolls at `speed`.
fn flutter(t: f64, i: usize, speed: f64) -> f64 {
    let amp = 0.5 + (speed.abs() / 2500.0).min(1.0);
    let i = i as f64;
    amp * (0.6 * (t * 2.3 + i * 1.7).sin() + 0.4 * (t * 5.1 + i * 0.9).sin())
}

/// One drawing; `true` while it is still settling.
fn tick(s: &mut Swing, parts: &Loads, dt: f64) -> bool {
    let y = scroll_y();
    let before = s.last_y.unwrap_or(y);
    let v = if dt > 0.0 { (y - before) / dt } else { 0.0 };
    s.last_y = Some(y);
    s.speed += (v - s.speed) * (dt * 10.0).min(1.0);
    let target =
        if s.speed.abs() > 6.0 { (-s.speed * 0.9 * 0.0042).clamp(-SWING_MAX, SWING_MAX) } else { 0.0 };
    let steps = (dt / (1.0 / 120.0)).ceil().max(1.0);
    for _ in 0..steps as u32 {
        let h = dt / steps;
        s.velocity += (SWING_K * (target - s.angle) - SWING_C * s.velocity) * h;
        s.angle += s.velocity * h;
    }
    // The properties do not inherit, so a write restyles one element; at rest the angle settles and writes stop.
    let full = tier() == "full";
    let angle = format!("{:.2}deg", s.angle);
    let moving = angle != s.shown || s.speed.abs() > 6.0;
    if moving {
        for (i, load) in parts.loads.iter().enumerate() {
            let _ = load.style().set_property("--swing", &angle);
            if full {
                let flut = format!("{:.2}deg", flutter(s.clock, i, s.speed));
                let _ = parts.plates[i].style().set_property("--flut", &flut);
            }
        }
        s.shown = angle;
    }
    let lean = (-s.speed * 0.006).clamp(-9.0, 9.0);
    if (lean - s.lean).abs() > 0.05 {
        s.lean = lean;
        for year in &parts.years {
            let _ = year.style().set_property("--lean", &format!("{lean:.2}deg"));
        }
    }
    moving || s.speed.abs() > 0.5 || s.lean.abs() > 0.05
}

/// Asks for a frame if the loop has something to do: it runs while the page scrolls or the plates settle, and only
/// while the stage can be seen and motion is allowed.
fn wake(state: &Rc<RefCell<Swing>>, parts: &Rc<Loads>) {
    {
        let mut s = state.borrow_mut();
        let hot = s.settling || now_ms() < s.scroll_until;
        if s.frame || !s.on_screen || !hot || brand::still() || brand::document().hidden() {
            if !s.frame {
                s.last = None;
            }
            return;
        }
        s.frame = true;
    }
    let (state, parts) = (state.clone(), parts.clone());
    brand::frame(move |at| {
        {
            let mut s = state.borrow_mut();
            s.frame = false;
            if !s.on_screen || brand::still() {
                s.last = None;
                return;
            }
            let seconds = at / 1000.0;
            // a long sleep counts as a tenth of a second, so the spring never jumps
            let dt = s.last.map_or(0.0, |last| (seconds - last).min(0.1));
            let gap = if tier() == "lite" { 1.0 / 20.0 } else { 0.0 };
            if dt == 0.0 || dt >= gap {
                s.last = Some(seconds);
                s.clock += dt;
                s.settling = tick(&mut s, &parts, dt);
            }
        }
        wake(&state, &parts);
    });
}

/// The swing, the flutter and the lean, and the page's motion tier.
fn swing(root: &Element, ride: &Ride) {
    let html = |elements: Vec<Element>| {
        elements.into_iter().filter_map(|e| e.dyn_into::<HtmlElement>().ok()).collect::<Vec<_>>()
    };
    let loads = html(brand::within(&ride.stage, ".rp-load"));
    let plates = loads
        .iter()
        .map(|load| {
            let plate = brand::within(load, ".rp-plate").into_iter().next();
            plate.and_then(|p| p.dyn_into::<HtmlElement>().ok()).unwrap_or_else(|| load.clone())
        })
        .collect();
    let parts = Rc::new(Loads { plates, years: html(brand::within(&ride.stage, ".rph-year")), loads });
    let state = Rc::new(RefCell::new(Swing::default()));
    let still = Rc::new(Cell::new(false));

    let apply = {
        let (root, state, parts, still) = (root.clone(), state.clone(), parts.clone(), still.clone());
        Rc::new(move || {
            brand::set_attr(&root, "data-tier", Some(tier()));
            still.set(brand::still());
            if still.get() {
                // back to the still pose
                {
                    let mut s = state.borrow_mut();
                    *s = Swing { on_screen: s.on_screen, frame: s.frame, clock: s.clock, ..Swing::default() };
                }
                for load in &parts.loads {
                    let _ = load.style().remove_property("--swing");
                }
                for plate in &parts.plates {
                    let _ = plate.style().remove_property("--flut");
                }
                for year in &parts.years {
                    let _ = year.style().remove_property("--lean");
                }
            } else {
                state.borrow_mut().settling = true;
                wake(&state, &parts);
            }
        })
    };
    apply();
    {
        let apply = apply.clone();
        on_motion_change(move || apply());
    }
    {
        let (state, parts) = (state.clone(), parts.clone());
        brand::observe(&[Element::from(ride.stage.clone())], "120px", move |_, seen| {
            {
                let mut s = state.borrow_mut();
                s.on_screen = seen;
                // one tick on arrival, so the loads are drawn for where the page is now
                s.settling = seen;
            }
            wake(&state, &parts);
        });
    }
    {
        let (state, parts) = (state.clone(), parts.clone());
        brand::passive(&brand::window(), "scroll", move |_| {
            state.borrow_mut().scroll_until = now_ms() + 160.0;
            wake(&state, &parts);
        });
    }
    brand::on(&brand::document(), "visibilitychange", move |_| wake(&state, &parts));
}
