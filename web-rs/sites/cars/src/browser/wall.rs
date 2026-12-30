//! The mews wall (`motion/useWall.ts`): wide, scroll walks it sideways and the pointer is a lantern.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{document, frame, matches, observe, on, one, passive, set_attr, still, window, within};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, PointerEvent};

use super::{closest, set_style, still_changed, unset_style};

/// Wide enough to pin. Narrower, the wall is a strip swiped along.
const WALL_QUERY: &str = "(min-width: 900px) and (min-height: 560px)";
const FINE: &str = "(pointer: fine)";
/// How quickly the doors catch the scroll: the time constant of the ease, in ms.
const SCRUB_MS: f64 = 120.0;

struct Wall {
    root: HtmlElement,
    runway: HtmlElement,
    track: HtmlElement,
    doors: Vec<Element>,
    lights: Vec<Element>,
    bricks: Vec<Element>,
    rtl: bool,
    /* the lantern */
    px: Cell<f64>,
    py: Cell<f64>,
    lit: RefCell<Option<Element>>,
    visible: Cell<bool>,
    queued: Cell<bool>,
    /* the travel */
    travelling: Cell<bool>,
    near: Cell<bool>,
    stepping: Cell<bool>,
    dist: Cell<f64>,
    x: Cell<f64>,
    goal: Cell<f64>,
    last: Cell<f64>,
}

impl Wall {
    fn lighting(&self) -> bool {
        self.root.get_attribute("data-mode").as_deref() == Some("lit")
    }

    /// Lights the door nearest the lantern. Reads come before writes, so a frame lays out once.
    fn paint(&self) {
        self.queued.set(false);
        if self.lighting() {
            let base = self.root.get_bounding_client_rect();
            let mut best: Option<(&Element, f64)> = None;
            for door in &self.doors {
                let r = door.get_bounding_client_rect();
                let centre = r.left() - base.left() + r.width() / 2.0;
                let distance = (centre - self.px.get()).abs() - r.width() / 2.0;
                if best.is_none_or(|(_, d)| distance < d) {
                    best = Some((door, distance));
                }
            }
            let best = best.map(|(door, _)| door.clone());
            let mut lit = self.lit.borrow_mut();
            if best != *lit {
                if let Some(door) = lit.as_ref() {
                    let _ = door.class_list().remove_1("is-lit");
                }
                if let Some(door) = &best {
                    let _ = door.class_list().add_1("is-lit");
                }
                *lit = best;
            }
        }
        for light in &self.lights {
            set_style(light, "--lx", &format!("{}px", self.px.get()));
            set_style(light, "--ly", &format!("{}px", self.py.get()));
        }
    }

    fn schedule(self: &Rc<Self>) {
        if !self.queued.replace(true) {
            let wall = self.clone();
            frame(move |_| wall.paint());
        }
    }

    fn set_mode(&self) {
        if matches(FINE) && matches(WALL_QUERY) && !still() {
            set_attr(&self.root, "data-mode", Some("lit"));
            self.paint();
        } else {
            set_attr(&self.root, "data-mode", None);
            if let Some(door) = self.lit.borrow_mut().take() {
                let _ = door.class_list().remove_1("is-lit");
            }
        }
    }

    /// The lantern follows the pointer only while the wall is in view.
    fn follows(&self) -> bool {
        self.visible.get() && !document().hidden() && matches(FINE)
    }

    fn measure(&self) {
        let dist = f64::from(self.track.scroll_width() - self.root.client_width() + 48).max(0.0);
        self.dist.set(dist);
        set_style(&self.runway, "--run", &format!("{dist}px"));
    }

    fn target(&self) -> f64 {
        let top = self.runway.get_bounding_client_rect().top();
        let dist = self.dist.get();
        if dist > 0.0 { (-top / dist).clamp(0.0, 1.0) * dist } else { 0.0 }
    }

    fn apply(self: &Rc<Self>) {
        let sign = if self.rtl { 1.0 } else { -1.0 };
        let x = format!("{}px", sign * self.x.get());
        set_style(&self.track, "transform", &format!("translate3d({x}, 0, 0)"));
        for brick in &self.bricks {
            set_style(brick, "--tx", &x);
        }
        self.schedule();
    }

    fn step(self: &Rc<Self>) {
        if !self.stepping.replace(true) {
            let wall = self.clone();
            frame(move |now| wall.advance(now));
        }
    }

    fn advance(self: &Rc<Self>, now: f64) {
        self.stepping.set(false);
        if !self.travelling.get() {
            return;
        }
        let last = self.last.replace(now);
        let dt = if last > 0.0 { (now - last).min(64.0) } else { 16.0 };
        let (mut x, goal) = (self.x.get(), self.goal.get());
        x += (goal - x) * (1.0 - (-dt / SCRUB_MS).exp());
        if (goal - x).abs() < 0.5 {
            x = goal;
        }
        self.x.set(x);
        self.apply();
        if x != goal {
            self.step();
        } else {
            self.last.set(0.0);
        }
    }

    fn scrolled(self: &Rc<Self>) {
        if !self.travelling.get() || !self.near.get() || document().hidden() {
            return;
        }
        self.goal.set(self.target());
        if self.goal.get() != self.x.get() {
            self.step();
        }
    }

    fn jump(self: &Rc<Self>) {
        self.goal.set(self.target());
        self.x.set(self.goal.get());
        self.apply();
    }

    fn resized(self: &Rc<Self>) {
        if self.travelling.get() {
            self.measure();
            self.jump();
        }
    }

    /// Starts or ends the sideways travel as the window and the Still setting allow.
    fn travel(self: &Rc<Self>) {
        let allowed = matches(WALL_QUERY) && !still();
        if allowed == self.travelling.get() {
            return;
        }
        self.travelling.set(allowed);
        if allowed {
            self.measure();
            self.jump();
        } else {
            self.last.set(0.0);
            unset_style(&self.runway, "--run");
            unset_style(&self.track, "transform");
            for brick in &self.bricks {
                unset_style(brick, "--tx");
            }
        }
    }

    /// The door's middle, from the wall's corner.
    fn lamp_to(self: &Rc<Self>, door: &Element) {
        let r = door.get_bounding_client_rect();
        let base = self.root.get_bounding_client_rect();
        self.px.set(r.left() - base.left() + r.width() / 2.0);
        self.py.set(r.top() - base.top() + r.height() / 2.0);
        self.schedule();
    }

    /// A focused door is scrolled into view, so the travel never hides it from Tab.
    fn bring(self: &Rc<Self>, door: &Element) {
        let dist = self.dist.get();
        let Some(door) = door.dyn_ref::<HtmlElement>() else { return };
        if !self.travelling.get() || dist <= 0.0 {
            return;
        }
        let left = if self.rtl {
            self.track.client_width() - (door.offset_left() + door.offset_width())
        } else {
            door.offset_left()
        };
        let want = (f64::from(left) - f64::from(self.root.client_width() - door.offset_width()) / 2.0).clamp(0.0, dist);
        let top = self.runway.get_bounding_client_rect().top() + window().scroll_y().unwrap_or_default();
        window().scroll_to_with_x_and_y(0.0, top + want);
        self.jump();
    }
}

fn element(selector: &str) -> Option<HtmlElement> {
    one(selector)?.dyn_into().ok()
}

pub fn start() {
    let (Some(root), Some(runway), Some(track)) = (element(".mh-wall"), element(".mh-run"), element(".mh-doors"))
    else {
        return;
    };
    let rtl = window()
        .get_computed_style(&root)
        .ok()
        .flatten()
        .and_then(|style| style.get_property_value("direction").ok())
        .is_some_and(|direction| direction == "rtl");
    let wall = Rc::new(Wall {
        doors: within(&root, ".mh-door"),
        lights: within(&root, ".mh-brick-lit, .mh-lamp"),
        bricks: within(&root, ".mh-brick"),
        px: Cell::new(f64::from(root.client_width()) * 0.32),
        py: Cell::new(f64::from(root.client_height()) * 0.5),
        root,
        runway,
        track,
        rtl,
        lit: RefCell::new(None),
        visible: Cell::new(false),
        queued: Cell::new(false),
        travelling: Cell::new(false),
        near: Cell::new(false),
        stepping: Cell::new(false),
        dist: Cell::new(0.0),
        x: Cell::new(0.0),
        goal: Cell::new(0.0),
        last: Cell::new(0.0),
    });

    observe(&[wall.root.clone().into()], "0px", {
        let wall = wall.clone();
        move |_, seen| wall.visible.set(seen)
    });
    passive(&wall.root, "pointermove", {
        let wall = wall.clone();
        move |event| {
            let Some(pointer) = event.dyn_ref::<PointerEvent>() else { return };
            if !wall.follows() {
                return;
            }
            let r = wall.root.get_bounding_client_rect();
            wall.px.set(f64::from(pointer.client_x()) - r.left());
            wall.py.set(f64::from(pointer.client_y()) - r.top());
            wall.schedule();
        }
    });
    on(&wall.root, "focusin", {
        let wall = wall.clone();
        move |event| {
            let Some(door) = closest(&event, ".mh-door") else { return };
            wall.bring(&door);
            wall.lamp_to(&door);
        }
    });
    observe(&[wall.runway.clone().into()], "0px", {
        let wall = wall.clone();
        move |_, seen| {
            wall.near.set(seen);
            if seen {
                wall.scrolled();
            }
        }
    });
    passive(&window(), "scroll", {
        let wall = wall.clone();
        move |_| wall.scrolled()
    });
    passive(&window(), "resize", {
        let wall = wall.clone();
        move |_| wall.resized()
    });
    // Late fonts and the brick change the track's width.
    on(&window(), "load", {
        let wall = wall.clone();
        move |_| wall.resized()
    });

    let changed = {
        let wall = wall.clone();
        move || {
            wall.set_mode();
            wall.travel();
        }
    };
    changed();
    for query in [FINE, WALL_QUERY] {
        if let Ok(Some(list)) = window().match_media(query) {
            let changed = changed.clone();
            on(&list, "change", move |_| changed());
        }
    }
    still_changed(changed);
}
