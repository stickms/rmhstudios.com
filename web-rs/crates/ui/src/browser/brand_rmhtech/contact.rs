//! The form of /adaptive-intelligence/contact: it writes an email in the reader's own mail app and shows it as typed.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlTextAreaElement};

use super::super::dom::{all, find, set_attr};
use super::super::listen;
use crate::calc::html::esc;
use crate::i18n::use_t;

const ACCESS_EMAIL: &str = "info@rmhstudios.com";

pub(super) fn attach(page: &Element) {
    let Some(form) = find::<Element>(page, ".ct-form") else { return };
    let typed = page.clone();
    listen(&form, "input", false, move |_| preview(&typed));
    let sent = page.clone();
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        send(&sent);
    });
}

/// Each field's label and what is in it, in the form's order.
fn values(page: &Element) -> Vec<(String, String)> {
    all::<Element>(page, ".ct-field")
        .iter()
        .filter_map(|field| {
            let label = find::<Element>(field, ".ct-field-label")?.text_content()?;
            let value = match find::<Element>(field, "input") {
                Some(input) => input.unchecked_into::<HtmlInputElement>().value(),
                None => find::<HtmlTextAreaElement>(field, "textarea")?.value(),
            };
            Some((label, value.trim().to_owned()))
        })
        .collect()
}

fn subject(page: &Element) -> String {
    find::<Element>(page, ".ct-win-subject").and_then(|e| e.text_content()).unwrap_or_default()
}

fn send(page: &Element) {
    let mut lines: Vec<String> =
        values(page).iter().map(|(label, value)| [label.as_str(), ": ", value].concat()).collect();
    lines.push(String::new());
    let body = lines.join("\r\n");
    let encoded = |text: &str| String::from(js_sys::encode_uri_component(text));
    let to = ["mailto:", ACCESS_EMAIL, "?subject=", &encoded(&subject(page)), "&body=", &encoded(&body)].concat();
    let _ = window().location().set_href(&to);
    opened(page);
}

fn opened(page: &Element) {
    let t = use_t("c-rmhtech");
    let Some(form) = find::<Element>(page, ".ct-form") else { return };
    if find::<Element>(&form, ".ct-done").is_some() {
        return;
    }
    let done = t.s(
        "contact.form.done",
        "Your mail app should have opened with the message ready. If it did not, write to us directly at",
    );
    let html = [
        "<p class=\"ct-done\" role=\"status\">",
        &esc(done),
        " <a class=\"ct-link\" href=\"mailto:",
        ACCESS_EMAIL,
        "\">",
        ACCESS_EMAIL,
        "</a>.</p>",
    ]
    .concat();
    let _ = form.insert_adjacent_html("beforeend", &html);
    if let Some(envelope) = find::<Element>(page, ".ct-envelope") {
        set_attr(&envelope, "data-sent", Some(""));
    }
    if let Some(head) = find::<Element>(page, ".ct-env-head") {
        let stamp = t.s("contact.env.stamp", "Sent to your mail app");
        let _ = head.insert_adjacent_html("beforeend", &["<span class=\"ct-stamp\">", &esc(stamp), "</span>"].concat());
    }
}

/// The first four filled fields, as lines of the message.
fn preview(page: &Element) {
    let Some(window) = find::<Element>(page, ".ct-window") else { return };
    for old in all::<Element>(&window, ".ct-win-line") {
        old.remove();
    }
    let lines: Vec<String> = values(page)
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .take(4)
        .map(|(label, value)| {
            ["<p class=\"ct-win-line\" dir=\"auto\">", &esc(label), ": ", &esc(value), "</p>"].concat()
        })
        .collect();
    let html = if lines.is_empty() {
        let empty = use_t("c-rmhtech").s("contact.env.empty", "The message appears here as you write.");
        ["<p class=\"ct-win-line ct-win-empty\">", &esc(empty), "</p>"].concat()
    } else {
        lines.concat()
    };
    let _ = window.insert_adjacent_html("beforeend", &html);
}
