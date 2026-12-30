//! /safety/pile-on: the three answers, after which the panel is drawn again by the server (`PileOnPage.tsx`).

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement};

use super::dom::{self, all, find, set_attr};
use super::{api, listen, page_locale};
use crate::address::href;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(page)) = document().query_selector(".po-page") else { return };
    local_times(&page);
    let root = page.clone();
    listen(&page, "click", false, move |event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(button) = at.closest("[data-act]").ok().flatten() else { return };
        let Some(panel) = button.closest("[data-pile]").ok().flatten() else { return };
        if panel.has_attribute("data-busy") {
            return;
        }
        set_attr(&panel, "data-busy", Some(""));
        for other in all::<Element>(&panel, "[data-act]") {
            set_attr(&other, "disabled", Some(""));
        }
        let post = panel.get_attribute("data-pile").unwrap_or_default();
        let failed = panel.get_attribute("data-failed").unwrap_or_default();
        let action = button.get_attribute("data-act").unwrap_or_default();
        let root = root.clone();
        spawn_local(async move {
            let done =
                api::send::<IgnoredAny>("POST", "/api/safety/pile-on", &json!({"postId": post, "action": action}))
                    .await;
            let drawn = match done {
                Ok(_) => api::part(&href("/api/rs/pile-on", &[("post", Some(&post))])).await.ok(),
                Err(_) => None,
            };
            match drawn.and_then(|html| dom::build(&html)) {
                Some(next) => {
                    let _ = panel.replace_with_with_node_1(&next);
                    local_times(&root);
                    if let Some(title) = find::<HtmlElement>(&next, "h2") {
                        let _ = title.focus();
                    }
                }
                None => {
                    toast::error(failed);
                    set_attr(&panel, "data-busy", None);
                    for other in all::<Element>(&panel, "[data-act]") {
                        set_attr(&other, "disabled", None);
                    }
                }
            }
        });
    });
}

/// The end of the day is written where the reader is.
fn local_times(root: &Element) {
    let options = js_sys::Object::new();
    for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    for time in all::<Element>(root, "time[data-local]") {
        let at = js_sys::Date::new(&JsValue::from_str(&time.get_attribute("datetime").unwrap_or_default()));
        if !at.get_time().is_nan() {
            time.set_text_content(Some(&String::from(at.to_locale_string(page_locale().code, &options))));
        }
    }
}
