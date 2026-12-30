//! The roulette strip: run past and stop on the number the hub has named (`SpinningWheel`).

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use crate::browser::dom::{find, parsed, px, set_attr, set_style};
use crate::browser::motion::motion_still;

pub fn spin(host: &Element) {
    let Some(strip) = find::<HtmlElement>(host, "[data-wheel]:not([data-started])") else { return };
    set_attr(&strip, "data-started", Some(""));
    let at = strip.get_attribute("data-wheel").unwrap_or_default();
    if at.is_empty() {
        return;
    }
    let index = parsed(&at);
    let cell = parsed(&strip.get_attribute("data-cell").unwrap_or_default());
    let view = strip.parent_element().map_or(320.0, |p| f64::from(p.client_width()));
    let offset = index * cell + cell / 2.0 - view / 2.0;
    let still = motion_still();
    set_style(&strip, "transition", Some("none"));
    set_style(&strip, "transform", Some("translateX(0px)"));
    // Laid out here, or the strip would jump to its end.
    let _ = strip.offset_height();
    if !still {
        set_style(&strip, "transition", Some("transform 4s cubic-bezier(0.15, 0.9, 0.3, 1)"));
    }
    set_style(&strip, "transform", Some(&["translateX(-", &px(offset), ")"].concat()));
    set_timeout(
        move || {
            if let Some(found) = strip.children().item(index as u32) {
                let found = found.unchecked_into::<HtmlElement>();
                set_style(&found, "box-shadow", Some("inset 0 0 22px rgba(155, 122, 216, 0.65)"));
                set_style(&found, "outline", Some("3px solid var(--site-accent)"));
            }
        },
        if still { Duration::ZERO } else { Duration::from_millis(4200) },
    );
}
