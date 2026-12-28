//! The hover and focus bubble of an icon button (`components/ui/Tooltip.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use web_sys::Element;

use crate::browser::dom::{self, Listener, on};

/// Names `wrapper` (a `span.inline-flex` around the button) with `text` while it is hovered or focused. The listeners
/// last as long as what is returned.
pub fn tooltip(wrapper: &Element, text: &'static str) -> Vec<Listener> {
    let bubble = Rc::new(RefCell::new(None::<Element>));
    let timer = Rc::new(Cell::new(None::<TimeoutHandle>));
    let show = {
        let (bubble, wrapper) = (bubble.clone(), wrapper.clone());
        move || {
            if bubble.borrow().is_some() {
                return;
            }
            let rect = wrapper.get_bounding_client_rect();
            let Some(element) = dom::append(
                &[
                    r#"<div role="tooltip" style="position: fixed; z-index: var(--z-tooltip); pointer-events: none;"><div data-motion="pop" data-state="open" style="position: absolute; left: 0;" class="px-2.5 py-1 text-xs font-medium whitespace-nowrap text-site-text surface-overlay">"#,
                    &dom::esc(text),
                    "</div></div>",
                ]
                .concat(),
            ) else {
                return;
            };
            let Some(inner) = element.first_element_child() else { return };
            // Above the button, or below when there is no room, and never past an edge.
            let (width, height) = (f64::from(inner.client_width()), f64::from(inner.client_height()));
            let below = rect.top() - height - 8.0 < 8.0;
            let view = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(0.0);
            let centre = (rect.left() + rect.width() / 2.0)
                .clamp(8.0 + width / 2.0, (view - 8.0 - width / 2.0).max(8.0 + width / 2.0));
            let place = |element: &Element, name: &str, value: &str| {
                if let Some(element) = wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(element) {
                    let _ = element.style().set_property(name, value);
                }
            };
            place(&element, "top", &dom::px(rect.top()));
            place(&element, "left", &dom::px(centre));
            place(&inner, if below { "top" } else { "bottom" }, "0");
            place(&inner, "transform", if below { "translate(-50%, 8px)" } else { "translate(-50%, -8px)" });
            place(&inner, "--motion-origin", if below { "top center" } else { "bottom center" });
            bubble.replace(Some(element));
        }
    };
    let hide = {
        let (bubble, timer) = (bubble.clone(), timer.clone());
        move || {
            if let Some(timer) = timer.take() {
                timer.clear();
            }
            if let Some(element) = bubble.take() {
                element.remove();
            }
        }
    };
    let target: web_sys::EventTarget = wrapper.clone().into();
    let (later, now, gone, blurred) = (show.clone(), show, hide.clone(), hide.clone());
    vec![
        on(&target, "mouseenter", move |_| {
            let show = later.clone();
            timer.set(set_timeout_with_handle(show, Duration::from_millis(200)).ok());
        }),
        on(&target, "focusin", move |_| now()),
        on(&target, "mouseleave", move |_| gone()),
        on(&target, "focusout", move |_| blurred()),
    ]
}
