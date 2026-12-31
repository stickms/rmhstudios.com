//! /join and /join/:code (`pages/join.rs`): the typed code, "Add to my worlds" and "Copy the code".

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::{document, set_timeout_with_handle, window};
use leptos::task::spawn_local;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement, HtmlInputElement};

use super::dom::find;
use super::{api, listen, stay};
use crate::calc::join_code;
use crate::i18n::use_t;
use crate::islands::toast;

pub fn attach() {
    let page = document();
    if let Ok(Some(form)) = page.query_selector("[data-world-door]") {
        typed(&form);
    }
    if let Ok(Some(form)) = page.query_selector("[data-enter]") {
        enter(&form);
    }
    if let Ok(Some(button)) = page.query_selector("[data-copy-code]") {
        copy(&button);
    }
}

/// Marks a field as wrong and shows its sentence, or takes both back.
fn wrong(field: Option<&Element>, error: Option<&Element>, id: &str, is: bool) {
    if let Some(field) = field {
        let mark = |name: &str, value: &str| {
            let _ = if is { field.set_attribute(name, value) } else { field.remove_attribute(name) };
        };
        mark("aria-invalid", "true");
        mark("aria-describedby", id);
    }
    if let Some(error) = error {
        let _ = error.toggle_attribute_with_force("hidden", !is);
    }
}

fn typed(form: &Element) {
    let Some(field) = find::<HtmlInputElement>(form, "input") else { return };
    let error = find::<Element>(form, "#join-code-error");
    let (held, said) = (field.clone(), error.clone());
    listen(&field, "input", false, move |_| wrong(Some(&held), said.as_ref(), "join-code-error", false));
    listen(form, "submit", false, move |event| {
        event.prevent_default();
        match join_code::read(&field.value()) {
            Some(code) => stay::go(&["/join/", &join_code::show(&code)].concat()),
            None => wrong(Some(&field), error.as_ref(), "join-code-error", true),
        }
    });
}

fn busy(button: Option<&Element>, is: bool) {
    let Some(button) = button else { return };
    for name in ["disabled", "data-loading"] {
        let _ = button.toggle_attribute_with_force(name, is);
    }
    let _ = if is { button.set_attribute("aria-busy", "true") } else { button.remove_attribute("aria-busy") };
    if let Some(label) = find::<Element>(button, "[data-slot=button-content] > :first-child") {
        let _ = label.class_list().toggle_with_force("opacity-0", is);
    }
    if let Some(wheel) = find::<Element>(button, "[data-slot=button-content] > :last-child") {
        let _ = wheel.class_list().toggle_with_force("invisible", !is);
        if let Some(svg) = find::<Element>(&wheel, "svg") {
            let _ = svg.class_list().toggle_with_force("animate-spin", is);
        }
    }
}

/// The words of the `<template>` named for why it was refused, or those for anything else.
fn words(form: &Element, why: &str) -> String {
    let named =
        |name: &str| find::<web_sys::HtmlTemplateElement>(form, &["template[data-said=\"", name, "\"]"].concat());
    let known = why.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    let template = known.then(|| named(why)).flatten().or_else(|| named(""));
    template.and_then(|t| t.content().text_content()).map(|said| said.trim().to_owned()).unwrap_or_default()
}

fn enter(form: &Element) {
    let sending = Rc::new(Cell::new(false));
    let field = find::<HtmlInputElement>(form, "input[type=password]");
    let held = form.clone();
    listen(form, "submit", false, move |event| {
        event.prevent_default();
        if sending.replace(true) {
            return;
        }
        let (form, field, sending) = (held.clone(), field.clone(), sending.clone());
        let button = find::<Element>(&form, "button[type=submit]");
        let error = find::<Element>(&form, "#invite-error");
        busy(button.as_ref(), true);
        wrong(field.as_ref().map(AsRef::as_ref), error.as_ref(), "invite-error", false);
        let mut body = json!({ "code": form.get_attribute("data-enter").unwrap_or_default() });
        if let Some(password) = field.as_ref().map(HtmlInputElement::value).filter(|p| !p.is_empty()) {
            body["password"] = password.into();
        }
        spawn_local(async move {
            let body = JsValue::from_str(&body.to_string());
            let headers = [("content-type", "application/json")];
            let why = match api::raw("POST", "/api/worlds/enter", Some(body), &headers, None).await {
                Ok(answer) if answer.ok() => None,
                Ok(answer) if answer.status == 429 => Some("too_many".to_owned()),
                Ok(answer) => Some(answer.body["code"].as_str().unwrap_or_default().to_owned()),
                Err(_) => Some(String::new()),
            };
            match why {
                None => {
                    if let Some(inside) = find::<web_sys::HtmlTemplateElement>(&form, "template[data-inside]")
                        && let Ok(copy) = inside.content().clone_node_with_deep(true)
                        && let Some(parent) = form.parent_node()
                    {
                        let _ = parent.replace_child(&copy, &form);
                    }
                }
                Some(why) => {
                    if let Some(error) = &error {
                        error.set_text_content(Some(&words(&form, &why)));
                    }
                    wrong(field.as_ref().map(AsRef::as_ref), error.as_ref(), "invite-error", true);
                    busy(button.as_ref(), false);
                    sending.set(false);
                }
            }
        });
    });
}

/// The icon and what a screen reader hears, before and after.
fn copied(button: &Element, is: bool) {
    let t = use_t("c-ui");
    let done = t.s("copied", "Copied");
    for (selector, hidden) in [("[data-idle]", is), ("[data-done]", !is)] {
        if let Some(part) = find::<HtmlElement>(button, selector) {
            let _ = part.toggle_attribute_with_force("hidden", hidden);
        }
    }
    let label = if is { done.to_owned() } else { button.get_attribute("title").unwrap_or_default() };
    let _ = button.set_attribute("aria-label", &label);
    if let Some(status) = find::<Element>(button, "[role=status]") {
        status.set_text_content(Some(if is { done } else { "" }));
    }
}

fn copy(button: &Element) {
    let held = button.clone();
    let timer = Rc::new(Cell::new(None::<leptos::prelude::TimeoutHandle>));
    listen(button, "click", false, move |_| {
        let code = held.get_attribute("data-copy-code").unwrap_or_default();
        let write = window().navigator().clipboard().write_text(&code);
        let (button, timer) = (held.clone().unchecked_into::<Element>(), timer.clone());
        spawn_local(async move {
            if wasm_bindgen_futures::JsFuture::from(write).await.is_err() {
                return;
            }
            copied(&button, true);
            toast::success(use_t("c-ui").s("copied", "Copied"));
            if let Some(old) = timer.take() {
                old.clear();
            }
            let back = move || copied(&button, false);
            timer.set(set_timeout_with_handle(back, std::time::Duration::from_secs(2)).ok());
        });
    });
}
