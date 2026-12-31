//! `Cylinder`: the umbrellas on a ring that drags, throws, drifts and brings the focused one to the front. Narrow
//! screens keep the stacked list.

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, Event, FocusEvent, HtmlElement, MouseEvent, PointerEvent, ResizeObserver, WheelEvent};

use super::{next_frame, reveal};
use crate::browser::dom::{self, all, find};
use crate::browser::{listen, motion};
use crate::calc::brand_pmc::*;

const QUERY: &str = "(min-width: 760px)";
const DEG_PER_PX: f64 = 0.25;
const DEG_PER_WHEEL: f64 = 0.2;
const DRIFT: f64 = 5.0;
const IDLE: f64 = 2600.0;
const SLOP: f64 = 6.0;

#[derive(Clone, Copy)]
struct Tween {
    from: f64,
    to: f64,
    start: f64,
    ms: f64,
    /// Both ends eased, for a face brought round by focus.
    both: bool,
}

#[derive(Default)]
struct State {
    armed: bool,
    running: bool,
    on_screen: bool,
    angle: f64,
    radius: f64,
    cull: f64,
    dir: f64,
    tween: Option<Tween>,
    last_touch: f64,
    pressed: bool,
    hovered: bool,
    focused: bool,
    dragging: bool,
    swallow: bool,
    start_x: f64,
    last_x: f64,
    last_time: f64,
    velocity: f64,
    wheel_speed: f64,
    wheel_time: f64,
    wheel_end: Option<TimeoutHandle>,
}

struct Ring {
    host: HtmlElement,
    list: Element,
    faces: Vec<Element>,
    state: RefCell<State>,
}

fn now() -> f64 {
    window().performance().map(|p| p.now()).unwrap_or_default()
}

impl Ring {
    fn render(&self) {
        let state = self.state.borrow();
        let turn = format!("translateZ({}px) rotateY({}deg)", dom::number(-state.radius), dom::number(state.angle));
        dom::set_style(&self.list, "transform", Some(&turn));
        let count = self.faces.len();
        for (i, face) in self.faces.iter().enumerate() {
            let facing = face_facing(state.angle, i, count, state.dir);
            dom::set_style(face, "--cyl-facing", Some(&dom::number((facing * 1000.0).round() / 1000.0)));
            // Opacity, not visibility: a turned-away face stays focusable.
            let light = if facing <= state.cull { 0.0 } else { face_light(state.angle, i, count, state.dir) };
            dom::set_style(face, "opacity", Some(&dom::number(light)));
        }
    }

    fn measure(&self) {
        let width = self.faces.first().map(|f| f64::from(f.unchecked_ref::<HtmlElement>().offset_width()));
        let Some(width) = width.filter(|w| *w > 0.0) else { return };
        if !self.state.borrow().armed {
            return;
        }
        let radius = ring_radius(width, self.faces.len(), (width * 0.16).round());
        let perspective = dom::parsed(&motion::computed(&self.host, None, "perspective"));
        let perspective = if perspective > 0.0 { perspective } else { 1600.0 };
        {
            let mut state = self.state.borrow_mut();
            state.radius = radius;
            state.cull = radius / (perspective + radius);
        }
        dom::set_style(&self.host, "--cyl-r", Some(&dom::px(radius)));
        self.render();
    }

    fn turn_to(self: &Rc<Self>, to: f64, seconds: f64, both: bool) {
        {
            let mut state = self.state.borrow_mut();
            state.tween = Some(Tween { from: state.angle, to, start: now(), ms: seconds * 1000.0, both });
        }
        self.run();
    }

    fn settle(self: &Rc<Self>) {
        let to = snap_angle(self.state.borrow().angle, self.faces.len());
        self.turn_to(to, 0.6, false);
    }

    fn release(self: &Rc<Self>, velocity: f64) {
        let angle = self.state.borrow().angle;
        let to = throw_target(angle, velocity, self.faces.len());
        self.turn_to(to, throw_duration(angle, to, velocity), false);
    }

    fn touch(&self) {
        self.state.borrow_mut().last_touch = now();
    }

    /// Frames are asked for only while the ring is up and there is something to turn.
    fn run(self: &Rc<Self>) {
        {
            let mut state = self.state.borrow_mut();
            if state.running || !state.armed {
                return;
            }
            state.running = true;
        }
        let ring = self.clone();
        leptos::task::spawn_local(async move {
            let mut last = next_frame().await;
            loop {
                next_frame().await;
                let time = now();
                let delta = (time - last).clamp(0.0, 64.0);
                last = time;
                let draw = {
                    let mut state = ring.state.borrow_mut();
                    if !state.armed || (!state.on_screen && state.tween.is_none()) {
                        state.running = false;
                        break;
                    }
                    if let Some(tween) = state.tween {
                        let p = ((time - tween.start) / tween.ms).clamp(0.0, 1.0);
                        let eased = match tween.both {
                            false => 1.0 - (1.0 - p).powi(4),
                            true if p < 0.5 => 8.0 * p.powi(4),
                            true => 1.0 - 8.0 * (1.0 - p).powi(4),
                        };
                        state.angle = tween.from + (tween.to - tween.from) * eased;
                        if p >= 1.0 {
                            state.tween = None;
                            state.last_touch = time;
                        }
                        true
                    } else if state.pressed
                        || state.hovered
                        || state.focused
                        || state.wheel_end.is_some()
                        || document().hidden()
                        || time - state.last_touch < IDLE
                    {
                        false
                    } else {
                        state.angle -= state.dir * DRIFT * (delta / 1000.0);
                        true
                    }
                };
                if draw {
                    ring.render();
                }
            }
        });
    }

    fn arm(self: &Rc<Self>, on: bool) {
        if self.state.borrow().armed == on {
            return;
        }
        let dir = if motion::computed(&self.host, None, "direction") == "rtl" { -1.0 } else { 1.0 };
        {
            let mut state = self.state.borrow_mut();
            state.armed = on;
            state.dir = dir;
            state.tween = None;
            state.angle = 0.0;
            state.last_touch = now() - IDLE;
        }
        let _ = self.host.class_list().toggle_with_force("is-cylinder", on);
        dom::set_attr(&self.host, "data-cursor", on.then_some("drag"));
        let label = self.host.get_attribute("data-drag");
        dom::set_attr(&self.host, "data-cursor-label", label.as_deref().filter(|_| on));
        if on {
            dom::set_style(&self.host, "--cyl-dir", Some(&dom::number(dir)));
            // A face turned away would never open its shutter.
            for frame in all::<Element>(&self.host, ".ap") {
                let _ = frame.class_list().add_2("ap-armed", "ap-open");
            }
            self.measure();
            self.run();
        } else {
            dom::set_style(&self.host, "--cyl-dir", None);
            dom::set_style(&self.host, "--cyl-r", None);
            dom::set_style(&self.list, "transform", None);
            for face in &self.faces {
                dom::set_style(face, "opacity", None);
                dom::set_style(face, "--cyl-facing", None);
            }
        }
    }

    fn listen(self: &Rc<Self>) {
        let on = |name: &'static str, capture: bool, run: fn(&Rc<Ring>, Event)| {
            let ring = self.clone();
            listen(&self.host, name, capture, move |event| {
                if ring.state.borrow().armed {
                    run(&ring, event);
                }
            });
        };
        on("pointerdown", false, Ring::down);
        on("pointermove", false, Ring::moved);
        on("pointerup", false, Ring::up);
        on("pointercancel", false, Ring::up);
        on("pointerenter", false, |ring, event| {
            if event.dyn_into::<PointerEvent>().is_ok_and(|e| e.pointer_type() == "mouse") {
                let idle = {
                    let mut state = ring.state.borrow_mut();
                    state.hovered = true;
                    !state.pressed && state.tween.is_none()
                };
                if idle {
                    ring.settle();
                }
            }
        });
        on("pointerleave", false, |ring, event| {
            if event.dyn_into::<PointerEvent>().is_ok_and(|e| e.pointer_type() == "mouse") {
                ring.state.borrow_mut().hovered = false;
                ring.touch();
                ring.run();
            }
        });
        on("click", true, |ring, event| {
            if ring.state.borrow().swallow {
                event.prevent_default();
                event.stop_propagation();
            }
        });
        on("wheel", false, Ring::wheel);
        on("focusin", false, |ring, event| {
            ring.state.borrow_mut().focused = true;
            let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            // Only the keyboard steers the ring; a press is the start of a drag or a click.
            if !target.matches(":focus-visible").unwrap_or(false) {
                return;
            }
            let Some(i) = ring.faces.iter().position(|f| f.contains(Some(&target))) else { return };
            let state = ring.state.borrow();
            let to = angle_for_face(state.angle, i, ring.faces.len(), state.dir);
            drop(state);
            ring.turn_to(to, 0.75, true);
        });
        on("focusout", false, |ring, event| {
            let Ok(event) = event.dyn_into::<FocusEvent>() else { return };
            let next = event.related_target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            if !ring.host.contains(next.as_ref()) {
                ring.state.borrow_mut().focused = false;
                ring.touch();
                ring.run();
            }
        });
        on("dragstart", false, |_, event| event.prevent_default());
    }

    fn down(self: &Rc<Self>, event: Event) {
        let Ok(event) = event.dyn_into::<PointerEvent>() else { return };
        if event.pointer_type() == "mouse" && event.button() != 0 {
            return;
        }
        let mut state = self.state.borrow_mut();
        state.pressed = true;
        state.dragging = false;
        state.start_x = f64::from(event.client_x());
        state.last_x = state.start_x;
        state.last_time = event.time_stamp();
        state.velocity = 0.0;
        state.tween = None;
        state.last_touch = now();
    }

    fn moved(self: &Rc<Self>, event: Event) {
        let Ok(event) = event.dyn_into::<PointerEvent>() else { return };
        let x = f64::from(event.client_x());
        {
            let mut state = self.state.borrow_mut();
            if !state.pressed {
                return;
            }
            if !state.dragging {
                if (x - state.start_x).abs() < SLOP {
                    return;
                }
                state.dragging = true;
                state.tween = None;
                let _ = self.host.set_pointer_capture(event.pointer_id());
                let _ = self.host.class_list().add_1("is-dragging");
            }
            let turned = (x - state.last_x) * DEG_PER_PX;
            let seconds = ((event.time_stamp() - state.last_time) / 1000.0).max(0.001);
            state.angle += turned;
            state.velocity = state.velocity * 0.6 + turned / seconds * 0.4;
            state.last_x = x;
            state.last_time = event.time_stamp();
            state.last_touch = now();
        }
        self.render();
    }

    fn up(self: &Rc<Self>, event: Event) {
        let Ok(event) = event.dyn_into::<PointerEvent>() else { return };
        let velocity = {
            let mut state = self.state.borrow_mut();
            if !state.pressed {
                return;
            }
            state.pressed = false;
            let _ = self.host.class_list().remove_1("is-dragging");
            if self.host.has_pointer_capture(event.pointer_id()) {
                let _ = self.host.release_pointer_capture(event.pointer_id());
            }
            if !state.dragging {
                drop(state);
                self.run();
                return;
            }
            state.dragging = false;
            state.swallow = true;
            // A hand that stopped before letting go throws nothing.
            let stopped = event.type_() == "pointercancel" || event.time_stamp() - state.last_time > 90.0;
            if stopped { 0.0 } else { state.velocity }
        };
        let ring = self.clone();
        set_timeout(move || ring.state.borrow_mut().swallow = false, std::time::Duration::from_millis(60));
        self.release(velocity);
    }

    /// A horizontal wheel turns it; a vertical one is left to the page.
    fn wheel(self: &Rc<Self>, event: Event) {
        let Ok(event) = event.dyn_into::<WheelEvent>() else { return };
        if event.delta_x().abs() <= event.delta_y().abs() {
            return;
        }
        let mouse: &MouseEvent = &event;
        mouse.prevent_default();
        let lines = if event.delta_mode() == 1 { 16.0 } else { 1.0 };
        let turned = -event.delta_x() * lines * DEG_PER_WHEEL;
        {
            let mut state = self.state.borrow_mut();
            state.tween = None;
            let seconds = ((event.time_stamp() - state.wheel_time) / 1000.0).max(0.008);
            state.wheel_speed = state.wheel_speed * 0.5 + turned / seconds * 0.5;
            state.wheel_time = event.time_stamp();
            state.angle += turned;
            state.last_touch = now();
            if let Some(timer) = state.wheel_end.take() {
                timer.clear();
            }
        }
        self.render();
        let ring = self.clone();
        let timer = set_timeout_with_handle(
            move || {
                let speed = {
                    let mut state = ring.state.borrow_mut();
                    state.wheel_end = None;
                    std::mem::take(&mut state.wheel_speed)
                };
                ring.release(speed);
            },
            std::time::Duration::from_millis(130),
        );
        self.state.borrow_mut().wheel_end = timer.ok();
    }
}

pub(super) fn attach(root: &Element) {
    let Some(host) = find::<HtmlElement>(root, ".cyl") else { return };
    let Some(list) = find::<Element>(&host, ".cyl-ring") else { return };
    let faces = all::<Element>(&host, ".cyl-face");
    let Some(first) = faces.first().cloned() else { return };
    if faces.len() < 2 {
        return;
    }
    let ring = Rc::new(Ring { host, list, faces, state: RefCell::default() });
    ring.listen();

    let held = ring.clone();
    let resized = Closure::<dyn Fn()>::new(move || held.measure()).into_js_value();
    if let Ok(observer) = ResizeObserver::new(resized.unchecked_ref()) {
        observer.observe(&first);
    }
    let held = ring.clone();
    reveal::watch(&ring.host, move |shown| {
        held.state.borrow_mut().on_screen = shown;
        if shown {
            held.run();
        }
    });
    if let Ok(Some(wide)) = window().match_media(QUERY) {
        let held = ring.clone();
        listen(&wide, "change", false, move |_| held.arm(motion::media(QUERY)));
    }
    ring.arm(motion::media(QUERY));
}
