//! /series and /series/$id: starting one, following, and the author's tools.

use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlInputElement};

use super::dom::{esc, find, set_attr};
use super::{api, lazy, listen};
use crate::address::segment;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;
use crate::ui::button::{DEFAULT_SM, Size, Variant};

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-series-index], [data-series]") else { return };
    if let Some(form) = find::<Element>(&page, "[data-series-new]") {
        new_series(form);
    }
    let Some(id) = page.get_attribute("data-series") else { return };
    let author = page.get_attribute("data-author").unwrap_or_default();
    let held = page.clone();
    let series = id.clone();
    listen(&page, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button[data-act]") else { return };
        let post = button.closest("[data-post]").ok().flatten().and_then(|p| p.get_attribute("data-post"));
        let base = ["/api/series/", &segment(&series)].concat();
        let t = use_t("f-posts-plus");
        match (button.get_attribute("data-act").as_deref(), post) {
            (Some("follow"), _) => {
                let path = [&base, "/follow"].concat();
                call(button, "PUT", path, None, t.s("series-follow-failed", "Could not update your follow"));
            }
            (Some("unfollow"), _) => {
                let path = [&base, "/follow"].concat();
                call(button, "DELETE", path, None, t.s("series-follow-failed", "Could not update your follow"));
            }
            (Some(direction @ ("up" | "down")), Some(post)) => {
                let path = [&base, "/posts/", &segment(&post)].concat();
                let body = json!({ "direction": direction });
                call(button, "PATCH", path, Some(body), t.s("series-move-failed", "Could not reorder the series"));
            }
            (Some("take"), Some(post)) => {
                let path = [&base, "/posts/", &segment(&post)].concat();
                call(button, "DELETE", path, None, t.s("series-remove-failed", "Could not remove the post"));
            }
            (Some("rename"), _) => renaming(&held, true),
            (Some("cancel"), _) => renaming(&held, false),
            (Some("delete"), _) => delete(button, base),
            (Some("add"), _) => add(series.clone(), author.clone()),
            _ => {}
        }
    });
    let held = page.clone();
    listen(&page, "submit", false, move |event| {
        event.prevent_default();
        let Some(title) = find::<HtmlInputElement>(&held, "[data-series-rename] input") else { return };
        let title = title.value().trim().to_owned();
        let Some(button) = find::<Element>(&held, "[data-series-rename] button[type=submit]") else { return };
        if title.chars().count() < 2 {
            return;
        }
        let words = use_t("f-posts-plus").s("series-rename-failed", "Could not rename the series");
        call(button, "PATCH", ["/api/series/", &segment(&id)].concat(), Some(json!({ "title": title })), words);
    });
}

fn busy(button: &Element, yes: bool) {
    button.unchecked_ref::<HtmlButtonElement>().set_disabled(yes);
}

/// Sends a change, then draws the page again. A refusal says why, or `failed`.
fn call(button: Element, method: &'static str, path: String, body: Option<Value>, failed: &'static str) {
    busy(&button, true);
    spawn_local(async move {
        let answer = match &body {
            Some(body) => api::send::<serde::de::IgnoredAny>(method, &path, body).await,
            None => api::act::<serde::de::IgnoredAny>(method, &path).await,
        };
        match answer {
            Ok(_) => {
                let _ = window().location().reload();
            }
            Err(error) => {
                busy(&button, false);
                toast::error(error.message.unwrap_or_else(|| failed.to_owned()));
            }
        }
    });
}

fn renaming(page: &Element, on: bool) {
    let Some(form) = find::<Element>(page, "[data-series-rename]") else { return };
    set_attr(&form, "hidden", (!on).then_some(""));
    if let Some(acts) = find::<Element>(page, ".series-acts") {
        set_attr(&acts, "hidden", on.then_some(""));
    }
    if on && let Some(input) = find::<HtmlInputElement>(&form, "input") {
        let _ = input.focus();
    }
}

fn delete(button: Element, path: String) {
    spawn_local(async move {
        let t = use_t("f-posts-plus");
        let question = Confirm {
            title: t.s("series-delete-title", "Delete this series?").to_owned(),
            description: Some(
                t.s("series-delete-desc", "The posts stay exactly where they are; only the grouping goes.").into(),
            ),
            confirm_label: Some(t.s("series-delete-confirm", "Delete series").into()),
            danger: true,
            ..Confirm::default()
        };
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        busy(&button, true);
        if api::act::<serde::de::IgnoredAny>("DELETE", &path).await.is_ok() {
            super::stay::go(&super::localized("/series"));
        } else {
            busy(&button, false);
            toast::error(t.s("series-delete-failed", "Could not delete the series"));
        }
    });
}

#[derive(Deserialize)]
struct Own {
    items: Vec<Candidate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    id: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    series_id: Option<String>,
    #[serde(default)]
    reposted_by: Option<Value>,
    #[serde(default)]
    locked: Option<bool>,
    #[serde(default)]
    pending: Option<bool>,
}

/// "Add a post": the author's own recent posts that are in no series yet.
fn add(series: String, author: String) {
    spawn_local(async move {
        let t = use_t("f-posts-plus");
        let head = [
            r#"<div class=""#,
            dialog::HEADER,
            r#""><h2 class="text-lg font-semibold" data-dialog-title>"#,
            &esc(t.s("series-add-title", "Add a post to this series")),
            r#"</h2><p class="text-sm text-site-text-muted" data-dialog-description>"#,
            &esc(t.s("series-add-hint", "Pick one of your recent public posts. It becomes the next part.")),
            r#"</p></div><div data-add-list class="min-h-0 max-h-[55dvh] overflow-y-auto"><div class="wait" style="height:8rem"></div></div>"#,
        ]
        .concat();
        let Ok(Some(open)) = lazy::dialog(Look::new(dialog::LG), head, Box::new(|| {})).await else { return };
        let path = ["/api/profile/", &segment(&author), "/rmharks?limit=30"].concat();
        let posts = api::get::<Own>(&path).await.map(|own| own.items).unwrap_or_default();
        let rows: String = posts
            .iter()
            .filter(|p| {
                p.series_id.is_none()
                    && p.reposted_by.is_none()
                    && p.locked != Some(true)
                    && p.pending != Some(true)
            })
            .map(|p| {
                let words = p.content.as_deref().filter(|c| !c.is_empty());
                let words = words.unwrap_or_else(|| t.s("series-add-media", "(media post)"));
                [
                    r#"<li class="flex items-center gap-3 py-2 border-b border-site-border"><span class="min-w-0 flex-1 line-clamp-2 text-sm" dir="auto">"#,
                    &esc(words),
                    r#"</span><button type="button" data-slot="button" data-variant=""#,
                    Variant::Default.name(),
                    r#"" data-size=""#,
                    Size::Sm.name(),
                    r#"" class=""#,
                    DEFAULT_SM,
                    r#"" data-id=""#,
                    &esc(&p.id),
                    "\">",
                    &esc(t.s("series-add", "Add")),
                    "</button></li>",
                ]
                .concat()
            })
            .collect();
        let Some(list) = find::<Element>(open.content(), "[data-add-list]") else { return };
        list.set_inner_html(&if rows.is_empty() {
            [
                r#"<p class="py-6 text-center text-sm text-site-text-muted">"#,
                &esc(t.s("series-add-none", "No other recent posts to add.")),
                "</p>",
            ]
            .concat()
        } else {
            ["<ul>", &rows, "</ul>"].concat()
        });
        let added = Rc::new(std::cell::Cell::new(false));
        let held = added.clone();
        open.on_closed(move || {
            if held.get() {
                let _ = window().location().reload();
            }
        });
        let heard: lazy::Heard = Box::new(move |_, event| {
            let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
            let Ok(Some(button)) = target.closest("button[data-id]") else { return };
            let post = button.get_attribute("data-id").unwrap_or_default();
            let path = ["/api/series/", &segment(&series), "/posts"].concat();
            let added = added.clone();
            busy(&button, true);
            spawn_local(async move {
                let t = use_t("f-posts-plus");
                match api::send::<serde::de::IgnoredAny>("POST", &path, &json!({ "postId": post })).await {
                    Ok(_) => {
                        added.set(true);
                        if let Ok(Some(row)) = button.closest("li") {
                            row.remove();
                        }
                    }
                    Err(error) => {
                        busy(&button, false);
                        let words = t.s("series-add-failed", "Could not add that post");
                        toast::error(error.message.unwrap_or_else(|| words.to_owned()));
                    }
                }
            });
        });
        let _ = lazy::dialog_on(open, "click", heard).await;
    });
}

fn new_series(form: Element) {
    let input = find::<HtmlInputElement>(&form, "input");
    let submit = find::<Element>(&form, "button[type=submit]");
    let (Some(input), Some(submit)) = (input, submit) else { return };
    let (held, send) = (input.clone(), submit.clone());
    listen(&form, "input", false, move |_| busy(&send, held.value().trim().chars().count() < 2));
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let title = input.value().trim().to_owned();
        if title.chars().count() < 2 {
            return;
        }
        let words = use_t("f-posts-plus").s("series-create-failed", "Could not create the series");
        call(submit.clone(), "POST", "/api/series".to_owned(), Some(json!({ "title": title })), words);
    });
}
