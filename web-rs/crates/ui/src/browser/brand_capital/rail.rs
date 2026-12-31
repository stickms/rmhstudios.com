//! The bottom bar (`components/rmh-capital/chrome/Rail.tsx`): Back, Forward, the place's name and the page's one
//! slider, on a track cut into a cell a chapter (the journey) or a cell a rest.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent, ResizeObserver};

use super::super::dom::{Listener, find, focus, number, on, px, set_attr, set_style};
use super::super::motion::computed;
use super::Ctx;
use super::engine::{Handle, Mounted, State};
use crate::calc::capital::tape::{self as t, Cell as Track, Move};

/// A press that moves less than this is a press, not a drag.
const DRAG_SLOP: f64 = 4.0;
/// A press this close to the dot takes the dot; a finger gets more room.
const DOT_REACH: f64 = 14.0;
const DOT_REACH_TOUCH: f64 = 22.0;

struct Bar {
    ctx: Rc<Ctx>,
    handle: Handle,
    mid: HtmlElement,
    track: HtmlElement,
    state: RefCell<State>,
    laid: RefCell<Vec<Track>>,
    /// What the cells were last drawn from.
    drawn: RefCell<String>,
    peek: Cell<Option<usize>>,
    drag: Cell<Option<(i32, f64, bool)>>,
}

impl Bar {
    fn rtl(&self) -> bool {
        computed(&self.track, None, "direction") == "rtl"
    }

    /// Where along the track, from its inline start, a screen x falls.
    fn track_x(&self, client_x: f64) -> f64 {
        let r = self.track.get_bounding_client_rect();
        if self.rtl() { r.right() - client_x } else { client_x - r.left() }
    }

    fn journey(&self) -> bool {
        self.state.borrow().chapters.len() > 1
    }

    fn cells(&self) -> Vec<Track> {
        let s = self.state.borrow();
        if s.chapters.len() <= 1 {
            return t::cells_of_stops(&s.stops, s.max);
        }
        if !(s.max > 0.0) {
            return Vec::new();
        }
        let at = |v: f64| ((v - s.mark) / s.max).clamp(0.0, 1.0);
        s.chapters
            .iter()
            .enumerate()
            .map(|(i, c)| Track {
                id: c.id.clone(),
                label: c.label.clone(),
                a: if i == 0 { 0.0 } else { at(c.start) },
                b: s.chapters.get(i + 1).map_or(1.0, |n| at(n.start)),
                ..Track::default()
            })
            .collect()
    }

    /// The two rows of cells: the muted line, and the travelled part in the ink's gradient.
    fn draw(&self) {
        let width = f64::from(self.track.client_width());
        let min = if self.journey() { t::CHAPTER_MIN } else { t::STOP_MIN };
        let laid = t::layout_cells(&self.cells(), width, min);
        let rtl = self.rtl();
        let row = |ink: bool| {
            if laid.is_empty() {
                return "<i class=\"rc-cap-seg\" style=\"inset-inline-start: 0px; inline-size: 100%;\"></i>".to_owned();
            }
            laid.iter()
                .enumerate()
                .map(|(i, c)| {
                    let mut style = ["inset-inline-start: ", &px(c.x), "; inline-size: ", &px(c.w), ";"].concat();
                    if ink && width > 0.0 {
                        let left = if rtl { width - c.x - c.w } else { c.x };
                        style.extend([
                            " background-size: ",
                            &px(width),
                            " 100%; background-position: ",
                            &px(-left),
                            " 0;",
                        ]);
                    }
                    let hot = if !ink && self.peek.get() == Some(i) { " data-hot=\"\"" } else { "" };
                    ["<i class=\"rc-cap-seg\"", hot, " style=\"", &style, "\"></i>"].concat()
                })
                .collect()
        };
        let drawn = [row(false), row(true)].join("");
        if *self.drawn.borrow() != drawn {
            for (class, ink) in [(".rc-cap-line", false), (".rc-cap-fill", true)] {
                if let Some(el) = find::<Element>(&self.track, class) {
                    el.set_inner_html(&row(ink));
                }
            }
            *self.drawn.borrow_mut() = drawn;
        }
        *self.laid.borrow_mut() = laid;
        self.dot();
    }

    fn dot_at(&self) -> f64 {
        let laid = self.laid.borrow();
        let p = self.state.borrow().progress;
        if laid.is_empty() { p * f64::from(self.track.client_width()) } else { t::x_of_fraction(&laid, p) }
    }

    fn dot(&self) {
        let x = if self.laid.borrow().is_empty() {
            [&number(self.state.borrow().progress * 100.0), "%"].concat()
        } else {
            px(self.dot_at())
        };
        set_style(&self.track, "--rc-cap-x", Some(&x));
    }

    fn say(&self) {
        let s = self.state.borrow();
        let laid = self.laid.borrow();
        let chapter = if s.at_end {
            String::new()
        } else {
            laid.iter().find(|c| c.id == s.chapter).map(|c| c.label.clone()).unwrap_or_default()
        };
        let peeked = self.peek.get().and_then(|i| laid.get(i)).map(|c| c.label.clone()).filter(|l| !l.is_empty());
        if let Some(el) = find::<Element>(&self.mid, ".rc-cap-chap") {
            el.set_text_content(Some(&chapter));
            set_attr(&el, "hidden", (chapter.is_empty() || chapter == s.readout).then_some(""));
        }
        if let Some(el) = find::<Element>(&self.mid, ".rc-cap-text") {
            set_attr(&el, "data-peeking", peeked.is_some().then_some(""));
        }
        if let Some(el) = find::<Element>(&self.mid, ".rc-cap-peek") {
            set_attr(&el, "data-on", peeked.is_some().then_some(""));
            if let Some(bdi) = find::<Element>(&el, "bdi") {
                bdi.set_text_content(peeked.as_deref());
            }
        }
        if s.stop_count > 0 {
            let now = number(s.stop.min(s.stop_count) as f64);
            let total = number(s.stop_count as f64);
            set_attr(&self.mid, "aria-valuemax", Some(&total));
            set_attr(&self.mid, "aria-valuenow", Some(&now));
            set_attr(&self.mid, "aria-busy", None);
            let text = self
                .ctx
                .word("slider")
                .replace("{{readout}}", &s.readout)
                .replace("{{n}}", &now)
                .replace("{{m}}", &total);
            set_attr(&self.mid, "aria-valuetext", Some(&text));
        }
    }

    /// PageUp and PageDown: the previous or next chapter on the journey, three stops elsewhere.
    fn big_move(&self, dir: f64) {
        let s = self.state.borrow().clone();
        let now = self.handle.position().abs();
        if self.journey() && !s.stops.is_empty() {
            let at = s.chapters.iter().position(|c| c.id == s.chapter);
            let next = at.and_then(|i| i.checked_add_signed(dir as isize)).and_then(|i| s.chapters.get(i));
            match next {
                Some(next) => self.handle.go(t::first_stop_of(&s.stops, next.start, s.mark)),
                None => self.handle.step(if dir > 0.0 { Move::End } else { Move::Start }),
            }
        } else if !s.stops.is_empty() {
            self.handle.go(t::big_step(&s.stops, now, dir));
        } else {
            self.handle.step(if dir > 0.0 { Move::Next } else { Move::Previous });
        }
    }

    fn down(&self, e: &PointerEvent) {
        let max = self.state.borrow().max;
        if e.button() != 0 || !(max > 0.0) {
            return;
        }
        e.prevent_default();
        set_attr(&self.mid, "data-rc-pointer", Some(""));
        focus(&self.mid);
        let x = f64::from(e.client_x());
        let reach = if e.pointer_type() == "touch" { DOT_REACH_TOUCH } else { DOT_REACH };
        let on_dot = (self.track_x(x) - self.dot_at()).abs() <= reach;
        if !on_dot {
            let at = t::fraction_of_x(&self.laid.borrow(), self.track_x(x)) * max;
            self.handle.go(self.handle.nearest(at));
        }
        self.drag.set(Some((e.pointer_id(), x, on_dot)));
        let _ = self.mid.set_pointer_capture(e.pointer_id());
        set_attr(&self.mid, "data-rc-dragging", Some(""));
    }

    fn moved(&self, e: &PointerEvent) {
        let x = f64::from(e.client_x());
        let Some((id, start, mut moved)) = self.drag.get() else {
            if e.pointer_type() == "mouse" && self.journey() {
                let i = t::cell_at_x(&self.laid.borrow(), self.track_x(x));
                if self.peek.get() != Some(i) {
                    self.peek.set(Some(i));
                    self.draw();
                    self.say();
                }
            }
            return;
        };
        let max = self.state.borrow().max;
        if id != e.pointer_id() || !(max > 0.0) || (!moved && (x - start).abs() < DRAG_SLOP) {
            return;
        }
        moved = true;
        self.drag.set(Some((id, start, moved)));
        let at = t::fraction_of_x(&self.laid.borrow(), self.track_x(x)) * max;
        self.handle.to(at, true);
    }

    fn up(&self, e: &PointerEvent) {
        let Some((id, _, moved)) = self.drag.get() else { return };
        if id != e.pointer_id() {
            return;
        }
        self.drag.set(None);
        set_attr(&self.mid, "data-rc-dragging", None);
        if self.mid.has_pointer_capture(id) {
            let _ = self.mid.release_pointer_capture(id);
        }
        if moved {
            // It comes to rest on the nearest stop.
            self.handle.go(self.handle.nearest(self.handle.position().abs()));
        }
    }

    fn key(&self, e: &KeyboardEvent) {
        set_attr(&self.mid, "data-rc-pointer", None);
        if e.alt_key() || e.ctrl_key() || e.meta_key() || e.shift_key() {
            return;
        }
        let key = e.key();
        if key == "PageUp" || key == "PageDown" {
            e.prevent_default();
            self.big_move(if key == "PageDown" { 1.0 } else { -1.0 });
            return;
        }
        let sign = if self.rtl() { -1.0 } else { 1.0 };
        match t::slider_move(&key, sign) {
            None | Some(Move::By(_)) => {}
            Some(mv) => {
                e.prevent_default();
                self.handle.step(mv);
            }
        }
    }
}

pub fn attach(
    ctx: &Rc<Ctx>,
    root: &HtmlElement,
    tape: &Mounted,
    listeners: &mut Vec<Listener>,
    held: &mut Vec<Box<dyn std::any::Any>>,
) {
    let (Some(mid), Some(track)) =
        (find::<HtmlElement>(root, ".rc-cap-mid"), find::<HtmlElement>(root, ".rc-cap-track"))
    else {
        return;
    };
    for (selector, mv) in [("[data-rc-back]", Move::Previous), ("[data-rc-forward]", Move::Next)] {
        if let Some(button) = find::<Element>(root, selector) {
            let handle = tape.handle();
            listeners.push(on(&button, "click", move |_| handle.step(mv)));
        }
    }
    let bar = Rc::new(Bar {
        ctx: ctx.clone(),
        handle: tape.handle(),
        mid: mid.clone(),
        track: track.clone(),
        state: RefCell::default(),
        laid: RefCell::default(),
        drawn: RefCell::default(),
        peek: Cell::new(None),
        drag: Cell::new(None),
    });
    {
        let bar = bar.clone();
        tape.follow(move |state| {
            let redraw = {
                let old = bar.state.borrow();
                old.measured != state.measured || bar.laid.borrow().is_empty()
            };
            *bar.state.borrow_mut() = state.clone();
            if redraw {
                bar.draw();
            } else {
                bar.dot();
            }
            bar.say();
        });
    }
    let mut pointer = |name: &'static str, run: fn(&Bar, &PointerEvent)| {
        let bar = bar.clone();
        listeners.push(on(&mid, name, move |e| {
            if let Some(e) = e.dyn_ref::<PointerEvent>() {
                run(&bar, e);
            }
        }));
    };
    pointer("pointerdown", Bar::down);
    pointer("pointermove", Bar::moved);
    pointer("pointerup", Bar::up);
    pointer("pointercancel", Bar::up);
    {
        let bar = bar.clone();
        listeners.push(on(&mid, "pointerleave", move |_| {
            if bar.drag.get().is_none() && bar.peek.take().is_some() {
                bar.draw();
                bar.say();
            }
        }));
    }
    {
        let mid_ = mid.clone();
        listeners.push(on(&mid, "blur", move |_| set_attr(&mid_, "data-rc-pointer", None)));
    }
    {
        let bar = bar.clone();
        listeners.push(on(&mid, "keydown", move |e| {
            if let Some(e) = e.dyn_ref::<KeyboardEvent>() {
                bar.key(e);
            }
        }));
    }
    // The cells have floors in px: drawn again when the track's width changes.
    let run = Closure::<dyn FnMut()>::new(move || {
        let bar = bar.clone();
        request_animation_frame(move || bar.draw());
    });
    if let Ok(observer) = ResizeObserver::new(run.into_js_value().unchecked_ref()) {
        observer.observe(&track);
        held.push(Box::new(Watch(observer)));
    }
}

struct Watch(ResizeObserver);

impl Drop for Watch {
    fn drop(&mut self) {
        self.0.disconnect();
    }
}
