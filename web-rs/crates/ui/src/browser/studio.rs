//! /create/personas' casting sheet, and /create/earnings' cash window and admission tickets.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use web_sys::{
    Element, Event, HtmlButtonElement, HtmlElement, HtmlFormElement, HtmlInputElement, HtmlTemplateElement,
    HtmlTextAreaElement,
};

use super::dom::{all, find, set_attr};
use super::{api, listen, page_locale};
use crate::calc::earnings::{MAX_TIERS, MIN_REDEMPTION_COINS, TIER_PRICE_MAX, TIER_PRICE_MIN, cost, whole};
use crate::calc::store::coins;

pub fn attach() {
    let Some(body) = document().body() else { return };
    if let Some(form) = find::<HtmlFormElement>(&body, "form.pc-cast") {
        casting(&body, form);
    }
    if let Some(floor) = find::<Element>(&body, "[data-earnings]") {
        earnings(floor);
    }
}

fn pressed(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

/// What is in a field, an input or a textarea.
fn value(root: &Element, name: &str) -> String {
    let selector = ["[name=", name, "]"].concat();
    let Some(field) = find::<Element>(root, &selector) else { return String::new() };
    match field.dyn_into::<HtmlInputElement>() {
        Ok(input) => input.value(),
        Err(other) => other.dyn_into::<HtmlTextAreaElement>().map(|t| t.value()).unwrap_or_default(),
    }
}

fn disable(root: &Element, selector: &str, off: bool) {
    if let Some(button) = find::<HtmlButtonElement>(root, selector) {
        button.set_disabled(off);
    }
}

fn say(root: &Element, selector: &str, words: &str) {
    if let Some(at) = find::<Element>(root, selector) {
        at.set_text_content(Some(words));
    }
}

/// The server's own words, or the line the element keeps for when there are none.
fn refusal(root: &Element, selector: &str, attribute: &str, error: api::ApiError) -> String {
    error
        .message
        .or_else(|| find::<Element>(root, selector).and_then(|at| at.get_attribute(attribute)))
        .unwrap_or_default()
}

/// The bodies are written out as types: a free-form JSON value costs the site's own download a third of a part.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Persona {
    name: String,
    system_prompt: String,
    is_public: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    tagline: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    emoji: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    greeting: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Redemption {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    months: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    amount_coins: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tier {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    name: String,
    price_coins: i64,
    perks: Vec<String>,
    sort_order: usize,
}

#[derive(Serialize)]
struct Tiers {
    tiers: Vec<Tier>,
}

#[derive(Deserialize)]
struct Saved {
    tiers: Vec<Held>,
}

#[derive(Deserialize)]
struct Held {
    id: String,
}

// ─── Casting ────────────────────────────────────────────────────────────

fn ready(form: &Element) -> bool {
    value(form, "name").trim().chars().count() >= 2 && value(form, "systemPrompt").trim().chars().count() >= 10
}

/// The headshot beside the sheet says what is written on it.
fn proof(form: &Element) {
    for shown in all::<Element>(form, "[data-show]") {
        let Some(name) = shown.get_attribute("data-show") else { continue };
        let typed = value(form, &name);
        let empty = shown.get_attribute("data-empty").unwrap_or_default();
        shown.set_text_content(Some(if typed.trim().is_empty() { &empty } else { typed.trim() }));
    }
    disable(form, "[type=submit]", !ready(form) || form.has_attribute("data-busy"));
}

fn casting(body: &HtmlElement, form: HtmlFormElement) {
    let root: Element = form.clone().into();
    let Some(open) = find::<HtmlElement>(body, "[data-new]") else { return };
    let (held, opener) = (form.clone(), open.clone());
    listen(&open, "click", false, move |_| {
        let show = held.hidden();
        held.set_hidden(!show);
        set_attr(&opener, "aria-expanded", Some(if show { "true" } else { "false" }));
        if show && let Some(name) = find::<HtmlElement>(&held, "[name=name]") {
            let _ = name.focus();
        }
    });
    let held = root.clone();
    listen(&form, "input", false, move |_| proof(&held));
    let held = root.clone();
    listen(&form, "click", false, move |event| {
        if let Some(toggle) = pressed(&event, "[data-public]") {
            let public = toggle.get_attribute("aria-pressed").as_deref() == Some("true");
            set_attr(&held, "data-private", public.then_some(""));
            set_attr(&toggle, "aria-pressed", Some(if public { "false" } else { "true" }));
        }
    });
    let body = body.clone();
    let held = form.clone();
    listen(&form, "submit", false, move |event| {
        event.prevent_default();
        if held.has_attribute("data-busy") || !ready(&held) {
            return;
        }
        let _ = held.set_attribute("data-busy", "");
        disable(&held, "[type=submit]", true);
        say(&held, ".pc-said", "");
        let typed = |name: &str| value(&held, name).trim().to_owned();
        let said = Persona {
            name: typed("name"),
            system_prompt: typed("systemPrompt"),
            is_public: !held.has_attribute("data-private"),
            tagline: typed("tagline"),
            emoji: typed("emoji"),
            greeting: typed("greeting"),
        };
        let (form, body, open) = (held.clone(), body.clone(), open.clone());
        spawn_local(async move {
            let answer = api::send::<IgnoredAny>("POST", "/api/personas", &said).await;
            let _ = form.remove_attribute("data-busy");
            match answer {
                Ok(_) => {
                    form.reset();
                    let _ = form.remove_attribute("data-private");
                    if let Some(toggle) = find::<Element>(&form, "[data-public]") {
                        set_attr(&toggle, "aria-pressed", Some("true"));
                    }
                    proof(&form);
                    form.set_hidden(true);
                    set_attr(&open, "aria-expanded", Some("false"));
                    let _ = open.focus();
                    // The list's own order control asks for the list again.
                    if let (Some(sort), Ok(changed)) = (find::<Element>(&body, ".cr-sort"), Event::new("change")) {
                        let _ = sort.dispatch_event(&changed);
                    }
                }
                Err(error) => {
                    let words = refusal(&form, ".pc-said", "data-fallback", error);
                    say(&form, ".pc-said", &words);
                    proof(&form);
                }
            }
        });
    });
}

// ─── Earnings ───────────────────────────────────────────────────────────

fn grouped(n: i64) -> String {
    coins(page_locale().code, n)
}

fn kind_of(form: &Element) -> String {
    find::<HtmlInputElement>(form, "input[name=kind]:checked").map_or_else(|| "SUB_CREDIT".into(), |i| i.value())
}

fn asked(form: &Element) -> (String, String, i64, i64) {
    let tier = find::<web_sys::HtmlSelectElement>(form, "select[name=tier]").map(|s| s.value()).unwrap_or_default();
    (kind_of(form), tier, whole(&value(form, "months"), 1).clamp(1, 12), whole(&value(form, "amount"), 0))
}

/// What the chosen kind asks for, what it costs, and whether it can be asked.
fn reckon(form: &Element) {
    let (kind, tier, months, amount) = asked(form);
    for part in all::<HtmlElement>(form, "[data-for]") {
        let shown = part.get_attribute("data-for").is_some_and(|kinds| kinds.split(' ').any(|k| k == kind));
        part.set_hidden(!shown);
    }
    if let Some(note) = find::<HtmlInputElement>(form, "[name=note]") {
        let words = note.get_attribute(if kind == "PAYOUT" { "data-payout" } else { "data-merch" });
        note.set_placeholder(&words.unwrap_or_default());
    }
    let cost = cost(&kind, &tier, months, amount);
    say(form, "[data-cost]", &grouped(cost));
    let held: i64 = form.get_attribute("data-redeemable").and_then(|n| n.parse().ok()).unwrap_or(0);
    if let Some(over) = find::<HtmlElement>(form, "[data-over]") {
        over.set_hidden(cost <= held);
    }
    disable(form, "[type=submit]", cost > held || cost < MIN_REDEMPTION_COINS || form.has_attribute("data-busy"));
}

/// One press, one request: the form is marked before anything is awaited, and stays so until its answer is drawn.
fn redeem(floor: &Element, form: Element) {
    let (kind, tier, months, amount) = asked(&form);
    let held: i64 = form.get_attribute("data-redeemable").and_then(|n| n.parse().ok()).unwrap_or(0);
    let cost = cost(&kind, &tier, months, amount);
    if form.has_attribute("data-busy") || cost > held || cost < MIN_REDEMPTION_COINS {
        return;
    }
    let _ = form.set_attribute("data-busy", "");
    disable(&form, "[type=submit]", true);
    say(&form, "[data-redeem-said]", "");
    let sub = kind == "SUB_CREDIT";
    let note = Some(value(&form, "note")).filter(|note| !sub && !note.is_empty());
    let body = Redemption {
        tier: sub.then_some(tier),
        months: sub.then_some(months),
        amount_coins: (!sub).then_some(amount),
        note,
        kind,
    };
    let floor = floor.clone();
    spawn_local(async move {
        match api::send::<IgnoredAny>("POST", "/api/creator/redeem", &body).await {
            Ok(_) => {
                let done = find::<Element>(&form, "[data-redeem-said]").and_then(|at| at.get_attribute("data-done"));
                let part = floor.get_attribute("data-earnings").unwrap_or_default();
                match (api::part(&part).await, find::<Element>(&floor, "[data-money]")) {
                    (Ok(html), Some(money)) => {
                        money.set_inner_html(&html);
                        say(&money, "[data-redeem-said]", &done.unwrap_or_default());
                        if let Some(at) = find::<HtmlElement>(&money, "[data-redeem] input[name=kind]:checked") {
                            let _ = at.focus();
                        }
                    }
                    // Asked, and the figures could not be fetched: the page is loaded again rather than left stale.
                    _ => {
                        let _ = window().location().reload();
                    }
                }
            }
            Err(error) => {
                let words = refusal(&form, "[data-redeem-said]", "data-failed", error);
                let _ = form.remove_attribute("data-busy");
                reckon(&form);
                say(&form, "[data-redeem-said]", &words);
            }
        }
    });
}

fn price_of(admit: &Element) -> i64 {
    whole(&value(admit, "price"), 0)
}

/// The tickets' numbers, ranges and the two buttons under them.
fn count_tiers(form: &Element) {
    let admits = all::<Element>(form, ".bx-admit");
    let mut fit = true;
    for (at, admit) in admits.iter().enumerate() {
        say(admit, "[data-n]", &(at + 1).to_string());
        let price = price_of(admit);
        let priced = (TIER_PRICE_MIN..=TIER_PRICE_MAX).contains(&price);
        let named = !value(admit, "name").trim().is_empty();
        if let Some(range) = find::<HtmlElement>(admit, "[data-range]") {
            range.set_hidden(priced);
        }
        for (name, good) in [("price", priced), ("name", named)] {
            if let Some(field) = find::<Element>(admit, &["[name=", name, "]"].concat()) {
                set_attr(&field, "aria-invalid", (!good).then_some("true"));
            }
        }
        fit &= priced && named;
    }
    say(form, "[data-count]", &admits.len().to_string());
    if let Some(none) = find::<HtmlElement>(form, "[data-none]") {
        none.set_hidden(!admits.is_empty());
    }
    disable(form, "[data-add]", admits.len() >= MAX_TIERS);
    disable(form, "[type=submit]", !fit || admits.is_empty() || form.has_attribute("data-busy"));
}

fn add_tier(floor: &Element, form: &Element) {
    let blank = find::<HtmlTemplateElement>(floor, "template[data-blank]");
    let (Some(blank), Some(list)) = (blank, find::<Element>(form, ".bx-admits")) else { return };
    if all::<Element>(form, ".bx-admit").len() >= MAX_TIERS {
        return;
    }
    let Ok(copy) = blank.content().clone_node_with_deep(true) else { return };
    if list.append_child(&copy).is_err() {
        return;
    }
    count_tiers(form);
    if let Some(name) = list.last_element_child().and_then(|last| find::<HtmlElement>(&last, "[name=name]")) {
        let _ = name.focus();
    }
}

fn save_tiers(form: Element) {
    let admits = all::<Element>(&form, ".bx-admit");
    if form.has_attribute("data-busy") || admits.is_empty() {
        return;
    }
    let tiers = admits
        .iter()
        .enumerate()
        .map(|(at, admit)| Tier {
            id: admit.get_attribute("data-id"),
            name: value(admit, "name").trim().to_owned(),
            price_coins: price_of(admit),
            perks: all::<HtmlInputElement>(admit, "input[name=perk]:checked")
                .iter()
                .map(HtmlInputElement::value)
                .collect(),
            sort_order: at,
        })
        .collect();
    let _ = form.set_attribute("data-busy", "");
    disable(&form, "[type=submit]", true);
    say(&form, "[data-tiers-said]", "");
    spawn_local(async move {
        let answer = api::send::<Saved>("PUT", "/api/studio/tiers", &Tiers { tiers }).await;
        let _ = form.remove_attribute("data-busy");
        let words = match answer {
            Ok(saved) => {
                // The new ones have ids now: saving again changes them and makes no more.
                for (admit, tier) in admits.iter().zip(saved.tiers) {
                    set_attr(admit, "data-id", Some(&tier.id));
                }
                find::<Element>(&form, "[data-tiers-said]")
                    .and_then(|at| at.get_attribute("data-done"))
                    .unwrap_or_default()
            }
            Err(error) => refusal(&form, "[data-tiers-said]", "data-failed", error),
        };
        count_tiers(&form);
        say(&form, "[data-tiers-said]", &words);
    });
}

fn earnings(floor: Element) {
    for name in ["input", "change"] {
        listen(&floor, name, false, |event| {
            if let Some(form) = pressed(&event, "form[data-redeem]") {
                reckon(&form);
            }
            if let Some(form) = pressed(&event, "form[data-tiers]") {
                count_tiers(&form);
            }
        });
    }
    let held = floor.clone();
    listen(&floor, "click", false, move |event| {
        if pressed(&event, "[data-add]").is_some()
            && let Some(form) = pressed(&event, "form[data-tiers]")
        {
            add_tier(&held, &form);
        }
        if let Some(remove) = pressed(&event, "[data-remove]")
            && let Some(form) = pressed(&event, "form[data-tiers]")
            && let Some(admit) = remove.closest(".bx-admit").ok().flatten()
        {
            admit.remove();
            count_tiers(&form);
            if let Some(add) = find::<HtmlElement>(&form, "[data-add]") {
                let _ = add.focus();
            }
        }
    });
    let held = floor.clone();
    listen(&floor, "submit", false, move |event| {
        event.prevent_default();
        if let Some(form) = pressed(&event, "form[data-redeem]") {
            redeem(&held, form);
        } else if let Some(form) = pressed(&event, "form[data-tiers]") {
            save_tiers(form);
        }
    });
}
