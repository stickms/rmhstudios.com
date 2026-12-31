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
use super::{api, document, lazy, listen, page_locale};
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
        fill_macro(&at);
        return;
    }
    if let Some(form) = near(&at, "form[data-auto]") {
        // What it will say names what was chosen.
        if let Some(said) = form.get_attribute("data-said-of")
            && let Some(chosen) = find::<Element>(&at, "option:checked").and_then(|o| o.text_content())
        {
            let _ = form.set_attribute("data-said", &said.replace("{{label}}", chosen.trim()));
        }
        let _ = form.unchecked_into::<HtmlFormElement>().request_submit();
    }
}

/// The chosen saved response, with this box's member and reason in it.
fn fill_macro(select: &Element) {
    let Some(macros) = near(select, "[data-macro-box]") else { return };
    let Some(body) = find::<Element>(select, "option:checked").and_then(|o| o.get_attribute("data-body")) else {
        return;
    };
    let of = |name: &str| macros.get_attribute(name).unwrap_or_default();
    let filled = body.replace("{{user}}", &of("data-user")).replace("{{reason}}", &of("data-reason"));
    if let Some(area) = find::<HtmlTextAreaElement>(&macros, "textarea") {
        area.set_value(&filled.chars().take(1000).collect::<String>());
    }
}

/// The new response goes into every box's list, and nothing else on the page moves.
fn add_macro(desk: &Element, saved: &Value) {
    let text = |name: &str| saved[name].as_str().unwrap_or_default();
    for select in all::<Element>(desk, "select[data-macro]") {
        let Ok(option) = document().create_element("option") else { continue };
        let _ = option.set_attribute("value", text("id"));
        let _ = option.set_attribute("data-body", text("body"));
        option.set_text_content(Some(text("title")));
        let _ = select.append_child(&option);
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
    // A flag's key has no capitals and no spaces.
    if field.has_attribute("data-flag-key") {
        let lower = field.value().trim().to_lowercase();
        if lower != field.value() {
            field.set_value(&lower);
        }
    }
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

/// A counted phrase in the form the language's plural rules pick: the server writes every form.
fn counted(desk: &Element, key: &str, count: u64) -> String {
    let forms: Value = serde_json::from_str(&word(desk, key)).unwrap_or_default();
    let languages = js_sys::Array::of1(&page_locale().code.into());
    let rules = js_sys::Intl::PluralRules::new(&languages, &js_sys::Object::new());
    let form: String = rules.select(count as f64).into();
    let said = forms[form.as_str()].as_str().or_else(|| forms["other"].as_str()).unwrap_or_default();
    said.replace("{{count}}", &count.to_string())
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
                Ok(saved) => {
                    add_macro(&desk, &saved);
                    if let Some(field) = find::<HtmlInputElement>(&macros, "[data-macro-title]") {
                        field.set_value("");
                    }
                    if let Some(more) = find::<Element>(&macros, "details") {
                        let _ = more.remove_attribute("open");
                    }
                }
                Err(said) => {
                    toast::error(said.unwrap_or_else(|| word(&desk, "macro-failed")));
                }
            }
        });
    } else if let Some(button) = near(&at, "[data-macro-delete]") {
        let id = near(&button, "[data-macro-box]")
            .and_then(|b| find::<HtmlSelectElement>(&b, "select[data-macro]"))
            .map(|select| select.value())
            .unwrap_or_default();
        if id.is_empty() {
            return;
        }
        let desk = desk.clone();
        spawn_local(async move {
            let asked: String = js_sys::encode_uri_component(&id).into();
            if send("DELETE", &["/api/admin/mod-macros?id=", &asked].concat(), None).await.is_ok() {
                for option in all::<Element>(&desk, "select[data-macro] option") {
                    if option.get_attribute("value").as_deref() == Some(id.as_str()) {
                        option.remove();
                    }
                }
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
    let message = groups
        .first()
        .filter(|_| groups.len() == 1)
        .and_then(|g| find::<HtmlTextAreaElement>(g, "textarea[name=message]"))
        .map(|a| a.value().trim().to_owned())
        .filter(|m| !m.is_empty());
    let song = remove && targets.iter().any(|t| t["entityType"] == "song");
    let title = counted(&desk, if action == "resolve" { "resolve-title" } else { "dismiss-title" }, reports);
    let about = counted(&desk, "about", targets.len() as u64);
    let about = if song { [about, word(&desk, "song")].join(" ") } else { about };
    let confirm = Confirm {
        title,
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
                toast::success(counted(&desk, "decided", of("decided")));
                if of("skipped") > 0 {
                    toast::info(counted(&desk, "skipped", of("skipped")));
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
