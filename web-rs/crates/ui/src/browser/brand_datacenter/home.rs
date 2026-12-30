//! The front page: the scroll names the stop, and only from 900px up.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use super::{all, find, listen, on_media, on_scroll, set_attr, set_style, viewport_height};
use crate::browser::motion::{media, motion_still};
use crate::calc::brand_datacenter::{altitude_km, distance_at};

const WIDE: &str = "(min-width: 900px)";

/// A machine too weak to have the stops pinned (`lib/low-end.ts`, the reads every browser has).
fn weak() -> bool {
    let navigator = window().navigator();
    let memory = crate::browser::field(&navigator, "deviceMemory").as_f64();
    navigator.hardware_concurrency() <= 2.0 || memory.is_some_and(|gb| gb < 4.0)
}

pub fn attach(root: &Element) {
    let Some(scene) = find::<Element>(root, ".ix-scene") else { return };
    let Some(track) = find::<Element>(&scene, ".ix-track") else { return };
    let seat = {
        let scene = scene.clone();
        move || set_attr(&scene, "data-still", Some(if weak() || !media(WIDE) { "true" } else { "false" }))
    };
    seat();
    on_media(WIDE, seat);
    pins(root);

    let stages: Vec<Element> = all(&scene, ".ix-stage");
    let ticks: Vec<Element> = all(&scene, ".ix-ruler li");
    let distances: Vec<f64> = stages
        .iter()
        .map(|stage| match stage.get_attribute("data-kind").as_deref() {
            Some("campus") => 1.95,
            Some("story") => 2.7,
            _ => 4.2,
        })
        .collect();
    let altitude = find::<Element>(&scene, ".ix-alt b");
    let active = Rc::new(Cell::new(0usize));
    let locale = js_sys::Array::of1(&crate::browser::page_locale().code.into());
    let format = js_sys::Intl::NumberFormat::new(&locale, &js_sys::Object::new()).format();
    let read = move || {
        if scene.get_attribute("data-still").as_deref() == Some("true") || motion_still() {
            return;
        }
        let rect = track.get_bounding_client_rect();
        let span = (rect.height() - viewport_height()).max(1.0);
        let s = (-rect.top() / span).clamp(0.0, 1.0) * stages.len().saturating_sub(1) as f64;
        let index = s.round() as usize;
        if active.replace(index) != index {
            for list in [&stages, &ticks] {
                for (i, item) in list.iter().enumerate() {
                    set_attr(item, "data-on", Some(if i == index { "true" } else { "false" }));
                }
            }
            if let (Some(out), Some(&distance)) = (&altitude, distances.get(index)) {
                let km = format.call1(&wasm_bindgen::JsValue::UNDEFINED, &f64::from(altitude_km(distance)).into());
                out.set_text_content(km.ok().and_then(|km| km.as_string()).as_deref());
            }
        }
        let km = altitude_km(distance_at(&distances, s));
        set_style(track.unchecked_ref::<HtmlElement>(), "--ix-alt", Some(&km.to_string()));
    };
    read();
    on_scroll(read);
}

/// A code that would land on the big numeral is left off the poster.
fn pins(root: &Element) {
    let codes: Vec<Element> = all(root, ".ix-pins text");
    let root = root.clone();
    let clear = Rc::new(move || {
        let numeral = find::<Element>(&root, ".ix-numeral").map(|n| n.get_bounding_client_rect());
        for code in &codes {
            let r = code.get_bounding_client_rect();
            let hit = numeral.as_ref().is_some_and(|n| {
                r.width() > 0.0
                    && r.right() > n.left() - 6.0
                    && r.left() < n.right() + 6.0
                    && r.bottom() > n.top() - 6.0
                    && r.top() < n.bottom() + 6.0
            });
            let _ = code.toggle_attribute_with_force("data-hide", hit);
        }
    });
    clear();
    let later = clear.clone();
    let fonts = crate::browser::field(&document(), "fonts");
    if !fonts.is_undefined() {
        if let Ok(ready) = crate::browser::field(&fonts, "ready").dyn_into::<js_sys::Promise>() {
            wasm_bindgen_futures::spawn_local(async move {
                if wasm_bindgen_futures::JsFuture::from(ready).await.is_ok() {
                    later();
                }
            });
        }
    }
    listen(&window(), "resize", false, move |_| clear());
}
