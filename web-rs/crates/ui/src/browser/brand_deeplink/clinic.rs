//! The clinic walk (`clinic/ClinicPage.tsx`, `ClinicScene.tsx`) without its three.js scene, which is not ported: the
//! page takes the React page's own path for no WebGL (`data-mode="flat"`, the plain ground), where the room nearest the
//! scroll is shown, unmoved.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, ScrollBehavior, ScrollIntoViewOptions};

use super::Said;
use crate::browser::dom::{all, find, set_attr, set_style};
use crate::browser::listen;
use crate::browser::motion::motion_still;
use crate::calc::brand_deeplink::{round, walk_to_s};

fn go(sections: &[Element], at: usize) {
    let Some(section) = sections.get(at) else { return };
    let options = ScrollIntoViewOptions::new();
    options.set_behavior(if motion_still() { ScrollBehavior::Auto } else { ScrollBehavior::Smooth });
    section.scroll_into_view_with_scroll_into_view_options(&options);
}

pub fn attach(root: &Element, said: &Said) {
    let Some(page) = find::<Element>(root, ".dlc") else { return };
    let layers: Vec<Element> = all(&page, "[data-layer]");
    let sections: Rc<Vec<Element>> = Rc::new(all(&page, "[data-room]"));
    let rail: Vec<Element> = all(&page, ".dlc-plan .dlc-node");
    let rooms = layers.len();
    if rooms == 0 {
        return;
    }
    set_attr(&page, "data-armed", Some(""));
    set_attr(&page, "data-mode", Some("flat"));

    for (i, node) in rail.iter().enumerate() {
        let sections = sections.clone();
        listen(node, "click", false, move |_| go(&sections, i));
    }
    // On the walk the wordmark walks back to the lobby and the pill to the last room.
    for (selector, at) in [(".dlc-top > .dlc-brand", 0), (".dlc-top .dlc-end > a.dlc-book", rooms - 1)] {
        if let Some(link) = find::<Element>(&page, selector) {
            let sections = sections.clone();
            listen(&link, "click", false, move |event| {
                event.prevent_default();
                go(&sections, at);
            });
        }
    }

    let rests: Vec<f64> = said
        .0
        .get("stations")
        .and_then(|s| s.as_array())
        .map(|s| s.iter().filter_map(serde_json::Value::as_f64).collect())
        .unwrap_or_default();
    // Each rail button's own text is the room's number and name.
    let names: Vec<String> = rail
        .iter()
        .map(|node| {
            let text = find::<Element>(node, "span").and_then(|s| s.text_content()).unwrap_or_default();
            text.split_once(' ').map(|(_, name)| name.to_owned()).unwrap_or_default()
        })
        .collect();
    let readout = find::<Element>(&page, ".dlc-depth span");
    let prefix = readout
        .as_ref()
        .and_then(|r| r.text_content())
        .and_then(|t| t.rsplit_once(" / ").map(|(p, _)| p.to_owned()))
        .unwrap_or_default();
    let metres = find::<Element>(&page, ".dlc-depth b");
    let hint = find::<Element>(&page, ".dlc-hint");

    let room_px = Rc::new(Cell::new(1.0));
    let measure = {
        let (room_px, sections) = (room_px.clone(), sections.clone());
        move || {
            let height = sections.first().map_or(0, |s| s.unchecked_ref::<HtmlElement>().offset_height());
            let height = if height > 0 {
                f64::from(height)
            } else {
                window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(1.0)
            };
            room_px.set(height.max(1.0));
        }
    };
    measure();

    let last: RefCell<Option<(usize, i64, bool)>> = RefCell::new(None);
    let paint = Rc::new({
        let (room_px, sections) = (room_px.clone(), sections.clone());
        move || {
            let walk = (window().scroll_y().unwrap_or(0.0) / room_px.get()).clamp(0.0, (rooms - 1) as f64);
            let here = round(walk) as usize;
            for (k, layer) in layers.iter().enumerate() {
                let current = k == here;
                set_style(layer, "opacity", Some(if current { "1" } else { "0" }));
                set_style(layer, "visibility", Some(if current { "visible" } else { "hidden" }));
                set_style(layer, "transform", Some("none"));
                set_style(layer, "filter", Some("none"));
                set_attr(layer, "data-on", current.then_some(""));
                set_attr(layer, "data-live", current.then_some(""));
            }
            let walked = round(walk_to_s(walk, &rests) - rests.first().copied().unwrap_or(0.0)) as i64;
            let next = (here, walked, walk < 0.15);
            if *last.borrow() == Some(next) {
                return;
            }
            *last.borrow_mut() = Some(next);
            for (i, node) in rail.iter().enumerate() {
                let state = if i == here {
                    "at"
                } else if i < here {
                    "past"
                } else {
                    "ahead"
                };
                set_attr(node, "data-state", Some(state));
                set_attr(node, "aria-current", (i == here).then_some("step"));
            }
            if let Some(b) = &metres {
                b.set_text_content(Some(&format!("{walked:02}")));
            }
            if let (Some(span), Some(name)) = (&readout, names.get(here)) {
                span.set_text_content(Some(&[&prefix, " / ", name].concat()));
            }
            if let Some(hint) = &hint {
                set_attr(hint, "data-show", next.2.then_some(""));
            }
            // The room the camera is in names the panel that grows into a page.
            let room = sections.get(here).map(|s| s.id());
            if let (Some(html), Some(id)) = (document().document_element(), room.as_deref()) {
                set_attr(&html, "data-dl-room", id.strip_prefix("clinic-"));
            }
        }
    });
    paint();

    let waiting = Rc::new(Cell::new(false));
    let later = paint.clone();
    listen(&window(), "scroll", false, move |_| {
        if waiting.replace(true) {
            return;
        }
        let (paint, asked) = (later.clone(), waiting.clone());
        set_timeout(
            move || {
                asked.set(false);
                paint();
            },
            Duration::from_millis(90),
        );
    });
    listen(&window(), "resize", false, move |_| {
        measure();
        paint();
    });
}
