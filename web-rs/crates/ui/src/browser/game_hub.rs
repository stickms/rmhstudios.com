//! The Community Hub and a discussion of it (`pages/game_hub.rs`): posting, replying, muting, reporting, deleting and
//! moderating. A change is followed by the server's drawing of the page, put in place of this one.

use std::cell::RefCell;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlInputElement, HtmlTextAreaElement};

use super::compose::field;
use super::dom::{Listener, all, find, focus, served, set_attr};
use super::lazy::{self, PostAsk};
use super::{api, listen, stay};
use crate::islands::toast;

thread_local! {
    /// What the discussion fields hear, kept while they stand.
    static FIELDS: RefCell<Vec<Listener>> = RefCell::default();
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-hubt]") else { return };
    wire(&root);
    let at = root.clone();
    listen(&root, "click", false, move |event| click(&at, &event));
    let at = root.clone();
    listen(&root, "input", false, move |_| check(&at));
    let at = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        submit(&at, &event);
    });
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn target(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok()?
}

/// `@` in the discussion fields.
fn wire(root: &Element) {
    let listeners = all::<HtmlTextAreaElement>(root, "textarea[name=body]")
        .into_iter()
        .flat_map(|area| {
            let (at, typed) = (root.clone(), area.clone());
            field::attach_at(
                &area,
                Box::new(move |value| {
                    if typed.value() != value {
                        typed.set_value(&value);
                    }
                    check(&at);
                }),
            )
        })
        .collect();
    FIELDS.set(listeners);
}

/// A reply with nothing in it cannot be sent.
fn check(root: &Element) {
    let Some(form) = find::<Element>(root, "[data-form=reply]") else { return };
    let empty = find::<HtmlTextAreaElement>(&form, "textarea").is_none_or(|a| a.value().trim().is_empty());
    if let Some(send) = find::<Element>(&form, "[type=submit]") {
        set_attr(&send, "disabled", (empty || form.has_attribute("data-busy")).then_some(""));
    }
}

/// The words the page holds for a refusal's code; the empty code is everything else.
fn refused(root: &Element, code: &str) {
    let words = all::<Element>(root, "[data-refusals] li");
    let of = |code: &str| words.iter().find(|li| attr(li, "data-code") == code);
    toast::error(of(code).or_else(|| of("")).and_then(|li| li.text_content()).unwrap_or_default());
}

/// Sends one change. The answer's body, or None with the refusal said.
async fn post(root: &Element, path: &str, body: Value) -> Option<Value> {
    let headers = [("content-type", "application/json")];
    let answer = api::raw("POST", path, Some(body.to_string().into()), &headers, Some(15_000)).await;
    match answer {
        Ok(answer) if answer.ok() => Some(answer.body),
        answer => {
            let code = answer.ok().and_then(|a| a.body["error"].as_str().map(str::to_owned)).unwrap_or_default();
            refused(root, &code);
            None
        }
    }
}

async fn redraw(root: &Element) {
    let location = window().location();
    let path = location.pathname().unwrap_or_default() + &location.search().unwrap_or_default();
    let fresh = served(&path).await.and_then(|page| page.query_selector("[data-hubt]").ok().flatten());
    match fresh {
        Some(fresh) => {
            FIELDS.take();
            root.set_inner_html(&fresh.inner_html());
            super::ago::tell();
            wire(root);
        }
        None => {
            let _ = location.reload();
        }
    }
}

fn submit(root: &Element, event: &Event) {
    let Some(form) = target(event, "form[data-form]") else { return };
    if form.has_attribute("data-busy") {
        return;
    }
    let body = find::<HtmlTextAreaElement>(&form, "textarea").map(|a| a.value()).unwrap_or_default();
    let thread = attr(&form, "data-form") == "thread";
    let game = attr(root, "data-game");
    let (path, sent) = if thread {
        let title = find::<HtmlInputElement>(&form, "input[name=title]").map(|i| i.value()).unwrap_or_default();
        ("/api/games/hub/thread", json!({ "gameId": game, "title": title, "body": body }))
    } else {
        ("/api/games/hub/post", json!({ "threadId": attr(root, "data-thread"), "body": body }))
    };
    let send = find::<Element>(&form, "[type=submit]");
    set_attr(&form, "data-busy", Some(""));
    if let Some(send) = &send {
        set_attr(send, "disabled", Some(""));
    }
    let root = root.clone();
    spawn_local(async move {
        match post(&root, path, sent).await {
            Some(made) if thread => {
                let id = made["id"].as_str().unwrap_or_default();
                stay::go(&["/games/hub/", &game, "/t/", id].concat());
            }
            Some(_) => redraw(&root).await,
            None => {
                set_attr(&form, "data-busy", None);
                if let Some(send) = &send {
                    set_attr(send, "disabled", None);
                }
            }
        }
    });
}

/// The new discussion's form, opened or put away.
fn writing(root: &Element, on: bool) {
    for (selector, shown) in [("[data-new]", !on), ("[data-form=thread]", on)] {
        if let Some(element) = find::<Element>(root, selector) {
            set_attr(&element, "hidden", (!shown).then_some(""));
        }
    }
}

fn click(root: &Element, event: &Event) {
    let Some(button) = target(event, "button[data-g]") else { return };
    if button.has_attribute("disabled") {
        return;
    }
    match attr(&button, "data-g").as_str() {
        "new" => {
            writing(root, true);
            if let Some(title) = find::<Element>(root, "input[name=title]") {
                focus(&title);
            }
        }
        "cancel" => writing(root, false),
        "emote" => {
            let area = button.closest("form").ok().flatten().and_then(|f| find::<HtmlTextAreaElement>(&f, "textarea"));
            if let Some(area) = area {
                let (value, token) = (area.value(), attr(&button, "data-token"));
                area.set_value(&if value.is_empty() { token } else { [value.as_str(), " ", &token].concat() });
                check(root);
            }
        }
        "report" => {
            let kind = match attr(&button, "data-kind").as_str() {
                "game-guide" => "game-guide",
                "game-review" => "game-review",
                "game-thread" => "game-thread",
                _ => "game-thread-post",
            };
            let id = attr(&button, "data-id");
            spawn_local(async move {
                let _ = lazy::post_ask(PostAsk::Report(kind, id)).await;
            });
        }
        "mute" => mute(button),
        "delete" => {
            set_attr(&button, "disabled", Some(""));
            let (root, kind) = (root.clone(), attr(&button, "data-kind"));
            spawn_local(async move {
                let sent = json!({ "kind": kind, "id": attr(&button, "data-id") });
                if post(&root, "/api/games/hub/delete", sent).await.is_none() {
                    set_attr(&button, "disabled", None);
                    return;
                }
                toast::success(attr(&button, "data-done"));
                if kind == "thread" {
                    stay::go(&["/games/hub/", &attr(&root, "data-game")].concat());
                } else {
                    redraw(&root).await;
                }
            });
        }
        "moderate" => {
            set_attr(&button, "disabled", Some(""));
            let root = root.clone();
            spawn_local(async move {
                let sent = json!({ "threadId": attr(&root, "data-thread"), "action": attr(&button, "data-action") });
                match post(&root, "/api/games/hub/moderate", sent).await {
                    Some(_) => redraw(&root).await,
                    None => set_attr(&button, "disabled", None),
                }
            });
        }
        _ => {}
    }
}

fn mute(button: Element) {
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        let muted = attr(&button, "data-muted") == "true";
        // `DM_MUTE_FOREVER`.
        let until = (!muted).then_some("9999-12-31T00:00:00.000Z");
        let scope = ["game-thread:", &attr(&button, "data-id")].concat();
        let body = json!({ "scopeKey": scope, "muteUntil": until });
        match api::send::<Value>("PUT", "/api/preferences/conversation", &body).await {
            Ok(_) => {
                set_attr(&button, "data-muted", Some(if muted { "false" } else { "true" }));
                for side in all::<Element>(&button, "[data-when]") {
                    set_attr(&side, "hidden", ((attr(&side, "data-when") == "on") == muted).then_some(""));
                }
            }
            Err(_) => {
                toast::error(attr(&button, "data-failed"));
            }
        }
        set_attr(&button, "disabled", None);
    });
}
