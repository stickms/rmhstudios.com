//! Binds the physics (`globe::engine`) to the ball: pointer, scroll and keyboard in, the ball's drawn state and the
//! projected pins out (`lib/globe/view.ts`).
//!
//! The loop sleeps when nothing moves: no frame, or one timer to the next ambient tick. The one thing that moves with
//! nobody touching it is the idle drift, a few degrees a second on a low tick, never per frame, and not while the page
//! is hidden or unfocused, the ball is off screen, the reader chose Still, or someone has taken hold. Layout is read on
//! input, never per frame.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::PointerEvent;

use super::{Ref, fixed, open_d, palette, push_fixed, say_lock};
use crate::browser::dom::{set_attr, set_style};
use crate::browser::{chrome, listen, motion, visible};
use crate::globe::dough;
use crate::globe::engine::{Engine, MAX_RIPPLES, k_at};
use crate::globe::fluid::smoothstep;
use crate::globe::gesture::{Kind, Tracker, classify};
use crate::globe::points::place_points;

/// Pointer travel past which a release is a drag, not a click.
const DRAG_SLOP: f64 = 8.0;
/// A press held this long is a hold, not a tap: its click is swallowed too.
const HOLD_MS: f64 = 350.0;
/// The idle drift's tick, for a fine and a coarse pointer.
const DRIFT_HZ: [f64; 2] = [15.0, 7.0];
/// How long the dots take to change size as the globe opens or closes.
const OPEN_MS: f64 = 360.0;
/// Grid (coarse docked, fine open), destination dots and graticule: docked, then open.
const DOTS: [[f32; 3]; 2] = [[0.0, 1.0, 0.75], [1.0, 0.0, 1.0]];
const BEZEL_TURN: f64 = 12.0;
/// Halftone rows pole to pole (least, most docked, most open), and the dot pitch (docked in device px, open in CSS px).
const ROWS: [f64; 3] = [28.0, 48.0, 90.0];
const PITCH: [f64; 2] = [4.6, 8.0];
const BLEED: f64 = 0.11;
const MAX_PINS: usize = 24;

struct Press {
    id: Option<i32>,
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
    moved: f64,
    at: f64,
    left: f64,
    top: f64,
    r: f64,
    kind: Kind,
}

/// What a pin was last given.
#[derive(Clone)]
struct Painted {
    transform: String,
    opacity: i32,
    near: i32,
    rank: usize,
    hit: bool,
}

pub struct View {
    engine: Engine,
    ball: Rc<RefCell<chrome::Ball>>,
    raf: bool,
    timer: Option<TimeoutHandle>,
    open: bool,
    open_at: f64,
    open_from: f64,
    openness: f64,
    on_screen: bool,
    last_tick: f64,
    last_scroll: f64,
    press: Press,
    tracker: Tracker,
    /// The next click is the end of a drag or a hold, not a tap.
    swallow: bool,
    lock: Option<usize>,
    fill: i32,
    ready: bool,
    painted: Vec<Painted>,
    order: Vec<usize>,
    radius: f64,
    shrink: Option<TimeoutHandle>,
    /// Whether the renderer draws the body; none before the first paint.
    attached: Option<bool>,
    grid_stale: bool,
    palette_stale: bool,
    bezel: String,
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn scroll_y() -> f64 {
    window().scroll_y().unwrap_or(0.0)
}

fn vibrate(pattern: &[u32]) {
    let navigator = window().navigator();
    // Not on iOS.
    let Ok(run) = js_sys::Reflect::get(&navigator, &"vibrate".into()) else { return };
    let Ok(run) = run.dyn_into::<js_sys::Function>() else { return };
    let pattern: js_sys::Array = pattern.iter().map(|&ms| JsValue::from(ms)).collect();
    let _ = run.call1(&navigator, &pattern);
}

impl View {
    fn new(globe: Ref) -> Self {
        let count = globe.pins.len();
        let points = place_points(count);
        let mut ball = chrome::Ball {
            rot: [0.0; 9],
            ripples: [-1.0; MAX_RIPPLES * 4],
            field: vec![0.0; dough::N * dough::N * 4],
            field_size: dough::N as i32,
            version: 0,
            soft: false,
            dots: DOTS[0],
            pins: [0.0; MAX_PINS * 3],
            pin_count: count.min(MAX_PINS) as f32,
            bleed: BLEED,
            palette: [0.0; 36],
        };
        ball.palette[24] = ROWS[0] as f32;
        ball.palette[25] = ROWS[2] as f32;
        for (p, out) in points.iter().zip(ball.pins.as_chunks_mut::<3>().0) {
            *out = [p.bx as f32, p.by as f32, p.bz as f32];
        }
        let painted = Painted { transform: String::new(), opacity: -1, near: -1, rank: usize::MAX, hit: true };
        Self {
            engine: Engine::new(points),
            ball: Rc::new(RefCell::new(ball)),
            raf: false,
            timer: None,
            open: false,
            open_at: 0.0,
            open_from: 0.0,
            openness: 0.0,
            on_screen: true,
            last_tick: 0.0,
            last_scroll: scroll_y(),
            press: Press {
                id: None,
                x: 0.0,
                y: 0.0,
                sx: 0.0,
                sy: 0.0,
                moved: 0.0,
                at: 0.0,
                left: 0.0,
                top: 0.0,
                r: 1.0,
                kind: Kind::Turn,
            },
            tracker: Tracker::default(),
            swallow: false,
            lock: None,
            fill: -1,
            ready: false,
            painted: vec![painted; count],
            order: (0..count).collect(),
            // The pins are laid out at the open globe's radius: docked, their anchor is scaled down with the ball.
            radius: open_d() / 2.0,
            shrink: None,
            attached: None,
            grid_stale: true,
            palette_stale: true,
            bezel: String::new(),
        }
    }

    pub fn set_open(&mut self, globe: Ref, open: bool, centre: usize) {
        if open == self.open {
            return;
        }
        self.open = open;
        self.open_from = self.openness;
        self.open_at = now();
        self.engine.ambient = !open;
        // The canvas is sized for the open globe only while it is open; docked it is the dock's own size.
        if let Some(shrink) = self.shrink.take() {
            shrink.clear();
        }
        if open {
            self.radius = open_d() / 2.0;
            set_attr(&globe.button, "data-chrome-max", Some(&fixed(open_d(), 0)));
            self.turn_to(centre);
        } else {
            let shrink = move || {
                set_attr(&globe.button, "data-chrome-max", None);
                chrome::draw();
            };
            self.shrink = set_timeout_with_handle(shrink, Duration::from_millis(OPEN_MS as u64 + 40)).ok();
            self.engine.drop_hold();
            self.engine.rested(self.open_at);
            self.set_lock(globe, None);
        }
        self.engine.invalidate();
    }

    /// Glides until destination `i` faces the viewer.
    pub fn face(&mut self, i: usize) {
        self.turn_to(i);
    }

    fn turn_to(&mut self, i: usize) {
        // Under Still the ball is simply turned.
        if motion::motion_still() { self.engine.orient(i) } else { self.engine.face(i) }
    }

    fn begin(&mut self, globe: Ref, e: &PointerEvent, stage: bool) {
        // Beside the stage (the veil, the pins) a press takes hold only while the menu is open.
        if e.button() > 0 || self.engine.dragging || (!stage && !self.open) {
            return;
        }
        let rect = globe.button.get_bounding_client_rect();
        let r = (rect.width() / 2.0).max(1.0);
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        let at = now();
        // On a phone's dock, a touch may become a pull or a swipe.
        let dock = !self.open && stage && e.pointer_type() != "mouse" && !super::is_desktop();
        self.press = Press {
            id: Some(e.pointer_id()),
            x,
            y,
            sx: x,
            sy: y,
            moved: 0.0,
            at,
            left: rect.left(),
            top: rect.top(),
            r,
            kind: if dock { Kind::Pending } else { Kind::Turn },
        };
        self.tracker.reset(x, y, at);
        self.swallow = false;
        self.engine.grab((x - rect.left() - r) / r, (y - rect.top() - r) / r, at);
        set_attr(&globe.button, "data-grabbing", Some(""));
    }

    /// The held pointer moved. Returns what the dock gesture reports: the kind and its offset.
    fn moved(&mut self, e: &PointerEvent) -> Option<(Kind, f64)> {
        let p = &mut self.press;
        if p.id != Some(e.pointer_id()) || !self.engine.dragging {
            return None;
        }
        let at = now();
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        self.tracker.add(x, y, at);
        if p.kind == Kind::Pending {
            p.kind = classify(x - p.sx, y - p.sy);
            if matches!(p.kind, Kind::Pull | Kind::Swipe) {
                self.swallow = true;
            }
        }
        // Pulled, the ball goes with the finger, not round under it.
        if p.kind == Kind::Pull {
            return Some((Kind::Pull, y - p.sy));
        }
        p.moved += (x - p.x).abs() + (y - p.y).abs();
        p.x = x;
        p.y = y;
        if p.moved > DRAG_SLOP {
            self.swallow = true;
        }
        self.engine.drag_to((x - p.left - p.r) / p.r, (y - p.top - p.r) / p.r, at);
        (p.kind == Kind::Swipe).then_some((Kind::Swipe, x - p.sx))
    }

    /// The press ended. Returns the dock gesture to finish (kind, offset, velocity) and the destination a hold chose.
    fn finish(&mut self, globe: Ref, e: &PointerEvent, commit: bool) -> (Option<(Kind, f64, f64)>, Option<usize>) {
        if self.press.id != Some(e.pointer_id()) || !self.engine.dragging {
            return (None, None);
        }
        self.press.id = None;
        let kind = std::mem::replace(&mut self.press.kind, Kind::Turn);
        let mut dock = None;
        if matches!(kind, Kind::Pull | Kind::Swipe) {
            let (vx, vy) = self.tracker.velocity(now());
            let pull = kind == Kind::Pull;
            if pull {
                self.engine.drop_hold();
                set_attr(&globe.button, "data-grabbing", None);
            }
            dock = match (commit, pull) {
                (true, true) => Some((kind, f64::from(e.client_y()) - self.press.sy, vy)),
                (true, false) => Some((kind, f64::from(e.client_x()) - self.press.sx, vx)),
                (false, true) => Some((kind, 0.0, 0.0)),
                (false, false) => None,
            };
            if pull {
                return (dock, None);
            }
        }
        if now() - self.press.at > HOLD_MS {
            self.swallow = true;
        }
        let go = self.engine.release(commit && self.open);
        if !commit {
            self.swallow = false;
        }
        set_attr(&globe.button, "data-grabbing", None);
        if go.is_some() {
            self.swallow = true;
        }
        (dock, go)
    }

    /// May the idle drift tick, and how often.
    fn drift_hz(&self) -> f64 {
        if !self.on_screen || !visible() || !document().has_focus().unwrap_or(false) || motion::motion_still() {
            return 0.0;
        }
        DRIFT_HZ[usize::from(motion::media("(pointer: coarse)"))]
    }

    fn frame(&mut self, globe: Ref, time: f64) {
        self.raf = false;
        // The drift advances on its own low clock, never per vsync.
        let hz = if self.engine.drifts() { self.drift_hz() } else { 0.0 };
        let mut tick = 0.0;
        if hz <= 0.0 {
            self.last_tick = 0.0;
        } else if self.last_tick == 0.0 || time - self.last_tick >= 1000.0 / hz - 2.0 {
            tick = if self.last_tick > 0.0 { ((time - self.last_tick) / 1000.0).min(0.25) } else { 1.0 / hz };
            self.last_tick = time;
        }
        // The dots change size with the globe.
        let target = f64::from(u8::from(self.open));
        let mut opening = false;
        if self.openness != target {
            let u = if motion::motion_still() { 1.0 } else { ((time - self.open_at) / OPEN_MS).clamp(0.0, 1.0) };
            self.openness = self.open_from + (target - self.open_from) * u;
            opening = u < 1.0;
            self.engine.invalidate();
        }
        // Focus never pins this pose: docked, the stage is the focused button after a close.
        let stepped = self.engine.step(time, tick, false);
        if stepped.painted || self.attached.is_none() {
            self.paint(globe, time);
        }
        self.signals(globe);

        if stepped.busy || opening {
            self.request(globe);
            return;
        }
        // At rest: nothing, or one timer to the next drift tick or to when an ambient globe lets go.
        let mut wait = f64::INFINITY;
        if self.engine.drifts() {
            let rate = self.drift_hz();
            if rate > 0.0 {
                wait = (self.last_tick + 1000.0 / rate - now()).max(0.0);
            }
        }
        let let_go = self.engine.let_go_in(now());
        if let_go > 0.0 {
            wait = wait.min(let_go);
        }
        if wait.is_finite() {
            let again = move || {
                if let Some(view) = globe.view.borrow_mut().as_mut() {
                    view.timer = None;
                }
                wake(globe);
            };
            self.timer = set_timeout_with_handle(again, Duration::from_millis(wait.ceil() as u64)).ok();
        }
    }

    fn request(&mut self, globe: Ref) {
        self.raf = true;
        request_animation_frame(move || {
            let time = now();
            if let Some(view) = globe.view.borrow_mut().as_mut() {
                view.frame(globe, time);
            }
        });
    }

    fn paint(&mut self, globe: Ref, time: f64) {
        {
            let mut ball = self.ball.borrow_mut();
            let engine = &self.engine;
            ball.rot = engine.draw_m.map(|v| v as f32);
            engine.ripples_into(&mut ball.ripples, time);
            if ball.version != engine.dough.version {
                ball.field.copy_from_slice(&engine.dough.field);
                ball.version = engine.dough.version;
            }
            ball.soft = engine.soft;
            let k = self.openness as f32;
            ball.dots = std::array::from_fn(|i| DOTS[0][i] + (DOTS[1][i] - DOTS[0][i]) * k);
            if self.grid_stale && !self.open {
                self.grid_stale = false;
                // Read once per resize: the docked radius in device px, the open one in CSS px.
                let dpr = window().device_pixel_ratio().clamp(0.1, 2.0);
                let docked = f64::from(globe.button.offset_width()) / 2.0 * dpr;
                let fit = |radius: f64, pitch: f64, most: f64| {
                    (std::f64::consts::PI * radius / pitch).min(most).max(ROWS[0]).round() as f32
                };
                ball.palette[24] = fit(docked, PITCH[0], ROWS[1]);
                ball.palette[25] = fit(self.radius, PITCH[1], ROWS[2]);
            }
            if self.palette_stale {
                self.palette_stale = false;
                palette::read(&globe.button, &mut ball.palette);
            }
        }
        if self.attached.is_none() {
            self.attached = Some(chrome::start() && chrome::attach_ball(&globe.button, self.ball.clone()));
        }
        if self.attached == Some(true) {
            chrome::draw();
        }
        self.paint_pins(globe, time);
    }

    /// Compositor-only writes, and only the ones whose value changed.
    fn paint_pins(&mut self, globe: Ref, time: f64) {
        let engine = &self.engine;
        let radius = self.radius;
        // Depth rank, not depth: it survives most frames untouched.
        // Nearly sorted from the frame before, and at most a couple of dozen.
        for i in 1..self.order.len() {
            let mut j = i;
            while j > 0 && engine.view[self.order[j]][2] < engine.view[self.order[j - 1]][2] {
                self.order.swap(j, j - 1);
                j -= 1;
            }
        }
        let m = engine.draw_m;
        let mut transform = String::with_capacity(64);
        for (rank, &i) in self.order.iter().enumerate() {
            let (Some(el), Some(last)) = (globe.pins.get(i), self.painted.get_mut(i)) else { continue };
            let b = &engine.points()[i];
            // The drawn position: the wobble and the ripple's swell move the pin; the lock reads the true one.
            let x = m[0] * b.bx + m[1] * b.by + m[2] * b.bz;
            let y = m[3] * b.bx + m[4] * b.by + m[5] * b.bz;
            let z = m[6] * b.bx + m[7] * b.by + m[8] * b.bz;
            let depth = k_at(z);
            let swell = 1.0 + engine.wave_at(b, time);
            let (mut sx, mut sy) = (x * depth * swell, y * depth * swell);
            if engine.soft {
                (sx, sy) = engine.dough.deform(sx, sy, z);
            }
            transform.clear();
            transform.push_str("translate3d(");
            push_fixed(&mut transform, sx * radius, 2);
            transform.push_str("px, ");
            push_fixed(&mut transform, sy * radius, 2);
            transform.push_str("px, 0) scale(");
            push_fixed(&mut transform, depth, 3);
            transform.push(')');
            if transform != last.transform {
                last.transform.clone_from(&transform);
                set_style(el, "transform", Some(&transform));
            }
            // The planet is opaque: a destination on the far side is out of sight.
            let opacity = (smoothstep(-0.05, 0.12, z) * 1000.0).round() as i32;
            if opacity != last.opacity {
                last.opacity = opacity;
                set_style(el, "opacity", Some(&fixed(f64::from(opacity) / 1000.0, 3)));
            }
            if rank != last.rank {
                last.rank = rank;
                set_style(el, "z-index", Some(&fixed((rank + 1) as f64, 0)));
            }
            // A name shows only once its pin squarely faces the viewer.
            let near = (smoothstep(0.34, 0.78, z) * 100.0).round() as i32;
            if near != last.near {
                last.near = near;
                if let Some(Some(label)) = globe.labels.get(i) {
                    set_style(label, "--near", Some(&fixed(f64::from(near) / 100.0, 2)));
                }
            }
            let hit = z > 0.02;
            if hit != last.hit {
                last.hit = hit;
                set_style(el, "pointer-events", (!hit).then_some("none"));
            }
        }
    }

    fn set_lock(&mut self, globe: Ref, lock: Option<usize>) {
        if lock == self.lock {
            return;
        }
        if let Some(pin) = self.lock.and_then(|i| globe.pins.get(i)) {
            set_attr(pin, "data-locked", None);
        }
        if let Some(pin) = lock.and_then(|i| globe.pins.get(i)) {
            set_attr(pin, "data-locked", Some(""));
        }
        self.lock = lock;
        say_lock(globe, lock);
        if lock.is_some() {
            vibrate(&[6]);
        }
    }

    /// The lock and the dwell ring: state the reader sees, written only when it changes.
    fn signals(&mut self, globe: Ref) {
        if !self.open {
            return;
        }
        self.set_lock(globe, self.engine.lock);
        let fill = (self.engine.fill * 1000.0).round() as i32;
        if fill != self.fill {
            self.fill = fill;
            // On the nav: the locked pin's ring inherits it.
            set_style(&globe.nav, "--fill", Some(&fixed(f64::from(fill) / 1000.0, 3)));
        }
        if self.engine.ready != self.ready {
            self.ready = self.engine.ready;
            set_attr(&globe.nav, "data-ready", self.ready.then_some(""));
            if self.ready {
                vibrate(&[10, 30, 16]);
            }
        }
    }
}

/// Runs the loop, unless it is running already.
pub fn wake(globe: Ref) {
    let Ok(mut slot) = globe.view.try_borrow_mut() else { return };
    let Some(view) = slot.as_mut() else { return };
    if view.raf {
        return;
    }
    if let Some(timer) = view.timer.take() {
        timer.clear();
    }
    view.request(globe);
}

/// Does `then` with the view, then wakes the loop.
fn with<T>(globe: Ref, then: impl FnOnce(&mut View) -> T) -> Option<T> {
    let out = globe.view.borrow_mut().as_mut().map(then);
    wake(globe);
    out
}

/// Makes the view and listens for everything that moves it.
pub fn start(globe: Ref) {
    let mut view = View::new(globe);
    // Opened before the physics arrived: it takes the state up.
    if globe.open.get() {
        view.set_open(globe, true, super::centre(globe));
    }
    *globe.view.borrow_mut() = Some(view);
    set_attr(&globe.root, "data-globe-live", Some(""));
    attach(globe);
    wake(globe);
}

fn release(globe: Ref, e: &PointerEvent, commit: bool) {
    let Some((dock, go)) = with(globe, |v| v.finish(globe, e, commit)) else { return };
    match dock {
        Some((Kind::Pull, offset, velocity)) => super::pull_end(globe, offset, velocity),
        Some((_, offset, velocity)) => super::swipe_end(globe, offset, velocity),
        None => {}
    }
    // A full ring, let go: there.
    if let Some(href) = go.and_then(|i| globe.pins.get(i)).and_then(|pin| pin.get_attribute("href")) {
        super::go(&href);
        super::set_open(globe, false);
    }
}

fn attach(globe: Ref) {
    let window = window();
    let page = document();
    let stage = &globe.button;
    for (surface, is_stage) in [(stage, true), (&globe.veil, false), (&globe.nav, false)] {
        listen(surface, "pointerdown", false, move |e| {
            with(globe, |v| v.begin(globe, e.unchecked_ref(), is_stage));
        });
        // A release that was a drag, or a completed hold, must not also press what it started on.
        listen(surface, "click", true, move |e| {
            let swallow = globe.view.borrow_mut().as_mut().is_some_and(|v| std::mem::take(&mut v.swallow));
            if swallow {
                e.prevent_default();
                e.stop_propagation();
            }
        });
    }
    // Window listeners, not pointer capture, which would retarget the release away from the pin and break a click.
    listen(&window, "pointermove", false, move |e| {
        let e: &PointerEvent = e.unchecked_ref();
        let dragging = globe.view.borrow().as_ref().is_some_and(|v| v.engine.dragging);
        if !dragging {
            return;
        }
        match with(globe, |v| v.moved(e)).flatten() {
            Some((Kind::Pull, dy)) => super::pull(globe, dy),
            Some((_, dx)) => super::swipe(globe, dx),
            None => {}
        }
    });
    listen(&window, "pointerup", false, move |e| release(globe, e.unchecked_ref(), true));
    listen(&window, "pointercancel", false, move |e| release(globe, e.unchecked_ref(), false));
    // `pointerup` may never arrive (an alt-tab mid-press), and a hold that never ends would fill the ring.
    listen(&window, "blur", false, move |_| {
        with(globe, |v| {
            v.press.id = None;
            v.swallow = false;
            v.engine.drop_hold();
        });
        set_attr(&globe.button, "data-grabbing", None);
    });
    // A link that is being turned must not start a native link drag.
    listen(stage, "dragstart", false, |e| e.prevent_default());
    listen(stage, "pointerenter", false, move |e| {
        if e.unchecked_ref::<PointerEvent>().pointer_type() == "mouse"
            && let Some(v) = globe.view.borrow_mut().as_mut()
        {
            v.engine.hovering = true;
        }
    });
    listen(stage, "pointerleave", false, move |_| {
        with(globe, |v| v.engine.hovering = false);
    });
    for (i, pin) in globe.pins.iter().enumerate() {
        listen(pin, "focus", false, move |_| {
            with(globe, |v| v.face(i));
        });
    }
    // A docked globe turns with the page.
    listen(&window, "scroll", false, move |_| {
        let y = scroll_y();
        let kicked = globe.view.borrow_mut().as_mut().is_some_and(|v| {
            let dy = y - v.last_scroll;
            v.last_scroll = y;
            let kick = !v.open && dy != 0.0 && v.on_screen;
            if kick {
                v.engine.scroll(dy);
            }
            kick
        });
        if kicked {
            wake(globe);
        }
    });
    // A theme change repaints the planet once.
    let themed = Closure::<dyn FnMut()>::new(move || {
        with(globe, |v| {
            v.palette_stale = true;
            v.engine.invalidate();
        });
    });
    if let (Some(root), Ok(observer)) =
        (page.document_element(), web_sys::MutationObserver::new(themed.as_ref().unchecked_ref()))
    {
        let options = web_sys::MutationObserverInit::new();
        options.set_attributes(true);
        let names = js_sys::Array::of3(&"class".into(), &"style".into(), &"data-color-vision".into());
        options.set_attribute_filter(&names);
        let _ = observer.observe_with_options(&root, &options);
    }
    themed.forget();
    // The bezel turns a little with a fine pointer's x, written only when its rounded value changes.
    if let Some(bezel) = &globe.bezel {
        let bezel: &'static web_sys::Element = bezel;
        listen(&window, "pointermove", false, move |e| {
            let e: &PointerEvent = e.unchecked_ref();
            if e.pointer_type() == "touch" || motion::motion_still() {
                return;
            }
            let width = self::window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(1.0).max(1.0);
            let mut turn = fixed((f64::from(e.client_x()) / width * 2.0 - 1.0) * BEZEL_TURN, 1);
            turn.push_str("deg");
            let mut slot = globe.view.borrow_mut();
            let Some(v) = slot.as_mut() else { return };
            if !v.open && turn != v.bezel {
                set_style(bezel.unchecked_ref(), "--bezel-turn", Some(&turn));
                v.bezel = turn;
            }
        });
    }
    listen(&window, "resize", false, move |_| {
        with(globe, |v| {
            v.grid_stale = true;
            v.engine.invalidate();
        });
    });
    listen(&page, "visibilitychange", false, move |_| wake(globe));
    listen(&window, "focus", false, move |_| wake(globe));
    let seen = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
        let on_screen =
            entries.iter().any(|e| e.unchecked_into::<web_sys::IntersectionObserverEntry>().is_intersecting());
        with(globe, |v| {
            v.on_screen = on_screen;
            // The renderer skips a ball off screen: paint it as it comes back.
            if on_screen {
                v.engine.invalidate();
            }
        });
    });
    if let Ok(observer) = web_sys::IntersectionObserver::new(seen.as_ref().unchecked_ref()) {
        observer.observe(stage);
    }
    seen.forget();
}
