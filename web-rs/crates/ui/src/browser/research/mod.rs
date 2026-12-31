//! What RMH Research's pages do in the browser (`pages/research/`), fetched for them alone: the search field, Light
//! and Motion, Copy, a figure's table, the folded corner, and the sheets held lately.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, MouseEvent};

use super::dom::{all, find, set_attr};
use super::{appearance, listen, shell_data, storage};
use crate::calc::research::sheet::{Corner, Entry, Kept, LATELY_KEY, valid, with};

mod ask;
mod keep;
mod library;
mod paper;
mod people;
mod search;

pub(super) use super::dom::esc;

pub fn attach() {
    let Some(page) = document().query_selector(".rr").ok().flatten() else { return };
    // Drawn once for the document, and again after a page move: a page is its own instance.
    ask::attach(&page);
    people::attach(&page);
    library::attach(&page);
    search::attach(&page);
    keep::attach(&page);
    paper::attach(&page);
    widgets(&page);
    presses(&page);
    corner(&page);
    lately(&page);
}

/// The programs of the island build a page asks for: citations are formatted by React's own modules.
fn widgets(page: &Element) {
    let Some(src) = find::<Element>(page, "[data-rr-cite]").and_then(|c| c.get_attribute("data-src")) else { return };
    let selector = [r#"script[src=""#, &src, r#""]"#].concat();
    // Already run for an earlier page: it hears `rmh:page` itself.
    if document().query_selector(&selector).ok().flatten().is_some() {
        return;
    }
    let (Ok(script), Some(head)) = (document().create_element("script"), document().head()) else { return };
    set_attr(&script, "type", Some("module"));
    set_attr(&script, "src", Some(&src));
    set_attr(&script, "data-rmh-stays", Some(""));
    let _ = head.append_child(&script);
}

fn closest(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

/// Light, Motion, Copy and "As a table", by what was pressed.
fn presses(page: &Element) {
    let turn = Rc::new(Cell::new(0_u32));
    listen(page, "click", false, move |event: Event| {
        let Some(mouse) = event.dyn_ref::<MouseEvent>() else { return };
        let plain =
            mouse.button() == 0 && !mouse.meta_key() && !mouse.ctrl_key() && !mouse.shift_key() && !mouse.alt_key();
        if let Some(word) = closest(&event, "[data-rr-flip]") {
            if plain && !event.default_prevented() {
                event.prevent_default();
                flip(word.get_attribute("data-rr-flip").unwrap_or_default());
            }
        } else if let Some(button) = closest(&event, "[data-rr-copy]") {
            let mine = turn.get() + 1;
            turn.set(mine);
            copy(button, turn.clone(), mine);
        } else if let Some(button) = closest(&event, "[data-rr-as-table]") {
            as_table(&button);
        }
    });
}

fn flip(which: String) {
    let Some(html) = appearance::root() else { return };
    if which == "light" {
        let night = html.class_list().contains("style-graphite");
        spawn_local(async move {
            if let Some(data) = shell_data::load().await {
                appearance::choose(&data, if night { "default" } else { "graphite" });
            }
        });
        return;
    }
    let still = html.get_attribute("data-jelly-motion").as_deref() == Some("still");
    set_attr(&html, "data-jelly-motion", (!still).then_some("still"));
    if still {
        storage::remove("rmh-jelly-motion");
    } else {
        storage::write("rmh-jelly-motion", "still");
    }
    if appearance::synced() {
        let body = serde_json::json!({ "jellyMotion": if still { "lively" } else { "still" } });
        spawn_local(async move {
            let _ = super::api::send::<serde_json::Value>("PUT", "/api/user-preferences", &body).await;
        });
    }
}

/// The word turns to "Copied" for two seconds; a refusal is said.
fn copy(button: Element, turn: Rc<Cell<u32>>, mine: u32) {
    let text = button.get_attribute("data-rr-copy").unwrap_or_default();
    let word = button.get_attribute("data-word").unwrap_or_else(|| {
        let word = button.text_content().unwrap_or_default();
        set_attr(&button, "data-word", Some(&word));
        word
    });
    let status = button.next_element_sibling();
    spawn_local(async move {
        let done = super::reading::copy(&text).await;
        let said = button.get_attribute(if done { "data-copied" } else { "data-failed" }).unwrap_or_default();
        if done {
            button.set_text_content(Some(&said));
        }
        if let Some(status) = &status {
            status.set_text_content(Some(&said));
            set_attr(status, "class", Some(if done { "pp-vh" } else { "pp-copy-fail" }));
        }
        wait(if done { 2000 } else { 6000 }).await;
        if turn.get() == mine {
            button.set_text_content(Some(&word));
            if let Some(status) = &status {
                status.set_text_content(Some(""));
                set_attr(status, "class", Some("pp-vh"));
            }
        }
    });
}

fn as_table(button: &Element) {
    let open = button.get_attribute("aria-expanded").as_deref() == Some("true");
    let Some(id) = button.get_attribute("aria-controls") else { return };
    let Some(table) = document().get_element_by_id(&id) else { return };
    set_attr(&table, "class", open.then_some("pp-vh"));
    set_attr(button, "aria-expanded", Some(if open { "false" } else { "true" }));
    let other = button.get_attribute("data-figure").unwrap_or_default();
    let now = button.text_content().unwrap_or_default();
    set_attr(button, "data-figure", Some(&now));
    button.set_text_content(Some(&other));
}

fn corner(page: &Element) {
    let Some(tab) = find::<Element>(page, ".rr-paper-tab") else { return };
    let state = Cell::new(Corner::at(window().scroll_y().unwrap_or(0.0)));
    listen(&window(), "scroll", false, move |_| {
        let next = state.get().step(window().scroll_y().unwrap_or(0.0));
        if next.away != state.get().away {
            set_attr(&tab, "data-away", next.away.then_some(""));
        }
        state.set(next);
    });
}

/// A leaf is written to the list, and the list is shown in the foot (or on the lobby) without this page in it.
fn lately(page: &Element) {
    let location = window().location();
    let path = location.pathname().unwrap_or_default();
    let mut list = valid(storage::read_json::<Kept>(LATELY_KEY).unwrap_or_default().d);
    if let Some(title) = page.get_attribute("data-rr-title").filter(|t| !t.is_empty()) {
        let entry = Entry {
            href: [path.as_str(), &location.search().unwrap_or_default()].concat(),
            kind: page.get_attribute("data-rr-kind").unwrap_or_default(),
            meta: page.get_attribute("data-rr-meta").unwrap_or_default(),
            title,
        };
        list = with(list, entry);
        storage::write_json(LATELY_KEY, &Kept { v: 1, d: list.clone() });
    }
    list.retain(|e| e.href.split(['?', '#']).next() != Some(path.as_str()));
    if list.is_empty() {
        return;
    }
    for nav in all::<Element>(page, "[data-rr-lately]") {
        let Some(ul) = find::<Element>(&nav, "ul") else { continue };
        let rows = nav.get_attribute("data-rr-lately").as_deref() == Some("rows");
        let html: String = list
            .iter()
            .map(|e| {
                let (href, kind, title, meta) = (esc(&e.href), esc(&e.kind), esc(&e.title), esc(&e.meta));
                if rows {
                    let meta = if meta.is_empty() {
                        meta
                    } else {
                        ["<bdi dir=\"auto\" class=\"pp-home-meta\">", &meta, "</bdi>"].concat()
                    };
                    [
                        "<li class=\"pp-home-sheet\"><a class=\"pp-home-face\" href=\"",
                        &href,
                        "\"><bdi dir=\"auto\" class=\"pp-home-title\">",
                        &title,
                        "</bdi><span class=\"pp-home-typed\"><span class=\"pp-home-kind\">",
                        &kind,
                        "</span>",
                        &meta,
                        "</span></a></li>",
                    ]
                    .concat()
                } else {
                    [
                        "<li><span>",
                        &kind,
                        "</span><a href=\"",
                        &href,
                        "\"><bdi dir=\"auto\">",
                        &title,
                        "</bdi></a></li>",
                    ]
                    .concat()
                }
            })
            .collect();
        ul.set_inner_html(&html);
        let _ = nav.remove_attribute("hidden");
    }
}

async fn wait(ms: i32) {
    let waited = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(waited).await;
}
