//! One listener of each kind on the page's root. After a write the page is asked for again, and what the server draws
//! takes the place of what is there (the React page's `router.invalidate()`); what the reader typed, opened and focused
//! is put back.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use site_ui::address::segment;
use site_ui::browser::{api, dom, listen};
use site_ui::islands::toast;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlInputElement, HtmlSelectElement, KeyboardEvent};

use crate::browser::shell::{self, Question};

/// As long as `api()` waits.
const WAIT: u32 = 15_000;

struct State {
    root: Element,
    /// The row opened to its details (companies, health).
    open: RefCell<Option<String>>,
    /// Only the newest answer is drawn.
    drawn: Cell<u32>,
    /// Taking a focused field away blurs it, which is not the reader leaving it.
    swapping: Cell<bool>,
    typing: Cell<Option<TimeoutHandle>>,
}

type Page = Rc<State>;

pub(super) fn attach(root: Element) {
    let page: Page = Rc::new(State {
        root,
        open: RefCell::new(None),
        drawn: Cell::new(0),
        swapping: Cell::new(false),
        typing: Cell::new(None),
    });
    for name in ["click", "change", "input", "focusout", "keydown"] {
        let held = page.clone();
        listen(&page.root, name, false, move |event| heard(&held, name, &event));
    }
    sync(&page);
}

fn heard(page: &Page, name: &str, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if page.swapping.get() {
        return;
    }
    match name {
        "click" => {
            if let Ok(Some(pressed)) = target.closest("[data-act]") {
                press(page, &pressed);
            }
        }
        "input" => {
            if target.get_attribute("data-pref").as_deref() == Some("relevanceThreshold") {
                if let Some(shown) = dom::find::<Element>(&page.root, "[data-shown]:not([data-ladder-manage])") {
                    shown.set_text_content(Some(&value(&target)));
                }
            } else if target.has_attribute("data-search") {
                searched(page, value(&target));
            }
        }
        "change" => changed(page, &target),
        "focusout" => left(page, &target),
        "keydown" => key(page, &target, event.unchecked_ref()),
        _ => {}
    }
}

fn value(field: &Element) -> String {
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else {
        field.dyn_ref::<HtmlSelectElement>().map(HtmlSelectElement::value).unwrap_or_default()
    }
}

fn set_value(field: &Element, to: &str) {
    if let Some(input) = field.dyn_ref::<HtmlInputElement>() {
        input.set_value(to);
    } else if let Some(select) = field.dyn_ref::<HtmlSelectElement>() {
        select.set_value(to);
    }
}

fn say(page: &Page, name: &str) -> String {
    page.root.get_attribute(name).unwrap_or_default()
}

fn error(page: &Page, words: Option<&str>) {
    let Some(line) = dom::find::<Element>(&page.root, "[data-error]") else { return };
    line.set_text_content(words);
    dom::set_attr(&line, "hidden", words.is_none().then_some(""));
}

fn pressed(element: &Element) -> bool {
    element.get_attribute("aria-pressed").as_deref() == Some("true")
}

fn flip(element: &Element, name: &str) -> bool {
    let on = element.get_attribute(name).as_deref() != Some("true");
    dom::set_attr(element, name, Some(if on { "true" } else { "false" }));
    on
}

/// `Button`'s `loading`: it cannot be pressed, and shows its other face.
fn busy(button: &Element, on: bool) {
    dom::set_attr(button, "disabled", on.then_some(""));
    dom::set_attr(button, "aria-busy", on.then_some("true"));
    let (Some(rest), Some(wait)) =
        (dom::find::<Element>(button, "[data-face=rest]"), dom::find::<Element>(button, "[data-face=busy]"))
    else {
        return;
    };
    let _ = rest.class_list().toggle_with_force("is-hidden", on);
    let _ = wait.class_list().toggle_with_force("is-invisible", !on);
    dom::set_attr(&wait, "aria-hidden", (!on).then_some("true"));
    if let Ok(Some(spinner)) = wait.query_selector("svg") {
        let _ = spinner.class_list().toggle_with_force("lx-spin", on);
    }
}

/// What follows from a field: the weight of a block keyword, the watch and review buttons.
fn sync(page: &Page) {
    let root = &page.root;
    let field = |selector: &str| dom::find::<Element>(root, selector);
    if let (Some(kind), Some(weight)) = (field("[data-keep=type]"), field("[data-keep=weight]")) {
        dom::set_attr(&weight, "disabled", (value(&kind) == "block").then_some(""));
    }
    if let (Some(choice), Some(watch)) = (field("[data-choice]"), field("[data-act=watch]")) {
        dom::set_attr(&watch, "disabled", value(&choice).is_empty().then_some(""));
    }
    if let Some(consent) = field("[data-consent]") {
        let agreed = consent.unchecked_ref::<HtmlInputElement>().checked();
        for button in dom::all::<Element>(root, "[data-act=analyze]:not([aria-busy])") {
            dom::set_attr(&button, "disabled", (!agreed).then_some(""));
        }
    }
}

/// Opens the row's details, or closes them. One at a time.
fn unfold(page: &Page, id: &str, open: bool) {
    for row in dom::all::<Element>(&page.root, "tr[data-opened]") {
        row.remove();
    }
    for button in dom::all::<Element>(&page.root, "[data-act=expand]") {
        let on = open && button.get_attribute("data-value").as_deref() == Some(id);
        dom::set_attr(&button, "aria-expanded", Some(if on { "true" } else { "false" }));
        let words = button.get_attribute(if on { "data-hide" } else { "data-show" });
        if let Ok(Some(label)) = button.query_selector("span") {
            label.set_text_content(words.as_deref());
        }
        if !on {
            continue;
        }
        let templates = dom::all::<web_sys::HtmlTemplateElement>(&page.root, "template[data-detail]");
        let template = templates.iter().find(|t| t.get_attribute("data-detail").as_deref() == Some(id));
        let detail = template.and_then(|t| t.content().first_element_child());
        let (Some(detail), Ok(Some(row))) = (detail, button.closest("tr")) else { continue };
        let Ok(copy) = detail.clone_node_with_deep(true) else { continue };
        let copy: Element = copy.unchecked_into();
        dom::set_attr(&copy, "data-opened", Some(""));
        let _ = row.after_with_node_1(&copy);
        shell::tell(&copy);
    }
}

fn shown(page: &Page) -> usize {
    page.root.get_attribute("data-shown").and_then(|n| n.parse().ok()).unwrap_or(25)
}

/// This page as the server draws it now.
async fn refresh(page: &Page) {
    let turn = page.drawn.get() + 1;
    page.drawn.set(turn);
    let location = window().location();
    let mut url = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
    if shown(page) > 25 {
        url.push(if url.contains('?') { '&' } else { '?' });
        url += &format!("shown={}", shown(page));
    }
    let fresh = dom::served(&url).await.and_then(|doc| doc.query_selector("[data-ladder-manage]").ok().flatten());
    if page.drawn.get() != turn {
        return;
    }
    // Signed out, no longer staff, or the server could not draw it: the browser's own way says so.
    let Some(fresh) = fresh else {
        let _ = location.reload();
        return;
    };
    let root = &page.root;
    let kept: Vec<(String, String, bool)> = dom::all::<Element>(root, "[data-keep]")
        .iter()
        .filter_map(|field| {
            let checked = field.dyn_ref::<HtmlInputElement>().is_some_and(HtmlInputElement::checked);
            Some((field.get_attribute("data-keep")?, value(field), checked))
        })
        .collect();
    let focused = document()
        .active_element()
        .filter(|at| root.contains(Some(at)))
        .and_then(|at| Some((at.get_attribute("data-k")?, value(&at), at)));
    page.swapping.set(true);
    root.set_inner_html(&fresh.inner_html());
    page.swapping.set(false);
    for field in dom::all::<Element>(root, "[data-keep]") {
        let name = field.get_attribute("data-keep");
        let Some((_, was, checked)) = kept.iter().find(|(key, ..)| Some(key) == name.as_ref()) else { continue };
        match field.dyn_ref::<HtmlInputElement>() {
            Some(input) if input.type_() == "checkbox" => input.set_checked(*checked),
            _ => set_value(&field, was),
        }
    }
    if let Some((key, was, old)) = focused {
        let again = dom::all::<Element>(root, "[data-k]")
            .into_iter()
            .find(|e| e.get_attribute("data-k").as_deref() == Some(&key));
        if let Some(again) = again {
            let typed =
                old.dyn_ref::<HtmlInputElement>().is_some_and(|i| matches!(&*i.type_(), "text" | "search" | "number"));
            if typed {
                set_value(&again, &was);
            }
            dom::focus(&again);
        }
    }
    let open = page.open.borrow().clone();
    if let Some(id) = open {
        unfold(page, &id, true);
    }
    shell::tell(root);
    sync(page);
}

/// Sends, asks for the page again, and then says what went wrong, if anything did. `fallback` is for a refusal that
/// brings no words.
fn write(page: &Page, method: &'static str, path: &'static str, body: Value, fallback: String) {
    error(page, None);
    let page = page.clone();
    leptos::task::spawn_local(async move {
        let failed = match api::send::<Value>(method, path, &body).await {
            Ok(said) if said["ok"] == false => {
                Some(said["error"].as_str().map_or_else(|| fallback.clone(), str::to_owned))
            }
            Ok(_) => None,
            Err(refused) => Some(refused.message.unwrap_or_else(|| fallback.clone())),
        };
        refresh(&page).await;
        if let Some(words) = failed {
            let template = say(&page, "data-say-resolve");
            if template.is_empty() {
                error(&page, Some(&words));
            } else {
                error(&page, Some(&template.replace("{{error}}", &words)));
            }
        }
    });
}

fn prefs(page: &Page, patch: Value) {
    let fallback = say(page, "data-say-save");
    write(page, "PATCH", "/api/rmhladder/settings", patch, fallback);
}

fn keyword(page: &Page, change: Value) {
    write(page, "POST", "/api/rmhladder/settings/keywords", change, String::new());
}

fn company(page: &Page, change: Value, fallback: &str) {
    let fallback = say(page, fallback);
    write(page, "POST", "/api/rmhladder/companies", change, fallback);
}

fn add_keyword(page: &Page) {
    let root = &page.root;
    let field = |name: &str| dom::find::<Element>(root, &["[data-keep=", name, "]"].concat());
    let (Some(text), Some(kind), Some(weight)) = (field("keyword"), field("type"), field("weight")) else { return };
    let word = value(&text).trim().to_lowercase();
    if word.is_empty() {
        return;
    }
    set_value(&text, "");
    let weight = value(&weight).parse::<f64>().unwrap_or(0.0);
    keyword(page, json!({ "kind": "upsert", "keyword": word, "type": value(&kind), "weight": weight }));
}

fn address(path: &str) {
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(path));
    }
}

fn searched(page: &Page, q: String) {
    if let Some(timer) = page.typing.take() {
        timer.clear();
    }
    let held = page.clone();
    let wait = set_timeout_with_handle(
        move || {
            let query = if q.is_empty() { String::new() } else { ["?q=", &segment(&q)].concat() };
            address(&["/rmhladder/companies", &query].concat());
            // A new set of results starts at the top again.
            dom::set_attr(&held.root, "data-shown", Some("25"));
            let held = held.clone();
            leptos::task::spawn_local(async move { refresh(&held).await });
        },
        Duration::from_millis(300),
    );
    page.typing.set(wait.ok());
}

fn tab(page: &Page, id: &str) {
    for button in dom::all::<Element>(&page.root, "[role=tab]") {
        let on = button.get_attribute("data-value").as_deref() == Some(id);
        dom::set_attr(&button, "aria-selected", Some(if on { "true" } else { "false" }));
        dom::set_attr(&button, "tabindex", Some(if on { "0" } else { "-1" }));
        let _ = button.class_list().toggle_with_force("is-active", on);
    }
    address(if id == "resolved" { "/rmhladder/review?tab=resolved" } else { "/rmhladder/review" });
    let page = page.clone();
    leptos::task::spawn_local(async move { refresh(&page).await });
}

fn press(page: &Page, button: &Element) {
    if button.has_attribute("disabled") {
        return;
    }
    let act = button.get_attribute("data-act").unwrap_or_default();
    let id = button.get_attribute("data-value").unwrap_or_default();
    match act.as_str() {
        "program" => {
            flip(button, "aria-pressed");
            let chosen: Vec<String> = dom::all::<Element>(&page.root, "[data-act=program]")
                .iter()
                .filter(|b| pressed(b))
                .filter_map(|b| b.get_attribute("data-value"))
                .collect();
            prefs(page, json!({ "preferredProgramTypes": chosen }));
        }
        "digest" => {
            for other in dom::all::<Element>(&page.root, "[data-act=digest]") {
                dom::set_attr(&other, "aria-pressed", Some("false"));
            }
            dom::set_attr(button, "aria-pressed", Some("true"));
            prefs(page, json!({ "digestFrequency": id }));
        }
        "channel" => {
            let on = flip(button, "aria-pressed");
            prefs(page, json!({ id: on }));
        }
        "calendar" => {
            let on = flip(button, "aria-checked");
            prefs(page, json!({ "calendarInFeed": on }));
        }
        "add-keyword" => add_keyword(page),
        "drop-keyword" => {
            let kind = button.get_attribute("data-type").unwrap_or_default();
            if let Ok(Some(chip)) = button.closest("span") {
                dom::set_attr(&chip, "hidden", Some(""));
            }
            keyword(page, json!({ "kind": "delete", "keyword": id, "type": kind }));
        }
        "watch" => {
            let Some(choice) = dom::find::<Element>(&page.root, "[data-choice]") else { return };
            let company = value(&choice);
            if company.is_empty() {
                return;
            }
            set_value(&choice, "");
            keyword(page, json!({ "kind": "watchlist", "companyId": company, "on": true }));
        }
        "unwatch" => keyword(page, json!({ "kind": "watchlist", "companyId": id, "on": false })),
        "search-alerts" => {
            let Ok(body) = serde_json::from_str::<Value>(&id) else { return };
            let fallback = say(page, "data-say-search");
            search(page, "POST", "/api/rmhladder/searches".into(), Some(body), fallback);
        }
        "search-delete" => {
            let fallback = say(page, "data-say-delete");
            let path = ["/api/rmhladder/searches?id=", &segment(&id)].concat();
            search(page, "DELETE", path, None, fallback);
        }
        // The link is followed; the mark is sent so that it outlives the page.
        "read" => {
            let body = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&body, &"alertId".into(), &id.into());
            api::beacon("/api/rmhladder/alerts", &body);
        }
        "read-here" => write(page, "POST", "/api/rmhladder/alerts", json!({ "alertId": id }), String::new()),
        "read-all" => write(page, "POST", "/api/rmhladder/alerts", json!({}), String::new()),
        "analyze" => analyze(page, button, id),
        "delete" => remove(page, button, id),
        "confirm" => confirm(page, button, id),
        "priority" => {
            let Some(level) = button.get_attribute("data-to").and_then(|n| n.parse::<i64>().ok()) else { return };
            company(page, json!({ "kind": "priority", "companyId": id, "priorityLevel": level }), "data-say-priority");
        }
        "enabled" => {
            let on = flip(button, "aria-checked");
            let id = button.get_attribute("data-k").and_then(|k| k.strip_prefix("enabled:").map(str::to_owned));
            if let Some(id) = id {
                company(page, json!({ "kind": "enabled", "companyId": id, "enabled": on }), "data-say-enabled");
            }
        }
        "star" => {
            let on = flip(button, "aria-pressed");
            company(page, json!({ "kind": "watchlist", "companyId": id, "on": on }), "data-say-watch");
        }
        "expand" => {
            let open = page.open.borrow().as_deref() != Some(&id);
            *page.open.borrow_mut() = open.then(|| id.clone());
            unfold(page, &id, open);
        }
        "more" => {
            dom::set_attr(&page.root, "data-shown", Some(&(shown(page) + 25).to_string()));
            let page = page.clone();
            leptos::task::spawn_local(async move { refresh(&page).await });
        }
        "tab" => tab(page, &id),
        "resolve" => {
            let resolution = button.get_attribute("data-to").unwrap_or_default();
            if let Ok(Some(row)) = button.closest("[data-task]") {
                dom::set_attr(&row, "hidden", Some(""));
            }
            let body = json!({ "taskId": id, "resolution": resolution });
            write(page, "POST", "/api/rmhladder/review", body, "unknown error".into());
        }
        _ => {}
    }
}

/// A saved search changed or deleted: only a refusal is said, in the page's words.
fn search(page: &Page, method: &'static str, path: String, body: Option<Value>, fallback: String) {
    let page = page.clone();
    leptos::task::spawn_local(async move {
        let sent = match &body {
            Some(body) => api::send::<Value>(method, &path, body).await,
            None => api::act::<Value>(method, &path).await,
        };
        match sent {
            Ok(_) => refresh(&page).await,
            Err(_) => error(&page, Some(&fallback)),
        }
    });
}

/// One resume call. `Err` holds the words for the toast.
async fn call(method: &str, path: &str, body: Option<Value>, fallback: &str, lost: &str) -> Result<(), String> {
    let json = body.is_some();
    let body = body.map(|b| JsValue::from_str(&b.to_string()));
    let headers: &[(&str, &str)] = if json { &[("content-type", "application/json")] } else { &[] };
    match api::raw(method, path, body, headers, Some(WAIT)).await {
        Ok(answer) if answer.ok() => Ok(()),
        Ok(answer) => Err(answer.body["error"].as_str().filter(|s| !s.is_empty()).unwrap_or(fallback).to_owned()),
        Err(_) => Err(lost.to_owned()),
    }
}

fn analyze(page: &Page, button: &Element, id: String) {
    let version = button.get_attribute("data-version").unwrap_or_default();
    busy(button, true);
    let (page, button) = (page.clone(), button.clone());
    leptos::task::spawn_local(async move {
        let path = ["/api/rmhladder/resume/", &segment(&id), "/analyze"].concat();
        let lost = say(&page, "data-say-unreviewed");
        match call("POST", &path, Some(json!({ "versionId": version })), "Review failed", &lost).await {
            Ok(()) => {
                toast::success(say(&page, "data-say-ready"));
                refresh(&page).await;
            }
            Err(words) => {
                toast::error(words);
                busy(&button, false);
                sync(&page);
            }
        }
    });
}

fn confirm(page: &Page, button: &Element, id: String) {
    let version = button.get_attribute("data-version").unwrap_or_default();
    let Ok(Some(form)) = button.closest("[data-profile]") else { return };
    let profile = form.get_attribute("data-profile").and_then(|p| serde_json::from_str::<Value>(&p).ok());
    let Some(mut profile) = profile else { return };
    let typed = |name: &str| dom::find::<Element>(&form, &["[data-field=", name, "]"].concat()).map(|f| value(&f));
    if let Some(headline) = typed("headline") {
        profile["headline"] = headline.into();
    }
    if let Some(years) = typed("years") {
        profile["yearsExperience"] = years.parse::<f64>().map_or(Value::Null, |n| json!(n));
    }
    if let Some(skills) = typed("skills") {
        profile["skills"] = skills.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().into();
    }
    busy(button, true);
    let (page, button) = (page.clone(), button.clone());
    leptos::task::spawn_local(async move {
        let path = ["/api/rmhladder/resume/", &segment(&id), "/confirm"].concat();
        let body = json!({ "versionId": version, "profile": profile });
        match call("POST", &path, Some(body), "Confirmation failed", "Confirmation failed").await {
            Ok(()) => {
                toast::success(say(&page, "data-say-matched"));
                refresh(&page).await;
            }
            Err(words) => {
                toast::error(words);
                busy(&button, false);
            }
        }
    });
}

fn remove(page: &Page, button: &Element, id: String) {
    let (page, button) = (page.clone(), button.clone());
    leptos::task::spawn_local(async move {
        let question = Question {
            title: say(&page, "data-say-question"),
            description: None,
            confirm: None,
            cancel: None,
            danger: true,
        };
        if !shell::confirm(question).await {
            return;
        }
        busy(&button, true);
        let path = ["/api/rmhladder/resume/", &segment(&id)].concat();
        let lost = say(&page, "data-say-undeleted");
        match call("DELETE", &path, None, "Delete failed", &lost).await {
            Ok(()) => {
                toast::success(say(&page, "data-say-deleted"));
                refresh(&page).await;
            }
            Err(words) => {
                toast::error(words);
                busy(&button, false);
            }
        }
    });
}

fn upload(page: &Page, input: &HtmlInputElement) {
    let Some(file) = input.files().and_then(|files| files.get(0)) else { return };
    let Ok(form) = web_sys::FormData::new() else { return };
    if form.append_with_blob_and_filename("resume", &file, &file.name()).is_err() {
        return;
    }
    input.set_value("");
    input.set_disabled(true);
    let label = dom::find::<Element>(&page.root, "[data-upload-label]");
    let was = label.as_ref().and_then(|l| l.text_content());
    if let Some(label) = &label {
        label.set_text_content(label.get_attribute("data-busy").as_deref());
    }
    let (page, input) = (page.clone(), input.clone());
    leptos::task::spawn_local(async move {
        match api::raw("POST", "/api/rmhladder/resume", Some(form.into()), &[], None).await {
            Ok(answer) if answer.ok() => {
                toast::success(say(&page, "data-say-uploaded"));
                refresh(&page).await;
                return;
            }
            Ok(answer) => {
                toast::error(
                    answer.body["error"].as_str().filter(|s| !s.is_empty()).unwrap_or("Upload failed").to_owned(),
                );
            }
            Err(_) => {
                toast::error(say(&page, "data-say-unuploaded"));
            }
        }
        input.set_disabled(false);
        if let Some(label) = label {
            label.set_text_content(was.as_deref());
        }
    });
}

fn changed(page: &Page, field: &Element) {
    if field.has_attribute("data-upload") {
        upload(page, field.unchecked_ref());
        return;
    }
    match field.get_attribute("data-pref").as_deref() {
        // Sent when let go of, by pointer or keys.
        Some("relevanceThreshold") => {
            if let Ok(n) = value(field).parse::<i64>() {
                prefs(page, json!({ "relevanceThreshold": n }));
            }
        }
        Some(name) => {
            let hour = value(field).parse::<i64>().ok();
            prefs(page, json!({ name: hour }));
        }
        None => sync(page),
    }
}

/// The text fields of the settings are saved as they are left, when they changed.
fn left(page: &Page, field: &Element) {
    let Some(name) = field.get_attribute("data-blur") else { return };
    let Some(input) = field.dyn_ref::<HtmlInputElement>() else { return };
    let now = input.value();
    if now == input.default_value() {
        return;
    }
    input.set_default_value(&now);
    let patch = match name.as_str() {
        "preferredCities" => {
            let cities: Vec<&str> = now.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
            json!({ name: cities })
        }
        "timezone" => {
            let zone = now.trim();
            json!({ name: if zone.is_empty() { "America/New_York" } else { zone } })
        }
        _ => json!({ name: now.parse::<f64>().ok() }),
    };
    prefs(page, patch);
}

fn key(page: &Page, target: &Element, event: &KeyboardEvent) {
    let key = event.key();
    if key == "Enter" && target.get_attribute("data-keep").as_deref() == Some("keyword") {
        add_keyword(page);
    } else if target.get_attribute("role").as_deref() == Some("tab") && matches!(&*key, "ArrowLeft" | "ArrowRight") {
        // Two tabs: either arrow goes to the other one, in both directions of writing.
        event.prevent_default();
        let other = if target.get_attribute("data-value").as_deref() == Some("open") { "resolved" } else { "open" };
        if let Some(button) = dom::find::<Element>(&page.root, &["[role=tab][data-value=", other, "]"].concat()) {
            dom::focus(&button);
        }
        tab(page, other);
    }
}
