//! The takeover itself (`features/mjify/idle/overlay.ts`): capture the page, solve which piece goes where, build a fixed
//! canvas over the captured square and drive the sim and the renderer. A scroll freezes the picture and hands it to the
//! datamosh. The solve runs on the page in slices (React's runs in a TypeScript worker): the visitor is idle, and any
//! input stops it between two slices.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortSignal, CanvasRenderingContext2d, HtmlCanvasElement};

use mjify_sim::consts::SIM_SPACE;
use mjify_sim::sim::Sim;
use mjify_sim::solver_fast::FastSolver;

use super::super::field;
use super::gl::{MoshGl, MoshOptions, Voronoi};
use super::mosh::{Mosh, Point, ScrollReader};
use super::run::{Tell, Told};
use super::runner::Runner;
use crate::calc::idle::controller;
use crate::calc::idle::mosh::Rect;
use crate::calc::idle::*;

/// Marks the takeover's own canvases, which a capture taken while one shows leaves out.
const OVERLAY_ATTR: &str = "data-mjify-overlay";

pub fn canvas(width: u32, height: u32) -> HtmlCanvasElement {
    let canvas: HtmlCanvasElement = document().create_element("canvas").expect("a canvas").unchecked_into();
    canvas.set_width(width);
    canvas.set_height(height);
    canvas
}

pub fn context_2d(canvas: &HtmlCanvasElement, read: bool) -> Option<CanvasRenderingContext2d> {
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"willReadFrequently".into(), &read.into());
    let ctx: CanvasRenderingContext2d =
        canvas.get_context_with_context_options("2d", &options).ok().flatten()?.dyn_into().ok()?;
    let _ = js_sys::Reflect::set(&ctx, &"imageSmoothingQuality".into(), &"high".into());
    Some(ctx)
}

/// Safari keeps a canvas's backing store until it is collected: a zero size frees it now.
pub fn release(canvas: &HtmlCanvasElement) {
    canvas.set_width(0);
    canvas.set_height(0);
}

/// The capture script's functions, loading the script the first time.
async fn script(url: &str) -> Option<JsValue> {
    let ready = || Some(field(&window(), "__rmhIdle")).filter(JsValue::is_object);
    if let Some(ready) = ready() {
        return Some(ready);
    }
    let script = document().create_element("script").ok()?;
    script.set_attribute("type", "module").ok()?;
    script.set_attribute("src", url).ok()?;
    let loaded = js_sys::Promise::new(&mut |resolve, reject| {
        let _ = script.add_event_listener_with_callback("load", &resolve);
        let _ = script.add_event_listener_with_callback("error", &reject);
    });
    document().head()?.append_child(&script).ok()?;
    let came = JsFuture::from(loaded).await.is_ok();
    if !came {
        script.remove();
    }
    ready()
}

async fn called(api: &JsValue, name: &str, argument: &JsValue) -> Option<JsValue> {
    let function: js_sys::Function = field(api, name).dyn_into().ok()?;
    let promise: js_sys::Promise = function.call1(api, argument).ok()?.dyn_into().ok()?;
    JsFuture::from(promise).await.ok()
}

pub struct Capture {
    pub canvas: HtmlCanvasElement,
    left: f64,
    top: f64,
    /// The square's side in CSS pixels.
    pub size: f64,
    /// What a scroll does not move, from the square's corner.
    pub still: Vec<Rect>,
}

/// `capturePageSquare`: none on any refusal or abort.
pub async fn capture(url: &str, signal: &AbortSignal) -> Option<Capture> {
    let api = script(url).await?;
    let found = called(&api, "capture", signal).await?;
    if !found.is_object() {
        return None;
    }
    let number = |of: &JsValue, name: &str| field(of, name).as_f64().unwrap_or(0.0);
    let rect = field(&found, "rect");
    let still = js_sys::Array::from(&field(&found, "still"))
        .iter()
        .map(|r| Rect {
            left: number(&r, "left"),
            top: number(&r, "top"),
            width: number(&r, "width"),
            height: number(&r, "height"),
        })
        .collect();
    Some(Capture {
        canvas: field(&found, "canvas").dyn_into().ok()?,
        left: number(&rect, "left"),
        top: number(&rect, "top"),
        size: number(&rect, "size"),
        still,
    })
}

/// The capture reduced to the grid: the average colour each cell starts with, as RGBA.
fn cell_colors(capture: &HtmlCanvasElement) -> Option<Vec<u8>> {
    let small = canvas(SIDE as u32, SIDE as u32);
    let ctx = context_2d(&small, true)?;
    let side = SIDE as f64;
    ctx.draw_image_with_html_canvas_element_and_dw_and_dh(capture, 0.0, 0.0, side, side).ok()?;
    let rgba = ctx.get_image_data(0.0, 0.0, side, side).ok()?.data().0;
    release(&small);
    Some(rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect())
}

/// Lets the page hear input.
async fn pause() {
    let done = js_sys::Promise::new(&mut |resolve, _| {
        set_timeout(
            move || {
                let _ = resolve.call0(&JsValue::UNDEFINED);
            },
            Duration::ZERO,
        );
    });
    let _ = JsFuture::from(done).await;
}

/// Which source cell goes to each target cell. None once aborted; past the deadline, what it has.
async fn solve(source: &[u8], target: &[u8], weights: &[u8], signal: &AbortSignal) -> Option<Vec<u32>> {
    let rgb: Vec<u8> = source.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    if target.len() != rgb.len() || weights.len() != SIDE * SIDE {
        return None;
    }
    let mut solver = FastSolver::new(SIDE, &rgb, target, weights, PROXIMITY, SWAPS_PER_PIXEL, SOLVER_SEED);
    let start = super::now();
    loop {
        let slice = super::now();
        let mut done = false;
        while !done && super::now() - slice < 10.0 {
            done = solver.step(1);
        }
        if done || super::now() - start >= SOLVE_DEADLINE_MS {
            break;
        }
        pause().await;
        if signal.aborted() {
            return None;
        }
    }
    Some(solver.assignments().to_vec())
}

fn overlay_canvas() -> HtmlCanvasElement {
    let element = canvas(1, 1);
    let _ = element.set_attribute("aria-hidden", "true");
    let _ = element.set_attribute(OVERLAY_ATTR, "");
    element
}

fn style(canvas: &HtmlCanvasElement, name: &str, value: &str) {
    let _ = web_sys::HtmlElement::style(canvas).set_property(name, value);
}

fn computed_opacity(canvas: &HtmlCanvasElement) -> String {
    super::super::motion::computed(canvas, None, "opacity")
}

fn fade(canvas: &HtmlCanvasElement, ms: i32, to: &str) {
    style(canvas, "transition", &format!("opacity {ms}ms linear"));
    style(canvas, "opacity", to);
}

/// Null where the mosh cannot run: a scroll then returns the page, as any input does.
fn prepare_mosh(capture: &Capture) -> Option<MoshGl> {
    let side =
        f64::from(capture.canvas.width()).min((capture.size * MOSH_DENSITY).round()).min(MOSH_MAX_BACKING) as u32;
    MoshGl::new(
        overlay_canvas(),
        MoshOptions {
            side,
            size_css: capture.size,
            block_css: MOSH_BLOCK_CSS,
            blocks: (capture.size / MOSH_BLOCK_CSS).ceil() as i32,
            gain: MOSH_RESIDUAL_GAIN,
        },
    )
}

pub async fn prepare(signal: &AbortSignal, url: &str, tell: Tell) -> Option<Takeover> {
    if signal.aborted() || !super::gl::available() {
        return None;
    }
    let api = script(url).await?;
    let aimed = called(&api, "target", &JsValue::UNDEFINED).await?;
    let bytes = |name| js_sys::Uint8Array::new(&field(&aimed, name)).to_vec();
    let (target, weights) = (bytes("target"), bytes("weights"));
    if signal.aborted() {
        return None;
    }
    let capture = capture(url, signal).await?;
    if signal.aborted() {
        release(&capture.canvas);
        return None;
    }
    // A scroll from here on would have aborted the preparation, so this is where the capture was taken.
    let captured_at = ScrollReader::new().read();
    let mosh = prepare_mosh(&capture);
    let colors = cell_colors(&capture.canvas)?;
    let assignments = solve(&colors, &target, &weights, signal).await?;
    if signal.aborted() {
        release(&capture.canvas);
        return None;
    }

    // Built last, so a declined or aborted preparation never touches the document.
    let element = overlay_canvas();
    for (name, value) in [
        ("position", "fixed".to_owned()),
        ("left", format!("{}px", capture.left)),
        ("top", format!("{}px", capture.top)),
        ("width", format!("{}px", capture.size)),
        ("height", format!("{}px", capture.size)),
        ("z-index", Z_INDEX.to_owned()),
        ("pointer-events", "none".to_owned()),
        ("opacity", "0".to_owned()),
        ("transition", format!("opacity {FADE_IN_MS}ms linear")),
    ] {
        style(&element, name, &value);
    }
    super::super::dom::body()?.append_child(&element).ok()?;
    let width = capture.canvas.width();
    element.set_width(width);
    element.set_height(width);
    let Some(renderer) = Voronoi::new(&element, SIDE, SIM_SPACE, &colors, &capture.canvas) else {
        element.remove();
        release(&capture.canvas);
        return None;
    };
    renderer.resize(width);
    let mut sim = Sim::new(SIDE, SIM_SPACE);
    sim.set_assignments(&assignments);
    sim.set_dst_force(DST_FORCE);
    renderer.draw(sim.positions(), 0.0);
    Some(Takeover(Rc::new(Inner {
        canvas: element,
        stage: RefCell::new(Some((renderer, Runner::new(sim)))),
        capture,
        captured_at,
        mosh_parts: RefCell::new(mosh),
        mosh: RefCell::new(None),
        mix: Cell::new(0.0),
        start_mix: Cell::new(0.0),
        frame: Cell::new(None),
        fade: Cell::new(None),
        shown: Cell::new(false),
        returning: Cell::new(false),
        disposed: Cell::new(false),
        script: url.to_owned(),
        tell,
    })))
}

struct Inner {
    canvas: HtmlCanvasElement,
    /// The morph: freed once the mosh has taken its place.
    stage: RefCell<Option<(Voronoi, Runner)>>,
    capture: Capture,
    /// The document's scroll when the page was captured.
    captured_at: Point,
    mosh_parts: RefCell<Option<MoshGl>>,
    mosh: RefCell<Option<Rc<Mosh>>>,
    mix: Cell<f32>,
    /// The mix a return runs down from.
    start_mix: Cell<f32>,
    frame: Cell<Option<AnimationFrameRequestHandle>>,
    fade: Cell<Option<TimeoutHandle>>,
    shown: Cell<bool>,
    returning: Cell<bool>,
    disposed: Cell<bool>,
    script: String,
    tell: Tell,
}

pub struct Takeover(Rc<Inner>);

impl Inner {
    fn next_frame(self: &Rc<Self>) {
        let this = Rc::downgrade(self);
        self.frame.set(request_animation_frame_with_handle(move || Weak::upgrade(&this).map_or((), |t| t.tick())).ok());
    }

    fn stop(&self) {
        if let Some(frame) = self.frame.take() {
            frame.cancel();
        }
    }

    fn tick(self: &Rc<Self>) {
        self.frame.set(None);
        let returning = self.returning.get();
        let done = {
            let mut stage = self.stage.borrow_mut();
            let Some((renderer, runner)) = stage.as_mut() else { return };
            let frame = runner.frame(super::now());
            if let Some(progress) = frame.progress {
                // The blend runs down with the cells on the way home, so the last frame is the capture again.
                let mix = if returning {
                    self.start_mix.get() * frame.returning
                } else {
                    let mix = smoothstep(MIX_START, MIX_END, progress);
                    self.mix.set(mix);
                    mix
                };
                renderer.draw(runner.sim.positions(), mix);
            }
            frame.done
        };
        match (done, returning) {
            (false, _) => self.next_frame(),
            (true, false) => (self.tell)(Told::Settled),
            (true, true) => self.fade_out(),
        }
    }

    fn fade_out(self: &Rc<Self>) {
        fade(&self.canvas, FADE_OUT_MS, "0");
        if let Some(mosh) = self.mosh.borrow().as_ref() {
            fade(&mosh.canvas, FADE_OUT_MS, "0");
        }
        let this = self.clone();
        let done = move || {
            this.dispose();
            (this.tell)(Told::Returned);
        };
        self.fade.set(set_timeout_with_handle(done, Duration::from_millis(FADE_OUT_MS as u64)).ok());
    }

    /// Freezes the picture where the morph is and hands it to the mosh. None, with the morph left running, when that
    /// cannot be done.
    fn start_mosh(self: &Rc<Self>) -> Option<Rc<Mosh>> {
        let gl = self.mosh_parts.borrow_mut().take()?;
        let width = self.capture.canvas.width();
        let mosh = {
            let stage = self.stage.borrow();
            let (renderer, runner) = stage.as_ref()?;
            // Drawn at the mosh's own size and read in the same task, while the context still holds the frame.
            renderer.resize(gl.side());
            renderer.draw(runner.sim.positions(), self.mix.get());
            let this = Rc::downgrade(self);
            let spent = Box::new(move || {
                if let Some(this) = this.upgrade() {
                    (this.tell)(Told::Spent);
                }
            });
            let mosh = Mosh::start(gl, &self.canvas, &self.capture, self.captured_at, self.script.clone(), spent);
            if mosh.is_none() {
                renderer.resize(width);
                renderer.draw(runner.sim.positions(), self.mix.get());
            }
            mosh?
        };
        self.swap_to(&mosh.canvas);
        // Everything the mosh needs of the capture is on the GPU or in its luma now.
        release(&self.capture.canvas);
        Some(mosh)
    }

    /// Puts the mosh's canvas where the morph's is and frees the morph.
    fn swap_to(&self, next: &HtmlCanvasElement) {
        self.stop();
        web_sys::HtmlElement::style(next).set_css_text(&web_sys::HtmlElement::style(&self.canvas).css_text());
        style(next, "transition", "none");
        let opacity = computed_opacity(&self.canvas);
        style(next, "opacity", &opacity);
        let _ = self.canvas.after_with_node_1(next);
        // A fade-in still under way finishes on the new canvas.
        if opacity != "1" {
            let _ = computed_opacity(next);
            fade(next, FADE_IN_MS, "1");
        }
        self.canvas.remove();
        self.stage.borrow_mut().take();
        release(&self.canvas);
    }

    fn dispose(&self) {
        if self.disposed.replace(true) {
            return;
        }
        if let Some(fade) = self.fade.take() {
            fade.clear();
        }
        self.stop();
        if let Some(mosh) = self.mosh.borrow_mut().take() {
            mosh.dispose();
        }
        self.mosh_parts.borrow_mut().take();
        self.stage.borrow_mut().take();
        self.canvas.remove();
        release(&self.canvas);
        release(&self.capture.canvas);
    }
}

impl controller::Takeover for Takeover {
    fn show(&mut self) -> bool {
        let t = &self.0;
        if t.disposed.get() || t.shown.replace(true) {
            return true;
        }
        // The canvas may have been appended in this same task: flush its opacity 0 so the transition runs.
        let _ = computed_opacity(&t.canvas);
        style(&t.canvas, "opacity", "1");
        match t.stage.borrow_mut().as_mut() {
            Some((_, runner)) => runner.play(),
            None => return false,
        }
        t.next_frame();
        true
    }

    fn scroll(&mut self) -> bool {
        let t = &self.0;
        if t.disposed.get() || !t.shown.get() || t.returning.get() {
            return false;
        }
        if t.mosh.borrow().is_none() {
            let Some(mosh) = t.start_mosh() else { return false };
            *t.mosh.borrow_mut() = Some(mosh);
        }
        let mosh = t.mosh.borrow().clone();
        if let Some(mosh) = mosh {
            mosh.scrolled();
        }
        true
    }

    fn return_home(&mut self) {
        let t = &self.0;
        if t.disposed.get() {
            return;
        }
        t.returning.set(true);
        // A moshed picture has no cells to send home: it fades.
        let homing = t.mosh.borrow().is_none() && t.stage.borrow().is_some();
        if homing {
            t.stop();
            t.start_mix.set(t.mix.get());
            if let Some((_, runner)) = t.stage.borrow_mut().as_mut() {
                runner.return_home(RETURN_K, RETURN_MAX_STEPS);
            }
            t.next_frame();
        } else {
            t.fade_out();
        }
    }

    fn dispose(&mut self) {
        self.0.dispose();
    }
}
