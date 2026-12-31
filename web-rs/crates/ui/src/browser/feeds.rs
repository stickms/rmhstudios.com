//! /feeds, /feeds/$id and /lists/$id: making and changing them, subscribing, pinning, the kept searches and alerts.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlElement, HtmlInputElement, HtmlTemplateElement, KeyboardEvent};

use super::dom::{all, esc, find, set_attr};
use super::{api, lazy, listen};
use crate::address::segment;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Look};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

#[derive(Deserialize)]
struct MadeFeed {
    feed: Id,
}

#[derive(Deserialize)]
struct MadeList {
    list: Id,
}

#[derive(Deserialize)]
struct Id {
    id: String,
}

#[derive(Deserialize)]
struct Added {
    alert: Alert,
}

#[derive(Deserialize)]
struct Alert {
    id: String,
    query: String,
}

pub fn attach() {
    let Ok(Some(page)) = document().query_selector("[data-feeds]") else { return };
    let held = page.clone();
    listen(&page, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        if let Some(op) = button.get_attribute("data-op") {
            return copy(op);
        }
        if button.has_attribute("data-more") {
            return more(&held, button);
        }
        let row = button.closest("li[data-id]").ok().flatten();
        let feed = held.get_attribute("data-feed").unwrap_or_default();
        let list = held.get_attribute("data-list").unwrap_or_default();
        match (button.get_attribute("data-act").as_deref(), row) {
            (Some("new-feed"), _) => reveal(&held, "[data-feed-form]", true),
            (Some("new-list"), _) => reveal(&held, "[data-list-new]", true),
            (Some("edit"), _) => reveal(&held, "[data-feed-form]", true),
            (Some("cancel"), _) => reveal(&held, "[data-feed-form]", false),
            (Some("subscribe"), _) => subscribe(button, feed, "POST"),
            (Some("unsubscribe"), _) => subscribe(button, feed, "DELETE"),
            (Some("delete-feed"), _) => delete_feed(button, feed),
            (Some("delete-list"), _) => delete_list(button, list),
            (Some("pin"), _) => pin(button, list),
            (Some("members"), _) => members(&held),
            (Some("operators"), _) => {
                let open = button.get_attribute("aria-expanded").as_deref() != Some("true");
                set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
                if let Some(ops) = find::<Element>(&held, "[data-operators]") {
                    set_attr(&ops, "hidden", (!open).then_some(""));
                }
            }
            (Some("alert-toggle"), Some(row)) => toggle_alert(button, row),
            (Some("remove-search"), Some(row)) => remove(&held, row, "/api/search/saved/", None),
            (Some("remove-alert"), Some(row)) => {
                let words = use_t("f-discovery").s("alerts-remove-failed", "Could not remove that alert");
                remove(&held, row, "/api/discovery/alerts?id=", Some(words));
            }
            _ => {}
        }
    });
    if let Some(form) = find::<Element>(&page, "[data-feed-form]") {
        feed_form(&page, form);
    }
    if let Some(form) = find::<Element>(&page, "[data-list-new]") {
        list_form(&page, form);
    }
    if let Some(form) = find::<Element>(&page, "[data-alert-new]") {
        alert_form(&page, form);
    }
}

fn busy(button: &Element, yes: bool) {
    button.unchecked_ref::<HtmlButtonElement>().set_disabled(yes);
}

fn reveal(page: &Element, selector: &str, on: bool) {
    let Some(form) = find::<Element>(page, selector) else { return };
    set_attr(&form, "hidden", (!on).then_some(""));
    let opener = find::<HtmlElement>(page, "[data-act=new-feed], [data-act=new-list], [data-act=edit]");
    if on {
        if let Some(input) = find::<HtmlInputElement>(&form, "input") {
            let _ = input.focus();
        }
    } else if let Some(opener) = opener {
        let _ = opener.focus();
    }
}

fn copy(op: String) {
    let promise = window().navigator().clipboard().write_text(&op);
    spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() {
            toast::success(use_t("search").s("operator-copied", "Copied {{operator}}").replace("{{operator}}", &op));
        }
    });
}

fn typed(form: &Element, name: &str) -> String {
    find::<HtmlInputElement>(form, &["input[name=", name, "]"].concat()).map(|i| i.value()).unwrap_or_default()
}

fn parted(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// The body the API takes, when the form is enough of a feed.
fn body(form: &Element) -> Option<Value> {
    let name = typed(form, "name").trim().to_owned();
    let (tags, people, keywords) =
        (parted(&typed(form, "tags")), parted(&typed(form, "people")), parted(&typed(form, "keywords")));
    if name.chars().count() < 2 || (tags.is_empty() && people.is_empty() && keywords.is_empty()) {
        return None;
    }
    let description = typed(form, "description").trim().to_owned();
    let public = find::<HtmlInputElement>(form, "input[name=public]").is_some_and(|i| i.checked());
    let mut body = json!({ "name": name, "tags": tags, "people": people, "keywords": keywords, "isPublic": public });
    if !description.is_empty() {
        body["description"] = description.into();
    }
    Some(body)
}

fn feed_form(page: &Element, form: Element) {
    let Some(submit) = find::<Element>(&form, "button[type=submit]") else { return };
    busy(&submit, body(&form).is_none());
    let (held, send) = (form.clone(), submit.clone());
    listen(&form, "input", false, move |_| busy(&send, body(&held).is_none()));
    let id = form.get_attribute("data-feed-form").unwrap_or_default();
    let (page, held) = (page.clone(), form.clone());
    let kept = form.clone();
    listen(&form, "keydown", false, move |event| {
        // The blank recipe that is the page stays.
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" && !kept.class_list().contains("recipe-form") {
            reveal(&page, "[data-feed-form]", false);
        }
    });
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let Some(body) = body(&held) else { return };
        let (submit, id) = (submit.clone(), id.clone());
        busy(&submit, true);
        spawn_local(async move {
            let t = use_t("f-discovery");
            let answer = if id.is_empty() {
                api::send::<MadeFeed>("POST", "/api/feeds", &body).await.map(|made| {
                    super::stay::go(&super::localized(&["/feeds/", &segment(&made.feed.id)].concat()));
                })
            } else {
                let path = ["/api/feeds/", &segment(&id)].concat();
                api::send::<serde::de::IgnoredAny>("PATCH", &path, &body).await.map(|_| {
                    let _ = window().location().reload();
                })
            };
            if let Err(error) = answer {
                busy(&submit, false);
                let words = if id.is_empty() {
                    t.s("feeds-create-failed", "Could not create the feed")
                } else {
                    t.s("feed-action-failed", "That did not work")
                };
                toast::error(error.message.unwrap_or_else(|| words.to_owned()));
            }
        });
    });
}

fn list_form(page: &Element, form: Element) {
    let Some(input) = find::<HtmlInputElement>(&form, "input") else { return };
    let page = page.clone();
    listen(&form, "keydown", false, move |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
            reveal(&page, "[data-list-new]", false);
        }
    });
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let name = input.value().trim().to_owned();
        if name.is_empty() {
            return;
        }
        spawn_local(async move {
            let t = use_t("c-lists");
            match api::send::<MadeList>("POST", "/api/lists", &json!({ "name": name })).await {
                Ok(made) => {
                    toast::success(t.s("created", "List created"));
                    super::stay::go(&super::localized(&["/lists/", &segment(&made.list.id)].concat()));
                }
                Err(_) => {
                    toast::error(t.s("error", "Couldn't create the list"));
                }
            }
        });
    });
}

fn alert_form(page: &Element, form: Element) {
    let input = find::<HtmlInputElement>(&form, "input");
    let submit = find::<Element>(&form, "button[type=submit]");
    let (Some(input), Some(submit)) = (input, submit) else { return };
    let (held, send, whole) = (input.clone(), submit.clone(), form.clone());
    let off = move || {
        busy(
            &send,
            held.value().trim().chars().count() < 2 || whole.get_attribute("data-full").as_deref() == Some("true"),
        )
    };
    let typing = off.clone();
    listen(&form, "input", false, move |_| typing());
    let (page, whole) = (page.clone(), form.clone());
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        let query = input.value().trim().to_owned();
        if query.chars().count() < 2 {
            return;
        }
        let (page, input, submit, whole) = (page.clone(), input.clone(), submit.clone(), whole.clone());
        busy(&submit, true);
        spawn_local(async move {
            let t = use_t("f-discovery");
            match api::send::<Added>("POST", "/api/discovery/alerts", &json!({ "query": query })).await {
                Ok(Added { alert }) => {
                    input.set_value("");
                    let Some(list) = find::<Element>(&page, "[data-alerts]") else { return };
                    let remove = list.get_attribute("data-remove").unwrap_or_default();
                    for had in all::<Element>(&list, "li") {
                        if had.get_attribute("data-id").as_deref() == Some(&alert.id) {
                            had.remove();
                        }
                    }
                    let html = [
                        r#"<li data-id=""#,
                        &esc(&alert.id),
                        r#""><span dir="auto">"#,
                        &esc(&alert.query),
                        r#"</span><button type="button" data-slot="button" data-variant="ghost" class=""#,
                        crate::ui::button::GHOST_ICON_SM,
                        r#"" data-act="remove-alert" aria-label=""#,
                        &esc(&remove),
                        "\">",
                        &crate::icons::markup(crate::icons::Icon::X, ""),
                        "</button></li>",
                    ]
                    .concat();
                    let _ = list.insert_adjacent_html("beforeend", &html);
                    let full = list.child_element_count() >= 10;
                    set_attr(&whole, "data-full", Some(if full { "true" } else { "false" }));
                }
                Err(error) => {
                    busy(&submit, false);
                    let words = t.s("alerts-add-failed", "Could not add that alert");
                    toast::error(error.message.unwrap_or_else(|| words.to_owned()));
                }
            }
        });
    });
}

fn subscribe(button: Element, feed: String, method: &'static str) {
    busy(&button, true);
    spawn_local(async move {
        let path = ["/api/feeds/", &segment(&feed), "/subscribe"].concat();
        match api::act::<serde::de::IgnoredAny>(method, &path).await {
            Ok(_) => {
                let _ = window().location().reload();
            }
            Err(error) => {
                busy(&button, false);
                let words = use_t("f-discovery").s("feed-action-failed", "That did not work");
                toast::error(error.message.unwrap_or_else(|| words.to_owned()));
            }
        }
    });
}

fn delete_feed(button: Element, feed: String) {
    spawn_local(async move {
        let t = use_t("f-discovery");
        let question = Confirm {
            title: t.s("feed-delete-confirm", "Delete this feed?").to_owned(),
            danger: true,
            ..Confirm::default()
        };
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        busy(&button, true);
        match api::act::<serde::de::IgnoredAny>("DELETE", &["/api/feeds/", &segment(&feed)].concat()).await {
            Ok(_) => super::stay::go(&super::localized("/feeds")),
            Err(error) => {
                busy(&button, false);
                let words = t.s("feed-action-failed", "That did not work");
                toast::error(error.message.unwrap_or_else(|| words.to_owned()));
            }
        }
    });
}

fn delete_list(button: Element, list: String) {
    spawn_local(async move {
        let t = use_t("c-lists");
        let question = Confirm {
            title: t.s("delete-title", "Delete this list?").to_owned(),
            description: Some(t.s("delete-desc", "This cannot be undone.").into()),
            danger: true,
            ..Confirm::default()
        };
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        busy(&button, true);
        if api::act::<serde::de::IgnoredAny>("DELETE", &["/api/lists/", &segment(&list)].concat()).await.is_ok() {
            toast::success(t.s("deleted", "List deleted"));
            super::stay::go(&super::localized("/feeds?tab=lists"));
        } else {
            busy(&button, false);
        }
    });
}

/// Pins or unpins at once, and goes back if it is refused.
fn pin(button: Element, list: String) {
    let next = button.get_attribute("aria-pressed").as_deref() != Some("true");
    let say = |button: &Element, on: bool| {
        set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
        let t = use_t("c-lists");
        if let Some(words) = find::<Element>(button, "[data-pin-words]") {
            words.set_text_content(Some(if on { t.s("pinned", "Pinned") } else { t.s("pin", "Pin") }));
        }
    };
    say(&button, next);
    spawn_local(async move {
        let path = ["/api/lists/", &segment(&list)].concat();
        if api::send::<serde::de::IgnoredAny>("PATCH", &path, &json!({ "pinned": next })).await.is_err() {
            say(&button, !next);
        }
    });
}

fn members(page: &Element) {
    let Some(held) = find::<HtmlTemplateElement>(page, "template[data-members]") else { return };
    let title = held.get_attribute("data-title").unwrap_or_default();
    let holder = document().create_element("div").ok();
    let Some(holder) = holder else { return };
    let Ok(copy) = held.content().clone_node_with_deep(true) else { return };
    let _ = holder.append_child(&copy);
    let html = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 class="text-lg font-semibold" data-dialog-title>"#,
        &esc(&title),
        r#"</h2></div><div class="max-h-[60vh] overflow-y-auto">"#,
        &holder.inner_html(),
        "</div>",
    ]
    .concat();
    spawn_local(async move {
        let _ = lazy::dialog(Look::new(dialog::LG), html, Box::new(|| {})).await;
    });
}

fn toggle_alert(button: Element, row: Element) {
    let next = button.get_attribute("aria-pressed").as_deref() != Some("true");
    let id = row.get_attribute("data-id").unwrap_or_default();
    let say = |button: &Element, on: bool| {
        let t = use_t("search");
        let words = if on { t.s("alerts-on", "Alerts on") } else { t.s("alerts-off", "Alerts off") };
        set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
        set_attr(button, "aria-label", Some(words));
        set_attr(button, "title", Some(words));
        let glyph = if on { crate::icons::Icon::Bell } else { crate::icons::Icon::BellOff };
        button.set_inner_html(&crate::icons::markup(glyph, ""));
    };
    say(&button, next);
    spawn_local(async move {
        let path = ["/api/search/saved/", &segment(&id)].concat();
        if api::send::<serde::de::IgnoredAny>("PATCH", &path, &json!({ "alerts": next })).await.is_err() {
            say(&button, !next);
        }
    });
}

fn remove(page: &Element, row: Element, base: &'static str, failed: Option<&'static str>) {
    let id = row.get_attribute("data-id").unwrap_or_default();
    let (list, after) = (row.parent_element(), row.next_element_sibling());
    row.remove();
    if let Some(list) = &list {
        if let Some(next) = after.as_ref().or(list.last_element_child().as_ref())
            && let Some(focus) = find::<HtmlElement>(next, "a, button")
        {
            let _ = focus.focus();
        }
        if let Some(none) = find::<Element>(page, "[data-none]") {
            set_attr(&none, "hidden", (list.child_element_count() > 0).then_some(""));
        }
    }
    if let Some(form) = find::<Element>(page, "[data-alert-new]") {
        set_attr(&form, "data-full", Some("false"));
    }
    spawn_local(async move {
        let path = [base, &segment(&id)].concat();
        if api::act::<serde::de::IgnoredAny>("DELETE", &path).await.is_err()
            && let Some(words) = failed
        {
            if let Some(list) = list {
                let _ = list.insert_before(&row, after.as_ref().map(|a| a.unchecked_ref()));
            }
            toast::error(words);
        }
    });
}

/// The next page of posts.
fn more(page: &Element, button: Element) {
    let cursor = button.get_attribute("data-more").unwrap_or_default();
    let id = button.get_attribute("data-of").unwrap_or_default();
    let list_page = page.has_attribute("data-list");
    let part = if list_page { "/api/rs/list-more" } else { "/api/rs/feed-more" };
    let path = [part, "?id=", &segment(&id), "&cursor=", &segment(&cursor)].concat();
    let target = if list_page { ".lines" } else { ".posts" };
    let Some(list) = find::<Element>(page, target) else { return };
    busy(&button, true);
    spawn_local(async move {
        let answer = api::part(&path).await;
        let holder = document().create_element("template").ok();
        let (Ok(html), Some(holder)) = (answer, holder) else {
            busy(&button, false);
            let words = use_t("f-discovery").s("feed-load-failed", "Could not load the feed");
            toast::error(words);
            return;
        };
        let holder: HtmlTemplateElement = holder.unchecked_into();
        holder.set_inner_html(&html);
        let content = holder.content();
        let rows = content.query_selector("[data-rows]").ok().flatten().map(|r| r.inner_html()).unwrap_or_default();
        let next = content.query_selector("[data-next]").ok().flatten().and_then(|n| n.get_attribute("data-next"));
        let _ = list.insert_adjacent_html("beforeend", &rows);
        super::ago::attach();
        match next {
            Some(next) => {
                set_attr(&button, "data-more", Some(&next));
                busy(&button, false);
            }
            None => button.remove(),
        }
    });
}
