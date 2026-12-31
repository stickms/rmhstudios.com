//! What the library and the sheets around it do in the browser: the papers kept here go into the account once its
//! member is signed in (`mergeKeeps`), the find box and the order replace the address, the notices on kept papers are
//! asked for, and a time of day the server wrote in UTC is written in the reader's own.

use std::cell::Cell;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, FormData, HtmlInputElement, MouseEvent};

use super::super::dom::{all, find, set_attr};
use super::super::{api, listen, storage};
use crate::address::href;
use crate::calc::research::library::{KEPT_KEY, Keep, PATH, Saved, keeps, merge, without};

pub fn attach(page: &Element) {
    times(page);
    if page.has_attribute("data-rr-member") {
        keep_in_account(page.clone());
    }
    replacing(page);
    notices(page);
}

/// "Resting until" a time: in the reader's clock, with the weekday when it is not today.
pub(super) fn times(page: &Element) {
    let lang = document().document_element().and_then(|html| html.get_attribute("lang")).unwrap_or_default();
    for span in all::<Element>(page, "[data-rr-time]") {
        let at = js_sys::Date::new(&span.get_attribute("data-rr-time").unwrap_or_default().into());
        if at.get_time().is_nan() {
            continue;
        }
        let options = js_sys::Object::new();
        let mut parts = vec![("hour", "numeric"), ("minute", "2-digit")];
        if at.to_date_string() != js_sys::Date::new_0().to_date_string() {
            parts.push(("weekday", "long"));
        }
        for (key, value) in parts {
            let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
        }
        span.set_text_content(Some(&String::from(at.to_locale_time_string_with_options(&lang, &options))));
    }
}

#[derive(Deserialize)]
struct Item {
    item: Saved,
}

thread_local! {
    static MERGING: Cell<bool> = const { Cell::new(false) };
}

fn stored() -> Value {
    let mut stored = storage::read_json::<Value>(KEPT_KEY).unwrap_or_default();
    // A tag is tidied in NFC before it is cut to length.
    let list = stored.get_mut("d").and_then(Value::as_array_mut).into_iter().flatten();
    for tag in list.filter_map(|entry| entry.get_mut("tags")?.as_array_mut()).flatten() {
        if let Some(text) = tag.as_str() {
            *tag = String::from(js_sys::JsString::from(text).normalize("NFC")).into();
        }
    }
    stored
}

/// Saves one paper and then its shelf. Only when both landed is it true.
async fn save(keep: &Keep) -> bool {
    let body = serde_json::json!({ "id": keep.id });
    let Ok(saved) = api::send::<Item>("POST", "/api/research/library", &body).await else { return false };
    match merge(&saved.item, keep) {
        Some(patch) => api::send::<Item>("PATCH", "/api/research/library/item", &patch).await.is_ok(),
        None => true,
    }
}

/// Every keep goes into the account, one at a time, oldest first; each leaves this browser once it has landed. One
/// that did not stays and is tried again on the next page.
fn keep_in_account(page: Element) {
    let mut list = keeps(&stored());
    if list.is_empty() || MERGING.replace(true) {
        return;
    }
    list.reverse();
    spawn_local(async move {
        let (mut merged, mut failed) = (false, false);
        for keep in list {
            if save(&keep).await {
                merged = true;
                // Read again: another tab may have changed the list meanwhile.
                let rest = without(&storage::read_json::<Value>(KEPT_KEY).unwrap_or_default(), &keep.id);
                storage::write_json(KEPT_KEY, &rest);
            } else {
                failed = true;
            }
        }
        MERGING.set(false);
        let said = page.get_attribute(if failed { "data-rr-some" } else { "data-rr-merged" });
        if let (true, Ok(line)) = (merged || failed, document().create_element("p")) {
            set_attr(&line, "class", Some("pp-vh"));
            set_attr(&line, "role", Some("status"));
            let _ = page.append_child(&line);
            line.set_text_content(said.as_deref());
        }
        // The list on the page is from before the merge.
        if merged && window().location().pathname().is_ok_and(|path| path.ends_with(PATH)) {
            let _ = window().location().reload();
        }
    });
}

/// The find box and the order: the address is replaced, so Back leaves the library.
fn replacing(page: &Element) {
    if let Some(form) = find::<Element>(page, "[data-rr-lib-find]") {
        let at = window().location().pathname().unwrap_or_else(|_| PATH.to_owned());
        let sent = form.clone();
        listen(&form, "submit", false, move |event: Event| {
            event.prevent_default();
            let Some(data) = sent.dyn_ref().and_then(|form| FormData::new_with_form(form).ok()) else { return };
            let values: Vec<(&str, String)> = ["q", "sort", "status", "tag"]
                .into_iter()
                .filter_map(|name| Some((name, data.get(name).as_string()?.trim().to_owned())))
                .filter(|(_, value)| !value.is_empty())
                .collect();
            let query: Vec<(&str, Option<&str>)> = values.iter().map(|(n, v)| (*n, Some(v.as_str()))).collect();
            let _ = window().location().replace(&href(&at, &query));
        });
        if let Some(input) = find::<HtmlInputElement>(&form, "input[type=search]") {
            let (field, form) = (input.clone(), form.clone());
            listen(&input, "blur", false, move |_| {
                if field.value().trim() != field.default_value().trim()
                    && let Some(form) = form.dyn_ref::<web_sys::HtmlFormElement>()
                {
                    let _ = form.request_submit();
                }
            });
        }
    }
    for link in all::<Element>(page, "[data-rr-replace]") {
        let to = link.get_attribute("href").unwrap_or_default();
        listen(&link, "click", false, move |event: Event| {
            let plain = event
                .dyn_ref::<MouseEvent>()
                .is_some_and(|m| m.button() == 0 && !m.meta_key() && !m.ctrl_key() && !m.shift_key() && !m.alt_key());
            if plain {
                event.prevent_default();
                event.stop_propagation();
                let _ = window().location().replace(&to);
            }
        });
    }
}

/// The notices on kept papers, asked once the list has drawn; each paper with one is named on its row.
fn notices(page: &Element) {
    let Some(slot) = find::<Element>(page, "[data-rr-lib-notices]") else { return };
    let page = page.clone();
    spawn_local(async move {
        let Ok(part) = api::part("/api/rs/research-library-notices").await else { return };
        slot.set_inner_html(&part);
        let _ = slot.remove_attribute("hidden");
        for flag in all::<Element>(&slot, "[data-rr-flag][data-href]") {
            let (Some(word), Some(to)) = (flag.get_attribute("data-rr-flag"), flag.get_attribute("data-href")) else {
                continue;
            };
            for row in all::<Element>(&page, ".pp-place a.pp-home-face") {
                if row.get_attribute("href").as_deref() == Some(&to)
                    && let Some(kind) = find::<Element>(&row, ".pp-home-kind")
                {
                    let had = kind.text_content().unwrap_or_default();
                    kind.set_text_content(Some(&[&had, " \u{b7} ", &word].concat()));
                }
            }
        }
    });
}
