//! What the desk's markup cannot say on /admin/sweeps: a sweep undone, its refusal in the server's words for it.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event};

use super::dom::{find, set_attr};
use super::{api, lazy, listen};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

pub fn attach() {
    let Ok(Some(desk)) = document().query_selector("[data-desk]") else { return };
    let heard = desk.clone();
    listen(&desk, "click", false, move |event| {
        let Some(at) = target(&event) else { return };
        if let Some(button) = near(&at, "[data-undo]") {
            undo(heard.clone(), button);
        }
    });
}

/// Where the server wrote what a refusal is called.
fn words(desk: &Element) -> Option<Element> {
    find::<Element>(desk, "[data-sweep-words]")
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn near(of: &Element, selector: &str) -> Option<Element> {
    of.closest(selector).ok().flatten()
}

fn attr(of: &Element, name: &str) -> String {
    of.get_attribute(name).unwrap_or_default()
}

async fn agreed(title: String, about: String, yes: String, danger: bool) -> bool {
    let question = Confirm {
        title,
        description: (!about.is_empty()).then_some(about),
        confirm_label: (!yes.is_empty()).then_some(yes),
        danger,
        ..Confirm::default()
    };
    match lazy::confirm(question).await {
        Ok(asked) => asked.await,
        Err(_) => false,
    }
}

/// The answer, or what the server said in refusing.
async fn post(path: &str, body: Option<Value>) -> Result<Value, Value> {
    let body = body.map(|b| JsValue::from_str(&b.to_string()));
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    match api::raw("POST", path, body, headers, Some(60_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(answer.body),
        Err(_) => Err(Value::Null),
    }
}

/// Why a sweep was refused (`sweepRefusalText`).
fn refusal(words: &Element, said: &Value) -> String {
    said["reason"]
        .as_str()
        .and_then(|reason| words.get_attribute(&["data-r-", reason].concat()))
        .or_else(|| said["error"].as_str().map(str::to_owned))
        .unwrap_or_else(|| attr(words, "data-r-generic"))
}

fn busy(form: &Element) -> bool {
    if form.has_attribute("data-busy") {
        return true;
    }
    set_attr(form, "data-busy", Some(""));
    false
}

fn undo(desk: Element, button: Element) {
    let Some(words) = words(&desk) else { return };
    if busy(&button) {
        return;
    }
    spawn_local(async move {
        if agreed(attr(&button, "data-ask"), attr(&button, "data-about"), attr(&button, "data-yes"), false).await {
            match post(&attr(&button, "data-undo"), None).await {
                Ok(_) => {
                    toast::success(attr(&button, "data-said"));
                    super::admin::draw_again(desk);
                }
                Err(said) => {
                    toast::error(refusal(&words, &said));
                }
            }
        }
        set_attr(&button, "data-busy", None);
    });
}
