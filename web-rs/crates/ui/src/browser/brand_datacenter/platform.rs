//! The five products: a slab, its tab or a `#hash` pulls one out; the slider says how many layers are ours.

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlInputElement};

use super::{all, find, listen, pressed, set_attr};

fn pick(page: &Element, id: &str) {
    for slab in all::<Element>(page, ".pf-slab") {
        let active = slab.get_attribute("data-product").as_deref() == Some(id);
        set_attr(&slab, "data-active", active.then_some("true"));
        let ring = find::<Element>(&slab, ".pf-ring");
        match (active, ring) {
            (false, Some(ring)) => ring.remove(),
            (true, None) => {
                let top = find::<Element>(&slab, ".pf-top").and_then(|t| t.get_attribute("points"));
                if let Ok(ring) = document().create_element_ns(Some("http://www.w3.org/2000/svg"), "polygon") {
                    set_attr(&ring, "class", Some("pf-ring"));
                    set_attr(&ring, "points", top.as_deref());
                    let _ = slab.insert_before(&ring, slab.first_child().as_ref());
                }
            }
            _ => {}
        }
    }
    for tab in all::<Element>(page, ".pf-tab") {
        let active = tab.get_attribute("data-product").as_deref() == Some(id);
        set_attr(&tab, "aria-pressed", Some(if active { "true" } else { "false" }));
    }
    for sheet in all::<Element>(page, ".pf-sheet") {
        set_attr(&sheet, "hidden", (sheet.id() != id).then_some(""));
    }
}

fn layers(page: &Element, ours: usize) {
    let yours = 5 - ours.min(5);
    for (i, slab) in all::<Element>(page, ".pf-slab").iter().enumerate() {
        set_attr(slab, "data-ours", Some(if i < ours { "true" } else { "false" }));
    }
    for (i, lamp) in all::<Element>(page, ".pf-led i").iter().enumerate() {
        set_attr(lamp, "data-on", Some(if i < ours { "true" } else { "false" }));
    }
    if let Some(count) = find::<Element>(page, ".pf-clabel b") {
        count.set_text_content(Some(&ours.to_string()));
    }
    for words in all::<Element>(page, "[data-words]") {
        let text = words.get_attribute("data-words").unwrap_or_default();
        words.set_text_content(Some(&text.replace("%you%", &yours.to_string()).replace("%us%", &ours.to_string())));
    }
}

pub fn attach(root: &Element) {
    let Some(page) = find::<Element>(root, ".pf-page") else { return };
    let from_hash = {
        let page = page.clone();
        Rc::new(move || {
            let hash = window().location().hash().unwrap_or_default();
            let id = hash.trim_start_matches('#');
            if all::<Element>(&page, ".pf-sheet").iter().any(|s| s.id() == id) {
                pick(&page, id);
            }
        })
    };
    from_hash();
    listen(&window(), "hashchange", false, move |_| from_hash());
    let chosen = page.clone();
    listen(&page, "click", false, move |event| {
        let Some(id) = pressed(&event, ".pf-slab, .pf-tab").and_then(|e| e.get_attribute("data-product")) else {
            return;
        };
        pick(&chosen, &id);
        if let Ok(history) = window().history() {
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&["#", &id].concat()));
        }
    });
    if let Some(range) = find::<HtmlInputElement>(&page, "#pf-range") {
        let (input, page) = (range.clone(), page.clone());
        let read = move || layers(&page, input.value().parse().unwrap_or(2));
        // A browser coming back to the page may have kept where the slider was.
        if range.value() != "2" {
            read();
        }
        listen(range.unchecked_ref(), "input", false, move |_| read());
    }
}
