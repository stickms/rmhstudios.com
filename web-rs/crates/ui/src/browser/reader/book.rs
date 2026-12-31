//! The open book (`components/library/BookCanvas.tsx`): the spread on show, leaves in the air, dragging, the arrows,
//! the arrow keys and holding them down. Frames are drawn only while something moves or has changed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlCanvasElement, HtmlElement, KeyboardEvent, PointerEvent, ResizeObserver};

use super::gl::{Flat, Ink, Leaf, PageImage, Renderer, Scene, Sheet};
use super::js;
use crate::browser::{dom, listen};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

/// Headroom around the page so a lifted leaf is not cut off.
const BLEED_SCALE: f64 = 1.32;
const MAX_LEAVES: usize = 6;
const TAP_SLOP: f64 = 8.0;
const HOLD_DELAY: u64 = 450;
const HOLD_START: f64 = 240.0;
const HOLD_MIN: f64 = 55.0;
const HOLD_RAMP: f64 = 0.86;

/// Where the pages come from.
pub trait Pages {
    fn image(&self, n: u32) -> Option<Rc<PageImage>>;
    fn ensure(&self, n: u32);
}

/// What the toolbar is told.
#[derive(Clone, Default, PartialEq)]
pub struct Shown {
    pub label: String,
    /// The first page on show.
    pub page: u32,
    /// The pages on show; 0 where there is none.
    pub left: u32,
    pub right: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Next,
    Prev,
}

struct Turn {
    dir: Dir,
    target: u32,
    left_side: bool,
    front: u32,
    back: u32,
    /// 0 lies on the side it came from, 1 on the far side.
    progress: f64,
    goal: f64,
    active: bool,
    speed: f64,
    drag_to: f64,
    tilt: f64,
    dragging: bool,
    done: bool,
    bend: f64,
    last: f64,
    smoothed: f64,
}

impl Turn {
    /// On its way to completing its turn, or held.
    fn live(&self) -> bool {
        self.goal >= 0.5 || self.dragging
    }
}

#[derive(Default)]
struct Drag {
    pending: bool,
    moved: bool,
    start: (f64, f64),
    last: (f64, f64),
    velocity: f64,
}

struct State {
    single: bool,
    num: u32,
    aspect: f64,
    k: u32,
    turns: Vec<Turn>,
    drag: Drag,
    ink: Ink,
    blank: Option<String>,
    /// The width and height of the canvas in CSS pixels, bleed and all.
    size: (f64, f64),
    last_frame: f64,
    raster: u32,
    shown: Shown,
    hold_fired: bool,
}

impl State {
    fn max_k(&self) -> u32 {
        if self.single { self.num.saturating_sub(1) } else { self.num / 2 }
    }

    fn view(&self, k: u32) -> (u32, u32) {
        if self.single { (0, k + 1) } else { (if k == 0 { 0 } else { k * 2 }, k * 2 + 1) }
    }

    /// Where the book will be once every leaf in the air has landed.
    fn heading(&self) -> u32 {
        self.turns.iter().rev().find(|t| t.live()).map_or(self.k, |t| t.target)
    }
}

/// The stage's watcher and what it calls.
type Observed = (ResizeObserver, Closure<dyn FnMut()>);

pub struct Book {
    pub wrap: HtmlElement,
    bleed: Element,
    canvas: HtmlCanvasElement,
    prev: Element,
    next: Element,
    gl: Renderer,
    pages: RefCell<Rc<dyn Pages>>,
    state: RefCell<State>,
    framing: Cell<bool>,
    hold: Cell<Option<TimeoutHandle>>,
    on_show: Box<dyn Fn(&Shown)>,
    on_raster: Box<dyn Fn(u32)>,
    observer: RefCell<Option<Observed>>,
}

impl Drop for Book {
    fn drop(&mut self) {
        self.stop_hold();
        if let Some((observer, _)) = self.observer.take() {
            observer.disconnect();
        }
        self.wrap.remove();
    }
}

pub struct Options {
    pub aspect: f64,
    pub single: bool,
    pub num: u32,
    pub ink: Ink,
    pub blank: Option<String>,
}

fn arrow(class: &str, icon: Icon, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" class="lib-reader__btn lib-reader__nav lib-reader__nav--"#,
        class,
        r#"" data-turn=""#,
        class,
        r#"" aria-label=""#,
        &esc(label),
        r#"">"#,
        &markup(icon, "size-4"),
        "</button>",
    ]
    .concat()
}

impl Book {
    /// Puts an open book into `viewport`. None where there is no WebGL to draw it with.
    pub fn mount(
        viewport: &Element,
        pages: Rc<dyn Pages>,
        options: Options,
        on_show: impl Fn(&Shown) + 'static,
        on_raster: impl Fn(u32) + 'static,
    ) -> Option<Rc<Self>> {
        let t = use_t("c-library");
        let html = [
            r#"<div class="lib-canvas-wrap" data-gesture=""><div class="lib-canvas-bleed" style="inset:-16%"><canvas style="display:block;width:100%;height:100%" aria-hidden="true"></canvas></div>"#,
            &arrow("prev", Icon::ChevronLeft, t.s("previous-page", "Previous page")),
            &arrow("next", Icon::ChevronRight, t.s("next-page", "Next page")),
            "</div>",
        ]
        .concat();
        let wrap: HtmlElement = dom::build(&html)?.unchecked_into();
        let canvas: HtmlCanvasElement = dom::find(&wrap, "canvas")?;
        let gl = Renderer::new(&canvas)?;
        viewport.append_child(&wrap).ok()?;
        let book = Rc::new(Self {
            bleed: dom::find(&wrap, ".lib-canvas-bleed")?,
            prev: dom::find(&wrap, "[data-turn=prev]")?,
            next: dom::find(&wrap, "[data-turn=next]")?,
            wrap,
            canvas,
            gl,
            pages: RefCell::new(pages),
            state: RefCell::new(State {
                single: options.single,
                num: options.num,
                aspect: options.aspect,
                k: 0,
                turns: Vec::new(),
                drag: Drag::default(),
                ink: options.ink,
                blank: options.blank,
                size: (0.0, 0.0),
                last_frame: 0.0,
                raster: 0,
                shown: Shown::default(),
                hold_fired: false,
            }),
            framing: Cell::new(false),
            hold: Cell::new(None),
            on_show: Box::new(on_show),
            on_raster: Box::new(on_raster),
            observer: RefCell::new(None),
        });
        book.listen();
        book.changed();
        Some(book)
    }

    fn listen(self: &Rc<Self>) {
        // The listeners hold the book weakly: a book set again takes this one's place.
        let on = |target: &web_sys::EventTarget, name: &str, run: fn(&Rc<Book>, Event)| {
            let weak = Rc::downgrade(self);
            listen(target, name, false, move |event| {
                if let Some(book) = weak.upgrade() {
                    run(&book, event);
                }
            });
        };
        on(&self.wrap, "pointerdown", |b, e| b.pointer_down(e.unchecked_into()));
        on(&self.wrap, "pointermove", |b, e| b.pointer_move(e.unchecked_into()));
        on(&self.wrap, "pointerup", |b, e| b.pointer_end(e.unchecked_into()));
        on(&self.wrap, "pointercancel", |b, e| b.pointer_end(e.unchecked_into()));
        on(&self.wrap, "click", |b, e| {
            let Some(dir) = pressed(&e) else { return };
            // A hold that already repeated swallows the click its release makes.
            if std::mem::take(&mut b.state.borrow_mut().hold_fired) {
                return;
            }
            b.turn(dir);
        });
        for button in [&self.prev, &self.next] {
            on(button, "pointerdown", |b, e| {
                let Some(dir) = pressed(&e) else { return };
                e.prevent_default();
                b.start_hold(dir);
            });
            for name in ["pointerup", "pointerleave", "pointercancel"] {
                on(button, name, |b, _| b.stop_hold());
            }
        }
        on(&window(), "keydown", |b, e| {
            let key: KeyboardEvent = e.unchecked_into();
            if !b.wrap.is_connected() || key.default_prevented() || blocked(key.target()) {
                return;
            }
            let dir = match key.key().as_str() {
                "ArrowRight" => Dir::Next,
                "ArrowLeft" => Dir::Prev,
                _ => return,
            };
            if b.turn(dir) {
                key.prevent_default();
            }
        });
        on(&window(), "resize", |b, _| b.resize());
        let visual = js::get(window().unchecked_ref(), "visualViewport");
        if visual.is_object() {
            on(visual.unchecked_ref(), "resize", |b, _| b.resize());
        }
        let weak = Rc::downgrade(self);
        let resized = Closure::<dyn FnMut()>::new(move || {
            if let Some(book) = weak.upgrade() {
                book.resize();
            }
        });
        if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
            observer.observe(&self.bleed);
            *self.observer.borrow_mut() = Some((observer, resized));
        }
    }

    /// The canvas at the display's own resolution, page zoom and pinch zoom included.
    fn resize(self: &Rc<Self>) {
        let (w, h) = (f64::from(self.bleed.client_width()), f64::from(self.bleed.client_height()));
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let visual = js::path(window().unchecked_ref(), "visualViewport.scale").as_f64().unwrap_or(1.0);
        let scale = window().device_pixel_ratio() * visual.max(1.0);
        let dpr = scale.min((36e6 / (w * h)).sqrt()).min(8192.0 / w.max(h)).max(1.0);
        let (width, height) = ((w * dpr).round() as u32, (h * dpr).round() as u32);
        if self.canvas.width() != width || self.canvas.height() != height {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
        }
        let raster = {
            let mut s = self.state.borrow_mut();
            s.size = (w, h);
            // A page's width on screen in device pixels, in steps so a few pixels never draw the pages again.
            let content = if s.single { s.aspect } else { 2.0 * s.aspect };
            let zoom = (w / content).min(h) * 0.995 / BLEED_SCALE;
            let raster = ((s.aspect * zoom * dpr / 128.0).ceil() * 128.0).min(f64::from(self.gl.widest())) as u32;
            (std::mem::replace(&mut s.raster, raster) != raster && raster > 0).then_some(raster)
        };
        if let Some(raster) = raster {
            (self.on_raster)(raster);
        }
        self.redraw();
    }

    /// Something moved: ask for the pages around, tell the toolbar, and draw.
    fn changed(self: &Rc<Self>) {
        let (ask, shown, edges, single) = {
            let mut s = self.state.borrow_mut();
            let heading = s.heading();
            let mut order = vec![heading as i64];
            for d in 1..=5i64 {
                order.push(heading as i64 + d);
                if d <= 2 {
                    order.push(heading as i64 - d);
                }
            }
            let mut ask = Vec::new();
            for k in order {
                if k >= 0 && k <= s.max_k() as i64 {
                    let (l, r) = s.view(k as u32);
                    ask.extend([l, r].into_iter().filter(|n| *n > 0));
                }
            }
            let (left, right) = s.view(s.k);
            let page = if s.single || left == 0 { right } else { left };
            let label = if s.single {
                format!("{right} / {}", s.num)
            } else {
                format!("{page}–{} / {}", right.min(s.num), s.num)
            };
            let shown = Shown { label, page, left: if s.single { 0 } else { left }, right };
            let news = (shown != s.shown).then(|| {
                s.shown = shown.clone();
                shown
            });
            (ask, news, (heading > 0, heading < s.max_k()), s.single)
        };
        let _ = self.wrap.set_attribute("data-single", if single { "true" } else { "false" });
        let pages = self.pages.borrow().clone();
        for n in ask {
            pages.ensure(n);
        }
        for (button, on) in [(&self.prev, edges.0), (&self.next, edges.1)] {
            dom::set_attr(button, "disabled", (!on).then_some(""));
        }
        if let Some(shown) = shown {
            (self.on_show)(&shown);
        }
        self.redraw();
    }

    pub fn redraw(self: &Rc<Self>) {
        if self.framing.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        let run = Closure::once_into_js(move |time: JsValue| {
            if let Some(book) = weak.upgrade() {
                book.frame(time.as_f64().unwrap_or_default());
            }
        });
        let _ = window().request_animation_frame(run.unchecked_ref());
    }

    fn frame(self: &Rc<Self>, time: f64) {
        self.framing.set(false);
        let still = still();
        let (moving, landed) = {
            let mut s = self.state.borrow_mut();
            let delta = if s.last_frame > 0.0 { ((time - s.last_frame) / 1000.0).clamp(0.0, 1.0 / 30.0) } else { 0.0 };
            let flock = s.turns.len();
            let damp = |from: f64, to: f64, rate: f64| from + (to - from) * (1.0 - (-rate * delta).exp());
            let mut moving = false;
            for turn in &mut s.turns {
                if turn.done {
                    continue;
                }
                if turn.active {
                    if still {
                        turn.progress = turn.goal;
                    }
                    // A critically damped spring begun at the speed it was let go at; a flurry runs faster.
                    let rate = (1.0 + 0.5 * (flock as f64 - 1.0)).min(3.2);
                    let (k, c) = (140.0f64, 2.0 * 140.0f64.sqrt());
                    let dt = delta * rate;
                    let steps = (dt / (1.0 / 240.0)).ceil().max(1.0);
                    let h = dt / steps;
                    for _ in 0..steps as u32 {
                        turn.speed += (k * (turn.goal - turn.progress) - c * turn.speed) * h;
                        turn.progress += turn.speed * h;
                        if !(0.0..=1.0).contains(&turn.progress) {
                            turn.progress = turn.progress.clamp(0.0, 1.0);
                            turn.speed = 0.0;
                        }
                    }
                    turn.tilt = damp(turn.tilt, 0.0, 9.0);
                    if still || ((turn.progress - turn.goal).abs() < 0.0008 && turn.speed.abs() < 0.03) {
                        turn.progress = turn.goal;
                        turn.active = false;
                        turn.speed = 0.0;
                        turn.done = true;
                    }
                } else if turn.dragging {
                    turn.progress = damp(turn.progress, turn.drag_to, 30.0);
                }
                if delta > 0.0 {
                    turn.smoothed += ((turn.progress - turn.last) / delta - turn.smoothed) * 0.35;
                }
                turn.last = turn.progress;
                let droop = if turn.dragging { 0.5 } else { 0.2 };
                turn.bend = damp(turn.bend, (droop - 0.1 * turn.smoothed).clamp(-0.45, 0.8), 12.0);
                moving |= !turn.done && (turn.active || turn.dragging);
            }
            s.last_frame = if moving { time } else { 0.0 };
            (moving, flush_landed(&mut s))
        };
        if landed {
            self.changed();
        }
        self.paint();
        if moving {
            self.redraw();
        }
    }

    fn paint(&self) {
        let s = self.state.borrow();
        let (w, h) = s.size;
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let content = if s.single { s.aspect } else { 2.0 * s.aspect };
        let need = BLEED_SCALE * (content / (w / h).max(0.01)).max(1.0);
        let half = need / 2.0 / 0.995;
        let distance = half / (5.0f64.to_radians()).tan();
        let view = [(half * w / h) as f32, half as f32, distance as f32];
        let aspect = s.aspect as f32;
        let pages = self.pages.borrow().clone();
        let sheet = |n: u32, blank: &str| Sheet {
            image: (n > 0).then(|| pages.image(n)).flatten(),
            blank: s.blank.clone().unwrap_or_else(|| blank.to_owned()),
        };

        // Under the leaves: the side a leaf lands on shows the last to have landed, the side it leaves shows what the
        // last leaf in the air reveals.
        let heading = s.heading();
        let lead = s.view(heading);
        let landed = s.view(s.k);
        let base = match s.turns.last() {
            None => (if s.single { 0 } else { landed.0 }, lead.1),
            Some(_) if s.single => (0, lead.1),
            Some(last) if last.dir == Dir::Next => (landed.0, lead.1),
            Some(_) => (lead.0, landed.1),
        };
        let mut flats = Vec::new();
        for (n, side) in [(base.0, -1.0f32), (base.1, 1.0)] {
            if n > 0 {
                flats.push(Flat { sheet: sheet(n, "#f1f1ee"), cx: side * aspect / 2.0, side });
            }
        }
        let flock = s.turns.len() as f64;
        let leaves = s
            .turns
            .iter()
            .enumerate()
            .map(|(i, turn)| {
                let c = (turn.progress * std::f64::consts::PI).cos();
                let i = i as f64;
                Leaf {
                    front: sheet(turn.front, "#fbfbf9"),
                    back: sheet(turn.back, "#f1efe9"),
                    side: if turn.left_side { -1.0 } else { 1.0 },
                    progress: turn.progress as f32,
                    bend: turn.bend as f32,
                    tilt: turn.tilt as f32,
                    z: (0.002 + 0.0012 * ((flock - 1.0 - i) * (1.0 + c) + i * (1.0 - c)) / 2.0) as f32,
                    back_opacity: ((1.0 - turn.progress) / 0.5).clamp(0.0, 1.0) as f32,
                }
            })
            .collect();
        let scene = Scene {
            aspect,
            single: s.single,
            group: if s.single { -aspect / 2.0 } else { 0.0 },
            view,
            has_left: base.0 > 0,
            has_right: base.1 > 0,
            flats,
            leaves,
        };
        self.gl.draw(&scene, &s.ink);
    }

    /* ─── Turning ─────────────────────────────────────────────────────────────────────────────────────────────── */

    fn begin(self: &Rc<Self>, dir: Dir, dragging: bool) -> bool {
        let ask = {
            let mut s = self.state.borrow_mut();
            // Only a leaf held by a finger blocks the next turn.
            if s.turns.iter().any(|t| t.dragging) {
                return false;
            }
            let live = s.turns.iter().rposition(Turn::live);
            // Turning the other way while leaves are in the air swings the newest one back.
            if let Some(i) = live
                && !s.single
                && s.turns[i].dir != dir
            {
                let turn = &mut s.turns[i];
                turn.goal = 0.0;
                turn.done = false;
                turn.active = true;
                drop(s);
                self.changed();
                return true;
            }
            while s.turns.len() >= MAX_LEAVES {
                let oldest = &mut s.turns[0];
                oldest.progress = oldest.goal;
                oldest.done = true;
                flush_landed(&mut s);
            }
            let from = s.heading();
            let target = match dir {
                Dir::Next if from < s.max_k() => from + 1,
                Dir::Prev if from > 0 => from - 1,
                _ => return false,
            };
            let (current, dest) = (s.view(from), s.view(target));
            let (left_side, front, back) = if s.single {
                (false, current.1, 0)
            } else if dir == Dir::Next {
                (false, current.1, dest.0)
            } else {
                (true, current.0, dest.1)
            };
            s.turns.push(Turn {
                dir,
                target,
                left_side,
                front,
                back,
                progress: 0.0,
                goal: if dragging { 0.0 } else { 1.0 },
                active: !dragging,
                speed: 0.0,
                drag_to: 0.0,
                tilt: 0.0,
                dragging,
                done: false,
                bend: 0.5,
                last: 0.0,
                smoothed: 0.0,
            });
            [current.0, current.1, dest.0, dest.1]
        };
        let pages = self.pages.borrow().clone();
        for n in ask {
            if n > 0 {
                pages.ensure(n);
            }
        }
        self.changed();
        true
    }

    fn turn(self: &Rc<Self>, dir: Dir) -> bool {
        self.begin(dir, false)
    }

    fn drag_span(&self) -> f64 {
        let w = f64::from(self.wrap.client_width()).max(1.0);
        w * if self.state.borrow().single { 0.7 } else { 0.42 }
    }

    fn pointer_down(self: &Rc<Self>, event: PointerEvent) {
        let on_control = target_of(&event).is_some_and(|t| t.closest("button, a, input").ok().flatten().is_some());
        let mut s = self.state.borrow_mut();
        if on_control || s.turns.iter().any(|t| t.dragging) {
            return;
        }
        let at = (f64::from(event.client_x()), f64::from(event.client_y()));
        s.drag = Drag { pending: true, moved: false, start: at, last: (at.0, event.time_stamp()), velocity: 0.0 };
        let _ = self.wrap.set_pointer_capture(event.pointer_id());
    }

    fn pointer_move(self: &Rc<Self>, event: PointerEvent) {
        let at = (f64::from(event.client_x()), f64::from(event.client_y()));
        let begin = {
            let mut s = self.state.borrow_mut();
            if !s.drag.pending {
                None
            } else {
                let (dx, dy) = (at.0 - s.drag.start.0, at.1 - s.drag.start.1);
                if dx.abs() < TAP_SLOP && dy.abs() < TAP_SLOP {
                    return;
                }
                s.drag.moved = true;
                s.drag.pending = false;
                // Mostly vertical: not a turn, so the stage can scroll.
                if dy.abs() > dx.abs() {
                    return;
                }
                Some(if dx < 0.0 { Dir::Next } else { Dir::Prev })
            }
        };
        if let Some(dir) = begin {
            if self.begin(dir, true) {
                let mut s = self.state.borrow_mut();
                // Measured from where the turn began, so the leaf starts flat under the finger.
                s.drag.start = at;
                s.drag.last = (at.0, event.time_stamp());
            }
            return;
        }
        let span = self.drag_span();
        let height = f64::from(self.wrap.client_height()).max(1.0);
        {
            let mut s = self.state.borrow_mut();
            let State { turns, drag, .. } = &mut *s;
            let Some(turn) = turns.iter_mut().rev().find(|t| t.dragging) else { return };
            let sign = if turn.dir == Dir::Next { -1.0 } else { 1.0 };
            turn.drag_to = (sign * (at.0 - drag.start.0) / span).clamp(0.0, 1.0);
            let dt = event.time_stamp() - drag.last.1;
            if dt > 0.0 {
                drag.velocity = drag.velocity * 0.6 + (at.0 - drag.last.0) / dt * sign * 0.4;
            }
            drag.last = (at.0, event.time_stamp());
            turn.tilt = ((at.1 - drag.start.1) / (height * 0.5)).clamp(-1.0, 1.0);
        }
        self.redraw();
    }

    fn pointer_end(self: &Rc<Self>, event: PointerEvent) {
        let _ = self.wrap.release_pointer_capture(event.pointer_id());
        let cancelled = event.type_() == "pointercancel";
        let tap = {
            let mut s = self.state.borrow_mut();
            if std::mem::take(&mut s.drag.pending) { Some(!cancelled && !s.drag.moved) } else { None }
        };
        if let Some(tap) = tap {
            // A tap: the half that was tapped turns the page.
            if tap {
                let rect = self.wrap.get_bounding_client_rect();
                let right = f64::from(event.client_x()) - rect.left() > rect.width() / 2.0;
                self.turn(if right { Dir::Next } else { Dir::Prev });
            }
            return;
        }
        let span = self.drag_span();
        {
            let mut s = self.state.borrow_mut();
            let velocity = s.drag.velocity;
            let Some(turn) = s.turns.iter_mut().rev().find(|t| t.dragging) else { return };
            turn.dragging = false;
            let flick = velocity > 0.5 && turn.progress > 0.04;
            turn.goal = if !cancelled && (turn.progress > 0.5 || flick) { 1.0 } else { 0.0 };
            turn.speed = if cancelled { 0.0 } else { (velocity * 1000.0 / span).clamp(-5.0, 5.0) };
            turn.active = true;
        }
        self.changed();
    }

    fn start_hold(self: &Rc<Self>, dir: Dir) {
        self.stop_hold();
        self.state.borrow_mut().hold_fired = false;
        self.repeat(dir, None);
    }

    /// Holding an arrow riffles: a pause, then turns that come faster and faster.
    fn repeat(self: &Rc<Self>, dir: Dir, wait: Option<f64>) {
        let weak = Rc::downgrade(self);
        let run = move || {
            let Some(book) = weak.upgrade() else { return };
            if wait.is_none() {
                book.state.borrow_mut().hold_fired = true;
            }
            if book.turn(dir) {
                book.repeat(dir, Some(wait.map_or(HOLD_START, |w| (w * HOLD_RAMP).max(HOLD_MIN))));
            }
        };
        let after = wait.map_or(HOLD_DELAY, |w| w as u64);
        self.hold.set(set_timeout_with_handle(run, Duration::from_millis(after)).ok());
    }

    fn stop_hold(&self) {
        if let Some(hold) = self.hold.take() {
            hold.clear();
        }
    }

    /* ─── From outside ────────────────────────────────────────────────────────────────────────────────────────── */

    /// Another laying out of the book in place of this one.
    pub fn replace(self: &Rc<Self>, pages: Rc<dyn Pages>, num: u32, aspect: f64, single: bool, blank: Option<String>) {
        *self.pages.borrow_mut() = pages;
        {
            let mut s = self.state.borrow_mut();
            (s.num, s.aspect, s.single, s.blank) = (num, aspect, single, blank);
            s.turns.clear();
            s.drag = Drag::default();
            s.k = 0;
            s.raster = 0;
            s.shown = Shown::default();
        }
        let _ = self.wrap.set_attribute("data-page-aspect", &crate::browser::dom::number(aspect));
        self.resize();
        self.changed();
    }

    /// Goes to a page at once.
    pub fn seek(self: &Rc<Self>, page: u32) {
        {
            let mut s = self.state.borrow_mut();
            let p = page.clamp(1, s.num.max(1));
            let k = if s.single { p - 1 } else { p / 2 };
            s.turns.clear();
            s.k = k.min(s.max_k());
        }
        self.changed();
    }

    /// One page or two. The first page on show stays.
    pub fn set_single(self: &Rc<Self>, single: bool) {
        {
            let mut s = self.state.borrow_mut();
            if s.single == single {
                return;
            }
            let logical = if s.single {
                s.k + 1
            } else if s.k == 0 {
                1
            } else {
                s.k * 2
            };
            s.single = single;
            s.turns.clear();
            s.drag = Drag::default();
            s.k = (if single { logical - 1 } else { logical / 2 }).min(s.max_k());
            s.raster = 0;
        }
        self.stop_hold();
        self.resize();
        self.changed();
    }

    pub fn set_ink(self: &Rc<Self>, ink: Ink, blank: Option<String>) {
        {
            let mut s = self.state.borrow_mut();
            s.ink = ink;
            s.blank = blank;
        }
        self.redraw();
    }

    pub fn set_zoom(self: &Rc<Self>, zoom: f64) {
        let size = format!("{}%", (zoom * 100.0).round());
        let style = self.wrap.style();
        let _ = style.set_property("width", &size);
        let _ = style.set_property("height", &size);
        self.resize();
    }
}

/// Leaves hand over strictly in the order they were sent, so the spread underneath never jumps ahead of one in the air.
fn flush_landed(s: &mut State) -> bool {
    let landed = s.turns.iter().take_while(|t| t.done).count();
    for turn in s.turns.drain(..landed) {
        if turn.goal >= 0.5 {
            s.k = turn.target;
        }
    }
    landed > 0
}

fn target_of(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn pressed(event: &Event) -> Option<Dir> {
    let button = target_of(event)?.closest("[data-turn]").ok()??;
    Some(if button.get_attribute("data-turn").as_deref() == Some("next") { Dir::Next } else { Dir::Prev })
}

/// Typing, or inside a menu or dialog (`isReaderKeyBlocked`).
pub fn blocked(target: Option<web_sys::EventTarget>) -> bool {
    target.and_then(|t| t.dyn_into::<HtmlElement>().ok()).is_some_and(|el| {
        el.is_content_editable()
            || el
                .closest("input, textarea, select, [role=\"menu\"], [role=\"listbox\"], [role=\"dialog\"]")
                .ok()
                .flatten()
                .is_some()
    })
}

/// The reader chose Still motion.
fn still() -> bool {
    crate::browser::document().document_element().and_then(|e| e.get_attribute("data-jelly-motion")).as_deref()
        == Some("still")
}
