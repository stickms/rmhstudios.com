//! /developer/explorer in the browser (`ApiExplorer.tsx` and what it holds), on the markup of
//! `pages/developer_explorer.rs`. A request goes to this site's `/api/v1/` alone, without cookies, with the key the
//! reader pasted; the key stays in its field unless they keep it for the tab.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Element, Event, HtmlElement, HtmlInputElement, KeyboardEvent, MouseEvent, RequestCredentials,
    RequestInit, Response,
};

use super::api;
use super::developer::{copy, disable, hide, pressed, target, value};
use super::dom::{all, esc, find, set_attr};
use super::listen;
use crate::calc::developer::{Given, Language, Request, missing, request, snippet, test_key};
use crate::i18n::{Locale, use_t};
use crate::islands::toast;

const KEY: &str = "rmh-explorer-key";
const HEADERS: [&str; 5] =
    ["X-RateLimit-Limit", "X-RateLimit-Remaining", "X-RateLimit-Reset", "Retry-After", "X-Request-Id"];

thread_local! {
    static SENDING: RefCell<Option<AbortController>> = const { RefCell::new(None) };
    static PICKED: Cell<u32> = const { Cell::new(0) };
}

fn session() -> Option<web_sys::Storage> {
    window().session_storage().ok().flatten()
}

fn key_field(root: &Element) -> Option<HtmlInputElement> {
    find(root, "[data-key-input]")
}

fn key(root: &Element) -> String {
    key_field(root).map(|at| at.value().trim().to_owned()).unwrap_or_default()
}

fn on(element: &Element) -> bool {
    element.get_attribute("aria-checked").as_deref() == Some("true")
}

/// The settings' own `turn_switch` also writes the word before a switch; these stand beside their names.
fn turn(element: &Element, state: bool) {
    set_attr(element, "aria-checked", Some(if state { "true" } else { "false" }));
    set_attr(element, "class", Some(&crate::ui::history::switch_class(state)));
    if let Some(thumb) = element.first_element_child() {
        set_attr(&thumb, "class", Some(crate::ui::history::thumb_class(state)));
    }
}

fn kept(root: &Element) -> bool {
    find::<Element>(root, "[data-keep]").is_some_and(|at| on(&at))
}

/// What stands on the bench, as typed.
struct Bench {
    method: String,
    path: String,
    params: Vec<(String, bool, bool, String)>,
    body: Option<String>,
}

fn bench(root: &Element) -> Option<(Element, Bench)> {
    let work: Element = find(root, "[data-op]")?;
    let params = all::<Element>(&work, "[data-param]")
        .iter()
        .map(|at| {
            let typed = match at.get_attribute("role").as_deref() {
                Some("switch") => {
                    if on(at) {
                        "true".to_owned()
                    } else {
                        String::new()
                    }
                }
                _ => value(at),
            };
            let name = at.get_attribute("data-param").unwrap_or_default();
            let in_path = at.get_attribute("data-in").as_deref() == Some("path");
            (name, in_path, at.has_attribute("data-required"), typed)
        })
        .collect();
    let held = Bench {
        method: work.get_attribute("data-method").unwrap_or_default(),
        path: work.get_attribute("data-path").unwrap_or_default(),
        params,
        body: find::<Element>(&work, "[data-body]").map(|at| value(&at)),
    };
    Some((work, held))
}

fn given(held: &Bench) -> Vec<Given<'_>> {
    held.params
        .iter()
        .map(|(name, in_path, required, value)| Given { name, in_path: *in_path, required: *required, value })
        .collect()
}

fn made(root: &Element, held: &Bench) -> Option<Request> {
    request(&held.method, &held.path, &given(held), held.body.as_deref(), &key(root))
}

/// Everything that follows from what is typed: the hint, the errors, the button and the code.
fn weigh(root: &Element) {
    let typed = key(root);
    let hint = if typed.is_empty() {
        "none"
    } else if test_key(&typed) {
        "test"
    } else {
        "live"
    };
    for line in all::<Element>(root, "[data-hint]") {
        hide(&line, line.get_attribute("data-hint").as_deref() != Some(hint));
    }
    let Some((work, held)) = bench(root) else { return };
    let t = use_t("dev-explorer");
    let bad_body = held.body.as_deref().filter(|b| !b.trim().is_empty()).and_then(|body| {
        let error = serde_json::from_str::<serde::de::IgnoredAny>(body).err()?;
        let words = t.with(
            "form-body-invalid",
            "Invalid JSON at line {{line}}, column {{column}}.",
            &[("line", &error.line()), ("column", &error.column().max(1))],
        );
        Some(words.into_owned())
    });
    if let Some(line) = find::<Element>(&work, "[data-body-error]") {
        line.set_text_content(bad_body.as_deref());
        hide(&line, bad_body.is_none());
        if let Some(area) = find::<Element>(&work, "[data-body]") {
            set_attr(&area, "aria-invalid", bad_body.is_some().then_some("true"));
            set_attr(&area, "aria-describedby", bad_body.is_some().then_some("ex-body-error"));
        }
    }
    let params = given(&held);
    let absent = missing(&params);
    if let Some(line) = find::<Element>(&work, "[data-missing]") {
        let words = t.with("send-missing", "Required: {{names}}", &[("names", &absent.join(", "))]);
        line.set_text_content(Some(&words));
        hide(&line, absent.is_empty());
    }
    let confirm_needed = hint == "live" && held.method != "GET";
    if let Some(row) = find::<Element>(&work, "[data-confirm-row]") {
        hide(&row, !confirm_needed);
    }
    let confirmed = find::<HtmlInputElement>(&work, "[data-confirm]").is_some_and(|at| at.checked());
    let request = made(root, &held);
    if let Some(send) = find::<Element>(&work, "button[type=submit]") {
        let sending = find::<Element>(&work, "[data-sending]").is_some_and(|at| !at.has_attribute("hidden"));
        disable(&send, request.is_none() || bad_body.is_some() || sending || (confirm_needed && !confirmed));
    }
    let include = find::<HtmlInputElement>(&work, "[data-include]");
    if let Some(include) = &include {
        include.set_disabled(typed.is_empty());
    }
    let chosen = find::<Element>(&work, "[role=tab][aria-selected=true]").and_then(|at| at.get_attribute("data-lang"));
    let language = match chosen.as_deref() {
        Some("fetch") => Language::Fetch,
        Some("python") => Language::Python,
        _ => Language::Curl,
    };
    let code = request.map(|r| snippet(&r, language, include.is_some_and(|at| at.checked())));
    if let Some(block) = find::<Element>(&work, "[data-code-block]") {
        hide(&block, code.is_none());
    }
    if let Some(line) = find::<Element>(&work, "[data-incomplete]") {
        hide(&line, code.is_some());
    }
    if let Some(pre) = find::<Element>(&work, "[data-code]") {
        pre.set_text_content(code.as_deref());
    }
}

/// Status, time, the rate-limit headers and the body, which is always text.
struct Answer {
    status: u16,
    words: String,
    headers: Vec<(&'static str, String)>,
    text: String,
}

async fn fetch(request: Request, abort: &AbortController) -> Result<Answer, JsValue> {
    let init = RequestInit::new();
    init.set_method(&request.method);
    init.set_credentials(RequestCredentials::Omit);
    init.set_signal(Some(&abort.signal()));
    let headers = web_sys::Headers::new()?;
    for (name, value) in &request.headers {
        headers.set(name, value)?;
    }
    init.set_headers(&headers);
    if let Some(body) = &request.body {
        init.set_body(&body.into());
    }
    let answer: Response =
        JsFuture::from(window().fetch_with_str_and_init(&request.url, &init)).await?.unchecked_into();
    let text = JsFuture::from(answer.text()?).await?.as_string().unwrap_or_default();
    let pretty = js_sys::JSON::parse(&text).ok().and_then(|parsed| {
        js_sys::JSON::stringify_with_replacer_and_space(&parsed, &JsValue::NULL, &JsValue::from(2)).ok()?.as_string()
    });
    let kept = HEADERS.iter().filter_map(|&name| Some((name, answer.headers().get(name).ok()??))).collect();
    Ok(Answer { status: answer.status(), words: answer.status_text(), headers: kept, text: pretty.unwrap_or(text) })
}

fn abort() {
    if let Some(old) = SENDING.take() {
        old.abort();
    }
}

fn say(work: &Element, words: &str, bad: bool) {
    if let Some(line) = find::<Element>(work, "[data-status-line]") {
        line.set_text_content(Some(words));
        set_attr(&line, "data-bad", bad.then_some(""));
    }
}

fn part(work: &Element, selector: &str, shown: bool) {
    if let Some(at) = find::<Element>(work, selector) {
        hide(&at, !shown);
    }
}

fn send(root: Element) {
    let Some((work, held)) = bench(&root) else { return };
    let Some(request) = made(&root, &held) else { return };
    let Ok(controller) = AbortController::new() else { return };
    abort();
    SENDING.set(Some(controller.clone()));
    let t = use_t("dev-explorer");
    say(&work, t.s("response-sending", "Sending"), false);
    part(&work, "[data-idle]", false);
    part(&work, "[data-done]", false);
    part(&work, "[data-sending]", true);
    set_attr(&work, "data-answered", None);
    weigh(&root);
    let started = window().performance().map(|p| p.now()).unwrap_or_default();
    spawn_local(async move {
        let answer = fetch(request, &controller).await;
        if controller.signal().aborted() || !work.is_connected() {
            return;
        }
        part(&work, "[data-sending]", false);
        match answer {
            Ok(answer) => {
                let ms = (window().performance().map(|p| p.now()).unwrap_or_default() - started).round() as u64;
                let t = use_t("dev-explorer");
                let words = t.with(
                    "response-status",
                    "{{status}} {{text}} in {{ms}} ms",
                    &[("status", &answer.status), ("text", &answer.words), ("ms", &ms)],
                );
                say(&work, &words, answer.status >= 400);
                if let Some(list) = find::<Element>(&work, "[data-headers]") {
                    let rows: String = answer
                        .headers
                        .iter()
                        .map(|(name, value)| ["<dt>", name, "</dt><dd>", &esc(value), "</dd>"].concat())
                        .collect();
                    list.set_inner_html(&rows);
                }
                if let Some(pre) = find::<Element>(&work, "[data-response]") {
                    let empty = t.s("response-empty-body", "(empty body)");
                    pre.set_text_content(Some(if answer.text.is_empty() { empty } else { &answer.text }));
                }
                part(&work, "[data-done]", true);
                // The cord drops to the answer.
                set_attr(&work, "data-answered", Some(if answer.status >= 400 { "bad" } else { "good" }));
            }
            Err(_) => {
                let t = use_t("dev-explorer");
                let words =
                    t.s("response-failed", "The request did not complete. Check your connection and try again.");
                say(&work, words, true);
            }
        }
        weigh(&root);
    });
}

fn current(root: &Element, op: &str) {
    for link in all::<Element>(root, "[data-eps] a") {
        set_attr(&link, "aria-current", (link.get_attribute("data-op").as_deref() == Some(op)).then_some("true"));
    }
}

/// Brings the chosen row into the list's own view, which `scrollIntoView` would do to the page too.
fn reveal_current(root: &Element) {
    let scroller = find::<HtmlElement>(root, "[data-eps]");
    let row = find::<HtmlElement>(root, "[data-eps] a[aria-current=true]");
    let (Some(scroller), Some(row)) = (scroller, row) else { return };
    let (boxed, at) = (scroller.get_bounding_client_rect(), row.get_bounding_client_rect());
    if at.top() < boxed.top() || at.bottom() > boxed.bottom() {
        let top = at.top() - boxed.top() + f64::from(scroller.scroll_top());
        scroller.set_scroll_top((top - (boxed.height() - at.height()) / 2.0) as i32);
    }
}

/// Another endpoint: its bench takes this one's place, so what was typed never carries over.
fn pick(root: Element, link: Element) {
    let op = link.get_attribute("data-op").unwrap_or_default();
    let href = link.get_attribute("href").unwrap_or_default();
    current(&root, &op);
    let mine = PICKED.get() + 1;
    PICKED.set(mine);
    spawn_local(async move {
        let answer = api::part(&["/api/rs/explorer?op=", &op].concat()).await;
        if PICKED.get() != mine {
            return;
        }
        let Ok(html) = answer else {
            toast::error(
                use_t("dev-explorer")
                    .s("response-failed", "The request did not complete. Check your connection and try again."),
            );
            return;
        };
        abort();
        let Some(holder) = find::<Element>(&root, "[data-bench]") else { return };
        holder.set_inner_html(&html);
        if let Ok(history) = window().history() {
            let state = history.state().unwrap_or(JsValue::NULL);
            let _ = history.replace_state_with_url(&state, "", Some(&href));
        }
        weigh(&root);
        if let Some(heading) = find::<HtmlElement>(&holder, "h2[tabindex]") {
            let _ = heading.focus();
        }
    });
}

/// Keeps the rows that hold every word typed, and the groups that keep a row.
fn filter(root: &Element, query: &str) {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut any = false;
    for group in all::<Element>(root, "[data-group]") {
        let mut shown = false;
        for row in all::<Element>(&group, "li[data-hay]") {
            let hay = row.get_attribute("data-hay").unwrap_or_default();
            let fits = words.iter().all(|w| hay.contains(w));
            hide(&row, !fits);
            shown |= fits;
        }
        hide(&group, !shown);
        any |= shown;
    }
    if let Some(none) = find::<Element>(root, "[data-none]") {
        hide(&none, any);
    }
    if let Some(list) = find::<Element>(root, "[data-eps]") {
        hide(&list, !any);
    }
}

fn keep(root: &Element) {
    let Some(store) = session() else { return };
    let _ = match key_field(root) {
        Some(field) if kept(root) => store.set_item(KEY, &field.value()),
        _ => store.remove_item(KEY),
    };
}

fn tabs(root: &Element, tab: &Element) {
    for other in all::<Element>(root, "[data-op] [role=tab]") {
        let chosen = other == *tab;
        set_attr(&other, "aria-selected", Some(if chosen { "true" } else { "false" }));
        set_attr(&other, "tabindex", Some(if chosen { "0" } else { "-1" }));
    }
    if let Some(panel) = find::<Element>(root, "#explorer-snippet-panel") {
        set_attr(&panel, "aria-labelledby", tab.get_attribute("id").as_deref());
    }
    weigh(root);
}

fn click(root: &Element, event: &Event) {
    let Some(at) = target(event) else { return };
    if let Ok(Some(link)) = at.closest("a[data-op]") {
        let Some(click) = event.dyn_ref::<MouseEvent>() else { return };
        if click.button() != 0 || click.ctrl_key() || click.meta_key() || click.shift_key() || click.alt_key() {
            return;
        }
        event.prevent_default();
        return pick(root.clone(), link);
    }
    if let Ok(Some(tab)) = at.closest("[role=tab]") {
        return tabs(root, &tab);
    }
    if let Ok(Some(switch)) = at.closest("[role=switch]") {
        turn(&switch, !on(&switch));
        if switch.has_attribute("data-keep") {
            keep(root);
        }
        return weigh(root);
    }
    let Some((button, act)) = pressed(event) else { return };
    match act.as_str() {
        "show-key" => {
            let shown = button.get_attribute("aria-pressed").as_deref() != Some("true");
            set_attr(&button, "aria-pressed", Some(if shown { "true" } else { "false" }));
            let words = button.get_attribute(if shown { "data-hide" } else { "data-show" });
            set_attr(&button, "aria-label", words.as_deref());
            part(&button, "[data-eye]", !shown);
            part(&button, "[data-eye-off]", shown);
            if let Some(field) = key_field(root) {
                field.set_type(if shown { "text" } else { "password" });
            }
        }
        "copy-code" | "copy-response" => {
            let from = if act == "copy-code" { "[data-code]" } else { "[data-response]" };
            let text = find::<Element>(root, from).and_then(|at| at.text_content());
            copy(&button, text.unwrap_or_default());
        }
        _ => {}
    }
}

fn arrows(root: &Element, event: &Event) {
    let Some(key) = event.dyn_ref::<KeyboardEvent>() else { return };
    let Some(tab) = target(event).filter(|at| at.get_attribute("role").as_deref() == Some("tab")) else { return };
    let forward = if Locale::current().dir() == "rtl" { "ArrowLeft" } else { "ArrowRight" };
    let all_tabs = all::<HtmlElement>(root, "[data-op] [role=tab]");
    let Some(at) = all_tabs.iter().position(|t| t.is_same_node(Some(&tab))) else { return };
    let next = match key.key().as_str() {
        "Home" => 0,
        "End" => all_tabs.len() - 1,
        k if k == forward => (at + 1) % all_tabs.len(),
        "ArrowLeft" | "ArrowRight" => (at + all_tabs.len() - 1) % all_tabs.len(),
        _ => return,
    };
    event.prevent_default();
    let _ = all_tabs[next].focus();
    tabs(root, &all_tabs[next]);
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-dev=explorer]") else { return };
    // A key kept for this tab.
    if let Some(stored) = session().and_then(|s| s.get_item(KEY).ok().flatten()).filter(|k| !k.is_empty()) {
        if let Some(field) = key_field(&root) {
            field.set_value(&stored);
        }
        if let Some(switch) = find::<Element>(&root, "[data-keep]") {
            turn(&switch, true);
        }
    }
    let held = root.clone();
    listen(&root, "click", false, move |event| click(&held, &event));
    for name in ["input", "change"] {
        let held = root.clone();
        listen(&root, name, false, move |event| {
            let Some(at) = target(&event) else { return };
            if at.has_attribute("data-find") {
                return filter(&held, &value(&at));
            }
            if at.has_attribute("data-key-input") && kept(&held) {
                keep(&held);
            }
            weigh(&held);
        });
    }
    let held = root.clone();
    listen(&root, "submit", false, move |event| {
        event.prevent_default();
        send(held.clone());
    });
    let held = root.clone();
    listen(&root, "keydown", false, move |event| arrows(&held, &event));
    // A request still on its way when the page is left is not waited for.
    listen(&window(), "pagehide", false, |_| abort());
    weigh(&root);
    reveal_current(&root);
}
