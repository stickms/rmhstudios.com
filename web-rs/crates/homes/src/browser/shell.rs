//! The bar's menu (`components/homes/chrome/Layout.tsx`): focus moves in, the page behind is inert, arrows walk the
//! rows, Escape closes it and focus returns to the button.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use site_ui::browser::{dom, motion};
use wasm_bindgen::JsCast;
use wasm_split_helpers::wasm_split;
use web_sys::{Element, KeyboardEvent};

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-homes-shell]") else { return };
    leptos::task::spawn_local(async move {
        let _ = load(root).await;
    });
}

#[wasm_split(homes_shell, fallible)]
fn load(root: Element) -> Result<(), wasm_split_helpers::SplitLoaderError> {
    run(root);
    Ok(())
}

fn set_open(root: &Element, open: bool) {
    let (Some(button), Some(menu)) =
        (dom::find::<Element>(root, ".hm-menu-btn"), dom::find::<Element>(root, "#hm-menu"))
    else {
        return;
    };
    dom::set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
    button.set_text_content(button.get_attribute(if open { "data-close" } else { "data-open" }).as_deref());
    dom::set_attr(&menu, "hidden", (!open).then_some(""));
    for behind in dom::all::<Element>(root, ".hm-main, .hm-foot") {
        dom::set_attr(&behind, "inert", open.then_some(""));
    }
    if let Some(body) = dom::body() {
        dom::set_style(&body, "overflow", open.then_some("hidden"));
    }
    if open {
        if let Some(first) = dom::find::<Element>(&menu, "a") {
            dom::focus(&first);
        }
    } else {
        dom::focus(&button);
    }
}

fn is_open(root: &Element) -> bool {
    dom::find::<Element>(root, "#hm-menu").is_some_and(|menu| !menu.has_attribute("hidden"))
}

fn run(root: Element) {
    // The pin drop, after a move from another page of the site.
    let origin = window().location().origin().unwrap_or_default();
    if !motion::motion_still()
        && document().referrer().starts_with(&format!("{origin}/homes"))
        && let Some(mark) = dom::find::<Element>(&root, ".hm-brand-mark")
    {
        let _ = mark.class_list().add_1("is-drop");
    }
    let at = root.clone();
    let click = dom::on(&root, "click", move |event| {
        let pressed = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if pressed.and_then(|e| e.closest(".hm-menu-btn").ok().flatten()).is_some() {
            set_open(&at, !is_open(&at));
        }
    });
    let at = root.clone();
    let keys = dom::on(&document(), "keydown", move |event| {
        if !is_open(&at) {
            return;
        }
        let key = event.unchecked_ref::<KeyboardEvent>().key();
        if key == "Escape" {
            set_open(&at, false);
        }
        if key == "ArrowDown" || key == "ArrowUp" {
            let rows = dom::all::<Element>(&at, "a.hm-mrow");
            let Some(index) = document().active_element().and_then(|on| rows.iter().position(|row| *row == on)) else {
                return;
            };
            event.prevent_default();
            let step = if key == "ArrowDown" { 1 } else { rows.len() - 1 };
            dom::focus(&rows[(index + step) % rows.len()]);
        }
    });
    // They last as long as the page.
    std::mem::forget((click, keys));
}
