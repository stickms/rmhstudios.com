//! A community's handbook in the browser (`pages/handbook.rs`): the wiki's editor, history and page settings, a
//! read-along's membership and places, and accepting an invite. A change is followed by the server's drawing of the
//! page, put in place of this one, so what shows is always the server's copy and the base of the next write.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, HtmlSelectElement, HtmlTemplateElement, HtmlTextAreaElement};

use super::api::{self, ApiError};
use super::dom::{all, find, focus, set_attr};
use super::{listen, page_locale};
use crate::calc::readability;
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::dialogs::{self, Confirm};
use crate::islands::toast;
use crate::ui::markdown;

const DRAFT: &str = "rmh-wiki-draft:";
/// How long the meter waits for more typing.
const PAUSE: Duration = Duration::from_millis(450);
const LABEL_MAX: usize = 70;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-handbook]") else { return };
    drawn(&root);
    let held = root.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    let held = root.clone();
    let typed = Rc::new(Cell::new(0));
    listen(&root, "input", false, move |event| input(&held, &typed, &event));
    let held = root.clone();
    listen(&root, "change", false, move |event| change(&held, &event));
    let held = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        save(&held, &event);
    });
    let held = root.clone();
    listen(&root, "keydown", false, move |event| keys(&held, &event));
}

/// What a fresh drawing needs: moments in the reader's words, and the drafts this tab holds.
fn drawn(root: &Element) {
    let locale = page_locale().code;
    for time in all::<Element>(root, "time[data-stamp]") {
        let at = js_sys::Date::new(&time.get_attribute("datetime").unwrap_or_default().into());
        if !at.get_time().is_nan() {
            let said: String = at.to_locale_string(locale, &JsValue::UNDEFINED).into();
            time.set_text_content(Some(&said));
        }
    }
    for day in all::<Element>(root, "[data-weekday]") {
        let n: u32 = day.get_attribute("data-weekday").and_then(|n| n.parse().ok()).unwrap_or(0);
        let options = js_sys::Object::new();
        for (key, value) in [("weekday", "long"), ("timeZone", "UTC")] {
            let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
        }
        // The 7th of January 2024 was a Sunday.
        let at = js_sys::Date::new(&JsValue::from_str(&format!("2024-01-{:02}T12:00:00Z", 7 + n)));
        let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::of1(&locale.into()), &options).format();
        if let Some(said) = format.call1(&JsValue::NULL, &at).ok().and_then(|s| s.as_string()) {
            day.set_text_content(Some(&said));
        }
    }
    if let Some(label) = find::<Element>(root, "[data-hb-edit-label]")
        && draft(&attr(root, "data-page")).is_some()
    {
        label.set_text_content(label.get_attribute("data-continue").as_deref());
    }
    for form in all::<Element>(root, "[data-hb-editor]") {
        check(&form);
    }
}

/// The value of `name` on whichever element of the page carries it.
fn attr(root: &Element, name: &str) -> String {
    let found = root.query_selector(&["[", name, "]"].concat()).ok().flatten();
    found.and_then(|e| e.get_attribute(name)).unwrap_or_default()
}

fn part(value: &str) -> String {
    String::from(js_sys::encode_uri_component(value))
}

/// The server's drawing of this page now, in place of this one.
async fn refresh(root: &Element) {
    let location = window().location();
    let (Ok(path), Ok(search)) = (location.pathname(), location.search()) else { return };
    let fresh = super::dom::served(&[path, search].concat()).await;
    let there = fresh.and_then(|page| page.query_selector("[data-handbook]").ok().flatten());
    match there {
        Some(there) => {
            root.set_inner_html(&there.inner_html());
            drawn(root);
        }
        None => {
            let _ = location.reload();
        }
    }
}

/* ── Drafts ──────────────────────────────────────────────────────────────── */

#[derive(Deserialize, serde::Serialize)]
struct Draft {
    title: String,
    body: String,
    #[serde(default)]
    summary: String,
}

fn session() -> Option<web_sys::Storage> {
    window().session_storage().ok().flatten()
}

fn draft(page: &str) -> Option<Draft> {
    let text = session()?.get_item(&[DRAFT, page].concat()).ok()??;
    serde_json::from_str(&text).ok()
}

fn keep(page: &str, draft: &Draft) {
    if let (Some(storage), Ok(text)) = (session(), serde_json::to_string(draft)) {
        // Blocked or full: the edit is just not kept across a reload.
        let _ = storage.set_item(&[DRAFT, page].concat(), &text);
    }
}

fn forget(page: &str) {
    if let Some(storage) = session() {
        let _ = storage.remove_item(&[DRAFT, page].concat());
    }
}

/* ── The editor ──────────────────────────────────────────────────────────── */

fn value(within: &Element, selector: &str) -> String {
    let found = find::<Element>(within, selector);
    let value = found.and_then(|element| js_sys::Reflect::get(&element, &"value".into()).ok());
    value.and_then(|value| value.as_string()).unwrap_or_default()
}

fn set_value(within: &Element, selector: &str, to: &str) {
    if let Some(found) = find::<Element>(within, selector) {
        let _ = js_sys::Reflect::set(&found, &"value".into(), &to.into());
    }
}

fn written(form: &Element) -> Draft {
    Draft {
        title: value(form, "[name=title]"),
        body: value(form, "[name=body]"),
        summary: value(form, "[name=summary]"),
    }
}

/// Save is offered for a title of two letters and something under it.
fn check(form: &Element) {
    let now = written(form);
    let good = now.title.trim().chars().count() >= 2 && !now.body.trim().is_empty();
    if let Some(button) = find::<Element>(form, "[type=submit]") {
        set_attr(&button, "disabled", (!good || form.has_attribute("data-busy")).then_some(""));
    }
}

fn busy(form: &Element, on: bool) {
    set_attr(form, "data-busy", on.then_some(""));
    check(form);
}

fn input(root: &Element, typed: &Rc<Cell<u32>>, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(form) = target.closest("[data-hb-editor]").ok().flatten() else { return };
    check(&form);
    if form.closest("[data-hb-editing]").ok().flatten().is_some() {
        keep(&attr(root, "data-page"), &written(&form));
    }
    if target.dyn_ref::<HtmlTextAreaElement>().is_none() {
        return;
    }
    let mine = typed.get() + 1;
    typed.set(mine);
    let typed = typed.clone();
    set_timeout(
        move || {
            if typed.get() == mine {
                meter(&form);
            }
        },
        PAUSE,
    );
}

/// Reading time, grade and the sentences worth splitting (`ReadabilityPanel.tsx`).
fn meter(form: &Element) {
    let Some(host) = find::<Element>(form, "[data-hb-meter]") else { return };
    let text = value(form, "[name=body]");
    let english = value(&host, "select") != "other";
    set_attr(&host, "hidden", text.trim().is_empty().then_some(""));
    if text.trim().is_empty() {
        return;
    }
    let t = use_t("f-reading");
    let read = readability::measure(&text, english);
    let esc = crate::calc::html::esc;
    let grade = read.grade.map(|grade| {
        let said = t.with("grade-level", "Grade {{grade}}", &[("grade", &grade)]);
        ["<span>", &esc(&said), "</span>"].concat()
    });
    let option = |value: &str, label: &str, on: bool| {
        ["<option value=\"", value, if on { "\" selected>" } else { "\">" }, &esc(label), "</option>"].concat()
    };
    let mut html = [
        "<div class=\"hb-meter__head\"><h3>",
        &esc(t.s("readability-heading", "Readability")),
        "</h3><span>",
        &esc(&t.count("reading-time", "{{count}} min read", "{{count}} min read", read.minutes)),
        "</span><span>",
        &esc(&t.count("word-count", "{{count}} word", "{{count}} words", read.words)),
        "</span>",
        grade.as_deref().unwrap_or_default(),
        "<label><span>",
        &esc(t.s("draft-language", "Draft language")),
        "</span><select class=\"hb-field\">",
        &option("en", t.s("lang-english", "English"), english),
        &option("other", t.s("lang-other", "Other"), !english),
        "</select></label></div>",
    ]
    .concat();
    if !english {
        let said = t.s(
            "grade-hidden",
            "The grade level is only calculated for English, so it is hidden rather than shown wrong.",
        );
        html += &["<p>", &esc(said), "</p>"].concat();
    }
    let at = readability::LONG_SENTENCE;
    if read.long.is_empty() {
        let said = t.with("no-long-sentences", "No sentences of {{n}} or more words.", &[("n", &at)]);
        html += &["<p>", &esc(&said), "</p>"].concat();
    } else {
        let head = t
            .count(
                "long-sentences",
                "{{count}} sentence has {{n}} or more words",
                "{{count}} sentences have {{n}} or more words",
                read.long.len(),
            )
            .replace("{{n}}", &at.to_string());
        html += &["<p>", &esc(&head), "</p><ul>"].concat();
        for (words, sentence) in read.long.iter().take(6) {
            let count = t.count("n-words", "{{count}} word", "{{count}} words", *words);
            let count = count.replace("{{n}}", &words.to_string());
            html += &["<li><b>", &esc(&count), "</b> ", &esc(sentence), "</li>"].concat();
        }
        html += "</ul>";
        if read.long.len() > 6 {
            let more = t.with("more-long-sentences", "…and {{count}} more", &[("count", &(read.long.len() - 6))]);
            html += &["<p>", &esc(&more), "</p>"].concat();
        }
    }
    host.set_inner_html(&html);
}

fn preview(form: &Element, button: &Element) {
    let on = button.get_attribute("aria-pressed").as_deref() != Some("true");
    set_attr(button, "aria-pressed", Some(if on { "true" } else { "false" }));
    if let Some(shown) = find::<Element>(form, "[data-hb-preview]") {
        shown.set_inner_html(&markdown::render(&value(form, "[name=body]")));
        set_attr(&shown, "hidden", (!on).then_some(""));
    }
    if let Some(area) = find::<Element>(form, "textarea") {
        set_attr(&area, "hidden", on.then_some(""));
    }
    set_attr(form, "data-previewing", on.then_some(""));
}

fn show(root: &Element, selector: &str, on: bool) {
    for element in all::<Element>(root, selector) {
        set_attr(&element, "hidden", (!on).then_some(""));
    }
}

fn open_editor(root: &Element) {
    show(root, "[data-hb-reading], [data-hb-settings]", false);
    show(root, "[data-hb-editing]", true);
    let Some(form) = find::<Element>(root, "[data-hb-editing] form") else { return };
    if let Some(kept) = draft(&attr(root, "data-page")) {
        set_value(&form, "[name=title]", &kept.title);
        set_value(&form, "[name=body]", &kept.body);
        set_value(&form, "[name=summary]", &kept.summary);
    }
    check(&form);
    meter(&form);
    if let Some(field) = find::<HtmlElement>(&form, "[name=title]") {
        focus(&field);
    }
}

fn close_editor(root: &Element, form: &Element) {
    if form.closest("[data-hb-editing]").ok().flatten().is_some() {
        forget(&attr(root, "data-page"));
        show(root, "[data-hb-editing]", false);
        show(root, "[data-hb-reading], [data-hb-settings]", true);
    } else {
        show(root, "[data-hb-new]", false);
        show(root, "[data-hb=new]", true);
    }
    if let Some(form) = form.dyn_ref::<web_sys::HtmlFormElement>() {
        form.reset();
    }
    if let Some(button) = find::<Element>(form, "[data-hb=preview][aria-pressed=true]") {
        preview(form, &button);
    }
    let back = if form.closest("[data-hb-new]").ok().flatten().is_some() { "[data-hb=new]" } else { "[data-hb=edit]" };
    if let Some(button) = find::<HtmlElement>(root, back) {
        // The editor's text is the server's again, and the button says so.
        if let Some(label) = find::<Element>(&button, "[data-hb-edit-label]") {
            label.set_text_content(Some(use_t("community-wiki").s("edit-page", "Edit page")));
        }
        focus(&button);
    }
}

/* ── What a failure says ─────────────────────────────────────────────────── */

fn wiki_failed(error: &ApiError) {
    let t = use_t("community-wiki");
    let generic = || t.s("error-generic", "That didn't work. Try again.").to_owned();
    toast::error(match error.status {
        409 => t.s("error-conflict", "Someone else edited this page; reload to see their changes").to_owned(),
        403 => error.message.clone().unwrap_or_else(generic),
        _ => generic(),
    });
}

fn read_failed(root: &Element, error: &ApiError) {
    let said = attr(root, "data-say-failed");
    toast::error(match error.status {
        403 | 409 => error.message.clone().unwrap_or(said),
        _ => said,
    });
}

/* ── Saving a page ───────────────────────────────────────────────────────── */

#[derive(Deserialize)]
struct Made {
    slug: String,
}

fn save(root: &Element, event: &Event) {
    let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if form.has_attribute("data-busy") {
        return;
    }
    let now = written(&form);
    let title = now.title.trim().to_owned();
    if title.chars().count() < 2 || now.body.trim().is_empty() {
        return;
    }
    busy(&form, true);
    let creating = form.closest("[data-hb-new]").ok().flatten().is_some();
    let root = root.clone();
    leptos::task::spawn_local(async move {
        if creating {
            let body = json!({
                "communityId": attr(&root, "data-community"),
                "title": title,
                "body": now.body,
                "editPolicy": value(&root, "[data-hb-new] [data-hb-policy]"),
            });
            match api::send::<Made>("POST", "/api/community-pages", &body).await {
                Ok(made) => {
                    toast::success(attr(&root, "data-say-created"));
                    super::stay::go(&["/c/", &part(&attr(&root, "data-slug")), "/wiki/", &part(&made.slug)].concat());
                }
                Err(error) => {
                    wiki_failed(&error);
                    busy(&form, false);
                }
            }
            return;
        }
        let page = attr(&root, "data-page");
        let summary = now.summary.trim();
        let body = json!({
            "title": title,
            "body": now.body,
            "summary": (!summary.is_empty()).then_some(summary),
            "baseUpdatedAt": attr(&root, "data-base"),
        });
        match api::send::<IgnoredAny>("PATCH", &["/api/community-pages/", &part(&page)].concat(), &body).await {
            Ok(_) => {
                forget(&page);
                toast::success(attr(&root, "data-say-saved"));
                refresh(&root).await;
            }
            // The draft stays: a conflict is resolved by reloading and applying it again.
            Err(error) => {
                wiki_failed(&error);
                busy(&form, false);
            }
        }
    });
}

/// The moderator's page settings: who may edit, and whether it is pinned.
fn setting(root: &Element, mut body: Value) {
    let page = attr(root, "data-page");
    body["baseUpdatedAt"] = attr(root, "data-base").into();
    for control in all::<Element>(root, "[data-hb-settings] :is(select, button)") {
        set_attr(&control, "disabled", Some(""));
    }
    let root = root.clone();
    leptos::task::spawn_local(async move {
        match api::send::<IgnoredAny>("PATCH", &["/api/community-pages/", &part(&page)].concat(), &body).await {
            Ok(_) => {
                toast::success(attr(&root, "data-say-settings"));
            }
            Err(error) => wiki_failed(&error),
        }
        refresh(&root).await;
    });
}

fn change(root: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if let Some(select) = target.dyn_ref::<HtmlSelectElement>() {
        if target.closest("[data-hb-settings]").ok().flatten().is_some() {
            setting(root, json!({ "editPolicy": select.value() }));
        } else if target.closest("[data-hb-meter]").ok().flatten().is_some()
            && let Some(form) = target.closest("form").ok().flatten()
        {
            meter(&form);
        }
    }
}

fn confirm(root: &Element, name: &str, danger: bool) -> Confirm {
    Confirm {
        title: attr(root, name),
        description: Some(attr(root, &[name, "-body"].concat())),
        confirm_label: Some(attr(root, &[name, "-yes"].concat())),
        danger,
        ..Confirm::default()
    }
}

/* ── Tabs and history ────────────────────────────────────────────────────── */

fn tab(root: &Element, name: &str) {
    for tab in all::<Element>(root, "[data-hb=tab]") {
        let on = tab.get_attribute("data-tab").as_deref() == Some(name);
        set_attr(&tab, "aria-selected", Some(if on { "true" } else { "false" }));
        set_attr(&tab, "tabindex", Some(if on { "0" } else { "-1" }));
    }
    for panel in ["page", "history"] {
        show(root, &["#hb-panel-", panel].concat(), panel == name);
    }
    if name == "history" && find::<Element>(root, "[data-hb-history] .hb-wait").is_some() {
        history(root);
    }
}

fn history(root: &Element) {
    show(root, "[data-hb-history]", true);
    show(root, "[data-hb-history-failed]", false);
    let edit = if root.query_selector("[data-can-edit]").ok().flatten().is_some() { "&edit=1" } else { "" };
    let path = ["/api/rs/wiki-history?id=", &part(&attr(root, "data-page")), edit].concat();
    let root = root.clone();
    leptos::task::spawn_local(async move {
        match api::part(&path).await {
            Ok(html) => {
                if let Some(host) = find::<Element>(&root, "[data-hb-history]") {
                    host.set_inner_html(&html);
                    drawn(&host);
                }
            }
            Err(_) => {
                show(&root, "[data-hb-history]", false);
                show(&root, "[data-hb-history-failed]", true);
            }
        }
    });
}

fn keys(root: &Element, event: &Event) {
    let Some(key) = event.dyn_ref::<web_sys::KeyboardEvent>().map(web_sys::KeyboardEvent::key) else { return };
    if !matches!(key.as_str(), "ArrowLeft" | "ArrowRight") {
        return;
    }
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(name) = target.get_attribute("data-tab") else { return };
    let next = if name == "page" { "history" } else { "page" };
    event.prevent_default();
    tab(root, next);
    if let Some(button) = find::<HtmlElement>(root, &["[data-tab=", next, "]"].concat()) {
        focus(&button);
    }
}

/* ── Presses ─────────────────────────────────────────────────────────────── */

fn click(root: &Element, event: &Event) {
    let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(button) = target.closest("[data-hb]").ok().flatten() else { return };
    let act = button.get_attribute("data-hb").unwrap_or_default();
    match act.as_str() {
        "new" => {
            set_attr(&button, "hidden", Some(""));
            show(root, "[data-hb-new]", true);
            if let Some(form) = find::<Element>(root, "[data-hb-new] form") {
                check(&form);
            }
            if let Some(field) = find::<HtmlElement>(root, "[data-hb-new] [name=title]") {
                focus(&field);
            }
        }
        "edit" => open_editor(root),
        "preview" => {
            if let Some(form) = button.closest("form").ok().flatten() {
                preview(&form, &button);
            }
        }
        "cancel" => {
            if let Some(form) = button.closest("form").ok().flatten() {
                close_editor(root, &form);
            }
        }
        "tab" => tab(root, &button.get_attribute("data-tab").unwrap_or_default()),
        "retry" => history(root),
        "before" => {
            let open = button.get_attribute("aria-expanded").as_deref() != Some("true");
            set_attr(&button, "aria-expanded", Some(if open { "true" } else { "false" }));
            let id = button.get_attribute("aria-controls").unwrap_or_default();
            show(root, &["#", &id].concat(), open);
        }
        "pin" => setting(root, json!({ "pinned": button.get_attribute("aria-checked").as_deref() != Some("true") })),
        "restore" => restore(root, button),
        "delete" => delete(root, button),
        "join" => member(root, button, "POST", "/join", json!({}), Some("data-say-joined")),
        "notify" => {
            let on = button.get_attribute("aria-checked").as_deref() != Some("true");
            member(root, button, "POST", "/join", json!({ "notify": on }), None);
        }
        "mark" => {
            let to: usize = button.get_attribute("data-part").and_then(|n| n.parse().ok()).unwrap_or(0);
            member(root, button, "PUT", "/progress", json!({ "part": to }), None);
        }
        "resume" => member(root, button, "PATCH", "", json!({ "action": "resume" }), Some("data-say-resumed")),
        "leave" => asked(root, button, "data-ask-leave", "DELETE", "/join", Value::Null),
        "stop" => asked(root, button, "data-ask-stop", "PATCH", "", json!({ "action": "cancel" })),
        "parts" => parts(root),
        "accept" => accept(root, button),
        _ => {}
    }
}

fn restore(root: &Element, button: Element) {
    let root = root.clone();
    leptos::task::spawn_local(async move {
        if !dialogs::confirm(confirm(&root, "data-ask-restore", false)).await {
            return;
        }
        set_attr(&button, "disabled", Some(""));
        let revision = button.get_attribute("data-revision").unwrap_or_default();
        let body = json!({ "revisionId": revision, "baseUpdatedAt": attr(&root, "data-base") });
        let path = ["/api/community-pages/", &part(&attr(&root, "data-page")), "/revisions"].concat();
        match api::send::<IgnoredAny>("POST", &path, &body).await {
            Ok(_) => {
                toast::success(attr(&root, "data-say-restored"));
                refresh(&root).await;
                tab(&root, "history");
            }
            Err(error) => {
                wiki_failed(&error);
                set_attr(&button, "disabled", None);
            }
        }
    });
}

fn delete(root: &Element, button: Element) {
    let root = root.clone();
    leptos::task::spawn_local(async move {
        if !dialogs::confirm(confirm(&root, "data-ask-delete", true)).await {
            return;
        }
        set_attr(&button, "disabled", Some(""));
        let path = ["/api/community-pages/", &part(&attr(&root, "data-page"))].concat();
        match api::act::<IgnoredAny>("DELETE", &path).await {
            Ok(_) => {
                toast::success(attr(&root, "data-say-deleted"));
                super::stay::go(&["/c/", &part(&attr(&root, "data-slug")), "/wiki"].concat());
            }
            Err(error) => {
                wiki_failed(&error);
                set_attr(&button, "disabled", None);
            }
        }
    });
}

/* ── The read-along ──────────────────────────────────────────────────────── */

async fn call(root: &Element, method: &str, rest: &str, body: &Value) -> Result<IgnoredAny, ApiError> {
    let path = [&attr(root, "data-api"), rest].concat();
    match body {
        Value::Null => api::act(method, &path).await,
        body => api::send(method, &path, body).await,
    }
}

fn member(
    root: &Element,
    button: Element,
    method: &'static str,
    rest: &'static str,
    body: Value,
    done: Option<&'static str>,
) {
    set_attr(&button, "disabled", Some(""));
    let root = root.clone();
    leptos::task::spawn_local(async move {
        match call(&root, method, rest, &body).await {
            Ok(_) => {
                if let Some(done) = done {
                    toast::success(attr(&root, done));
                }
                refresh(&root).await;
            }
            Err(error) => {
                read_failed(&root, &error);
                set_attr(&button, "disabled", None);
            }
        }
    });
}

fn asked(root: &Element, button: Element, ask: &'static str, method: &'static str, rest: &'static str, body: Value) {
    let root = root.clone();
    leptos::task::spawn_local(async move {
        if dialogs::confirm(confirm(&root, ask, true)).await {
            member(&root, button, method, rest, body, None);
        }
    });
}

/// The parts as the dialog holds them, or what is wrong with them (`partsProblem`).
fn read_parts(within: &Element) -> Result<Vec<Value>, &'static str> {
    let rows = all::<Element>(within, ".hb-part-row");
    if !(2..=20).contains(&rows.len()) {
        return Err("data-problem-count");
    }
    let mut end = 0;
    let mut out = Vec::new();
    for row in rows {
        let label = value(&row, "[name=label]").trim().to_owned();
        if label.is_empty() || label.chars().count() > LABEL_MAX {
            return Err("data-problem-label");
        }
        let page = |name: &str| value(&row, name).trim().parse::<u32>().ok().filter(|&n| n >= 1);
        let (Some(start), Some(stop)) = (page("[name=start]"), page("[name=end]")) else {
            return Err("data-problem-range");
        };
        if stop < start {
            return Err("data-problem-range");
        }
        if start <= end {
            return Err("data-problem-order");
        }
        end = stop;
        out.push(json!({ "label": label, "startPage": start, "endPage": stop }));
    }
    Ok(out)
}

fn parts(root: &Element) {
    let Some(template) = find::<HtmlTemplateElement>(root, "template[data-hb-parts]") else { return };
    let Some(open) = Dialog::open(Look::new(dialog::SM_MD), &template.inner_html(), || {}) else { return };
    let own = open.clone();
    let root = root.clone();
    open.on("click", move |_, event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(button) = target.closest("[data-hb]").ok().flatten() else { return };
        match button.get_attribute("data-hb").as_deref() {
            Some("close") => own.close(),
            Some("save-parts") => {
                let problem = |text: &str| {
                    if let Some(line) = find::<Element>(own.content(), "[data-hb-problem]") {
                        line.set_text_content(Some(text));
                        set_attr(&line, "hidden", text.is_empty().then_some(""));
                    }
                };
                let parts = match read_parts(own.content()) {
                    Ok(parts) => parts,
                    Err(name) => return problem(&attr(&root, name)),
                };
                problem("");
                set_attr(&button, "disabled", Some(""));
                let (own, root) = (own.clone(), root.clone());
                leptos::task::spawn_local(async move {
                    match call(&root, "PATCH", "", &json!({ "parts": parts })).await {
                        Ok(_) => {
                            own.close();
                            refresh(&root).await;
                        }
                        Err(error) => {
                            let said = error.message.clone().unwrap_or_else(|| attr(&root, "data-say-failed"));
                            if let Some(line) = find::<Element>(own.content(), "[data-hb-problem]") {
                                line.set_text_content(Some(&said));
                                set_attr(&line, "hidden", None);
                            }
                            set_attr(&button, "disabled", None);
                        }
                    }
                });
            }
            _ => {}
        }
    });
}

/* ── The invite ──────────────────────────────────────────────────────────── */

fn accept(root: &Element, button: Element) {
    set_attr(&button, "disabled", Some(""));
    let root = root.clone();
    leptos::task::spawn_local(async move {
        let slug = part(&attr(&root, "data-slug"));
        let body = json!({ "invite": attr(&root, "data-code") });
        match api::send::<IgnoredAny>("POST", &["/api/communities/", &slug, "/join"].concat(), &body).await {
            Ok(_) => {
                toast::success(attr(&root, "data-say-welcome"));
                super::stay::go(&["/c/", &slug].concat());
            }
            Err(error) => {
                let said = attr(&root, "data-say-invalid");
                toast::error(match error.status {
                    403 => error.message.unwrap_or(said),
                    _ => said,
                });
                set_attr(&button, "disabled", None);
            }
        }
    });
}
