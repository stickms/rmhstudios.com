//! /history's switch, filters, removals and "Load more" (`components/history/HistoryList.tsx`).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use super::dom::{all, find, focus, set_attr};
use super::glide::glide;
use super::{api, listen};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::islands::{dialogs, toast, tooltip};
use crate::ui::history::{Entry, History, KINDS, clear_button, list, switch_class, tab_class, thumb_class};

#[derive(Default)]
struct State {
    items: Vec<Entry>,
    cursor: Option<String>,
    filter: usize,
    paused: bool,
    loading: bool,
    seen: HashSet<String>,
}

#[derive(Serialize, Deserialize)]
struct Paused {
    paused: bool,
}

type Shared = Rc<RefCell<State>>;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-slot=page-content] > .pt-2") else { return };
    let Some(strip) = find::<Element>(&root, "[role=tablist]") else { return };
    tooltip::labels(&root);
    let state: Shared = Rc::default();
    state.borrow_mut().paused = find::<Element>(&root, "[role=switch]")
        .is_some_and(|s: Element| s.get_attribute("aria-checked").as_deref() == Some("true"));
    // The server drew the first page of rows but their data is needed to change them; asked quietly. Signed out, there
    // are none.
    let (held, at) = (state.clone(), root.clone());
    spawn_local(async move {
        if super::member().is_some()
            && let Ok(first) = api::get::<History>("/api/history").await
        {
            let mut s = held.borrow_mut();
            if s.filter == 0 && s.items.is_empty() {
                s.seen = first.items.iter().map(|item| item.id.clone()).collect();
                s.items = first.items;
                s.cursor = first.next_cursor;
                s.paused = first.paused;
                drop(s);
                draw(&at, &held);
            }
        }
    });

    let (held, at) = (state.clone(), root.clone());
    listen(&root, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(button)) = target.closest("button") else { return };
        match (button.get_attribute("role").as_deref(), button.get_attribute("data-size").as_deref()) {
            (Some("switch"), _) => pause(&at, &held),
            (Some("tab"), _) => {
                let tabs = all::<Element>(&at, "[role=tab]");
                if let Some(index) = tabs.iter().position(|tab| *tab == button) {
                    choose(&at, &held, index);
                }
            }
            (_, Some("icon-sm")) => {
                let buttons = all::<Element>(&at, "li button[data-size=icon-sm]");
                if let Some(index) = buttons.iter().position(|b| *b == button) {
                    remove(&at, &held, index);
                }
            }
            (_, Some("sm")) => clear(&at, &held),
            (_, Some("default")) => load(&at, &held, true),
            _ => {}
        }
    });
    let (held, at) = (state, root.clone());
    listen(&strip, "keydown", false, move |event| {
        let Ok(event) = event.dyn_into::<KeyboardEvent>() else { return };
        let (now, n) = (held.borrow().filter, KINDS.len());
        let next = match event.key().as_str() {
            "ArrowRight" | "ArrowDown" => (now + 1) % n,
            "ArrowLeft" | "ArrowUp" => (now + n - 1) % n,
            "Home" => 0,
            "End" => n - 1,
            _ => return,
        };
        event.prevent_default();
        if next != now {
            choose(&at, &held, next);
            if let Some(tab) = all::<Element>(&at, "[role=tab]").get(next) {
                focus(tab);
            }
        }
    });
    let scrolled = strip.clone();
    listen(&strip, "scroll", false, move |_| fades(&scrolled));
    let resized = strip.clone();
    listen(&window(), "resize", false, move |_| fades(&resized));
    fades(&strip);
}

/// Which ends of the row of filters have more beyond them.
fn fades(strip: &Element) {
    let max = strip.scroll_width() - strip.client_width();
    let at = strip.scroll_left().abs();
    set_attr(strip, "data-fade-start", Some(if max > 1 && at > 1 { "true" } else { "false" }));
    set_attr(strip, "data-fade-end", Some(if max > 1 && at < max - 1 { "true" } else { "false" }));
}

/// The rows, what fetches more, and the clear button, as the state has them.
fn draw(root: &Element, state: &Shared) {
    let Some(strip) = find::<Element>(root, ":scope > [role=tablist]") else { return };
    let Some(row) = root.first_element_child() else { return };
    let mut s = state.borrow_mut();
    let now = Moment::from_ms(js_sys::Date::now() as i64);
    let html = list(&s.items, s.cursor.is_some(), s.loading, Some(now), |id| !s.seen.contains(id));
    while let Some(after) = strip.next_element_sibling() {
        after.remove();
    }
    let _ = strip.insert_adjacent_html("afterend", &html);
    let ids: Vec<String> = s.items.iter().map(|item| item.id.clone()).collect();
    s.seen.extend(ids);
    let button = find::<Element>(&row, ":scope > button");
    match (button, s.items.is_empty()) {
        (None, false) => {
            let _ = row.insert_adjacent_html("beforeend", &clear_button());
        }
        (Some(button), true) => button.remove(),
        _ => {}
    }
    if let Some(switch) = find::<Element>(&row, "[role=switch]") {
        set_attr(&switch, "aria-checked", Some(if s.paused { "true" } else { "false" }));
        set_attr(&switch, "class", Some(&switch_class(s.paused)));
        if let Some(thumb) = switch.first_element_child() {
            set_attr(&thumb, "class", Some(thumb_class(s.paused)));
        }
    }
}

fn failed_to_save() {
    toast::error(use_t("c-history").s("save-error", "Couldn't update the setting"));
}

fn pause(root: &Element, state: &Shared) {
    let next = !state.borrow().paused;
    state.borrow_mut().paused = next;
    draw(root, state);
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        if api::send::<IgnoredAny>("PUT", "/api/history", &Paused { paused: next }).await.is_err() {
            state.borrow_mut().paused = !next;
            draw(&root, &state);
            failed_to_save();
        }
    });
}

fn choose(root: &Element, state: &Shared, index: usize) {
    let was = state.borrow().filter;
    if was == index {
        return;
    }
    state.borrow_mut().filter = index;
    let tabs = all::<Element>(root, "[role=tab]");
    let (Some(old), Some(new)) = (tabs.get(was), tabs.get(index)) else { return };
    let Some(strip) = old.parent_element() else { return };
    glide(&strip, old, || {
        for (tab, on) in [(old, false), (new, true)] {
            let said = if on { "true" } else { "false" };
            set_attr(tab, "aria-selected", Some(said));
            set_attr(tab, "data-tab-active", Some(said));
            set_attr(tab, "tabindex", Some(if on { "0" } else { "-1" }));
            set_attr(tab, "class", Some(&tab_class(on)));
        }
        set_attr(&strip, "style", Some(&["--tab-i:", &index.to_string(), ";--tab-n:6"].concat()));
        new.clone()
    });
    // Into view inside the strip alone: `scrollIntoView` would move the page too.
    if strip.scroll_width() > strip.client_width()
        && let Some(tab) = new.dyn_ref::<HtmlElement>()
    {
        let (row, held) = (strip.get_bounding_client_rect(), tab.get_bounding_client_rect());
        let by = (held.left() - row.left() - 24.0).min(0.0) + (held.right() - row.right() + 24.0).max(0.0);
        strip.scroll_by_with_x_and_y(by, 0.0);
    }
    load(root, state, false);
}

fn load(root: &Element, state: &Shared, append: bool) {
    let path = {
        let mut s = state.borrow_mut();
        s.loading = true;
        let mut query = Vec::new();
        if s.filter > 0 {
            query.push(["type=", KINDS[s.filter]].concat());
        }
        if let (true, Some(cursor)) = (append, &s.cursor) {
            query.push(["cursor=", &String::from(js_sys::encode_uri_component(cursor))].concat());
        }
        ["/api/history?", &query.join("&")].concat()
    };
    draw(root, state);
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        let answer = api::get::<History>(&path).await;
        {
            let mut s = state.borrow_mut();
            s.loading = false;
            if let Ok(page) = &answer {
                if !append {
                    s.items.clear();
                }
                s.items.extend(page.items.iter().cloned());
                s.cursor = page.next_cursor.clone();
            }
        }
        draw(&root, &state);
        if answer.is_err() {
            toast::error(use_t("c-history").s("load-error", "Couldn't load your history"));
        }
    });
}

fn clear(root: &Element, state: &Shared) {
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        let t = use_t("c-history");
        let agreed = dialogs::confirm(dialogs::Confirm {
            title: t.s("clear-title", "Clear all history?").to_owned(),
            description: Some(t.s("clear-desc", "This cannot be undone.").to_owned()),
            danger: true,
            ..Default::default()
        })
        .await;
        if !agreed {
            return;
        }
        {
            let mut s = state.borrow_mut();
            s.items.clear();
            s.cursor = None;
        }
        draw(&root, &state);
        match api::act::<IgnoredAny>("DELETE", "/api/history").await {
            Ok(_) => {
                toast::success(t.s("cleared", "History cleared"));
            }
            Err(_) => failed_to_save(),
        }
    });
}

fn remove(root: &Element, state: &Shared, index: usize) {
    let id = {
        let mut s = state.borrow_mut();
        if index >= s.items.len() {
            return;
        }
        s.items.remove(index).id
    };
    draw(root, state);
    spawn_local(async move {
        // Best effort, as React's.
        let _ = api::act::<IgnoredAny>("DELETE", &["/api/history/", &id].concat()).await;
    });
}
