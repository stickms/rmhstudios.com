//! The studio (`FashionStudio.tsx`, `FashionStage.tsx`, `StudioPage.tsx`): the outfit, the controls over it, the
//! figure on its stage and the dimension lines. Nothing of it is kept anywhere, as in React.

mod geometry;
mod scene;

use std::cell::{Cell, RefCell};
use std::f64::consts::FRAC_PI_4;
use std::rc::Rc;

use brand::{document, matches, observe, on, one, set_attr, still, window, within};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{
    Element, HtmlCanvasElement, KeyboardEvent, MutationObserver, MutationObserverInit, PointerEvent, ResizeObserver,
};

use self::scene::Scene;
use super::{attr, child, coalesced, focus, set_style};
use crate::data::{self, Outfit};

/// How far a pointer may travel and still be a poke rather than a drag.
const POKE_SLOP: f64 = 6.0;

struct Studio {
    root: Element,
    outfit: RefCell<Outfit>,
    scene: RefCell<Option<Scene>>,
    visible: Cell<bool>,
    queued: Cell<bool>,
}

fn text(element: &Element, selector: &str, to: &str) {
    if let Some(found) = child(element, selector) {
        found.set_text_content(Some(to));
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn mm(id: &str) -> String {
    data::mm(id).to_string()
}

impl Studio {
    /// The sentence a template on the root says, in the page's language.
    fn say(&self, name: &str) -> String {
        attr(&self.root, &format!("data-say-{name}"))
    }

    fn name(&self, id: &str) -> String {
        child(&self.root, &format!("[data-wear='{id}']")).map_or_else(|| id.to_owned(), |b| attr(&b, "data-name"))
    }

    /// Asks for a frame, once; the scene says whether it wants another.
    fn kick(self: &Rc<Self>) {
        if !self.visible.get() || self.scene.borrow().is_none() || self.queued.replace(true) {
            return;
        }
        let studio = self.clone();
        brand::frame(move |now| {
            studio.queued.set(false);
            let more = studio.visible.get() && studio.scene.borrow_mut().as_mut().is_some_and(|s| s.frame(now));
            if more {
                studio.kick();
            }
        });
    }

    fn with(self: &Rc<Self>, run: impl FnOnce(&mut Scene)) {
        if let Some(scene) = self.scene.borrow_mut().as_mut() {
            run(scene);
        }
        self.kick();
    }

    fn change(self: &Rc<Self>, to: impl FnOnce(Outfit) -> Outfit) {
        let next = to(self.outfit.borrow().clone());
        *self.outfit.borrow_mut() = next;
        self.draw();
        let outfit = self.outfit.borrow().clone();
        self.with(|scene| scene.set_outfit(&outfit));
        self.measure();
    }

    fn description(&self) -> String {
        let outfit = self.outfit.borrow();
        let worn: Vec<String> = outfit.layered().iter().map(|w| self.name(w.0)).collect();
        let worn = if worn.is_empty() { self.say("nothing") } else { worn.join(", ") };
        let height = data::round(outfit.figure.height * 100.0).to_string();
        self.say("description").replace("__CM__", &height).replace("__OUTFIT__", &worn)
    }

    /// Everything outside the stage that says what the outfit is.
    fn draw(self: &Rc<Self>) {
        let outfit = self.outfit.borrow().clone();
        let worn = outfit.layered();
        let root = &self.root;
        if let Some(canvas) = child(root, ".rmhfash-stage canvas") {
            set_attr(&canvas, "aria-label", Some(&self.description()));
        }
        for button in within(root, "[data-wear]") {
            let on = outfit.worn.iter().any(|w| w.0 == attr(&button, "data-wear"));
            set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
            let class = attr(&button, if on { "data-on" } else { "data-off" });
            button.set_class_name(&class);
        }
        for slider in within(root, "[data-figure]") {
            self.slider(&slider, &outfit);
        }
        if let Some(tones) = child(root, "[data-tones]") {
            chips(&tones, "data-tone", outfit.tone);
        }
        text(root, "[data-count]", &worn.len().to_string());
        self.rows(&worn);

        let cm = data::round(outfit.figure.height * 100.0).to_string();
        let outer = worn.last().map(|w| (self.name(w.0).to_lowercase(), mm(w.0)));
        text(root, "[data-stat='height']", &self.say("height").replace("__CM__", &cm));
        text(root, "[data-stat='layers']", &worn.len().to_string());
        let stat = match &outer {
            Some((name, mm)) => self.say("outer").replace("__NAME__", name).replace("__MM__", mm),
            None => self.say("none"),
        };
        text(root, "[data-stat='outer']", &stat);
    }

    /// The list of what is worn: rows are kept, so the button in hand keeps its focus.
    fn rows(&self, worn: &[(&'static str, &'static str, &'static data::Garment)]) {
        let (Some(list), Some(row), Some(empty)) = (
            child(&self.root, "[data-worn]"),
            child(&self.root, "template[data-row]"),
            child(&self.root, "[data-empty]"),
        ) else {
            return;
        };
        set_attr(&list, "hidden", worn.is_empty().then_some(""));
        set_attr(&empty, "hidden", (!worn.is_empty()).then_some(""));
        for old in within(&list, "[data-garment]") {
            if !worn.iter().any(|w| w.0 == attr(&old, "data-garment")) {
                old.remove();
            }
        }
        for (i, &(id, swatch, _)) in worn.iter().enumerate() {
            let item = child(&list, &format!("[data-garment='{id}']")).or_else(|| {
                let holder = document().create_element("ul").ok()?;
                let name = escape(&self.name(id));
                holder.set_inner_html(&row.inner_html().replace("__ID__", id).replace("__NAME__", &name));
                holder.first_element_child()
            });
            let Some(item) = item else { continue };
            chips(&item, "data-dye", swatch);
            let at = list.children().item(i as u32);
            if at.as_ref() != Some(&item) {
                let _ = list.insert_before(&item, at.as_deref());
            }
        }
    }

    fn slider(&self, slider: &Element, outfit: &Outfit) {
        let kind = attr(slider, "data-figure");
        let value = match kind.as_str() {
            "height" => outfit.figure.height,
            "build" => outfit.figure.build,
            _ => outfit.figure.taper,
        };
        let (min, max) = limits(&kind);
        let percent = (value.clamp(min, max) - min) / (max - min) * 100.0;
        if let Some(range) = child(slider, "[data-slot='slider-range']") {
            set_style(&range, "right", &format!("{}%", 100.0 - percent));
        }
        if let Some(thumb) = child(slider, "[role='slider']") {
            set_attr(&thumb, "aria-valuenow", Some(&value.to_string()));
            if let Some(wrap) = thumb.parent_element() {
                set_style(&wrap, "left", &format!("calc({percent}% + {}px)", 8.0 - percent / 50.0 * 8.0));
            }
        }
        let number = data::round(value * 100.0).to_string();
        let shown = if kind == "height" { self.say("height").replace("__CM__", &number) } else { format!("{number}%") };
        text(&self.root, &format!("[data-shown='{kind}']"), &shown);
    }

    /// Moves a figure slider to `raw`, snapped to hundredths.
    fn set_figure(self: &Rc<Self>, kind: &str, raw: f64) {
        let (min, max) = limits(kind);
        let value = ((((raw - min) / 0.01).round() * 0.01 + min) * 100.0).round() / 100.0;
        let value = value.clamp(min, max);
        let mut figure = self.outfit.borrow().figure;
        let field = match kind {
            "height" => &mut figure.height,
            "build" => &mut figure.build,
            _ => &mut figure.taper,
        };
        if *field == value {
            return;
        }
        *field = value;
        self.change(|mut outfit| {
            outfit.figure = geometry::normalise(figure);
            outfit
        });
    }

    /// The dimension lines, sized to the stage wherever it stands inside the viewport.
    fn measure(&self) {
        let Some(frame) = child(&self.root, ".sv-frame") else { return };
        if let Some(old) = child(&frame, ".sv-dim") {
            old.remove();
        }
        let Some(stage) = child(&frame, ".rmhfash-stage") else { return };
        let (a, b) = (frame.get_bounding_client_rect(), stage.get_bounding_client_rect());
        let (left, top) = (data::round(b.left() - a.left()), data::round(b.top() - a.top()));
        let (width, height) = (data::round(b.width()), data::round(b.height()));
        let outfit = self.outfit.borrow();
        let (crown, floor) = scene::figure_span(outfit.figure.height);
        let (y1, y2) = (crown * height, floor * height);
        let x = 44.0_f64.min(width * 0.1);
        let mid = (y1 + y2) / 2.0;
        let leader = y1 + (y2 - y1) * 0.36;
        let lx = width * 0.5 + (width * 0.22).min(120.0);
        let cm = data::round(outfit.figure.height * 100.0).to_string();
        let layer = match outfit.layered().last() {
            Some(w) => {
                self.say("layer").replace("__NAME__", &self.name(w.0).to_lowercase()).replace("__MM__", &mm(w.0))
            }
            None => self.say("bare"),
        };
        let svg = format!(
            "<svg class=\"sv-dim\" aria-hidden=\"true\" focusable=\"false\" \
             style=\"inset-inline-start:{left}px;top:{top}px;width:{width}px;height:{height}px\" \
             viewBox=\"0 0 {width} {height}\"><g class=\"sv-dim-line\"><path d=\"M{x} {y2}V{y1}\"></path>\
             <path d=\"M{} {}L{x} {y1}L{} {}M{} {}L{x} {y2}L{} {}\"></path>\
             <path d=\"M{} {y1}H{}M{} {y2}H{}\"></path></g>\
             <text class=\"sv-dim-text\" x=\"{}\" y=\"{mid}\" dominant-baseline=\"middle\">{}</text>\
             <g class=\"sv-dim-line\"><path d=\"M{lx} {leader}H{}\"></path><circle cx=\"{lx}\" cy=\"{leader}\" r=\"3\"></circle></g>\
             <text class=\"sv-dim-text\" x=\"{}\" y=\"{}\" text-anchor=\"end\">{}</text></svg>",
            x - 5.0,
            y1 + 9.0,
            x + 5.0,
            y1 + 9.0,
            x - 5.0,
            y2 - 9.0,
            x + 5.0,
            y2 - 9.0,
            x - 12.0,
            x + 12.0,
            x - 12.0,
            x + 12.0,
            x + 12.0,
            escape(&self.say("height").replace("__CM__", &cm)),
            width - 14.0,
            width - 14.0,
            leader - 8.0,
            escape(&layer),
        );
        let _ = frame.insert_adjacent_html("beforeend", &svg);
    }
}

/// Marks the chosen dye among a group of chips.
fn chips(group: &Element, name: &str, chosen: &str) {
    for chip in within(group, &format!("[{name}]")) {
        let on = attr(&chip, name) == chosen;
        set_attr(&chip, "aria-pressed", Some(if on { "true" } else { "false" }));
        chip.set_class_name(&attr(&chip, if on { "data-on" } else { "data-off" }));
    }
}

fn limits(kind: &str) -> (f64, f64) {
    if kind == "height" { (data::HEIGHT_MIN, data::HEIGHT_MAX) } else { (0.0, 1.0) }
}

pub fn start() {
    let Some(root) = one(".sv[data-studio]") else { return };
    let look = data::find_look(&attr(&root, "data-studio"));
    let studio = Rc::new(Studio {
        root: root.clone(),
        outfit: RefCell::new(look.map_or_else(data::default_outfit, data::Look::outfit)),
        scene: RefCell::new(None),
        visible: Cell::new(true),
        queued: Cell::new(false),
    });
    stage(&studio);
    controls(&studio);
    sliders(&studio);
    dimensions(&studio);
}

/// What a press on any of the studio's buttons does.
fn controls(studio: &Rc<Studio>) {
    let s = studio.clone();
    on(&studio.root, "click", move |event| {
        let button =
            event.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("button").ok()?);
        let Some(button) = button else { return };
        let get = |name: &str| button.get_attribute(name);
        let swatch = |id: &str| data::SWATCHES.into_iter().find(|s| *s == id);
        if let Some(id) = get("data-wear") {
            s.change(|o| o.wear(&id));
        } else if let Some(id) = get("data-preset") {
            if let Some((_, worn)) = data::PRESETS.iter().find(|p| p.0 == id) {
                s.change(|mut o| {
                    o.worn.clear();
                    worn.iter().fold(o, |o, g| o.wear(g))
                });
            }
        } else if get("data-start-over").is_some() {
            s.change(|_| data::default_outfit());
        } else if let Some(tone) = get("data-tone").and_then(|id| swatch(&id)) {
            s.change(|mut o| {
                o.tone = tone;
                o
            });
        } else if let Some(dye) = get("data-dye").and_then(|id| swatch(&id)) {
            let row = button.closest("[data-garment]").ok().flatten().map(|r| attr(&r, "data-garment"));
            if let Some(id) = row {
                s.change(|o| o.dye(&id, dye));
            }
        } else if let Some(id) = get("data-take-off") {
            s.change(|mut o| {
                o.worn.retain(|w| w.0 != id);
                o
            });
        } else if let Some(turn) = get("data-turn") {
            s.with(|scene| match turn.as_str() {
                "left" => scene.nudge(-FRAC_PI_4),
                "right" => scene.nudge(FRAC_PI_4),
                _ => scene.home(),
            });
        }
    });
}

/// The three figure sliders (`components/ui/slider.tsx`): a press or drag anywhere on one, and the keys on its thumb.
fn sliders(studio: &Rc<Studio>) {
    for slider in within(&studio.root, "[data-figure]") {
        let kind = attr(&slider, "data-figure");
        let held = Rc::new(Cell::new(false));
        let value_at = {
            let (slider, kind) = (slider.clone(), kind.clone());
            move |event: &PointerEvent| {
                let rect = slider.get_bounding_client_rect();
                let width = if rect.width() > 0.0 { rect.width() } else { 1.0 };
                let (min, max) = limits(&kind);
                min + ((f64::from(event.client_x()) - rect.left()) / width).clamp(0.0, 1.0) * (max - min)
            }
        };
        on(&slider, "pointerdown", {
            let (s, slider, kind, held, value_at) =
                (studio.clone(), slider.clone(), kind.clone(), held.clone(), value_at.clone());
            move |event| {
                let Ok(event) = event.dyn_into::<PointerEvent>() else { return };
                if event.button() != 0 {
                    return;
                }
                event.prevent_default();
                let _ = slider.set_pointer_capture(event.pointer_id());
                held.set(true);
                s.set_figure(&kind, value_at(&event));
                if let Some(thumb) = child(&slider, "[role='slider']") {
                    focus(&thumb);
                }
            }
        });
        on(&slider, "pointermove", {
            let (s, slider, kind, held, value_at) =
                (studio.clone(), slider.clone(), kind.clone(), held.clone(), value_at.clone());
            move |event| {
                let Ok(event) = event.dyn_into::<PointerEvent>() else { return };
                if held.get() && slider.has_pointer_capture(event.pointer_id()) {
                    s.set_figure(&kind, value_at(&event));
                }
            }
        });
        for name in ["pointerup", "pointercancel"] {
            let held = held.clone();
            on(&slider, name, move |_| held.set(false));
        }
        on(&slider, "keydown", {
            let (s, kind) = (studio.clone(), kind.clone());
            move |event| {
                let Ok(event) = event.dyn_into::<KeyboardEvent>() else { return };
                let figure = s.outfit.borrow().figure;
                let current = match kind.as_str() {
                    "height" => figure.height,
                    "build" => figure.build,
                    _ => figure.taper,
                };
                let (min, max) = limits(&kind);
                let step = if event.shift_key() { 0.1 } else { 0.01 };
                let next = match event.key().as_str() {
                    "ArrowRight" | "ArrowUp" => current + step,
                    "ArrowLeft" | "ArrowDown" => current - step,
                    "PageUp" => current + 0.1,
                    "PageDown" => current - 0.1,
                    "Home" => min,
                    "End" => max,
                    _ => return,
                };
                event.prevent_default();
                s.set_figure(&kind, next);
            }
        });
    }
}

/// The canvas, its sizing, its ink and the gesture on it. Without WebGL the stage says so and the wardrobe still works.
fn stage(studio: &Rc<Studio>) {
    let Some(host) = child(&studio.root, ".rmhfash-stage") else { return };
    let canvas = document().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok());
    let Some(canvas) = canvas else { return };
    // As `detectTier` would have it, without reading the GPU's name: less on a phone.
    let (max_dpr, antialias) = if matches("(pointer: coarse)") { (1.25, false) } else { (1.5, true) };
    let dpr = window().device_pixel_ratio().max(0.1).min(max_dpr);
    let Some(mut scene) = Scene::new(&canvas, antialias) else {
        unavailable(studio, &host);
        return;
    };
    set_attr(&canvas, "role", Some("img"));
    set_attr(&canvas, "aria-label", Some(&studio.description()));
    if host.append_child(&canvas).is_err() {
        return;
    }
    scene.set_paint(&host);
    scene.set_outfit(&studio.outfit.borrow());
    *studio.scene.borrow_mut() = Some(scene);
    if still() {
        text(&studio.root, "[data-hint]", &studio.say("hint-reduced"));
    }

    let resized = Closure::<dyn FnMut(js_sys::Array)>::new({
        let (studio, host) = (studio.clone(), host.clone());
        move |_: js_sys::Array| {
            let (width, height) = (f64::from(host.client_width()), f64::from(host.client_height()));
            studio.with(|scene| scene.resize(width, height, dpr));
        }
    });
    if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
        observer.observe(&host);
        resized.forget();
    }
    observe(std::slice::from_ref(&host), "0px", {
        let studio = studio.clone();
        move |_, seen| {
            studio.visible.set(seen);
            studio.kick();
        }
    });
    let repaint = Closure::<dyn FnMut()>::new({
        let (studio, host) = (studio.clone(), host.clone());
        move || studio.with(|scene| scene.set_paint(&host))
    });
    if let Ok(observer) = MutationObserver::new(repaint.as_ref().unchecked_ref()) {
        let options = MutationObserverInit::new();
        options.set_attributes(true);
        options.set_attribute_filter(&js_sys::Array::of2(&"class".into(), &"style".into()));
        let _ = observer.observe_with_options(&brand::html(), &options);
        repaint.forget();
    }
    on(&canvas, "webglcontextlost", {
        let (studio, host) = (studio.clone(), host.clone());
        move |event| {
            event.prevent_default();
            studio.scene.borrow_mut().take();
            unavailable(&studio, &host);
        }
    });
    gesture(studio, &canvas);
}

fn unavailable(studio: &Rc<Studio>, host: &Element) {
    if let Some(words) = child(&studio.root, "template[data-unavailable]") {
        host.set_inner_html(&words.inner_html());
    }
    text(&studio.root, "[data-hint]", &studio.say("hint-static"));
    if let Some(turns) = child(&studio.root, "[data-turns]") {
        turns.remove();
    }
}

/// The speed of a gesture over its last 100 ms.
#[derive(Default)]
struct Speed(Vec<(f64, f64)>);

impl Speed {
    fn add(&mut self, position: f64, time: f64) {
        self.0.push((position, time));
        while self.0.len() > 2 && self.0.first().is_some_and(|s| s.1 < time - 100.0) {
            self.0.remove(0);
        }
    }

    fn get(&self) -> f64 {
        match (self.0.first(), self.0.last()) {
            (Some(a), Some(b)) if self.0.len() > 1 && b.1 > a.1 => (b.0 - a.0) / (b.1 - a.1) * 1000.0,
            _ => 0.0,
        }
    }
}

#[derive(Default)]
struct Drag {
    pointer: Option<i32>,
    x: f64,
    y: f64,
    travelled: f64,
    across: Speed,
    down: Speed,
}

fn gesture(studio: &Rc<Studio>, canvas: &HtmlCanvasElement) {
    let drag = Rc::new(RefCell::new(Drag::default()));
    let listen = |name: &str, mut run: Box<dyn FnMut(&PointerEvent)>| {
        on(canvas, name, move |event| {
            if let Ok(event) = event.dyn_into::<PointerEvent>() {
                run(&event);
            }
        });
    };
    let at = |event: &PointerEvent| (f64::from(event.client_x()), f64::from(event.client_y()));

    let (s, d, c) = (studio.clone(), drag.clone(), canvas.clone());
    listen(
        "pointerdown",
        Box::new(move |event| {
            if d.borrow().pointer.is_some() {
                return;
            }
            let (x, y) = at(event);
            {
                let mut drag = d.borrow_mut();
                (drag.pointer, drag.x, drag.y, drag.travelled) = (Some(event.pointer_id()), x, y, 0.0);
                drag.across = Speed::default();
                drag.down = Speed::default();
                drag.across.add(x, event.time_stamp());
                drag.down.add(y, event.time_stamp());
            }
            let _ = c.set_pointer_capture(event.pointer_id());
            s.with(Scene::grab);
        }),
    );
    let (s, d) = (studio.clone(), drag.clone());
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
        let (s, d, c) = (studio.clone(), drag.clone(), canvas.clone());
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
                // A press that never really moved is a poke, not a throw of no speed.
                if travelled <= POKE_SLOP {
                    let (x, y) = at(event);
                    let rect = c.get_bounding_client_rect();
                    s.with(|scene| {
                        scene.poke(
                            (x - rect.left()) / rect.width() * 2.0 - 1.0,
                            -((y - rect.top()) / rect.height() * 2.0 - 1.0),
                        );
                        scene.release(0.0, 0.0);
                    });
                } else {
                    s.with(|scene| scene.release(vx, vy));
                }
            }),
        );
    }
}

/// Keeps the overlay the size of the stage, which sticks beside the wardrobe on wide screens.
fn dimensions(studio: &Rc<Studio>) {
    let queue = coalesced({
        let studio = studio.clone();
        move || studio.measure()
    });
    let resized = Closure::<dyn FnMut()>::new(queue.clone());
    if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
        for selector in [".sv-frame", ".rmhfash-stage"] {
            if let Some(element) = child(&studio.root, selector) {
                observer.observe(&element);
            }
        }
        resized.forget();
    }
    on(&window(), "scroll", {
        let queue = queue.clone();
        move |_| queue()
    });
    queue();
}
