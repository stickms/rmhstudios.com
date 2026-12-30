//! The dialogs: opened from their templates, filled and sent.

use js_sys::Reflect;
use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::address::segment;
use site_ui::browser::{api, dom, field, stay};
use site_ui::islands::toast;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlDialogElement, HtmlTemplateElement, Node};

use super::{act, body, words};

pub fn find(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

pub fn within(element: &Element, selector: &str) -> Option<Element> {
    dom::find(element, selector)
}

pub fn value(element: &Element) -> String {
    field(element, "value").as_string().unwrap_or_default()
}

pub fn set(element: &Element, name: &str, value: impl Into<JsValue>) {
    let _ = Reflect::set(element, &name.into(), &value.into());
}

/// The value of the form's field of this name.
fn named(form: &Element, name: &str) -> String {
    within(form, &format!("[name=\"{name}\"]")).map_or_else(String::new, |e| value(&e))
}

pub fn attr_of(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// What a `<template>` holds, in no document yet.
pub fn cloned(template: &Element) -> Option<Element> {
    let template = template.dyn_ref::<HtmlTemplateElement>()?;
    let first = template.content().first_element_child()?;
    let node: &Node = &first;
    Some(node.clone_node_with_deep(true).ok()?.unchecked_into())
}

/// Opens the dialog drawn as `data-lx-dialog="<name>"`, inside the ladder's root so that it wears its palette.
pub fn open(name: &str) -> Option<Element> {
    let template = find(&format!("template[data-lx-dialog=\"{}\"]", name.replace(['"', '\\'], "")))?;
    let dialog = cloned(&template)?;
    let root: Element = match find(".lx-root") {
        Some(root) => root,
        None => dom::body()?.into(),
    };
    root.append_child(&dialog).ok()?;
    words::localize(&dialog);
    if let Some(form) = within(&dialog, "[data-lx-form=\"offer\"]") {
        fill_offer(&form);
    }
    let _ = dialog.unchecked_ref::<HtmlDialogElement>().show_modal();
    Some(dialog)
}

/// Closing gives focus back to what opened it.
pub fn close(dialog: &Element) {
    if let Some(dialog) = dialog.dyn_ref::<HtmlDialogElement>() {
        dialog.close();
    }
    dialog.remove();
}

pub fn dialog_of(element: &Element) -> Option<Element> {
    element.closest("dialog.lx-dialog").ok().flatten()
}

/// Spinner and no second press while its work runs.
pub fn busy(button: &Element, on: bool) {
    set(button, "disabled", on);
    dom::set_attr(button, "aria-busy", on.then_some("true"));
    let faces = dom::all::<Element>(button, ".lx-btn__face");
    if let [label, spinner] = faces.as_slice() {
        let _ = label.class_list().toggle_with_force("is-hidden", on);
        let _ = spinner.class_list().toggle_with_force("is-invisible", !on);
        dom::set_attr(spinner, "aria-hidden", (!on).then_some("true"));
        if let Some(svg) = within(spinner, "svg") {
            let _ = svg.class_list().toggle_with_force("lx-spin", on);
        }
    }
}

/// The record dialog, for one application.
pub fn record(application: &str, role: &str, company: &str) {
    let Some(dialog) = open("offer-new") else { return };
    if let Some(form) = within(&dialog, "form") {
        let _ = form.set_attribute("data-application", application);
    }
    if let Some(line) = within(&dialog, "[data-say]") {
        let text = attr_of(&line, "data-say").replace("{{role}}", role).replace("{{company}}", company);
        line.set_text_content(Some(&text));
    }
}

fn fill_offer(form: &Element) {
    let digits = words::digits(&named(form, "currency"));
    for input in dom::all::<Element>(form, "input[data-minor]") {
        let bonus = input.get_attribute("name").as_deref() == Some("bonusValue");
        if bonus && named(form, "bonusKind") != "amount" {
            continue;
        }
        if let Ok(minor) = attr_of(&input, "data-minor").parse::<i64>() {
            set(&input, "value", body::to_decimal(minor, digits));
        }
    }
    shown(form);
}

/// The fields that are there only for some kinds of pay and bonus.
pub fn shown(form: &Element) {
    let kind = named(form, "bonusKind");
    for (row, on) in [("offer-hoursPerWeek", named(form, "payPeriod") == "hour"), ("offer-bonusValue", kind != "none")]
    {
        if let Some(row) = within(form, &format!("[data-lx-row=\"{row}\"]")) {
            dom::set_attr(&row, "hidden", (!on).then_some(""));
        }
    }
    if let Some(label) = within(form, "[data-say-percent]") {
        let name = if kind == "percent" { "data-say-percent" } else { "data-say-amount" };
        label.set_text_content(Some(&attr_of(&label, name)));
    }
}

fn form_error(form: &Element, text: Option<&str>) {
    if let Some(line) = within(form, "[data-lx-form-error]") {
        line.set_text_content(text);
        dom::set_attr(&line, "hidden", text.is_none().then_some(""));
    }
}

fn messages(form: &Element) -> Value {
    serde_json::from_str(&attr_of(form, "data-messages")).unwrap_or_default()
}

fn submit_button(form: &Element) -> Option<Element> {
    within(form, "button[type=\"submit\"]")
}

pub fn send_offer(form: Element) {
    let words_of = messages(&form);
    let digits = words::digits(&named(&form, "currency"));
    for input in dom::all::<Element>(&form, "[aria-invalid]") {
        dom::set_attr(&input, "aria-invalid", None);
    }
    let mut built = match body::offer(|name| named(&form, name), digits) {
        Ok(built) => built,
        Err(wrong) => {
            form_error(&form, words_of[wrong].as_str());
            if let Some(input) = within(&form, &format!("[name=\"{wrong}\"]")) {
                let _ = input.set_attribute("aria-invalid", "true");
                dom::focus(&input);
            }
            return;
        }
    };
    form_error(&form, None);
    let id = attr_of(&form, "data-id");
    let (method, path) = if id.is_empty() {
        built["applicationId"] = json!(attr_of(&form, "data-application"));
        ("POST", "/api/rmhladder/offers".to_owned())
    } else {
        ("PATCH", format!("/api/rmhladder/offers/{}", segment(&id)))
    };
    let button = submit_button(&form);
    if let Some(button) = &button {
        busy(button, true);
    }
    let done = attr_of(&form, "data-say-done");
    leptos::task::spawn_local(async move {
        match api::send::<Value>(method, &path, &built).await {
            Ok(_) => {
                toast::success(done);
                if let Some(dialog) = dialog_of(&form) {
                    close(&dialog);
                }
                act::refresh().await;
            }
            Err(_) => {
                form_error(&form, words_of["save"].as_str());
                if let Some(button) = &button {
                    busy(button, false);
                }
            }
        }
    });
}

fn field_error(form: &Element, name: &str, text: Option<&str>) {
    let Some(input) = within(form, &format!("[name=\"{name}\"]")) else { return };
    let id = format!("own-job-{name}-error");
    dom::set_attr(&input, "aria-invalid", text.map(|_| "true"));
    dom::set_attr(&input, "aria-describedby", text.map(|_| id.as_str()));
    if let Some(line) = within(form, &format!("[id=\"{id}\"]")) {
        line.set_text_content(text);
        dom::set_attr(&line, "hidden", text.is_none().then_some(""));
    }
    let hint = input.parent_element().and_then(|row| within(&row, "[data-lx-hint]"));
    if let Some(hint) = hint {
        dom::set_attr(&hint, "hidden", text.map(|_| ""));
    }
}

const OWN_FIELDS: [&str; 7] = ["title", "company", "link", "location", "deadline", "payMin", "payMax"];

pub fn send_own(form: Element) {
    let words_of = messages(&form);
    for name in OWN_FIELDS {
        field_error(&form, name, None);
    }
    form_error(&form, None);
    let built = body::own_job(|name| named(&form, name));
    let id = attr_of(&form, "data-id");
    let (method, path) = if id.is_empty() {
        ("POST", "/api/rmhladder/own-jobs".to_owned())
    } else {
        ("PATCH", format!("/api/rmhladder/own-jobs/{}", segment(&id)))
    };
    let button = submit_button(&form);
    if let Some(button) = &button {
        busy(button, true);
    }
    let done = attr_of(&form, "data-say-done");
    leptos::task::spawn_local(async move {
        let headers = [("content-type", "application/json")];
        let answer = api::raw(method, &path, Some(built.to_string().into()), &headers, Some(15_000)).await;
        let said = match answer {
            Ok(answer) if answer.ok() => {
                toast::success(done);
                if let Some(dialog) = dialog_of(&form) {
                    close(&dialog);
                }
                act::refresh().await;
                return;
            }
            Ok(answer) => Some(answer.body),
            Err(_) => None,
        };
        if let Some(button) = &button {
            busy(button, false);
        }
        let issues = said.as_ref().and_then(|body| body["issues"].as_array()).filter(|list| !list.is_empty());
        let Some(issues) = issues else {
            let own = said.as_ref().and_then(|body| body["error"].as_str());
            form_error(&form, own.or_else(|| words_of["save"].as_str()));
            return;
        };
        let mut first = None;
        let mut seen: Vec<&str> = Vec::new();
        for issue in issues {
            let name = issue["field"].as_str().unwrap_or_default();
            if name.is_empty() || seen.contains(&name) {
                continue;
            }
            seen.push(name);
            let kind = issue["message"].as_str().unwrap_or_default();
            let key = if matches!(kind, "payOrder" | "payTooLarge") { kind } else { name };
            field_error(&form, name, words_of[key].as_str().or_else(|| words_of["field"].as_str()));
            first = first.or_else(|| within(&form, &format!("[name=\"{name}\"]")));
        }
        if let Some(first) = first {
            dom::focus(&first);
        }
    });
}

/// A button of a confirmation, which closes as it is pressed.
pub fn confirmed(button: &Element, method: &'static str, path: String, body: Option<Value>) {
    let [done, failed, go] = ["data-say-done", "data-say-failed", "data-go"].map(|name| attr_of(button, name));
    if let Some(dialog) = dialog_of(button) {
        close(&dialog);
    }
    leptos::task::spawn_local(async move {
        let answer = match &body {
            Some(body) => api::send::<Value>(method, &path, body).await,
            None => api::act::<Value>(method, &path).await,
        };
        match answer {
            Ok(_) => {
                if !done.is_empty() {
                    toast::success(done);
                }
                if go.is_empty() {
                    act::refresh().await;
                } else {
                    stay::go(&go);
                }
            }
            Err(error) => {
                toast::error(error.message.unwrap_or(failed));
            }
        }
    });
}

pub fn accept(button: Element) {
    let Some(dialog) = dialog_of(&button) else { return };
    let ticked: Vec<String> = dom::all::<Element>(&dialog, "input:checked").iter().map(value).collect();
    let path = format!("/api/rmhladder/offers/{}/decide", segment(&attr_of(&button, "data-id")));
    busy(&button, true);
    leptos::task::spawn_local(async move {
        let body = json!({ "decision": "accept", "withdrawApplicationIds": ticked });
        match api::send::<Value>("POST", &path, &body).await {
            Ok(answer) => {
                let n = answer["withdrawn"].as_u64().unwrap_or(0);
                let forms: Value = serde_json::from_str(&attr_of(&button, "data-forms")).unwrap_or_default();
                let form = forms[words::category(n as f64)].as_str().or_else(|| forms["other"].as_str());
                toast::success(form.unwrap_or_default().replace("{{count}}", &n.to_string()));
                close(&dialog);
                act::refresh().await;
            }
            Err(_) => {
                toast::error(attr_of(&button, "data-say-failed"));
                busy(&button, false);
            }
        }
    });
}
