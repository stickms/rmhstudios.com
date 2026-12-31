//! What the controls of a settings list do (`pages/settings_acts.rs`). A press or a change is sent to the site's API as
//! the control's own `data-` attributes say; the list is then drawn again by the server, so that its markup is written
//! once.
//!
//! - `button[data-do="METHOD path"]`, with `data-body`, asked about first when it has `data-ask`. A `data-reasons` around
//!   it holds the words for each `reason` a refusal may give.
//! - `[role=switch][data-save]`, `select[data-save]` and `input[data-save]`, whose value goes into `data-field`.
//! - `form[data-send="METHOD path"]`, whose named fields are the body.
//! - `[data-look]`, a field of `form[data-part-form]`: the list is drawn again for what it says.
//! - `button[data-more]`, the next of a list.

use std::cell::Cell;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlButtonElement, HtmlElement, HtmlFormElement, HtmlInputElement, HtmlSelectElement};

use super::api::{self, ApiError};
use super::dom::{all, find, set_attr};
use super::{desk_bulk, desk_saves, listen};
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;

thread_local! {
    /// How many times the list has been asked for, so that an earlier answer does not replace a later one.
    static DRAWN: Cell<u32> = const { Cell::new(0) };
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-acts]") else { return };
    desk_saves::times(&root);
    zone(&root);
    poll(root.clone());
    let held = root.clone();
    listen(&root, "click", false, move |event| {
        let Some(at) = target(&event) else { return };
        if let Ok(Some(button)) = at.closest("button[data-do]") {
            press(held.clone(), button);
        } else if let Ok(Some(button)) = at.closest("button[data-backup]") {
            desk_saves::download(button);
        } else if let Ok(Some(button)) = at.closest("button[data-pick]") {
            let input = button.next_element_sibling().and_then(|e| e.dyn_into::<HtmlElement>().ok());
            if let Some(input) = input {
                input.click();
            }
        } else if let Ok(Some(button)) = at.closest("button[data-more]") {
            more(held.clone(), button);
        } else if let Ok(Some(button)) = at.closest("button[data-copy]") {
            copy(&button);
        } else if let Ok(Some(field)) = at.closest("input[data-select]") {
            field.unchecked_into::<HtmlInputElement>().select();
        } else if let Ok(Some(switch)) = at.closest("[role=switch][data-path]") {
            let on = switch.get_attribute("aria-checked").as_deref() != Some("true");
            whole(held.clone(), switch, json!(on));
        } else if let Ok(Some(switch)) = at.closest("[role=switch][data-save]") {
            let on = switch.get_attribute("aria-checked").as_deref() != Some("true");
            save(held.clone(), switch, json!(on));
        }
    });
    let held = root.clone();
    listen(&root, "change", false, move |event| {
        let Some(control) = target(&event) else { return };
        if control.has_attribute("data-look") {
            return look(held.clone());
        }
        if control.has_attribute("data-restore") {
            let root = held.clone();
            let Ok(input) = control.dyn_into::<HtmlInputElement>() else { return };
            return desk_saves::restore(input, async move { refresh(&root).await });
        }
        if !control.has_attribute("data-save")
            && !control.has_attribute("data-path")
            && control.closest("form[data-bulk]").ok().flatten().is_none()
        {
            return;
        }
        if let Ok(Some(form)) = control.closest("form[data-bulk]")
            && let Ok(form) = form.dyn_into::<HtmlFormElement>()
        {
            return desk_bulk::changed(&form);
        }
        let value = read(&control);
        if control.has_attribute("data-path") {
            return whole(held.clone(), control, value);
        }
        if control.has_attribute("data-ask-count") {
            return counted(held.clone(), control, value);
        }
        save(held.clone(), control, value);
    });
    let held = root.clone();
    listen(&root, "input", false, move |event| {
        let Some(control) = target(&event) else { return };
        if control.has_attribute("data-look") {
            return typed(held.clone());
        }
        if let Ok(Some(form)) = control.closest("form[data-bulk]")
            && let Ok(form) = form.dyn_into::<HtmlFormElement>()
        {
            // The kind's own change is heard as a change too.
            return desk_bulk::changed(&form);
        }
        // A range says where it is while it is dragged.
        let Some(range) = control.dyn_ref::<HtmlInputElement>().filter(|i| i.type_() == "range") else { return };
        told_range(range);
    });
    let held = root.clone();
    listen(&root, "submit", false, move |event| {
        let Some(form) = target(&event).and_then(|t| t.dyn_into::<HtmlFormElement>().ok()) else { return };
        if form.has_attribute("data-part-form") {
            event.prevent_default();
            look(held.clone());
        } else if form.has_attribute("data-bulk") {
            event.prevent_default();
            let root = held.clone();
            desk_bulk::preview(form, move || {
                let root = root.clone();
                async move { refresh(&root).await }
            });
        } else if form.has_attribute("data-alts") {
            event.prevent_default();
            describe(held.clone(), form);
        } else if form.has_attribute("data-send") {
            event.prevent_default();
            send_form(held.clone(), form);
        }
    });
}

/// The reader's time zone, where their quiet hours have none yet (`NotificationSettings.tsx`).
fn zone(root: &Element) {
    let Some(holder) = find::<Element>(root, "[data-whole][data-state]") else { return };
    let Some(mut state) = holder.get_attribute("data-state").and_then(|s| serde_json::from_str::<Value>(&s).ok())
    else {
        return;
    };
    if state["tz"].as_str().is_none_or(str::is_empty) {
        let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
        let Some(tz) = super::field(&format.resolved_options(), "timeZone").as_string() else { return };
        state["tz"] = json!(tz);
        set_attr(&holder, "data-state", Some(&state.to_string()));
        if let Some(line) = find::<Element>(&holder, "[data-zone]") {
            line.set_text_content(line.get_attribute("data-zone").map(|w| w.replace("%s", &tz)).as_deref());
        }
    }
    mirror(&state);
}

/// What this browser dims the page and holds its own sounds by (`mirrorQuietHours`).
fn mirror(state: &Value) {
    match (state["quietStart"].as_i64(), state["quietEnd"].as_i64()) {
        (Some(start), Some(end)) if start != end => {
            let tz = state["tz"].as_str().map(|tz| [",", tz].concat()).unwrap_or_default();
            super::storage::write("rmh-quiet-hours", &[&start.to_string(), ",", &end.to_string(), &tz].concat());
        }
        _ => super::storage::remove("rmh-quiet-hours"),
    }
    if super::storage::read_json::<Value>("rmh-access").is_some_and(|prefs| prefs["bedtime"] == true) {
        super::bedtime::check();
    }
    if let Ok(event) = Event::new("rmh:access-prefs") {
        let _ = window().dispatch_event(&event);
    }
}

/// `a.b.c` of an object, made on the way.
fn place<'a>(state: &'a mut Value, path: &str) -> &'a mut Value {
    path.split('.').fold(state, |at, name| {
        if !at.is_object() {
            *at = json!({});
        }
        &mut at[name]
    })
}

/// A control whose value is part of what is sent whole: the preferences as they stand, with this one changed.
fn whole(root: Element, control: Element, value: Value) {
    let Ok(Some(holder)) = control.closest("[data-whole]") else { return };
    let read_state = |holder: &Element| -> Value {
        holder.get_attribute("data-state").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    };
    let at = holder.get_attribute("data-whole").unwrap_or_default();
    let path = control.get_attribute("data-path").unwrap_or_default();
    let mut state = read_state(&holder);
    let switch = control.get_attribute("role").as_deref() == Some("switch");
    let was = place(&mut state, &path).clone();
    let was_shown =
        if switch { json!(control.get_attribute("aria-checked").as_deref() == Some("true")) } else { was.clone() };
    *place(&mut state, &path) = value.clone();
    set_attr(&holder, "data-state", Some(&state.to_string()));
    say(&control, "", false);
    if switch {
        super::settings::turn_switch(&control, value == json!(true));
    }
    spawn_local(async move {
        match call(&at, Some(&state)).await {
            Ok(_) => {
                say(&control, &told(&root, "data-saved"), false);
                mirror(&state);
            }
            Err(error) => {
                let mut now = read_state(&holder);
                // A newer choice for the same setting stands.
                if *place(&mut now, &path) == value {
                    *place(&mut now, &path) = was;
                    set_attr(&holder, "data-state", Some(&now.to_string()));
                    if switch {
                        super::settings::turn_switch(&control, was_shown == json!(true));
                    } else if let Some(input) = control.dyn_ref::<HtmlInputElement>() {
                        let minutes = was_shown.as_i64();
                        let text = minutes.map(|m| [two(m / 60), ":".to_owned(), two(m % 60)].concat());
                        input.set_value(&text.unwrap_or_default());
                    }
                }
                let text = told(&root, "data-failed").replace("%s", &why(&root, &control, &error));
                say(&control, &text, true);
                toast::error(text);
            }
        }
    });
}

fn two(n: i64) -> String {
    if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() }
}

/// A choice that is asked about first, with how much it would take (`AutoDeleteSetting.tsx`).
fn counted(root: Element, control: Element, value: Value) {
    let Some(months) = value.as_i64() else { return save(root, control, value) };
    spawn_local(async move {
        let path = control.get_attribute("data-ask-count").unwrap_or_default();
        let found = api::get::<Value>(&[path, months.to_string()].concat()).await;
        let eligible = found.ok().and_then(|f| f["eligible"].as_i64()).unwrap_or(0);
        let word = |name: &str| control.get_attribute(name).unwrap_or_default();
        let shown = if eligible >= 1000 { "1000+".to_owned() } else { eligible.to_string() };
        let description =
            if eligible > 0 { word("data-ask-some").replace("%n", &shown) } else { word("data-ask-none") };
        let title = control
            .closest("select")
            .ok()
            .flatten()
            .and_then(|select| find::<Element>(&select, "option:checked"))
            .and_then(|option| option.get_attribute("data-ask"))
            .unwrap_or_default();
        let agreed = confirm(Confirm {
            title,
            description: Some(description),
            confirm_label: Some(word("data-ask-ok")),
            cancel_label: None,
            danger: true,
        })
        .await;
        if agreed {
            save(root, control, value);
        } else {
            let before = before(&control);
            show(&control, &before);
        }
    });
}

fn copy(button: &Element) {
    let text = button.get_attribute("data-copy").unwrap_or_default();
    let done = button.get_attribute("data-done").unwrap_or_default();
    let write = window().navigator().clipboard().write_text(&text);
    spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(write).await.is_ok() {
            toast::success(done);
        }
    });
}

/// While something is under way the list is drawn again every few seconds.
fn poll(root: Element) {
    let every = std::time::Duration::from_secs(3);
    let _ = set_interval_with_handle(
        move || {
            if super::visible() && find::<Element>(&root, "[data-poll]").is_some() {
                let root = root.clone();
                spawn_local(async move { refresh(&root).await });
            }
        },
        every,
    );
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

fn told(root: &Element, name: &str) -> String {
    root.get_attribute(name).unwrap_or_default()
}

/// What went wrong, in the server's own words when it gave any.
pub(super) fn why(root: &Element, of: &Element, error: &ApiError) -> String {
    match &error.message {
        Some(message) if error.status > 0 => message.clone(),
        _ => of.get_attribute("data-fail").unwrap_or_else(|| told(root, "data-lost")),
    }
}

/// A call as an attribute writes it: the method, a space, the path.
async fn call(at: &str, body: Option<&Value>) -> Result<Value, ApiError> {
    let (method, path) = at.split_once(' ').unwrap_or(("POST", at));
    match body {
        Some(body) => api::send(method, path, body).await,
        None => api::act(method, path).await,
    }
}

fn base(control: &Element) -> Map<String, Value> {
    let text = control.get_attribute("data-body");
    text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn disable(control: &Element, off: bool) {
    set_attr(control, "disabled", off.then_some(""));
}

fn line(control: &Element) -> Option<Element> {
    let row = control.closest(".desk-row, .desk-item, .desk-module").ok()??;
    find(&row, "[data-said]")
}

fn say(control: &Element, text: &str, bad: bool) {
    if let Some(line) = line(control) {
        line.set_text_content(Some(text));
        set_attr(&line, "data-bad", bad.then_some(""));
    }
}

/* ── A press ─────────────────────────────────────────────────────────────── */

fn press(root: Element, button: Element) {
    // Held from the first press, so that a second one asks and does nothing.
    if button.has_attribute("disabled") {
        return;
    }
    disable(&button, true);
    spawn_local(async move {
        if let Some(title) = button.get_attribute("data-ask") {
            let agreed = confirm(Confirm {
                title,
                description: button.get_attribute("data-ask-body"),
                confirm_label: button.get_attribute("data-ask-ok"),
                cancel_label: None,
                danger: true,
            })
            .await;
            if !agreed {
                disable(&button, false);
                super::dom::focus(&button);
                return;
            }
        }
        let at = button.get_attribute("data-do").unwrap_or_default();
        let body = button.has_attribute("data-body").then(|| Value::Object(base(&button)));
        match pressed(&button, &at, body.as_ref()).await {
            Ok(_) => {
                let done = button.get_attribute("data-done");
                match (done, button.get_attribute("data-undo")) {
                    (Some(done), Some(undo)) => undoable(&root, &button, done, undo),
                    (Some(done), None) => {
                        toast::success(done);
                    }
                    _ => {}
                }
                refresh(&root).await;
            }
            Err(error) => {
                let text = why(&root, &button, &error);
                say(&button, &text, true);
                toast::error(text);
                disable(&button, false);
                // What is shown may no longer be so.
                if error.status == 404 || error.status == 409 {
                    refresh(&root).await;
                }
            }
        }
    });
}

/// `call`, with a refusal in the words the page has for its `reason` where it has any (`data-reasons`).
async fn pressed(button: &Element, at: &str, body: Option<&Value>) -> Result<Value, ApiError> {
    let reasons = button.closest("[data-reasons]").ok().flatten().and_then(|e| e.get_attribute("data-reasons"));
    let Some(reasons) = reasons.and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
        return call(at, body).await;
    };
    let (method, path) = at.split_once(' ').unwrap_or(("POST", at));
    let sent = body.map(|body| JsValue::from(body.to_string()));
    let answer = api::raw(method, path, sent, &[("content-type", "application/json")], Some(15_000)).await?;
    if answer.ok() {
        return Ok(answer.body);
    }
    let known = answer.body["reason"].as_str().and_then(|reason| reasons[reason].as_str());
    let message = known.or_else(|| answer.body["error"].as_str()).map(str::to_owned);
    Err(ApiError { status: answer.status, message })
}

/// A toast with a way back.
fn undoable(root: &Element, button: &Element, done: String, undo: String) {
    let body = button.get_attribute("data-undo-body").and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let failed = button.get_attribute("data-undo-fail").unwrap_or_default();
    let label = told(root, "data-undo-word");
    let root = root.clone();
    toast::Toast::new(toast::Kind::Info, done)
        .action(label, move || {
            let (root, undo, body, failed) = (root.clone(), undo.clone(), body.clone(), failed.clone());
            spawn_local(async move {
                match call(&undo, body.as_ref()).await {
                    Ok(_) => refresh(&root).await,
                    Err(_) => {
                        toast::error(failed);
                    }
                }
            });
        })
        .show();
}

/* ── A choice ────────────────────────────────────────────────────────────── */

fn read(control: &Element) -> Value {
    let text = match control.dyn_ref::<HtmlSelectElement>() {
        Some(select) => select.value(),
        None => control.unchecked_ref::<HtmlInputElement>().value(),
    };
    match control.get_attribute("data-type").as_deref() {
        // A range in per cent, kept as a share.
        Some("percent") => json!(super::dom::parsed(&text) / 100.0),
        Some("number") if !text.is_empty() => json!(super::dom::parsed(&text) as i64),
        Some("bool") => json!(text == "show"),
        // A clock time, in minutes after midnight.
        Some("time") => match text.split_once(':') {
            Some((hours, minutes)) => {
                json!(super::dom::parsed(hours) as i64 * 60 + super::dom::parsed(minutes) as i64)
            }
            None => Value::Null,
        },
        _ if text.is_empty() => Value::Null,
        _ => json!(text),
    }
}

/// What a control shows, put back or turned over.
fn show(control: &Element, value: &Value) {
    if control.get_attribute("role").as_deref() == Some("switch") {
        super::settings::turn_switch(control, value.as_bool() == Some(true));
    } else if let Some(select) = control.dyn_ref::<HtmlSelectElement>() {
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(on) => if *on { "show" } else { "cover" }.to_owned(),
            _ => String::new(),
        };
        select.set_value(&text);
    } else if let Some(input) = control.dyn_ref::<HtmlInputElement>() {
        if control.get_attribute("data-type").as_deref() == Some("percent") {
            input.set_value(&super::dom::number((value.as_f64().unwrap_or(1.0) * 100.0).round()));
        } else {
            input.set_value(value.as_str().unwrap_or_default());
        }
        told_range(input);
    }
}

/// Writes where a range is beside it.
fn told_range(range: &HtmlInputElement) {
    if let Ok(Some(row)) = range.closest(".desk-row")
        && let Some(out) = find::<Element>(&row, "output")
    {
        out.set_text_content(Some(&[&range.value(), "%"].concat()));
    }
}

/// What it showed before this change: the switch's state, or the value it was drawn with and has saved since.
fn before(control: &Element) -> Value {
    if control.get_attribute("role").as_deref() == Some("switch") {
        return json!(control.get_attribute("aria-checked").as_deref() == Some("true"));
    }
    let held = control.get_attribute("data-was").and_then(|text| serde_json::from_str(&text).ok());
    held.unwrap_or(Value::Null)
}

fn save(root: Element, control: Element, value: Value) {
    if control.has_attribute("disabled") {
        return;
    }
    let was = before(&control);
    let at = control.get_attribute("data-save").unwrap_or_default();
    let field = control.get_attribute("data-field").unwrap_or_default();
    let mut body = base(&control);
    // A switch may send words for its two states.
    let sent = match (value.as_bool(), control.get_attribute("data-on"), control.get_attribute("data-off")) {
        (Some(true), Some(on), _) => json!(on),
        (Some(false), _, Some(off)) => json!(off),
        _ => value.clone(),
    };
    // A switch whose state is the opposite of what is kept.
    let sent = match value.as_bool() {
        Some(on) if control.has_attribute("data-not") => json!(!on),
        _ => sent,
    };
    say(&control, "", false);
    show(&control, &value);
    // One of a set, sent as the set.
    let sent = match control.closest("[data-members]") {
        Ok(Some(set)) => {
            let chosen = all::<Element>(&set, "[data-member]")
                .into_iter()
                .filter(|member| find::<Element>(member, "[role=switch][aria-checked=true]").is_some());
            json!(chosen.filter_map(|member| member.get_attribute("data-member")).collect::<Vec<_>>())
        }
        _ => sent,
    };
    body.insert(field, sent);
    disable(&control, true);
    spawn_local(async move {
        let answer = call(&at, Some(&Value::Object(body))).await;
        disable(&control, false);
        match answer {
            Ok(_) => {
                set_attr(&control, "data-was", Some(&value.to_string()));
                say(&control, &told(&root, "data-saved"), false);
                if control.has_attribute("data-redraw") {
                    refresh(&root).await;
                }
            }
            Err(error) => {
                show(&control, &was);
                // What hangs on the control's value hears that it is back.
                let init = web_sys::EventInit::new();
                init.set_bubbles(true);
                if let Ok(event) = Event::new_with_event_init_dict("rmh:put-back", &init) {
                    let _ = control.dispatch_event(&event);
                }
                let text = told(&root, "data-failed").replace("%s", &why(&root, &control, &error));
                say(&control, &text, true);
                toast::error(text);
            }
        }
    });
}

/* ── A form ──────────────────────────────────────────────────────────────── */

fn send_form(root: Element, form: HtmlFormElement) {
    send(root, form, false);
}

/// The descriptions of one post's pictures, in their order.
fn describe(root: Element, form: HtmlFormElement) {
    send(root, form, true);
}

fn send(root: Element, form: HtmlFormElement, listed: bool) {
    let Some(button) = find::<HtmlButtonElement>(&form, "button[type=submit]") else { return };
    if button.disabled() {
        return;
    }
    let mut body = base(&form);
    let fields = all::<Element>(&form, "input[name], textarea[name], select[name]");
    if listed {
        let texts: Vec<String> =
            fields.iter().map(|field| read(field).as_str().map(str::trim).unwrap_or_default().to_owned()).collect();
        body.insert("alts".to_owned(), json!(texts));
    }
    for field in fields.iter().filter(|_| !listed) {
        let name = field.get_attribute("name").unwrap_or_default();
        let value = read(field);
        let text = value.as_str().map(str::trim).unwrap_or_default();
        if text.is_empty() {
            return super::dom::focus(field);
        }
        // A hashtag is kept without its sign and in small letters (`normalizeTag`).
        let text =
            if field.has_attribute("data-tag") { text.trim_start_matches('#').to_lowercase() } else { text.to_owned() };
        body.insert(name, json!(text));
    }
    let named = if listed { "data-alts" } else { "data-send" };
    let at = form.get_attribute(named).unwrap_or_default();
    button.set_disabled(true);
    spawn_local(async move {
        match call(&at, Some(&Value::Object(body))).await {
            Ok(_) => refresh(&root).await,
            Err(error) => {
                let text = why(&root, &form, &error);
                say(&form, &text, true);
                toast::error(text);
                button.set_disabled(false);
            }
        }
    });
}

/* ── The list again ──────────────────────────────────────────────────────── */

/// The query the list's own fields ask for.
fn asked(root: &Element) -> String {
    let query = js_sys::Array::new();
    for field in all::<Element>(root, "[data-look]") {
        let name = field.get_attribute("name").unwrap_or_default();
        if let Value::String(value) = read(&field) {
            let value = String::from(js_sys::encode_uri_component(value.trim()));
            if !value.is_empty() {
                query.push(&[&name, "=", &value].concat().into());
            }
        }
    }
    for held in all::<Element>(root, "[data-keep]") {
        query.push(&held.get_attribute("data-keep").unwrap_or_default().into());
    }
    String::from(query.join("&"))
}

fn typed(root: Element) {
    let mine = DRAWN.get() + 1;
    DRAWN.set(mine);
    set_timeout(
        move || {
            if DRAWN.get() == mine {
                look(root);
            }
        },
        std::time::Duration::from_millis(250),
    );
}

fn look(root: Element) {
    let query = asked(&root);
    let history = window().history().ok();
    let path = window().location().pathname().unwrap_or_default();
    let url = if query.is_empty() { path } else { [&path, "?", &query].concat() };
    if let Some(history) = history {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&url));
    }
    spawn_local(async move { refresh(&root).await });
}

/// Draws the list again as the server has it now, and leaves the focus where it was.
pub(super) async fn refresh(root: &Element) {
    let mine = DRAWN.get() + 1;
    DRAWN.set(mine);
    let part = told(root, "data-part");
    let query = window().location().search().unwrap_or_default();
    let answer = api::part(&[part, query].concat()).await;
    if DRAWN.get() != mine {
        return;
    }
    let Ok(html) = answer else {
        toast::error(told(root, "data-lost"));
        return;
    };
    let focused = document().active_element().filter(|at| root.contains(Some(at)));
    let key = focused.as_ref().and_then(|at| at.get_attribute("data-key"));
    let had = focused.is_some();
    let caret = focused.as_ref().and_then(|at| at.dyn_ref::<HtmlInputElement>()).map(|input| input.value());
    root.set_inner_html(&html);
    desk_saves::times(root);
    zone(root);
    // The settings this browser keeps are filled in again.
    if let Ok(event) = Event::new("rmh:appearance") {
        let _ = window().dispatch_event(&event);
    }
    if had {
        let next = key.and_then(|key| find::<HtmlElement>(root, &["[data-key=\"", &key, "\"]"].concat()));
        match next {
            Some(next) => {
                let _ = next.focus();
                if let (Some(input), Some(value)) = (next.dyn_ref::<HtmlInputElement>(), caret)
                    && input.type_() == "search"
                {
                    // What was typed since it was asked for stays.
                    input.set_value("");
                    input.set_value(&value);
                }
            }
            None => {
                if let Some(root) = root.dyn_ref::<HtmlElement>() {
                    let _ = root.focus();
                }
            }
        }
    }
}

/// The next of a list, put after what is shown.
fn more(root: Element, button: Element) {
    if button.has_attribute("disabled") {
        return;
    }
    disable(&button, true);
    let Ok(Some(holder)) = button.closest("[data-pages]") else { return };
    let path = button.get_attribute("data-more").unwrap_or_default();
    spawn_local(async move {
        let next = api::part(&path).await.ok().and_then(|html| super::dom::build(&["<div>", &html, "</div>"].concat()));
        let Some(next) = next else {
            disable(&button, false);
            toast::error(told(&root, "data-lost"));
            return;
        };
        if let Some(list) = find::<Element>(&holder, "ul") {
            for item in all::<Element>(&next, "[data-pages] ul > li") {
                let _ = list.append_child(&item);
            }
        }
        desk_saves::times(&root);
        let after = find::<Element>(&next, "button[data-more]");
        match after {
            Some(after) => {
                let _ = button.replace_with_with_node_1(&after);
                super::dom::focus(&after);
            }
            None => button.remove(),
        }
    });
}
