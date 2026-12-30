//! Scroll draws the road and one vehicle drives it (`useRoad` in `HeritagePage.tsx`).

use std::cell::Cell;
use std::rc::Rc;

use brand::{frame, observe, one, passive, set_attr, still, window, within};
use web_sys::Element;

use super::{attr, first, set_style, still_changed};

struct Road {
    wrap: Element,
    stones: Vec<Element>,
    live: Cell<bool>,
    visible: Cell<bool>,
    queued: Cell<bool>,
    at: Cell<usize>,
}

impl Road {
    fn paint(&self) {
        self.queued.set(false);
        if !self.live.get() {
            return;
        }
        let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
        for (i, stone) in self.stones.iter().enumerate() {
            let r = stone.get_bounding_client_rect();
            let p = ((height * 0.8 - r.top()) / (r.height() * 0.85).max(1.0)).clamp(0.0, 1.0);
            set_style(stone, "--p", &format!("{p:.3}"));
            if r.top() <= height * 0.5 && r.bottom() > height * 0.5 && self.at.replace(i) != i {
                self.drive(stone);
            }
        }
    }

    /// The traveller takes the body of the milestone it is at.
    fn drive(&self, stone: &Element) {
        let (Some(parked), Some(car)) = (first(stone, ".hr-parked"), first(&self.wrap, ".hr-traveller-car")) else {
            return;
        };
        for name in ["viewBox", "data-livery", "style"] {
            set_attr(&car, name, Some(&attr(&parked, name)));
        }
        car.set_inner_html(&parked.inner_html());
    }

    fn schedule(self: &Rc<Self>) {
        if self.live.get() && self.visible.get() && !self.queued.replace(true) {
            let road = self.clone();
            frame(move |_| road.paint());
        }
    }
}

pub fn start() {
    let Some(wrap) = one(".hr-road-wrap") else { return };
    let road = Rc::new(Road {
        stones: within(&wrap, ".hr-stone"),
        wrap,
        live: Cell::new(false),
        visible: Cell::new(true),
        queued: Cell::new(false),
        at: Cell::new(0),
    });
    let apply = {
        let road = road.clone();
        move || {
            let live = !still();
            road.live.set(live);
            set_attr(&road.wrap, "data-road", live.then_some("live"));
            road.paint();
        }
    };
    observe(std::slice::from_ref(&road.wrap), "0px", {
        let road = road.clone();
        move |_, seen| {
            road.visible.set(seen);
            road.schedule();
        }
    });
    passive(&window(), "scroll", {
        let road = road.clone();
        move |_| road.schedule()
    });
    passive(&window(), "resize", {
        let road = road.clone();
        move |_| road.schedule()
    });
    apply();
    still_changed(apply);
}
