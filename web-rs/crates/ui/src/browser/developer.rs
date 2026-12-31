//! /developer in the browser (`KeysManager.tsx`, `TestKeyCreator.tsx`, `KeyRestrictions.tsx`, `KeyUsage.tsx`,
//! `RecipesManager.tsx`, `BadgeSnippets.tsx`), on the markup of `pages/developer.rs`. A new or rotated key is put into
//! the page's one reveal and into nothing else; after a change a list is asked for again.

use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::api::{self, ApiError};
use super::dom::{all, esc, find, set_attr};
use super::listen;
use crate::calc::developer::{CidrProblem, LimitProblem, MAX_ALLOWED, allowlist, limit};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialogs::{Confirm, confirm, copy_fallback};
use crate::islands::toast;

/* ── What the three developer pages share ────────────────────────────────── */

pub(super) fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

/// The `[data-do]` that was pressed, and what it asks for.
pub(super) fn pressed(event: &Event) -> Option<(Element, String)> {
    let at = target(event)?.closest("[data-do]").ok()??;
    let act = at.get_attribute("data-do")?;
    Some((at, act))
}

pub(super) fn disable(element: &Element, off: bool) {
    set_attr(element, "disabled", off.then_some(""));
}

pub(super) fn hide(element: &Element, hidden: bool) {
    set_attr(element, "hidden", hidden.then_some(""));
}

pub(super) fn value(element: &Element) -> String {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        element.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value).unwrap_or_default()
    }
}

pub(super) fn set_value(element: &Element, value: &str) {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.set_value(value);
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.set_value(value);
    } else if let Some(area) = element.dyn_ref::<HtmlTextAreaElement>() {
        area.set_value(value);
    }
}

pub(super) fn named(within: &Element, name: &str) -> String {
    find::<Element>(within, &["[name=\"", name, "\"]"].concat()).map(|at| value(&at)).unwrap_or_default()
}

/// The server's sentence when it gave one, else ours.
pub(super) fn said(error: &ApiError, fallback: &str) -> String {
    match &error.message {
        Some(message) if error.status > 0 && !message.starts_with("HTTP ") => message.clone(),
        _ => fallback.to_owned(),
    }
}

/// Puts `text` on the clipboard and says so; a clipboard that refuses gets the text in a field instead.
pub(super) fn copy(button: &Element, text: String) {
    if text.is_empty() {
        return;
    }
    let write = window().navigator().clipboard().write_text(&text);
    let button = button.clone();
    spawn_local(async move {
        let t = use_t("c-ui");
        if JsFuture::from(write).await.is_err() {
            return copy_fallback(t.s("copy", "Copy"), &text);
        }
        toast::success(t.s("copied", "Copied"));
        set_attr(&button, "data-copied", Some("true"));
        set_timeout(move || set_attr(&button, "data-copied", None), Duration::from_secs(2));
    });
}

/// Draws a list again from the server, keeping the focus where it was. False when it could not be had.
pub(super) async fn redraw(list: &Element) -> bool {
    let Some(path) = list.get_attribute("data-list") else { return false };
    let Ok(html) = api::part(&path).await else { return false };
    let focused = document().active_element().filter(|at| list.contains(Some(at)));
    let key = focused.as_ref().and_then(|at| {
        let id = at.closest("[data-id]").ok().flatten().and_then(|row| row.get_attribute("data-id"))?;
        Some((id, at.get_attribute("data-key")?))
    });
    let had = focused.is_some();
    list.set_inner_html(&html);
    if had {
        let next = key.and_then(|(id, key)| {
            find::<HtmlElement>(list, &["[data-id=\"", &id, "\"] [data-key=\"", &key, "\"]"].concat())
        });
        if let Some(next) = next.or_else(|| list.dyn_ref::<HtmlElement>().cloned()) {
            if next.has_attribute("data-list") {
                let _ = next.set_attribute("tabindex", "-1");
            }
            let _ = next.focus();
        }
    }
    true
}

/* ── The keys ────────────────────────────────────────────────────────────── */

fn cidr_words(line: usize, problem: &CidrProblem) -> String {
    let t = use_t("key-restrictions");
    match problem {
        CidrProblem::OpenRange => t
            .with(
                "error-open-range",
                "Line {{line}}: a range covering every address is not a restriction. Leave the list empty to allow any address.",
                &[("line", &line)],
            )
            .into_owned(),
        CidrProblem::Prefix { min, max } => t
            .with(
                "error-prefix",
                "Line {{line}}: the prefix length must be between /{{min}} and /{{max}}.",
                &[("line", &line), ("min", min), ("max", max)],
            )
            .into_owned(),
        CidrProblem::TooMany => t
            .with(
                "error-too-many",
                "Line {{line}}: at most {{max}} addresses are allowed.",
                &[("line", &line), ("max", &MAX_ALLOWED)],
            )
            .into_owned(),
        CidrProblem::Invalid(value) => t
            .with(
                "error-invalid",
                "Line {{line}}: {{value}} is not an IPv4 or IPv6 address or range. Hostnames and wildcards are not accepted.",
                &[("line", &line), ("value", value)],
            )
            .into_owned(),
    }
}

struct Restrictions {
    cidrs: Vec<String>,
    limit: Option<u32>,
    valid: bool,
}

/// Reads both fields of `form` and says what is wrong with them.
fn restrictions(form: &Element) -> Restrictions {
    let (cidrs, problems) = allowlist(&named(form, "cidrs"));
    let max =
        find::<Element>(form, "[name=limit]").and_then(|at| at.get_attribute("data-max")?.parse().ok()).unwrap_or(120);
    let limited = limit(&named(form, "limit"), max);
    if let Some(list) = find::<Element>(form, "[data-cidr-errors]") {
        let rows: String =
            problems.iter().map(|(line, p)| ["<li>", &esc(&cidr_words(*line, p)), "</li>"].concat()).collect();
        list.set_inner_html(&rows);
        hide(&list, problems.is_empty());
    }
    if let Some(line) = find::<Element>(form, "[data-limit-error]") {
        let t = use_t("key-restrictions");
        let words = match &limited {
            Ok(_) => String::new(),
            Err(LimitProblem::NotWhole) => {
                t.s("error-limit-whole", "Enter a whole number, or leave it blank.").to_owned()
            }
            Err(LimitProblem::OutOfRange) => {
                t.with("error-limit-range", "Enter a number from 1 to {{max}}.", &[("max", &max)]).into_owned()
            }
        };
        hide(&line, words.is_empty());
        line.set_text_content(Some(&words));
    }
    for (name, bad) in [("cidrs", !problems.is_empty()), ("limit", limited.is_err())] {
        if let Some(field) = find::<Element>(form, &["[name=", name, "]"].concat()) {
            set_attr(&field, "aria-invalid", bad.then_some("true"));
        }
    }
    let valid = problems.is_empty() && limited.is_ok();
    Restrictions { cidrs, limit: limited.unwrap_or_default(), valid }
}

fn submit_of(form: &Element) -> Option<Element> {
    find(form, "button[type=submit]")
}

/// Whether a form may be sent, on its button.
fn weigh(form: &Element) {
    let Some(button) = submit_of(form) else { return };
    let ready = if form.has_attribute("data-new") {
        let held = restrictions(form);
        held.valid && !named(form, "name").trim().is_empty()
    } else if form.has_attribute("data-test") {
        !named(form, "name").trim().is_empty()
    } else if form.has_attribute("data-limits") {
        let held = restrictions(form);
        let was = |name: &str| form.get_attribute(name).unwrap_or_default();
        let changed = named(form, "cidrs").trim() != was("data-was-cidrs").trim()
            || named(form, "limit").trim() != was("data-was-limit");
        held.valid && changed
    } else {
        recipe_ready(form)
    };
    disable(&button, !ready || form.has_attribute("data-busy"));
}

fn busy(form: &Element, on: bool) {
    set_attr(form, "data-busy", on.then_some(""));
    weigh(form);
}

fn reveal(root: &Element, key: &str) {
    let Some(box_) = find::<Element>(root, "[data-reveal]") else { return };
    if let Some(code) = find::<Element>(&box_, "[data-secret]") {
        code.set_text_content(Some(key));
    }
    hide(&box_, key.is_empty());
}

async fn keys_again(root: &Element) {
    let Some(list) = find::<Element>(root, "[data-list=\"/api/rs/developer-keys\"]") else { return };
    // The panel that was open stays open.
    let open = find::<Element>(&list, "[data-do][aria-expanded=true]").and_then(|button| {
        let id = button.closest("[data-id]").ok()??.get_attribute("data-id")?;
        Some((id, button.get_attribute("data-do")?))
    });
    if !redraw(&list).await {
        return;
    }
    if let Some((id, act)) = open
        && let Some(button) = find::<Element>(&list, &["[data-id=\"", &id, "\"] [data-do=\"", &act, "\"]"].concat())
    {
        panel(&list, &button, &act);
    }
}

#[derive(Deserialize)]
struct Made {
    key: Option<String>,
}

fn create(root: Element, form: Element) {
    let held = restrictions(&form);
    let name = named(&form, "name").trim().to_owned();
    if name.is_empty() || !held.valid || form.has_attribute("data-busy") {
        return;
    }
    let scopes: Vec<String> = all::<HtmlInputElement>(&form, "[name=scope]")
        .into_iter()
        .filter(HtmlInputElement::checked)
        .map(|at| at.value())
        .collect();
    let mut body = json!({
        "name": name,
        "scopes": scopes,
        "allowedCidrs": held.cidrs,
        "rateLimitPerMinute": held.limit,
    });
    if let Ok(days @ 1..) = named(&form, "expiry").parse::<u32>() {
        body["expiresInDays"] = json!(days);
    }
    busy(&form, true);
    spawn_local(async move {
        match api::send::<Made>("POST", "/api/developer/keys", &body).await {
            Ok(made) => {
                reveal(&root, made.key.as_deref().unwrap_or_default());
                for name in ["name", "cidrs", "limit"] {
                    if let Some(field) = find::<Element>(&form, &["[name=", name, "]"].concat()) {
                        set_value(&field, "");
                    }
                }
                keys_again(&root).await;
            }
            Err(error) => {
                let t = use_t("f-devplatform");
                toast::error(said(&error, t.s("keys-create-failed", "Could not create key")));
            }
        }
        busy(&form, false);
    });
}

fn create_test(root: Element, form: Element) {
    let name = named(&form, "name").trim().to_owned();
    if name.is_empty() || form.has_attribute("data-busy") {
        return;
    }
    let all_scopes: Vec<String> = find::<Element>(&root, "[data-all]")
        .and_then(|at| at.get_attribute("data-all"))
        .map(|all| all.split(' ').map(str::to_owned).collect())
        .unwrap_or_default();
    let body = json!({ "name": name, "scopes": all_scopes, "testMode": true });
    busy(&form, true);
    spawn_local(async move {
        match api::send::<Made>("POST", "/api/developer/keys", &body).await {
            Ok(made) => {
                if let Some(field) = find::<Element>(&form, "[name=name]") {
                    set_value(&field, "");
                }
                reveal(&root, made.key.as_deref().unwrap_or_default());
                keys_again(&root).await;
            }
            Err(error) => {
                let t = use_t("f-devplatform");
                toast::error(said(&error, t.s("testKeys-error", "Could not create the test key")));
            }
        }
        busy(&form, false);
    });
}

fn save_limits(root: Element, form: Element) {
    let held = restrictions(&form);
    let id = form.closest("[data-id]").ok().flatten().and_then(|row| row.get_attribute("data-id"));
    let (Some(id), true) = (id, held.valid) else { return };
    let body = json!({ "allowedCidrs": held.cidrs, "rateLimitPerMinute": held.limit });
    busy(&form, true);
    spawn_local(async move {
        let t = use_t("key-restrictions");
        match api::send::<Value>("PATCH", &["/api/developer/keys/", &id].concat(), &body).await {
            Ok(_) => {
                toast::success(t.s("saved", "Restrictions saved"));
                keys_again(&root).await;
            }
            Err(error) => {
                toast::error(said(&error, t.s("save-failed", "Could not save the restrictions")));
                busy(&form, false);
            }
        }
    });
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date: String,
    requests: u64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Totals {
    requests: u64,
    units: u64,
    client_errors: u64,
    server_errors: u64,
}

#[derive(Deserialize)]
struct Usage {
    days: usize,
    usage: Vec<Day>,
    totals: Totals,
}

fn number(n: u64) -> String {
    let lang = crate::i18n::Locale::current().code;
    js_sys::Number::from(n as f64).to_locale_string(lang).into()
}

fn usage_html(held: &Usage) -> String {
    let t = use_t("f-devplatform");
    if held.totals.requests == 0 {
        let words = t.count(
            "usage-none",
            "No requests in the last {{count}} day.",
            "No requests in the last {{count}} days.",
            held.days,
        );
        return ["<p class=\"sw-note\">", &esc(&words), "</p>"].concat();
    }
    let peak = held.usage.iter().map(|d| d.requests).max().unwrap_or(0).max(1);
    let bars: String = held
        .usage
        .iter()
        .map(|d| {
            let height = (d.requests * 100 / peak).max(2);
            let title = t
                .count(
                    "usage-day-title",
                    "{{date}}: {{count}} request",
                    "{{date}}: {{count}} requests",
                    d.requests as usize,
                )
                .replace("{{date}}", &d.date);
            ["<i style=\"height:", &height.to_string(), "%\" title=\"", &esc(&title), "\"></i>"].concat()
        })
        .collect();
    let errors = held.totals.client_errors + held.totals.server_errors;
    let rate = errors * 100 / held.totals.requests;
    let warn = if errors * 20 > held.totals.requests {
        let words = t.with("usage-errors", "{{percent}}% errors", &[("percent", &rate)]);
        ["<span class=\"sw-warn\">", &markup(Icon::AlertTriangle, "size-3"), &esc(&words), "</span>"].concat()
    } else {
        String::new()
    };
    let figure = |name: &str, n: u64| ["<div><dt>", &esc(name), "</dt><dd>", &esc(&number(n)), "</dd></div>"].concat();
    let title = t.count("usage-last-days", "Last {{count}} day", "Last {{count}} days", held.days);
    [
        "<p class=\"sw-usage__head\">",
        &markup(Icon::Activity, "size-3.5"),
        "<b>",
        &esc(&title),
        "</b>",
        &warn,
        "</p><div class=\"sw-bars\" aria-hidden=\"true\">",
        &bars,
        "</div><dl>",
        &figure(t.s("usage-requests", "Requests"), held.totals.requests),
        &figure(t.s("usage-units", "Units"), held.totals.units),
        &figure("4xx", held.totals.client_errors),
        &figure("5xx", held.totals.server_errors),
        "</dl><p class=\"sw-note\">",
        &esc(t.s(
            "usage-note",
            "Units are cost-weighted: heavier endpoints draw down your daily quota faster than a simple read. Counts settle within a few seconds of a request.",
        )),
        "</p>",
    ]
    .concat()
}

fn usage(holder: Element, id: String) {
    holder.set_inner_html("<div class=\"wait\" data-slot=\"skeleton\" style=\"height:9rem\"></div>");
    spawn_local(async move {
        let path = ["/api/developer/keys/", &id, "/usage?days=30"].concat();
        match api::get::<Usage>(&path).await {
            Ok(held) => holder.set_inner_html(&usage_html(&held)),
            Err(_) => {
                let words = use_t("f-devplatform").s("usage-failed", "Could not load usage for this key.");
                holder.set_inner_html(&["<p class=\"sw-note\">", &esc(words), "</p>"].concat());
            }
        }
    });
}

/// Opens or shuts a line's usage or restrictions. One of each is open at a time.
fn panel(list: &Element, button: &Element, act: &str) {
    let open = button.get_attribute("aria-expanded").as_deref() != Some("true");
    let (selector, shown, hidden_word) = if act == "usage" {
        let t = use_t("f-devplatform");
        ("[data-usage]", t.s("keys-show-usage", "Show usage"), t.s("keys-hide-usage", "Hide usage"))
    } else {
        let t = use_t("key-restrictions");
        ("[data-limits]", t.s("show-restrictions", "Restrictions"), t.s("hide-restrictions", "Hide restrictions"))
    };
    let name = |button: &Element, words: &str| {
        set_attr(button, "aria-label", Some(words));
        set_attr(button, "title", Some(words));
    };
    for other in all::<Element>(list, &["[data-do=", act, "][aria-expanded=true]"].concat()) {
        set_attr(&other, "aria-expanded", Some("false"));
        name(&other, shown);
    }
    for other in all::<Element>(list, selector) {
        hide(&other, true);
    }
    let Ok(Some(row)) = button.closest("[data-id]") else { return };
    let Some(holder) = find::<Element>(&row, selector) else { return };
    if !open {
        return;
    }
    set_attr(button, "aria-expanded", Some("true"));
    name(button, hidden_word);
    hide(&holder, false);
    if act == "usage" {
        usage(holder, row.get_attribute("data-id").unwrap_or_default());
    } else {
        weigh(&holder);
    }
}

fn rotate(root: Element, id: String) {
    spawn_local(async move {
        let t = use_t("f-devplatform");
        let agreed = confirm(Confirm {
            title: t.s("keys-rotate-title", "Rotate this key?").to_owned(),
            description: Some(
                t.s("keys-rotate-body", "The current secret stops working immediately and a new one is issued.")
                    .to_owned(),
            ),
            confirm_label: Some(t.s("keys-rotate-confirm", "Rotate").to_owned()),
            ..Confirm::default()
        })
        .await;
        if !agreed {
            return;
        }
        let body = json!({ "rotate": true });
        match api::send::<Made>("PATCH", &["/api/developer/keys/", &id].concat(), &body).await {
            Ok(made) => {
                reveal(&root, made.key.as_deref().unwrap_or_default());
                keys_again(&root).await;
            }
            Err(error) => {
                if let Some(message) = error.message {
                    toast::error(message);
                }
                keys_again(&root).await;
            }
        }
    });
}

fn revoke(root: Element, id: String) {
    spawn_local(async move {
        let t = use_t("f-devplatform");
        let agreed = confirm(Confirm {
            title: t.s("keys-revoke-title", "Revoke this key?").to_owned(),
            description: Some(t.s("keys-revoke-body", "Apps using it will stop working immediately.").to_owned()),
            confirm_label: Some(t.s("keys-revoke-confirm", "Revoke").to_owned()),
            danger: true,
            ..Confirm::default()
        })
        .await;
        if !agreed {
            return;
        }
        if let Err(error) = api::act::<Value>("DELETE", &["/api/developer/keys/", &id].concat()).await
            && let Some(message) = error.message
        {
            toast::error(message);
        }
        keys_again(&root).await;
    });
}

/* ── The recipes ─────────────────────────────────────────────────────────── */

/// Shows the fields the chosen trigger and action need.
fn recipe_fields(form: &Element) {
    let chosen = [named(form, "trigger"), named(form, "action")];
    for field in all::<Element>(form, "[data-when]") {
        let when = field.get_attribute("data-when").unwrap_or_default();
        hide(&field, !chosen.contains(&when));
    }
}

fn recipe_ready(form: &Element) -> bool {
    let filled = |name: &str| !named(form, name).trim().is_empty();
    let (trigger, action) = (named(form, "trigger"), named(form, "action"));
    !form.has_attribute("data-full")
        && filled("name")
        && (trigger != "new_pb" || filled("game"))
        && (trigger != "price_below" || (filled("item") && named(form, "price").parse::<f64>().is_ok_and(|n| n > 0.0)))
        && (action != "discord_webhook" || filled("discord"))
}

async fn recipes_again(root: &Element) {
    let Some(list) = find::<Element>(root, "[data-list=\"/api/rs/developer-recipes\"]") else { return };
    if !redraw(&list).await {
        return;
    }
    let Some(form) = find::<Element>(root, "form[data-recipe]") else { return };
    let count: usize =
        find::<Element>(&list, "[data-count]").and_then(|at| at.get_attribute("data-count")?.parse().ok()).unwrap_or(0);
    let max: usize = form.get_attribute("data-max").and_then(|m| m.parse().ok()).unwrap_or(10);
    set_attr(&form, "data-full", (count >= max).then_some(""));
    weigh(&form);
}

fn add_recipe(root: Element, form: Element) {
    if !recipe_ready(&form) || form.has_attribute("data-busy") {
        return;
    }
    let (trigger, action) = (named(&form, "trigger"), named(&form, "action"));
    let mut body = json!({ "name": named(&form, "name"), "trigger": trigger, "action": action });
    if trigger == "new_pb" {
        body["gameId"] = json!(named(&form, "game"));
    }
    if trigger == "price_below" {
        body["itemId"] = json!(named(&form, "item"));
        body["maxPrice"] = json!(named(&form, "price").parse::<f64>().unwrap_or_default());
    }
    if action == "discord_webhook" {
        body["discordUrl"] = json!(named(&form, "discord"));
    }
    busy(&form, true);
    spawn_local(async move {
        match api::send::<Value>("POST", "/api/recipes", &body).await {
            Ok(_) => {
                for name in ["name", "discord"] {
                    if let Some(field) = find::<Element>(&form, &["[name=", name, "]"].concat()) {
                        set_value(&field, "");
                    }
                }
                set_attr(&form, "data-busy", None);
                recipes_again(&root).await;
            }
            Err(error) => {
                let t = use_t("f-devplatform");
                toast::error(said(&error, t.s("recipes-createFailed", "Check the recipe fields and try again")));
            }
        }
        busy(&form, false);
    });
}

fn change_recipe(root: Element, id: String, enabled: Option<bool>) {
    spawn_local(async move {
        let path = ["/api/recipes/", &id].concat();
        let answer = match enabled {
            Some(on) => api::send::<Value>("PATCH", &path, &json!({ "enabled": on })).await,
            None => api::act::<Value>("DELETE", &path).await,
        };
        if let Err(error) = answer
            && let Some(message) = error.message
        {
            toast::error(message);
        }
        recipes_again(&root).await;
    });
}

/* ── The page ────────────────────────────────────────────────────────────── */

fn click(root: &Element, event: &Event) {
    let Some((at, act)) = pressed(event) else { return };
    let row = at.closest("[data-id]").ok().flatten().and_then(|row| row.get_attribute("data-id"));
    match (act.as_str(), row) {
        ("usage" | "limits", Some(_)) => panel(root, &at, &act),
        ("rotate", Some(id)) => rotate(root.clone(), id),
        ("revoke", Some(id)) => revoke(root.clone(), id),
        ("pause", Some(id)) => change_recipe(root.clone(), id, Some(false)),
        ("resume", Some(id)) => change_recipe(root.clone(), id, Some(true)),
        ("delete", Some(id)) => change_recipe(root.clone(), id, None),
        ("dismiss", _) => reveal(root, ""),
        ("copy-secret", _) => {
            let text = find::<Element>(root, "[data-secret]").and_then(|code| code.text_content());
            copy(&at, text.unwrap_or_default());
        }
        ("copy-badge", _) => {
            let code = at.closest("li").ok().flatten().and_then(|li| find::<Element>(&li, "code"));
            copy(&at, code.and_then(|c| c.text_content()).unwrap_or_default());
        }
        ("begin", _) => {
            if let Some(name) = find::<HtmlElement>(root, "form[data-new] [name=name]") {
                let _ = name.focus();
            }
        }
        ("all" | "read" | "clear", _) => {
            let Some(set) = find::<Element>(root, "[data-all]") else { return };
            let wanted = match act.as_str() {
                "all" => set.get_attribute("data-all"),
                "read" => set.get_attribute("data-defaults"),
                _ => None,
            }
            .unwrap_or_default();
            // As React: the chosen list is exactly these, so a wildcard without a box of its own is kept in none.
            let wanted: Vec<&str> = wanted.split(' ').collect();
            for input in all::<HtmlInputElement>(&set, "[name=scope]") {
                input.set_checked(wanted.contains(&input.value().as_str()));
            }
        }
        _ => {}
    }
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-dev=keys]") else { return };
    // The badges name the site the reader is on.
    if let Ok(origin) = window().location().origin() {
        for code in all::<Element>(&root, "code[data-markdown]") {
            let (path, label) = (code.get_attribute("data-markdown"), code.get_attribute("data-label"));
            if let (Some(path), Some(label)) = (path, label) {
                code.set_text_content(Some(&["![", &label, "](", &origin, &path, ")"].concat()));
            }
        }
    }
    let held = root.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    for name in ["input", "change"] {
        listen(&root, name, false, move |event| {
            let Some(form) = target(&event).and_then(|at| at.closest("form").ok().flatten()) else { return };
            if form.has_attribute("data-recipe") {
                recipe_fields(&form);
            }
            weigh(&form);
        });
    }
    let held = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = target(&event) else { return };
        let root = held.clone();
        if form.has_attribute("data-new") {
            create(root, form);
        } else if form.has_attribute("data-test") {
            create_test(root, form);
        } else if form.has_attribute("data-limits") {
            save_limits(root, form);
        } else if form.has_attribute("data-recipe") {
            add_recipe(root, form);
        }
    });
    // What a form already holds (the browser may have kept it) is weighed at once.
    for form in all::<Element>(&root, "form[data-new], form[data-test], form[data-recipe]") {
        if form.has_attribute("data-recipe") {
            recipe_fields(&form);
        }
        weigh(&form);
    }
}
