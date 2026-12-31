//! The bar and its menu (`components/rmhtech/Shell.tsx`), the arrival of `[data-rise]` blocks (`motion/useReveal.ts`)
//! and the lean of the print in the band under the inner pages (`keynote/PageBand.tsx`).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

use super::super::dom::{self, all, find, set_attr, set_style};
use super::super::listen;
use super::super::motion::motion_still;
use super::observer;
use crate::i18n::use_t;

struct Menu {
    header: Element,
    button: Element,
    menu: Element,
    /// What is behind the open menu.
    behind: Vec<Element>,
    open: Cell<bool>,
    /// Counts openings and closings, so that a late timer of an earlier one does nothing.
    turn: Cell<u32>,
}

pub(super) fn attach(root: &Element) {
    menu(root);
    reveal(root);
    lean(root);
}

fn menu(root: &Element) {
    let (Some(header), Some(button), Some(menu)) =
        (find::<Element>(root, ".ai-bar"), find::<Element>(root, ".ai-bar-btn"), find::<Element>(root, "#ai-index"))
    else {
        return;
    };
    let behind = all::<Element>(root, "main, footer");
    let state = Rc::new(Menu { header, button, menu, behind, open: Cell::new(false), turn: Cell::new(0) });
    let pressed = state.clone();
    listen(&state.button, "click", false, move |_| pressed.set(!pressed.open.get()));
    let chosen = state.clone();
    listen(&state.menu, "click", false, move |event| {
        let link = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("a").ok()?);
        if link.is_some() {
            chosen.set(false);
        }
    });
    let keys = state.clone();
    listen(&document(), "keydown", false, move |event| {
        if !keys.open.get() {
            return;
        }
        let event: KeyboardEvent = event.unchecked_into();
        if event.key() == "Escape" {
            keys.set(false);
        }
        if event.key() != "Tab" {
            return;
        }
        let list = keys.focusables();
        let (Some(first), Some(last)) = (list.first(), list.last()) else { return };
        let at = document().active_element();
        if event.shift_key() && at.as_ref() == Some(first) {
            event.prevent_default();
            dom::focus(last);
        } else if !event.shift_key() && at.as_ref() == Some(last) {
            event.prevent_default();
            dom::focus(first);
        }
    });
}

impl Menu {
    /// The bar's Close button is part of the loop: it sits above the menu.
    fn focusables(&self) -> Vec<Element> {
        let mut list = all::<Element>(&self.menu, "a[href], button");
        list.push(self.button.clone());
        list.retain(|e| !e.has_attribute("hidden"));
        list
    }

    fn set(self: &Rc<Self>, open: bool) {
        if self.open.replace(open) == open {
            return;
        }
        let turn = self.turn.get().wrapping_add(1);
        self.turn.set(turn);
        let t = use_t("c-rmhtech");
        set_attr(&self.header, "data-open", open.then_some("true"));
        set_attr(&self.button, "aria-expanded", Some(if open { "true" } else { "false" }));
        let label = if open { t.s("nav.close-menu", "Close menu") } else { t.s("nav.open-menu", "Open menu") };
        set_attr(&self.button, "aria-label", Some(label));
        for element in &self.behind {
            set_attr(element, "inert", open.then_some(""));
        }
        if let Some(body) = dom::body() {
            set_style(&body, "overflow", open.then_some("hidden"));
        }
        if open {
            set_attr(&self.menu, "hidden", None);
            set_attr(&self.menu, "inert", None);
            set_attr(&self.menu, "data-state", Some("open"));
            let target =
                find::<Element>(&self.menu, "[aria-current=page]").or_else(|| self.focusables().into_iter().next());
            if let Some(target) = target {
                // Focusing never moves the page under the sheet.
                let options = web_sys::FocusOptions::new();
                options.set_prevent_scroll(true);
                if let Some(target) = target.dyn_ref::<web_sys::HtmlElement>() {
                    let _ = target.focus_with_options(&options);
                }
            }
        } else {
            if motion_still() {
                self.hide();
            } else {
                // It folds back up under the bar before it is hidden.
                set_attr(&self.menu, "data-state", Some("closing"));
                set_attr(&self.menu, "inert", Some(""));
                let after = self.clone();
                set_timeout(
                    move || {
                        if after.turn.get() == turn {
                            after.hide();
                        }
                    },
                    Duration::from_millis(300),
                );
            }
            let options = web_sys::FocusOptions::new();
            options.set_prevent_scroll(true);
            if let Some(button) = self.button.dyn_ref::<web_sys::HtmlElement>() {
                let _ = button.focus_with_options(&options);
            }
        }
    }

    fn hide(&self) {
        set_attr(&self.menu, "hidden", Some(""));
        set_attr(&self.menu, "inert", None);
        set_attr(&self.menu, "data-state", Some("closed"));
    }
}

/// Elements on screen at first are shown at once, the rest are armed and released as they come into view.
fn reveal(root: &Element) {
    if motion_still() {
        return;
    }
    let Some(watch) = observer("0px 0px -8% 0px", &[], |entry, observer| {
        if entry.is_intersecting() {
            let _ = entry.target().class_list().add_1("is-in");
            observer.unobserve(&entry.target());
        }
    }) else {
        return;
    };
    let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
    for item in all::<Element>(root, ".ai-page [data-rise]") {
        if item.get_bounding_client_rect().top() < height {
            let _ = item.class_list().add_1("is-in");
        } else {
            let _ = item.class_list().add_1("is-armed");
            watch.observe(&item);
        }
    }
}

/// The print turns up to 9 degrees towards a mouse over it, and its glare follows.
fn lean(root: &Element) {
    let Some(frame) = find::<Element>(root, ".kn-band-frame") else { return };
    let write = |frame: &Element, x: f64, y: f64| {
        set_style(frame, "--kn-rx", Some(&[&dom::number((-y * 900.0).round() / 100.0), "deg"].concat()));
        set_style(frame, "--kn-ry", Some(&[&dom::number((x * 900.0).round() / 100.0), "deg"].concat()));
        set_style(frame, "--kn-gx", Some(&[&dom::number(((50.0 + x * 60.0) * 10.0).round() / 10.0), "%"].concat()));
    };
    let over = frame.clone();
    listen(&frame, "pointermove", false, move |event| {
        let event: PointerEvent = event.unchecked_into();
        if event.pointer_type() != "mouse" || motion_still() {
            return;
        }
        let r = over.get_bounding_client_rect();
        let x = (f64::from(event.client_x()) - r.left()) / r.width() - 0.5;
        let y = (f64::from(event.client_y()) - r.top()) / r.height() - 0.5;
        write(&over, x, y);
    });
    let gone = frame.clone();
    listen(&frame, "pointerleave", false, move |_| {
        if !motion_still() {
            write(&gone, 0.0, 0.0);
        }
    });
}
