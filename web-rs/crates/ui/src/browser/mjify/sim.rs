//! The page's own instance of `mjify-core`, for the physics sim, and the frame loop over it
//! (`features/mjify/engine/sim-runner.ts`). The loop exists only while a play is in flight or a drawing is on, so a
//! resting page costs nothing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Float32Array, Uint32Array};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};

use super::js;

const STEP_MS: f64 = 1000.0 / 60.0;
const MAX_STEPS: f64 = 4.0;
const REST_EPSILON: f64 = 0.5;
const REST_FRAMES: u32 = 10;
const MAX_MS: f64 = 45_000.0;
const ABI: f64 = 1.0;

/// The compiled module, which the worker is sent, and the page's instance of it.
pub struct Core {
    pub module: JsValue,
    exports: JsValue,
}

/// Fetches, compiles and instantiates the core.
pub async fn load(url: &str) -> Option<Rc<Core>> {
    let wasm = js::get(&window(), "WebAssembly");
    let imports = js::object(&[]);
    let response = window().fetch_with_str(url);
    let streamed = js::call(&wasm, "instantiateStreaming", &[&response, &imports]);
    let made = match js::settled(streamed).await {
        Some(made) => made,
        None => {
            // A server that names the file's type wrongly: the bytes are compiled instead.
            let answer = js::settled(Some(window().fetch_with_str(url).into())).await?;
            let bytes = js::settled(js::call(&answer, "arrayBuffer", &[])).await?;
            js::settled(js::call(&wasm, "instantiate", &[&bytes, &imports])).await?
        }
    };
    let module = js::get(&made, "module");
    let exports = js::get(&js::get(&made, "instance"), "exports");
    let core = Core { module, exports };
    (core.run("mj_abi_version", &[]) == ABI).then(|| Rc::new(core))
}

impl Core {
    fn run(&self, name: &str, args: &[f64]) -> f64 {
        let args: Vec<JsValue> = args.iter().map(|&a| a.into()).collect();
        let args: Vec<&JsValue> = args.iter().collect();
        js::call(&self.exports, name, &args).and_then(|v| v.as_f64()).unwrap_or(0.0)
    }

    /// The memory as it is now: any call that allocates may replace it.
    fn buffer(&self) -> JsValue {
        js::get(&js::get(&self.exports, "memory"), "buffer")
    }
}

#[derive(Default)]
struct Clock {
    started: bool,
    start: f64,
    last: f64,
    owed: f64,
    quiet: u32,
}

/// One sim of `side` by `side` cells and its loop.
pub struct Runner {
    core: Rc<Core>,
    pub side: usize,
    handle: f64,
    clock: RefCell<Clock>,
    keep: Cell<bool>,
    /// Bumped by every start and stop: a frame of an older loop does nothing.
    generation: Cell<u32>,
    on_frame: Rc<dyn Fn()>,
}

impl Runner {
    pub fn new(core: Rc<Core>, side: usize, space: f64, on_frame: Rc<dyn Fn()>) -> Option<Rc<Self>> {
        let handle = core.run("sim_new", &[side as f64, space]);
        (handle != 0.0).then(|| {
            Rc::new(Self {
                core,
                side,
                handle,
                clock: RefCell::default(),
                keep: Cell::new(false),
                generation: Cell::new(0),
                on_frame,
            })
        })
    }

    /// The positions, x and y per source cell: good until the next call into the core.
    pub fn positions(&self) -> Float32Array {
        let at = self.core.run("sim_positions", &[self.handle]) as u32;
        Float32Array::new_with_byte_offset_and_length(&self.core.buffer(), at, (self.side * self.side * 2) as u32)
    }

    pub fn set_assignments(&self, assignments: &[u32]) {
        if assignments.len() != self.side * self.side {
            return;
        }
        let size = (assignments.len() * 4) as f64;
        let at = self.core.run("mj_alloc", &[size]);
        Uint32Array::new_with_byte_offset_and_length(&self.core.buffer(), at as u32, assignments.len() as u32)
            .copy_from(assignments);
        self.core.run("sim_set_assignments", &[self.handle, at]);
        self.core.run("mj_free", &[at, size]);
    }

    pub fn set_force(&self, force: f64) {
        self.core.run("sim_set_dst_force", &[self.handle, force]);
    }

    pub fn paint(&self, cell: u32, force: f64, stroke: u32) {
        self.core.run("sim_paint", &[self.handle, f64::from(cell), force, f64::from(stroke)]);
    }

    pub fn play(self: &Rc<Self>, reverse: bool) {
        self.core.run("sim_prepare_play", &[self.handle, f64::from(u8::from(reverse))]);
        self.begin();
    }

    /// Drawing mode: the loop runs at rest too.
    pub fn keep_alive(self: &Rc<Self>) {
        self.keep.set(true);
        self.begin();
    }

    fn begin(self: &Rc<Self>) {
        self.stop();
        *self.clock.borrow_mut() = Clock::default();
        self.next(self.generation.get());
    }

    pub fn stop(&self) {
        self.generation.set(self.generation.get() + 1);
    }

    fn next(self: &Rc<Self>, generation: u32) {
        let runner = self.clone();
        let tick = wasm_bindgen::closure::Closure::once_into_js(move |time: f64| {
            if runner.generation.get() == generation {
                runner.tick(time, generation);
            }
        });
        let _ = window().request_animation_frame(tick.unchecked_ref());
    }

    fn tick(self: &Rc<Self>, time: f64, generation: u32) {
        let (steps, start) = {
            let mut clock = self.clock.borrow_mut();
            let steps = if !clock.started {
                *clock = Clock { started: true, start: time, last: time, owed: 0.0, quiet: 0 };
                1.0
            } else {
                clock.owed = (clock.owed + time - clock.last).max(0.0);
                clock.last = time;
                let steps = (clock.owed / STEP_MS).floor();
                if steps > MAX_STEPS {
                    // A late frame catches up a little and forgets the rest.
                    clock.owed = 0.0;
                    MAX_STEPS
                } else {
                    clock.owed -= steps * STEP_MS;
                    steps
                }
            };
            (steps, clock.start)
        };
        if steps > 0.0 {
            let rest = self.core.run("sim_step", &[self.handle, steps]);
            let mut clock = self.clock.borrow_mut();
            clock.quiet = if rest < REST_EPSILON { clock.quiet + 1 } else { 0 };
            drop(clock);
            (self.on_frame)();
            if self.generation.get() != generation {
                return;
            }
        }
        let quiet = self.clock.borrow().quiet;
        if self.keep.get() || (quiet < REST_FRAMES && time - start < MAX_MS) {
            self.next(generation);
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        self.core.run("sim_free", &[self.handle]);
    }
}
