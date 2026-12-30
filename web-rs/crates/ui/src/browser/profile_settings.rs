//! /settings/profile (`pages/settings_profile.rs`): wearing what is owned, the links, the four tabs about a member and
//! their birthday. What the server draws is drawn again by it after a change, so that it is written once.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use js_sys::{Array, Function, Object, Reflect};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, FormData, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement};

use super::api::{self, ApiError};
use super::dom::{all, find, set_attr};
use super::{listen, profile_voice};
use crate::i18n::use_t;
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;

/// `STAMP_MAX_UPLOAD_BYTES`, `STAMP_MAX_CREATED`.
const STAMP_BYTES: f64 = 96.0 * 1024.0;
const MOST_MADE: f64 = 12.0;

thread_local! {
    /// What the identity fields last saved as.
    static KEPT: RefCell<Value> = const { RefCell::new(Value::Null) };
    static STAMPS_ASKED: Cell<bool> = const { Cell::new(false) };
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-profile-settings]") else { return };
    STAMPS_ASKED.set(false);
    zones(&root);
    KEPT.set(identity(&root));
    preview_zone(&root);
    profile_voice::attach(&root);
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(at) = target(&event) else { return };
        pressed(&held, &at);
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(at) = target(&event) else { return };
        changed(&held, &at);
    });
    let held = root.clone();
    listen(&root, "input", false, move |event| {
        let Some(at) = target(&event) else { return };
        typed(&held, &at);
    });
    let held = root.clone();
    listen(&root, "focusout", false, move |event| {
        if target(&event).is_some_and(|at| at.matches("input[data-plus], textarea[data-plus]").unwrap_or(false)) {
            save(held.clone());
        }
    });
    let held = root.clone();
    listen(&root, "submit", false, move |event| {
        let Some(form) = target(&event) else { return };
        event.prevent_default();
        if form.has_attribute("data-add-link") {
            add_link(held.clone(), form);
        } else if form.has_attribute("data-make-stamp") {
            make_stamp(held.clone(), form);
        }
    });
    let held = root.clone();
    listen(&window(), "hashchange", false, move |_| land(&held));
    land(&root);
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn value(element: &Element) -> String {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        element.dyn_ref::<HtmlTextAreaElement>().map(HtmlTextAreaElement::value).unwrap_or_default()
    }
}

fn set_value(element: &Element, to: &str) {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.set_value(to);
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.set_value(to);
    }
}

fn field(root: &Element, selector: &str) -> String {
    find::<Element>(root, selector).map(|e| value(&e)).unwrap_or_default()
}

fn lang() -> String {
    document().document_element().and_then(|e| e.get_attribute("lang")).unwrap_or_else(|| "en".into())
}

/// The server's own words where it gave any.
fn why(error: &ApiError, fallback: &'static str) -> String {
    match &error.message {
        Some(message) if error.status > 0 => message.clone(),
        _ => fallback.to_owned(),
    }
}

fn pressed(root: &Element, at: &Element) {
    let near = |selector: &str| at.closest(selector).ok().flatten();
    if let Some(button) = near("button[data-equip]") {
        equip(root.clone(), button);
    } else if let Some(button) = near("button[data-verify]") {
        verify(root.clone(), button);
    } else if let Some(button) = near("button[data-unlink]") {
        unlink(root.clone(), button);
    } else if let Some(button) = near("button[data-voice-act]") {
        profile_voice::pressed(&button);
    } else if near("button[data-zone-here]").is_some() {
        here(root.clone());
    } else if let Some(switch) = near("button[data-flag]") {
        let on = switch.get_attribute("aria-checked").as_deref() != Some("true");
        super::settings::turn_switch(&switch, on);
        save(root.clone());
    } else if let Some(button) = near("button[data-move], button[data-drop]") {
        arrange(root.clone(), &button);
    } else if let Some(button) = near("button[data-stamp-more]") {
        more(root.clone(), button);
    } else if let Some(button) = near("button[data-wall]") {
        let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
        wall(root.clone(), button.get_attribute("data-wall").unwrap_or_default(), on);
    } else if let Some(button) = near("button[data-take-off]") {
        wall(root.clone(), button.get_attribute("data-take-off").unwrap_or_default(), false);
    } else if let Some(button) = near("button[data-unmake]") {
        unmake(root.clone(), button);
    } else if near("button[data-birthday-save]").is_some() {
        save_birthday(root.clone());
    } else if near("button[data-birthday-remove]").is_some() {
        remove_birthday(root.clone());
    }
}

fn changed(root: &Element, at: &Element) {
    let name = at.get_attribute("name").unwrap_or_default();
    if name == "plus-tab" {
        opened(root, &value(at));
    } else if name == "stamp-sort" {
        sorted(root.clone(), value(at));
    } else if at.matches("select[data-plus]").unwrap_or(false) {
        preview_zone(root);
        save(root.clone());
    } else if at.has_attribute("data-add-pick") {
        add_pick(root.clone(), value(at));
    } else if at.matches("input[type=file]").unwrap_or(false) {
        picked(root, at);
    } else if at.closest("[data-birthday]").ok().flatten().is_some() {
        birthday_ready(root);
    }
}

fn typed(root: &Element, at: &Element) {
    if at.matches("textarea[data-plus]").unwrap_or(false)
        && let Some(count) = find::<Element>(root, "[data-now-count]")
    {
        count.set_text_content(Some(&value(at).encode_utf16().count().to_string()));
    }
    if at.closest("[data-add-link]").ok().flatten().is_some() {
        link_ready(root);
    }
    if at.closest("[data-make-stamp]").ok().flatten().is_some() {
        stamp_ready(root);
    }
}

/* ── Drawing again ───────────────────────────────────────────────────────── */

/// A part, as elements.
async fn part(path: &str) -> Option<Element> {
    let html = api::part(path).await.ok()?;
    super::dom::build(&["<div>", &html, "</div>"].concat())
}

/// Puts focus back on what carries `selector`, if the redraw took it away.
fn refocus(root: &Element, selector: &str) {
    let lost = document().active_element().is_none_or(|at| !root.contains(Some(&at)));
    if lost && let Some(next) = find::<HtmlElement>(root, selector) {
        let _ = next.focus();
    }
}

fn lost() {
    toast::error(use_t("feed").s("settings-no-answer", "The server did not answer.").to_owned());
}

/* ── Cosmetics ───────────────────────────────────────────────────────────── */

fn equip(root: Element, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    let id = button.get_attribute("data-equip").unwrap_or_default();
    let on = button.get_attribute("data-on").as_deref() == Some("true");
    spawn_local(async move {
        let body = json!({ "itemId": id, "equipped": on });
        match api::send::<Value>("POST", "/api/shop/equip", &body).await {
            Ok(_) => {
                toast::success(button.get_attribute("data-done").unwrap_or_default());
                let had = button.matches(":focus").unwrap_or(false);
                match (part("/api/rs/profile-owned").await, find::<Element>(&root, "[data-cosmetics]")) {
                    (Some(next), Some(holder)) => {
                        holder.set_inner_html(&next.inner_html());
                        if had {
                            refocus(&root, &["[data-equip=\"", &id, "\"]"].concat());
                        }
                    }
                    _ => lost(),
                }
            }
            Err(_) => {
                set_attr(&button, "disabled", None);
                toast::error(use_t("feed").s("profile-cosmetics-equip-failed", "Couldn't update that").to_owned());
            }
        }
    });
}

/* ── Links ───────────────────────────────────────────────────────────────── */

fn full(root: &Element) -> bool {
    find::<Element>(root, "[data-links][data-full]").is_some()
}

fn link_ready(root: &Element) {
    let Some(button) = find::<Element>(root, "[data-add-link] button") else { return };
    let off = full(root) || field(root, "[data-add-link] [name=url]").trim().is_empty();
    set_attr(&button, "disabled", off.then_some(""));
}

async fn links_again(root: &Element) {
    let next = part("/api/rs/profile-links").await.and_then(|p| p.first_element_child());
    let (Some(next), Some(list)) = (next, find::<Element>(root, "[data-links]")) else { return lost() };
    let _ = list.replace_with_with_node_1(&next);
    let off = full(root);
    for input in all::<Element>(root, "[data-add-link] input") {
        set_attr(&input, "disabled", off.then_some(""));
    }
    link_ready(root);
}

fn add_link(root: Element, form: Element) {
    let url = field(&form, "[name=url]").trim().to_owned();
    let Some(button) = find::<Element>(&form, "button") else { return };
    if url.is_empty() || button.has_attribute("disabled") {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    set_attr(&button, "aria-busy", Some("true"));
    let label = field(&form, "[name=label]").trim().to_owned();
    spawn_local(async move {
        let mut body = json!({ "url": url });
        if !label.is_empty() {
            body["label"] = json!(label);
        }
        match api::send::<Value>("POST", "/api/profile-links", &body).await {
            Ok(_) => {
                for input in all::<Element>(&form, "input") {
                    set_value(&input, "");
                }
                links_again(&root).await;
            }
            Err(error) => {
                toast::error(why(&error, use_t("feed").s("links-add-failed", "Could not add that link.")));
            }
        }
        set_attr(&button, "aria-busy", None);
        link_ready(&root);
    });
}

fn verify(root: Element, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    let id = button.get_attribute("data-verify").unwrap_or_default();
    // One check at a time.
    for each in all::<Element>(&root, "button[data-verify]") {
        set_attr(&each, "disabled", Some(""));
    }
    set_attr(&button, "aria-busy", Some("true"));
    spawn_local(async move {
        let t = use_t("feed");
        let path = ["/api/profile-links/", &crate::address::segment(&id), "/verify"].concat();
        match api::act::<Value>("POST", &path).await {
            Ok(said) => {
                match said["outcome"].as_str().unwrap_or_default() {
                    "verified" => {
                        toast::success(t.s("links-verified", "Domain verified.").to_owned());
                    }
                    "blocked" => {
                        toast::error(t.s("links-verify-blocked", "That address cannot be checked.").to_owned());
                    }
                    "unreachable" => {
                        toast::error(t.s("links-verify-unreachable", "That page did not respond.").to_owned());
                    }
                    _ => {
                        toast::error(
                            t.s("links-verify-no-match", "No matching rel=\"me\" link found on that page yet.")
                                .to_owned(),
                        );
                    }
                }
                links_again(&root).await;
                refocus(&root, &["[data-verify=\"", &id, "\"]"].concat());
            }
            Err(error) => {
                toast::error(why(&error, t.s("links-verify-failed", "Verification failed.")));
                set_attr(&button, "aria-busy", None);
                for each in all::<Element>(&root, "button[data-verify]") {
                    set_attr(&each, "disabled", None);
                }
            }
        }
    });
}

fn unlink(root: Element, button: Element) {
    let id = button.get_attribute("data-unlink").unwrap_or_default();
    spawn_local(async move {
        let t = use_t("feed");
        let agreed = confirm(Confirm {
            title: t.s("links-remove-title", "Remove this link?").to_owned(),
            description: Some(
                t.s("links-remove-confirm", "It disappears from your profile, along with any verification.").to_owned(),
            ),
            confirm_label: Some(t.s("links-remove", "Remove link").to_owned()),
            cancel_label: None,
            danger: true,
        })
        .await;
        if !agreed {
            super::dom::focus(&button);
            return;
        }
        let path = ["/api/profile-links/", &crate::address::segment(&id)].concat();
        match api::act::<Value>("DELETE", &path).await {
            Ok(_) => {
                links_again(&root).await;
                refocus(&root, "[data-add-link] [name=url]");
            }
            Err(_) => {
                toast::error(t.s("links-remove-failed", "Could not remove that link.").to_owned());
            }
        }
    });
}

/* ── About you ───────────────────────────────────────────────────────────── */

fn flag(root: &Element, key: &str) -> bool {
    find::<Element>(root, &["[data-flag=\"", key, "\"]"].concat())
        .and_then(|s| s.get_attribute("aria-checked"))
        .as_deref()
        == Some("true")
}

/// The fields as they are sent.
fn identity(root: &Element) -> Value {
    json!({
        "pronouns": field(root, "[data-plus=pronouns]"),
        "timezone": field(root, "[data-plus=timezone]"),
        "nowText": field(root, "[data-plus=nowText]"),
        "counterEnabled": flag(root, "counter"),
        "endorsementsEnabled": flag(root, "endorse"),
    })
}

fn identity_said(root: &Element, words: &str) {
    if let Some(line) = find::<Element>(root, "[data-identity-said]") {
        line.set_text_content(Some(words));
    }
}

/// Saves as the reader goes. A save that would change nothing is skipped, so tabbing through costs no request.
fn save(root: Element) {
    let body = identity(&root);
    if KEPT.with_borrow(|kept| *kept == body) {
        return;
    }
    let before = KEPT.replace(body.clone());
    let t = use_t("f-profile-plus");
    identity_said(&root, t.s("identity-saving", "Saving…"));
    spawn_local(async move {
        match api::send::<Value>("PUT", "/api/profile/plus", &body).await {
            Ok(_) => identity_said(&root, t.s("identity-saved-auto", "Saved")),
            Err(_) => {
                // Sent again with the next change.
                KEPT.with_borrow_mut(|kept| {
                    if *kept == body {
                        *kept = before;
                    }
                });
                identity_said(&root, t.s("identity-autosave-hint", "Changes save automatically."));
                toast::error(t.s("identity-failed", "Couldn't save your changes").to_owned());
            }
        }
    });
}

/// Every zone this browser knows, after what is chosen.
fn zones(root: &Element) {
    let Some(select) = find::<HtmlSelectElement>(root, "[data-plus=timezone]") else { return };
    let intl = Reflect::get(&js_sys::global(), &"Intl".into()).unwrap_or_default();
    let ask = Reflect::get(&intl, &"supportedValuesOf".into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
    let Some(Ok(found)) = ask.map(|f| f.call1(&intl, &"timeZone".into())) else { return };
    let chosen = select.value();
    let mut html = String::new();
    for zone in found.unchecked_into::<Array>().iter().filter_map(|z| z.as_string()) {
        if zone != chosen {
            html.push_str(
                &[
                    "<option value=\"",
                    &super::dom::esc(&zone),
                    "\">",
                    &super::dom::esc(&zone.replace('_', " ")),
                    "</option>",
                ]
                .concat(),
            );
        }
    }
    let _ = select.insert_adjacent_html("beforeend", &html);
}

/// The time it is in a zone, as the reader writes times. None for a zone this browser does not know.
fn clock(zone: &str) -> Option<String> {
    let options = Object::new();
    for (key, value) in [("hour", "numeric"), ("minute", "2-digit"), ("timeZone", zone)] {
        Reflect::set(&options, &key.into(), &value.into()).ok()?;
    }
    let intl = Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    let format = Reflect::get(&intl, &"DateTimeFormat".into()).ok()?.dyn_into::<Function>().ok()?;
    let made = Reflect::construct(&format, &Array::of2(&lang().into(), &options)).ok()?;
    let format = Reflect::get(&made, &"format".into()).ok()?.dyn_into::<Function>().ok()?;
    format.call1(&made, &js_sys::Date::new_0()).ok()?.as_string()
}

fn preview_zone(root: &Element) {
    let Some(line) = find::<Element>(root, "[data-zone-preview]") else { return };
    let t = use_t("f-profile-plus");
    let zone = field(root, "[data-plus=timezone]");
    let words = match (!zone.is_empty()).then(|| clock(&zone)).flatten() {
        Some(time) => t
            .with("timezone-preview", "People will see \"It's {{time}} for you\" on your profile and in DMs.", &[("time", &time)])
            .into_owned(),
        None => t
            .s("timezone-hint", "Optional. Shows your current local time on your profile and in DMs, so people know when not to ping you.")
            .to_owned(),
    };
    line.set_text_content(Some(&words));
}

fn here(root: Element) {
    let format = js_sys::Intl::DateTimeFormat::new(&Array::new(), &Object::new());
    let Some(zone) = super::field(&format.resolved_options(), "timeZone").as_string() else { return };
    let Some(select) = find::<HtmlSelectElement>(&root, "[data-plus=timezone]") else { return };
    select.set_value(&zone);
    if select.value() != zone {
        let option = [
            "<option value=\"",
            &super::dom::esc(&zone),
            "\">",
            &super::dom::esc(&zone.replace('_', " ")),
            "</option>",
        ]
        .concat();
        let _ = select.insert_adjacent_html("beforeend", &option);
        select.set_value(&zone);
    }
    preview_zone(&root);
    save(root);
}

/* ── Top four ────────────────────────────────────────────────────────────── */

fn picks(root: &Element) -> Vec<String> {
    let held = find::<Element>(root, "[data-picks]").and_then(|l| l.get_attribute("data-picks")).unwrap_or_default();
    held.split(' ').filter(|k| !k.is_empty()).map(str::to_owned).collect()
}

fn commit(root: Element, next: Vec<String>, focus: String) {
    let t = use_t("f-profile-plus");
    let said = find::<Element>(&root, "[data-top-said]");
    if let Some(line) = &said {
        line.set_text_content(Some(t.s("top-four-saving", "Saving…")));
    }
    for control in all::<Element>(&root, "[data-top-four] button, [data-top-four] select") {
        set_attr(&control, "data-was", control.has_attribute("disabled").then_some(""));
        set_attr(&control, "disabled", Some(""));
    }
    spawn_local(async move {
        let items: Vec<Value> = next
            .iter()
            .filter_map(|key| key.split_once(':').map(|(kind, id)| json!({ "kind": kind, "id": id })))
            .collect();
        let sent = api::send::<Value>("PUT", "/api/profile/top-four", &json!({ "items": items })).await;
        let saved = sent.is_ok();
        if !saved {
            toast::error(t.s("top-four-failed", "Couldn't save your top four").to_owned());
        }
        // What the server holds is what is shown.
        match (part("/api/rs/profile-top-four").await, find::<Element>(&root, "[data-top-four]")) {
            (Some(drawn), Some(holder)) => holder.set_inner_html(&drawn.inner_html()),
            _ => lost(),
        }
        if let Some(line) = &said {
            line.set_text_content(Some(if saved {
                t.s("top-four-saved-auto", "Saved")
            } else {
                t.s("top-four-autosave-hint", "Changes save automatically.")
            }));
        }
        let found = find::<Element>(&root, &["[data-top-four] [data-key=\"", &focus, "\"]:not([disabled])"].concat());
        let fallback = "[data-top-four] :is(button, select):not([disabled])";
        refocus(&root, if found.is_some() { &focus } else { fallback });
        if let Some(found) = found {
            super::dom::focus(&found);
        }
    });
}

fn arrange(root: Element, button: &Element) {
    let Ok(Some(row)) = button.closest("[data-pick-key]") else { return };
    let key = row.get_attribute("data-pick-key").unwrap_or_default();
    let mut list = picks(&root);
    let Some(at) = list.iter().position(|k| *k == key) else { return };
    let focus = button.get_attribute("data-key").unwrap_or_default();
    match button.get_attribute("data-move").and_then(|m| m.parse::<isize>().ok()) {
        Some(by) => {
            let Some(to) = at.checked_add_signed(by).filter(|to| *to < list.len()) else { return };
            list.swap(at, to);
        }
        None => {
            list.retain(|k| *k != key);
        }
    }
    commit(root, list, focus);
}

fn add_pick(root: Element, key: String) {
    if !key.contains(':') {
        return;
    }
    let mut list = picks(&root);
    list.push(key);
    commit(root, list, "add-pick".to_owned());
}

/* ── Tabs and links that land on one ─────────────────────────────────────── */

fn opened(root: &Element, tab: &str) {
    if tab == "stamps" && !STAMPS_ASKED.replace(true) {
        stamps(root.clone());
    } else if tab == "share"
        && let Some(card) = find::<Element>(root, "img[data-src]")
    {
        set_attr(&card, "src", card.get_attribute("data-src").as_deref());
        set_attr(&card, "data-src", None);
    }
}

/// `#plus-now` from a profile's edit link: open its tab, scroll to it and tint it for a moment.
fn land(root: &Element) {
    let hash = window().location().hash().unwrap_or_default();
    let id = hash.trim_start_matches('#').to_owned();
    if !id.starts_with("plus-") {
        return;
    }
    let tab = match id.as_str() {
        "plus-top-four" => "top-four",
        "plus-stamps" => "stamps",
        "plus-share" => "share",
        _ => "about",
    };
    if let Some(radio) = find::<HtmlInputElement>(root, &["input[name=plus-tab][value=", tab, "]"].concat()) {
        radio.set_checked(true);
    }
    opened(root, tab);
    let Some(found) = document().get_element_by_id(&id) else { return };
    let block = if found.matches("input, textarea, select, button").unwrap_or(false) {
        found.parent_element().unwrap_or_else(|| found.clone())
    } else {
        found
    };
    set_attr(&block, "data-flash", Some(""));
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_block(web_sys::ScrollLogicalPosition::Center);
    if !super::motion::motion_still() {
        options.set_behavior(web_sys::ScrollBehavior::Smooth);
    }
    block.scroll_into_view_with_scroll_into_view_options(&options);
    set_timeout(move || set_attr(&block, "data-flash", None), Duration::from_millis(900));
}

/* ── Stamps ──────────────────────────────────────────────────────────────── */

fn stamps_path(root: &Element) -> String {
    let id = find::<Element>(root, "[data-stamps]").and_then(|s| s.get_attribute("data-stamps")).unwrap_or_default();
    let sort = find::<HtmlInputElement>(root, "input[name=stamp-sort]:checked")
        .map_or_else(|| "new".to_owned(), |r| r.value());
    ["/api/rs/profile-stamps?id=", &crate::address::segment(&id), "&sort=", &sort].concat()
}

fn stamps(root: Element) {
    spawn_local(async move {
        let drawn = part(&stamps_path(&root)).await;
        let Some(holder) = find::<Element>(&root, "[data-stamps]") else { return };
        match drawn {
            Some(drawn) => holder.set_inner_html(&drawn.inner_html()),
            None => {
                STAMPS_ASKED.set(false);
                lost();
            }
        }
    });
}

/// Draws again what `selectors` name in the tab.
async fn stamps_again(root: &Element, selectors: &[&str]) {
    let Some(drawn) = part(&stamps_path(root)).await else { return lost() };
    for selector in selectors {
        if let (Some(old), Some(new)) = (find::<Element>(root, selector), find::<Element>(&drawn, selector)) {
            old.set_inner_html(&new.inner_html());
            if *selector == "[data-stamp-top]" {
                set_attr(&old, "data-made", new.get_attribute("data-made").as_deref());
            }
        }
    }
    stamp_ready(root);
}

fn sorted(root: Element, _sort: String) {
    spawn_local(async move { stamps_again(&root, &["[data-gallery-rows]"]).await });
}

fn more(root: Element, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    set_attr(&button, "disabled", Some(""));
    let cursor = button.get_attribute("data-stamp-more").unwrap_or_default();
    let path = stamps_path(&root).replace("profile-stamps?", "profile-stamps-more?");
    let path = [path, "&cursor=".to_owned(), crate::address::segment(&cursor)].concat();
    spawn_local(async move {
        let next = part(&path).await;
        let rows = find::<Element>(&root, "[data-gallery-rows] ul");
        let (Some(next), Some(rows)) = (next, rows) else {
            // A page that failed leaves the gallery as it was.
            set_attr(&button, "disabled", None);
            return;
        };
        for item in all::<Element>(&next, "li") {
            let _ = rows.append_child(&item);
        }
        let holder = find::<Element>(&root, "[data-stamp-next]");
        if let (Some(holder), Some(new)) = (holder, find::<Element>(&next, "[data-stamp-next]")) {
            holder.set_inner_html(&new.inner_html());
        }
        refocus(&root, "[data-stamp-more]");
    });
}

fn wall(root: Element, id: String, on: bool) {
    spawn_local(async move {
        let t = use_t("f-profile-plus");
        let path = ["/api/stamps/", &crate::address::segment(&id), "/wall"].concat();
        if let Err(error) = api::act::<Value>(if on { "POST" } else { "DELETE" }, &path).await {
            toast::error(why(&error, t.s("stamp-failed", "Couldn't update your wall")));
            return;
        }
        stamps_again(&root, &["[data-stamp-top]"]).await;
        if let Some(button) = find::<Element>(&root, &["button[data-wall=\"", &id, "\"]"].concat()) {
            set_attr(&button, "aria-pressed", Some(if on { "true" } else { "false" }));
            set_attr(
                &button,
                "class",
                Some(if on { crate::ui::button::PRIMARY_SM } else { crate::ui::button::DEFAULT_SM }),
            );
            button.set_text_content(Some(if on {
                t.s("stamp-on-wall", "On your wall")
            } else {
                t.s("stamp-add-short", "Add")
            }));
        }
        refocus(&root, &["[data-wall=\"", &id, "\"]"].concat());
    });
}

fn unmake(root: Element, button: Element) {
    let id = button.get_attribute("data-unmake").unwrap_or_default();
    set_attr(&button, "disabled", Some(""));
    spawn_local(async move {
        let t = use_t("f-profile-plus");
        let path = ["/api/stamps/", &crate::address::segment(&id)].concat();
        if api::act::<Value>("DELETE", &path).await.is_err() {
            set_attr(&button, "disabled", None);
            toast::error(t.s("stamp-delete-failed", "Couldn't delete that stamp").to_owned());
            return;
        }
        toast::success(t.s("stamp-deleted", "Stamp deleted").to_owned());
        stamps_again(&root, &["[data-stamp-top]", "[data-gallery-rows]"]).await;
        refocus(&root, "[data-make-stamp] [name=name]");
    });
}

fn chosen_file(root: &Element) -> Option<web_sys::File> {
    find::<HtmlInputElement>(root, "[data-make-stamp] [type=file]")?.files()?.get(0)
}

fn stamp_ready(root: &Element) {
    let Some(button) = find::<Element>(root, "[data-make-stamp] button") else { return };
    let made = find::<Element>(root, "[data-stamp-top]")
        .and_then(|t| t.get_attribute("data-made"))
        .map_or(0.0, |m| super::dom::parsed(&m));
    let off = chosen_file(root).is_none()
        || field(root, "[data-make-stamp] [name=name]").trim().is_empty()
        || made >= MOST_MADE;
    set_attr(&button, "disabled", off.then_some(""));
}

fn picked(root: &Element, input: &Element) {
    if let Some(file) = chosen_file(root)
        && file.size() > STAMP_BYTES
    {
        let kb = (STAMP_BYTES / 1024.0) as u32;
        let words = use_t("f-profile-plus").with(
            "stamp-too-large",
            "That file is too large. Stamps can be up to {{kb}} KB.",
            &[("kb", &kb)],
        );
        toast::error(words.into_owned());
        set_value(input, "");
    }
    stamp_ready(root);
}

fn make_stamp(root: Element, form: Element) {
    let name = field(&form, "[name=name]").trim().to_owned();
    let Some(button) = find::<Element>(&form, "button") else { return };
    let Some(file) = chosen_file(&root) else { return };
    if name.is_empty() || button.has_attribute("disabled") {
        return;
    }
    let Ok(data) = FormData::new() else { return };
    let _ = data.append_with_blob("image", &file);
    let _ = data.append_with_str("name", &name);
    set_attr(&button, "disabled", Some(""));
    set_attr(&button, "aria-busy", Some("true"));
    spawn_local(async move {
        let t = use_t("f-profile-plus");
        let failed = t.s("stamp-create-failed", "Couldn't create that stamp");
        let answer = api::raw("POST", "/api/stamps", Some(JsValue::from(data)), &[], None).await;
        set_attr(&button, "aria-busy", None);
        match answer {
            Ok(said) if said.ok() => {
                for input in all::<Element>(&form, "input") {
                    set_value(&input, "");
                }
                toast::success(t.s("stamp-created", "Stamp created").to_owned());
                stamps_again(&root, &["[data-stamp-top]", "[data-gallery-rows]"]).await;
            }
            Ok(said) => {
                toast::error(said.body["error"].as_str().unwrap_or(failed).to_owned());
            }
            Err(_) => {
                toast::error(failed.to_owned());
            }
        }
        stamp_ready(&root);
    });
}

/* ── Birthday ────────────────────────────────────────────────────────────── */

fn chosen_day(root: &Element) -> Option<(u32, u32)> {
    let month: u32 = field(root, "[data-birthday] [name=month]").parse().ok()?;
    let day: u32 = field(root, "[data-birthday] [name=day]").parse().ok()?;
    let days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let most = *days.get(month.checked_sub(1)? as usize)?;
    (1..=most).contains(&day).then_some((month, day))
}

fn birthday_ready(root: &Element) {
    if let Some(button) = find::<Element>(root, "[data-birthday-save]") {
        set_attr(&button, "disabled", chosen_day(root).is_none().then_some(""));
    }
}

fn birthday_failed() {
    toast::error(use_t("f-gifting").s("birthday-error", "Couldn't save your birthday").to_owned());
}

fn birthday_busy(root: &Element, busy: bool) {
    for button in all::<Element>(root, "[data-birthday] button") {
        set_attr(&button, "disabled", busy.then_some(""));
    }
    if !busy {
        birthday_ready(root);
    }
}

fn save_birthday(root: Element) {
    let Some((month, day)) = chosen_day(&root) else { return };
    birthday_busy(&root, true);
    spawn_local(async move {
        match api::send::<Value>("PUT", "/api/birthday", &json!({ "month": month, "day": day })).await {
            Ok(_) => {
                if let Some(remove) = find::<Element>(&root, "[data-birthday-remove]") {
                    set_attr(&remove, "hidden", None);
                }
                toast::success(use_t("f-gifting").s("birthday-saved", "Birthday saved").to_owned());
            }
            Err(_) => birthday_failed(),
        }
        birthday_busy(&root, false);
    });
}

fn remove_birthday(root: Element) {
    birthday_busy(&root, true);
    spawn_local(async move {
        match api::act::<Value>("DELETE", "/api/birthday").await {
            Ok(_) => {
                for select in all::<Element>(&root, "[data-birthday] select") {
                    set_value(&select, "");
                }
                if let Some(remove) = find::<Element>(&root, "[data-birthday-remove]") {
                    set_attr(&remove, "hidden", Some(""));
                }
                toast::success(use_t("f-gifting").s("birthday-removed", "Birthday removed").to_owned());
                if let Some(month) = find::<Element>(&root, "[data-birthday] select") {
                    super::dom::focus(&month);
                }
            }
            Err(_) => birthday_failed(),
        }
        birthday_busy(&root, false);
    });
}
