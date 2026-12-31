//! What the queue pages need beyond the desk (`browser/admin.rs`): a field that saves as it is changed
//! (`form[data-auto]`), a form that sends only what was changed (`form[data-changed]`), the people a handle field
//! offers (`input[data-people]`), and the moderation queue's decisions and saved responses. Its words are in
//! `[data-rq-words]`, written by the server.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlFormElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::admin::draw_again;
use super::dom::{all, find};
use super::{api, lazy, listen};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

pub fn attach(desk: &Element) {
    let heard = desk.clone();
    listen(desk, "click", false, move |event| click(&heard, &event));
    listen(desk, "change", false, |event| change(&event));
    // Before the desk's own hearing of it.
    listen(desk, "submit", true, |event| changed_only(&event));
    let turn = Rc::new(Cell::new(0_u32));
    listen(desk, "input", false, move |event| people(&turn, &event));
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn near(of: &Element, selector: &str) -> Option<Element> {
    of.closest(selector).ok().flatten()
}

fn change(event: &Event) {
    let Some(at) = target(event) else { return };
    if at.has_attribute("data-macro") {
        let filled = at.unchecked_ref::<HtmlSelectElement>().value();
        if let Some(area) = near(&at, "[data-macro-box]").and_then(|b| find::<HtmlTextAreaElement>(&b, "textarea"))
            && !filled.is_empty()
        {
            area.set_value(&filled);
        }
        return;
    }
    if let Some(form) = near(&at, "form[data-auto]") {
        let _ = form.unchecked_into::<HtmlFormElement>().request_submit();
    }
}

fn value_of(field: &Element) -> String {
    if let Some(area) = field.dyn_ref::<HtmlTextAreaElement>() {
        area.value()
    } else if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        field.dyn_ref::<HtmlInputElement>().map(HtmlInputElement::value).unwrap_or_default()
    }
}

/// Unchanged fields lose their names while the desk gathers the form, and get them back after. Fields marked
/// `data-pair` (a status and its outcome) go together.
fn changed_only(event: &Event) {
    let Some(form) = target(event).filter(|f| f.has_attribute("data-changed")) else { return };
    let fields = all::<Element>(&form, "[data-was]");
    let differs = |f: &Element| value_of(f).trim() != f.get_attribute("data-was").unwrap_or_default().trim();
    let pair = fields.iter().any(|f| f.has_attribute("data-pair") && differs(f));
    let closed = fields.iter().any(|f| f.get_attribute("name").as_deref() == Some("status") && value_of(f) == "closed");
    let mut taken = Vec::new();
    for field in fields {
        let Some(name) = field.get_attribute("name") else { continue };
        let keep =
            if field.has_attribute("data-pair") { pair && (name != "outcome" || closed) } else { differs(&field) };
        if !keep {
            let _ = field.remove_attribute("name");
            taken.push((field, name));
        }
    }
    set_timeout(
        move || {
            for (field, name) in &taken {
                let _ = field.set_attribute("name", name);
            }
        },
        Duration::ZERO,
    );
}

/// Members whose handle or name is being typed, offered under the field.
fn people(turn: &Rc<Cell<u32>>, event: &Event) {
    let Some(field) = target(event).and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
    if !field.has_attribute("data-people") {
        return;
    }
    let typed = field.value().trim().trim_start_matches('@').to_owned();
    let mine = turn.get().wrapping_add(1);
    turn.set(mine);
    if typed.len() < 2 {
        return;
    }
    let turn = turn.clone();
    set_timeout(
        move || {
            if turn.get() != mine {
                return;
            }
            spawn_local(async move {
                let asked: String = js_sys::encode_uri_component(&typed).into();
                let path = ["/api/users/search?q=", &asked].concat();
                let Ok(found) = api::get::<Value>(&path).await else { return };
                if turn.get() != mine {
                    return;
                }
                let Ok(Some(list)) = document().query_selector("#rq-people") else { return };
                list.set_inner_html("");
                for user in found["users"].as_array().into_iter().flatten() {
                    let Some(handle) = user["handle"].as_str() else { continue };
                    let Ok(option) = document().create_element("option") else { continue };
                    let _ = option.set_attribute("value", handle);
                    let _ = option.set_attribute("label", user["name"].as_str().unwrap_or(handle));
                    let _ = list.append_child(&option);
                }
            });
        },
        Duration::from_millis(250),
    );
}

fn word(desk: &Element, key: &str) -> String {
    find::<Element>(desk, "[data-rq-words]")
        .and_then(|words| words.get_attribute(&["data-", key].concat()))
        .unwrap_or_default()
}

async fn send(method: &str, path: &str, body: Option<Value>) -> Result<Value, Option<String>> {
    let headers: &[(&str, &str)] = if body.is_some() { &[("content-type", "application/json")] } else { &[] };
    let body = body.map(|b| JsValue::from_str(&b.to_string()));
    match api::raw(method, path, body, headers, Some(60_000)).await {
        Ok(answer) if answer.ok() => Ok(answer.body),
        Ok(answer) => Err(answer.body["error"].as_str().map(str::to_owned)),
        Err(_) => Err(None),
    }
}

fn click(desk: &Element, event: &Event) {
    let Some(at) = target(event) else { return };
    if let Some(button) = near(&at, "[data-rq-decide]") {
        decide(desk.clone(), button);
    } else if let Some(button) = near(&at, "[data-macro-save]") {
        let Some(macros) = near(&button, "[data-macro-box]") else { return };
        let title = find::<HtmlInputElement>(&macros, "[data-macro-title]").map(|i| i.value()).unwrap_or_default();
        let body = find::<HtmlTextAreaElement>(&macros, "textarea").map(|a| a.value()).unwrap_or_default();
        if title.trim().is_empty() || body.trim().is_empty() {
            return;
        }
        let desk = desk.clone();
        spawn_local(async move {
            match send("POST", "/api/admin/mod-macros", Some(json!({ "title": title, "body": body }))).await {
                Ok(_) => draw_again(desk),
                Err(said) => {
                    toast::error(said.unwrap_or_else(|| word(&desk, "macro-failed")));
                }
            }
        });
    } else if let Some(button) = near(&at, "[data-macro-delete]") {
        let picked = near(&button, "[data-macro-box]")
            .and_then(|b| find::<HtmlSelectElement>(&b, "select[data-macro]"))
            .and_then(|select| find::<Element>(&select, "option:checked")?.get_attribute("data-id"));
        let Some(id) = picked else { return };
        let desk = desk.clone();
        spawn_local(async move {
            let asked: String = js_sys::encode_uri_component(&id).into();
            if send("DELETE", &["/api/admin/mod-macros?id=", &asked].concat(), None).await.is_ok() {
                draw_again(desk);
            }
        });
    }
}

/// Resolves or dismisses every open report of one reported thing, or of the picked ones.
fn decide(desk: Element, button: Element) {
    if button.has_attribute("data-busy") {
        return;
    }
    let action = button.get_attribute("data-rq-decide").unwrap_or_default();
    let remove = button.has_attribute("data-remove");
    let groups: Vec<Element> = match button.get_attribute("data-target") {
        Some(_) => near(&button, "[data-group]").into_iter().collect(),
        None => near(&button, "[data-bulk]").map_or_else(Vec::new, |queue| {
            all::<Element>(&queue, "input[data-pick]:checked")
                .iter()
                .filter_map(|tick| near(tick, "[data-group]"))
                .collect()
        }),
    };
    if groups.is_empty() {
        return;
    }
    let reports: u64 = groups.iter().filter_map(|g| g.get_attribute("data-count")?.parse::<u64>().ok()).sum();
    let targets: Vec<Value> = groups
        .iter()
        .filter_map(|g| {
            let key = g.get_attribute("data-group")?;
            let (kind, id) = key.split_once(':')?;
            Some(json!({ "entityType": kind, "entityId": id }))
        })
        .collect();
    // The message goes with a decision on one thing only.
    let message = button
        .get_attribute("data-target")
        .and_then(|_| groups.first())
        .and_then(|g| find::<HtmlTextAreaElement>(g, "textarea[name=message]"))
        .map(|a| a.value().trim().to_owned())
        .filter(|m| !m.is_empty());
    let song = remove && targets.iter().any(|t| t["entityType"] == "song");
    let count = reports.to_string();
    let title = word(&desk, if action == "resolve" { "resolve-title" } else { "dismiss-title" });
    let about = word(&desk, if targets.len() == 1 { "about-one" } else { "about" })
        .replace("{{count}}", &targets.len().to_string());
    let about = if song { [about, word(&desk, "song")].join(" ") } else { about };
    let confirm = Confirm {
        title: title.replace("{{count}}", &count),
        description: Some(about),
        confirm_label: Some(word(&desk, if remove { "remove" } else { &action })),
        danger: remove,
        ..Confirm::default()
    };
    spawn_local(async move {
        let agreed = match lazy::confirm(confirm).await {
            Ok(answer) => answer.await,
            Err(_) => false,
        };
        if !agreed {
            return;
        }
        let _ = button.set_attribute("data-busy", "");
        let mut body = json!({ "targets": targets, "action": action });
        if remove {
            body["deleteContent"] = true.into();
        }
        if let Some(message) = message {
            body["message"] = message.into();
        }
        let outcome = send("POST", "/api/admin/reports/groups/decide", Some(body)).await;
        let _ = button.remove_attribute("data-busy");
        match outcome {
            Ok(done) => {
                let of = |name: &str| done[name].as_u64().unwrap_or(0);
                toast::success(word(&desk, "decided").replace("{{count}}", &of("decided").to_string()));
                if of("skipped") > 0 {
                    toast::info(word(&desk, "skipped").replace("{{count}}", &of("skipped").to_string()));
                }
                if of("takedownFailed") > 0 {
                    toast::error(word(&desk, "takedown"));
                }
                draw_again(desk);
            }
            Err(said) => {
                toast::error(said.unwrap_or_else(|| word(&desk, "failed")));
            }
        }
    });
}
