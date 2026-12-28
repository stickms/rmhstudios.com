//! The hover and focus bubble of an icon button (`components/ui/Tooltip.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, MouseEvent, Node};

use crate::browser::dom::{self, Listener, on};
use crate::browser::listen;

/// One bubble at a time, and the wait before a hover shows it.
#[derive(Clone, Default)]
struct Bubble {
    shown: Rc<RefCell<Option<Element>>>,
    timer: Rc<Cell<Option<TimeoutHandle>>>,
}

impl Bubble {
    fn show(&self, wrapper: &Element, text: &str) {
        if self.shown.borrow().is_none() {
            self.shown.replace(draw(wrapper, text));
        }
    }

    fn soon(&self, run: impl FnOnce(&Self) + 'static) {
        let bubble = self.clone();
        self.timer.set(set_timeout_with_handle(move || run(&bubble), Duration::from_millis(200)).ok());
    }

    fn hide(&self) {
        if let Some(timer) = self.timer.take() {
            timer.clear();
        }
        if let Some(element) = self.shown.take() {
            element.remove();
        }
    }
}

/// Names `wrapper` (a `span.inline-flex` around the button) with `text` while it is hovered or focused. The listeners
/// last as long as what is returned.
pub fn tooltip(wrapper: &Element, text: &'static str) -> Vec<Listener> {
    let bubble = Bubble::default();
    let target: web_sys::EventTarget = wrapper.clone().into();
    let (soon, now, gone, blurred) = (bubble.clone(), bubble.clone(), bubble.clone(), bubble);
    let (hovered, focused) = (wrapper.clone(), wrapper.clone());
    vec![
        on(&target, "mouseenter", move |_| {
            let wrapper = hovered.clone();
            soon.soon(move |bubble| bubble.show(&wrapper, text));
        }),
        on(&target, "focusin", move |_| now.show(&focused, text)),
        on(&target, "mouseleave", move |_| gone.hide()),
        on(&target, "focusout", move |_| blurred.hide()),
    ]
}

/// The same for every icon button the server drew in `root`, now or later: each is in a `span[role=presentation]`
/// (`components/ui/IconButton.tsx`) and is named by its own label. For the life of the page.
pub fn labels(root: &Element) {
    /// The icon button's wrapper an event happened in, with the button's label.
    fn named(event: &Event) -> Option<(Element, String)> {
        let target = event.target()?.dyn_into::<Element>().ok()?;
        let wrapper = target.closest("span[role=presentation].inline-flex").ok()??;
        let label = dom::find::<Element>(&wrapper, "[aria-label]")?.get_attribute("aria-label")?;
        Some((wrapper, label))
    }
    let bubble = Bubble::default();
    let heard = bubble.clone();
    listen(root, "mouseover", false, move |event| {
        // Moving between the button and its icon is not a new hover.
        let from = event.dyn_ref::<MouseEvent>().and_then(MouseEvent::related_target);
        let from = from.and_then(|from| from.dyn_into::<Node>().ok());
        let Some((wrapper, label)) = named(&event) else { return heard.hide() };
        if !wrapper.contains(from.as_ref()) {
            heard.hide();
            heard.soon(move |bubble| bubble.show(&wrapper, &label));
        }
    });
    let heard = bubble.clone();
    listen(root, "mouseleave", false, move |_| heard.hide());
    let heard = bubble.clone();
    listen(root, "focusout", false, move |_| heard.hide());
    let heard = bubble.clone();
    listen(root, "focusin", false, move |event| {
        if let Some((wrapper, label)) = named(&event) {
            heard.show(&wrapper, &label);
        }
    });
    // A press can change what the button does, and so its label.
    listen(root, "click", false, move |event| {
        let Some((wrapper, _)) = named(&event) else { return };
        bubble.hide();
        set_timeout(
            {
                let bubble = bubble.clone();
                move || {
                    if let Some((wrapper, label)) = named(&event).filter(|_| wrapper.is_connected()) {
                        bubble.show(&wrapper, &label);
                    }
                }
            },
            Duration::ZERO,
        );
    });
}

fn draw(wrapper: &Element, text: &str) -> Option<Element> {
    let rect = wrapper.get_bounding_client_rect();
    let element = dom::append(
        &[
            r#"<div role="tooltip" style="position: fixed; z-index: var(--z-tooltip); pointer-events: none;"><div data-motion="pop" data-state="open" style="position: absolute; left: 0;" class="px-2.5 py-1 text-xs font-medium whitespace-nowrap text-site-text surface-overlay">"#,
            &dom::esc(text),
            "</div></div>",
        ]
        .concat(),
    )?;
    let inner = element.first_element_child()?;
    // Above the button, or below when there is no room, and never past an edge.
    let (width, height) = (f64::from(inner.client_width()), f64::from(inner.client_height()));
    let below = rect.top() - height - 8.0 < 8.0;
    let view = window().inner_width().ok().and_then(|w| w.as_f64()).unwrap_or(0.0);
    let centre =
        (rect.left() + rect.width() / 2.0).clamp(8.0 + width / 2.0, (view - 8.0 - width / 2.0).max(8.0 + width / 2.0));
    let place = |element: &Element, name: &str, value: &str| {
        if let Some(element) = element.dyn_ref::<web_sys::HtmlElement>() {
            let _ = element.style().set_property(name, value);
        }
    };
    place(&element, "top", &dom::px(rect.top()));
    place(&element, "left", &dom::px(centre));
    place(&inner, if below { "top" } else { "bottom" }, "0");
    place(&inner, "transform", if below { "translate(-50%, 8px)" } else { "translate(-50%, -8px)" });
    place(&inner, "--motion-origin", if below { "top center" } else { "bottom center" });
    Some(element)
}
