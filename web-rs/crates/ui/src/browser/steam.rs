//! The games' own frame and its pages (`pages/steam.rs`) in the browser: the phone's drawer and what the buttons do.
//!
//! Every action is asked once, its button shut until the page has been drawn again from the server. Nothing is counted
//! here: coins, what is owned and who holds which card are what the server says.

use std::cell::RefCell;
use std::collections::HashSet;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, Event, HtmlElement, HtmlSelectElement, KeyboardEvent};

use super::dom::{all, find, focus, served, set_attr, set_style};
use super::{api, listen};
use crate::islands::toast;

thread_local! {
    /// The actions on their way, by what they act on: a redraw does not open one again.
    static BUSY: RefCell<HashSet<String>> = RefCell::default();
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-steam]") else { return };
    let at = root.clone();
    listen(&root, "click", false, move |event| click(&at, &event));
    let at = root.clone();
    listen(&root, "change", false, move |_| filter(&at));
    let at = root.clone();
    listen(&document(), "keydown", false, move |event| {
        let escape = event.dyn_ref::<KeyboardEvent>().is_some_and(|k| k.key() == "Escape");
        if escape && find::<Element>(&at, "#stm-drawer[data-open=true]").is_some() {
            drawer(&at, false);
        }
    });
    // Stripe's answer is said once: a reload or a shared link does not say it again.
    if find::<Element>(&root, "[data-status]").is_some()
        && let Ok(history) = window().history()
        && let Ok(path) = window().location().pathname()
    {
        let _ = history.replace_state_with_url(&history.state().unwrap_or_default(), "", Some(&path));
    }
}

fn drawer(root: &Element, open: bool) {
    let (Some(drawer), Some(burger)) = (find::<Element>(root, "#stm-drawer"), find::<Element>(root, "[data-burger]"))
    else {
        return;
    };
    set_attr(&drawer, "data-open", Some(if open { "true" } else { "false" }));
    set_attr(&drawer, "inert", (!open).then_some(""));
    set_attr(&burger, "aria-expanded", Some(if open { "true" } else { "false" }));
    if let Some(page) = document().document_element() {
        set_style(&page, "overflow", open.then_some("hidden"));
    }
    let next = if open { find::<Element>(&drawer, ".stm-drawer-panel > a") } else { Some(burger) };
    if let Some(next) = next {
        focus(&next);
    }
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn click(root: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if target.closest("[data-burger]").ok().flatten().is_some() {
        let open = find::<Element>(root, "#stm-drawer[data-open=true]").is_some();
        return drawer(root, !open);
    }
    if target.closest("[data-shut]").ok().flatten().is_some() {
        return drawer(root, false);
    }
    let Some(button) = target.closest("button[data-act]").ok().flatten() else { return };
    if button.has_attribute("disabled") {
        return;
    }
    match attr(&button, "data-act").as_str() {
        "kind" => kind(root, &attr(&button, "data-kind")),
        "buy" => buy(root, &button),
        "equip" => equip(root, &button),
        "listing" => listing(root, &button),
        "card-buy" => card(root, &button, "/api/games/market/buy", "listingId", false),
        "card-cancel" => card(root, &button, "/api/games/market/cancel", "listingId", false),
        "trade-accept" => card(root, &button, "/api/games/trades/accept", "tradeId", true),
        "trade-decline" => card(root, &button, "/api/games/trades/decline", "tradeId", true),
        "trade-cancel" => card(root, &button, "/api/games/trades/cancel", "tradeId", true),
        "plan" | "portal" => billing(root, &button),
        "follow" => follow(&button),
        "more" => more(root, &button),
        _ => {}
    }
}

fn kind(root: &Element, chosen: &str) {
    for chip in all::<Element>(root, "[data-act=kind]") {
        let on = attr(&chip, "data-kind") == chosen;
        set_attr(&chip, "aria-pressed", Some(if on { "true" } else { "false" }));
        set_attr(&chip, "class", Some(if on { "stm-btn stm-btn-blue" } else { "stm-btn stm-btn-ghost" }));
    }
    for panel in all::<Element>(root, "[data-kind-panel]") {
        set_attr(&panel, "hidden", (attr(&panel, "data-kind-panel") != chosen).then_some(""));
    }
}

/// The market's "Filter by title".
fn filter(root: &Element) {
    let Some(chosen) = find::<HtmlSelectElement>(root, "[data-filter]").map(|s| s.value()) else { return };
    for row in all::<Element>(root, "li[data-game]") {
        set_attr(&row, "hidden", (!chosen.is_empty() && attr(&row, "data-game") != chosen).then_some(""));
        // The row's own `display` would win over `hidden`.
        set_style(&row, "display", (!chosen.is_empty() && attr(&row, "data-game") != chosen).then_some("none"));
    }
}

/// Takes the action's turn, shutting its button. None while the same one is already on its way.
fn begin(button: &Element) -> Option<String> {
    let key = attr(button, "data-id");
    if !BUSY.with_borrow_mut(|busy| busy.insert(key.clone())) {
        return None;
    }
    set_attr(button, "disabled", Some(""));
    Some(key)
}

fn done(key: &str) {
    BUSY.with_borrow_mut(|busy| busy.remove(key));
}

/// The page as the server draws it now, in place of this one's content. The chosen category and title stay.
async fn redraw(root: &Element, finished: &str) {
    let location = window().location();
    let path = location.pathname().unwrap_or_default() + &location.search().unwrap_or_default();
    let fresh = served(&path)
        .await
        .and_then(|page| Some((page.query_selector("[data-live]").ok()??, page.query_selector(".stm-nav").ok()??)));
    let (Some((live, nav)), Some(old)) = (fresh, find::<Element>(root, "[data-live]")) else {
        // What was done is done: the old page must not offer it again.
        let _ = location.reload();
        return;
    };
    let chosen = find::<Element>(&old, "[data-act=kind][aria-pressed=true]").map(|c| attr(&c, "data-kind"));
    let title = find::<HtmlSelectElement>(&old, "[data-filter]").map(|s| s.value());
    old.set_inner_html(&live.inner_html());
    if let Some(bar) = find::<Element>(root, ".stm-nav") {
        bar.set_inner_html(&nav.inner_html());
    }
    if let Some(chosen) = chosen {
        kind(root, &chosen);
    }
    if let Some(title) = title
        && let Some(select) = find::<HtmlSelectElement>(root, "[data-filter]")
    {
        select.set_value(&title);
        filter(root);
    }
    done(finished);
    BUSY.with_borrow(|busy| {
        for button in all::<Element>(root, "button[data-id]") {
            if busy.contains(&attr(&button, "data-id")) {
                set_attr(&button, "disabled", Some(""));
            }
        }
    });
}

fn open(button: &Element, key: &str) {
    done(key);
    set_attr(button, "disabled", None);
}

fn buy(root: &Element, button: &Element) {
    let Some(key) = begin(button) else { return };
    let (root, button) = (root.clone(), button.clone());
    spawn_local(async move {
        let body = json!({ "itemId": key });
        match api::send::<Value>("POST", "/api/shop/purchase", &body).await {
            Ok(_) => {
                toast::success(attr(&button, "data-done"));
                redraw(&root, &key).await;
            }
            Err(refused) => {
                toast::error(refused.message.unwrap_or_else(|| attr(&button, "data-failed")));
                open(&button, &key);
            }
        }
    });
}

fn equip(root: &Element, button: &Element) {
    let Some(key) = begin(button) else { return };
    let (root, button) = (root.clone(), button.clone());
    spawn_local(async move {
        let body = json!({ "itemId": key, "equipped": attr(&button, "data-on") == "true" });
        match api::send::<Value>("POST", "/api/shop/equip", &body).await {
            Ok(_) => {
                redraw(&root, &key).await;
            }
            Err(_) => {
                toast::error(attr(&button, "data-failed"));
                open(&button, &key);
            }
        }
    });
}

fn listing(root: &Element, button: &Element) {
    let Some(key) = begin(button) else { return };
    let (root, button) = (root.clone(), button.clone());
    spawn_local(async move {
        let path = format!("/api/market/listings/{key}/buy");
        match api::act::<Value>("POST", &path).await {
            // Flagged for review: no coins moved, and the listing is not to be asked for again.
            Ok(answer) if answer["status"] == "HELD" => {
                let said = answer["message"].as_str().map(str::to_owned);
                toast::info(said.unwrap_or_else(|| attr(&button, "data-held")));
                done(&key);
                set_attr(&button, "disabled", None);
            }
            Ok(_) => {
                toast::success(attr(&button, "data-done"));
                redraw(&root, &key).await;
            }
            Err(refused) => {
                toast::error(refused.message.unwrap_or_else(|| attr(&button, "data-failed")));
                open(&button, &key);
            }
        }
    });
}

/// A card bought, a listing taken back, or a trade answered. A refusal is a code, and the page has its words.
/// A refused trade is drawn again too: the offer may be gone.
fn card(root: &Element, button: &Element, path: &'static str, field: &'static str, redraw_refused: bool) {
    let Some(key) = begin(button) else { return };
    let (root, button) = (root.clone(), button.clone());
    spawn_local(async move {
        let text = json!({ field: key }).to_string();
        let headers = [("content-type", "application/json")];
        let answer = api::raw("POST", path, Some(text.into()), &headers, Some(15_000)).await;
        match answer {
            Ok(answer) if answer.ok() => {
                toast::success(attr(&button, "data-done"));
                redraw(&root, &key).await;
            }
            answer => {
                let answered = answer.ok().map(|a| a.body);
                let code = answered.as_ref().and_then(|body| body["error"].as_str()).unwrap_or_default();
                let words = all::<Element>(&root, "[data-refusals] li");
                let of = |code: &str| words.iter().find(|li| attr(li, "data-code") == code);
                toast::error(of(code).or_else(|| of("")).and_then(|li| li.text_content()).unwrap_or_default());
                if redraw_refused && answered.is_some() {
                    redraw(&root, &key).await;
                } else {
                    open(&button, &key);
                }
            }
        }
    });
}

/// Stripe's checkout or its billing portal, through better-auth. Every plan stays shut while one is opening.
fn billing(root: &Element, button: &Element) {
    let buttons = all::<Element>(root, "[data-act=plan], [data-act=portal]");
    for b in &buttons {
        set_attr(b, "disabled", Some(""));
    }
    let failed = find::<Element>(root, "[data-live]").map(|l| attr(&l, "data-billing-failed")).unwrap_or_default();
    let back = "/games/membership";
    let (path, body) = match button.get_attribute("data-plan") {
        Some(plan) => (
            "/api/auth/subscription/upgrade",
            json!({ "plan": plan, "successUrl": format!("{back}?status=success"), "cancelUrl": format!("{back}?status=cancelled") }),
        ),
        None => ("/api/auth/subscription/billing-portal", json!({ "returnUrl": back })),
    };
    spawn_local(async move {
        let answer = api::send::<Value>("POST", path, &body).await;
        match answer {
            Ok(answer) if answer["url"].as_str().is_some() => {
                let _ = window().location().set_href(answer["url"].as_str().unwrap_or_default());
            }
            answer => {
                toast::error(answer.err().and_then(|e| e.message).unwrap_or(failed));
                for b in &buttons {
                    set_attr(b, "disabled", None);
                }
            }
        }
    });
}

fn follow(button: &Element) {
    set_attr(button, "disabled", Some(""));
    let button = button.clone();
    spawn_local(async move {
        let on = attr(&button, "aria-pressed") == "true";
        let path = format!("/api/games/{}/follow", attr(&button, "data-game"));
        match api::act::<Value>(if on { "DELETE" } else { "PUT" }, &path).await {
            Ok(state) => {
                let on = state["following"] == true;
                set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
                for bell in all::<Element>(&button, "[data-bell]") {
                    set_attr(&bell, "hidden", ((attr(&bell, "data-bell") == "on") != on).then_some(""));
                }
                if let Some(label) = find::<HtmlElement>(&button, "[data-label]") {
                    label.set_text_content(Some(&attr(&button, if on { "data-on" } else { "data-off" })));
                }
                if let Ok(Some(count)) = document().query_selector("[data-followers]") {
                    let n = state["followers"].as_i64().unwrap_or_default().to_string();
                    count.set_text_content(Some(&attr(&count, "data-followers").replace("{{n}}", &n)));
                }
            }
            Err(_) => {
                toast::error(attr(&button, "data-failed"));
            }
        }
        set_attr(&button, "disabled", None);
    });
}

/// The next notes, as the server draws them from the cursor.
fn more(root: &Element, button: &Element) {
    let label = button.text_content().unwrap_or_default();
    set_attr(button, "disabled", Some(""));
    button.set_text_content(Some(&attr(button, "data-loading")));
    let (root, button) = (root.clone(), button.clone());
    spawn_local(async move {
        let cursor = String::from(js_sys::encode_uri_component(&attr(&button, "data-cursor")));
        let path = window().location().pathname().unwrap_or_default();
        let page = served(&format!("{path}?cursor={cursor}")).await;
        let notes = page.as_ref().and_then(|p| p.query_selector(".stm-updates").ok().flatten());
        let (Some(notes), Some(list)) = (notes, find::<Element>(&root, ".stm-updates")) else {
            toast::error(attr(&button, "data-failed"));
            button.set_text_content(Some(&label));
            set_attr(&button, "disabled", None);
            return;
        };
        for note in all::<Element>(&notes, ".stm-update") {
            if find::<Element>(&list, &format!("[data-id=\"{}\"]", attr(&note, "data-id"))).is_none() {
                let _ = list.append_child(&note);
            }
        }
        let next = page.and_then(|p| p.query_selector("[data-act=more]").ok().flatten());
        match next {
            Some(next) => {
                set_attr(&button, "data-cursor", Some(&attr(&next, "data-cursor")));
                button.set_text_content(Some(&label));
                set_attr(&button, "disabled", None);
            }
            None => button.remove(),
        }
    });
}
