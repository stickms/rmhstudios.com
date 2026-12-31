//! /translate: a section chosen, a wording sent, a vote cast. The rows are then drawn again by the server.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement};

use super::dom::{find, set_attr};
use super::{api, listen, localized, stay};
use crate::address::href;
use crate::calc::compose::trim;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(page)) = document().query_selector(".tr-page") else { return };

    listen(&page, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        let ns = select.value();
        let locale = select.get_attribute("data-locale").unwrap_or_default();
        let ns = (!ns.is_empty()).then_some(ns.as_str());
        stay::go(&localized(&href("/translate", &[("locale", Some(&locale)), ("ns", ns)])));
    });

    listen(&page, "input", false, move |event| {
        let Some(field) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        let Some(form) = field.closest("form").ok().flatten() else { return };
        let text = field.value();
        let text = trim(&text);
        let same = form.get_attribute("data-mine").is_some_and(|mine| mine == text);
        if let Some(send) = find::<Element>(&form, "button") {
            set_attr(&send, "disabled", (text.is_empty() || same).then_some(""));
        }
    });
    {
        let root = page.clone();
        listen(&page, "submit", false, move |event: Event| {
            event.prevent_default();
            let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let Some(field) = find::<HtmlInputElement>(&form, "input") else { return };
            let text = trim(&field.value()).to_owned();
            if text.is_empty() {
                return;
            }
            let attr = |name: &str| form.get_attribute(name).unwrap_or_default();
            let body =
                json!({"locale": attr("data-locale"), "ns": attr("data-ns"), "key": attr("data-key"), "text": text});
            let sent = root.get_attribute("data-sent").unwrap_or_default();
            send(&root, "/api/translate/suggest", body, Some(sent));
        });
    }
    {
        let root = page.clone();
        listen(&page, "click", false, move |event| {
            let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let Some(button) = at.closest("[data-vote]").ok().flatten() else { return };
            let id = button.get_attribute("data-vote").unwrap_or_default();
            send(&root, "/api/translate/vote", json!({"suggestionId": id}), None);
        });
    }
}

/// One request at a time; the rows it changed come back from the server.
fn send(page: &Element, path: &'static str, body: Value, done: Option<String>) {
    let Some(list) = find::<Element>(page, ".tr-list") else { return };
    if list.has_attribute("data-busy") {
        return;
    }
    set_attr(&list, "data-busy", Some(""));
    let failed = page.get_attribute("data-failed").unwrap_or_default();
    spawn_local(async move {
        match api::send::<IgnoredAny>("POST", path, &body).await {
            Ok(_) => {
                if let Some(words) = done {
                    toast::success(words);
                }
                let at = list.get_attribute("data-list").unwrap_or_default();
                if let Ok(html) = api::part(&at).await {
                    list.set_inner_html(&html);
                }
            }
            Err(error) => {
                toast::error(error.message.filter(|m| !m.is_empty() && error.status != 0).unwrap_or(failed));
            }
        }
        set_attr(&list, "data-busy", None);
    });
}
