//! The library's card catalogue in the browser: its search, its drawers, the reading goal's removal and a member's
//! collections and new playlists. The server draws every card; this shows and hides them, and asks for the collections
//! drawn again after one changes.

use std::rc::Rc;

use leptos::prelude::*;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement, HtmlFormElement, HtmlInputElement, MouseEvent};

use super::dom::{all, build, find, set_attr};
use super::{api, lazy, listen, stay};
use crate::islands::dialogs::{Confirm, Prompt};
use crate::islands::toast;

/// As long as the app waits for a drawn cover (`AI_TIMEOUT_MS`).
const COVER_MS: u32 = 60_000;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-library]") else { return };
    let root = Rc::new(root);
    let heard = root.clone();
    listen(&root, "input", false, move |event| {
        let Some(input) = event.target().and_then(|at| at.dyn_into::<HtmlInputElement>().ok()) else { return };
        match input.closest("[data-picker]") {
            Ok(Some(picker)) => {
                sift(&picker, &input.value());
            }
            _ => search(&heard),
        }
    });
    let heard = root.clone();
    listen(&root, "click", false, move |event| click(&heard, &event));
    let heard = root.clone();
    listen(&root, "submit", false, move |event| submit(&heard, &event));
    // `toggle` does not bubble, so it is heard on the way down.
    let heard = root.clone();
    listen(&root, "toggle", true, move |event| {
        let Some(details) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
        if details.has_attribute("data-playlist") && details.has_attribute("open") {
            let empty = find::<Element>(&details, "[data-reel]").is_none();
            if empty {
                leptos::task::spawn_local(reel((*heard).clone(), details));
            }
        }
    });
    // A browser may put the words back into the field on the way back here.
    search(&root);
}

/// Hides what `words` do not find. Returns how many are left.
fn sift(within: &Element, words: &str) -> usize {
    // The browser's own lowercasing: Rust's tables would land in the main file.
    let words = String::from(js_sys::JsString::from(words.trim()).to_lower_case());
    let mut left = 0;
    for item in all::<Element>(within, "[data-find]") {
        let found = item.get_attribute("data-find").is_some_and(|text| text.contains(&words));
        set_attr(&item, "hidden", (!found).then_some(""));
        left += usize::from(found);
    }
    left
}

fn search(root: &Element) {
    let Some(field) = find::<HtmlInputElement>(root, ".lbc-finder input") else { return };
    let words = field.value();
    let asked = !words.trim().is_empty();
    set_attr(root, "data-searching", asked.then_some(""));
    let none = |within: &Element, left: usize| {
        if let Some(none) = find::<Element>(within, "[data-none]") {
            set_attr(&none, "hidden", (!asked || left > 0).then_some(""));
        }
    };
    let mut books = 0;
    for drawer in all::<Element>(root, ".lbc-drawer") {
        let left = sift(&drawer, &words);
        match drawer.get_attribute("data-shelf").as_deref() {
            Some("books") if find::<Element>(&drawer, "[data-collections]").is_some() => none(&drawer, left),
            Some(shelf) => {
                if shelf == "books" {
                    books += left;
                }
                // A shelf of books, or the blog, with nothing left goes; the others say so.
                if find::<Element>(&drawer, "[data-none]").is_some() {
                    none(&drawer, left);
                } else {
                    set_attr(&drawer, "hidden", (asked && left == 0).then_some(""));
                }
            }
            None => {}
        }
    }
    if let Some(empty) = find::<Element>(root, "[data-no-books]") {
        none(&empty, books);
    }
}

fn click(root: &Rc<Element>, event: &Event) {
    let Some(target) = event.target().and_then(|at| at.dyn_into::<Element>().ok()) else { return };
    // "Add a book" opens here; with a modifier it is a link like any other.
    if let Ok(Some(_)) = target.closest("a[data-upload]") {
        if plain(event) {
            event.prevent_default();
            leptos::task::spawn_local(async {
                let _ = lazy::library_upload().await;
            });
        }
        return;
    }
    if let Ok(Some(front)) = target.closest("[data-drawer]") {
        if plain(event) {
            event.prevent_default();
            open(root, &front);
        }
        return;
    }
    let Ok(Some(button)) = target.closest("button[data-do]") else { return };
    let Ok(button) = button.dyn_into::<HtmlButtonElement>() else { return };
    let collection = button.closest("details[data-id]").ok().flatten();
    if let Ok(Some(playlist)) = button.closest("details[data-playlist]") {
        if let Some(act) = button.get_attribute("data-do") {
            in_reel(root.clone(), playlist, button, act);
        }
        return;
    }
    match button.get_attribute("data-do").as_deref() {
        Some("clear") => {
            if let Some(field) = find::<HtmlInputElement>(root, ".lbc-finder input") {
                field.set_value("");
                let _ = field.focus();
            }
            search(root);
        }
        Some("goal") => remove_goal(button),
        Some("done") => close_picker(root),
        Some(act) => {
            if let Some(collection) = collection {
                manage(root.clone(), collection, button, act.to_owned());
            }
        }
        None => {}
    }
}

/// A press that means to follow here.
fn plain(event: &Event) -> bool {
    let click = event.unchecked_ref::<MouseEvent>();
    click.button() == 0 && !(click.ctrl_key() || click.meta_key() || click.shift_key() || click.alt_key())
}

/// Shows one drawer. The address follows, and nothing is loaded.
fn open(root: &Element, front: &Element) {
    let Some(view) = front.get_attribute("data-drawer") else { return };
    set_attr(root, "data-view", Some(&view));
    for other in all::<Element>(root, ".lbc-bank a") {
        set_attr(&other, "aria-current", (other == *front).then_some("page"));
    }
    if let (Ok(history), Some(href)) = (window().history(), front.get_attribute("href")) {
        let state = history.state().unwrap_or(JsValue::NULL);
        let _ = history.replace_state_with_url(&state, "", Some(&href));
    }
}

fn remove_goal(button: HtmlButtonElement) {
    let Some(year) = button.get_attribute("data-year") else { return };
    button.set_disabled(true);
    leptos::task::spawn_local(async move {
        let path = ["/api/reading/goal?year=", &year].concat();
        match api::act::<IgnoredAny>("DELETE", &path).await {
            Ok(_) => stay::go("/library"),
            Err(_) => {
                button.set_disabled(false);
                toast::error(button.get_attribute("data-failed").unwrap_or_default());
            }
        }
    });
}

/// The shelves of books drawn again, in the place of the ones there (an admin's change, an upload).
pub(super) async fn redraw_books(root: &Element) {
    let Ok(html) = api::part("/api/rs/library-books").await else { return };
    let Some(new) = build(&["<div>", &html, "</div>"].concat()) else { return };
    let old: Vec<Element> =
        all::<Element>(root, ":scope > [data-shelf=books]:not(.lbc-goal):not(:has([data-collections]))");
    let Some(first) = old.first() else { return };
    while let Some(shelf) = new.first_element_child() {
        if first.before_with_node_1(&shelf).is_err() {
            return;
        }
    }
    for shelf in old {
        shelf.remove();
    }
    search(root);
}

/// The collections drawn again, with the same ones open.
pub(super) async fn redraw(root: &Element) {
    let Some(old) = find::<Element>(root, "[data-collections]").and_then(|c| c.closest(".lbc-drawer").ok().flatten())
    else {
        return;
    };
    let Ok(html) = api::part("/api/rs/library-collections").await else { return };
    let Some(new) = build(&html) else { return };
    let open: Vec<String> =
        all::<Element>(&old, "details[open][data-id]").iter().filter_map(|d| d.get_attribute("data-id")).collect();
    for details in all::<Element>(&new, "details[data-id]") {
        if details.get_attribute("data-id").is_some_and(|id| open.contains(&id)) {
            set_attr(&details, "open", Some(""));
        }
    }
    let _ = old.replace_with_with_node_1(&new);
    search(root);
}

/// Puts the list of a member's own books into `collection`, pressed where it has them.
fn open_picker(root: &Element, collection: &Element) {
    let Some(picker) = find::<Element>(root, "[data-picker]") else { return };
    let held: Vec<String> =
        all::<Element>(collection, "li[data-slug]").iter().filter_map(|li| li.get_attribute("data-slug")).collect();
    for button in all::<Element>(&picker, "button[data-slug]") {
        let has = button.get_attribute("data-slug").is_some_and(|slug| held.contains(&slug));
        set_attr(&button, "aria-pressed", Some(if has { "true" } else { "false" }));
    }
    let _ = collection.append_child(&picker);
    set_attr(&picker, "hidden", None);
    if let Some(field) = find::<HtmlInputElement>(&picker, "input") {
        field.set_value("");
        sift(&picker, "");
        let _ = field.focus();
    }
}

/// Takes the list out of the collection it is in, so that drawing the collections again does not lose it.
fn close_picker(root: &Element) {
    let Some(picker) = find::<Element>(root, "[data-picker]") else { return };
    let back = picker.parent_element().and_then(|at| find::<HtmlButtonElement>(&at, "[data-do=add]"));
    set_attr(&picker, "hidden", Some(""));
    if let Some(home) = find::<Element>(root, "[data-collections]") {
        let _ = home.append_child(&picker);
    }
    if let Some(back) = back {
        let _ = back.focus();
    }
}

fn manage(root: Rc<Element>, collection: Element, button: HtmlButtonElement, act: String) {
    let Some(id) = collection.get_attribute("data-id") else { return };
    let Some(words) = find::<Element>(&root, "[data-collections]") else { return };
    let word = move |name: &str| words.get_attribute(name).unwrap_or_default();
    let path = ["/api/library/collection/", &id].concat();
    if act == "add" {
        open_picker(&root, &collection);
        return;
    }
    leptos::task::spawn_local(async move {
        match act.as_str() {
            "put" => {
                let Some(slug) = button.get_attribute("data-slug") else { return };
                let has = button.get_attribute("aria-pressed").as_deref() == Some("true");
                let method = if has { "DELETE" } else { "POST" };
                button.set_disabled(true);
                let items = [&path, "/items"].concat();
                if api::send::<IgnoredAny>(method, &items, &json!({ "bookSlug": slug })).await.is_ok() {
                    // The list stays where it is; the drawer under it is drawn again around it.
                    set_attr(&button, "aria-pressed", Some(if has { "false" } else { "true" }));
                    let holding = find::<Element>(&root, "[data-picker]");
                    close_picker(&root);
                    redraw(&root).await;
                    let again = ["details[data-id=\"", &id, "\"]"].concat();
                    if let (Some(picker), Some(details)) = (holding, find::<Element>(&root, &again)) {
                        if let Some(fresh) = find::<Element>(&root, "[data-picker]") {
                            fresh.remove();
                        }
                        let _ = details.append_child(&picker);
                        set_attr(&picker, "hidden", None);
                    }
                }
                button.set_disabled(false);
                let _ = button.focus();
            }
            "remove" => {
                let Some(slug) =
                    button.closest("li[data-slug]").ok().flatten().and_then(|li| li.get_attribute("data-slug"))
                else {
                    return;
                };
                let items = [&path, "/items"].concat();
                if api::send::<IgnoredAny>("DELETE", &items, &json!({ "bookSlug": slug })).await.is_ok() {
                    close_picker(&root);
                    redraw(&root).await;
                }
            }
            "cover" => {
                button.set_disabled(true);
                let cover = [&path, "/cover"].concat();
                match api::post_within::<IgnoredAny>(&cover, &json!({}), COVER_MS).await {
                    Ok(_) => {
                        close_picker(&root);
                        redraw(&root).await;
                    }
                    Err(error) => {
                        toast::error(error.message.unwrap_or_else(|| word("data-no-cover")));
                        button.set_disabled(false);
                    }
                }
            }
            "rename" => {
                let Ok(asked) = lazy::prompt(Prompt {
                    title: word("data-rename"),
                    initial_value: collection.get_attribute("data-title").unwrap_or_default(),
                    ..Prompt::default()
                })
                .await
                else {
                    return;
                };
                let Some(title) = asked.await.map(|title| title.trim().to_owned()).filter(|t| !t.is_empty()) else {
                    return;
                };
                if api::send::<IgnoredAny>("PATCH", &path, &json!({ "title": title })).await.is_ok() {
                    close_picker(&root);
                    redraw(&root).await;
                }
            }
            "delete" => {
                let question = Confirm {
                    title: word("data-delete"),
                    confirm_label: Some(word("data-delete-label")),
                    danger: true,
                    ..Confirm::default()
                };
                let Ok(asked) = lazy::confirm(question).await else { return };
                if asked.await && api::act::<IgnoredAny>("DELETE", &path).await.is_ok() {
                    close_picker(&root);
                    redraw(&root).await;
                }
            }
            _ => {}
        }
    });
}

fn submit(root: &Rc<Element>, event: &Event) {
    let Some(form) = event.target().and_then(|at| at.dyn_into::<HtmlFormElement>().ok()) else { return };
    event.prevent_default();
    if form.has_attribute("data-collab") {
        add_collaborator(root.clone(), form);
        return;
    }
    let value = |name: &str| {
        let input = find::<HtmlInputElement>(&form, &["[name=", name, "]"].concat());
        input.map(|input| input.value().trim().to_owned()).unwrap_or_default()
    };
    let playlist = form.has_attribute("data-playlist-new");
    let (path, body, name) = if playlist {
        let name = value("name");
        ("/api/playlists", json!({ "name": name, "kind": "video" }), name)
    } else {
        let title = value("title");
        ("/api/library/collections", json!({ "title": title, "description": value("description") }), title)
    };
    if name.is_empty() {
        return;
    }
    let button = find::<HtmlButtonElement>(&form, "button[type=submit]");
    if let Some(button) = &button {
        button.set_disabled(true);
    }
    let root = root.clone();
    leptos::task::spawn_local(async move {
        match api::send::<IgnoredAny>("POST", path, &body).await {
            Ok(_) if playlist => stay::go("/library?view=playlists"),
            Ok(_) => {
                close_picker(&root);
                redraw(&root).await;
            }
            Err(error) if playlist => {
                toast::error(error.message.unwrap_or_else(|| form.get_attribute("data-failed").unwrap_or_default()));
            }
            Err(_) => {}
        }
        if let Some(button) = button {
            button.set_disabled(false);
        }
    });
}

/// What the list of playlists says about itself.
fn said(root: &Element, name: &str) -> String {
    find::<Element>(root, "[data-reels]").and_then(|list| list.get_attribute(name)).unwrap_or_default()
}

/// A playlist's insides, drawn by the server: the first time it is opened, and after a change.
async fn reel(root: Element, details: Element) {
    let (Some(id), role) = (details.get_attribute("data-playlist"), details.get_attribute("data-role")) else { return };
    let held = find::<Element>(&details, "[data-reel]");
    if held.is_none() {
        let Some(waiting) = build("<p data-reel=\"\" class=\"t-body\" role=\"status\"></p>") else { return };
        waiting.set_text_content(Some(&said(&root, "data-loading")));
        let _ = details.append_child(&waiting);
    }
    let role = role.unwrap_or_default();
    let path = ["/api/rs/library-playlist/", &id, "?role=", &role].concat();
    let new = api::part(&path).await.ok().and_then(|html| build(&html));
    let old = find::<Element>(&details, "[data-reel]");
    match (new, old) {
        (Some(new), Some(old)) => {
            let count = new.get_attribute("data-items");
            if let (Some(words), Some(at)) = (count, find::<Element>(&details, "[data-count]")) {
                at.set_text_content(Some(&words));
            }
            let _ = old.replace_with_with_node_1(&new);
        }
        (None, old) => {
            toast::error(said(&root, "data-load-failed"));
            // Shut again, so that opening it asks again.
            if held.is_none() {
                if let Some(old) = old {
                    old.remove();
                }
                set_attr(&details, "open", None);
            }
        }
        _ => {}
    }
}

fn in_reel(root: Rc<Element>, details: Element, button: HtmlButtonElement, act: String) {
    let Some(id) = details.get_attribute("data-playlist") else { return };
    let path = ["/api/playlists/", &id].concat();
    let row = button.closest("li[data-item], li[data-user]").ok().flatten();
    leptos::task::spawn_local(async move {
        match act.as_str() {
            "playlist-rename" => {
                let name = find::<Element>(&details, "summary .lbc-name");
                let had = name.as_ref().and_then(|at| at.text_content()).unwrap_or_default();
                let Ok(asked) = lazy::prompt(Prompt {
                    title: said(&root, "data-rename"),
                    initial_value: had.clone(),
                    ..Prompt::default()
                })
                .await
                else {
                    return;
                };
                let Some(new) =
                    asked.await.map(|new| new.trim().to_owned()).filter(|new| !new.is_empty() && *new != had)
                else {
                    return;
                };
                match api::send::<IgnoredAny>("PATCH", &path, &json!({ "name": new })).await {
                    Ok(_) => {
                        if let Some(at) = name {
                            at.set_text_content(Some(&new));
                        }
                    }
                    Err(_) => {
                        toast::error(said(&root, "data-rename-failed"));
                    }
                }
            }
            "playlist-delete" => {
                let question = Confirm {
                    title: said(&root, "data-delete"),
                    description: Some(said(&root, "data-delete-desc")),
                    confirm_label: Some(said(&root, "data-delete-label")),
                    danger: true,
                    ..Confirm::default()
                };
                let Ok(asked) = lazy::confirm(question).await else { return };
                if !asked.await {
                    return;
                }
                match api::act::<IgnoredAny>("DELETE", &path).await {
                    // The count on the drawer and the words for none are the server's.
                    Ok(_) => stay::go("/library?view=playlists"),
                    Err(_) => {
                        toast::error(said(&root, "data-delete-failed"));
                    }
                }
            }
            "item-remove" | "collab-remove" => {
                let item = act == "item-remove";
                let (from, key, failed) = if item {
                    ("/items/", "data-item", "data-item-failed")
                } else {
                    ("/collaborators/", "data-user", "data-collab-failed")
                };
                let Some(row) = row else { return };
                let Some(which) = row.get_attribute(key) else { return };
                button.set_disabled(true);
                match api::act::<IgnoredAny>("DELETE", &[&path, from, &which].concat()).await {
                    Ok(_) => {
                        row.remove();
                        // The row's count, and the words for none, are the server's.
                        if item {
                            reel((*root).clone(), details).await;
                        }
                    }
                    Err(_) => {
                        button.set_disabled(false);
                        toast::error(said(&root, failed));
                    }
                }
            }
            _ => {}
        }
    });
}

fn add_collaborator(root: Rc<Element>, form: HtmlFormElement) {
    let Ok(Some(details)) = form.closest("details[data-playlist]") else { return };
    let Some(id) = details.get_attribute("data-playlist") else { return };
    let handle = find::<HtmlInputElement>(&form, "[name=handle]").map(|at| at.value().trim().to_owned());
    let Some(handle) = handle.filter(|handle| !handle.is_empty()) else { return };
    let button = find::<HtmlButtonElement>(&form, "button[type=submit]");
    if let Some(button) = &button {
        button.set_disabled(true);
    }
    leptos::task::spawn_local(async move {
        let path = ["/api/playlists/", &id, "/collaborators"].concat();
        match api::send::<IgnoredAny>("POST", &path, &json!({ "handle": handle })).await {
            Ok(_) => reel((*root).clone(), details).await,
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| said(&root, "data-add-failed")));
            }
        }
        if let Some(button) = button {
            button.set_disabled(false);
        }
    });
}
