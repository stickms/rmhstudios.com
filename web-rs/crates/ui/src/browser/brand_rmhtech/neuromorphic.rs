//! /adaptive-intelligence/neuromorphic: the field of cores painted on its canvas, the grids that power on as they
//! arrive, and on a wide screen the pinned strip of chips that scrolling carries sideways.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, ImageData};

use super::super::dom::{all, find, number, parsed, px, set_style};
use super::super::listen;
use super::super::motion::{computed, media, motion_still};
use super::observer;
use crate::calc::rmhtech::neuro::mulberry32;

/// Where the pinned scene may pin (`motion/prefers.ts`).
const PIN_QUERY: &str = "(min-width: 900px) and (min-height: 640px)";

pub(super) fn attach(page: &Element) {
    field(page);
    cells(page);
    pin(page);
}

/// A million cores, one pixel each, drawn once. Cores that are awake in this snapshot are brighter.
fn field(page: &Element) {
    let Some(canvas) = find::<HtmlCanvasElement>(page, "canvas.nm-field") else { return };
    let Some(context) = canvas.get_context("2d").ok().flatten() else { return };
    let context: CanvasRenderingContext2d = context.unchecked_into();
    let n = canvas.width();
    let blue = computed(&canvas, None, "--ai-phosphor");
    let hex = blue.trim().strip_prefix('#').filter(|h| h.len() == 6).and_then(|h| u32::from_str_radix(h, 16).ok());
    let rgb = hex.map_or([41.0, 153.0, 255.0], |h| [h >> 16, h >> 8, h].map(|c| f64::from(c & 0xff)));
    let mut data = vec![0u8; (n * n * 4) as usize];
    let mut state = 20141;
    for y in 0..n {
        for x in 0..n {
            let at = ((y * n + x) * 4) as usize;
            // Faint board lines every 100 cores, cores in the stage blue with a seeded brightness.
            let v = if x % 100 == 0 || y % 100 == 0 {
                0.55
            } else {
                let bright = mulberry32(&mut state);
                0.22 + bright * 0.55 * if mulberry32(&mut state) < 0.18 { 1.0 } else { 0.35 }
            };
            for (i, channel) in rgb.iter().enumerate() {
                // A clamped array rounds to the nearest whole number.
                data[at + i] = (channel * v).round_ties_even() as u8;
            }
            data[at + 3] = 255;
        }
    }
    if let Ok(image) = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&data), n, n) {
        let _ = context.put_image_data(&image, 0.0, 0.0);
    }
}

/// The grids power on once, as their panel arrives.
fn cells(page: &Element) {
    if motion_still() {
        return;
    }
    let Some(watch) = observer("0px", &[0.25], |entry, observer| {
        if entry.is_intersecting() {
            let _ = entry.target().class_list().add_1("is-on");
            observer.unobserve(&entry.target());
        }
    }) else {
        return;
    };
    for cell in all::<Element>(page, ".nm-cells") {
        let _ = cell.class_list().add_1("is-armed");
        watch.observe(&cell);
    }
}

struct Strip {
    track: Element,
    stage: HtmlElement,
    strip: HtmlElement,
    pinned: Cell<bool>,
    travel: Cell<f64>,
    framed: Cell<bool>,
}

impl Strip {
    fn rtl(&self) -> bool {
        computed(&self.track, None, "direction") == "rtl"
    }

    /// Where the pinned stage sticks: under the floating bar, read from the stage itself.
    fn bar(&self) -> f64 {
        let top = parsed(&computed(&self.stage, None, "top"));
        if top == 0.0 { 68.0 } else { top }
    }

    fn measure(&self) {
        let travel = f64::from((self.strip.scroll_width() - self.stage.client_width()).max(0));
        self.travel.set(travel);
        set_style(&self.track, "block-size", Some(&px(travel + f64::from(self.stage.client_height()))));
    }

    fn progress(&self) -> f64 {
        let travel = self.travel.get();
        if travel > 0.0 {
            ((self.bar() - self.track.get_bounding_client_rect().top()) / travel).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn paint(&self) {
        if !self.pinned.get() {
            return;
        }
        let p = self.progress();
        let x = if self.rtl() { 1.0 } else { -1.0 } * p * self.travel.get();
        set_style(&self.strip, "transform", Some(&["translate3d(", &px(x), ",0,0)"].concat()));
        set_style(&self.stage, "--nm-p", Some(&number((p * 10000.0).round() / 10000.0)));
    }

    /// Pins on a wide, tall screen when motion is allowed; otherwise the page is plain and vertical.
    fn sync(&self) {
        let pinned = media(PIN_QUERY) && !motion_still();
        self.pinned.set(pinned);
        let _ = self.track.class_list().toggle_with_force("is-pinned", pinned);
        if pinned {
            self.measure();
            self.paint();
        } else {
            set_style(&self.track, "block-size", None);
            set_style(&self.strip, "transform", None);
        }
    }

    fn queue(self: &Rc<Self>) {
        if !self.pinned.get() || self.framed.replace(true) {
            return;
        }
        let strip = self.clone();
        request_animation_frame(move || {
            strip.framed.set(false);
            strip.paint();
        });
    }
}

fn pin(page: &Element) {
    let (Some(track), Some(stage), Some(strip)) = (
        find::<Element>(page, ".nm-track"),
        find::<HtmlElement>(page, ".nm-stage"),
        find::<HtmlElement>(page, ".nm-strip"),
    ) else {
        return;
    };
    let state = Rc::new(Strip {
        track,
        stage,
        strip,
        pinned: Cell::new(false),
        travel: Cell::new(0.0),
        framed: Cell::new(false),
    });
    state.sync();
    let scrolled = state.clone();
    listen(&window(), "scroll", false, move |_| scrolled.queue());
    let resized = state.clone();
    listen(&window(), "resize", false, move |_| resized.sync());
    let still = state.clone();
    super::on_still_change(move || still.sync());
    // The strip and the stage may change size without the window doing so.
    let measured = state.clone();
    let observed = RefCell::new(None);
    let changed = Closure::<dyn FnMut()>::new(move || {
        if measured.pinned.get() {
            measured.measure();
            measured.queue();
        }
    });
    if let Ok(sizes) = web_sys::ResizeObserver::new(changed.into_js_value().unchecked_ref()) {
        sizes.observe(&state.strip);
        sizes.observe(&state.stage);
        observed.replace(Some(sizes));
    }
    // Keyboard focus inside a panel off the screen brings it into view by scrolling the page.
    let focused = state.clone();
    listen(&state.strip, "focusin", false, move |event| {
        let _keep = &observed;
        if !focused.pinned.get() {
            return;
        }
        let Some(panel) = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-panel]").ok()?)
        else {
            return;
        };
        let stage = focused.stage.get_bounding_client_rect();
        let r = panel.get_bounding_client_rect();
        let delta = if focused.rtl() { stage.right() - r.right() } else { r.left() - stage.left() };
        if delta.abs() < 2.0 && r.width() <= stage.width() {
            return;
        }
        let travel = focused.travel.get();
        let wanted = (focused.progress() * travel + delta).clamp(0.0, travel);
        let scrolled = window().scroll_y().unwrap_or(0.0);
        let top = scrolled + focused.track.get_bounding_client_rect().top();
        window().scroll_to_with_x_and_y(0.0, top - focused.bar() + wanted);
    });
}
