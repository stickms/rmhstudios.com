//! A paper's page: the parts that cost the site's OpenAlex allowance are asked when the reader reaches them (or, when
//! the day's allowance is low, asks for them), their "Show more", "Cite" as a way to the Cite part, and the page an
//! anonymous reader reached.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, Event, HtmlElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use super::super::dom::{all, find, set_attr};
use super::super::{api, listen, storage};
use crate::calc::research::library::{KEPT_KEY, keeps};

#[derive(Deserialize, Default)]
struct Level {
    level: String,
}

pub fn attach(page: &Element) {
    for holder in all::<Element>(page, "[data-rr-load]") {
        when_near(holder);
    }
    presses(page);
    resume(page);
}

fn load(holder: Element) {
    let Some(ask) = holder.get_attribute("data-rr-load") else { return };
    spawn_local(async move {
        let Some(slot) = find::<Element>(&holder, "[data-rr-slot]") else { return };
        match api::part(&ask).await {
            Ok(html) => {
                slot.set_inner_html(&html);
                if find::<Element>(&slot, "[data-rr-no-part]").is_some()
                    && let Some(part) = holder.closest(".pp-part").ok().flatten()
                {
                    let _ = part.set_attribute("hidden", "");
                }
                super::library::times(&slot);
            }
            Err(error) => {
                slot.set_inner_html(
                    &[
                        "<p class=\"pp-wk-note\" role=\"alert\">",
                        &super::esc(&error.message.unwrap_or_default()),
                        "</p>",
                    ]
                    .concat(),
                );
            }
        }
    });
}

/// Loads once the holder comes within 200px of the window.
fn when_near(holder: Element) {
    let costs = holder.has_attribute("data-rr-costs");
    let seen = holder.clone();
    let heard = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            let near = entries.iter().any(|e| e.unchecked_into::<IntersectionObserverEntry>().is_intersecting());
            if !near {
                return;
            }
            observer.disconnect();
            let holder = seen.clone();
            if !costs {
                return load(holder);
            }
            spawn_local(async move {
                let level = api::get::<Level>("/api/research/sources").await.unwrap_or_default().level;
                if matches!(level.as_str(), "reserve" | "resting") {
                    if let Some(button) = find::<Element>(&holder, "[data-rr-ask-load]") {
                        set_attr(&button, "hidden", None);
                    }
                    if let Some(slot) = find::<Element>(&holder, "[data-rr-slot]") {
                        set_attr(&slot, "hidden", Some(""));
                    }
                } else {
                    load(holder);
                }
            });
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin("200px");
    match IntersectionObserver::new_with_options(heard.into_js_value().unchecked_ref(), &options) {
        Ok(observer) => observer.observe(&holder),
        Err(_) => load(holder),
    }
}

fn presses(page: &Element) {
    listen(page, "click", false, |event: Event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let closest = |selector: &str| target.closest(selector).ok().flatten();
        if let Some(button) = closest("[data-rr-ask-load]") {
            let Some(holder) = button.closest("[data-rr-load]").ok().flatten() else { return };
            set_attr(&button, "hidden", Some(""));
            if let Some(slot) = find::<Element>(&holder, "[data-rr-slot]") {
                set_attr(&slot, "hidden", None);
            }
            load(holder);
        } else if let Some(button) = closest("[data-rr-again]") {
            if let Some(holder) = button.closest("[data-rr-load]").ok().flatten() {
                load(holder);
            }
        } else if let Some(button) = closest("[data-rr-first-more]") {
            let Some(holder) = button.closest("[data-rr-slot]").ok().flatten() else { return };
            for row in all::<Element>(&holder, "[data-rr-more]") {
                set_attr(&row, "hidden", None);
            }
            if let Some(next) = find::<Element>(&holder, "[data-rr-next]") {
                set_attr(&next, "hidden", None);
            }
            button.remove();
        } else if let Some(button) = closest("[data-rr-next]") {
            next_page(button);
        } else if let Some(button) = closest("[data-rr-cocited]") {
            let ask = button.get_attribute("data-rr-cocited").unwrap_or_default();
            let Some(holder) = button.parent_element() else { return };
            spawn_local(async move {
                if let Ok(html) = api::part(&ask).await {
                    holder.set_inner_html(&html);
                    super::library::times(&holder);
                }
            });
        } else if closest("[data-rr-cite-jump]").is_some() {
            let Some(cite) = document().get_element_by_id("cite") else { return };
            event.prevent_default();
            // The stylesheet's own scrolling, which Still turns off.
            cite.scroll_into_view();
            if let Some(input) = find::<HtmlElement>(&cite, "[data-cite-focus] input:checked") {
                let _ = input.focus();
            }
        }
    });
}

/// The next page of a list, added under the rows there are.
fn next_page(button: Element) {
    let number = |name| button.get_attribute(name).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let (page, pages) = (number("data-rr-page-at"), number("data-rr-pages"));
    let base = button.get_attribute("data-rr-next").unwrap_or_default();
    let busy = Rc::new(Cell::new(false));
    if button.has_attribute("data-busy") || busy.replace(true) {
        return;
    }
    set_attr(&button, "data-busy", Some(""));
    spawn_local(async move {
        let ask = [base.as_str(), "&page=", &page.to_string()].concat();
        let answer = api::part(&ask).await;
        set_attr(&button, "data-busy", None);
        let Ok(html) = answer else { return };
        let Some(list) = button.closest("[data-rr-slot]").ok().flatten().and_then(|s| find::<Element>(&s, "ul")) else {
            return;
        };
        let _ = list.insert_adjacent_html("beforeend", &html);
        if page >= pages {
            button.remove();
        } else {
            set_attr(&button, "data-rr-page-at", Some(&(page + 1).to_string()));
        }
    });
}

/// "Resume on page 7" for a paper this browser keeps.
fn resume(page: &Element) {
    if page.has_attribute("data-rr-member") {
        return;
    }
    let Some(link) = find::<Element>(page, "[data-rr-resume]") else { return };
    let id = link.get_attribute("data-rr-resume").unwrap_or_default();
    let stored = storage::read_json::<Value>(KEPT_KEY).unwrap_or_default();
    let at = keeps(&stored).into_iter().find(|k| k.id == id).and_then(|k| k.page).filter(|p| *p > 1);
    if let (Some(page), Some(word)) = (at, link.get_attribute("data-rr-resume-word")) {
        link.set_text_content(Some(&word.replace("{{n}}", &page.to_string())));
    }
}
