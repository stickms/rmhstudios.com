//! What is done on a title's pages under `/games` (`pages/steam/`): Follow, the collections, crafting a badge, the
//! tracker, reviews and their votes and awards, reports, "How do I play?", the next patch notes and a guide's history.
//! Each call is the one React makes. After a change the server draws the page again and the section is taken from it.
//! The list beside the page is `games.rs`'s.

use std::cell::Cell;

use js_sys::{Array, Object, Reflect};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{all, find, served, set_attr};
use super::{api, lazy, listen};
use crate::address::segment;
use crate::i18n::{Locale, use_t};
use crate::islands::dialogs::Confirm;
use crate::islands::toast;

thread_local! {
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn pressed(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn disable(element: &Element, yes: bool) {
    set_attr(element, "disabled", yes.then_some(""));
}

fn path() -> String {
    window().location().pathname().unwrap_or_default()
}

fn whole() -> String {
    let location = window().location();
    [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat()
}

/// Puts what `selector` matches in the page at `url` over what it matches here.
async fn redraw(root: &Element, url: &str, selector: &str) -> bool {
    let Some(fresh) = served(url).await else { return false };
    let new = fresh.query_selector(selector).ok().flatten();
    let (Some(new), Some(old)) = (new, find::<Element>(root, selector)) else { return false };
    if old.replace_with_with_node_1(&new).is_err() {
        return false;
    }
    dates(&new);
    true
}

/// Times as the reader writes them, where they are.
fn dates(within: &Element) {
    let options = Object::new();
    for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        let _ = Reflect::set(&options, &key.into(), &value.into());
    }
    for time in all::<Element>(within, "time[data-full]") {
        let at = js_sys::Date::new(&attr(&time, "datetime").into());
        if !at.get_time().is_nan() {
            time.set_text_content(Some(&String::from(at.to_locale_string(Locale::current().code, &options))));
        }
    }
}

/// "keyboard, mouse, or touch", as the language lists a choice (`Intl.ListFormat`).
fn lists(root: &Element) {
    let Ok(intl) = Reflect::get(&js_sys::global(), &"Intl".into()) else { return };
    let Ok(class) = Reflect::get(&intl, &"ListFormat".into()) else { return };
    let Ok(class) = class.dyn_into::<js_sys::Function>() else { return };
    let options = Object::new();
    let _ = Reflect::set(&options, &"type".into(), &"disjunction".into());
    let given = Array::of2(&Locale::current().code.into(), &options);
    let Ok(formatter) = Reflect::construct(&class, &given) else { return };
    let Ok(format) = Reflect::get(&formatter, &"format".into()) else { return };
    let Ok(format) = format.dyn_into::<js_sys::Function>() else { return };
    for item in all::<Element>(root, "[data-or]") {
        let names: Array = attr(&item, "data-or").split('\n').map(JsValue::from).collect();
        if let Some(said) = format.call1(&formatter, &names).ok().and_then(|said| said.as_string()) {
            item.set_text_content(Some(&attr(&item, "data-template").replace("%s", &said)));
        }
    }
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(".tt-page") else { return };
    dates(&root);
    lists(&root);
    let own = root.clone();
    listen(&root, "click", false, move |event| click(&own, &event));
    let own = root.clone();
    listen(&root, "change", false, move |event| change(&own, &event));
    let own = root.clone();
    listen(&root, "submit", false, move |event| submit(&own, &event));
    listen(&root, "input", false, move |event| typed(&event));
}

fn title_id(root: &Element) -> String {
    find::<Element>(root, "[data-title]").map(|at| attr(&at, "data-title")).unwrap_or_default()
}

fn typed(event: &Event) {
    if let Some(area) = pressed(event, ".tt-write textarea") {
        let Some(area) = area.dyn_ref::<HtmlTextAreaElement>() else { return };
        let used = area.value().encode_utf16().count();
        let Some(write) = area.closest(".tt-write").ok().flatten() else { return };
        if let Some(count) = find::<Element>(&write, "[data-length]") {
            set_attr(&count, "hidden", (used < 1800).then_some(""));
            count.set_text_content(Some(&[&used.to_string(), "/2000"].concat()));
        }
    } else if let Some(input) = pressed(event, "[data-how] input") {
        let Some(input) = input.dyn_ref::<HtmlInputElement>() else { return };
        let Some(send) = input.parent_element().and_then(|form| find::<Element>(&form, "button")) else { return };
        disable(&send, input.value().trim().chars().count() < 2);
    }
}

fn click(root: &Element, event: &Event) {
    if let Some(button) = pressed(event, "[data-follow]") {
        follow(root, button);
    } else if let Some(button) = pressed(event, "[data-craft]") {
        craft(root.clone(), button);
    } else if let Some(button) = pressed(event, "[data-save-hours]") {
        track(&button);
    } else if let Some(button) = pressed(event, "[data-rate]") {
        rate(&button);
    } else if let Some(button) = pressed(event, "[data-post]") {
        post(root.clone(), button);
    } else if let Some(button) = pressed(event, "[data-sort]") {
        sort(root.clone(), &attr(&button, "data-sort"));
    } else if let Some(button) = pressed(event, "[data-vote]") {
        vote(root.clone(), button);
    } else if let Some(button) = pressed(event, "[data-award]") {
        award(root.clone(), button);
    } else if let Some(button) = pressed(event, "[data-report]") {
        report(&button);
    } else if let Some(button) = pressed(event, "[data-restore]") {
        restore(root.clone(), button);
    } else if let Some(link) = pressed(event, "[data-swap]") {
        event.prevent_default();
        event.stop_propagation();
        swap(root.clone(), attr(&link, "href"));
    } else if let Some(link) = pressed(event, "[data-more] a") {
        event.prevent_default();
        event.stop_propagation();
        more(root.clone(), link);
    }
}

/// Another row or comparison of the history, without leaving the place.
fn swap(root: Element, url: String) {
    spawn_local(async move {
        if redraw(&root, &url, "[data-zone=history]").await {
            replace(&url);
            if let Some(current) = find::<HtmlElement>(&root, ".tt-rev[aria-current]") {
                let _ = current.focus();
            }
        } else {
            let _ = window().location().assign(&url);
        }
    });
}

fn replace(url: &str) {
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(url));
    }
}

fn more(root: Element, link: Element) {
    if link.has_attribute("data-busy") {
        return;
    }
    set_attr(&link, "data-busy", Some(""));
    let label = link.text_content().unwrap_or_default();
    link.set_text_content(Some(&attr(&link, "data-loading")));
    spawn_local(async move {
        let fresh = served(&attr(&link, "href")).await;
        let notes = fresh.as_ref().and_then(|page| page.query_selector("[data-notes]").ok().flatten());
        let (Some(fresh), Some(notes), Some(here)) = (fresh, notes, find::<Element>(&root, "[data-notes]")) else {
            toast::error(attr(&link, "data-failed"));
            link.set_text_content(Some(&label));
            let _ = link.remove_attribute("data-busy");
            return;
        };
        while let Some(note) = notes.first_element_child() {
            let _ = here.append_child(&note);
        }
        let next = fresh.query_selector("[data-more]").ok().flatten();
        if let Some(old) = find::<Element>(&root, "[data-more]") {
            match next {
                Some(next) => drop(old.replace_with_with_node_1(&next)),
                None => old.remove(),
            }
        }
    });
}

#[derive(Deserialize)]
struct Follow {
    following: bool,
    followers: u64,
}

fn follow(root: &Element, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    disable(&button, true);
    let url = ["/api/games/", &segment(&attr(&button, "data-follow")), "/follow"].concat();
    let method = if attr(&button, "aria-pressed") == "true" { "DELETE" } else { "PUT" };
    let root = root.clone();
    spawn_local(async move {
        match api::act::<Follow>(method, &url).await {
            Ok(said) => {
                set_attr(&button, "aria-pressed", Some(if said.following { "true" } else { "false" }));
                let word = if said.following { "data-following" } else { "data-follow-word" };
                if let Some(span) = find::<Element>(&button, "span") {
                    span.set_text_content(Some(&attr(&button, word)));
                }
                if let Some(count) = find::<Element>(&root, "[data-followers]") {
                    let words = attr(&count, "data-followers").replace("%s", &said.followers.to_string());
                    count.set_text_content(Some(&words));
                }
            }
            Err(_) => {
                toast::error(use_t("game-updates").s("follow-failed", "Could not change that. Try again."));
            }
        }
        disable(&button, false);
    });
}

fn craft(root: Element, button: Element) {
    if BUSY.replace(true) {
        return;
    }
    disable(&button, true);
    let body = json!({ "gameId": title_id(&root), "foil": attr(&button, "data-craft") == "true" });
    spawn_local(async move {
        let t = use_t("games-hub");
        match api::send::<IgnoredAny>("POST", "/api/games/cards/craft", &body).await {
            Ok(_) => {
                toast::success(t.s("steam-craft-done", "Badge crafted."));
                redraw(&root, &whole(), "#cards").await;
            }
            Err(_) => {
                toast::error(t.s("steam-craft-failed", "Could not craft the badge."));
                disable(&button, false);
            }
        }
        BUSY.set(false);
    });
}

/// Keeps the reader's status, and the hours a finished one took.
fn track(at: &Element) {
    let Some(card) = at.closest("[data-tracker]").ok().flatten() else { return };
    let Some(select) = find::<HtmlSelectElement>(&card, "[data-status]") else { return };
    let status = select.value();
    let done = status == "finished" || status == "completed";
    if let Some(hours) = find::<Element>(&card, "[data-hours]") {
        set_attr(&hours, "hidden", (!done).then_some(""));
    }
    let text = find::<HtmlInputElement>(&card, "[data-hours] input").map(|input| input.value()).unwrap_or_default();
    let digits: String = text.chars().filter(|c| c.is_ascii_digit() || *c == '.').take(5).collect();
    let minutes = (digits.parse::<f64>().unwrap_or(0.0) * 60.0).round();
    let finish = (done && minutes > 0.0).then_some(minutes as u64);
    let id = attr(&card, "data-tracker");
    spawn_local(async move {
        let saved = if status.is_empty() {
            let url = ["/api/arcade/backlog?gameId=", &segment(&id)].concat();
            api::act::<IgnoredAny>("DELETE", &url).await
        } else {
            let body = json!({ "gameId": id, "status": status, "finishMinutes": finish });
            api::send::<IgnoredAny>("PUT", "/api/arcade/backlog", &body).await
        };
        if saved.is_err() {
            toast::error(use_t("f-arcade").s("save-failed", "Could not save that."));
        }
    });
}

fn change(root: &Element, event: &Event) {
    if let Some(select) = pressed(event, "[data-status]") {
        track(&select);
    } else if let Some(input) = pressed(event, "[data-collection]") {
        let Some(input) = input.dyn_ref::<HtmlInputElement>() else { return };
        let name = attr(input, "data-collection");
        let on = input.checked();
        // The list's own star keeps the favorites, and puts itself back if the account refuses.
        if name == "favorites" {
            let row = [
                ".tt-rows [data-section=games] li[data-id=\"",
                &title_id(root),
                "\"] .mq-fav,",
                ".tt-rows [data-section=apps] li[data-id=\"",
                &title_id(root),
                "\"] .mq-fav",
            ]
            .concat();
            if let Some(star) = find::<HtmlElement>(root, &row) {
                star.click();
                return;
            }
        }
        collect(root.clone(), name, on, Some(input.clone()));
    }
}

/// Puts the title in a collection, or takes it out, and draws the list's collections and the menu again.
fn collect(root: Element, name: String, on: bool, tick: Option<HtmlInputElement>) {
    let body = json!({ "collection": name, "gameId": title_id(&root), "on": on });
    spawn_local(async move {
        match api::send::<IgnoredAny>("POST", "/api/games/collections/item", &body).await {
            Ok(_) => {
                let Some(fresh) = served(&path()).await else { return };
                let custom = "section[data-section^=\"c:\"]";
                if let (Some(rows), Some(games)) =
                    (find::<Element>(&root, ".tt-rows"), find::<Element>(&root, ".tt-rows [data-section=games]"))
                {
                    for old in all::<Element>(&rows, custom) {
                        old.remove();
                    }
                    if let Ok(made) = fresh.query_selector_all(custom) {
                        for at in 0..made.length() {
                            if let Some(section) = made.item(at) {
                                let _ = rows.insert_before(&section, Some(&games));
                            }
                        }
                    }
                }
                let menu = fresh.query_selector(".tt-collections .tt-panel").ok().flatten();
                if let (Some(menu), Some(old)) = (menu, find::<Element>(&root, ".tt-collections .tt-panel")) {
                    let _ = old.replace_with_with_node_1(&menu);
                }
            }
            Err(error) => {
                if let Some(tick) = tick {
                    tick.set_checked(!on);
                }
                let t = use_t("games-hub");
                let code = error.message.unwrap_or_default();
                toast::error(match code.as_str() {
                    "TOO_MANY" => t.s("steam-collections-err-many", "You have too many collections."),
                    "BAD_NAME" => t.s("steam-collections-err-name", "Choose a different name for the collection."),
                    _ => t.s("steam-collections-err", "Could not update your collections."),
                });
            }
        }
    });
}

fn submit(root: &Element, event: &Event) {
    if let Some(form) = pressed(event, "[data-new-collection]") {
        event.prevent_default();
        let Some(input) = find::<HtmlInputElement>(&form, "input") else { return };
        let name = input.value();
        if !name.trim().is_empty() {
            collect(root.clone(), name, true, None);
            input.set_value("");
        }
    } else if let Some(form) = pressed(event, "[data-how] form") {
        event.prevent_default();
        ask(form);
    }
}

#[derive(Deserialize)]
struct Answered {
    answer: String,
}

fn ask(form: Element) {
    let Some(card) = form.closest("[data-how]").ok().flatten() else { return };
    let question = find::<HtmlInputElement>(&form, "input").map(|input| input.value()).unwrap_or_default();
    let Some(send) = find::<Element>(&form, "button") else { return };
    let Some(out) = find::<Element>(&card, "[data-answer]") else { return };
    if question.trim().chars().count() < 2 || send.has_attribute("disabled") {
        return;
    }
    disable(&send, true);
    set_attr(&out, "data-busy", Some(""));
    out.set_text_content(Some(use_t("common").s("loading", "Loading…")));
    let body = json!({ "gameId": attr(&card, "data-how"), "question": question });
    spawn_local(async move {
        match api::post_within::<Answered>("/api/games/how-to-play", &body, 60_000).await {
            Ok(said) => out.set_text_content(Some(&said.answer)),
            Err(error) => {
                out.set_text_content(None);
                toast::error(error.message.unwrap_or_else(|| {
                    use_t("f-devplatform").s("howToPlay-error", "Could not get an answer").to_owned()
                }));
            }
        }
        let _ = out.remove_attribute("data-busy");
        disable(&send, false);
    });
}

fn rate(button: &Element) {
    let chosen: u32 = attr(button, "data-rate").parse().unwrap_or(0);
    let Some(row) = button.parent_element() else { return };
    for star in all::<Element>(&row, "[data-rate]") {
        let n: u32 = attr(&star, "data-rate").parse().unwrap_or(0);
        set_attr(&star, "data-on", Some(if n <= chosen { "true" } else { "false" }));
        set_attr(&star, "aria-pressed", Some(if n == chosen { "true" } else { "false" }));
    }
}

/// The reviews as they are now, in the order chosen.
async fn reviews(root: &Element) {
    redraw(root, &whole(), "#reviews").await;
}

fn post(root: Element, button: Element) {
    let Some(write) = button.closest(".tt-write").ok().flatten() else { return };
    let stars: u32 = find::<Element>(&write, "[data-rate][aria-pressed=true]")
        .and_then(|star| attr(&star, "data-rate").parse().ok())
        .unwrap_or(0);
    let t = use_t("games-hub");
    let say = |words: &str| {
        if let Some(status) = find::<Element>(&root, ".tt-write [data-said]") {
            status.set_text_content(Some(words));
        }
    };
    if stars < 1 {
        say(t.s("pick-stars", "Pick a star rating first"));
        return;
    }
    let text = find::<HtmlTextAreaElement>(&write, "textarea").map(|area| area.value()).unwrap_or_default();
    say("");
    disable(&button, true);
    let body = json!({ "stars": stars, "body": (!text.is_empty()).then_some(text) });
    let url = ["/api/games/", &segment(&title_id(&root)), "/review"].concat();
    spawn_local(async move {
        let sent = api::send::<IgnoredAny>("PUT", &url, &body).await;
        let words = match sent {
            Ok(_) => {
                reviews(&root).await;
                t.s("review-saved", "Review saved")
            }
            Err(_) => {
                disable(&button, false);
                t.s("error", "Something went wrong")
            }
        };
        if let Some(status) = find::<Element>(&root, ".tt-write [data-said]") {
            status.set_text_content(Some(words));
        }
    });
}

fn sort(root: Element, key: &str) {
    let url = if key == "recent" { [&path(), "?reviews=recent"].concat() } else { path() };
    spawn_local(async move {
        if redraw(&root, &url, "#reviews").await {
            replace(&url);
        }
    });
}

fn vote(root: Element, button: Element) {
    if BUSY.replace(true) {
        return;
    }
    let url = ["/api/reviews/", &segment(&attr(&button, "data-vote")), "/vote"].concat();
    let was = attr(&button, "aria-pressed") == "true";
    set_attr(&button, "aria-pressed", Some(if was { "false" } else { "true" }));
    spawn_local(async move {
        let _ = match was {
            true => api::act::<IgnoredAny>("DELETE", &url).await,
            false => api::send::<IgnoredAny>("POST", &url, &json!({ "helpful": true })).await,
        };
        // The count, and the order it may change, are the server's.
        reviews(&root).await;
        BUSY.set(false);
    });
}

fn award(root: Element, button: Element) {
    if BUSY.replace(true) {
        return;
    }
    let body =
        json!({ "awardId": attr(&button, "data-award"), "entityType": "review", "entityId": attr(&button, "data-id") });
    spawn_local(async move {
        let t = use_t("games-hub");
        match api::send::<IgnoredAny>("POST", "/api/awards", &body).await {
            Ok(_) => {
                toast::success(t.s("steam-rev-award-sent", "Award given."));
                reviews(&root).await;
            }
            Err(error) => {
                toast::error(match error.message.unwrap_or_default().contains("INSUFFICIENT_COINS") {
                    true => t.s("steam-gems-err-coins", "You do not have enough coins."),
                    false => t.s("steam-rev-award-err", "Could not give that award."),
                });
            }
        }
        BUSY.set(false);
    });
}

fn report(button: &Element) {
    let entity = match attr(button, "data-report").as_str() {
        "game-review" => "game-review",
        "game-guide" => "game-guide",
        _ => return,
    };
    let id = attr(button, "data-id");
    spawn_local(async move {
        let _ = lazy::report(entity, id).await;
    });
}

fn restore(root: Element, button: Element) {
    let Some(zone) = button.closest("[data-zone=history]").ok().flatten() else { return };
    let question = Confirm {
        title: attr(&button, "data-title"),
        description: Some(attr(&button, "data-body")),
        confirm_label: Some(attr(&zone, "data-ok")),
        ..Confirm::default()
    };
    let url = [
        "/api/guides/",
        &segment(&attr(&button, "data-guide")),
        "/revisions/",
        &segment(&attr(&button, "data-restore")),
        "/restore",
    ]
    .concat();
    spawn_local(async move {
        let Ok(asked) = lazy::confirm(question).await else { return };
        if !asked.await {
            return;
        }
        disable(&button, true);
        match api::act::<IgnoredAny>("POST", &url).await {
            Ok(_) => {
                toast::success(attr(&zone, "data-restored"));
                let url = path();
                if redraw(&root, &url, "[data-zone=history]").await {
                    replace(&url);
                }
            }
            Err(_) => {
                toast::error(attr(&zone, "data-failed"));
                disable(&button, false);
            }
        }
    });
}
