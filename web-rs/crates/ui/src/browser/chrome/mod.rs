//! The chrome renderer (`lib/chrome/`): one WebGL context for every `[data-chrome]` element on the page. Each element
//! gets a small 2D canvas that the shared one is copied into. Nothing is scheduled at rest: something asks for a frame,
//! and a frame asks for another only while a caller said a transition runs.
//!
//! An element is a ball, drawn as a body from the state its owner keeps (`browser::globe`). React's renderer also draws
//! "pills", which reflect a picture of the page; no element on the site is one, so they were not brought over.

mod renderer;
mod shaders;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use web_sys::Element;

pub use renderer::Ball;
use renderer::Renderer;

thread_local! {
    static RENDERER: RefCell<Option<Renderer>> = const { RefCell::new(None) };
    static FRAME: Cell<bool> = const { Cell::new(false) };
    static UNTIL: Cell<f64> = const { Cell::new(0.0) };
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

/// Starts the one renderer. Safe to call again; false when this machine has no WebGL.
pub fn start() -> bool {
    RENDERER.with_borrow_mut(|r| {
        if r.is_none() {
            *r = Renderer::new();
        }
        r.is_some()
    })
}

/// A transition of `ms` is running on a chrome element: draw every frame until it ends.
pub fn animate(ms: f64) {
    UNTIL.set(UNTIL.get().max(now() + ms));
    draw();
}

/// Asks for one frame.
pub fn draw() {
    if FRAME.get() || !RENDERER.with(|r| r.try_borrow().is_ok_and(|r| r.as_ref().is_some_and(Renderer::alive))) {
        return;
    }
    FRAME.set(true);
    request_animation_frame(|| {
        FRAME.set(false);
        RENDERER.with_borrow_mut(|r| r.as_mut().map(Renderer::draw));
        if now() < UNTIL.get() {
            draw();
        }
    });
}

/// Makes `el` (a `data-chrome="ball"`) a body drawn from `ball`. False when this machine cannot.
pub fn attach_ball(el: &Element, ball: Rc<RefCell<Ball>>) -> bool {
    let able = RENDERER.with_borrow_mut(|r| r.as_mut().is_some_and(|r| r.attach_ball(el, ball)));
    if able {
        draw();
    }
    able
}
