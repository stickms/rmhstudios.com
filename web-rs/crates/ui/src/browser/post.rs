//! What works on a post card the server drew (`ui/post/card.rs`): opening it, its covers and spoilers, like, repost and
//! share, and counting it as seen. Every listener is on the document, so posts added later are worked on too.
//!
//! The post's menu, edit history and picture viewer are dialogs and are not here yet.

use std::cell::RefCell;
use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, Event, HtmlTemplateElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
    KeyboardEvent,
};

use super::dom::{all, find, set_attr};
use super::{api, field, listen, member};
use crate::calc::count::count_of;

pub const CARD: &str = "article[data-feed-post]";
/// A press on one of these inside a card is that control's.
const CONTROL: &str = "a, button, [role='button']";

pub fn attach() {
    listen(&document(), "click", false, |event| act(&event, false));
    listen(&document(), "keydown", false, |event| {
        let Some(key) = event.dyn_ref::<KeyboardEvent>().map(KeyboardEvent::key) else { return };
        if key == "Enter" || key == " " {
            act(&event, true);
        }
    });
    // A picture of an emoji that did not load gives its character back.
    listen(&document(), "error", true, |event| {
        let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if img.class_list().contains("emoji")
            && let Some(glyph) = img.get_attribute("alt")
        {
            let _ = img.replace_with_with_str_1(&glyph);
        }
    });
    count_views();
}

fn go(to: &str) {
    let _ = window().location().assign(to);
}

fn act(event: &Event, key: bool) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let closest = |selector: &str| target.closest(selector).ok().flatten();
    if closest(CARD).is_none() {
        return;
    }
    if let Some(spoiler) = closest("[data-spoiler]") {
        event.prevent_default();
        reveal_spoiler(&spoiler);
    } else if let Some(button) = closest("[data-slot='cw-wrap'] button[aria-controls]") {
        // Enter and Space press a button themselves.
        if !key {
            cover(&button);
        }
    } else if let Some(button) = closest(".feed-media__reveal") {
        if !key && let Some(holder) = button.parent_element() {
            unpack(&holder);
        }
    } else if let Some(button) = closest("button[data-act]") {
        if !key {
            press(&button);
        }
    } else if closest(CONTROL).is_none()
        && let Some(holder) = closest("[data-open]")
        && let Some(to) = holder.get_attribute("data-open")
        && (key || !selecting())
    {
        event.prevent_default();
        go(&to);
    }
}

fn selecting() -> bool {
    window().get_selection().ok().flatten().is_some_and(|selection| !String::from(selection.to_string()).is_empty())
}

fn reveal_spoiler(spoiler: &Element) {
    let label = spoiler.get_attribute("data-spoiler");
    set_attr(spoiler, "aria-label", label.as_deref());
    set_attr(spoiler, "class", Some("rounded bg-site-surface px-0.5"));
    let _ = spoiler.remove_attribute("data-spoiler");
}

/// Puts what a `<template>` held in the place of everything else in `holder`.
fn unpack(holder: &Element) {
    let Some(template) = find::<HtmlTemplateElement>(holder, ":scope > template") else { return };
    let Ok(content) = template.content().clone_node_with_deep(true) else { return };
    holder.set_inner_html("");
    let _ = holder.append_child(&content);
}

/// Shows or covers again a warned post. Once shown it stays in the page, hidden.
fn cover(button: &Element) {
    let Some(region) = button.get_attribute("aria-controls").and_then(|id| document().get_element_by_id(&id)) else {
        return;
    };
    let show = button.get_attribute("aria-expanded").as_deref() != Some("true");
    if show && find::<Element>(&region, ":scope > template").is_some() {
        unpack(&region);
        // The post's own cover has been opened: the media under it is not asked about again.
        for reveal in all::<Element>(&region, ".feed-media__reveal") {
            if let Some(holder) = reveal.parent_element() {
                unpack(&holder);
            }
        }
    }
    set_attr(&region, "hidden", (!show).then_some(""));
    set_attr(button, "aria-expanded", Some(if show { "true" } else { "false" }));
    if let Some(label) = find::<Element>(button, "[data-slot='button-label']")
        && let Some(other) = button.get_attribute("data-other")
    {
        set_attr(button, "data-other", label.text_content().as_deref());
        label.set_text_content(Some(&other));
    }
}

fn press(button: &Element) {
    let Some(card) = button.closest(CARD).ok().flatten() else { return };
    let Some(id) = card.get_attribute("data-post") else { return };
    match button.get_attribute("data-act").as_deref() {
        Some("reply") => {
            if let Some(to) = card.get_attribute("data-open") {
                go(&to);
            }
        }
        Some("like") => toggle(button, id, "/like", true),
        // React offers repost and quote in a menu; quoting waits for the composer, so a press reposts.
        Some("repost") => toggle(button, id, "/repost", false),
        Some("share") => {
            if let Some(to) = card.get_attribute("data-open") {
                share(&to);
            }
        }
        _ => {}
    }
}

/// Draws a like or a repost as on or off and moves its count by one.
fn draw(button: &Element, on: bool, pressed: bool, count: Option<u64>) {
    set_attr(button, "data-on", on.then_some(""));
    if pressed {
        set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    }
    let Some(count) = count else { return };
    set_attr(button, "data-n", Some(&count.to_string()));
    let shown = find::<Element>(button, ".feed-action__count");
    match (shown, count_of(count)) {
        (Some(shown), Some(text)) => shown.set_text_content(Some(&text)),
        (Some(shown), None) => shown.remove(),
        (None, Some(text)) => {
            if let Ok(shown) = document().create_element("span") {
                let _ = shown.set_attribute("class", "feed-action__count");
                shown.set_text_content(Some(&text));
                let _ = button.append_child(&shown);
            }
        }
        (None, None) => {}
    }
}

fn toggle(button: &Element, id: String, path: &'static str, pressed: bool) {
    if member().is_none() {
        let from = window().location().pathname().unwrap_or_default();
        go(&["/login?callbackURL=", &String::from(js_sys::encode_uri_component(&from))].concat());
        return;
    }
    // One at a time, as `useOptimisticAction` allows.
    if button.has_attribute("data-busy") {
        return;
    }
    let on = button.has_attribute("data-on");
    // A withheld count has no number on the button, and stays unshown.
    let before = button.get_attribute("data-n").and_then(|n| n.parse::<u64>().ok());
    let after = before.map(|n| if on { n.saturating_sub(1) } else { n + 1 });
    set_attr(button, "data-busy", Some(""));
    draw(button, !on, pressed, after);
    let button = button.clone();
    spawn_local(async move {
        let url = ["/api/rmharks/", &id, path].concat();
        if api::send::<serde::de::IgnoredAny>("POST", &url, &()).await.is_err() {
            draw(&button, on, pressed, before);
        }
        set_attr(&button, "data-busy", None);
    });
}

/// The system's share sheet where there is one, else the link is copied.
fn share(path: &str) {
    let url = [&window().location().origin().unwrap_or_default(), path].concat();
    let navigator: JsValue = window().navigator().into();
    let call = |holder: &JsValue, name: &str, with: &JsValue| {
        let function = field(holder, name).dyn_into::<js_sys::Function>().ok()?;
        function.call1(holder, with).ok()?.dyn_into::<js_sys::Promise>().ok()
    };
    let data = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&data, &"url".into(), &url.as_str().into());
    let promise = call(&navigator, "share", &data)
        .or_else(|| call(&field(&navigator, "clipboard"), "writeText", &url.as_str().into()));
    if let Some(promise) = promise {
        // Closing the sheet rejects it: nothing went wrong.
        spawn_local(async move {
            let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
        });
    }
}

/// A post is seen when its card comes near the window, once a page.
fn count_views() {
    thread_local!(static SEEN: RefCell<HashSet<String>> = RefCell::default());
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if !entry.is_intersecting() {
                    continue;
                }
                let card = entry.target();
                observer.unobserve(&card);
                let Some(id) = card.get_attribute("data-post") else { continue };
                if SEEN.with(|seen| seen.borrow_mut().insert(id.clone())) {
                    spawn_local(async move {
                        let url = ["/api/rmharks/", &id, "/view"].concat();
                        let _ = api::send::<serde::de::IgnoredAny>("POST", &url, &()).await;
                    });
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin("200px 0px");
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    let Some(page) = document().document_element() else { return };
    for card in all::<Element>(&page, CARD) {
        observer.observe(&card);
    }
}
