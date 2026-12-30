//! The page flythrough (`components/venture-fx/Flythrough.tsx` and `flythrough-math.ts`): a toggle hangs the four rooms
//! one behind another and the camera flies through them as the reader scrolls, catching up with the scroll over 0.6s.
//! Not offered under Still.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{document, on, one, passive, set_attr, window, within};
use wasm_bindgen::prelude::*;
use web_sys::{
    Element, MutationObserver, MutationObserverInit, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition,
    ScrollToOptions,
};

use super::{attr, child, computed, create, now, set_style, viewport};

const PER_SECTION: f64 = 0.9;

#[derive(Clone, Copy)]
struct Plane {
    x: f64,
    y: f64,
    z: f64,
    ry: f64,
}

/// Where section `i` hangs: the first square on the axis, then alternating sides.
fn plane_at(i: usize, depth: f64, spread: f64, dir: f64) -> Plane {
    let side = match i {
        0 => 0.0,
        i if i % 2 == 1 => -1.0,
        _ => 1.0,
    };
    Plane {
        x: side * spread * dir,
        y: if i == 0 { 0.0 } else { (i % 3) as f64 * 14.0 - 14.0 },
        z: -(i as f64) * depth,
        ry: -side * 9.0 * dir,
    }
}

struct Flight {
    root: Element,
    stage_world: Element,
    bar: Element,
    toggle: Element,
    sections: Vec<Element>,
    on: Cell<bool>,
    landing: Cell<usize>,
    /// The camera's fractional section.
    at: Cell<f64>,
    depth: Cell<f64>,
    spread: Cell<f64>,
    dir: Cell<f64>,
    /// Progress: from, to, when it set out; and whether frames are running.
    scrub: RefCell<(f64, f64, f64)>,
    intro: Cell<f64>,
    running: Cell<bool>,
}

impl Flight {
    fn render(&self, progress: f64) {
        let n = self.sections.len();
        let (depth, spread, dir) = (self.depth.get(), self.spread.get(), self.dir.get());
        let at = progress.clamp(0.0, 1.0) * (n - 1) as f64;
        let i = (at.floor() as usize).min(n - 1);
        let f = at - i as f64;
        let a = plane_at(i, depth, spread, dir);
        let b = plane_at((i + 1).min(n - 1), depth, spread, dir);
        let t = ((f - 0.15) / 0.7).clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        let (x, y, z) = (a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, at * depth);
        self.at.set(at);
        set_style(&self.stage_world, "transform", &format!("translate3d({:.1}px, {:.1}px, {z:.1}px)", -x, -y));
        for (i, el) in self.sections.iter().enumerate() {
            let pl = plane_at(i, depth, spread, dir);
            let dz = pl.z + z;
            let opacity = if dz > 0.0 {
                (1.0 - dz / (depth * 0.45)).max(0.0)
            } else {
                (1.0 - (-dz / depth - 1.0).max(0.0) / 3.2).max(0.12)
            };
            set_style(
                el,
                "transform",
                &format!("translate(-50%, -50%) translate3d({}px, {}px, {}px) rotateY({}deg)", pl.x, pl.y, pl.z, pl.ry),
            );
            set_style(el, "opacity", &format!("{opacity:.3}"));
            set_style(el, "visibility", if opacity < 0.01 { "hidden" } else { "visible" });
        }
    }

    /// The progress now: an exponential ease over 0.6s toward where the scroll is.
    fn progress(&self) -> (f64, bool) {
        let (from, to, since) = *self.scrub.borrow();
        let t = ((now() - since) / 600.0).clamp(0.0, 1.0);
        let eased = if t >= 1.0 { 1.0 } else { 1.0 - 2f64.powf(-10.0 * t) };
        (from + (to - from) * eased, t >= 1.0)
    }

    fn travel(&self) -> f64 {
        let height = self.root.dyn_ref::<web_sys::HtmlElement>().map_or(0, |e| e.offset_height());
        f64::from(height) - viewport().1
    }

    fn top(&self) -> f64 {
        self.root.get_bounding_client_rect().top() + window().scroll_y().unwrap_or(0.0)
    }

    fn scrolled(self: &Rc<Self>) {
        let travel = self.travel();
        if !self.on.get() || travel <= 0.0 {
            return;
        }
        let target = ((window().scroll_y().unwrap_or(0.0) - self.top()) / travel).clamp(0.0, 1.0);
        if (target - self.scrub.borrow().1).abs() > 1e-6 {
            let from = self.progress().0;
            *self.scrub.borrow_mut() = (from, target, now());
            self.run();
        }
    }

    fn run(self: &Rc<Self>) {
        if !self.running.replace(true) {
            self.clone().tick();
        }
    }

    fn tick(self: Rc<Self>) {
        brand::frame(move |_| {
            if !self.on.get() {
                self.running.set(false);
                return;
            }
            let (progress, arrived) = self.progress();
            self.render(progress);
            let t = ((now() - self.intro.get()) / 600.0).clamp(0.0, 1.0);
            set_style(&self.stage_world, "opacity", &(1.0 - (1.0 - t).powi(3)).to_string());
            if arrived && t >= 1.0 {
                self.running.set(false);
            } else {
                self.tick();
            }
        });
    }

    /// The section nearest the middle of the window on the flat page.
    fn flat_nearest(&self) -> usize {
        let mid = viewport().1 / 2.0;
        let distance = |s: &Element| {
            let r = s.get_bounding_client_rect();
            if r.top() <= mid && r.bottom() >= mid { 0.0 } else { (r.top() - mid).abs().min((r.bottom() - mid).abs()) }
        };
        let all = self.sections.iter().enumerate();
        all.min_by(|a, b| distance(a.1).total_cmp(&distance(b.1))).map_or(0, |(i, _)| i)
    }

    fn set_mode(self: &Rc<Self>, to: bool, target: Option<usize>) {
        if to == self.on.get() {
            return;
        }
        let n = self.sections.len();
        let nearest = (self.at.get().round().max(0.0) as usize).min(n - 1);
        self.landing.set(target.unwrap_or_else(|| if to { self.flat_nearest() } else { nearest }));
        self.on.set(to);
        let _ = self.root.class_list().toggle_with_force("vfx-fly-on", to);
        set_attr(&self.toggle, "aria-pressed", Some(if to { "true" } else { "false" }));
        self.toggle.set_text_content(Some(&attr(&self.root, if to { "data-exit" } else { "data-enter" })));
        for section in &self.sections {
            if let Some(body) = child(section, ".vfx-fly-body") {
                set_attr(&body, "inert", to.then_some(""));
            }
        }
        if to {
            self.enter();
        } else {
            self.leave();
        }
    }

    fn enter(self: &Rc<Self>) {
        let n = self.sections.len();
        self.dir.set(if computed(&self.root, "direction") == "rtl" { -1.0 } else { 1.0 });
        let phone = viewport().0 < 700.0;
        self.depth.set(if phone { 1400.0 * 0.75 } else { 1400.0 });
        self.spread.set(if phone { 260.0 * 0.35 } else { 260.0 });
        set_style(&self.root, "--vfx-fly-len", &format!("{}svh", (n as f64 * PER_SECTION).max(2.0) * 100.0));
        self.section_list();
        let p = if n <= 1 { 0.0 } else { self.landing.get() as f64 / (n - 1) as f64 };
        *self.scrub.borrow_mut() = (p, p, now() - 600.0);
        self.intro.set(now());
        set_style(&self.stage_world, "opacity", "0");
        self.render(p);
        let to = ScrollToOptions::new();
        to.set_top(self.top() + p * self.travel());
        to.set_behavior(ScrollBehavior::Instant);
        window().scroll_to_with_scroll_to_options(&to);
        self.run();
    }

    fn leave(&self) {
        if let Some(nav) = child(&self.bar, ".vfx-fly-nav") {
            nav.remove();
        }
        for name in ["transform", "opacity"] {
            set_style(&self.stage_world, name, "");
        }
        set_style(&self.root, "--vfx-fly-len", "");
        for section in &self.sections {
            for name in ["transform", "opacity", "visibility"] {
                set_style(section, name, "");
            }
        }
        if let Some(target) = self.sections.get(self.landing.get()) {
            let how = ScrollIntoViewOptions::new();
            how.set_block(ScrollLogicalPosition::Start);
            how.set_behavior(ScrollBehavior::Instant);
            target.scroll_into_view_with_scroll_into_view_options(&how);
        }
    }

    /// The list of sections shown in 3D.
    fn section_list(self: &Rc<Self>) {
        let (Some(nav), Some(list)) = (create("nav", "vfx-fly-nav"), create("ol", "")) else { return };
        set_attr(&nav, "aria-label", Some(&attr(&self.root, "data-nav")));
        for (i, section) in self.sections.iter().enumerate() {
            let (Some(item), Some(button)) = (create("li", ""), create("button", "")) else { return };
            set_attr(&button, "type", Some("button"));
            button.set_text_content(Some(&attr(section, "data-fly-label")));
            let flight = self.clone();
            on(&button, "click", move |_| flight.set_mode(false, Some(i)));
            let _ = item.append_child(&button);
            let _ = list.append_child(&item);
        }
        let _ = nav.append_child(&list);
        let _ = self.bar.append_child(&nav);
    }
}

pub fn start() {
    let Some(root) = one(".vfx-fly") else { return };
    let Some(world) = child(&root, ".vfx-fly-world") else { return };
    let sections = within(&world, ".vfx-fly-section");
    let (Some(bar), Some(toggle)) = (create("div", "vfx-fly-bar"), create("button", "")) else { return };
    if sections.is_empty() {
        return;
    }
    toggle.set_class_name(&format!("vfx-fly-toggle {}", attr(&root, "data-toggle")));
    set_attr(&toggle, "type", Some("button"));
    set_attr(&toggle, "aria-pressed", Some("false"));
    toggle.set_text_content(Some(&attr(&root, "data-enter")));
    let _ = bar.append_child(&toggle);
    let flight = Rc::new(Flight {
        root: root.clone(),
        stage_world: world.clone(),
        bar,
        toggle: toggle.clone(),
        sections,
        on: Cell::new(false),
        landing: Cell::new(0),
        at: Cell::new(0.0),
        depth: Cell::new(1400.0),
        spread: Cell::new(260.0),
        dir: Cell::new(1.0),
        scrub: RefCell::new((0.0, 0.0, 0.0)),
        intro: Cell::new(0.0),
        running: Cell::new(false),
    });
    // The bar is there only where motion is allowed, and follows the setting.
    let offer = {
        let flight = flight.clone();
        move || {
            if brand::still() {
                flight.set_mode(false, None);
                flight.bar.remove();
            } else if flight.bar.parent_node().is_none() {
                let _ = flight.root.prepend_with_node_1(&flight.bar);
            }
        }
    };
    offer();
    let changed = Closure::<dyn FnMut()>::new(offer);
    if let (Ok(observer), Some(html)) =
        (MutationObserver::new(changed.as_ref().unchecked_ref()), document().document_element())
    {
        let options = MutationObserverInit::new();
        options.set_attributes(true);
        options.set_attribute_filter(&js_sys::Array::of1(&"data-jelly-motion".into()));
        let _ = observer.observe_with_options(&html, &options);
    }
    changed.forget();

    on(&toggle, "click", {
        let flight = flight.clone();
        move |_| flight.set_mode(!flight.on.get(), None)
    });
    passive(&window(), "scroll", {
        let flight = flight.clone();
        move |_| flight.scrolled()
    });
    on(&window(), "keydown", {
        let flight = flight.clone();
        move |e| {
            let key = js_sys::Reflect::get(&e, &"key".into()).ok().and_then(|k| k.as_string());
            if key.as_deref() == Some("Escape") {
                flight.set_mode(false, None);
            }
        }
    });
    on(&world, "click", move |e| {
        let Some(target) = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else { return };
        if !flight.on.get() {
            return;
        }
        if let Some(i) = flight.sections.iter().position(|s| s.contains(Some(&target))) {
            flight.set_mode(false, Some(i));
        }
    });
}
