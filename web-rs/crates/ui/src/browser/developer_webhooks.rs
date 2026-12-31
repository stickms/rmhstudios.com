//! The webhook console in the browser (`WebhooksConsole.tsx`, `WebhookDetail.tsx`, `EndpointFormDialog.tsx`,
//! `SecretDialog.tsx`), on the markup of `pages/developer_webhooks.rs`. The signing secret is put into its dialog's
//! field and nowhere else.

use std::cell::Cell;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::api;
use super::developer::{copy, disable, hide, named, pressed, redraw, said, set_value, target, value};
use super::dom::{all, find, set_attr};
use super::listen;
use crate::i18n::{Locale, use_t};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;

thread_local! {
    /// How many times a detail has been asked for, so that an earlier answer does not replace a later one.
    static ASKED: Cell<u32> = const { Cell::new(0) };
}

/// `formatDateTime` with a medium day and a short time, where the reader is.
fn times(within: &Element) {
    let lang = Locale::current().code;
    let options = js_sys::Object::new();
    for (key, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    for time in all::<Element>(within, "time[data-when]") {
        let at = js_sys::Date::new(&time.get_attribute("datetime").unwrap_or_default().into());
        if !at.get_time().is_nan() {
            time.set_text_content(Some(&String::from(at.to_locale_string(lang, &options))));
        }
    }
}

fn list_of(root: &Element) -> Option<Element> {
    find(root, "[data-list]")
}

async fn list_again(root: &Element) {
    let Some(list) = list_of(root) else { return };
    if redraw(&list).await {
        times(&list);
    } else {
        let t = use_t("dev-webhooks");
        toast::error(t.s("console-error-title", "Could not load your endpoints"));
    }
}

fn host(root: &Element) -> Option<Element> {
    find(root, "[data-detail-host]")
}

fn body(root: &Element) -> Option<Element> {
    find(root, "[data-detail-body]")
}

fn template(root: &Element, name: &str) -> String {
    find::<Element>(root, &["template[", name, "]"].concat()).map(|at| at.inner_html()).unwrap_or_default()
}

/// The endpoint that is open.
fn open_id(root: &Element) -> Option<String> {
    host(root)?.get_attribute("data-open")
}

/// What the log is filtered by, as the address of the part writes it.
fn address(root: &Element, id: &str) -> String {
    let chosen = |selector: &str, attribute: &str| {
        find::<Element>(root, selector).and_then(|at| at.get_attribute(attribute)).unwrap_or_default()
    };
    let status = chosen("[data-detail-body] [role=tab][aria-selected=true]", "data-status");
    let event = find::<Element>(root, "[data-filter]").map(|at| value(&at)).unwrap_or_default();
    ["/api/rs/webhook?id=", id, "&status=", &status, "&event=", &event].concat()
}

/// Draws the open endpoint and its log again, or for the first time.
fn detail(root: Element, keep: bool) {
    let (Some(id), Some(holder)) = (open_id(&root), body(&root)) else { return };
    let path = address(&root, &id);
    if !keep {
        holder.set_inner_html(&template(&root, "data-loading"));
    }
    let mine = ASKED.get() + 1;
    ASKED.set(mine);
    spawn_local(async move {
        let answer = api::part(&path).await;
        if ASKED.get() != mine {
            return;
        }
        let Ok(html) = answer else {
            // A log already shown stays; a refresh that failed is said.
            if keep && find::<Element>(&holder, "[data-detail]").is_some() {
                toast::error(use_t("dev-webhooks").s("detail-error-title", "Could not load this endpoint"));
            } else {
                holder.set_inner_html(&template(&root, "data-failed"));
            }
            return;
        };
        // What was open in the log, and the chosen test event, stay.
        let open: Vec<String> =
            all::<Element>(&holder, "details[open]").iter().filter_map(|at| at.get_attribute("data-id")).collect();
        let test = find::<Element>(&holder, "[data-test-event]").map(|at| value(&at));
        let key = document()
            .active_element()
            .filter(|at| holder.contains(Some(at)))
            .and_then(|at| at.get_attribute("data-key"));
        holder.set_inner_html(&html);
        for id in open {
            if let Some(row) = find::<Element>(&holder, &["details[data-id=\"", &id, "\"]"].concat()) {
                set_attr(&row, "open", Some(""));
            }
        }
        if let (Some(test), Some(select)) = (test, find::<Element>(&holder, "[data-test-event]")) {
            set_value(&select, &test);
        }
        times(&holder);
        if let Some(at) = key.and_then(|key| find::<HtmlElement>(&holder, &["[data-key=\"", &key, "\"]"].concat())) {
            let _ = at.focus();
        }
    });
}

fn show(root: &Element, id: Option<&str>) {
    let (Some(list), Some(host)) = (list_of(root), host(root)) else { return };
    set_attr(&host, "data-open", id);
    hide(&list, id.is_some());
    hide(&host, id.is_none());
    ASKED.set(ASKED.get() + 1);
    if let Some(holder) = body(root) {
        holder.set_inner_html("");
    }
}

fn back(root: &Element) {
    let id = open_id(root);
    show(root, None);
    let root = root.clone();
    spawn_local(async move {
        list_again(&root).await;
        let row = id.and_then(|id| find::<HtmlElement>(&root, &["[data-id=\"", &id, "\"] [data-do=open]"].concat()));
        if let Some(row) = row {
            let _ = row.focus();
        }
    });
}

/// After a change: whichever of the two is on screen.
fn again(root: &Element) {
    if open_id(root).is_some() {
        detail(root.clone(), true);
    } else {
        let root = root.clone();
        spawn_local(async move { list_again(&root).await });
    }
}

fn secret_dialog(root: &Element, secret: &str, rotated: bool) {
    let html = template(root, "data-secret-dialog");
    let Some(open) = Dialog::open(Look::new(dialog::SM_MD), &html, || {}) else { return };
    let content = open.content();
    if let Some(title) = find::<Element>(content, "[data-dialog-title]") {
        let words = title.get_attribute(if rotated { "data-rotated" } else { "data-created" });
        title.set_text_content(words.as_deref());
    }
    if let Some(overlap) = find::<Element>(content, "[data-overlap]") {
        hide(&overlap, !rotated);
    }
    if let Some(field) = find::<HtmlInputElement>(content, "[data-secret]") {
        field.set_value(secret);
    }
    open.on("focusin", |_, event| {
        if let Some(field) = event.target().and_then(|at| at.dyn_into::<HtmlInputElement>().ok()) {
            field.select();
        }
    });
    let secret = secret.to_owned();
    open.on("click", move |_, event| {
        if let Some((button, act)) = pressed(&event)
            && act == "copy-secret"
        {
            copy(&button, secret.clone());
        }
    });
}

#[derive(Deserialize)]
struct Saved {
    secret: Option<String>,
}

/// The events chosen in the form, `*` standing for all of them.
fn chosen(form: &Element) -> Vec<String> {
    if find::<HtmlInputElement>(form, "[data-every]").is_some_and(|all| all.checked()) {
        return vec!["*".to_owned()];
    }
    all::<HtmlInputElement>(form, "[name=event]")
        .into_iter()
        .filter(HtmlInputElement::checked)
        .map(|at| at.value())
        .collect()
}

fn weigh(form: &Element) {
    let every = find::<HtmlInputElement>(form, "[data-every]").is_some_and(|all| all.checked());
    for input in all::<HtmlInputElement>(form, "[name=event]") {
        input.set_disabled(every);
        if every {
            input.set_checked(true);
        }
    }
    if let Some(submit) = find::<Element>(form, "button[type=submit]") {
        let ready = !named(form, "url").trim().is_empty() && !chosen(form).is_empty();
        disable(&submit, !ready || form.has_attribute("data-busy"));
    }
}

/// The dialog that makes an endpoint, or edits the one that is open.
fn form(root: &Element, editing: bool) {
    let html = template(root, "data-form");
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_MD), &html, || {}) else { return };
    let t = use_t("dev-webhooks");
    let content = dialog.content().clone();
    let Some(form) = find::<Element>(&content, "form") else { return };
    let mut id = None;
    if editing && let Some(held) = find::<Element>(root, "[data-detail]") {
        id = held.get_attribute("data-detail");
        if let Some(title) = find::<Element>(&form, "[data-dialog-title]") {
            title.set_text_content(Some(t.s("form-title-edit", "Edit endpoint")));
        }
        if let Some(submit) = find::<Element>(&form, "button[type=submit]") {
            submit.set_text_content(Some(t.s("form-save", "Save changes")));
        }
        for (name, attribute) in [("url", "data-url"), ("description", "data-description")] {
            if let Some(field) = find::<Element>(&form, &["[name=", name, "]"].concat()) {
                set_value(&field, &held.get_attribute(attribute).unwrap_or_default());
            }
        }
        let events: Vec<String> =
            held.get_attribute("data-events").and_then(|e| serde_json::from_str(&e).ok()).unwrap_or_default();
        if let Some(every) = find::<HtmlInputElement>(&form, "[data-every]") {
            every.set_checked(events.iter().any(|e| e == "*"));
        }
        for input in all::<HtmlInputElement>(&form, "[name=event]") {
            input.set_checked(events.contains(&input.value()));
        }
    }
    weigh(&form);
    dialog.on("input", |content, _| {
        if let Some(form) = find::<Element>(content, "form") {
            weigh(&form);
        }
    });
    dialog.on("change", |content, event| {
        if let Some(form) = find::<Element>(content, "form") {
            // "All events" unticked leaves none, as React does.
            if target(&event).is_some_and(|at| at.has_attribute("data-every"))
                && !find::<HtmlInputElement>(&form, "[data-every]").is_some_and(|all| all.checked())
            {
                for input in all::<HtmlInputElement>(&form, "[name=event]") {
                    input.set_checked(false);
                }
            }
            weigh(&form);
        }
    });
    let (open, root) = (dialog.clone(), root.clone());
    dialog.on("submit", move |_, event: Event| {
        event.prevent_default();
        let events = chosen(&form);
        let url = named(&form, "url").trim().to_owned();
        if url.is_empty() || events.is_empty() || form.has_attribute("data-busy") {
            return;
        }
        let description = named(&form, "description").trim().to_owned();
        let mut sent = json!({ "url": url, "events": events, "description": description });
        let (method, path) = match &id {
            Some(id) => {
                if description.is_empty() {
                    sent["description"] = Value::Null;
                }
                ("PATCH", ["/api/developer/webhooks/", id].concat())
            }
            None => ("POST", "/api/developer/webhooks".to_owned()),
        };
        set_attr(&form, "data-busy", Some(""));
        weigh(&form);
        if let Some(line) = find::<Element>(&form, "[data-error]") {
            hide(&line, true);
        }
        let (form, open, root) = (form.clone(), open.clone(), root.clone());
        spawn_local(async move {
            match api::send::<Saved>(method, &path, &sent).await {
                Ok(saved) => {
                    open.close();
                    again(&root);
                    if let Some(secret) = saved.secret {
                        secret_dialog(&root, &secret, false);
                    }
                }
                Err(error) => {
                    set_attr(&form, "data-busy", None);
                    weigh(&form);
                    if let Some(line) = find::<Element>(&form, "[data-error]") {
                        let t = use_t("dev-webhooks");
                        line.set_text_content(Some(&said(&error, t.s("form-error", "Could not save the endpoint."))));
                        hide(&line, false);
                    }
                }
            }
        });
    });
}

fn enable(root: Element, button: Element, id: String, on: bool, failed: &'static str) {
    disable(&button, true);
    spawn_local(async move {
        let path = ["/api/developer/webhooks/", &id].concat();
        match api::send::<Value>("PATCH", &path, &json!({ "enabled": on })).await {
            Ok(_) => again(&root),
            Err(error) => {
                toast::error(said(&error, failed));
                disable(&button, false);
            }
        }
    });
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    status: String,
    response_status: Option<u16>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Tested {
    delivery: Delivery,
}

fn test(root: Element, button: Element, id: String) {
    let event = find::<Element>(&root, "[data-test-event]").map(|at| value(&at)).unwrap_or_default();
    let query = if event == "ping" || event.is_empty() { String::new() } else { ["?event=", &event].concat() };
    disable(&button, true);
    spawn_local(async move {
        let t = use_t("dev-webhooks");
        let path = ["/api/developer/webhooks/", &id, "/test", &query].concat();
        match api::act::<Tested>("POST", &path).await {
            Ok(Tested { delivery }) => {
                again(&root);
                if delivery.status == "DELIVERED" {
                    let code = delivery.response_status.unwrap_or(0);
                    toast::success(t.with(
                        "detail-test-ok",
                        "Test event delivered (HTTP {{status}}).",
                        &[("status", &code)],
                    ));
                } else {
                    let why = delivery.error.unwrap_or_default();
                    toast::error(t.with(
                        "detail-test-failed",
                        "Test event not delivered: {{error}}",
                        &[("error", &why)],
                    ));
                }
            }
            Err(error) => {
                toast::error(said(&error, t.s("detail-test-error", "Could not send the test event.")));
            }
        }
        disable(&button, false);
    });
}

fn redeliver(root: Element, button: Element, id: String) {
    disable(&button, true);
    spawn_local(async move {
        let t = use_t("dev-webhooks");
        let path = ["/api/developer/webhooks/deliveries/", &id, "/redeliver"].concat();
        match api::act::<Value>("POST", &path).await {
            Ok(_) => {
                again(&root);
                toast::success(t.s("detail-redelivered", "Sent again as a new delivery."));
            }
            Err(error) => {
                toast::error(said(&error, t.s("detail-redeliver-error", "Could not redeliver.")));
            }
        }
        disable(&button, false);
    });
}

fn rotate(root: Element, id: String) {
    spawn_local(async move {
        let t = use_t("dev-webhooks");
        let agreed = confirm(Confirm {
            title: t.s("detail-rotate-title", "Rotate the signing secret?").to_owned(),
            description: Some(
                t.s(
                    "detail-rotate-body",
                    "You get a new secret now. The current one keeps working for 24 hours, and every delivery carries both signatures until then.",
                )
                .to_owned(),
            ),
            confirm_label: Some(t.s("detail-rotate-confirm", "Rotate secret").to_owned()),
            ..Confirm::default()
        })
        .await;
        if !agreed {
            return;
        }
        match api::act::<Saved>("POST", &["/api/developer/webhooks/", &id, "/rotate"].concat()).await {
            Ok(saved) => {
                again(&root);
                secret_dialog(&root, saved.secret.as_deref().unwrap_or_default(), true);
            }
            Err(error) => {
                toast::error(said(&error, t.s("detail-rotate-error", "Could not rotate the secret.")));
            }
        }
    });
}

fn remove(root: Element, id: String) {
    let url = find::<Element>(&root, "[data-detail]").and_then(|at| at.get_attribute("data-url")).unwrap_or_default();
    spawn_local(async move {
        let t = use_t("dev-webhooks");
        let agreed = confirm(Confirm {
            title: t.s("detail-delete-title", "Delete this endpoint?").to_owned(),
            description: Some(
                t.with(
                    "detail-delete-body",
                    "Delete {{url}} and its delivery log. This cannot be undone.",
                    &[("url", &url)],
                )
                .into_owned(),
            ),
            confirm_label: Some(t.s("detail-delete-confirm", "Delete endpoint").to_owned()),
            danger: true,
            ..Confirm::default()
        })
        .await;
        if !agreed {
            return;
        }
        match api::act::<Value>("DELETE", &["/api/developer/webhooks/", &id].concat()).await {
            Ok(_) => back(&root),
            Err(error) => {
                toast::error(said(&error, t.s("detail-delete-error", "Could not delete the endpoint.")));
            }
        }
    });
}

fn more(root: Element, button: Element, id: String) {
    let cursor = button.get_attribute("data-cursor").unwrap_or_default();
    let path = [&address(&root, &id), "&cursor=", &cursor].concat();
    disable(&button, true);
    spawn_local(async move {
        let row = button.closest("li").ok().flatten();
        match api::part(&path).await {
            Ok(html) if row.as_ref().is_some_and(|r| r.is_connected()) => {
                if let Some(row) = row {
                    let _ = row.insert_adjacent_html("beforebegin", &html);
                    if let Some(list) = row.parent_element() {
                        times(&list);
                    }
                    row.remove();
                }
            }
            Ok(_) => {}
            Err(_) => {
                toast::error(use_t("dev-webhooks").s("detail-error-title", "Could not load this endpoint"));
                disable(&button, false);
            }
        }
    });
}

fn choose(root: &Element, tab: &Element) {
    for other in all::<Element>(root, "[data-detail-body] [role=tab]") {
        let on = other == *tab;
        set_attr(&other, "aria-selected", Some(if on { "true" } else { "false" }));
        set_attr(&other, "tabindex", Some(if on { "0" } else { "-1" }));
    }
    detail(root.clone(), true);
}

fn click(root: &Element, event: &Event) {
    if let Some(tab) = target(event).and_then(|at| at.closest("[role=tab]").ok().flatten()) {
        return choose(root, &tab);
    }
    let Some((at, act)) = pressed(event) else { return };
    let row = at.closest("[data-id]").ok().flatten().and_then(|row| row.get_attribute("data-id"));
    let open = open_id(root);
    let toggled = at.get_attribute("aria-checked").as_deref() != Some("true");
    let t = use_t("dev-webhooks");
    match (act.as_str(), open) {
        ("create", _) => form(root, false),
        ("refresh", _) => again(root),
        ("back", _) => back(root),
        ("retry", None) => again(root),
        ("retry" | "reload", Some(_)) => detail(root.clone(), find::<Element>(root, "[data-detail]").is_some()),
        ("open", None) => {
            if let Some(id) = row {
                show(root, Some(&id));
                detail(root.clone(), false);
                if let Some(back) = find::<HtmlElement>(root, "[data-do=back]") {
                    let _ = back.focus();
                }
            }
        }
        ("toggle", None) => {
            if let Some(id) = row {
                let failed = t.s("console-toggle-failed", "Could not change the endpoint.");
                enable(root.clone(), at, id, toggled, failed);
            }
        }
        ("toggle" | "enable", Some(id)) => {
            let failed = t.s("detail-toggle-failed", "Could not change the endpoint.");
            let on = act == "enable" || toggled;
            enable(root.clone(), at, id, on, failed);
        }
        ("test", Some(id)) => test(root.clone(), at, id),
        ("edit", Some(_)) => form(root, true),
        ("rotate", Some(id)) => rotate(root.clone(), id),
        ("delete", Some(id)) => remove(root.clone(), id),
        ("more", Some(id)) => more(root.clone(), at, id),
        ("redeliver", Some(_)) => {
            if let Some(id) = row {
                redeliver(root.clone(), at, id);
            }
        }
        _ => {}
    }
}

/// The arrows move between the status tabs, as in the site's own strips.
fn arrows(root: &Element, event: &Event) {
    let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
    let Some(tab) = target(event).filter(|at| at.get_attribute("role").as_deref() == Some("tab")) else { return };
    let forward = if Locale::current().dir() == "rtl" { "ArrowLeft" } else { "ArrowRight" };
    let tabs = all::<HtmlElement>(root, "[data-detail-body] [role=tab]");
    let Some(at) = tabs.iter().position(|t| t.is_same_node(Some(&tab))) else { return };
    let next = match key.key().as_str() {
        "Home" => 0,
        "End" => tabs.len() - 1,
        k if k == forward => (at + 1) % tabs.len(),
        "ArrowLeft" | "ArrowRight" => (at + tabs.len() - 1) % tabs.len(),
        _ => return,
    };
    event.prevent_default();
    let _ = tabs[next].focus();
    choose(root, &tabs[next]);
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-dev=webhooks]") else { return };
    times(&root);
    let held = root.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        if target(&event).is_some_and(|at| at.has_attribute("data-filter")) {
            detail(held.clone(), true);
        }
    });
    let held = root.clone();
    listen(&root, "keydown", false, move |event| arrows(&held, &event));
}
