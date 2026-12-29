//! What is pressed on the Daily tab, the Membership tab and a storefront.

use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Element;

use super::{State, load, part, pause};
use crate::address::segment;
use crate::browser::dom::{all, esc, find, set_attr};
use crate::browser::{api, document, window};
use crate::calc::store::coins;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

fn value(element: &Element, selector: &str) -> String {
    let found = element.query_selector(selector).ok().flatten();
    let field = found.and_then(|f| js_sys::Reflect::get(&f, &JsValue::from_str("value")).ok());
    field.and_then(|v| v.as_string()).unwrap_or_default().trim().to_owned()
}

fn said(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// Draws the drawer again as it is now.
async fn again(root: &Element, state: &State) {
    let query = part::<Element>(root, ".store-body").map(|b| said(&b, "data-query")).unwrap_or_default();
    load(root, state, &query).await;
    bundle(root, state);
}

/// The clock of the daily set, and the address bar of a finished checkout.
pub(super) fn attach(root: &Element, state: &State) {
    if let Ok(href) = window().location().href()
        && href.contains("status=")
    {
        let kept = if href.contains("tab=membership") { "?tab=membership" } else { "?" };
        let at = window().location().pathname().unwrap_or_default();
        let _ = window().history().and_then(|h| {
            h.replace_state_with_url(&h.state().unwrap_or(JsValue::NULL), "", Some(&[&at, kept].concat()))
        });
    }
    if part::<Element>(root, ".store-clock__time").is_none() {
        return;
    }
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        let day = 86_400_000.0;
        let mut today = (js_sys::Date::now() / day).floor();
        while let Some(clock) = part::<Element>(&root, ".store-clock__time") {
            let now = js_sys::Date::now();
            let left = ((day - now.rem_euclid(day)) / 1000.0) as i64;
            clock.set_text_content(Some(&format!("{:02}:{:02}:{:02}", left / 3600, left / 60 % 60, left % 60)));
            if (now / day).floor() > today {
                today = (now / day).floor();
                state.borrow_mut().bundle.clear();
                again(&root, &state).await;
            }
            pause(1000).await;
        }
    });
}

/// Fills the three bays from the picked tiles and prices them.
fn bundle(root: &Element, state: &State) {
    let Some(holder) = part::<Element>(root, ".store-bundle") else { return };
    let size: usize = said(&holder, "data-size").parse().unwrap_or(3);
    let pct: i64 = said(&holder, "data-pct").parse().unwrap_or(0);
    let picked = state.borrow().bundle.clone();
    let tiles: Vec<Element> =
        picked.iter().filter_map(|id| part::<Element>(root, &format!(r#".store-daily[data-item="{id}"]"#))).collect();
    for (n, bay) in all::<Element>(&holder, ".store-bay").iter().enumerate() {
        match tiles.get(n) {
            Some(tile) => {
                let good = find::<Element>(tile, ".store-good").map(|g| g.inner_html()).unwrap_or_default();
                bay.set_inner_html(&good);
                set_attr(bay, "disabled", None);
                set_attr(bay, "aria-label", Some(&said(tile, "data-name")));
                set_attr(bay, "data-id", Some(&said(tile, "data-item")));
            }
            None => {
                bay.set_inner_html(&format!(r#"<span aria-hidden="true">{}</span>"#, n + 1));
                set_attr(bay, "disabled", Some(""));
                set_attr(bay, "aria-label", None);
            }
        }
    }
    for button in all::<Element>(root, ".store-bundle-add") {
        let Some(tile) = button.closest(".store-daily").ok().flatten() else { continue };
        let on = picked.contains(&said(&tile, "data-item"));
        if (button.get_attribute("aria-pressed").as_deref() == Some("true")) != on {
            set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
            if let Some(label) = find::<Element>(&button, "[data-slot='button-label']") {
                let other = said(&button, "data-other");
                set_attr(&button, "data-other", label.text_content().as_deref());
                label.set_text_content(Some(&other));
            }
        }
        set_attr(&button, "disabled", (!on && picked.len() >= size).then_some(""));
    }
    let full = tiles.len() == size;
    let list: i64 = tiles.iter().filter_map(|t| said(t, "data-price").parse::<i64>().ok()).sum();
    let price = list * (100 - pct) / 100;
    let locale = document().document_element().map(|h| said(&h, "lang")).unwrap_or_default();
    if let Some(line) = find::<Element>(&holder, ".store-bundle__said") {
        if tiles.is_empty() {
            line.set_text_content(Some(&said(&line, "data-none")));
        } else {
            let mut text = esc(&said(&line, "data-some")
                .replace("{{n}}", &tiles.len().to_string())
                .replace("{{size}}", &size.to_string()));
            if full {
                text += &format!(" · <s>{}</s> <b>{}</b>", coins(&locale, list), coins(&locale, price));
            }
            line.set_inner_html(&text);
        }
    }
    if let Some(buy) = find::<Element>(&holder, "[data-daily='bundle']") {
        set_attr(&buy, "disabled", (!full).then_some(""));
        let words = said(
            &buy,
            if !full {
                "data-empty"
            } else if price == 1 {
                "data-one"
            } else {
                "data-many"
            },
        );
        buy.set_text_content(Some(&words.replace("{{price}}", &coins(&locale, price))));
    }
}

/// True when the press was one of these rooms'.
pub(super) fn clicked(root: &Element, state: &State, target: &Element) -> bool {
    let near = |selector: &str| target.closest(selector).ok().flatten();
    if let Some(button) = near("[data-daily]") {
        daily(root, state, &button);
    } else if let Some(button) = near("[data-plan], [data-portal]") {
        billing(root, &button);
    } else if let Some(button) = near("[data-dismiss]") {
        if let Ok(Some(status)) = button.closest(".store-status") {
            status.remove();
        }
    } else if let Some(button) = near("[data-shelf]") {
        shelf(root, state, &button);
    } else {
        return false;
    }
    true
}

fn daily(root: &Element, state: &State, button: &Element) {
    let t = use_t("f-economy-plus");
    let what = said(button, "data-daily");
    let tile = button.closest(".store-daily").ok().flatten();
    let id = tile.as_ref().map(|t| said(t, "data-item")).unwrap_or_default();
    let look = button.closest("[data-look]").ok().flatten().map(|l| said(&l, "data-look")).unwrap_or_default();
    match what.as_str() {
        "pick" => {
            {
                let mut machine = state.borrow_mut();
                match machine.bundle.iter().position(|i| *i == id) {
                    Some(at) => {
                        machine.bundle.remove(at);
                    }
                    None => machine.bundle.push(id),
                }
                machine.bundle_key.clear();
            }
            bundle(root, state);
        }
        "drop" => {
            let id = said(button, "data-id");
            state.borrow_mut().bundle.retain(|i| *i != id);
            state.borrow_mut().bundle_key.clear();
            bundle(root, state);
        }
        "buy" => {
            set_attr(button, "disabled", Some(""));
            let name = tile.map(|t| said(&t, "data-name")).unwrap_or_default();
            let (root, state) = (root.clone(), state.clone());
            spawn_local(async move {
                match api::send::<Value>("POST", "/api/shop/purchase", &json!({ "itemId": id })).await {
                    Ok(_) => {
                        toast::success(t.with("daily-bought-item", "Bought {{name}}", &[("name", &name)]));
                        state.borrow_mut().bundle.retain(|i| *i != id);
                    }
                    Err(refused) if refused.status == 409 => {
                        toast::error(t.s("daily-err-owned", "You already own this item"));
                    }
                    Err(refused) if refused.status == 400 => {
                        toast::error(t.s("daily-err-coins", "Not enough coins"));
                    }
                    Err(_) => {
                        toast::error(t.s("daily-err-generic", "Purchase failed"));
                    }
                }
                again(&root, &state).await;
            });
        }
        "bundle" => {
            set_attr(button, "disabled", Some(""));
            let ids = state.borrow().bundle.clone();
            // The same key for a second try of the same bundle, so it is never charged twice.
            if state.borrow().bundle_key.is_empty() {
                let key = format!("{:x}-{:x}", js_sys::Date::now() as u64, (js_sys::Math::random() * 1e15) as u64);
                state.borrow_mut().bundle_key = key;
            }
            let key = state.borrow().bundle_key.clone();
            let (root, state) = (root.clone(), state.clone());
            spawn_local(async move {
                let body = JsValue::from_str(&json!({ "itemIds": ids }).to_string());
                let headers = [("content-type", "application/json"), ("idempotency-key", key.as_str())];
                let answer = api::raw("POST", "/api/shop/bundle", Some(body), &headers, Some(20_000)).await;
                match answer {
                    Ok(answer) if answer.ok() => {
                        toast::success(t.s("bundle-bought-done", "Bundle bought"));
                        state.borrow_mut().bundle.clear();
                        state.borrow_mut().bundle_key.clear();
                    }
                    Ok(answer) => {
                        state.borrow_mut().bundle_key.clear();
                        let code = answer.body["code"].as_str().or(answer.body["error"].as_str()).unwrap_or_default();
                        toast::error(match code {
                            "INSUFFICIENT_COINS" => t.s("daily-err-coins", "Not enough coins"),
                            "ALREADY_OWNED" | "ALREADY_PURCHASED" => {
                                t.s("bundle-err-owned", "You already own one of those items.")
                            }
                            "INVALID_BUNDLE" => t.s("bundle-err-invalid", "Those items aren't in today's bundle."),
                            _ => t.s("bundle-err-generic", "Couldn't buy that bundle"),
                        });
                    }
                    Err(_) => {
                        toast::error(t.s("bundle-err-generic", "Couldn't buy that bundle"));
                    }
                }
                again(&root, &state).await;
            });
        }
        "apply" => {
            set_attr(button, "disabled", Some(""));
            let (root, state) = (root.clone(), state.clone());
            spawn_local(async move {
                let path = format!("/api/shop/loadouts/{}/apply", segment(&look));
                match api::act::<Value>("POST", &path).await {
                    Ok(answer) => {
                        let skipped = answer["skipped"].as_i64().unwrap_or(0);
                        toast::success(if skipped > 0 {
                            t.with(
                                "lo-applied-skipped",
                                "Loadout applied ({{skipped}} item(s) no longer owned were skipped)",
                                &[("skipped", &skipped)],
                            )
                            .into_owned()
                        } else {
                            t.s("lo-applied", "Loadout applied").to_owned()
                        });
                    }
                    Err(refused) if refused.message.as_deref() == Some("NOTHING_OWNED") => {
                        toast::error(t.s("lo-err-nothing-owned", "You no longer own any item in that loadout."));
                    }
                    Err(_) => {
                        toast::error(t.s("lo-err-apply", "Couldn't apply that loadout"));
                    }
                }
                again(&root, &state).await;
            });
        }
        "forget" => {
            set_attr(button, "disabled", Some(""));
            let (root, state) = (root.clone(), state.clone());
            spawn_local(async move {
                let path = format!("/api/shop/loadouts/{}", segment(&look));
                if api::act::<Value>("DELETE", &path).await.is_err() {
                    toast::error(t.s("lo-err-delete", "Couldn't delete that loadout"));
                }
                again(&root, &state).await;
            });
        }
        _ => {}
    }
}

/// Saves the look being worn.
pub(super) fn save(root: &Element, state: &State, form: &Element) {
    let name = value(form, "input");
    if name.is_empty() {
        return;
    }
    let (root, state) = (root.clone(), state.clone());
    spawn_local(async move {
        let t = use_t("f-economy-plus");
        match api::send::<Value>("POST", "/api/shop/loadouts", &json!({ "name": name })).await {
            Ok(_) => {
                toast::success(t.s("lo-saved", "Loadout saved"));
                again(&root, &state).await;
            }
            Err(refused) => {
                toast::error(match refused.message.as_deref() {
                    Some("NOTHING_EQUIPPED") => t.s("lo-err-empty", "Equip something first, then save your look."),
                    Some("TOO_MANY") => t.s("lo-err-many", "You have reached the loadout limit."),
                    _ => t.s("lo-err-generic", "Couldn't save that loadout"),
                });
            }
        }
    });
}

/// Subscribe or the billing portal: Stripe's own pages, through better-auth.
fn billing(root: &Element, button: &Element) {
    let buttons = all::<Element>(root, "[data-plan], [data-portal]");
    for b in &buttons {
        set_attr(b, "disabled", Some(""));
    }
    let failed = part::<Element>(root, ".store-floor").map(|f| said(&f, "data-failed")).unwrap_or_default();
    let back = window().location().pathname().unwrap_or_default() + "?tab=membership";
    let (path, body) = match button.get_attribute("data-plan") {
        Some(plan) => (
            "/api/auth/subscription/upgrade",
            json!({ "plan": plan, "successUrl": format!("{back}&status=success"), "cancelUrl": format!("{back}&status=cancelled") }),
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

fn words(root: &Element, name: &str) -> String {
    let span = part::<web_sys::HtmlTemplateElement>(root, "template.store-words")
        .and_then(|t| t.content().first_element_child());
    span.map(|s| said(&s, name)).unwrap_or_default()
}

/// Asks before something that cannot be taken back, then does it.
fn confirm(root: &Element, title: &str, about: &str, yes: &str, run: impl Fn() + 'static) {
    let button = |act: &str, variant: &str, class: &str, label: &str| {
        format!(
            r#"<button type="button" data-slot="button" data-variant="{variant}" class="{class}" data-answer="{act}">{}</button>"#,
            esc(label)
        )
    };
    let html = format!(
        r#"<div class="store-head"><h2 data-dialog-title class="t-heading">{}</h2><p data-dialog-description class="t-body">{}</p></div><div class="store-daily__actions">{}{}</div>"#,
        esc(title),
        esc(about),
        button("no", "default", Variant::Default.class(Size::Default), &words(root, "data-cancel")),
        button("yes", "primary", Variant::Primary.class(Size::Default), yes),
    );
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_MD), &html, || {}) else { return };
    let shown = dialog.clone();
    dialog.on("click", move |_, event| {
        let pressed = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let Some(answer) = pressed.and_then(|p| p.closest("[data-answer]").ok().flatten()) else { return };
        shown.close();
        if said(&answer, "data-answer") == "yes" {
            run();
        }
    });
}

fn shelf(root: &Element, state: &State, button: &Element) {
    let what = said(button, "data-shelf");
    if what == "new" {
        return new_product(root, state);
    }
    let Some(tile) = button.closest("[data-product]").ok().flatten() else { return };
    let path = format!("/api/storefront/products/{}", segment(&said(&tile, "data-product")));
    let (root2, state2, button) = (root.clone(), state.clone(), button.clone());
    match what.as_str() {
        "flip" => {
            set_attr(&button, "disabled", Some(""));
            let active = said(&tile, "data-active") != "true";
            spawn_local(async move {
                if api::send::<Value>("PATCH", &path, &json!({ "active": active })).await.is_err() {
                    toast::error(words(&root2, "data-update-failed"));
                }
                again(&root2, &state2).await;
            });
        }
        "delete" => {
            let ask = said(&tile, "data-delete-ask");
            confirm(root, &ask, &words(root, "data-delete-about"), &words(root, "data-delete"), move || {
                let (path, root, state) = (path.clone(), root2.clone(), state2.clone());
                spawn_local(async move {
                    if api::act::<Value>("DELETE", &path).await.is_err() {
                        toast::error(words(&root, "data-delete-failed"));
                    }
                    again(&root, &state).await;
                });
            });
        }
        "buy" => {
            let price: i64 = said(&tile, "data-price").parse().unwrap_or(0);
            let bought = said(&tile, "data-bought");
            confirm(
                root,
                &said(&tile, "data-ask"),
                &said(&tile, "data-about"),
                &said(&tile, "data-confirm"),
                move || {
                    let (path, root, state, bought) = (path.clone(), root2.clone(), state2.clone(), bought.clone());
                    set_attr(&button, "disabled", Some(""));
                    spawn_local(async move {
                        // The price confirmed: the server refuses (409) rather than charge one changed since.
                        let body = json!({ "expectedPrice": price });
                        match api::send::<Value>("POST", &format!("{path}/buy"), &body).await {
                            Ok(_) => {
                                toast::success(bought);
                            }
                            Err(refused) => {
                                toast::error(refused.message.unwrap_or_else(|| words(&root, "data-buy-failed")));
                            }
                        }
                        again(&root, &state).await;
                    });
                },
            );
        }
        _ => {}
    }
}

fn new_product(root: &Element, state: &State) {
    let Some(html) = part::<Element>(root, "template.store-new").map(|t| t.inner_html()) else { return };
    let mut look = Look::new(dialog::SM_MD);
    look.fullscreen = true;
    let Some(dialog) = Dialog::open(look, &html, || {}) else { return };
    let (root, state, shown) = (root.clone(), state.clone(), dialog.clone());
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let title = value(content, "[name=title]");
        let price = value(content, "[name=price]").parse::<i64>().unwrap_or(0);
        if title.chars().count() < 2 || price <= 0 {
            return;
        }
        let mut body = json!({ "title": title, "price": price });
        for name in ["description", "deliverable"] {
            let text = value(content, &format!("[name={name}]"));
            if !text.is_empty() {
                body[name] = Value::String(text);
            }
        }
        let submit = find::<Element>(content, "button[type=submit]");
        let error = find::<Element>(content, ".store-error");
        if let Some(submit) = &submit {
            set_attr(submit, "disabled", Some(""));
        }
        let (root, state, shown) = (root.clone(), state.clone(), shown.clone());
        spawn_local(async move {
            match api::send::<Value>("POST", "/api/storefront/products", &body).await {
                Ok(_) => {
                    shown.close();
                    again(&root, &state).await;
                }
                Err(refused) => {
                    if let Some(error) = error {
                        let text = refused.message.unwrap_or_else(|| words(&root, "data-create-failed"));
                        error.set_text_content(Some(&text));
                        set_attr(&error, "hidden", None);
                    }
                    if let Some(submit) = submit {
                        set_attr(&submit, "disabled", None);
                    }
                }
            }
        });
    });
}
