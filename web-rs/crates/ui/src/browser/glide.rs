//! The droplet that travels when the chosen one of a row changes (`components/ui/tab-glide.ts`, `use-tab-glide.tsx`):
//! three slices, two round caps and a middle scaled between them, moved on `transform` only.

use std::cell::RefCell;

use web_sys::{Animation, Element};

use super::dom::{all, find, px, set_attr, set_style};
use super::motion::{Play, animate, motion_still};

const MS: f64 = 240.0;
const EASE: &str = "cubic-bezier(0.2, 0, 0, 1)";
/// The middle slice's width in the stylesheet, which it is scaled from.
const MID: f64 = 100.0;

thread_local!(static RUNNING: RefCell<Vec<Animation>> = const { RefCell::new(Vec::new()) });

/// A box against the indicator's own origin.
#[derive(Clone, Copy)]
struct Place {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn place(indicator: &Element, from: &Element, to: &Element) -> Place {
    let base = indicator.get_bounding_client_rect();
    let (start, end) = (from.get_bounding_client_rect(), to.get_bounding_client_rect());
    let (left, right) = (start.left().min(end.left()), start.right().max(end.right()));
    Place { x: left - base.left(), y: start.top() - base.top(), w: right - left, h: start.height() }
}

fn transforms(at: Place, cap: f64) -> [String; 3] {
    // The middle tucks 1px under each cap, or a hairline shows between them.
    let middle = (at.w - 2.0 * cap + 2.0).max(0.0);
    let to = |x: f64| ["translate(", &px(x), ", ", &px(at.y), ")"].concat();
    let scale = js_sys::Number::from(middle / MID).to_string_with_radix(10).map(String::from).unwrap_or_default();
    [to(at.x), [&to(at.x + cap - 1.0), " scaleX(", &scale, ")"].concat(), to(at.x + at.w - cap)]
}

/// Takes the marker of `strip` from `old` to what `change` chooses, which it returns.
pub fn glide(strip: &Element, old: &Element, change: impl FnOnce() -> Element) {
    let indicator = find::<Element>(strip, ":scope > [data-tab-indicator]");
    let shown = indicator.filter(|i| !motion_still() && i.get_client_rects().length() > 0);
    let Some(indicator) = shown else {
        change();
        return;
    };
    let slices = all::<Element>(&indicator, ":scope > [data-tab-indicator-slice]");
    let [start, mid, end] = slices.as_slice() else {
        change();
        return;
    };
    // One still under way starts again from where it is on screen.
    let running = RUNNING.with_borrow_mut(std::mem::take);
    let from = if running.is_empty() { place(&indicator, old, old) } else { place(&indicator, start, end) };
    for animation in running {
        animation.cancel();
    }
    let new = change();
    set_attr(strip, "data-tab-gliding", Some(""));
    let to = place(&indicator, &new, &new);
    let cap = (to.h / 2.0).min(to.w / 2.0);
    let (was, home) = (transforms(from, cap), transforms(to, cap));
    let height = px(to.h);
    let mut playing = Vec::with_capacity(3);
    for (at, slice) in [start, mid, end].into_iter().enumerate() {
        set_style(slice, "height", Some(&height));
        if at != 1 {
            set_style(slice, "width", Some(&px(cap)));
        }
        set_style(slice, "transform", Some(&home[at]));
        let frames: [&[(&str, &str)]; 2] = [&[("transform", &was[at])], &[("transform", &home[at])]];
        playing.push(animate(slice, &frames, Play { ms: MS, easing: EASE, fill: "backwards", ..Play::default() }));
    }
    if let Some(first) = playing.first() {
        let strip = strip.clone();
        let landed = wasm_bindgen::closure::Closure::once_into_js(move || {
            RUNNING.with_borrow_mut(Vec::clear);
            set_attr(&strip, "data-tab-gliding", None);
        });
        first.set_onfinish(Some(wasm_bindgen::JsCast::unchecked_ref(&landed)));
    }
    RUNNING.set(playing);
}
