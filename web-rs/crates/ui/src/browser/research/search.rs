//! The search's controls (`pages/research/search.rs`): a tick or a pick that is an address, "N more", a note that opens,
//! the filters open on a wide window, an identifier that resolved, and the passes of an answer still coming.

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement};

use super::super::dom::{all, find, set_attr};
use super::super::{api, go, listen};

pub fn attach(page: &Element) {
    listen(page, "change", false, |event: Event| {
        let Some(control) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(to) = control.get_attribute("data-rr-go") else { return };
        if let Some(select) = control.dyn_ref::<HtmlSelectElement>() {
            go(&select.value());
        } else if control.dyn_ref::<HtmlInputElement>().is_some() {
            go(&to);
        }
    });
    listen(page, "click", false, |event: Event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(button)) = target.closest("[data-rr-show-more]") {
            let Some(group) = button.closest("fieldset, .pp-sr-block").ok().flatten() else { return };
            for row in all::<Element>(&group, "[data-rr-more]") {
                set_attr(&row, "hidden", None);
            }
            if let Some(holder) = button.parent_element() {
                holder.remove();
            }
        } else if let Ok(Some(button)) = target.closest("[data-rr-open]") {
            let open = button.get_attribute("aria-expanded").as_deref() == Some("true");
            let id = button.get_attribute("aria-controls").unwrap_or_default();
            if let Some(body) = document().get_element_by_id(&id) {
                set_attr(&body, "hidden", open.then_some(""));
                set_attr(&button, "aria-expanded", Some(if open { "false" } else { "true" }));
            }
        }
    });
    drawn(page);
}

/// What is to be done each time the results are drawn.
fn drawn(page: &Element) {
    if let Some(details) = find::<Element>(page, "[data-rr-wide-open]")
        && window().match_media("(min-width: 861px)").ok().flatten().is_some_and(|q| q.matches())
    {
        set_attr(&details, "open", Some(""));
    }
    let Some(results) = find::<Element>(page, "[data-rr-results]") else { return };
    if let Some(to) = results.get_attribute("data-rr-resolve") {
        // The search stays out of history: Back would only resolve again.
        let _ = window().location().replace(&to);
        return;
    }
    if let Some(next) = results.get_attribute("data-rr-pass") {
        let page = page.clone();
        spawn_local(async move {
            // A pass that fails leaves the earlier one's rows.
            let Ok(html) = api::part(&next).await else { return };
            if !results.is_connected() {
                return;
            }
            let Some(holder) = results.parent_element() else { return };
            results.set_outer_html(&html);
            super::ask::attach(&holder);
            drawn(&page);
        });
    }
}
