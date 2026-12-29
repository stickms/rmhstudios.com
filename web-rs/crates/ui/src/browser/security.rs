//! The bug report form on /security (`components/security/BugBountyForm.tsx`).

use std::rc::Rc;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use super::dom::{self, find};
use super::listen;
use super::{api, select};
use crate::icons::{Icon, markup};

const UNREACHABLE: &str = "We couldn’t reach the server. Please try again, or email security@rmhstudios.com.";
const INCOMPLETE: &str =
    "Please add a title, pick a category and severity, and describe the issue (at least 40 characters).";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    title: String,
    category: String,
    severity: String,
    affected_area: String,
    description: String,
    reporter_name: String,
    reporter_email: String,
    company: String,
}

#[derive(Deserialize)]
struct Said {
    ok: bool,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Options {
    category: Vec<(String, String)>,
    severity: Vec<(String, String)>,
}

pub fn attach() {
    let Ok(Some(form)) = document().query_selector("form.sec-form") else { return };
    let held = form.clone();
    leptos::task::spawn_local(async move {
        let Ok(options) = api::get::<Options>("/assets/rs/security-options.json").await else { return };
        for (end, list) in [("-category", options.category), ("-severity", options.severity)] {
            if let Some(trigger) = find::<HtmlElement>(&held, &format!("[id$='{end}']")) {
                select::wire(trigger, Rc::new(list));
            }
        }
    });
    let held = form.clone();
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        submit(&held);
    });
}

fn value(form: &Element, end: &str) -> String {
    let Some(field) = find::<Element>(form, &format!("[id$='{end}']")) else { return String::new() };
    match field.dyn_into::<HtmlInputElement>() {
        Ok(input) => input.value(),
        Err(field) => match field.dyn_into::<HtmlTextAreaElement>() {
            Ok(area) => area.value(),
            Err(select) => select.get_attribute("data-value").unwrap_or_default(),
        },
    }
}

fn submit(form: &Element) {
    let Some(button) = find::<Element>(form, "button[type=submit]") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    fail(form, None);
    let report = Report {
        title: value(form, "-title"),
        category: value(form, "-category"),
        severity: value(form, "-severity"),
        affected_area: value(form, "-area"),
        description: value(form, "-desc"),
        reporter_name: value(form, "-name"),
        reporter_email: value(form, "-email"),
        company: value(form, "-company"),
    };
    let short = report.description.trim().encode_utf16().count() < 40;
    if report.title.trim().is_empty() || report.category.is_empty() || report.severity.is_empty() || short {
        return fail(form, Some(INCOMPLETE));
    }
    busy(&button, true);
    let form = form.clone();
    leptos::task::spawn_local(async move {
        match api::send::<Said>("POST", "/api/security/report", &report).await {
            Ok(said) if said.ok => return done(&form),
            Ok(said) => fail(&form, said.error.as_deref()),
            Err(_) => fail(&form, Some(UNREACHABLE)),
        }
        busy(&button, false);
    });
}

/// The button's two faces, stacked so that its width holds (`Button loading`).
fn busy(button: &Element, on: bool) {
    dom::set_attr(button, "disabled", on.then_some(""));
    dom::set_attr(button, "data-loading", on.then_some(""));
    dom::set_attr(button, "aria-busy", on.then_some("true"));
    let Some(content) = button.first_element_child() else { return };
    let (Some(label), Some(spinner)) = (content.first_element_child(), content.last_element_child()) else { return };
    let _ = label.class_list().toggle_with_force("opacity-0", on);
    dom::set_attr(&label, "aria-hidden", on.then_some("true"));
    let _ = spinner.class_list().toggle_with_force("invisible", !on);
    dom::set_attr(&spinner, "aria-hidden", (!on).then_some("true"));
    if let Some(icon) = spinner.first_element_child() {
        let _ = icon.class_list().toggle_with_force("animate-spin", on);
    }
}

fn fail(form: &Element, error: Option<&str>) {
    if let Some(old) = find::<Element>(form, ".sec-form__error") {
        old.remove();
    }
    let Some(error) = error else { return };
    let html =
        [r#"<p class="sec-form__error" role="alert">"#, &markup(Icon::AlertTriangle, ""), &dom::esc(error), "</p>"]
            .concat();
    if let (Some(line), Some(actions)) = (dom::build(&html), find::<Element>(form, ".sec-form__actions")) {
        let _ = form.insert_before(&line, Some(&actions));
    }
}

fn done(form: &Element) {
    let html = [
        r#"<div class="sec-form__done" role="status"><span class="sec-form__done-icon">"#,
        &markup(Icon::CircleCheck, ""),
        r#"</span><h3 class="sec-form__done-title">Report received. Thank you.</h3><p class="sec-form__done-body">Our security team reviews every submission. If we need more detail — or you’re in line for a reward — we’ll reach out to the contact you gave us.</p></div>"#,
    ]
    .concat();
    if let Some(card) = dom::build(&html) {
        let _ = form.replace_with_with_node_1(&card);
    }
}
