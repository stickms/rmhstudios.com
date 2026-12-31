//! RMH Datacenter: behaviour on the server's markup (`pages/brand_datacenter/`). A part of its own (`lazy.rs`).

mod campus;
mod contact;
mod cooling;
mod facilities;
mod home;
mod network;
mod platform;
mod power;
mod sla;
mod sustainability;
mod tour;

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit, KeyboardEvent};

use super::dom::{all, find, focus, set_attr, set_style};
use super::listen;

pub(super) fn attach() {
    let Ok(Some(root)) = document().query_selector(".rmhdc-root") else { return };
    menu(&root);
    light(&root);
    home::attach(&root);
    facilities::attach(&root);
    campus::attach(&root);
    power::attach(&root);
    cooling::attach(&root);
    network::attach(&root);
    platform::attach(&root);
    sla::attach(&root);
    sustainability::attach(&root);
    tour::attach(&root);
    contact::attach(&root);
}

/// Tells `seen` of each of `targets` as it comes into or leaves view.
fn watch(
    targets: &[Element],
    margin: &str,
    threshold: f64,
    seen: impl Fn(Element, bool, &IntersectionObserver) + 'static,
) {
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                seen(entry.target(), entry.is_intersecting(), &observer);
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    options.set_threshold(&threshold.into());
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for target in targets {
        observer.observe(target);
    }
}

/// Runs `run` on the next frame, once however often it is asked before then.
fn framed(run: impl Fn() + 'static) -> Rc<dyn Fn()> {
    let waiting = Rc::new(Cell::new(false));
    let run = Rc::new(run);
    Rc::new(move || {
        if !waiting.replace(true) {
            let (waiting, run) = (waiting.clone(), run.clone());
            request_animation_frame(move || {
                waiting.set(false);
                run();
            });
        }
    })
}

/// Runs `run` on every scroll and resize, a frame at a time.
fn on_scroll(run: impl Fn() + 'static) {
    let soon = framed(run);
    let again = soon.clone();
    std::mem::forget(super::dom::passive(&window(), "scroll", move |_| soon()));
    listen(&window(), "resize", false, move |_| again());
}

/// Runs `run` whenever a media query starts or stops matching.
fn on_media(query: &str, run: impl FnMut() + 'static) {
    let Ok(Some(list)) = window().match_media(query) else { return };
    let mut run = run;
    listen(&list, "change", false, move |_| run());
}

fn viewport_height() -> f64 {
    window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default()
}

fn fixed(value: f64, places: u8) -> String {
    js_sys::Number::from(value).to_fixed(places).map(String::from).unwrap_or_default()
}

/// Lights every readout once, the first time a quarter of it is in view.
fn light(root: &Element) {
    watch(&all(root, "[data-dc-light]"), "0px", 0.25, |element, showing, observer| {
        if showing {
            set_attr(&element, "data-lit", Some("true"));
            observer.unobserve(&element);
        }
    });
}

/// The patch-panel menu: focus goes into it, what it covers is inert, and focus returns to its button.
fn menu(root: &Element) {
    let Some(toggle) = find::<Element>(root, ".dcb-toggle") else { return };
    let Some(menu) = find::<Element>(root, "#dcb-menu") else { return };
    let set = {
        let (root, toggle, menu) = (root.clone(), toggle.clone(), menu.clone());
        let before = std::cell::RefCell::new(String::new());
        Rc::new(move |open: bool| {
            if open == (toggle.get_attribute("aria-expanded").as_deref() == Some("true")) {
                return;
            }
            set_attr(&toggle, "aria-expanded", Some(if open { "true" } else { "false" }));
            let word = toggle.get_attribute(if open { "data-close" } else { "data-menu" }).unwrap_or_default();
            toggle.set_text_content(Some(&word));
            set_attr(&menu, "data-open", Some(if open { "true" } else { "false" }));
            set_attr(&menu, "hidden", (!open).then_some(""));
            for behind in all::<Element>(&root, "main, footer") {
                set_attr(&behind, "inert", open.then_some(""));
            }
            if let Some(body) = super::dom::body() {
                let style = body.style();
                if open {
                    *before.borrow_mut() = style.get_property_value("overflow").unwrap_or_default();
                    let _ = style.set_property("overflow", "hidden");
                } else {
                    set_style(&body, "overflow", Some(before.borrow().as_str()));
                }
            }
            if open {
                if let Some(first) = find::<Element>(&menu, "a") {
                    focus(&first);
                }
            } else {
                focus(&toggle);
            }
        })
    };
    let press = set.clone();
    let button = toggle.clone();
    listen(&toggle, "click", false, move |_| press(button.get_attribute("aria-expanded").as_deref() != Some("true")));
    let link = set.clone();
    listen(&menu, "click", false, move |event| {
        let link_pressed =
            event.target().and_then(|t| t.dyn_into::<Element>().ok()).and_then(|t| t.closest("a").ok().flatten());
        if link_pressed.is_some() {
            link(false);
        }
    });
    listen(&document(), "keydown", false, move |event| {
        if event.dyn_ref::<KeyboardEvent>().is_some_and(|e| e.key() == "Escape") {
            set(false);
        }
    });
}

/// The element an event happened on, or the nearest around it that matches.
fn pressed(event: &web_sys::Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}
