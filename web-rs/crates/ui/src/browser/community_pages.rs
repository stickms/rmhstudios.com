//! What is pressed on a Community Hub, a discussion, a player's profile, the points shop and the membership plans
//! (`pages/games_hub.rs`, `games_profile.rs`, `games_shop.rs`). Each call is the one React makes; where React reads its
//! page again, the page is read again here and put where this one was, so the reader keeps their place and the toast.

use std::cell::RefCell;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::dom::{self, Listener, all, find, set_attr};
use super::{ago, api, compose::field, lazy, listen, page_locale, stay};
use crate::calc::store::coins;
use crate::i18n::use_t;
use crate::islands::toast;

thread_local! {
    /// The suggestion lists' listeners, which go with the fields they are on.
    static FIELDS: RefCell<Vec<Listener>> = RefCell::default();
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-hubpage]") else { return };
    wire(&root);
    checkout(&root);
    let at = root.clone();
    listen(&root, "click", false, move |event| click(&at, &event));
    let at = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        if let Some(form) = target(&event) {
            submit(&at, form);
        }
    });
    listen(&root, "input", false, move |event| {
        if let Some(area) = target(&event).and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) {
            words_needed(&area);
        }
    });
    listen(&root, "change", false, move |event| {
        if let Some(form) = target(&event).and_then(|t| t.closest("form[data-showcase]").ok().flatten()) {
            ticked(&form);
        }
    });
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn wire(root: &Element) {
    let fields = all::<HtmlTextAreaElement>(root, "textarea[data-mentions]").into_iter().flat_map(|area| {
        let held = area.clone();
        let typed = Box::new(move |value: String| {
            if held.value() != value {
                held.set_value(&value);
            }
            words_needed(&held);
        });
        field::attach_mentions(&area, typed)
    });
    let fields: Vec<Listener> = fields.collect();
    FIELDS.with_borrow_mut(|held| *held = fields);
}

/// A reply of blanks is not sent (`disabled={reply.trim().length === 0}`).
fn words_needed(area: &HtmlTextAreaElement) {
    let button = area.closest("form").ok().flatten().and_then(|form| find::<Element>(&form, "[data-needs-words]"));
    if let Some(button) = button {
        set_attr(&button, "disabled", area.value().trim().is_empty().then_some(""));
    }
}

fn here() -> String {
    let location = window().location();
    [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat()
}

/// The page as it is now, in place of the one shown (`router.invalidate()`).
async fn again(root: &Element) {
    let fresh = dom::served(&here()).await.and_then(|page| page.query_selector("[data-hubpage]").ok().flatten());
    let Some(fresh) = fresh else {
        let _ = window().location().reload();
        return;
    };
    for name in ["style", "data-look-bg"] {
        set_attr(root, name, fresh.get_attribute(name).as_deref());
    }
    root.set_inner_html(&fresh.inner_html());
    wire(root);
    ago::tell();
}

/// What to say for a hub refusal (`hub-errors.ts`).
fn refusal(code: Option<&str>) -> &'static str {
    let t = use_t("games-hub");
    match code {
        Some("BAD_INPUT") => t.s("steam-hub-err-input", "Check the title and text, then try again."),
        Some("RATE_LIMITED") => t.s("steam-hub-err-rate", "You are posting too fast. Try again later."),
        Some("LOCKED") => t.s("steam-hub-err-locked", "This discussion is locked."),
        Some("BANNED") => t.s("steam-hub-err-banned", "Your account cannot post right now."),
        Some("FORBIDDEN") => t.s("steam-hub-err-forbidden", "You cannot do that."),
        Some("NOT_FOUND") => t.s("steam-hub-err-gone", "That discussion no longer exists."),
        _ => t.s("steam-hub-err", "Something went wrong. Try again."),
    }
}

/// One press at a time: whether `on` was free, and is now held.
fn hold(on: &Element) -> bool {
    if on.has_attribute("data-busy") {
        return false;
    }
    set_attr(on, "data-busy", Some(""));
    set_attr(on, "aria-busy", Some("true"));
    true
}

fn free(on: &Element) {
    set_attr(on, "data-busy", None);
    set_attr(on, "aria-busy", None);
}

fn click(root: &Element, event: &Event) {
    let Some(target) = target(event) else { return };
    let Ok(Some(button)) = target.closest("button") else { return };
    let said = |name: &str| button.get_attribute(name);
    if let Some(id) = said("data-open") {
        swap(root, &button, &id, true);
    } else if let Some(id) = said("data-close") {
        let opener = find::<Element>(root, &format!("[data-open='{id}']"));
        if let Some(opener) = opener {
            swap(root, &opener, &id, false);
        }
    } else if let Some(entity) = said("data-report") {
        let entity =
            ["game-thread", "game-thread-post", "game-guide", "game-review"].into_iter().find(|e| *e == entity);
        if let (Some(entity), Some(id)) = (entity, said("data-id")) {
            super::fetch(lazy::report(entity, id));
        }
    } else if let Some(token) = said("data-emote") {
        let area = button.closest("form").ok().flatten().and_then(|f| find::<HtmlTextAreaElement>(&f, "textarea"));
        if let Some(area) = area {
            let held = area.value();
            area.set_value(&if held.is_empty() { token } else { [&held, " ", &token].concat() });
            words_needed(&area);
        }
    } else if let Some(kind) = said("data-delete") {
        if let Some(id) = said("data-id") {
            delete(root.clone(), button.clone(), kind, id);
        }
    } else if let Some(action) = said("data-mod") {
        let thread = root.get_attribute("data-thread");
        if let Some(thread) = thread
            && hold(&button)
        {
            let (root, button) = (root.clone(), button.clone());
            spawn_local(async move {
                let body = json!({ "threadId": thread, "action": action });
                match api::send::<Value>("POST", "/api/games/hub/moderate", &body).await {
                    Ok(_) => again(&root).await,
                    Err(refused) => {
                        toast::error(refusal(refused.message.as_deref()));
                        free(&button);
                    }
                }
            });
        }
    } else if said("data-mute").is_some() {
        mute(root, button.clone());
    } else if said("data-reset").is_some() {
        if let Ok(Some(form)) = button.closest("form") {
            save_showcase(root.clone(), form, Vec::new(), Vec::new());
        }
    } else if let Some(kind) = said("data-kind") {
        for key in all::<Element>(root, "button[data-kind]") {
            let on = key.get_attribute("data-kind").as_deref() == Some(&kind);
            set_attr(&key, "aria-pressed", Some(if on { "true" } else { "false" }));
        }
        for shelf in all::<Element>(root, "[data-shelf]") {
            let on = shelf.get_attribute("data-shelf").as_deref() == Some(&kind);
            set_attr(&shelf, "hidden", (!on).then_some(""));
        }
    } else if said("data-buy").is_some() {
        buy(root.clone(), button.clone());
    } else if said("data-equip").is_some() {
        equip(button.clone());
    } else if said("data-plan").is_some() || said("data-portal").is_some() {
        billing(root, said("data-plan"));
    }
}

/// The form `id` in place of the button that opens it, or the button back.
fn swap(root: &Element, opener: &Element, id: &str, open: bool) {
    set_attr(opener, "hidden", open.then_some(""));
    if let Some(form) = find::<Element>(root, &["#", id].concat()) {
        set_attr(&form, "hidden", (!open).then_some(""));
    }
}

fn delete(root: Element, button: Element, kind: String, id: String) {
    if !hold(&button) {
        return;
    }
    let game = root.get_attribute("data-game");
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/games/hub/delete", &json!({ "kind": kind, "id": id })).await {
            Ok(_) => {
                toast::success(use_t("games-hub").s("steam-hub-deleted", "Deleted."));
                match game.filter(|_| kind == "thread") {
                    Some(game) => stay::go(&["/games/hub/", &crate::address::segment(&game)].concat()),
                    None => again(&root).await,
                }
            }
            Err(refused) => {
                toast::error(refusal(refused.message.as_deref()));
                free(&button);
            }
        }
    });
}

fn value(form: &Element, name: &str) -> String {
    let selector = format!("[name='{name}']");
    let Some(field) = find::<Element>(form, &selector) else { return String::new() };
    match field.dyn_into::<HtmlInputElement>() {
        Ok(input) => input.value(),
        Err(field) => match field.dyn_into::<HtmlTextAreaElement>() {
            Ok(area) => area.value(),
            Err(field) => field.dyn_into::<HtmlSelectElement>().map(|s| s.value()).unwrap_or_default(),
        },
    }
}

fn submit(root: &Element, form: Element) {
    if form.has_attribute("data-showcase") {
        let ticked = |name: &str| {
            all::<HtmlInputElement>(&form, &format!("input[name='{name}']"))
                .into_iter()
                .filter(HtmlInputElement::checked)
                .map(|input| input.value())
                .collect()
        };
        let (achievements, badges) = (ticked("achievements"), ticked("badges"));
        return save_showcase(root.clone(), form, achievements, badges);
    }
    if !hold(&form) {
        return;
    }
    let root = root.clone();
    spawn_local(async move {
        let t = use_t("games-hub");
        if let Some(game) = form.get_attribute("data-new") {
            let body = json!({ "gameId": game, "title": value(&form, "title"), "body": value(&form, "body") });
            match api::send::<Value>("POST", "/api/games/hub/thread", &body).await {
                Ok(made) => match made["id"].as_str() {
                    Some(id) => {
                        let to = ["/games/hub/", &crate::address::segment(&game), "/t/", &crate::address::segment(id)];
                        return stay::go(&to.concat());
                    }
                    None => {
                        toast::error(refusal(None));
                    }
                },
                Err(refused) => {
                    toast::error(refusal(refused.message.as_deref()));
                }
            }
        } else if let Some(thread) = form.get_attribute("data-reply") {
            let body = json!({ "threadId": thread, "body": value(&form, "body") });
            match api::send::<Value>("POST", "/api/games/hub/post", &body).await {
                Ok(_) => return again(&root).await,
                Err(refused) => {
                    toast::error(refusal(refused.message.as_deref()));
                }
            }
        } else if form.has_attribute("data-look") {
            let chosen = |name| Some(value(&form, name)).filter(|v| !v.is_empty());
            let body = json!({ "background": chosen("background"), "frame": chosen("frame") });
            match api::send::<Value>("POST", "/api/games/customize", &body).await {
                Ok(_) => {
                    toast::success(t.s("steam-look-saved", "Profile look saved."));
                    return again(&root).await;
                }
                Err(_) => {
                    toast::error(t.s("steam-look-err", "Could not save your profile look."));
                }
            }
        }
        free(&form);
    });
}

fn save_showcase(root: Element, form: Element, achievements: Vec<String>, badges: Vec<String>) {
    if !hold(&form) {
        return;
    }
    spawn_local(async move {
        let t = use_t("games-hub");
        let body = json!({ "achievements": achievements, "badges": badges });
        match api::send::<Value>("POST", "/api/games/showcase", &body).await {
            Ok(_) => {
                toast::success(t.s("steam-showcase-saved", "Showcase saved."));
                again(&root).await;
            }
            Err(_) => {
                toast::error(t.s("steam-showcase-err", "Could not save your showcase."));
                free(&form);
            }
        }
    });
}

/// No more than the limit can be ticked, and each legend counts its own.
fn ticked(form: &Element) {
    let max = form.get_attribute("data-showcase").and_then(|m| m.parse::<usize>().ok()).unwrap_or_default();
    for set in all::<Element>(form, "fieldset") {
        let boxes = all::<HtmlInputElement>(&set, "input");
        let count = boxes.iter().filter(|b| b.checked()).count();
        for input in &boxes {
            input.set_disabled(!input.checked() && count >= max);
        }
        if let Some(legend) = find::<Element>(&set, "legend")
            && let Some(said) = legend.get_attribute("data-said")
        {
            legend.set_text_content(Some(&said.replace("%n", &count.to_string())));
        }
    }
}

const FOREVER: &str = "9999-12-31T00:00:00.000Z";

fn mute(root: &Element, button: Element) {
    let Some(thread) = root.get_attribute("data-thread") else { return };
    if !hold(&button) {
        return;
    }
    let muted = button.get_attribute("data-mute").as_deref() == Some("on");
    spawn_local(async move {
        let until = (!muted).then_some(FOREVER);
        let scope = ["game-thread:", &thread].concat();
        let body = json!({ "scopeKey": scope, "muteUntil": until });
        match api::send::<Value>("PUT", "/api/preferences/conversation", &body).await {
            Ok(_) => {
                set_attr(&button, "data-mute", Some(if muted { "off" } else { "on" }));
                for label in all::<Element>(&button, "[data-when]") {
                    let shown = label.get_attribute("data-when").as_deref() == Some(if muted { "off" } else { "on" });
                    set_attr(&label, "hidden", (!shown).then_some(""));
                }
            }
            Err(_) => {
                toast::error(use_t("thread-replies").s("error", "Could not change notifications for this thread."));
            }
        }
        free(&button);
    });
}

fn good(of: &Element) -> Option<Element> {
    of.closest("[data-id]").ok().flatten()
}

fn disable(button: &Element, yes: bool) {
    if let Some(button) = button.dyn_ref::<HtmlButtonElement>() {
        button.set_disabled(yes);
    }
}

/// The balance, and which things it no longer reaches.
fn balance(root: &Element, held: i64) {
    if let Some(shown) = find::<Element>(root, ".hp-balance") {
        if let Some(said) = shown.get_attribute("data-said") {
            set_attr(&shown, "aria-label", Some(&said.replace("%n", &held.to_string())));
        }
        if let Some(figure) = find::<Element>(&shown, "b") {
            figure.set_text_content(Some(&coins(page_locale().code, held)));
        }
    }
    for button in all::<Element>(root, "[data-buy]") {
        let price = good(&button).and_then(|g| g.get_attribute("data-price")).and_then(|p| p.parse::<i64>().ok());
        disable(&button, price.is_some_and(|price| held < price));
    }
}

fn buy(root: Element, button: Element) {
    let Some(card) = good(&button) else { return };
    let Some(id) = card.get_attribute("data-id") else { return };
    if !hold(&card) {
        return;
    }
    disable(&button, true);
    let name = card.get_attribute("data-name").unwrap_or_default();
    spawn_local(async move {
        let t = use_t("games-hub");
        match api::send::<Value>("POST", "/api/shop/purchase", &json!({ "itemId": id })).await {
            Ok(done) => {
                toast::success(t.with("steam-shop-bought", "Purchased {{name}}", &[("name", &name)]).into_owned());
                set_attr(&button, "hidden", Some(""));
                if let Some(equip) = find::<Element>(&card, "[data-equip]") {
                    set_attr(&equip, "hidden", None);
                }
                if let Some(held) = done["newBalance"].as_i64() {
                    balance(&root, held);
                }
            }
            Err(refused) => {
                let ours = || t.s("steam-shop-failed", "That purchase did not go through.").to_owned();
                toast::error(refused.message.unwrap_or_else(ours));
                disable(&button, false);
            }
        }
        free(&card);
    });
}

fn worn(button: &Element, on: bool) {
    set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    for label in all::<Element>(button, "[data-when]") {
        let shown = label.get_attribute("data-when").as_deref() == Some(if on { "on" } else { "off" });
        set_attr(&label, "hidden", (!shown).then_some(""));
    }
}

fn equip(button: Element) {
    let Some(card) = good(&button) else { return };
    let Some(id) = card.get_attribute("data-id") else { return };
    let Ok(Some(shelf)) = card.closest("[data-shelf]") else { return };
    if !hold(&card) {
        return;
    }
    let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/shop/equip", &json!({ "itemId": id, "equipped": on })).await {
            Ok(_) => {
                for other in all::<Element>(&shelf, "[data-equip]") {
                    worn(&other, false);
                }
                worn(&button, on);
            }
            Err(_) => {
                toast::error(use_t("games-hub").s("steam-shop-equip-failed", "Could not change what is equipped."));
            }
        }
        free(&card);
    });
}

/// Subscribe or the billing portal: Stripe's own pages, through better-auth (`useMembershipActions.ts`).
fn billing(root: &Element, plan: Option<String>) {
    let buttons = all::<Element>(root, "[data-plan], [data-portal]");
    if buttons.iter().any(|b| b.has_attribute("disabled")) {
        return;
    }
    for button in &buttons {
        disable(button, true);
    }
    let failed = root.get_attribute("data-failed").unwrap_or_default();
    const BACK: &str = "/games/membership";
    let (path, body) = match plan {
        Some(plan) => {
            let done = |status: &str| [BACK, "?status=", status].concat();
            let (success, cancel) = (done("success"), done("cancelled"));
            ("/api/auth/subscription/upgrade", json!({ "plan": plan, "successUrl": success, "cancelUrl": cancel }))
        }
        None => ("/api/auth/subscription/billing-portal", json!({ "returnUrl": BACK })),
    };
    spawn_local(async move {
        let answer = api::send::<Value>("POST", path, &body).await;
        match answer {
            // The buttons stay held while the page leaves.
            Ok(answer) if answer["url"].as_str().is_some() => {
                stay::go(answer["url"].as_str().unwrap_or_default());
            }
            answer => {
                toast::error(answer.err().and_then(|e| e.message).unwrap_or(failed));
                for button in &buttons {
                    disable(button, false);
                }
            }
        }
    });
}

/// A finished checkout is said once: a reload or a shared link does not say it again.
fn checkout(root: &Element) {
    if root.get_attribute("data-hubpage").as_deref() != Some("membership") {
        return;
    }
    let location = window().location();
    let Ok(url) = location.href().and_then(|href| web_sys::Url::new(&href)) else { return };
    if !url.search_params().has("status") {
        return;
    }
    url.search_params().delete("status");
    let to = [url.pathname(), url.search(), url.hash()].concat();
    let _ =
        window().history().and_then(|h| h.replace_state_with_url(&h.state().unwrap_or(JsValue::NULL), "", Some(&to)));
}
