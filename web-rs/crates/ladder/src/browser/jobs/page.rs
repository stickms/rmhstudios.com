use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Map, Value, json};
use site_ui::browser::dom::{self, on};
use site_ui::browser::{api, lazy, stay};
use site_ui::islands::toast;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlDialogElement, HtmlElement, HtmlInputElement, HtmlSelectElement, KeyboardEvent};

thread_local! {
    /// The week picked on the arrival strip, by its Monday; None is every week.
    static WEEK: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Which drawing was asked for last.
    static ASKED: Cell<u32> = const { Cell::new(0) };
    static SEARCH: Cell<Option<TimeoutHandle>> = const { Cell::new(None) };
}

pub(super) fn attach() {
    let Ok(Some(root)) = document().query_selector(".lx-root") else { return };
    std::mem::forget(on(&root, "click", clicked));
    std::mem::forget(on(&root, "change", changed));
    std::mem::forget(on(&root, "input", typed));
    std::mem::forget(on(&root, "keydown", keyed));
    std::mem::forget(on(&root, "focusout", left));
    std::mem::forget(on(&root, "submit", submitted));
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

fn page() -> Option<Element> {
    document().document_element()
}

fn one(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

// The filters, as the page's address has them.

fn filters() -> Map<String, Value> {
    one("[data-ledger]")
        .and_then(|l| l.get_attribute("data-ledger"))
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn pages_shown() -> u32 {
    one("[data-ledger]").and_then(|l| l.get_attribute("data-pages")).and_then(|p| p.parse().ok()).unwrap_or(1)
}

/// A value as the router writes it: quoted where it would otherwise read as JSON.
fn written(value: &Value) -> String {
    match value {
        Value::String(text) if serde_json::from_str::<Value>(text).is_err() => text.clone(),
        other => other.to_string(),
    }
}

fn address(filters: &Map<String, Value>, pages: u32) -> String {
    let asked: Vec<(String, String)> = filters.iter().map(|(name, value)| (name.clone(), written(value))).collect();
    let Ok(query) = web_sys::UrlSearchParams::new() else { return "/rmhladder/jobs".to_owned() };
    for (name, value) in &asked {
        query.append(name, value);
    }
    if pages > 1 {
        query.append("pages", &pages.to_string());
    }
    let query = String::from(query.to_string());
    let path = window().location().pathname().unwrap_or_else(|_| "/rmhladder/jobs".to_owned());
    if query.is_empty() { path } else { format!("{path}?{query}") }
}

/// Sets one filter, or takes it away, and draws the list for it from the first page.
fn set_filter(name: &str, value: Option<Value>) {
    let mut filters = filters();
    let before = filters.get(name).cloned();
    if before == value {
        return;
    }
    match value {
        Some(value) => filters.insert(name.to_owned(), value),
        None => filters.remove(name),
    };
    WEEK.set(None);
    // Said at once, so that a second change made before the new list is in does not undo this one.
    if let Some(ledger) = one("[data-ledger]") {
        let _ = ledger.set_attribute("data-ledger", &Value::Object(filters.clone()).to_string());
        let _ = ledger.set_attribute("data-pages", "1");
    }
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&address(&filters, 1)));
    }
    redraw(address(&filters, 1));
}

fn value_of(element: &Element) -> String {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.value()
    } else if let Some(select) = element.dyn_ref::<HtmlSelectElement>() {
        select.value()
    } else {
        element.dyn_ref::<web_sys::HtmlTextAreaElement>().map(|a| a.value()).unwrap_or_default()
    }
}

fn set_value(element: &Element, value: &str) {
    if let Some(input) = element.dyn_ref::<HtmlInputElement>() {
        input.set_value(value);
    }
}

/// A selector that finds the focused control again in a new drawing.
fn focus_key(element: &Element) -> Option<String> {
    if !element.id().is_empty() {
        return Some(format!("#{}", element.id()));
    }
    for name in ["data-preset", "data-program", "data-act", "data-week"] {
        if let Some(value) = element.get_attribute(name) {
            return Some(format!("[{name}=\"{value}\"]"));
        }
    }
    let track = element.get_attribute("data-track")?;
    // The document of one job has one of each; a row of the list is named too.
    let row = element.closest("[data-job]").ok().flatten().and_then(|r| r.get_attribute("data-job"));
    Some(row.map_or_else(
        || format!("[data-doc] [data-track=\"{track}\"]"),
        |row| format!("[data-job=\"{row}\"] [data-track=\"{track}\"]"),
    ))
}

/// Puts the page at `url`, as the server draws it now, where the ledger or the document is.
fn redraw(url: String) {
    ASKED.set(ASKED.get() + 1);
    let mine = ASKED.get();
    let mark = if one("[data-ledger]").is_some() { "[data-ledger]" } else { "[data-doc]" };
    leptos::task::spawn_local(async move {
        let drawn = dom::served(&url).await.and_then(|f| f.query_selector(mark).ok().flatten());
        if mine != ASKED.get() {
            return;
        }
        let (Some(new), Some(old)) = (drawn, one(mark)) else {
            stay::go(&url);
            return;
        };
        swap(&old, &new);
    });
}

fn swap(old: &Element, new: &Element) {
    let focused = document().active_element().filter(|f| old.contains(Some(f)));
    let key = focused.as_ref().and_then(focus_key);
    // What is being typed stays as typed.
    let typing = focused.as_ref().filter(|f| f.id().starts_with("lxl-panel-")).map(value_of);
    let open = dom::find::<Element>(old, ".lxl-rail__panel").and_then(|p| p.get_attribute("data-open"));
    let rows: HashSet<String> =
        dom::all::<Element>(old, "[data-job]").iter().filter_map(|r| r.get_attribute("data-job")).collect();
    if old.replace_with_with_node_1(new).is_err() {
        return;
    }
    if open.as_deref() == Some("true") {
        open_filters(true);
    }
    if !rows.is_empty() {
        for row in dom::all::<Element>(new, "[data-job]") {
            if row.get_attribute("data-job").is_some_and(|id| !rows.contains(&id)) {
                let _ = row.class_list().add_1("arrive");
            }
        }
    }
    if let Some(found) = key.and_then(|key| one(&key)) {
        if let Some(typing) = typing {
            set_value(&found, &typing);
        }
        dom::focus(&found);
    }
    pick_week(WEEK.with_borrow(Clone::clone));
    if let Some(page) = page() {
        crate::browser::shell::tell(&page);
    }
}

fn open_filters(open: bool) {
    let said = if open { "true" } else { "false" };
    if let Some(panel) = one(".lxl-rail__panel") {
        let _ = panel.set_attribute("data-open", said);
    }
    if let Some(toggle) = one("[data-act=filters]") {
        let _ = toggle.set_attribute("aria-expanded", said);
    }
}

fn show(element: &Element, yes: bool) {
    dom::set_style(element, "display", (!yes).then_some("none"));
}

/// Shows one week of the loaded rows, or all of them.
fn pick_week(week: Option<String>) {
    let Some(ledger) = one("[data-ledger]") else { return };
    let week = week.filter(|w| dom::find::<Element>(&ledger, &format!("[data-week=\"{w}\"][role=radio]")).is_some());
    WEEK.set(week.clone());
    let mut chosen = None;
    for option in dom::all::<HtmlElement>(&ledger, "[role=radio]") {
        let value = option.get_attribute("data-week").unwrap_or_default();
        let on = value == week.as_deref().unwrap_or("all");
        let _ = option.set_attribute("aria-checked", if on { "true" } else { "false" });
        option.set_tab_index(if on { 0 } else { -1 });
        if on {
            chosen = Some(option);
        }
    }
    let mut shown = 0;
    for row in dom::all::<Element>(&ledger, "[data-job]") {
        let on = week.is_none() || row.get_attribute("data-week") == week;
        show(&row, on);
        shown += usize::from(on);
    }
    if shown == 0 && dom::find::<Element>(&ledger, "[data-empty]").is_none() {
        return;
    }
    let Some(chosen) = chosen else { return };
    let more = week.is_none() && ledger.has_attribute("data-more");
    if let Some(title) = dom::find::<Element>(&ledger, ".lxl-mast__title")
        && let Some(n) = dom::find::<Element>(&title, ".lxl-mast__n")
    {
        n.set_text_content(Some(&format!("{shown}{}", if more { "+" } else { "" })));
        title.set_text_content(Some(&format!(" {}", chosen.get_attribute("data-word").unwrap_or_default())));
        let _ = title.prepend_with_node_1(&n);
    }
    if let Some(results) = dom::find::<Element>(&ledger, "[data-results]:not([role=radio])") {
        results.set_text_content(chosen.get_attribute("data-results").as_deref());
    }
    if let Some(empty) = dom::find::<HtmlElement>(&ledger, "[data-empty]") {
        empty.set_hidden(shown > 0);
    }
    for part in dom::all::<Element>(&ledger, ".lxl-table, .lxl-more") {
        show(&part, shown > 0);
    }
}

fn pressed(element: &Element) -> bool {
    element.get_attribute("aria-pressed").as_deref() == Some("true")
}

/// The two faces of a button that waits.
fn loading(button: &Element, yes: bool) {
    dom::set_attr(button, "aria-busy", yes.then_some("true"));
    dom::set_attr(button, "disabled", yes.then_some(""));
    let faces = dom::all::<Element>(button, ".lx-btn__face");
    let [label, waiting] = faces.as_slice() else { return };
    let _ = label.class_list().toggle_with_force("is-hidden", yes);
    let _ = waiting.class_list().toggle_with_force("is-invisible", !yes);
    if let Ok(Some(spinner)) = waiting.query_selector("svg") {
        let _ = spinner.class_list().toggle_with_force("lx-spin", yes);
    }
}

fn clicked(event: Event) {
    let Some(target) = target(&event) else { return };
    // A press on the backdrop lands on the dialog itself.
    if target.matches("dialog[data-save-search]").unwrap_or(false) {
        close_save();
        return;
    }
    let near = |selector: &str| target.closest(selector).ok().flatten();
    if let Some(link) = near("[data-apply]") {
        record_apply(&link);
    } else if let Some(option) = near("[role=radio][data-week]") {
        let value = option.get_attribute("data-week").filter(|w| w != "all");
        let same = WEEK.with_borrow(|w| *w == value);
        pick_week(if same { None } else { value });
    } else if let Some(button) = near("[data-preset]") {
        let preset = button.get_attribute("data-preset").unwrap_or_default();
        set_filter("preset", (!pressed(&button)).then(|| json!(preset)));
    } else if let Some(button) = near("[data-track]") {
        track(&button);
    } else if let Some(button) = near("[data-type]") {
        let _ = button.set_attribute("aria-pressed", if pressed(&button) { "false" } else { "true" });
        check_report();
    } else if let Some(button) = near("[data-flag]") {
        let id = button.get_attribute("data-flag").unwrap_or_default();
        leptos::task::spawn_local(async move {
            let _ = lazy::report("ladder-interview", id).await;
        });
    } else if let Some(button) = near("[data-act]") {
        match button.get_attribute("data-act").unwrap_or_default().as_str() {
            "filters" => open_filters(button.get_attribute("aria-expanded").as_deref() != Some("true")),
            "paysort" => set_filter("sort", (!pressed(&button)).then(|| json!("pay"))),
            "more" => {
                loading(&button, true);
                redraw(address(&filters(), pages_shown() + 1));
            }
            "save-search" => {
                if let Some(dialog) = one("dialog[data-save-search]") {
                    let _ = dialog.unchecked_into::<HtmlDialogElement>().show_modal();
                }
            }
            "save-close" => close_save(),
            "save-do" => save_search(),
            "ir-share" => {
                if let Some(form) = one("[data-ir-form]") {
                    let open = form.has_attribute("hidden");
                    dom::set_attr(&form, "hidden", (!open).then_some(""));
                    let _ = button.set_attribute("aria-expanded", if open { "true" } else { "false" });
                }
            }
            _ => {}
        }
    }
}

fn changed(event: Event) {
    let Some(target) = target(&event) else { return };
    if let Some(kind) = target.get_attribute("data-program") {
        let mut chosen: Vec<Value> =
            filters().get("programTypes").and_then(Value::as_array).cloned().unwrap_or_default();
        match chosen.iter().position(|p| p.as_str() == Some(&kind)) {
            Some(at) => {
                chosen.remove(at);
            }
            None => chosen.push(json!(kind)),
        }
        set_filter("programTypes", (!chosen.is_empty()).then_some(Value::Array(chosen)));
        return;
    }
    let value = value_of(&target);
    match target.id().as_str() {
        "lxl-panel-sort" => set_filter("sort", Some(json!(value))),
        "lxl-panel-pay" => set_filter("minPay", value.parse::<u32>().ok().map(|n| json!(n))),
        _ => {}
    }
}

fn typed(event: Event) {
    let Some(target) = target(&event) else { return };
    match target.id().as_str() {
        "lxl-panel-q" => {
            if let Some(timer) = SEARCH.take() {
                timer.clear();
            }
            let search = move || {
                let value = one("#lxl-panel-q").map(|q| value_of(&q)).unwrap_or_default();
                set_filter("q", (!value.is_empty()).then(|| json!(value)));
            };
            SEARCH.set(set_timeout_with_handle(search, Duration::from_millis(300)).ok());
        }
        "ladder-search-name" => {
            if let Some(save) = one("[data-act=save-do]") {
                dom::set_attr(&save, "disabled", value_of(&target).trim().is_empty().then_some(""));
            }
        }
        _ => {
            if target.get_attribute("data-ir").as_deref() == Some("role") {
                check_report();
            }
        }
    }
}

fn commit_cities(input: &Element) {
    let typed = value_of(input);
    let cities: Vec<&str> = typed.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
    set_filter("cities", (!cities.is_empty()).then(|| json!(cities)));
}

fn left(event: Event) {
    let Some(target) = target(&event) else { return };
    // Not for one a new drawing is taking out.
    if target.id() == "lxl-panel-city" && target.is_connected() {
        commit_cities(&target);
    }
}

fn keyed(event: Event) {
    let Some(target) = target(&event) else { return };
    let key: KeyboardEvent = event.clone().unchecked_into();
    let key = key.key();
    if target.id() == "lxl-panel-city" && key == "Enter" {
        commit_cities(&target);
        return;
    }
    if target.id() == "ladder-search-name" && key == "Enter" {
        save_search();
        return;
    }
    if target.get_attribute("role").as_deref() != Some("radio") {
        return;
    }
    let Some(ledger) = one("[data-ledger]") else { return };
    let options = dom::all::<Element>(&ledger, "[role=radio]");
    let Some(at) = options.iter().position(|o| *o == target) else { return };
    let rtl = page().and_then(|p| p.get_attribute("dir")).as_deref() == Some("rtl");
    let count = options.len();
    let back = count - 1;
    let to = match key.as_str() {
        "ArrowRight" => at + if rtl { back } else { 1 },
        "ArrowDown" => at + 1,
        "ArrowLeft" => at + if rtl { 1 } else { back },
        "ArrowUp" => at + back,
        "Home" => 0,
        "End" => back,
        _ => return,
    };
    event.prevent_default();
    let next = &options[to % count];
    pick_week(next.get_attribute("data-week").filter(|w| w != "all"));
    dom::focus(next);
}

/// Where a signed-out reader is sent, with the way back.
fn sign_in() {
    let at = window().location().pathname().unwrap_or_default();
    stay::go(&format!("/login?callbackURL={}", String::from(js_sys::encode_uri_component(&at))));
}

fn track(button: &Element) {
    let Some(value) = button.get_attribute("data-track") else { return };
    let was = pressed(button);
    if value == "applied" && was {
        return;
    }
    let row = button.closest("[data-job], [data-doc]").ok().flatten();
    let Some(id) = row.and_then(|r| r.get_attribute("data-job").or_else(|| r.get_attribute("data-doc"))) else {
        return;
    };
    let action = if was { Value::Null } else { json!(value) };
    leptos::task::spawn_local(async move {
        let path = format!("/api/rmhladder/jobs/{}/action", String::from(js_sys::encode_uri_component(&id)));
        match api::send::<Value>("POST", &path, &json!({ "action": action })).await {
            Ok(_) => {
                // As the React page, whose list starts over from what the server says now.
                WEEK.set(None);
                let location = window().location();
                let here = [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat();
                let pages = pages_shown();
                redraw(if one("[data-ledger]").is_some() { address(&filters(), pages) } else { here });
            }
            Err(error) if error.status == 401 => sign_in(),
            Err(error) => {
                if let Some(said) = error.message {
                    toast::error(said);
                }
            }
        }
    });
}

/// `trackApplyClick`: recorded without delaying the link.
fn record_apply(link: &Element) {
    let body = js_sys::Object::new();
    let metadata = js_sys::Object::new();
    let set = |object: &js_sys::Object, name: &str, value: &JsValue| {
        let _ = js_sys::Reflect::set(object, &name.into(), value);
    };
    set(&metadata, "sourceDomain", &link.get_attribute("data-domain").unwrap_or_default().into());
    set(&body, "type", &"apply_click".into());
    set(&body, "jobId", &link.get_attribute("data-apply").unwrap_or_default().into());
    set(&body, "metadata", &metadata);
    api::beacon("/api/rmhladder/events", &body);
}

fn close_save() {
    if let Some(dialog) = one("dialog[data-save-search]") {
        dialog.unchecked_into::<HtmlDialogElement>().close();
    }
}

/// `SaveSearchDialog`'s save, in React's own words.
fn save_search() {
    let Some(field) = one("#ladder-search-name") else { return };
    let name = value_of(&field).trim().to_owned();
    let Some(button) = one("[data-act=save-do]") else { return };
    if name.is_empty() || button.has_attribute("disabled") {
        return;
    }
    let alerts = one("[data-alerts]").is_some_and(|a| a.unchecked_into::<HtmlInputElement>().checked());
    let mut wanted = filters();
    wanted.remove("minPay");
    loading(&button, true);
    leptos::task::spawn_local(async move {
        let body = json!({ "name": name, "alertsOn": alerts, "filters": wanted });
        let saved = api::send::<Value>("POST", "/api/rmhladder/searches", &body).await;
        loading(&button, false);
        match saved {
            Ok(_) => {
                toast::success("Search saved");
                set_value(&field, "");
                let _ = button.set_attribute("disabled", "");
                close_save();
            }
            Err(error) => {
                toast::error(error.message.unwrap_or_else(|| "Could not save this search".to_owned()));
            }
        }
    });
}

fn report_types(form: &Element) -> Vec<String> {
    dom::all::<Element>(form, "[data-type][aria-pressed=true]")
        .iter()
        .filter_map(|b| b.get_attribute("data-type"))
        .collect()
}

fn field_of(form: &Element, name: &str) -> String {
    dom::find::<Element>(form, &format!("[data-ir={name}]")).map(|f| value_of(&f)).unwrap_or_default()
}

fn check_report() {
    let Some(form) = one("[data-ir-form]") else { return };
    let ready = !report_types(&form).is_empty() && field_of(&form, "role").trim().chars().count() >= 2;
    if let Some(submit) = dom::find::<Element>(&form, "[type=submit]") {
        dom::set_attr(&submit, "disabled", (!ready).then_some(""));
    }
}

fn submitted(event: Event) {
    let Some(form) = target(&event).filter(|f| f.has_attribute("data-ir-form")) else { return };
    event.prevent_default();
    let Some(submit) = dom::find::<Element>(&form, "[type=submit]") else { return };
    if submit.has_attribute("disabled") {
        return;
    }
    let number = |name: &str| field_of(&form, name).parse::<u32>().unwrap_or(0);
    let written = field_of(&form, "body");
    let mut body = json!({
        "companyId": form.get_attribute("data-ir-form"),
        "roleTitle": field_of(&form, "role"),
        "rounds": number("rounds"),
        "questionTypes": report_types(&form),
        "outcome": field_of(&form, "outcome"),
        "difficulty": number("difficulty"),
    });
    if !written.is_empty() {
        body["body"] = json!(written);
    }
    loading(&submit, true);
    leptos::task::spawn_local(async move {
        match api::send::<Value>("POST", "/api/rmhladder/interview-reports", &body).await {
            Ok(_) => {
                toast::success(form.get_attribute("data-thanks").unwrap_or_default());
                redraw(window().location().pathname().unwrap_or_default());
            }
            Err(error) => {
                loading(&submit, false);
                toast::error(error.message.unwrap_or_else(|| format!("Request failed ({})", error.status)));
            }
        }
    });
}
