//! /follows: search and sort without leaving, rows that act, and the bulk bar.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement};

use super::dom::{all, find, set_attr};
use super::{api, listen};
use crate::address::segment;
use crate::i18n::use_t;
use crate::islands::dialogs::{self, Confirm};
use crate::islands::toast::{self, Kind, Toast};

#[derive(Deserialize)]
struct Bulk {
    done: u64,
}

#[derive(Clone)]
struct Door {
    page: Element,
    followers: bool,
    /// The latest list asked for: an older answer is dropped.
    asked: Rc<Cell<u32>>,
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-door]") else { return };
    if find::<Element>(&page, ".door-list").is_none() {
        return;
    }
    let followers = find::<Element>(&page, "[data-side=followers][aria-current]").is_some();
    let door = Door { page: page.clone(), followers, asked: Rc::default() };
    let held = door.clone();
    listen(&page, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        if button.has_attribute("data-more") {
            return load(&held, Some(button));
        }
        let row = button.closest(".door-row").ok().flatten();
        match (button.get_attribute("data-act").as_deref(), row) {
            (Some("unfollow"), Some(row)) => unfollow(&held, row, button),
            (Some("back"), Some(row)) => follow_back(&held, row, button),
            (Some("remove"), Some(row)) => remove(&held, row),
            (Some("clear"), _) => select_all(&held, false),
            (Some("bulk"), _) => bulk(&held),
            // The search field's clear button: the one button here that is not the kit's. It empties the field and
            // takes itself away, before or after this runs.
            _ if !button.has_attribute("data-slot") => {
                let held = held.clone();
                set_timeout(move || load(&held, None), Duration::ZERO);
            }
            _ => {}
        }
    });
    let held = door.clone();
    listen(&page, "change", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if target.tag_name() == "SELECT" {
            load(&held, None);
        } else if target.has_attribute("data-all") {
            let on = target.unchecked_ref::<HtmlInputElement>().checked();
            select_all(&held, on);
        } else {
            count(&held);
        }
    });
    let held = door.clone();
    let waiting = Rc::new(Cell::new(0u32));
    listen(&page, "input", false, move |event| {
        let typed = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok());
        if typed.is_none_or(|input| input.type_() != "search") {
            return;
        }
        waiting.set(waiting.get() + 1);
        let (mine, latest, held) = (waiting.get(), waiting.clone(), held.clone());
        set_timeout(
            move || {
                if latest.get() == mine {
                    load(&held, None);
                }
            },
            Duration::from_millis(300),
        );
    });
    let held = door;
    listen(&page, "submit", false, move |event| {
        event.prevent_default();
        load(&held, None);
    });
}

fn value(door: &Door, selector: &str) -> String {
    let Some(field) = find::<Element>(&door.page, selector) else { return String::new() };
    js_sys::Reflect::get(&field, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

/// The query as the address bar says it: only what differs from the start.
fn query(door: &Door) -> String {
    let mut out = Vec::new();
    if door.followers {
        out.push("tab=followers".to_owned());
    }
    for (name, selector, start) in [
        ("q", "input[type=search]", ""),
        ("filter", "select[name=filter]", "all"),
        ("sort", "select[name=sort]", "recent"),
    ] {
        let given = value(door, selector);
        if given.trim() != start {
            out.push([name, "=", &segment(given.trim())].concat());
        }
    }
    out.join("&")
}

/// The first page of the list again, or the page after `more`.
fn load(door: &Door, more: Option<Element>) {
    let cursor = more.as_ref().and_then(|m| m.get_attribute("data-more"));
    if let Some(button) = &more {
        set_attr(button, "disabled", Some(""));
    }
    let asked = query(door);
    let mut path = ["/api/rs/follows-rows?", &asked].concat();
    if let Some(cursor) = &cursor {
        path = [&path, "&cursor=", &segment(cursor)].concat();
    } else if let Ok(history) = window().history() {
        let url = if asked.is_empty() { "/follows".to_owned() } else { ["/follows?", &asked].concat() };
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&super::localized(&url)));
    }
    door.asked.set(door.asked.get() + 1);
    let (mine, door) = (door.asked.get(), door.clone());
    spawn_local(async move {
        let t = use_t("follows");
        let answer = api::part(&path).await;
        if door.asked.get() != mine {
            return;
        }
        let holder = document().create_element("template").ok();
        let (Ok(html), Some(holder)) = (answer, holder) else {
            if let Some(button) = more {
                let _ = button.remove_attribute("disabled");
            }
            let words = if cursor.is_some() {
                t.s("load-more-failed", "Couldn't load more.")
            } else {
                t.s("load-failed", "Couldn't load this list")
            };
            toast::error(words);
            return;
        };
        let holder: web_sys::HtmlTemplateElement = holder.unchecked_into();
        holder.set_inner_html(&html);
        let content = holder.content();
        let rows = content.query_selector("[data-rows]").ok().flatten().map(|r| r.inner_html()).unwrap_or_default();
        let next = content.query_selector("[data-next]").ok().flatten().and_then(|n| n.get_attribute("data-next"));
        let Some(list) = find::<Element>(&door.page, ".door-list") else { return };
        if cursor.is_some() {
            let _ = list.insert_adjacent_html("beforeend", &rows);
        } else {
            list.set_inner_html(&rows);
        }
        super::ago::attach();
        // A list asked for from the top may need a "Load more" the page was drawn without.
        match (find::<Element>(&door.page, "[data-more]"), next) {
            (Some(button), Some(next)) => {
                set_attr(&button, "data-more", Some(&next));
                let _ = button.remove_attribute("disabled");
                let _ = button.remove_attribute("hidden");
            }
            (Some(button), None) => set_attr(&button, "hidden", Some("")),
            (None, Some(next)) => {
                let html = [
                    r#"<button type="button" data-slot="button" data-variant="default" class=""#,
                    crate::ui::button::DEFAULT,
                    r#"" data-more=""#,
                    &super::dom::esc(&next),
                    "\">",
                    t.s("load-more", "Load more"),
                    "</button>",
                ]
                .concat();
                if let Some(bar) = find::<Element>(&door.page, ".door-bar") {
                    let _ = bar.insert_adjacent_html("beforebegin", &html);
                }
            }
            (None, None) => {}
        }
        count(&door);
    });
}

fn rows(door: &Door) -> Vec<Element> {
    all(&door.page, ".door-row")
}

fn chosen(door: &Door) -> Vec<Element> {
    rows(door).into_iter().filter(|row| find::<HtmlInputElement>(row, "input").is_some_and(|i| i.checked())).collect()
}

fn select_all(door: &Door, on: bool) {
    for row in rows(door) {
        if let Some(input) = find::<HtmlInputElement>(&row, "input") {
            input.set_checked(on);
        }
    }
    count(door);
}

fn show(door: &Door, selector: &str, on: bool) {
    if let Some(found) = find::<Element>(&door.page, selector) {
        set_attr(&found, "hidden", (!on).then_some(""));
    }
}

/// The bar, the "select all" box and the empty note, after the rows or their boxes changed.
fn count(door: &Door) {
    let (all_rows, picked) = (rows(door).len(), chosen(door).len());
    show(door, ".door-bar", picked > 0);
    show(door, ".door-all", all_rows > 0);
    show(door, "[data-empty]", all_rows == 0);
    if let Some(input) = find::<HtmlInputElement>(&door.page, "[data-all]") {
        input.set_checked(picked > 0 && picked == all_rows);
    }
    if let Some(said) = find::<Element>(&door.page, ".door-bar [data-count]") {
        let words = use_t("c-ui").count("selection-count", "{{count}} selected", "{{count}} selected", picked);
        said.set_text_content(Some(&words));
    }
}

fn add(door: &Door, side: &str, by: i64) {
    if let Some(figure) = find::<Element>(&door.page, &["[data-side=", side, "] b"].concat()) {
        let had: i64 = figure.text_content().and_then(|t| t.parse().ok()).unwrap_or(0);
        figure.set_text_content(Some(&(had + by).max(0).to_string()));
    }
}

fn who(row: &Element) -> (String, String) {
    let read = |name: &str| row.get_attribute(name).unwrap_or_default();
    (read("data-id"), read("data-name"))
}

/// Focus must not be lost with the row it was in.
fn take(door: &Door, row: &Element) {
    let next = row.next_element_sibling().or_else(|| row.previous_element_sibling());
    row.remove();
    if let Some(link) = next.and_then(|row| find::<HtmlElement>(&row, "a")) {
        let _ = link.focus();
    }
    count(door);
}

fn unfollow(door: &Door, row: Element, button: Element) {
    set_attr(&button, "disabled", Some(""));
    let (id, name) = who(&row);
    let door = door.clone();
    spawn_local(async move {
        let t = use_t("follows");
        let body = json!({ "followingIds": [id] });
        if api::send::<Bulk>("POST", "/api/follows/bulk-unfollow", &body).await.is_err() {
            let _ = button.remove_attribute("disabled");
            toast::error(t.s("unfollow-failed", "Couldn't unfollow. Try again."));
            return;
        }
        take(&door, &row);
        add(&door, "following", -1);
        let words = t.with("unfollowed", "Unfollowed {{name}}", &[("name", &name)]).into_owned();
        let undo = door.clone();
        Toast::new(Kind::Info, words)
            .duration(8000.0)
            .action(t.s("undo", "Undo"), move || {
                let (door, id, name) = (undo.clone(), id.clone(), name.clone());
                spawn_local(async move {
                    let t = use_t("follows");
                    let body = json!({ "followingId": id });
                    match api::send::<serde::de::IgnoredAny>("POST", "/api/follows/undo", &body).await {
                        Ok(_) => {
                            toast::success(t.with("undo-done", "Following {{name}} again", &[("name", &name)]));
                            add(&door, "following", 1);
                            load(&door, None);
                        }
                        Err(_) => {
                            toast::error(t.s("undo-failed", "Couldn't undo. Follow them again from their profile."));
                        }
                    }
                });
            })
            .show();
    });
}

fn follow_back(door: &Door, row: Element, button: Element) {
    set_attr(&button, "disabled", Some(""));
    let (id, _) = who(&row);
    let door = door.clone();
    spawn_local(async move {
        let t = use_t("follows");
        let path = ["/api/profile/", &id, "/follow"].concat();
        if api::act::<serde::de::IgnoredAny>("POST", &path).await.is_err() {
            let _ = button.remove_attribute("disabled");
            toast::error(t.s("follow-failed", "Couldn't follow. Try again."));
            return;
        }
        if let Some(meta) = find::<Element>(&row, ".door-meta") {
            let words = super::dom::esc(t.s("you-follow", "You follow"));
            let _ = meta.insert_adjacent_html("beforeend", &["<span>", &words, "</span>"].concat());
        }
        button.remove();
        add(&door, "following", 1);
    });
}

fn remove(door: &Door, row: Element) {
    let (id, name) = who(&row);
    let door = door.clone();
    spawn_local(async move {
        let t = use_t("follows");
        let agreed = dialogs::confirm(Confirm {
            title: t.with("remove-one-title", "Remove {{name}} as a follower?", &[("name", &name)]).into_owned(),
            description: Some(
                t.s("remove-description", "They stop following you and are not told. They can follow you again.")
                    .into(),
            ),
            confirm_label: Some(t.s("remove-follower", "Remove follower").into()),
            danger: true,
            ..Confirm::default()
        })
        .await;
        if !agreed {
            return;
        }
        match api::send::<Bulk>("POST", "/api/follows/remove", &json!({ "followerIds": [id] })).await {
            Ok(result) => {
                add(&door, "followers", -(result.done as i64));
                take(&door, &row);
            }
            Err(_) => {
                toast::error(t.s("remove-failed", "Couldn't remove the follower. Try again."));
            }
        }
    });
}

fn bulk(door: &Door) {
    let ids: Vec<String> = chosen(door).iter().map(|row| who(row).0).collect();
    if ids.is_empty() {
        return;
    }
    let door = door.clone();
    spawn_local(async move {
        let t = use_t("follows");
        let many = ids.len();
        let followers = door.followers;
        let question = if followers {
            Confirm {
                title: t
                    .count("bulk-remove-title", "Remove {{count}} follower?", "Remove {{count}} followers?", many)
                    .into_owned(),
                description: Some(
                    t.s("remove-description", "They stop following you and are not told. They can follow you again.")
                        .into(),
                ),
                confirm_label: Some(t.s("remove-follower", "Remove follower").into()),
                ..Confirm::default()
            }
        } else {
            Confirm {
                title: t
                    .count("bulk-unfollow-title", "Unfollow {{count}} account?", "Unfollow {{count}} accounts?", many)
                    .into_owned(),
                description: Some(
                    t.s(
                        "bulk-unfollow-description",
                        "Their posts leave your Following feed. You can follow them again at any time.",
                    )
                    .into(),
                ),
                confirm_label: Some(t.s("unfollow", "Unfollow").into()),
                ..Confirm::default()
            }
        };
        if !dialogs::confirm(Confirm { danger: true, ..question }).await {
            return;
        }
        let (path, key) = if followers {
            ("/api/follows/remove", "followerIds")
        } else {
            ("/api/follows/bulk-unfollow", "followingIds")
        };
        let mut body = serde_json::Map::new();
        body.insert(key.to_owned(), json!(ids));
        match api::send::<Bulk>("POST", path, &body).await {
            Ok(result) => {
                let done = result.done as usize;
                let words = if followers {
                    t.count("bulk-removed", "Removed {{count}} follower", "Removed {{count}} followers", done)
                } else {
                    t.count("bulk-unfollowed", "Unfollowed {{count}} account", "Unfollowed {{count}} accounts", done)
                };
                toast::success(words);
                add(&door, if followers { "followers" } else { "following" }, -(done as i64));
                load(&door, None);
            }
            Err(_) => {
                toast::error(t.s("bulk-failed", "Couldn't finish. Nothing more was changed; try again."));
            }
        }
    });
}
