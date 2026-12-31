//! The keynote hall (`components/rmhtech/keynote/KeynoteHall.tsx`): the server's flat row of nine photographs, made into
//! a ring that page scrolling turns. Under Still it stays the row.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, HtmlElement, KeyboardEvent, PointerEvent, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition,
    ScrollToOptions,
};

use super::super::dom::{all, find, number, parsed, set_attr, set_style};
use super::super::motion::{computed, motion_still};
use super::super::{field, listen};
use crate::i18n::use_t;

const TOTAL: usize = 9;
const STEP_DEG: f64 = 360.0 / 9.0;
/// The years of the nine photographs (`keynote/photos.ts`), in the order they hang.
const YEARS: [&str; TOTAL] = ["1972", "1984", "2005", "2007", "2007", "2008", "2010", "2010", "2010"];

struct Hall {
    stage: Element,
    bar: Element,
    track: HtmlElement,
    pin: HtmlElement,
    /// The `<ol>`: the row, then the ring.
    list: HtmlElement,
    faces: Vec<Element>,
    /// The picture of each face, out of the page until the face can be seen.
    pictures: Vec<Option<(Element, Element)>>,
    places: [&'static str; TOTAL],
    ring: Cell<bool>,
    at: Cell<usize>,
    travel: Cell<f64>,
    per_px: Cell<f64>,
    /// No settling before this moment.
    hold: Cell<f64>,
    touching: Cell<bool>,
    near: Cell<bool>,
    framed: Cell<bool>,
    /// Counts scrolls, so that only the last one's timer settles.
    turn: Cell<u32>,
    drag: RefCell<Option<(i32, f64, bool)>>,
    dragged: Cell<bool>,
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn scroll_y() -> f64 {
    window().scroll_y().unwrap_or(0.0)
}

fn scroll(top: f64, by: bool, behavior: ScrollBehavior) {
    let options = ScrollToOptions::new();
    options.set_top(top);
    options.set_behavior(behavior);
    if by {
        window().scroll_by_with_scroll_to_options(&options);
    } else {
        window().scroll_to_with_scroll_to_options(&options);
    }
}

pub(super) fn attach(root: &Element) {
    let (Some(section), Some(stage), Some(bar), Some(track), Some(pin), Some(list)) = (
        find::<Element>(root, ".kn-hall"),
        find::<Element>(root, ".kn-stage"),
        find::<Element>(root, ".kn-bar"),
        find::<HtmlElement>(root, ".kn-track"),
        find::<HtmlElement>(root, ".kn-pin"),
        find::<HtmlElement>(root, ".kn-row"),
    ) else {
        return;
    };
    let faces = all::<Element>(&list, ".kn-face");
    if faces.len() != TOTAL {
        return;
    }
    let t = use_t("c-rmhtech");
    let places = [
        t.s("keynote.hall.1972.place", "Homestead High School yearbook, Cupertino"),
        t.s("keynote.hall.1984.place", "With the first Macintosh, January"),
        t.s("keynote.hall.2005.place", "On stage at Macworld, San Francisco"),
        t.s("keynote.hall.2007a.place", "In conversation at D5, Carlsbad"),
        t.s("keynote.hall.2007b.place", "Keynote, Worldwide Developers Conference"),
        t.s("keynote.hall.2008.place", "Keynote, Macworld, San Francisco"),
        t.s("keynote.hall.2010a.place", "Keynote, Worldwide Developers Conference"),
        t.s("keynote.hall.2010b.place", "Introducing a tablet, San Francisco"),
        t.s("keynote.hall.2010c.place", "The same smile, as the first Macintosh would have drawn it"),
    ];
    let pictures = faces
        .iter()
        .map(|face| {
            let button = find::<Element>(face, ".kn-print")?;
            let image = find::<Element>(&button, "img")?;
            Some((button, image))
        })
        .collect();
    let hall = Rc::new(Hall {
        stage,
        bar,
        track,
        pin,
        list,
        faces,
        pictures,
        places,
        ring: Cell::new(false),
        at: Cell::new(0),
        travel: Cell::new(1.0),
        per_px: Cell::new(1.0),
        hold: Cell::new(0.0),
        touching: Cell::new(false),
        near: Cell::new(false),
        framed: Cell::new(false),
        turn: Cell::new(0),
        drag: RefCell::new(None),
        dragged: Cell::new(false),
    });
    hall.mode(&section, !motion_still());
    let (still, told) = (hall.clone(), section.clone());
    super::on_still_change(move || still.mode(&told, !motion_still()));
    presses(&hall);
    scrolls(&hall);
    row(&hall);
}

impl Hall {
    fn rtl(&self) -> bool {
        computed(&self.stage, None, "direction") == "rtl"
    }

    fn side(&self) -> f64 {
        if self.rtl() { -1.0 } else { 1.0 }
    }

    fn mode(&self, section: &Element, ring: bool) {
        let was = self.ring.replace(ring);
        set_attr(section, "data-mode", Some(if ring { "ring" } else { "row" }));
        if ring && !was {
            let Ok(axis) = document().create_element("div") else { return };
            axis.set_class_name("kn-axis");
            let _ = self.stage.append_child(&axis);
            let _ = axis.append_child(&self.list);
            self.list.set_class_name("kn-ring");
        } else if !ring && was {
            let _ = self.stage.append_child(&self.list);
            if let Some(axis) = find::<Element>(&self.stage, ".kn-axis") {
                axis.remove();
            }
            self.list.set_class_name("kn-row");
            set_style(&self.list, "transform", None);
        }
        for (i, face) in self.faces.iter().enumerate() {
            let turn =
                ["rotateY(", &number(self.side() * i as f64 * STEP_DEG), "deg) translateZ(var(--kn-r))"].concat();
            set_style(face, "transform", ring.then_some(turn.as_str()));
        }
        self.pictures_near();
        if ring {
            self.measure();
            self.paint();
        }
    }

    /// Only the faces that can face the reader have their picture in the page; once seen it stays.
    fn pictures_near(&self) {
        let at = self.at.get();
        for (i, picture) in self.pictures.iter().enumerate() {
            let Some((button, image)) = picture else { continue };
            let away = (i + TOTAL - at) % TOTAL;
            let near = away <= 2 || away >= TOTAL - 2;
            if near || !self.ring.get() {
                if !image.is_connected() {
                    let _ = button.append_child(image);
                }
            } else if image.is_connected()
                && image.get_attribute("data-seen").is_none()
                && image.unchecked_ref::<web_sys::HtmlImageElement>().current_src().is_empty()
            {
                image.remove();
            }
            if near {
                set_attr(image, "data-seen", Some(""));
            }
        }
    }

    /// The print at `i` is the one in front.
    fn front(&self, i: usize) {
        if i >= TOTAL {
            return;
        }
        let had_focus = document().active_element().is_some_and(|a| self.stage.contains(Some(&a)));
        self.at.set(i);
        for (k, face) in self.faces.iter().enumerate() {
            let on = k == i;
            set_attr(face, "data-front", on.then_some(""));
            set_attr(face, "aria-current", on.then_some("true"));
            if let Some(button) = find::<Element>(face, ".kn-print") {
                set_attr(&button, "tabindex", Some(if on { "0" } else { "-1" }));
                // Arrow keys move focus with the front print.
                if let Some(button) = button.dyn_ref::<HtmlElement>().filter(|_| on && had_focus) {
                    let options = web_sys::FocusOptions::new();
                    options.set_prevent_scroll(true);
                    let _ = button.focus_with_options(&options);
                }
            }
        }
        self.pictures_near();
        let set = |selector: &str, text: &str| {
            if let Some(element) = find::<Element>(&self.bar, selector) {
                element.set_text_content(Some(text));
            }
        };
        set(".kn-year", YEARS[i]);
        set(".kn-place", self.places[i]);
        set(
            ".kn-count",
            &use_t("c-rmhtech").with(
                "keynote.hall.position",
                "{{n}} of {{total}}",
                &[("n", &(i + 1)), ("total", &TOTAL)],
            ),
        );
        for (k, button) in all::<Element>(&self.bar, ".kn-round").iter().enumerate() {
            let end = if k == 0 { 0 } else { TOTAL - 1 };
            set_attr(button, "disabled", (i == end).then_some(""));
        }
    }

    fn pin_top(&self) -> f64 {
        parsed(&computed(&self.pin, None, "top"))
    }

    /// The scroll position at which the first print is in front.
    fn start(&self) -> f64 {
        scroll_y() + self.track.get_bounding_client_rect().top() - self.pin_top()
    }

    fn measure(&self) {
        let travel = f64::from((self.track.offset_height() - self.pin.offset_height()).max(1));
        self.travel.set(travel);
        let face = self.list.first_element_child().and_then(|f| f.dyn_into::<HtmlElement>().ok());
        let width = face.map(|f| f64::from(f.offset_width().max(1)));
        self.per_px.set(width.map_or(1.0, |w| travel / (TOTAL - 1) as f64 / w));
    }

    fn progress(&self) -> f64 {
        ((self.pin_top() - self.track.get_bounding_client_rect().top()) / self.travel.get()).clamp(0.0, 1.0)
    }

    fn paint(&self) {
        if !self.ring.get() {
            return;
        }
        let position = self.progress() * (TOTAL - 1) as f64;
        let degrees = -self.side() * position * STEP_DEG;
        let degrees = js_sys::Number::from(degrees).to_fixed(3).map(String::from).unwrap_or_default();
        set_style(&self.list, "transform", Some(&["rotateY(", &degrees, "deg)"].concat()));
        let i = position.round() as usize;
        if i != self.at.get() {
            self.front(i);
        }
    }

    /// When scrolling stops between two prints, settle on the nearer one, inside the turn only.
    fn settle(&self) {
        let moved = self.drag.borrow().is_some_and(|d| d.2);
        if !self.ring.get() || self.touching.get() || moved || now() < self.hold.get() {
            return;
        }
        let p = self.progress();
        if p <= 0.0 || p >= 1.0 {
            return;
        }
        let position = p * (TOTAL - 1) as f64;
        let target = position.round();
        if (position - target).abs() < 0.02 {
            return;
        }
        let top = self.start() + (target / (TOTAL - 1) as f64) * self.travel.get();
        scroll(top, false, ScrollBehavior::Smooth);
    }

    fn settle_later(self: &Rc<Self>, after: u64) {
        let turn = self.turn.get().wrapping_add(1);
        self.turn.set(turn);
        let hall = self.clone();
        set_timeout(
            move || {
                if hall.turn.get() == turn {
                    hall.settle();
                }
            },
            Duration::from_millis(after),
        );
    }

    fn go(&self, to: isize) {
        let i = to.clamp(0, TOTAL as isize - 1) as usize;
        if self.ring.get() {
            let top = self.start() + (i as f64 / (TOTAL - 1) as f64) * self.travel.get();
            scroll(top, false, ScrollBehavior::Smooth);
            return;
        }
        if let Some(face) = self.faces.get(i) {
            let options = ScrollIntoViewOptions::new();
            options.set_inline(ScrollLogicalPosition::Center);
            options.set_block(ScrollLogicalPosition::Nearest);
            options.set_behavior(ScrollBehavior::Instant);
            face.scroll_into_view_with_scroll_into_view_options(&options);
        }
        self.front(i);
    }
}

fn has_scroll_end() -> bool {
    js_sys::Reflect::has(&JsValue::from(window()), &"onscrollend".into()).unwrap_or(false)
}

/// Buttons, keys, drags and sideways wheels.
fn presses(hall: &Rc<Hall>) {
    for (k, button) in all::<Element>(&hall.bar, ".kn-round").iter().enumerate() {
        let hall = hall.clone();
        listen(button, "click", false, move |_| hall.go(hall.at.get() as isize + if k == 0 { -1 } else { 1 }));
    }
    for (i, face) in hall.faces.iter().enumerate() {
        let hall = hall.clone();
        listen(face, "click", false, move |_| {
            if !hall.dragged.get() {
                hall.go(i as isize);
            }
        });
    }
    let keys = hall.clone();
    listen(&hall.stage, "keydown", false, move |event| {
        let event: KeyboardEvent = event.unchecked_into();
        let (forward, back) = if keys.rtl() { ("ArrowLeft", "ArrowRight") } else { ("ArrowRight", "ArrowLeft") };
        let at = keys.at.get() as isize;
        let to = match event.key() {
            key if key == forward => at + 1,
            key if key == back => at - 1,
            key if key == "Home" => 0,
            key if key == "End" => TOTAL as isize - 1,
            _ => return,
        };
        keys.go(to);
        event.prevent_default();
    });
    // A drag across the stage turns the ring by scrolling the page; a vertical touch still scrolls.
    let down = hall.clone();
    listen(&hall.stage, "pointerdown", false, move |event| {
        let event: PointerEvent = event.unchecked_into();
        if down.ring.get() && !(event.pointer_type() == "mouse" && event.button() != 0) {
            *down.drag.borrow_mut() = Some((event.pointer_id(), f64::from(event.client_x()), false));
        }
    });
    let moving = hall.clone();
    listen(&hall.stage, "pointermove", false, move |event| {
        let event: PointerEvent = event.unchecked_into();
        let Some((id, x, moved)) = *moving.drag.borrow() else { return };
        if id != event.pointer_id() {
            return;
        }
        let to = f64::from(event.client_x());
        let dx = to - x;
        if !moved {
            if dx.abs() < 6.0 {
                return;
            }
            let _ = moving.stage.set_pointer_capture(id);
        }
        *moving.drag.borrow_mut() = Some((id, to, true));
        scroll(-dx * moving.side() * moving.per_px.get(), true, ScrollBehavior::Instant);
    });
    let up = hall.clone();
    listen(&hall.stage, "pointerup", false, move |event| {
        let event: PointerEvent = event.unchecked_into();
        let Some((id, _, moved)) = *up.drag.borrow() else { return };
        if id != event.pointer_id() {
            return;
        }
        *up.drag.borrow_mut() = None;
        if moved {
            // The click that ends a drag chooses nothing.
            up.dragged.set(true);
            let after = up.clone();
            set_timeout(move || after.dragged.set(false), Duration::ZERO);
            up.settle();
        }
    });
    let cancelled = hall.clone();
    listen(&hall.stage, "pointercancel", false, move |_| {
        *cancelled.drag.borrow_mut() = None;
        cancelled.settle();
    });
    let wheeled = hall.clone();
    listen(&hall.stage, "wheel", false, move |event| {
        let delta = |name| field(&event, name).as_f64().unwrap_or(0.0);
        let (dx, dy) = (delta("deltaX"), delta("deltaY"));
        if !wheeled.ring.get() || dx.abs() <= dy.abs() {
            return;
        }
        // Each step ends a scroll of its own, so the settle waits for the gesture, not for the first event.
        wheeled.hold.set(now() + 180.0);
        wheeled.settle_later(200);
        scroll(dx * wheeled.side() * wheeled.per_px.get(), true, ScrollBehavior::Instant);
    });
}

/// Page scrolling turns the ring, while the hall is near.
fn scrolls(hall: &Rc<Hall>) {
    let scrolled = {
        let hall = hall.clone();
        move || {
            if !hall.ring.get() || !hall.near.get() {
                return;
            }
            if !hall.framed.replace(true) {
                let hall = hall.clone();
                request_animation_frame(move || {
                    hall.framed.set(false);
                    hall.paint();
                });
            }
            if !has_scroll_end() {
                hall.settle_later(160);
            }
        }
    };
    let on = scrolled.clone();
    listen(&window(), "scroll", false, move |_| on());
    let ended = hall.clone();
    listen(&window(), "scrollend", false, move |_| {
        if ended.near.get() {
            ended.settle();
        }
    });
    let touched = hall.clone();
    listen(&window(), "touchstart", false, move |_| touched.touching.set(true));
    for name in ["touchend", "touchcancel"] {
        let hall = hall.clone();
        listen(&window(), name, false, move |_| {
            hall.touching.set(false);
            if !has_scroll_end() && hall.near.get() {
                hall.settle_later(160);
            }
        });
    }
    let near = hall.clone();
    let on = scrolled.clone();
    if let Some(watch) = super::observer("100% 0px", &[], move |entry, _| {
        near.near.set(entry.is_intersecting());
        on();
    }) {
        watch.observe(&hall.track);
    }
    let sized = hall.clone();
    let changed = Closure::<dyn FnMut()>::new(move || {
        if sized.ring.get() {
            sized.measure();
            scrolled();
        }
    });
    if let Ok(sizes) = web_sys::ResizeObserver::new(changed.into_js_value().unchecked_ref()) {
        sizes.observe(&hall.track);
        sizes.observe(&hall.pin);
    }
}

/// In the flat row, the print across the row's middle is the current one.
fn row(hall: &Rc<Hall>) {
    let seen = {
        let hall = hall.clone();
        Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
            if hall.ring.get() {
                return;
            }
            for entry in entries.iter() {
                let entry: web_sys::IntersectionObserverEntry = entry.unchecked_into();
                let face = hall.faces.iter().position(|f| *f == entry.target());
                if let Some(i) = face.filter(|_| entry.is_intersecting()) {
                    hall.front(i);
                }
            }
        })
    };
    let options = web_sys::IntersectionObserverInit::new();
    options.set_root(Some(&hall.list));
    options.set_root_margin("0px -49%");
    if let Ok(watch) = web_sys::IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) {
        for face in &hall.faces {
            watch.observe(face);
        }
    }
}
