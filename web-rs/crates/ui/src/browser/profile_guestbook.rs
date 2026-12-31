//! A profile's guestbook in the browser (`pages/profile_guestbook.rs`): who may sign, signing, hiding, removing,
//! reporting and the older entries.

use leptos::prelude::document;
use leptos::task::spawn_local;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, find, set_attr};
use super::post_menu::refused;
use super::profile::Person;
use super::{ago, api, lazy, listen};
use crate::i18n::use_t;
use crate::islands::toast;

fn panel(person: &Person) -> Option<Element> {
    find::<Element>(&person.page, "[data-panel='guestbook']")
}

fn words(key: &str, english: &'static str) -> &'static str {
    use_t("c-profile-modules").s(key, english)
}

fn book(person: &Person) -> String {
    ["/api/profile/", &person.id, "/guestbook"].concat()
}

pub fn attach(person: &Person) {
    let Some(panel) = panel(person) else { return };
    load(person, None);
    let held = person.clone();
    listen(&panel, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(button) = target.closest("[data-book-more]").ok().flatten() {
            if !button.has_attribute("disabled") {
                let cursor = button.get_attribute("data-book-more");
                set_attr(&button, "disabled", Some(""));
                load(&held, cursor);
            }
            return;
        }
        let Some(button) = target.closest("[data-book]").ok().flatten() else { return };
        let Some(entry) = button.closest("[data-entry]").ok().flatten() else { return };
        let id = entry.get_attribute("data-entry").unwrap_or_default();
        match button.get_attribute("data-book").as_deref() {
            Some("report") => spawn_local(async move {
                let _ = lazy::report("guestbook-entry", id).await;
            }),
            Some("hide") => hide(&held, entry, button, &id),
            Some("delete") => delete(&held, entry, &id),
            _ => {}
        }
    });
    listen(&panel, "input", false, move |event| {
        let Some(area) = event.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) else { return };
        let Some(form) = area.closest("[data-book-sign]").ok().flatten() else { return };
        let written = area.value();
        if let Some(count) = find::<Element>(&form, "[data-count]") {
            // Counted as the field's own limit counts.
            count.set_text_content(Some(&format!("{}/280", written.encode_utf16().count())));
        }
        if let Some(send) = find::<HtmlButtonElement>(&form, "button") {
            send.set_disabled(written.trim().is_empty());
        }
    });
    let held = person.clone();
    listen(&panel, "submit", false, move |event| {
        event.prevent_default();
        sign(&held);
    });
    let held = person.clone();
    listen(&panel, "change", false, move |event| {
        let Some(select) = event.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        if select.has_attribute("data-book-mode") {
            mode(&held, select);
        }
    });
}

/// The book from its newest entry, or the entries after `cursor`.
fn load(person: &Person, cursor: Option<String>) {
    let Some(panel) = panel(person) else { return };
    let mut path = ["/api/rs/profile-guestbook?id=", &person.id].concat();
    if let Some(cursor) = &cursor {
        path.push_str("&cursor=");
        path.push_str(&String::from(js_sys::encode_uri_component(cursor)));
    }
    spawn_local(async move {
        let html = api::part(&path).await;
        let old = find::<Element>(&panel, "[data-book-more]");
        let Ok(html) = html else {
            if let Some(more) = old {
                let _ = more.remove_attribute("disabled");
            }
            let _ = panel.remove_attribute("aria-busy");
            return;
        };
        if cursor.is_none() {
            panel.set_inner_html(&html);
            let _ = panel.remove_attribute("aria-busy");
        } else {
            let Some(holder) = document().create_element("div").ok() else { return };
            holder.set_inner_html(&html);
            if let Some(old) = old {
                old.remove();
            }
            if let (Some(list), Some(new)) =
                (find::<Element>(&panel, ".pass-book"), find::<Element>(&holder, ".pass-book"))
            {
                let _ = list.insert_adjacent_html("beforeend", &new.inner_html());
            }
            if let Some(more) = find::<Element>(&holder, "[data-book-more]") {
                let _ = panel.append_child(&more);
            }
        }
        ago::tell();
    });
}

fn mode(person: &Person, select: HtmlSelectElement) {
    let path = book(person);
    let person = person.clone();
    spawn_local(async move {
        let now = select.value();
        match api::send::<serde::de::IgnoredAny>("PATCH", &path, &json!({ "mode": now })).await {
            Ok(_) => load(&person, None),
            Err(_) => {
                select.set_value(&select.get_attribute("data-was").unwrap_or_default());
                toast::error(words("guestbook-mode-error", "Couldn't update the guestbook"));
            }
        }
    });
}

fn sign(person: &Person) {
    let Some(form) = panel(person).and_then(|p| find::<Element>(&p, "[data-book-sign]")) else { return };
    let body = find::<HtmlTextAreaElement>(&form, "textarea").map(|a| a.value()).unwrap_or_default();
    let body = body.trim().to_owned();
    if body.is_empty() || form.has_attribute("data-busy") {
        return;
    }
    set_attr(&form, "data-busy", Some(""));
    let (path, person) = (book(person), person.clone());
    spawn_local(async move {
        match api::send::<serde::de::IgnoredAny>("POST", &path, &json!({ "body": body })).await {
            Ok(_) => {
                toast::success(words("guestbook-signed", "Signed"));
                load(&person, None);
            }
            Err(error) => {
                refused(&error, words("guestbook-sign-error", "Couldn't sign the guestbook"));
                let _ = form.remove_attribute("data-busy");
            }
        }
    });
}

fn shown_hidden(entry: &Element, button: &Element, hidden: bool) {
    set_attr(entry, "data-hidden", hidden.then_some(""));
    let label = button.get_attribute(if hidden { "data-show" } else { "data-hide" });
    for name in ["aria-label", "title"] {
        set_attr(button, name, label.as_deref());
    }
}

/// Hidden at once, and shown again if the server says no.
fn hide(person: &Person, entry: Element, button: Element, id: &str) {
    let hidden = !entry.has_attribute("data-hidden");
    shown_hidden(&entry, &button, hidden);
    let path = [&book(person), "/", id].concat();
    spawn_local(async move {
        if api::send::<serde::de::IgnoredAny>("PATCH", &path, &json!({ "hidden": hidden })).await.is_err() {
            shown_hidden(&entry, &button, !hidden);
        }
    });
}

/// Gone at once, and back if the server says no.
fn delete(person: &Person, entry: Element, id: &str) {
    let path = [&book(person), "/", id].concat();
    let Some(list) = entry.parent_element() else { return };
    entry.remove();
    let person = person.clone();
    spawn_local(async move {
        if api::act::<serde::de::IgnoredAny>("DELETE", &path).await.is_err() {
            let _ = list.prepend_with_node_1(&entry);
            toast::error(words("guestbook-delete-error", "Couldn't remove the entry"));
        } else if all::<Element>(&list, "[data-entry]").is_empty() {
            load(&person, None);
        }
    });
}
