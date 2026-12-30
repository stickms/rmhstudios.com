//! The camera under the gantries, the chat that closes itself and the report window (`SafetyPage.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{frame, later, matches, observe, on, one, passive, set_attr, still, window, within};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement, MediaQueryList};

use super::{attr, closest, fill, first, language, last_text, make, set_style, still_changed, text, unset_style};
use crate::data;

/// Wide and tall enough to pin.
const GANTRY_QUERY: &str = "(min-width: 1000px) and (min-height: 720px)";
/// The camera's stops: the approach, then the four signs.
const STOPS: f64 = 5.0;

pub fn start() {
    gantry();
    chat();
    dial();
}

struct Camera {
    scene: HtmlElement,
    on: Cell<bool>,
    queued: Cell<bool>,
    visible: Cell<bool>,
}

impl Camera {
    fn span(&self) -> f64 {
        let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
        (f64::from(self.scene.offset_height()) - height).max(1.0)
    }

    fn paint(&self) {
        self.queued.set(false);
        if !self.on.get() {
            return;
        }
        let p = (-self.scene.get_bounding_client_rect().top() / self.span()).clamp(0.0, 1.0);
        let raw = p * (STOPS - 1.0);
        let at = raw.floor().min(STOPS - 2.0);
        let c = ((raw - at - 0.62) / 0.38).clamp(0.0, 1.0);
        let s = (at + c * c * (3.0 - 2.0 * c)).min(STOPS - 1.0);
        set_style(&self.scene, "--s", &format!("{s:.3}"));
        set_attr(&self.scene, "data-at", Some(&data::round(s).to_string()));
    }

    fn schedule(self: &Rc<Self>) {
        if self.on.get() && self.visible.get() && !self.queued.replace(true) {
            let camera = self.clone();
            frame(move |_| camera.paint());
        }
    }
}

fn gantry() {
    let Some(scene) = one(".sf-scene").and_then(|scene| scene.dyn_into::<HtmlElement>().ok()) else { return };
    let camera = Rc::new(Camera { scene, on: Cell::new(false), queued: Cell::new(false), visible: Cell::new(false) });
    let query: Option<MediaQueryList> = window().match_media(GANTRY_QUERY).ok().flatten();
    let apply = {
        let camera = camera.clone();
        move || {
            let on = matches(GANTRY_QUERY) && !still();
            camera.on.set(on);
            if on {
                set_attr(&camera.scene, "data-scene", Some("on"));
                camera.visible.set(true);
                camera.paint();
            } else {
                set_attr(&camera.scene, "data-scene", None);
                unset_style(&camera.scene, "--s");
            }
        }
    };
    observe(&[camera.scene.clone().into()], "0px", {
        let camera = camera.clone();
        move |_, seen| {
            camera.visible.set(seen);
            camera.schedule();
        }
    });
    passive(&window(), "scroll", {
        let camera = camera.clone();
        move |_| camera.schedule()
    });
    passive(&window(), "resize", {
        let camera = camera.clone();
        move |_| camera.schedule()
    });
    // Focus on a sign brings its stop into place, so Tab reaches everything.
    on(&camera.scene, "focusin", {
        let camera = camera.clone();
        move |event| {
            let Some(sign) = closest(&event, "[data-stop]") else { return };
            let Ok(stop) = attr(&sign, "data-stop").parse::<f64>() else { return };
            let at = camera.scene.style().get_property_value("--s").ok().and_then(|s| s.parse::<f64>().ok());
            if !camera.on.get() || data::round(at.unwrap_or_default()) == stop {
                return;
            }
            let top = camera.scene.get_bounding_client_rect().top() + window().scroll_y().unwrap_or_default();
            window().scroll_to_with_x_and_y(0.0, top + stop / (STOPS - 1.0) * camera.span() + 2.0);
        }
    });
    apply();
    if let Some(query) = query {
        let apply = apply.clone();
        on(&query, "change", move |_| apply());
    }
    still_changed(apply);
}

#[derive(Default)]
struct Trip {
    stage: usize,
    blocked: bool,
    sent: Vec<String>,
    playing: bool,
}

struct Chat {
    demo: Element,
    trip: RefCell<Trip>,
}

impl Chat {
    fn draw(&self) {
        let trip = self.trip.borrow();
        let open = trip.stage < 2 && !trip.blocked;
        set_attr(&self.demo, "data-open", Some(if open { "yes" } else { "no" }));
        for (i, stop) in within(&self.demo, ".sf-bar li").iter().enumerate() {
            set_attr(stop, "data-done", Some(if i <= trip.stage { "yes" } else { "no" }));
            set_attr(stop, "data-now", Some(if i == trip.stage { "yes" } else { "no" }));
            set_attr(stop, "aria-current", (i == trip.stage).then_some("step"));
        }
        if let Some(thread) = first(&self.demo, ".sf-thread") {
            let lines = [("driver", "data-first"), ("rider", "data-second"), ("driver", "data-third")];
            let wanted: Vec<(&str, String)> = lines
                .iter()
                .take((trip.stage + 1).min(3))
                .map(|&(from, name)| (from, attr(&thread, name)))
                .chain(trip.sent.iter().map(|words| ("rider", words.clone())))
                .collect();
            // Only what changed is written, so a screen reader hears what is new.
            let mut shown = within(&thread, "li");
            for extra in shown.split_off(wanted.len().min(shown.len())) {
                extra.remove();
            }
            for (i, (from, words)) in wanted.iter().enumerate() {
                let line = match shown.get(i) {
                    Some(line) => line.clone(),
                    None => {
                        let Some(line) = make("li", "") else { return };
                        let _ = thread.append_child(&line);
                        line
                    }
                };
                set_attr(&line, "data-from", Some(from));
                text(&line, words);
            }
        }
        if let Some(field) = first(&self.demo, ".sf-field") {
            set_attr(&field, "disabled", (!open).then_some(""));
            let placeholder = attr(&field, "data-placeholder");
            set_attr(&field, "placeholder", open.then_some(placeholder.as_str()));
        }
        if let Some(send) = first(&self.demo, ".sf-btn-live") {
            set_attr(&send, "disabled", (!open).then_some(""));
        }
        if let Some(closed) = first(&self.demo, ".sf-closed") {
            set_attr(&closed, "data-shown", Some(if open { "no" } else { "yes" }));
            let words = match (open, trip.blocked) {
                (true, _) => String::new(),
                (false, true) => attr(&closed, "data-block"),
                (false, false) => attr(&closed, "data-trip"),
            };
            text(&closed, &words);
        }
        if let Some(play) = first(&self.demo, "[data-act='play']") {
            set_attr(&play, "disabled", trip.playing.then_some(""));
        }
        if let Some(step) = first(&self.demo, "[data-act='step']") {
            set_attr(&step, "disabled", (trip.playing || trip.stage >= 2).then_some(""));
        }
        if let Some(block) = first(&self.demo, "[data-act='block']") {
            set_attr(&block, "aria-checked", Some(if trip.blocked { "true" } else { "false" }));
            if let Some(tick) = first(&block, ".sf-tick") {
                text(&tick, if trip.blocked { "■" } else { "□" });
            }
        }
    }

    /// The trip goes on a stage every second and a half until it has arrived.
    fn tick(self: Rc<Self>, n: usize) {
        later(1500, move || {
            {
                let mut trip = self.trip.borrow_mut();
                trip.stage = n;
                trip.playing = n < 2;
            }
            self.draw();
            if n < 2 {
                self.tick(n + 1);
            }
        });
    }
}

fn chat() {
    let Some(demo) = one("[data-chat]") else { return };
    let chat = Rc::new(Chat { demo: demo.clone(), trip: RefCell::new(Trip { stage: 1, ..Trip::default() }) });
    on(&demo, "click", {
        let chat = chat.clone();
        move |event| {
            let Some(button) = closest(&event, "[data-act]") else { return };
            match attr(&button, "data-act").as_str() {
                "play" => {
                    {
                        let mut trip = chat.trip.borrow_mut();
                        (trip.blocked, trip.stage, trip.playing) = (false, 0, true);
                    }
                    chat.clone().tick(1);
                }
                "step" => {
                    let mut trip = chat.trip.borrow_mut();
                    trip.stage = (trip.stage + 1).min(2);
                }
                "block" => {
                    let mut trip = chat.trip.borrow_mut();
                    trip.blocked = !trip.blocked;
                }
                "reset" => {
                    let mut trip = chat.trip.borrow_mut();
                    (trip.stage, trip.blocked) = (1, false);
                    trip.sent.clear();
                }
                _ => return,
            }
            chat.draw();
        }
    });
    let Some(form) = first(&demo, ".sf-compose") else { return };
    on(&form, "submit", move |event| {
        event.prevent_default();
        let Some(field) = first(&chat.demo, ".sf-field").and_then(|f| f.dyn_into::<HtmlInputElement>().ok()) else {
            return;
        };
        let words = field.value().trim().to_owned();
        {
            let mut trip = chat.trip.borrow_mut();
            if words.is_empty() || trip.stage >= 2 || trip.blocked {
                return;
            }
            trip.sent.push(words);
        }
        field.set_value("");
        chat.draw();
    });
}

fn dial() {
    let Some(demo) = one("[data-dial]") else { return };
    let Some(range) = one("#sf-day").and_then(|r| r.dyn_into::<HtmlInputElement>().ok()) else { return };
    let draw = {
        let (demo, range) = (demo.clone(), range.clone());
        move || {
            let total = data::REPORT_WINDOW_DAYS;
            let Ok(day) = range.value().parse::<u32>() else { return };
            let open = day <= total;
            set_attr(&demo, "data-open", Some(if open { "yes" } else { "no" }));
            for (i, tick) in within(&demo, "line").iter().enumerate() {
                set_attr(tick, "data-on", Some(if i < day.min(total) as usize { "yes" } else { "no" }));
            }
            let language = language();
            if let Some(count) = first(&demo, ".sf-dial-day") {
                text(&count, &data::number(&language, f64::from(day.min(99))));
            }
            let Some(state) = first(&demo, ".sf-dial-state") else { return };
            if let Some(mark) = first(&state, "span") {
                text(&mark, if open { "✓" } else { "✕" });
            }
            let words = if open {
                let left = data::number(&language, f64::from(total - day));
                fill(&attr(&state, "data-open-words"), &[("left", &left)])
            } else {
                attr(&state, "data-shut")
            };
            last_text(&state, &format!(" {words}"));
        }
    };
    // The browser may have put back a day chosen before.
    if range.value() != "12" {
        draw();
    }
    on(&range, "input", move |_| draw());
}
