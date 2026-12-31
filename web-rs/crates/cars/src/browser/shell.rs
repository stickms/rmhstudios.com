//! The chrome's menu and the coach doors (components/rmh-cars/shared.tsx).
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use std::time::Duration;

use leptos::prelude::*;
use site_ui::browser::{dom, listen, motion};
use wasm_bindgen::JsCast;
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::{Element, Event, KeyboardEvent};

pub fn attach() {
    if document().query_selector(".rmhc-root").ok().flatten().is_none() {
        return;
    }
    leptos::task::spawn_local(async {
        let _ = start().await;
    });
}

#[wasm_split(cars_shell, fallible)]
fn start() -> Result<(), SplitLoaderError> {
    chrome();
    Ok(())
}

fn find(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

fn chrome() {
    // The doors part on their own (CSS); the wipe is then taken away.
    if let Some(wipe) = find(".rmhc-arrive") {
        if motion::motion_still() {
            wipe.remove();
        } else {
            let gone = wipe.clone();
            listen(&wipe, "animationend", false, move |event| {
                let name = site_ui::browser::field(&event, "animationName").as_string();
                if name.as_deref() == Some("rmhc-wipe-open") {
                    gone.remove();
                }
            });
            set_timeout(move || wipe.remove(), Duration::from_millis(900));
        }
    }
    let (Some(toggle), Some(menu)) = (find(".rmhc-nav-toggle"), find("#rmhc-menu")) else { return };
    let open = StoredValue::new(None::<String>);
    let set = {
        let (toggle, menu) = (toggle.clone(), menu.clone());
        move |show: bool| {
            if show == open.with_value(Option::is_some) {
                return;
            }
            dom::set_attr(&menu, "hidden", (!show).then_some(""));
            dom::set_attr(&toggle, "aria-expanded", Some(if show { "true" } else { "false" }));
            let words = toggle.get_attribute(if show { "data-close" } else { "data-open" });
            toggle.set_text_content(words.as_deref());
            // Focus moves into the menu and the page behind is inert; both are given back.
            for selector in [".rmhc-root main", ".rmhc-root footer"] {
                if let Some(behind) = find(selector) {
                    dom::set_attr(&behind, "inert", show.then_some(""));
                }
            }
            let Some(body) = dom::body() else { return };
            if show {
                open.set_value(Some(body.style().get_property_value("overflow").unwrap_or_default()));
                dom::set_style(&body, "overflow", Some("hidden"));
                if let Ok(Some(first)) = menu.query_selector("a") {
                    dom::focus(&first);
                }
            } else {
                dom::set_style(&body, "overflow", open.get_value().as_deref());
                open.set_value(None);
                dom::focus(&toggle);
            }
        }
    };
    let press = set.clone();
    listen(&toggle, "click", false, move |_| press(open.with_value(Option::is_none)));
    let link = set.clone();
    listen(&menu, "click", false, move |event| {
        let at = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("a").ok()?);
        if at.is_some() {
            link(false);
        }
    });
    listen(&document(), "keydown", false, move |event: Event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
            set(false);
        }
    });
}
