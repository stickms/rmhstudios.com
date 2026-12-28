//! Orbit's pointer light: a post, a card, a list row or a store tile under a mouse takes a soft light at the pointer
//! (`components/shell/use-site-spotlight.ts`).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, PointerEvent};

use super::listen;
use super::motion::media;

const SPOTS: &str = ".lq-post, [data-slot='card'], [data-slot='list-row'], [data-slot='product-tile']";

pub fn attach() {
    let hot = Rc::new(RefCell::new(None::<Element>));
    let cool = |hot: &mut Option<Element>| {
        if let Some(element) = hot.take() {
            let _ = element.set_attribute("data-spot", "cool");
        }
    };
    let over = hot.clone();
    // The listeners last as long as the page.
    let _ = window_event_listener_untyped("pointermove", move |event| {
        let event: PointerEvent = event.unchecked_into();
        if event.pointer_type() != "mouse" || !media("(hover: hover) and (pointer: fine)") {
            return;
        }
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let spot = target.and_then(|t| t.closest(SPOTS).ok().flatten());
        let mut hot = over.borrow_mut();
        if *hot != spot {
            cool(&mut hot);
        }
        let within = |element: &Element, what| element.closest(what).ok().flatten().is_some();
        let Some(element) = spot.filter(|e| !within(e, "[data-home-spot], .app-route") && within(e, ".site-shell"))
        else {
            return;
        };
        let at = element.get_bounding_client_rect();
        let style = element.unchecked_ref::<HtmlElement>().style();
        let px = |v: f64| [&(v.round() as i32).to_string(), "px"].concat();
        let _ = style.set_property("--spot-x", &px(f64::from(event.client_x()) - at.left()));
        let _ = style.set_property("--spot-y", &px(f64::from(event.client_y()) - at.top()));
        let _ = element.set_attribute("data-spot", "hot");
        *hot = Some(element);
    });
    if let Some(html) = document().document_element() {
        listen(&html, "pointerleave", false, move |_| cool(&mut hot.borrow_mut()));
    }
}
