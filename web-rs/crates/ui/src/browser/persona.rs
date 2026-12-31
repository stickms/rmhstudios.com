//! A persona's chat (`pages/persona.rs`): a message is shown at once, the reply when it comes.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlTextAreaElement, KeyboardEvent};

use super::dom::{esc, find, set_attr};
use super::lazy::PostAsk;
use super::post_menu::Subject;
use super::{api, lazy, listen, stay};
use crate::islands::dialogs::Confirm;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-persona]") else { return };
    let Some(id) = root.get_attribute("data-persona") else { return };
    let Some(thread) = find::<Element>(&root, "[data-pc-thread]") else { return };
    scroll(&thread);
    let held = (root.clone(), thread.clone(), id.clone());
    listen(&root, "click", false, move |event: Event| {
        let (root, _, id) = &held;
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(button)) = at.closest("[data-pc-delete]") {
            let title = button.get_attribute("data-pc-delete").unwrap_or_default();
            delete(id.clone(), title);
        } else if at.closest("[data-pc-report]").ok().flatten().is_some() {
            super::fetch(lazy::report("persona", id.clone()));
        } else if let Ok(Some(button)) = at.closest("[data-pc-moderate]") {
            moderate(id.clone(), &button);
        }
        let _ = root;
    });
    let Some(field) = find::<HtmlTextAreaElement>(&root, ".pc-field") else { return };
    let Some(send) = find::<Element>(&root, ".pc-send") else { return };
    let (typed, button) = (field.clone(), send.clone());
    listen(&field, "input", false, move |_| ready(&typed, &button));
    let held = (root.clone(), thread.clone(), id.clone(), field.clone(), send.clone());
    listen(&field, "keydown", false, move |event| {
        let key: KeyboardEvent = event.unchecked_into();
        if key.key() == "Enter" && !key.shift_key() && !key.is_composing() {
            key.prevent_default();
            let (root, thread, id, field, send) = &held;
            say(root, thread, id, field, send);
        }
    });
    if let Some(form) = find::<Element>(&root, ".pc-form") {
        let held = (root.clone(), thread.clone(), id.clone(), field.clone(), send.clone());
        listen(&form, "submit", false, move |event| {
            event.prevent_default();
            let (root, thread, id, field, send) = &held;
            say(root, thread, id, field, send);
        });
    }
    ready(&field, &send);
}

/// A site admin's remove or edit. A persona that is gone leaves for the list.
fn moderate(id: String, button: &Element) {
    let name = button.get_attribute("data-pc-moderate").unwrap_or_default();
    let tagline = button.get_attribute("data-tagline").unwrap_or_default();
    let words = [&name, "\n", &tagline].concat();
    let done: Box<dyn Fn(&str)> = Box::new(|action| {
        if action == "remove" {
            stay::go(&super::localized("/personas"));
        } else {
            let _ = window().location().reload();
        }
    });
    let subject = Subject { kind: "persona", id, removed: false };
    spawn_local(async move {
        let _ = lazy::post_ask(PostAsk::Moderate(subject, words, done)).await;
    });
}

fn scroll(thread: &Element) {
    thread.set_scroll_top(thread.scroll_height());
}

fn busy(root: &Element) -> bool {
    root.has_attribute("data-sending")
}

fn ready(field: &HtmlTextAreaElement, send: &Element) {
    let off = field.value().trim().is_empty() || send.closest("[data-sending]").ok().flatten().is_some();
    set_attr(send, "disabled", off.then_some(""));
}

fn append(thread: &Element, html: &str) -> Option<Element> {
    let node = super::dom::build(html)?;
    thread.append_child(&node).ok()?;
    scroll(thread);
    Some(node)
}

fn theirs(root: &Element, words: &str) -> String {
    let face = find::<HtmlElement>(root, ".pc-face--head").map(|f| f.inner_html()).unwrap_or_default();
    [
        r#"<div class="pc-theirs"><div class="pc-face" aria-hidden="true">"#,
        &face,
        r#"</div><div dir="auto" class="conversation__theirs t-post min-w-0 whitespace-pre-wrap">"#,
        &esc(words),
        "</div></div>",
    ]
    .concat()
}

fn say(root: &Element, thread: &Element, id: &str, field: &HtmlTextAreaElement, send: &Element) {
    let text = field.value().trim().to_owned();
    if text.is_empty() || busy(root) {
        return;
    }
    field.set_value("");
    set_attr(root, "data-sending", Some(""));
    ready(field, send);
    append(
        thread,
        &[r#"<div class="conversation__mine"><div dir="auto" class="conversation__bubble t-post whitespace-pre-wrap">"#, &esc(&text), "</div></div>"]
            .concat(),
    );
    let typing = find::<web_sys::HtmlTemplateElement>(root, "[data-pc-typing]")
        .and_then(|t| t.content().first_element_child())
        .and_then(|node| node.clone_node_with_deep(true).ok())
        .and_then(|node| thread.append_child(&node).ok());
    scroll(thread);
    let (root, thread, id, field, send) = (root.clone(), thread.clone(), id.to_owned(), field.clone(), send.clone());
    spawn_local(async move {
        let path = ["/api/personas/", &crate::address::segment(&id), "/chat"].concat();
        let said = api::send::<serde_json::Value>("POST", &path, &json!({ "message": text })).await;
        if let Some(typing) = typing.and_then(|t| t.dyn_into::<Element>().ok()) {
            typing.remove();
        }
        let words = match said {
            Ok(data) => data["reply"].as_str().unwrap_or_default().to_owned(),
            Err(error) => {
                let why = error.message.filter(|_| error.status > 0);
                ["(", &why.or_else(|| root.get_attribute("data-pc-failed")).unwrap_or_default(), ")"].concat()
            }
        };
        append(&thread, &theirs(&root, &words));
        set_attr(&root, "data-sending", None);
        ready(&field, &send);
    });
}

fn delete(id: String, title: String) {
    spawn_local(async move {
        let agreed =
            lazy::confirm(Confirm { title, description: None, confirm_label: None, cancel_label: None, danger: true });
        let Ok(asking) = agreed.await else { return };
        // Not deleted: the reader stays on the persona.
        if asking.await
            && api::act::<serde_json::Value>("DELETE", &["/api/personas/", &crate::address::segment(&id)].concat())
                .await
                .is_ok()
        {
            stay::go("/personas");
        }
    });
}
