//! The Market tab's work (`browser::store` calls it): the filter and order, buying and cancelling a listing, the watch
//! level and the Sell sheet.

use leptos::task::spawn_local;
use serde::Serialize;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement, HtmlInputElement, HtmlSelectElement};

use super::{State, api, copy_art, load, motion_still, part, pause};
use crate::browser::dom::{act, all, find, focus, set_attr};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;

#[derive(Serialize)]
struct Listed<'a> {
    #[serde(rename = "itemId")]
    item_id: &'a str,
    #[serde(rename = "priceCoins")]
    price_coins: i64,
}

#[derive(Serialize)]
struct Watched<'a> {
    kind: &'a str,
    #[serde(rename = "targetId")]
    target_id: &'a str,
    level: &'a str,
}

/// A word the server drew on the drawer.
fn said(root: &Element, name: &str) -> String {
    part::<Element>(root, ".store-body").and_then(|b| b.get_attribute(name)).unwrap_or_default()
}

fn query(root: &Element) -> String {
    said(root, "data-query")
}

pub(super) fn changed(root: &Element, state: &State, select: &HtmlSelectElement) {
    if let Some(item) = select.get_attribute("data-watch") {
        return watch(select, item);
    }
    let value = |selector| part::<HtmlSelectElement>(root, selector).map(|s| s.value()).unwrap_or_default();
    let (item, sort) = (value("select[data-item]"), value("select[data-order]"));
    let mut query = format!("tab=market&sort={sort}");
    if !item.is_empty() {
        query += &format!("&item={item}");
    }
    let chosen = if select.has_attribute("data-item") { "select[data-item]" } else { "select[data-order]" };
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        if load(&root, &state, &query).await
            && let Some(select) = part::<Element>(&root, chosen)
        {
            focus(&select);
        }
    });
}

/// `useWatchLevel`: shown at once, taken back if it does not save.
fn watch(select: &HtmlSelectElement, item: String) {
    let (select, level) = (select.clone(), select.value());
    spawn_local(async move {
        let body = Watched { kind: "market", target_id: &item, level: &level };
        if api::send::<Value>("PUT", "/api/discovery/watch", &body).await.is_ok() {
            set_attr(&select, "data-was", Some(&level));
        } else {
            select.set_value(&select.get_attribute("data-was").unwrap_or_default());
            toast::error(select.get_attribute("data-failed").unwrap_or_default());
        }
    });
}

pub(super) fn open(root: &Element, state: &State, button: &Element) {
    let html = button.next_element_sibling().map(|t| t.inner_html()).unwrap_or_default();
    let mut look = Look::new(dialog::SM_MD);
    look.fullscreen = true;
    look.described = false;
    let Some(dialog) = Dialog::open(look, &html, || {}) else { return };
    copy_art(dialog.content(), button);
    let (root, state, shown, button) = (root.clone(), state.clone(), dialog.clone(), button.clone());
    dialog.on("click", move |content, event| {
        let Some(what) = act(&event) else { return };
        act_on(&root, &state, Some(shown.clone()), content, &button, &what);
    });
}

/// Buy or cancel, pressed in the listing's dialog or in front.
pub(super) fn act_on(
    root: &Element,
    state: &State,
    shown: Option<Dialog>,
    content: &Element,
    button: &Element,
    what: &str,
) {
    let Some(pressed) = find::<Element>(content, &format!("[data-act='{what}']")) else { return };
    let cancel = what == "cancel";
    if !cancel && what != "buy-listing" {
        return;
    }
    let id = button.get_attribute("data-listing").unwrap_or_default();
    let name = part::<Element>(button, ".store-name").and_then(|e| e.text_content()).unwrap_or_default();
    set_attr(&pressed, "disabled", Some(""));
    set_attr(&pressed, "aria-busy", Some("true"));
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        let (method, path) = if cancel {
            ("DELETE", format!("/api/market/listings/{id}"))
        } else {
            ("POST", format!("/api/market/listings/{id}/buy"))
        };
        match api::act::<Value>(method, &path).await {
            Ok(answer) if answer["status"] == "HELD" => {
                let message = answer["message"].as_str().filter(|m| !m.is_empty());
                toast::info(message.map_or_else(|| said(&root, "data-held"), str::to_owned));
            }
            Ok(_) => {
                if let Some(shown) = shown {
                    shown.close();
                }
                toast::success(if cancel {
                    said(&root, "data-canceled")
                } else {
                    said(&root, "data-bought").replace("{{name}}", &name)
                });
                if !cancel
                    && !motion_still()
                    && let Some(front) = part::<Element>(&root, ".store-front")
                {
                    set_attr(&front, "data-vend", Some(""));
                    pause(700).await;
                }
                let again = query(&root);
                state.borrow_mut().chosen = None;
                load(&root, &state, &again).await;
                return;
            }
            Err(refused) => {
                let fallback = if cancel { "data-cancel-failed" } else { "data-buy-failed" };
                toast::error(refused.message.unwrap_or_else(|| said(&root, fallback)));
            }
        }
        set_attr(&pressed, "disabled", None);
        set_attr(&pressed, "aria-busy", None);
    });
}

fn busy(content: &Element, on: bool) {
    for button in all::<HtmlButtonElement>(content, ".store-sell button") {
        button.set_disabled(on);
    }
}

pub(super) fn sell(root: &Element, state: &State) {
    let Some(html) = part::<Element>(root, "template.store-sheet").map(|t| t.inner_html()) else { return };
    let mut look = Look::new(dialog::LG);
    look.fullscreen = true;
    let Some(dialog) = Dialog::open(look, &html, || {}) else { return };
    let (root, state) = (root.clone(), state.clone());
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let data = |name: &str| form.get_attribute(name).unwrap_or_default();
        let raw = find::<HtmlInputElement>(&form, "input").map(|i| i.value()).unwrap_or_default();
        let bound = |name| data(name).parse::<i64>().unwrap_or_default();
        let price = raw.trim().parse::<i64>().ok().filter(|p| (bound("data-min")..=bound("data-max")).contains(p));
        let Some(price) = price else {
            toast::error(data("data-bounds"));
            return;
        };
        busy(content, true);
        let (content, root, state) = (content.clone(), root.clone(), state.clone());
        let (form, item, listed, failed) = (form.clone(), data("data-item"), data("data-listed"), data("data-failed"));
        spawn_local(async move {
            let body = Listed { item_id: &item, price_coins: price };
            match api::send::<Value>("POST", "/api/market/listings", &body).await {
                Ok(_) => {
                    toast::success(listed);
                    if let Ok(Some(row)) = form.closest("li") {
                        row.remove();
                    }
                    if find::<Element>(&content, ".store-sell li").is_none()
                        && let Some(empty) = find::<Element>(&content, "[data-sell-empty]")
                    {
                        set_attr(&empty, "hidden", None);
                    }
                    let again = query(&root);
                    load(&root, &state, &again).await;
                }
                Err(refused) => {
                    toast::error(refused.message.unwrap_or(failed));
                }
            }
            busy(&content, false);
        });
    });
}
