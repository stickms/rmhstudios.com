//! `~`: Explore over the page being read (`ExploreModalHost`, `explore-modal-controller.ts`), in a dialog of the
//! browser's own. The server draws what is in it. Opening writes a history entry with `?explore`, so Back closes it,
//! and a link followed from it takes that entry's place.

use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlDialogElement, KeyboardEvent};

use super::dom::{build, find, set_attr};
use super::{api, listen};

pub fn on_explore() -> bool {
    window().location().pathname().is_ok_and(|path| path.ends_with("/explore"))
}

fn shown() -> Option<HtmlDialogElement> {
    document().query_selector("dialog.xm").ok().flatten()?.dyn_into().ok()
}

pub fn open() {
    if let Some(dialog) = shown() {
        return dialog.close();
    }
    let Some(dialog) = build(
        r#"<dialog class="xm" aria-labelledby="xm-title"><div class="contents" aria-busy="true"></div></dialog>"#,
    ) else {
        return;
    };
    let Some(body) = document().body() else { return };
    let _ = body.append_child(&dialog);
    let Ok(dialog) = dialog.dyn_into::<HtmlDialogElement>() else { return };
    let history = window().history().ok();
    let location = window().location();
    let query = location.search().unwrap_or_default();
    let path = location.pathname().unwrap_or_default();
    let mark = if query.is_empty() { "?explore" } else { "&explore" };
    let at = [path.as_str(), &query, mark, &location.hash().unwrap_or_default()].concat();
    if let Some(history) = &history {
        let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&at));
    }
    let _ = dialog.show_modal();
    let pressed = dialog.clone();
    listen(&dialog, "click", false, move |event| click(&pressed, &event));
    let keyed = dialog.clone();
    listen(&dialog, "keydown", false, move |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
        let typing = event.target().and_then(|t| t.dyn_into::<Element>().ok()).is_some_and(|e| e.tag_name() == "INPUT");
        if key.key() == "~" && !typing {
            event.prevent_default();
            event.stop_propagation();
            keyed.close();
        }
    });
    // Back: the entry is already gone, so only the dialog is left to close.
    let popped = dialog.clone();
    let back = window_event_listener_untyped("popstate", move |_| {
        set_attr(&popped, "data-popped", Some(""));
        popped.close();
    });
    let closed = dialog.clone();
    let mut back = Some(back);
    let remove = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
        if let Some(back) = back.take() {
            back.remove();
        }
        let ours = window().location().search().unwrap_or_default().contains("explore");
        if ours
            && !closed.has_attribute("data-popped")
            && !closed.has_attribute("data-left")
            && let Ok(history) = window().history()
        {
            let _ = history.back();
        }
        closed.remove();
    });
    let _ = dialog.add_event_listener_with_callback("close", remove.as_ref().unchecked_ref());
    remove.forget();
    fill(dialog);
}

fn fill(dialog: HtmlDialogElement) {
    leptos::task::spawn_local(async move {
        let found = api::part("/api/rs/explore-map").await;
        let Some(body) = find::<Element>(&dialog, "[aria-busy]") else { return };
        match found {
            Ok(html) => {
                body.set_inner_html(&html);
                set_attr(&body, "aria-busy", None);
                // A reader with a fine pointer is ready to type; a touch screen keeps its keyboard down.
                let fine = window().match_media("(pointer: fine)").ok().flatten().is_some_and(|m| m.matches());
                if let Some(field) = find::<web_sys::HtmlElement>(&body, "input[type=search]").filter(|_| fine) {
                    super::dom::focus(&field);
                }
            }
            // With no map to show, Explore itself is where the key leads.
            Err(_) => super::go("/explore"),
        }
    });
}

fn click(dialog: &HtmlDialogElement, event: &Event) {
    let Some(on) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    // The backdrop is the dialog itself.
    if on.tag_name() == "DIALOG" || on.closest("[data-close]").ok().flatten().is_some() {
        return dialog.close();
    }
    let Some(link) = on.closest("a[href]").ok().flatten() else { return };
    let Some(mouse) = event.dyn_ref::<web_sys::MouseEvent>() else { return };
    if mouse.button() != 0 || mouse.meta_key() || mouse.ctrl_key() || mouse.shift_key() || mouse.alt_key() {
        return;
    }
    // The link takes the dialog's history entry, as if the dialog had never been there.
    if let Some(to) = link.get_attribute("href").filter(|to| to.starts_with('/')) {
        event.prevent_default();
        set_attr(dialog, "data-left", Some(""));
        dialog.close();
        let _ = window().location().replace(&to);
    }
}
