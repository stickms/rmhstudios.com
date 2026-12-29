//! The panels a composer lays over the page: a menu by its trigger, and the plain centred panel
//! (`components/ui/anchored-menu.tsx`, `overlay-panel.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use crate::browser::dom::{self, Listener, capture, on};
use crate::browser::menu;
use crate::browser::motion::motion_still;
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;

/// As long as the shared close (`--motion-collapse`).
const COLLAPSE: Duration = Duration::from_millis(160);

/// Plays an element's close and takes it off the page.
pub fn leave(element: Element) {
    let _ = element.set_attribute("data-state", "closed");
    if motion_still() {
        element.remove();
    } else {
        set_timeout(move || element.remove(), COLLAPSE);
    }
}

/// A menu hanging off a trigger, while it is kept. Dropping it closes it.
#[derive(Default, Clone)]
pub struct Popover(Rc<RefCell<Option<Held>>>);

struct Held {
    panel: Element,
    _open: menu::Open,
    /// What the content listens to, let go with the panel.
    listeners: Vec<Listener>,
}

pub struct Menu<'a> {
    pub role: &'a str,
    pub label: &'a str,
    pub class: &'a str,
    pub side: Side,
    pub align: Align,
    pub focus: bool,
}

impl Popover {
    pub fn is_open(&self) -> bool {
        self.0.borrow().is_some()
    }

    /// Opens by `anchor` holding `html`, and says where.
    pub fn open(&self, anchor: &Element, spec: &Menu, html: &str) -> Option<Element> {
        self.close();
        let panel = dom::append(
            &[
                "<div role=\"",
                spec.role,
                "\" aria-label=\"",
                &dom::esc(spec.label),
                "\" tabindex=\"-1\" data-slot=\"anchored-menu\" data-side=\"",
                spec.side.name(),
                "\" data-align=\"",
                spec.align.name(),
                "\" data-motion=\"pop\" data-state=\"open\" class=\"anchored-menu surface-overlay ",
                spec.class,
                "\" style=\"top:0;left:0;visibility:hidden\">",
                html,
                "</div>",
            ]
            .concat(),
        )?;
        let this = self.clone();
        let options = menu::Options { side: spec.side, align: spec.align, over: None, focus: spec.focus };
        let close: Rc<dyn Fn()> = Rc::new(move || this.close());
        let open = menu::open(panel.clone().unchecked_into::<HtmlElement>(), anchor.clone(), options, close);
        *self.0.borrow_mut() = Some(Held { panel: panel.clone(), _open: open, listeners: Vec::new() });
        Some(panel)
    }

    pub fn listen(&self, listeners: impl IntoIterator<Item = Listener>) {
        if let Some(held) = self.0.borrow_mut().as_mut() {
            held.listeners.extend(listeners);
        }
    }

    pub fn close(&self) {
        // Taken before it is dropped: letting go moves focus, which may ask to close again.
        let held = self.0.borrow_mut().take();
        if let Some(Held { panel, _open, listeners }) = held {
            drop(listeners);
            leave(panel);
        }
    }
}

/// A panel over a scrim of its own: Escape, the scrim and `data-act="close"` shut it. No focus trap, as React's.
pub fn overlay(width: &str, html: &str, closed: impl Fn() + 'static) -> Option<Element> {
    let element = dom::append(
        &[
            "<div class=\"fixed inset-0 z-50 flex items-center justify-center p-4\"><button type=\"button\" \
             tabindex=\"-1\" aria-label=\"",
            &dom::esc(use_t("c-ui").s("close", "Close")),
            "\" class=\"absolute inset-0 bg-site-media-scrim-strong\" data-act=\"close\"></button><div class=\"relative \
             w-full ",
            width,
            " p-4 surface-overlay\">",
            html,
            "</div></div>",
        ]
        .concat(),
    )?;
    let listeners = Rc::new(Cell::new(None::<[Listener; 2]>));
    let shut = {
        let (element, listeners) = (element.clone(), listeners.clone());
        Rc::new(move || {
            element.remove();
            closed();
            // Let go after the listener that is running has returned.
            let held = listeners.take();
            set_timeout(move || drop(held), Duration::ZERO);
        })
    };
    let escape = {
        let shut = shut.clone();
        capture(&document(), "keydown", move |event| {
            if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
                event.stop_propagation();
                shut();
            }
        })
    };
    let press = on(&element, "click", move |event| {
        if dom::act(&event).as_deref() == Some("close") {
            shut();
        }
    });
    listeners.set(Some([escape, press]));
    Some(element)
}
