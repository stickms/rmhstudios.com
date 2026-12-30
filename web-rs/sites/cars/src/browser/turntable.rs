//! The turntable (`LiquidCarStage.tsx` and `liquid-car-scene.ts`): one body as a glass hull in a wire cage, turned by
//! a drag or three buttons, rung by a poke. It draws only while something moves.

mod scene;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{document, frame, matches, observe, on, one, set_attr, still, window, within};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, HtmlCanvasElement, PointerEvent, ResizeObserver};

use super::{attr, copy_of, first, still_changed, text};
use crate::data;
use scene::{Scene, VelocityTracker};

/// How far a pointer may travel and still be a poke.
const POKE_SLOP: f64 = 6.0;
/// One press of a turn button: an eighth of a turn.
const NUDGE: f64 = std::f64::consts::FRAC_PI_4;

pub struct Stage {
    /// The column the server drew: the stage, then its caption and buttons.
    column: Element,
    scene: RefCell<Option<Scene>>,
    canvas: RefCell<Option<HtmlCanvasElement>>,
    visible: Cell<bool>,
    queued: Cell<bool>,
}

impl Stage {
    fn kick(self: &Rc<Self>) {
        if !self.visible.get() || self.scene.borrow().is_none() || self.queued.replace(true) {
            return;
        }
        let stage = self.clone();
        frame(move |now| {
            stage.queued.set(false);
            let more = stage.visible.get() && stage.scene.borrow_mut().as_mut().is_some_and(|scene| scene.frame(now));
            if more {
                stage.kick();
            }
        });
    }

    fn with(self: &Rc<Self>, run: impl FnOnce(&mut Scene)) {
        if let Some(scene) = self.scene.borrow_mut().as_mut() {
            run(scene);
        }
        self.kick();
    }

    fn caption(&self, words: &str) {
        if let Some(plate) = first(&self.column, "p") {
            text(&plate, words);
        }
    }

    /// No GPU, or the context went: the body in side elevation, and no buttons.
    fn fail(&self, slug: &str) {
        self.scene.borrow_mut().take();
        let canvas = self.canvas.borrow_mut().take();
        if let Some(canvas) = canvas
            && let Some(flat) = copy_of(&format!("template[data-flat-car='{slug}']")).or_else(|| flat_of(&self.column))
        {
            let _ = canvas.replace_with_with_node_1(&flat);
        }
        self.caption(&attr(&self.column, "data-flat"));
        if let Some(buttons) = first(&self.column, "[data-turn]").and_then(|button| button.parent_element()) {
            buttons.remove();
        }
    }

    /// Another body, as `from` says it: a picker button's data.
    pub fn show(self: &Rc<Self>, from: &Element) {
        let slug = attr(from, "data-slug");
        set_attr(&self.column, "data-stage", Some(&slug));
        set_attr(&self.column, "data-description", Some(&attr(from, "data-description")));
        set_attr(&self.column, "data-flat", Some(&attr(from, "data-flat")));
        for (turn, name) in [("left", "data-left"), ("right", "data-right")] {
            if let Some(button) = first(&self.column, &format!("[data-turn='{turn}']")) {
                let label = attr(from, name);
                set_attr(&button, "title", Some(&label));
                set_attr(&button, "aria-label", Some(&label));
            }
        }
        if self.scene.borrow().is_some() {
            self.caption(&attr(from, "data-plate"));
            if let Some(canvas) = self.canvas.borrow().as_ref() {
                set_attr(canvas, "aria-label", Some(&attr(from, "data-description")));
            }
            if let Some(body) = data::index_of(&slug).and_then(|i| data::BODIES.get(i)) {
                self.with(|scene| scene.set_body(body));
            }
        } else {
            self.caption(&attr(from, "data-flat"));
            if let (Some(host), Some(flat)) =
                (first(&self.column, ".rmhcar-stage"), copy_of(&format!("template[data-flat-car='{slug}']")))
            {
                host.set_text_content(None);
                let _ = host.append_child(&flat);
            }
        }
    }
}

/// The flat drawing the server put on the stage, kept for when the canvas must go.
fn flat_of(column: &Element) -> Option<web_sys::Node> {
    one(&format!("template[data-kept='{}']", attr(column, "data-stage")))
        .and_then(|kept| kept.dyn_into::<web_sys::HtmlTemplateElement>().ok())
        .and_then(|kept| kept.content().clone_node_with_deep(true).ok())
}

/// Puts the canvas on the stage.
pub fn mount(column: Element) -> Rc<Stage> {
    let stage = Rc::new(Stage {
        column: column.clone(),
        scene: RefCell::new(None),
        canvas: RefCell::new(None),
        visible: Cell::new(true),
        queued: Cell::new(false),
    });
    let slug = attr(&column, "data-stage");
    let Some(host) = first(&column, ".rmhcar-stage") else { return stage };
    let Some(body) = data::index_of(&slug).and_then(|i| data::BODIES.get(i)) else { return stage };
    let canvas = document().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok());
    let Some(canvas) = canvas else { return stage };
    // As `detectTier` would have it, without reading the GPU's name: less on a phone.
    let (max_dpr, antialias) = if matches("(pointer: coarse)") { (1.25, false) } else { (1.5, true) };
    let dpr = window().device_pixel_ratio().max(0.1).min(max_dpr);
    let Some(mut scene) = Scene::new(&canvas, antialias, still()) else {
        stage.fail(&slug);
        return stage;
    };
    // The flat drawing is kept aside before the canvas takes its place.
    if let (Some(flat), Ok(kept)) = (host.first_element_child(), document().create_element("template"))
        && let Ok(kept) = kept.dyn_into::<web_sys::HtmlTemplateElement>()
    {
        set_attr(&kept, "data-kept", Some(&slug));
        let _ = kept.content().append_child(&flat);
        let _ = column.append_child(&kept);
    }
    host.set_text_content(None);
    set_attr(&canvas, "role", Some("img"));
    set_attr(&canvas, "aria-label", Some(&attr(&column, "data-description")));
    if host.append_child(&canvas).is_err() {
        return stage;
    }
    scene.set_paint(&host);
    scene.set_body(body);
    *stage.scene.borrow_mut() = Some(scene);
    *stage.canvas.borrow_mut() = Some(canvas.clone());

    let resized = Closure::<dyn FnMut(js_sys::Array)>::new({
        let (stage, host) = (stage.clone(), host.clone());
        move |_: js_sys::Array| {
            let (width, height) = (f64::from(host.client_width()), f64::from(host.client_height()));
            stage.with(|scene| scene.resize(width, height, dpr));
        }
    });
    if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
        observer.observe(&host);
        resized.forget();
    }
    observe(std::slice::from_ref(&host), "0px", {
        let stage = stage.clone();
        move |_, seen| {
            stage.visible.set(seen);
            stage.kick();
        }
    });
    on(&canvas, "webglcontextlost", {
        let stage = stage.clone();
        move |event| {
            event.prevent_default();
            let slug = attr(&stage.column, "data-stage");
            stage.fail(&slug);
        }
    });
    still_changed({
        let stage = stage.clone();
        move || stage.with(|scene| scene.set_reduced(still()))
    });
    for button in within(&column, "[data-turn]") {
        let stage = stage.clone();
        let turn = attr(&button, "data-turn");
        on(&button, "click", move |_| {
            stage.with(|scene| match turn.as_str() {
                "left" => scene.nudge(-NUDGE),
                "right" => scene.nudge(NUDGE),
                _ => scene.home(),
            });
        });
    }
    gesture(&stage, &canvas);
    stage
}

#[derive(Default)]
struct Drag {
    pointer: Option<i32>,
    x: f64,
    y: f64,
    travelled: f64,
    across: VelocityTracker,
    down: VelocityTracker,
}

fn gesture(stage: &Rc<Stage>, canvas: &HtmlCanvasElement) {
    let drag = Rc::new(RefCell::new(Drag::default()));
    let listen = |name: &str, run: Box<dyn FnMut(&PointerEvent)>| {
        let mut run = run;
        on(canvas, name, move |event| {
            if let Ok(event) = event.dyn_into::<PointerEvent>() {
                run(&event);
            }
        });
    };
    let at = |event: &PointerEvent| (f64::from(event.client_x()), f64::from(event.client_y()));

    let (s, d, c) = (stage.clone(), drag.clone(), canvas.clone());
    listen(
        "pointerdown",
        Box::new(move |event| {
            if s.scene.borrow().is_none() || d.borrow().pointer.is_some() {
                return;
            }
            let (x, y) = at(event);
            {
                let mut drag = d.borrow_mut();
                (drag.pointer, drag.x, drag.y, drag.travelled) = (Some(event.pointer_id()), x, y, 0.0);
                drag.across = VelocityTracker::default();
                drag.down = VelocityTracker::default();
                drag.across.add(x, event.time_stamp());
                drag.down.add(y, event.time_stamp());
            }
            let _ = c.set_pointer_capture(event.pointer_id());
            s.with(Scene::grab);
        }),
    );
    let (s, d) = (stage.clone(), drag.clone());
    listen(
        "pointermove",
        Box::new(move |event| {
            let (x, y) = at(event);
            let (dx, dy) = {
                let mut drag = d.borrow_mut();
                if drag.pointer != Some(event.pointer_id()) {
                    return;
                }
                let (dx, dy) = (x - drag.x, y - drag.y);
                (drag.x, drag.y) = (x, y);
                drag.travelled += dx.hypot(dy);
                drag.across.add(x, event.time_stamp());
                drag.down.add(y, event.time_stamp());
                (dx, dy)
            };
            s.with(|scene| scene.drag(dx, dy));
        }),
    );
    for name in ["pointerup", "pointercancel"] {
        let (s, d, c) = (stage.clone(), drag.clone(), canvas.clone());
        listen(
            name,
            Box::new(move |event| {
                let (travelled, vx, vy) = {
                    let mut drag = d.borrow_mut();
                    if drag.pointer != Some(event.pointer_id()) {
                        return;
                    }
                    drag.pointer = None;
                    (drag.travelled, drag.across.get(), drag.down.get())
                };
                if c.has_pointer_capture(event.pointer_id()) {
                    let _ = c.release_pointer_capture(event.pointer_id());
                }
                let (x, y) = at(event);
                // A press that never moved is a poke, not a throw of no speed.
                if travelled <= POKE_SLOP {
                    let rect = c.get_bounding_client_rect();
                    let across = (x - rect.left()) / rect.width() * 2.0 - 1.0;
                    let up = -((y - rect.top()) / rect.height() * 2.0 - 1.0);
                    s.with(|scene| {
                        scene.poke(across, up);
                        scene.release(0.0, 0.0);
                    });
                } else {
                    s.with(|scene| scene.release(vx, vy));
                }
            }),
        );
    }
}
