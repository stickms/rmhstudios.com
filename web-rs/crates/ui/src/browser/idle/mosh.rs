//! One takeover's datamosh (`idle/mosh-core.ts`, and the page driver and recapture of `overlay.ts`). It is stepped on
//! the page's own frames: React's worker for it is TypeScript, and this is what React does where a worker cannot draw.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AbortController, HtmlCanvasElement};

use super::engine::{self, Capture, canvas, context_2d, release};
use super::gl::MoshGl;
use crate::calc::idle::mosh::{Blocks, Luma, Rect, Thresholds, luma_of, round};
use crate::calc::idle::*;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// The capture as luma, one sample every [`MOSH_SAMPLE_CSS`] pixels, drawn through `scratch`.
fn luma_grid(capture: &HtmlCanvasElement, size_css: f64, scratch: &HtmlCanvasElement) -> Option<Luma> {
    let n = (size_css / MOSH_SAMPLE_CSS).ceil() as u32;
    scratch.set_width(n);
    scratch.set_height(n);
    let ctx = context_2d(scratch, true)?;
    // Sample i covers CSS pixels [i * step, (i + 1) * step); a last sample past the square is part blank.
    let drawn = size_css / MOSH_SAMPLE_CSS;
    ctx.draw_image_with_html_canvas_element_and_dw_and_dh(capture, 0.0, 0.0, drawn, drawn).ok()?;
    let data = ctx.get_image_data(0.0, 0.0, n.into(), n.into()).ok()?.data();
    Some(luma_of(&data.0, n as usize))
}

const THRESHOLDS: Thresholds = Thresholds {
    skip: MOSH_SKIP_LUMA,
    skip_full: MOSH_SKIP_FULL_CSS,
    reset: MOSH_RESET_LUMA,
    drag: MOSH_DRAG_LUMA_PER_CSS,
};

struct Core {
    gl: MoshGl,
    luma: Luma,
    scratch: HtmlCanvasElement,
    blocks: Blocks,
    size_css: f64,
    /// The document's scroll when `luma` was captured, and the offset of the last step from it.
    base: Point,
    offset: Point,
}

fn samples(p: Point) -> (i64, i64) {
    (round(p.x / MOSH_SAMPLE_CSS), round(p.y / MOSH_SAMPLE_CSS))
}

impl Core {
    /// One frame, to the scroll `now`. False once spent: every block shows the page, or the GPU is gone.
    fn step(&mut self, now: Point) -> bool {
        let next = Point { x: now.x - self.base.x, y: now.y - self.base.y };
        let prev = self.offset;
        if next == prev {
            return true;
        }
        let k = f64::from(self.gl.side()) / self.size_css;
        let moved = (round((next.x - prev.x) / MOSH_BLOCK_CSS), round((next.y - prev.y) / MOSH_BLOCK_CSS));
        let distance = (next.x - prev.x).hypot(next.y - prev.y);
        self.blocks.classify(&self.luma, samples(prev), &self.luma, samples(next), moved, distance, &THRESHOLDS, true);
        // Rounded from the capture's offset, not per step, so nothing drifts from the page.
        let shift = ((round(next.x * k) - round(prev.x * k)) as i32, (round(next.y * k) - round(prev.y * k)) as i32);
        self.offset = next;
        self.gl.step(&self.blocks.modes, shift, (prev.x, prev.y), (next.x, next.y), None) && self.blocks.any_alive()
    }

    /// The page captured again at scroll `at`: what changed beyond the scroll is drawn, and later steps start from it.
    fn recapture(&mut self, capture: &HtmlCanvasElement, still: &[Rect], at: Point) -> bool {
        let Some(luma) = luma_grid(capture, self.size_css, &self.scratch) else { return true };
        if luma.side != self.luma.side {
            return true;
        }
        let prev = Point { x: at.x - self.base.x, y: at.y - self.base.y };
        self.blocks.classify(&self.luma, samples(prev), &luma, (0, 0), (0, 0), 0.0, &THRESHOLDS, false);
        if !self.gl.step(&self.blocks.modes, (0, 0), (prev.x, prev.y), (0.0, 0.0), Some(capture)) {
            return false;
        }
        self.luma = luma;
        self.base = at;
        self.offset = Point::default();
        self.blocks.set_still(MOSH_BLOCK_CSS, still);
        self.blocks.any_alive()
    }
}

/// The document's scroll, held inside its range: Safari reports the rubber band past either end.
pub struct ScrollReader {
    max: Cell<(f64, f64)>,
}

fn range() -> (f64, f64) {
    let root = document().scrolling_element().or_else(|| document().document_element());
    root.map_or((0.0, 0.0), |r| {
        (
            f64::from(r.scroll_width() - r.client_width()).max(0.0),
            f64::from(r.scroll_height() - r.client_height()).max(0.0),
        )
    })
}

impl ScrollReader {
    pub fn new() -> Self {
        Self { max: Cell::new(range()) }
    }

    pub fn read(&self) -> Point {
        let (x, y) = (window().scroll_x().unwrap_or(0.0), window().scroll_y().unwrap_or(0.0));
        let (mut max_x, mut max_y) = self.max.get();
        if x.abs() > max_x || y > max_y {
            (max_x, max_y) = range();
            self.max.set((max_x, max_y));
        }
        // A right-to-left page scrolls to negative x.
        Point { x: x.max(-max_x).min(max_x), y: y.max(0.0).min(max_y) }
    }
}

/// The datamosh of one takeover: it reads the scroll of each scroll event, draws one frame per animation frame in which
/// it changed, and captures the page again once the scroll has paused.
pub struct Mosh {
    core: RefCell<Option<Core>>,
    pub canvas: HtmlCanvasElement,
    reader: ScrollReader,
    last: Cell<Point>,
    base: Cell<Point>,
    target: Cell<Option<Point>>,
    frame: Cell<Option<AnimationFrameRequestHandle>>,
    quiet: Cell<Option<TimeoutHandle>>,
    idle: Cell<Option<u32>>,
    recapture: RefCell<Option<AbortController>>,
    captured_width: u32,
    size_css: f64,
    script: String,
    spent: Box<dyn Fn()>,
}

impl Mosh {
    /// Freezes `frame` over `capture`, the page at scroll `base`. None when it cannot (the renderer is then gone).
    pub fn start(
        mut gl: MoshGl,
        frame: &HtmlCanvasElement,
        capture: &Capture,
        base: Point,
        script: String,
        spent: Box<dyn Fn()>,
    ) -> Option<Rc<Self>> {
        let size_css = capture.size;
        let scratch = canvas(1, 1);
        let luma = luma_grid(&capture.canvas, size_css, &scratch)?;
        if !gl.begin(frame, &capture.canvas) {
            release(&scratch);
            return None;
        }
        let blocks =
            Blocks::new(size_css, MOSH_BLOCK_CSS, MOSH_SAMPLE_CSS, &capture.still, (MOSH_JITTER_MIN, MOSH_JITTER_SPAN));
        let canvas = gl.canvas.clone();
        let core = Core { gl, luma, scratch, blocks, size_css, base, offset: Point::default() };
        Some(Rc::new(Self {
            core: RefCell::new(Some(core)),
            canvas,
            reader: ScrollReader::new(),
            last: Cell::new(base),
            base: Cell::new(base),
            target: Cell::new(None),
            frame: Cell::new(None),
            quiet: Cell::new(None),
            idle: Cell::new(None),
            recapture: RefCell::new(None),
            captured_width: capture.canvas.width(),
            size_css,
            script,
            spent,
        }))
    }

    fn done(&self) -> bool {
        self.core.borrow().is_none()
    }

    pub fn scrolled(self: &Rc<Self>) {
        if self.done() {
            return;
        }
        self.cancel_recapture();
        let this = self.clone();
        let quiet = Duration::from_millis(MOSH_RECAPTURE_MS as u64);
        self.quiet.set(set_timeout_with_handle(move || this.when_idle(), quiet).ok());
        let at = self.reader.read();
        self.last.set(at);
        self.target.set(Some(at));
        // One frame per animation frame, however many scroll events arrive in it.
        if self.frame.get().is_none() {
            let this = self.clone();
            self.frame.set(request_animation_frame_with_handle(move || this.run()).ok());
        }
    }

    fn run(&self) {
        self.frame.set(None);
        let Some(target) = self.target.get() else { return };
        let alive = match self.core.borrow_mut().as_mut() {
            Some(core) => core.step(target),
            None => return,
        };
        if !alive {
            self.spend();
        }
    }

    fn cancel_recapture(&self) {
        if let Some(abort) = self.recapture.borrow_mut().take() {
            abort.abort();
        }
        if let Some(quiet) = self.quiet.take() {
            quiet.clear();
        }
        if let Some(id) = self.idle.take()
            && let Ok(cancel) = super::super::field(&window(), "cancelIdleCallback").dyn_into::<js_sys::Function>()
        {
            let _ = cancel.call1(&window(), &id.into());
        }
    }

    /// A capture is a long task: it waits for the browser to be idle as well as for the pause.
    fn when_idle(self: &Rc<Self>) {
        self.quiet.set(None);
        if self.done() {
            return;
        }
        if super::super::field(&window(), "requestIdleCallback") == JsValue::UNDEFINED {
            return self.capture();
        }
        let this = self.clone();
        let run = Closure::once_into_js(move || {
            this.idle.set(None);
            this.capture();
        });
        let options = web_sys::IdleRequestOptions::new();
        options.set_timeout(MOSH_RECAPTURE_MS as u32);
        self.idle.set(window().request_idle_callback_with_options(run.unchecked_ref(), &options).ok());
    }

    fn capture(self: &Rc<Self>) {
        if self.done() {
            return;
        }
        // While the view has moved less than this share of the square, the capture held still covers most of it.
        let reach = MOSH_RECAPTURE_SHIFT * self.size_css;
        let (last, base) = (self.last.get(), self.base.get());
        if (last.x - base.x).abs() < reach && (last.y - base.y).abs() < reach {
            return;
        }
        let Ok(abort) = AbortController::new() else { return };
        let signal = abort.signal();
        *self.recapture.borrow_mut() = Some(abort);
        let this = self.clone();
        leptos::task::spawn_local(async move {
            let Some(capture) = engine::capture(&this.script, &signal).await else { return };
            let now = this.reader.read();
            let fresh = !signal.aborted() && now == last && capture.canvas.width() == this.captured_width;
            if fresh && this.target.get().unwrap_or(last) == last && !this.done() {
                this.base.set(last);
                if let Some(frame) = this.frame.take() {
                    frame.cancel();
                    this.run();
                }
                let alive = match this.core.borrow_mut().as_mut() {
                    Some(core) => core.recapture(&capture.canvas, &capture.still, last),
                    None => true,
                };
                if !alive {
                    this.spend();
                }
            }
            release(&capture.canvas);
        });
    }

    fn spend(&self) {
        self.dispose();
        (self.spent)();
    }

    pub fn dispose(&self) {
        let Some(core) = self.core.borrow_mut().take() else { return };
        self.cancel_recapture();
        if let Some(frame) = self.frame.take() {
            frame.cancel();
        }
        release(&core.scratch);
        self.canvas.remove();
        drop(core);
    }
}
