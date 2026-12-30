//! What a scroll will come to, made ready before it is there: rows join a list a few to a frame, and pictures start on
//! their way three windows early (Safari by itself waits until one is all but in sight).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    CustomEvent, CustomEventInit, Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
};

use super::dom::all;
use super::{listen, when_idle};

/// How far off a list's next page is asked for, and how far off what is in a row is filled.
pub const PAGE: &str = "500% 0px";
pub const ROW: &str = "300% 0px";

/// A frame longer than this, ms, is a slow computer's: one row to each would keep its reader waiting.
const SLOW: f64 = 70.0;

pub fn attach() {
    let near = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    let img = entry.target();
                    observer.unobserve(&img);
                    let _ = img.set_attribute("loading", "eager");
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(ROW);
    let Ok(observer) = IntersectionObserver::new_with_options(near.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    let watch = move |root: &Element| {
        for img in all::<Element>(root, "img[loading=lazy]") {
            observer.observe(&img);
        }
    };
    let first = watch.clone();
    opened(move || {
        if let Some(page) = document().document_element() {
            first(&page);
        }
    });
    listen(&document(), "rmh:rows", false, move |event| {
        if let Some(rows) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
            watch(&rows);
        }
    });
}

/// Runs `then` at the reader's first scroll, or once the page has opened: what is only of use to a scroll must not take
/// frames or bytes from the opening.
pub fn opened(then: impl Fn() + 'static) {
    let waits = Cell::new(true);
    let then = Rc::new(move || {
        if waits.replace(false) {
            then();
        }
    });
    let scrolled = then.clone();
    listen(&document(), "scroll", true, move |_| scrolled());
    set_timeout(
        move || {
            let then = then.clone();
            when_idle(move || then());
        },
        Duration::from_secs(2),
    );
}

/// Lets the posts' own code know of rows it has not seen.
pub fn tell(rows: &Element) {
    let init = CustomEventInit::new();
    init.set_bubbles(true);
    if let Ok(event) = CustomEvent::new_with_event_init_dict("rmh:rows", &init) {
        let _ = rows.dispatch_event(&event);
    }
}

/// `rows` onto the end of `list`, for as long as `wanted`: one to a frame, more where frames are long.
pub async fn pour(list: &Element, rows: &[Element], wanted: impl Fn() -> bool) {
    let mut rest = rows;
    let mut piece = 1;
    while !rest.is_empty() && wanted() {
        let (now, later) = rest.split_at(piece.min(rest.len()));
        rest = later;
        for row in now {
            let _ = list.append_child(row);
            tell(row);
        }
        let from = js_sys::Date::now();
        frame().await;
        if js_sys::Date::now() - from > SLOW {
            piece *= 2;
        }
    }
}

async fn frame() {
    let next = js_sys::Promise::new(&mut |done, _| {
        let _ = window().request_animation_frame(&done);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(next).await;
}

/// The elements in `list`, taken out of it.
pub fn children(list: &Element) -> Vec<Element> {
    std::iter::from_fn(|| {
        let row = list.first_element_child()?;
        row.remove();
        Some(row)
    })
    .collect()
}
